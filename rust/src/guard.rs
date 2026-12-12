use crate::{Result, worker::STOP};
use std::{
    fs::{File, OpenOptions},
    sync::atomic::Ordering,
    time::Duration,
};

fn lock(path: &std::path::Path) -> Result<File> {
    let f = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)
        .map_err(|_| "Cannot create engine lock")?;
    f.try_lock()
        .map_err(|_| "Another engine is active or locking is unavailable")?;
    Ok(f)
}
pub fn exclusive() -> Result<File> {
    lock(
        &std::env::home_dir()
            .ok_or("Missing home directory")?
            .join(".idle-master-engine.lock"),
    )
}

pub fn request(
    make: impl Fn() -> reqwest::blocking::RequestBuilder,
) -> Result<reqwest::blocking::Response> {
    retry(
        || {
            let response = make().send().map_err(|e| {
                if e.is_timeout() || e.is_connect() {
                    "Transient network failure"
                } else {
                    "Steam request failed"
                }
            })?;
            match response.status().as_u16() {
                502..=504 => Err("Transient network failure"),
                _ => Ok(response),
            }
        },
        |secs| {
            crate::queue::retrying(secs);
            for _ in 0..secs * 10 {
                if STOP.load(Ordering::Relaxed) {
                    return Err("Stopped");
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            Ok(())
        },
    )
}
fn retry<T>(
    mut call: impl FnMut() -> Result<T>,
    mut wait: impl FnMut(u64) -> Result<()>,
) -> Result<T> {
    for delay in [2, 6] {
        match call() {
            Err("Transient network failure") => wait(delay)?,
            other => return other,
        }
    }
    call()
}
#[test]
fn retry_policy() {
    let mut n = 0;
    let mut delays = vec![];
    assert_eq!(
        retry(
            || {
                n += 1;
                if n < 3 {
                    Err("Transient network failure")
                } else {
                    Ok(42)
                }
            },
            |t| {
                delays.push(t);
                Ok(())
            }
        ),
        Ok(42)
    );
    assert_eq!(delays, [2, 6]);
    for error in ["401", "429", "Account changed"] {
        assert_eq!(retry::<()>(|| Err(error), |_| panic!()), Err(error))
    }
    assert_eq!(
        retry::<()>(|| Err("Transient network failure"), |_| Err("Stopped")),
        Err("Stopped")
    );
}
#[test]
fn one_engine() {
    let path = std::env::temp_dir().join(format!("idle-test-{}.lock", std::process::id()));
    let first = lock(&path).unwrap();
    assert!(lock(&path).is_err());
    drop(first);
    drop(lock(&path).unwrap());
    std::fs::remove_file(path).unwrap()
}
