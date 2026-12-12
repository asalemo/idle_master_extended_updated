use crate::Result;
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
use steamworks::{AppId, Client};

static STOP: AtomicBool = AtomicBool::new(false);

fn monitor(
    mut connected: impl FnMut() -> bool,
    mut finished: impl FnMut() -> bool,
    mut wait: impl FnMut(),
) -> Result<()> {
    loop {
        if !connected() {
            return Err("Steam connection lost or AppID mismatch");
        }
        if finished() {
            return Ok(());
        }
        wait();
    }
}

pub fn test(id: u32, duration: Duration) -> Result<()> {
    // Set the AppID before spawning any threads. Dropping the last client shuts Steamworks down.
    let app = AppId(id);
    let client = Client::init_app(app)
        .map_err(|_| "Steam initialization failed. Check the client and license.")?;
    ctrlc::set_handler(|| STOP.store(true, Ordering::Relaxed))
        .map_err(|_| "Cannot install Ctrl+C handler")?;
    if !client.apps().is_subscribed_app(app) {
        return Err("Steam did not confirm a license for this AppID");
    }
    let start = Instant::now();
    let mut announced = false;
    let result = monitor(
        || {
            client.run_callbacks();
            let ok = client.user().logged_on() && client.utils().app_id() == app;
            if ok && !announced {
                println!(
                    "Steamworks connected to AppID {id} for up to {} s. Ctrl+C to stop.",
                    duration.as_secs()
                );
                announced = true;
            }
            ok
        },
        || STOP.load(Ordering::Relaxed) || start.elapsed() >= duration,
        || std::thread::sleep(Duration::from_millis(100)),
    );
    drop(client);
    println!(
        "AppID {id} stopped after {:.1} s",
        start.elapsed().as_secs_f32()
    );
    result
}

#[test]
fn disconnect_stops_polling() {
    let mut ticks = 0;
    assert!(
        monitor(
            || {
                ticks += 1;
                ticks < 3
            },
            || false,
            || {}
        )
        .is_err()
    );
    assert_eq!(ticks, 3);
}

#[test]
fn cancel_or_timeout_stops_polling() {
    let mut waits = 0;
    let mut ticks = 0;
    monitor(
        || true,
        || {
            ticks += 1;
            ticks == 3
        },
        || waits += 1,
    )
    .unwrap();
    assert_eq!(waits, 2);
}
