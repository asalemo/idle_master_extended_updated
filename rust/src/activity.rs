use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    fs::File,
    hash::{DefaultHasher, Hasher},
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime},
};

fn tracked(log: &str) -> BTreeSet<(u32, u32)> {
    let mut processes = BTreeSet::new();
    for line in log.lines() {
        let Some((_, message)) = line.split_once("] ") else {
            continue;
        };
        let mut words = message.split_whitespace();
        let kind = words.next();
        let Some(id) = words.next().and_then(|n| n.parse::<u32>().ok()) else {
            continue;
        };
        if id == 0 {
            continue;
        }
        match (kind, words.next(), words.next()) {
            (Some("AppID"), Some("adding"), Some("PID")) => {
                if let Some(pid) = words.next().and_then(|s| s.parse::<u32>().ok()) {
                    processes.insert((id, pid));
                }
            }
            (Some("AppID"), Some("no"), Some("longer")) => {
                if let Some(pid) = words
                    .nth(2)
                    .and_then(|s| s.trim_end_matches(',').parse::<u32>().ok())
                {
                    processes.remove(&(id, pid));
                }
            }
            (Some("Remove"), Some("from"), Some("running")) => {
                processes.retain(|&(app, _)| app != id)
            }
            _ => (),
        }
    }
    processes
}

struct Snapshot {
    stamp: (u64, SystemTime, u64),
    checked: Instant,
    pairs: BTreeSet<(u32, u32)>,
}
#[derive(Default)]
pub struct Monitor(RefCell<BTreeMap<PathBuf, Snapshot>>);

impl Monitor {
    // Reuse parsed pairs only within this queue. Always recheck live processes.
    fn read(&self, path: &Path, alive: impl Fn(u32) -> bool) -> Option<BTreeSet<u32>> {
        let mut file = File::open(path).ok()?;
        let meta = file.metadata().ok()?;
        let size = meta.len();
        // Some platforms defer timestamp changes until a writer closes the file.
        let mut tail = [0; 1024];
        let len = size.min(tail.len() as u64) as usize;
        file.seek(SeekFrom::Start(size - len as u64)).ok()?;
        file.read_exact(&mut tail[..len]).ok()?;
        let mut hash = DefaultHasher::new();
        hash.write(&tail[..len]);
        let stamp = (size, meta.modified().ok()?, hash.finish());
        let mut cache = self.0.borrow_mut();
        let now = Instant::now();
        cache.retain(|_, entry| now.duration_since(entry.checked) < Duration::from_secs(60));
        if cache.get(path).is_none_or(|entry| entry.stamp != stamp) {
            let start = size.saturating_sub(2_000_000);
            file.seek(SeekFrom::Start(start)).ok()?;
            let mut bytes = vec![0; (size - start) as usize];
            file.read_exact(&mut bytes).ok()?;
            let pairs = tracked(&String::from_utf8_lossy(&bytes));
            cache.insert(
                path.to_owned(),
                Snapshot {
                    stamp,
                    checked: now,
                    pairs,
                },
            );
        }
        Some(
            cache
                .get(path)?
                .pairs
                .iter()
                .filter_map(|&(id, pid)| alive(pid).then_some(id))
                .collect(),
        )
    }
}

#[cfg(windows)]
pub fn active(monitor: &Monitor) -> Option<BTreeSet<u32>> {
    use windows_sys::Win32::{
        Foundation::CloseHandle,
        System::Threading::{GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
    };
    use winreg::{RegKey, enums::HKEY_CURRENT_USER};
    let steam = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey("Software\\Valve\\Steam")
        .ok()?;
    let path: String = steam.get_value("SteamPath").ok()?;
    let path = PathBuf::from(path).join("logs/gameprocess_log.txt");
    let mut ids = monitor.read(&path, |pid| {
        // Query only process liveness, never memory or command lines.
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if handle.is_null() {
                return false;
            }
            let mut code = 0;
            let live = GetExitCodeProcess(handle, &mut code) != 0 && code == 259;
            CloseHandle(handle);
            live
        }
    })?;
    if let Ok(apps) = steam.open_subkey("Apps") {
        for name in apps.enum_keys().flatten() {
            if let Ok(id) = name.parse::<u32>()
                && id > 0
                && apps
                    .open_subkey(name)
                    .and_then(|k| k.get_value::<u32, _>("Running"))
                    .ok()
                    == Some(1)
            {
                ids.insert(id);
            }
        }
    }
    Some(ids)
}
#[cfg(unix)]
pub fn active(monitor: &Monitor) -> Option<BTreeSet<u32>> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    #[cfg(target_os = "linux")]
    let roots = [
        ".local/share/Steam",
        ".steam/steam",
        ".var/app/com.valvesoftware.Steam/.local/share/Steam",
    ];
    #[cfg(target_os = "macos")]
    let roots = ["Library/Application Support/Steam"];
    let mut ids = BTreeSet::new();
    let mut found = false;
    let mut paths = BTreeSet::new();
    for root in roots {
        let Ok(path) = home
            .join(root)
            .join("logs/gameprocess_log.txt")
            .canonicalize()
        else {
            continue;
        };
        if !paths.insert(path.clone()) {
            continue;
        }
        found = true;
        ids.extend(monitor.read(&path, |pid| {
            // Signal zero checks liveness without delivering a signal.
            pid > 0
                && pid <= i32::MAX as u32
                && (unsafe { libc::kill(pid as i32, 0) } == 0
                    || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM))
        })?);
    }
    found.then_some(ids)
}

