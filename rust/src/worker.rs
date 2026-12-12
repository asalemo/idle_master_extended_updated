use crate::Result;
use std::{
    io::{BufRead, BufReader, Write},
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};
use steamworks::{AppId, Client};

pub static STOP: AtomicBool = AtomicBool::new(false);
const FAIL: &str = "Steam worker failed. Queue stopped.";
const TICK: Duration = Duration::from_millis(100);

// Isolate Steamworks per AppID. The parent's control pipe closes even if the parent exits unexpectedly.
pub fn serve() -> Result<()> {
    let mut line = String::new();
    std::io::stdin().read_line(&mut line).map_err(|_| FAIL)?;
    let (id, account) = line.trim().split_once(' ').ok_or(FAIL)?;
    let app = AppId(id.parse().map_err(|_| FAIL)?);
    let account: u64 = account.parse().map_err(|_| FAIL)?;
    let client = Client::init().map_err(|_| "Steam initialization failed")?;
    let connected = || {
        client.user().logged_on()
            && client.utils().app_id() == app
            && client.user().steam_id().raw() == account
    };
    if !connected() {
        return Err("Steam desktop account, connection or AppID mismatch");
    }
    if !client.apps().is_subscribed_app(app) {
        println!("NO_LICENSE");
        return Ok(());
    }
    thread::spawn(|| {
        let _ = std::io::stdin().read_line(&mut String::new());
        STOP.store(true, Ordering::Relaxed);
    });
    println!("READY");
    let mut beat = Instant::now();
    while !STOP.load(Ordering::Relaxed) {
        client.run_callbacks();
        if beat.elapsed() >= Duration::from_secs(2) {
            println!("ALIVE");
            beat = Instant::now();
        }
        if !connected() {
            return Err("Steam connection or account changed");
        }
        thread::sleep(TICK);
    }
    Ok(())
}

pub struct Worker(Child, mpsc::Receiver<Instant>, Instant);
impl Worker {
    pub fn open(app: u32, account: u64) -> Result<Option<Self>> {
        let mut cmd = Command::new(std::env::current_exe().map_err(|_| FAIL)?);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
        }
        let (pulse, beats) = mpsc::channel();
        let mut worker = Self(
            cmd.arg("__queue-worker")
                .env("SteamAppId", app.to_string())
                .env("SteamGameId", app.to_string())
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .map_err(|_| FAIL)?,
            beats,
            Instant::now(),
        );
        writeln!(worker.0.stdin.as_mut().ok_or(FAIL)?, "{app} {account}").map_err(|_| FAIL)?;
        let stdout = worker.0.stdout.take().ok_or(FAIL)?;
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(|line| line.ok()) {
                if matches!(line.as_str(), "READY" | "NO_LICENSE") {
                    if tx.send(line).is_err() {
                        break;
                    }
                } else if line == "ALIVE" && pulse.send(Instant::now()).is_err() {
                    break;
                }
            }
        });
        match rx.recv_timeout(Duration::from_secs(15)).as_deref() {
            Ok("READY") => Ok(Some(worker)),
            Ok("NO_LICENSE") => Ok(None),
            _ => Err(FAIL),
        }
    }

    pub fn active(&mut self) -> Result<bool> {
        if let Some(latest) = self.1.try_iter().last() {
            self.2 = latest;
        }
        if !responsive(self.2.elapsed()) {
            return Err("Steam worker heartbeat lost");
        }
        if self.0.try_wait().map_err(|_| FAIL)?.is_some() {
            return Err(FAIL);
        }
        Ok(!STOP.load(Ordering::Relaxed))
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        drop(self.0.stdin.take());
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(3) {
            if let Ok(Some(_)) = self.0.try_wait() {
                return;
            }
            thread::sleep(TICK);
        }
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn responsive(age: Duration) -> bool {
    age < Duration::from_secs(30)
}
#[test]
fn stalled_worker() {
    assert!(responsive(Duration::from_secs(5)));
    assert!(!responsive(Duration::from_secs(30)));
}
