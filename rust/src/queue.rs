use crate::{
    Result,
    auth::Source,
    badges::{self, Web},
};
use reqwest::{blocking::Client, redirect::Policy};
use std::{collections::HashSet, io::Read, time::Duration};

const PRIVACY: &str = "Steam privacy unavailable. Queue stopped without assuming games are public.";

fn private_ids(body: &[u8]) -> Result<HashSet<u32>> {
    let json: serde_json::Value = serde_json::from_slice(body).map_err(|_| PRIVACY)?;
    let list = json
        .pointer("/response/private_apps")
        .and_then(|v| v.as_object())
        .ok_or(PRIVACY)?;
    if list.is_empty() {
        return Ok(HashSet::new());
    }
    list.get("appids")
        .and_then(|v| v.as_array())
        .ok_or(PRIVACY)?
        .iter()
        .map(|v| {
            v.as_u64()
                .and_then(|n| u32::try_from(n).ok())
                .filter(|n| *n > 0)
                .ok_or(PRIVACY)
        })
        .collect()
}

fn privacy(web: &Web) -> Result<HashSet<u32>> {
    let token = web
        .cookie
        .to_str()
        .ok()
        .and_then(|s| s.split_once("%7C%7C"))
        .ok_or(PRIVACY)?
        .1;
    let client = Client::builder()
        .redirect(Policy::none())
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|_| PRIVACY)?;
    let mut url = reqwest::Url::parse(
        "https://api.steampowered.com/IAccountPrivateAppsService/GetPrivateAppList/v1/",
    )
    .unwrap();
    url.query_pairs_mut().append_pair("access_token", token);
    let response = crate::guard::request(|| client.get(url.clone()))?;
    match response.status().as_u16() {
        200 => (),
        401 | 403 => return Err("Steam denied privacy access. Renew the Steam Community session."),
        429 => return Err("Steam privacy rate limit reached. Try later."),
        _ => return Err(PRIVACY),
    }
    let mut bytes = Vec::new();
    response
        .take(2_000_001)
        .read_to_end(&mut bytes)
        .map_err(|_| PRIVACY)?;
    if bytes.len() > 2_000_000 {
        return Err(PRIVACY);
    }
    private_ids(&bytes)
}

#[derive(Default)]
struct Plan {
    games: Vec<(u32, u32)>,
    hidden: usize,
    unknown: usize,
}
fn plan(items: impl Iterator<Item = (u32, Option<u32>)>, private: &HashSet<u32>) -> Plan {
    let mut plan = Plan::default();
    for (app, count) in items {
        match count {
            None => plan.unknown += 1,
            Some(0) => (),
            Some(_) if private.contains(&app) => plan.hidden += 1,
            Some(n) => plan.games.push((app, n)),
        }
    }
    plan.games.sort_unstable_by_key(|&(app, n)| (n, app));
    plan
}

use crate::recovery::{Mode, Store};
use serde_json::json;