#[test]
fn ignores_dead_and_removed_processes() {
    let log = "[x] AppID 1 adding PID 11\n[x] AppID 2 adding PID 12\n[x] AppID 3 adding PID 13\n[x] AppID 4 adding PID 14\n[x] Remove 2 from running list\n[x] AppID 3 no longer tracking PID 13, exit code 0";
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.txt");
    std::fs::write(&path, log).unwrap();
    let monitor = Monitor::default();
    assert_eq!(monitor.read(&path, |p| p != 14), Some(BTreeSet::from([1])));
    let first = monitor.0.borrow()[&path].checked;
    assert_eq!(monitor.read(&path, |p| p != 11), Some(BTreeSet::from([4])));
    assert_eq!(monitor.0.borrow()[&path].checked, first);
    std::fs::write(&path, log.replace("AppID 4", "AppID 5")).unwrap();
    assert_eq!(monitor.read(&path, |_| true), Some(BTreeSet::from([1, 5])));
    std::fs::write(&path, "[x] AppID 6 adding PID 22").unwrap();
    assert_eq!(monitor.read(&path, |_| true), Some(BTreeSet::from([6])));
    std::fs::remove_file(&path).unwrap();
    assert_eq!(monitor.read(&path, |_| true), None);
}

// Steam maintains the app index across library locations. Unknown stays distinct from absent.
fn index(data: &str) -> Option<BTreeSet<u32>> {
    let mut ids = BTreeSet::new();
    let mut blocks = 0;
    let mut inside = false;
    let mut lines = data.lines().map(str::trim).filter(|l| !l.is_empty());
    while let Some(line) = lines.next() {
        if line == "\"apps\"" {
            if inside || lines.next() != Some("{") {
                return None;
            }
            blocks += 1;
            inside = true;
        } else if inside {
            if line == "}" {
                inside = false;
                continue;
            }
            let mut fields = line.split_whitespace();
            ids.insert(fields.next()?.trim_matches('"').parse().ok()?);
            fields.next()?.trim_matches('"').parse::<u64>().ok()?;
        }
    }
    (blocks > 0
        && !inside
        && data.trim_end().ends_with('}')
        && data.matches('{').count() == data.matches('}').count())
    .then_some(ids)
}
pub fn installed() -> Option<BTreeSet<u32>> {
    #[cfg(windows)]
    let roots = [std::path::PathBuf::from(
        winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
            .open_subkey("Software\\Valve\\Steam")
            .ok()?
            .get_value::<String, _>("SteamPath")
            .ok()?,
    )];
    #[cfg(target_os = "macos")]
    let roots = [std::env::home_dir()?.join("Library/Application Support/Steam")];
    #[cfg(target_os = "linux")]
    let roots = [
        ".local/share/Steam",
        ".steam/steam",
        ".var/app/com.valvesoftware.Steam/.local/share/Steam",
    ]
    .map(|p| std::env::home_dir().unwrap_or_default().join(p));
    roots
        .into_iter()
        .find_map(|p| index(&std::fs::read_to_string(p.join("steamapps/libraryfolders.vdf")).ok()?))
}
#[test]
fn incomplete_index_is_unknown() {
    assert!(index("\"apps\"\n{\n\"123\" \"45\"").is_none());
    assert_eq!(
        index("\"apps\"\n{\n\"123\" \"45\"\n}\n\"apps\"\n{\n\"456\" \"0\"\n}"),
        Some(BTreeSet::from([123, 456]))
    );
}
