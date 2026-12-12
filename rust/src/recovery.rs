use crate::{Result, auth};
use std::{
    collections::HashSet,
    fs,
    io::ErrorKind,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

const ERROR: &str = "Queue recovery storage unavailable";
const TTL: u64 = 24 * 3600;
const LIMIT: usize = 40000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    Off,
    Save,
    Resume,
}

pub fn parse(flags: &[String], source: &str, action: &str) -> Result<Mode> {
    if flags.is_empty() && action != "discard" {
        return Ok(Mode::Off);
    }
    if !matches!(source, "rust" | "demo") {
        return Err(ERROR);
    }
    match flags {
        [flag] if flag == "--recovery" && matches!(action, "preview" | "run" | "discard") => {
            Ok(Mode::Save)
        }
        [flag] if flag == "--resume" && action == "run" => Ok(Mode::Resume),
        _ => Err(ERROR),
    }
}

// Real snapshots stay inside the system vault. Synthetic IDs have a separate file
// so offline simulation and CI never read or write any real account's vault.
#[derive(Clone, Copy)]
pub enum Store {
    Saved(u64),
    Demo,
}

fn demo_path() -> Result<PathBuf> {
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).ok_or(ERROR)?;
    let dir = PathBuf::from(home);
    if !dir.is_absolute() {
        return Err(ERROR);
    }
    Ok(dir.join(".idle-master-simulation-v1.json"))
}

fn now() -> Result<u64> {
    Ok(SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| ERROR)?
        .as_secs())
}

fn eligible(data: &str, account: u64, clock: u64, games: &[(u32, u32)]) -> Result<Vec<u32>> {
    if data.len() > 500_000 {
        return Err(ERROR);
    }
    let (owner, saved, ids): (u64, u64, Vec<u32>) =
        serde_json::from_str(data).map_err(|_| ERROR)?;
    if ids.len() > LIMIT || ids.contains(&0) {
        return Err(ERROR);
    }
    if account != owner || clock.checked_sub(saved).is_none_or(|age| age >= TTL) {
        return Ok(vec![]);
    }
    let mut available: HashSet<_> = games
        .iter()
        .filter(|(_, count)| *count > 0)
        .map(|p| p.0)
        .collect();
    Ok(ids.into_iter().filter(|id| available.remove(id)).collect())
}

impl Store {
    fn account(self) -> u64 {
        match self {
            Self::Saved(id) => id,
            Self::Demo => 0,
        }
    }
    fn write(self, data: Option<&str>) -> Result<()> {
        match self {
            Self::Saved(_) => auth::write_queue(data).map_err(|_| ERROR),
            Self::Demo => {
                let file = demo_path()?;
                if let Some(s) = data {
                    use std::io::Write;
                    let mut tmp = tempfile::NamedTempFile::new_in(file.parent().ok_or(ERROR)?)
                        .map_err(|_| ERROR)?;
                    tmp.write_all(s.as_bytes()).map_err(|_| ERROR)?;
                    tmp.persist(file).map_err(|_| ERROR)?;
                    Ok(())
                } else {
                    match fs::remove_file(file) {
                        Ok(()) => Ok(()),
                        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
                        Err(_) => Err(ERROR),
                    }
                }
            }
        }
    }
    pub fn clear(self) -> Result<()> {
        self.write(None)
    }
    pub fn save(self, ids: Vec<u32>) -> Result<()> {
        if ids.is_empty() {
            return self.clear();
        }
        if ids.len() > LIMIT
            || ids.contains(&0)
            || matches!(self, Self::Demo) && ids.iter().any(|id| !matches!(*id,101..=103|107..=111))
        {
            return Err(ERROR);
        }
        let data = serde_json::to_string(&(self.account(), now()?, ids)).map_err(|_| ERROR)?;
        self.write(Some(&data))
    }
    pub fn offer(self, games: &[(u32, u32)]) -> Result<Vec<u32>> {
        let data = match self {
            Self::Saved(_) => auth::read_queue().map_err(|_| ERROR)?,
            Self::Demo => {
                use std::io::Read;
                match fs::File::open(demo_path()?) {
                    Ok(file) => {
                        let mut buf = String::new();
                        file.take(500001)
                            .read_to_string(&mut buf)
                            .map_err(|_| ERROR)?;
                        Some(buf)
                    }
                    Err(e) if e.kind() == ErrorKind::NotFound => None,
                    Err(_) => return Err(ERROR),
                }
            }
        };
        match data {
            Some(s) => eligible(&s, self.account(), now()?, games),
            None => Ok(Vec::new()),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_same_account_and_current_eligible_games() {
        let data = "[42,100,[5,7,9,7,4,8]]";
        let current = [(4, 3), (7, 1), (8, 0), (11, 4)];
        assert_eq!(eligible(data, 42, 110, &current).unwrap(), [7, 4]);
        for (account, time) in [(43, 110), (42, 99), (42, 100 + TTL)] {
            assert!(eligible(data, account, time, &current).unwrap().is_empty())
        }
        for bad in ["{}", "[42,100,[0]]", "[42,100,[1", "[]"] {
            assert!(eligible(bad, 42, 110, &current).is_err())
        }
    }
    #[test]
    fn temporary_and_legacy_sources_cannot_opt_in() {
        for src in ["desktop", "manual", "remember", "memory"] {
            assert_eq!(parse(&[], src, "run"), Ok(Mode::Off));
            for action in ["run", "preview", "discard"] {
                assert!(parse(&["--recovery".into()], src, action).is_err());
            }
        }
        assert!(parse(&[], "rust", "discard").is_err());
        assert!(parse(&["--resume".into()], "demo", "preview").is_err());
    }
}