fn recovery_plan(mode: Mode, store: Store, queue: &Plan, live: bool) -> Result<Option<Store>> {
    if mode == Mode::Off {
        return Ok(None);
    }
    if !live {
        match store.offer(&queue.games) {
            Ok(ids) if !ids.is_empty() => event(json!({"type":"recovery","ids":ids})),
            Err(_) => event(json!({"type":"recovery_unavailable"})),
            _ => (),
        }
        return Ok(None);
    }
    if mode == Mode::Resume {
        let ids = store.offer(&queue.games)?;
        if ids.is_empty() || !ids.iter().copied().eq(queue.games.iter().map(|p| p.0)) {
            return Err("Queue recovery changed. Refresh badges.");
        }
    }
    Ok(Some(store))
}
use std::sync::atomic::AtomicBool;
static UI: AtomicBool = AtomicBool::new(false);
static SKIP: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static ORDER: std::sync::OnceLock<(Vec<u32>, bool)> = std::sync::OnceLock::new();
pub fn configure() -> Result<()> {
    use std::io::BufRead;
    let mut line = String::new();
    let err = "Invalid selection";
    std::io::stdin()
        .lock()
        .take(500001)
        .read_line(&mut line)
        .map_err(|_| err)?;
    let (ids, pause): (Vec<u32>, bool) = serde_json::from_str(&line).map_err(|_| err)?;
    if ids.is_empty() || ids.len() > 40000 || ids.contains(&0) {
        return Err(err);
    }
    ORDER.set((ids, pause)).map_err(|_| err)
}
fn selected(queue: &mut Plan, order: &[u32]) {
    let ranks: std::collections::HashMap<_, _> = order
        .iter()
        .copied()
        .enumerate()
        .rev()
        .map(|(i, id)| (id, i))
        .collect();
    queue.games.retain(|p| ranks.contains_key(&p.0));
    queue.games.sort_unstable_by_key(|p| ranks[&p.0]);
}
#[test]
fn selection_cannot_inject_or_duplicate() {
    let mut p = plan(
        [
            (12, Some(3)),
            (11, Some(1)),
            (13, None),
            (10, Some(1)),
            (14, Some(2)),
        ]
        .into_iter(),
        &HashSet::from([10]),
    );
    selected(&mut p, &[12, 11, 12, 10, 13, 99]);
    assert_eq!(p.games, [(12, 3), (11, 1)]);
}
pub fn connect() {
    UI.store(true, Ordering::Relaxed);
    std::thread::spawn(|| {
        for line in std::io::stdin().lines().map_while(|r| r.ok()) {
            if let Some(id) = line.strip_prefix("skip ").and_then(|v| v.parse().ok()) {
                SKIP.store(id, Ordering::Relaxed)
            } else {
                break;
            }
        }
        STOP.store(true, Ordering::Relaxed);
    });
}
fn event(data: serde_json::Value) {
    if UI.load(Ordering::Relaxed) {
        println!("{data}")
    }
}
pub fn scan_progress(index: u32, pages: u32) {
    event(json!({"type":"scan","index":index,"pages":pages}));
}

// Only an individually confirmed positive count belongs in the preview.
fn reconcile(queue: &mut Plan, id: u32, current: Option<u32>) {
    let Some(pos) = queue.games.iter().position(|g| g.0 == id) else {
        return;
    };
    match current {
        Some(0) => {
            queue.games.remove(pos);
        }
        Some(n) => {
            queue.games[pos].1 = n;
            queue
                .games
                .sort_unstable_by_key(|&(app, count)| (count, app));
        }
        None => {
            queue.unknown += 1;
            queue.games.remove(pos);
        }
    }
}

#[test]
fn first_badge_mismatch_does_not_invalidate_the_library() {
    let mut p = plan(
        [(7, Some(3)), (11, Some(4)), (12, Some(5))].into_iter(),
        &HashSet::new(),
    );
    reconcile(&mut p, 7, Some(6));
    assert_eq!(p.games, [(11, 4), (12, 5), (7, 6)]);
    reconcile(&mut p, 11, None);
    reconcile(&mut p, 12, Some(0));
    assert_eq!(p.games, [(7, 6)]);
    assert_eq!(p.unknown, 1);
}

pub fn retrying(seconds: u64) {
    event(json!({"type":"retry","seconds":seconds}));
}
pub fn report_error(error: &str) {
    let code = if error == "Saved Rust session unavailable." {
        "noSession"
    } else if error.contains("recovery") {
        "recoveryFailed"
    } else if error.contains("engine") {
        "lock"
    } else if error.contains("rate limit") {
        "slow"
    } else if error.contains("privacy") {
        "privacy"
    } else if error.contains("keyring") || error.contains("storage") {
        "vault"
    } else if error.contains("worker") || error.contains("previous game") {
        "worker"
    } else if error.contains("session") {
        "expired"
    } else {
        "failed"
    };
    let message = if error.contains("engine") {
        "Moteur déjà actif ou verrou indisponible."
    } else if error == "Saved Rust session unavailable." {
        "Aucune session mémorisée. Choisissez QR code Steam ou Saisie manuelle."
    } else if error.contains("keyring") || error.contains("storage") {
        "Coffre système indisponible. Déverrouillez-le ou utilisez une session temporaire."
    } else if error.contains("privacy") {
        "Confidentialité indisponible. Vérifiez la connexion à Steam avant de relancer."
    } else if error.contains("previous game") {
        "Steam suit encore le jeu précédent. La file a été arrêtée."
    } else if error.contains("worker") {
        "Processus Steam interrompu. Vérifiez le compte actif dans Steam."
    } else if error.contains("rate limit") {
        "Steam limite les requêtes. Réessayez plus tard."
    } else if error == "Stopped" {
        return;
    } else {
        "Vérifiez votre connexion et la session Steam sélectionnée."
    };
    event(json!({"type":"error","message":message,"code":code}));
}
pub fn start(source: Source, live: bool, minutes: u64, diagnose: bool) -> Result<()> {
    start_with(
        crate::auth::obtain(source)?,
        false,
        live,
        minutes,
        diagnose,
        Mode::Off,
    )
}
pub fn start_with(
    value: zeroize::Zeroizing<String>,
    remember: bool,
    live: bool,
    minutes: u64,
    diagnose: bool,
    mode: Mode,
) -> Result<()> {
    // Do not replace a saved session until the requested preview succeeds.
    let _lock = live.then(crate::guard::exclusive).transpose()?;
    let pending = remember.then(|| value.clone());
    let (web, items, _) = badges::scan_with(false, value, false)?;
    let private = privacy(&web)?;
    let mut unresolved = 0;
    let mut checked = 0;
    let mut missing = 0;
    let mut format = 0;
    let mut items = items;
    for (&id, b) in &mut items {
        if STOP.load(Ordering::Relaxed) {
            return Ok(());
        }
        if let Some(reason) = b.issue {
            if reason == "format" {
                format += 1
            } else {
                missing += 1
            }
            if !private.contains(&id) && diagnose {
                std::thread::sleep(Duration::from_millis(850));
                let (count, detail) = web.inspect(id)?;
                b.remaining = count;
                checked += 1;
                if b.remaining.is_none() {
                    unresolved += 1
                }
                println!(
                    "AppID {id}: list {reason}, individual {detail} {:?}",
                    b.remaining
                );
                event(
                    json!({"type":"diagnosis","id":id,"reason":reason,"detail":detail,"count":b.remaining}),
                );
            }
        }
    }
    println!(
        "Counters: {missing} missing or empty, {format} unexpected text. Individual checks {checked}, unresolved {unresolved}."
    );
    let active = crate::activity::active(&crate::activity::Monitor::default());
    let mut queue = plan(items.iter().map(|(&id, b)| (id, b.remaining)), &private);
    let initial = queue.games.len();
    queue
        .games
        .retain(|(id, _)| !active.as_ref().is_some_and(|a| a.contains(id)));
    let excluded = initial - queue.games.len();
    if !live
        && !diagnose
        && let Some(&(id, n)) = queue.games.first()
    {
        let current = web.count(id)?;
        println!(
            "Preview only. First AppID {id}: list {n}, individual badge {current:?}. No game started."
        );
        if current != Some(n) {
            reconcile(&mut queue, id, current);
            event(json!({"type":"verified","id":id,"expected":n,"count":current}));
        }
    }
    let running = active.as_ref().map(|a| a.len());
    println!("Other active games: {running:?}. Already running candidates skipped: {excluded}.");
    if UI.load(Ordering::Relaxed) {
        if let Some((ids, _)) = ORDER.get() {
            selected(&mut queue, ids);
        }
        let installed = crate::activity::installed();
        let games: Vec<_> = queue
            .games
            .iter()
            .map(|(id, count)| json!({"id":id,"installed":installed.as_ref().map(|set|set.contains(id)),"name":items[id].title,"count":count}))
            .collect();
        event(
            json!({"type":"plan","games":games,"private":queue.hidden,"unknown":queue.unknown,"running":running,"excluded":excluded,"missing":missing,"format":format}),
        );
    }
    let checkpoint = recovery_plan(mode, Store::Saved(web.id), &queue, live)?;
    let total: u64 = queue.games.iter().map(|(_, n)| u64::from(*n)).sum();
    println!(
        "Queue: {} games, {total} drops. Private with drops skipped: {}. Unknown counters skipped: {}. Timeout: {minutes} min.",
        queue.games.len(),
        queue.hidden,
        queue.unknown
    );
    if !live && !diagnose {
        if let Some(value) = pending
            && !STOP.load(Ordering::Relaxed)
        {
            crate::auth::save(&value)?;
        }
        return Ok(());
    }
    if !live {
        return Ok(());
    }
    run(&web, queue, Duration::from_secs(minutes * 60), checkpoint)
}

use crate::worker::{STOP, Worker};
use std::{sync::atomic::Ordering, time::Instant};

trait Engine {
    type Handle;
    fn prepare(&self) {}
    fn watch_activity(&self) -> bool {
        false
    }
    fn resume(&self) -> Result<bool> {
        Ok(true)
    }
    fn conflict(&self, _id: u32) -> bool {
        false
    }
    fn public(&self, id: u32) -> Result<bool>;
    fn count(&self, id: u32) -> Result<Option<u32>>;
    fn launch(&self, id: u32) -> Result<Option<Self::Handle>>;
    fn wait(&self, handle: &mut Self::Handle, delay: Duration) -> Result<bool>;
    fn now(&self) -> Duration;
    fn transition(&self) -> bool {
        true
    }
    fn occupied(&self, _id: u32) -> bool {
        false
    }
    fn cancelled(&self) -> bool {
        false
    }
}

struct Steam<'a>(&'a Web, Instant, crate::activity::Monitor);
impl Engine for Steam<'_> {
    type Handle = Worker;
    fn watch_activity(&self) -> bool {
        true
    }
    fn conflict(&self, id: u32) -> bool {
        ORDER.get().is_some_and(|(_, pause)| *pause)
            && crate::activity::active(&self.2)
                .is_some_and(|ids| ids.into_iter().any(|other| other != id))
    }
    fn resume(&self) -> Result<bool> {
        if self.conflict(0) {
            event(json!({"type":"paused"}));
            while self.conflict(0) {
                for _ in 0..20 {
                    if self.cancelled() {
                        return Ok(false);
                    }
                    std::thread::sleep(Duration::from_millis(250))
                }
            }
            event(json!({"type":"resumed"}));
        }
        Ok(!self.cancelled())
    }
    fn public(&self, id: u32) -> Result<bool> {
        Ok(!privacy(self.0)?.contains(&id))
    }
    fn count(&self, id: u32) -> Result<Option<u32>> {
        self.0.count(id)
    }
    fn transition(&self) -> bool {
        for _ in 0..12 {
            if self.cancelled() {
                return false;
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        true
    }
    fn occupied(&self, id: u32) -> bool {
        crate::activity::active(&self.2).is_some_and(|ids| ids.contains(&id))
    }
    fn launch(&self, id: u32) -> Result<Option<Worker>> {
        Worker::open(id, self.0.id)
    }
    fn now(&self) -> Duration {
        self.1.elapsed()
    }
    fn cancelled(&self) -> bool {
        STOP.load(Ordering::Relaxed)
    }
    fn wait(&self, handle: &mut Worker, delay: Duration) -> Result<bool> {
        let start = Instant::now();
        while start.elapsed() < delay {
            if SKIP.load(Ordering::Relaxed) != 0 {
                break;
            }
            if !handle.active()? {
                return Ok(false);
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        handle.active()
    }
}

fn run(web: &Web, queue: Plan, timeout: Duration, checkpoint: Option<Store>) -> Result<()> {
    if !UI.load(Ordering::Relaxed) {
        ctrlc::set_handler(|| STOP.store(true, Ordering::Relaxed))
            .map_err(|_| "Cannot install interrupt handler")?;
    }
    drive_with(
        &Steam(web, Instant::now(), crate::activity::Monitor::default()),
        queue,
        timeout,
        checkpoint,
    )
}

fn rate(count: u64, elapsed: Duration) -> f64 {
    if elapsed.is_zero() {
        0.0
    } else {
        count as f64 * 3600.0 / elapsed.as_secs_f64()
    }
}
// One pass only. Stalled games cannot cycle back into the queue until a new scan.
#[cfg(test)]
fn drive(engine: &impl Engine, queue: Plan, timeout: Duration) -> Result<()> {
    drive_with(engine, queue, timeout, None)
}
fn drive_with(
    engine: &impl Engine,
    queue: Plan,
    timeout: Duration,
    checkpoint: Option<Store>,
) -> Result<()> {
    let interval = (timeout / 3).clamp(Duration::from_secs(30), Duration::from_secs(300));
    let mut stalled = 0;
    let mut finished = 0;
    let mut previous = None;
    let mut active = Duration::ZERO;
    let mut drops = 0u64;
    let mut pending = std::collections::VecDeque::from(queue.games);
    let mut paused_stats = None;
    loop {
        // Persist only at game boundaries. Keep the current game on unexpected exit.
        if let Some(store) = checkpoint {
            store.save(pending.iter().map(|p| p.0).collect())?;
        }
        let Some((app, expected)) = pending.pop_front() else {
            break;
        };
        SKIP.store(0, Ordering::Relaxed);
        if engine.cancelled() {
            return Ok(());
        }
        if let Some(last) = previous.take() {
            event(json!({"type":"transition"}));
            if !engine.transition() {
                return Ok(());
            }
            if engine.occupied(last) {
                return Err("Steam still tracks the previous game. Queue stopped.");
            }
        }
        if !engine.resume()? {
            return Ok(());
        }
        let resume_stats = paused_stats.take();
        if engine.occupied(app) {
            event(json!({"type":"skip","id":app,"reason":"active"}));
            continue;
        }
        engine.prepare();
        let Some(mut cards) = engine.count(app)? else {
            event(json!({"type":"skip","id":app,"reason":"unknown"}));
            println!("AppID {app}: counter unavailable, skipped");
            continue;
        };
        if cards != expected {
            event(json!({"type":"mismatch","id":app,"expected":expected,"count":cards}));
        }
        if cards == 0 {
            event(json!({"type":"skip","id":app,"reason":"complete"}));
            continue;
        }
        if !engine.public(app)? {
            event(json!({"type":"skip","id":app,"reason":"private"}));
            println!("Skipped newly private game");
            continue;
        }
        if engine.cancelled() {
            return Ok(());
        }
        let Some(mut handle) = engine.launch(app)? else {
            event(json!({"type":"skip","id":app,"reason":"license"}));
            println!("AppID {app}: license unavailable, skipped");
            continue;
        };
        println!("AppID {app}: started with {cards} remaining");
        let start = engine.now();
        let (mut low, mut earned, prior, carried) =
            resume_stats.unwrap_or((cards, 0u64, Duration::ZERO, Duration::ZERO));
        // Only carry active time across an automatic pause if the badge still agrees.
        let mut changed = if cards == expected {
            start.saturating_sub(carried)
        } else {
            start
        };
        low = low.min(cards);
        event(json!({"type":"started","id":app,"count":cards,"idle":(start-changed).as_secs()}));
        loop {
            let elapsed = engine.now().saturating_sub(changed);
            let mut remaining = interval.min(timeout.saturating_sub(elapsed));
            loop {
                let slice =
                    if ORDER.get().is_some_and(|(_, pause)| *pause) && engine.watch_activity() {
                        remaining.min(Duration::from_secs(15))
                    } else {
                        remaining
                    };
                if !engine.wait(&mut handle, slice)? {
                    return Ok(());
                }
                remaining = remaining.saturating_sub(slice);
                if remaining.is_zero() || SKIP.load(Ordering::Relaxed) != 0 || engine.conflict(app)
                {
                    break;
                }
            }
            if SKIP.swap(0, Ordering::Relaxed) == app {
                event(json!({"type":"skip","id":app,"reason":"manual"}));
                break;
            }
            if engine.conflict(app) {
                let now = engine.now();
                paused_stats = Some((
                    low,
                    earned,
                    prior + now.saturating_sub(start),
                    now.saturating_sub(changed),
                ));
                pending.push_front((app, cards));
                event(json!({"type":"skip","id":app,"reason":"paused"}));
                break;
            }
            if !engine.public(app)? {
                event(json!({"type":"skip","id":app,"reason":"private"}));
                println!("Game became private. Rotating.");
                break;
            }
            let reading = engine.count(app)?;
            if !engine.wait(&mut handle, Duration::ZERO)? {
                return Ok(());
            }
            let Some(current) = reading else {
                event(json!({"type":"skip","id":app,"reason":"unknown"}));
                println!("AppID {app}: counter unavailable, rotating without marking stalled");
                break;
            };
            let now = engine.now();
            if current != cards {
                println!(
                    "AppID {app}: {cards} -> {current} after {} s",
                    now.saturating_sub(changed).as_secs()
                );
                let delta = u64::from(low.saturating_sub(current));
                low = low.min(current);
                drops += delta;
                earned += delta;
                cards = current;
                changed = now;
            }
            let elapsed = now.saturating_sub(start);
            let session = active + elapsed;
            println!(
                "Observed drops: {earned} this game ({:.2}/h), {drops} this pass ({:.2}/h)",
                rate(earned, prior + elapsed),
                rate(drops, session)
            );
            event(
                json!({"type":"reading","id":app,"count":cards,"idle":now.saturating_sub(changed).as_secs(),"earned":earned,"drops":drops,"rate":rate(drops,session),"gameRate":rate(earned,prior+elapsed)}),
            );
            if cards == 0 {
                finished += 1;
                break;
            }
            let idle = now.saturating_sub(changed);
            println!(
                "AppID {app}: {cards} remaining, unchanged for {} / {} s",
                idle.as_secs(),
                timeout.as_secs()
            );
            if idle >= timeout {
                stalled += 1;
                event(json!({"type":"stalled","id":app}));
                println!("AppID {app}: stalled, rotating.");
                break;
            }
        }
        active += engine.now().saturating_sub(start);
        drop(handle);
        previous = Some(app);
    }
    println!("Queue finished. Completed: {finished}. Stalled: {stalled}.");
    Ok(())
}
// Synthetic engine. No client, saved credentials, worker or network access.
struct Demo {
    clock: std::cell::Cell<Duration>,
    start: std::cell::Cell<Duration>,
    paced: bool,
}
impl Engine for Demo {
    type Handle = ();
    fn prepare(&self) {
        self.start.set(self.clock.get());
    }
    fn public(&self, id: u32) -> Result<bool> {
        Ok(id != 104)
    }
    fn count(&self, id: u32) -> Result<Option<u32>> {
        let step = (self.clock.get() - self.start.get()).as_secs() / 30;
        Ok(match id {
            101 => Some(4),
            102 => Some(5u32.saturating_sub(step as u32)),
            103 => Some(6),
            107..=111 => Some((id - 101).saturating_sub((step / 3) as u32)),
            _ => None,
        })
    }
    fn launch(&self, _: u32) -> Result<Option<()>> {
        self.start.set(self.clock.get());
        Ok(Some(()))
    }
    fn now(&self) -> Duration {
        self.clock.get()
    }
    fn cancelled(&self) -> bool {
        STOP.load(Ordering::Relaxed)
    }
    fn wait(&self, _: &mut (), delay: Duration) -> Result<bool> {
        if self.paced && !delay.is_zero() {
            for _ in 0..8 {
                if self.cancelled() {
                    return Ok(false);
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
        self.clock.set(self.now() + delay);
        Ok(!self.cancelled())
    }
}
pub fn simulate(live: bool, minutes: u64, desktop: bool, mode: Mode) -> Result<()> {
    let demo = Demo {
        clock: Default::default(),
        start: Default::default(),
        paced: desktop,
    };
    let mut queue = plan(
        [
            (101, Some(4)),
            (102, Some(5)),
            (103, Some(6)),
            (104, Some(2)),
            (105, None),
            (106, Some(0)),
            (107, Some(6)),
            (108, Some(7)),
            (109, Some(8)),
            (110, Some(9)),
            (111, Some(10)),
        ]
        .into_iter(),
        &HashSet::from([104]),
    );
    if let Some((ids, _)) = ORDER.get() {
        selected(&mut queue, ids);
    }
    let games: Vec<_> = queue
        .games
        .iter()
        .map(|&(id, count)| {
            let name = match id {
                101 => "Solar Drift",
                102 => "Skyline Valley",
                103 => "Paper Trails",
                107 => "Midnight Express",
                108 => "Blue Hour",
                109 => "Northwind",
                110 => "The Silent Islands",
                _ => "Last Light",
            };
            json!({"id":id,"count":count,"name":name,"installed":matches!(id,101|107|109|111)})
        })
        .collect();
    event(
        json!({"type":"plan","games":games,"private":queue.hidden,"unknown":queue.unknown,"running":0,"excluded":0}),
    );
    let checkpoint = recovery_plan(mode, Store::Demo, &queue, live)?;
    if live {
        drive_with(&demo, queue, Duration::from_secs(minutes * 60), checkpoint)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        cell::{Cell, RefCell},
        rc::Rc,
    };
    #[test]
    fn privacy_requires_a_known_response() {
        assert_eq!(
            private_ids(br#"{"response":{"private_apps":{"appids":[42,42]}}}"#),
            Ok(HashSet::from([42]))
        );
        assert!(
            private_ids(br#"{"response":{"private_apps":{}}}"#)
                .unwrap()
                .is_empty()
        );
        for body in [
            r#"{}"#,
            r#"{"response":{}}"#,
            r#"{"response":{"private_apps":{"appids":[0]}}}"#,
            r#"{"response":{"private_apps":{"appids":["1"]}}}"#,
        ] {
            assert!(private_ids(body.as_bytes()).is_err())
        }
    }
    #[test]
    fn skip_hidden_unknown_and_completed() {
        let queue = plan(
            [
                (1, Some(4)),
                (2, Some(1)),
                (3, Some(0)),
                (4, None),
                (5, Some(3)),
            ]
            .into_iter(),
            &HashSet::from([1]),
        );
        assert_eq!((queue.hidden, queue.unknown), (1, 1));
        assert_eq!(queue.games, [(2, 1), (5, 3)]);
    }

    #[test]
    fn large_library_and_virtual_day() {
        let queue = plan(
            (1..=10000).map(|id| (id, Some(id % 7))),
            &HashSet::from([1, 2]),
        );
        assert_eq!(queue.games.len(), 10000 - 1428 - 2);
        assert!(
            queue
                .games
                .windows(2)
                .all(|p| (p[0].1, p[0].0) < (p[1].1, p[1].0))
        );
        let demo = Demo {
            clock: Default::default(),
            start: Default::default(),
            paced: false,
        };
        drive(&demo, games(&[101, 102]), Duration::from_secs(86400)).unwrap();
        assert_eq!(demo.now().as_secs(), 86400 + 300);
    }
    struct Handle(Rc<Cell<bool>>);
    impl Drop for Handle {
        fn drop(&mut self) {
            self.0.set(false)
        }
    }
    #[derive(Default)]
    struct Fake {
        seconds: Cell<u64>,
        running: Rc<Cell<bool>>,
        starts: RefCell<Vec<(u32, u64)>>,
        fail_privacy: bool,
        gap: u64,
        lingering: bool,
        other_game: bool,
    }
    impl Engine for Fake {
        type Handle = Handle;
        fn conflict(&self, _: u32) -> bool {
            self.other_game && self.seconds.get() == 60
        }
        fn resume(&self) -> Result<bool> {
            if self.conflict(0) {
                assert!(!self.running.get());
                self.seconds.set(660);
            }
            Ok(true)
        }
        fn transition(&self) -> bool {
            assert!(!self.running.get());
            self.seconds.set(self.seconds.get() + self.gap);
            true
        }
        fn occupied(&self, id: u32) -> bool {
            id == 10 || (self.lingering && !self.starts.borrow().is_empty())
        }
        fn public(&self, id: u32) -> Result<bool> {
            if self.fail_privacy && self.running.get() {
                return Err(PRIVACY);
            }
            Ok(id != 9 && !(id == 8 && self.running.get()))
        }
        fn count(&self, id: u32) -> Result<Option<u32>> {
            Ok(match id {
                1 if self.seconds.get() >= 60 => Some(3),
                2 if self.running.get() => Some(0),
                3 if self.running.get() => None,
                _ => Some(4),
            })
        }
        fn launch(&self, id: u32) -> Result<Option<Handle>> {
            assert!(!self.running.replace(true));
            self.starts.borrow_mut().push((id, self.seconds.get()));
            Ok(Some(Handle(self.running.clone())))
        }
        fn now(&self) -> Duration {
            Duration::from_secs(self.seconds.get())
        }
        fn wait(&self, _: &mut Handle, d: Duration) -> Result<bool> {
            self.seconds.set(self.seconds.get() + d.as_secs());
            assert!(self.seconds.get() < 20000);
            Ok(true)
        }
    }
    fn games(ids: &[u32]) -> Plan {
        Plan {
            games: ids.iter().map(|&id| (id, 4)).collect(),
            ..Plan::default()
        }
    }
    #[test]
    fn handover_and_active_game_exclusion() {
        let fake = Fake {
            gap: 3,
            ..Fake::default()
        };
        drive(&fake, games(&[10, 4, 2]), Duration::from_secs(180)).unwrap();
        assert_eq!(*fake.starts.borrow(), [(4, 0), (2, 183)]);
        let busy = Fake {
            gap: 3,
            lingering: true,
            ..Fake::default()
        };
        assert!(drive(&busy, games(&[4, 2]), Duration::from_secs(180)).is_err());
        assert_eq!(busy.starts.borrow().len(), 1);
    }
    #[test]
    fn pause_preserves_active_time_only_while_count_is_unchanged() {
        // After 60 seconds of play and a 10 minute pause, only 120 active seconds remain.
        for (id, next) in [(4, 780), (1, 840)] {
            let engine = Fake {
                other_game: true,
                ..Fake::default()
            };
            drive(&engine, games(&[id, 2]), Duration::from_secs(180)).unwrap();
            assert_eq!(*engine.starts.borrow(), [(id, 0), (id, 660), (2, next)]);
        }
    }
    #[test]
    fn rates_use_active_seconds() {
        assert_eq!(rate(0, Duration::ZERO), 0.);
        assert_eq!(rate(2, Duration::from_secs(1800)), 4.);
    }
    #[test]
    fn default_two_hour_rotation() {
        let e = Fake::default();
        drive(&e, games(&[4, 2]), Duration::from_secs(7200)).unwrap();
        assert_eq!(*e.starts.borrow(), [(4, 0), (2, 7200)]);
        assert!(!e.running.get());
    }
    #[test]
    fn three_minutes_reset_on_drop_and_rotate_once() {
        let e = Fake::default();
        drive(&e, games(&[4, 1, 2]), Duration::from_secs(180)).unwrap();
        assert_eq!(*e.starts.borrow(), [(4, 0), (1, 180), (2, 360)]);
        assert_eq!(e.seconds.get(), 420);
        let reset = Fake::default();
        drive(&reset, games(&[1, 2]), Duration::from_secs(180)).unwrap();
        assert_eq!(*reset.starts.borrow(), [(1, 0), (2, 240)]);
    }
    #[test]
    fn changing_privacy_and_missing_counters() {
        let e = Fake::default();
        drive(&e, games(&[9, 8, 3, 2]), Duration::from_secs(180)).unwrap();
        assert_eq!(*e.starts.borrow(), [(8, 0), (3, 60), (2, 120)]);
    }
    #[test]
    fn privacy_failure_releases_worker_and_stops() {
        let e = Fake {
            fail_privacy: true,
            ..Fake::default()
        };
        assert_eq!(
            drive(&e, games(&[4, 2]), Duration::from_secs(180)),
            Err(PRIVACY)
        );
        assert!(!e.running.get());
        assert_eq!(e.starts.borrow().len(), 1);
    }
}
