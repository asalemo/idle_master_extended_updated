mod activity;
mod auth;
mod guard;
mod recovery;
use auth::Source;
mod badges;
mod game;
mod queue;
mod worker;
use std::{process::ExitCode, time::Duration};

type Result<T> = std::result::Result<T, &'static str>;
const USAGE: &str = "idle-master-cli simulate | (check-steam | badges) [--desktop | --prompt] [--remember] [--summary] | queue [--desktop | --prompt] [--run] [--minutes 1..1440] | diagnose [--desktop | --prompt] | forget | test-game <AppID> [seconds: 1..900, default 60]";

#[derive(Debug, PartialEq)]
enum Command {
    Help,
    Web {
        check: bool,
        source: Source,
        remember: bool,
        summary: bool,
    },
    Queue(Source, bool, u64),
    Forget,
    Test(u32, Duration),
}

fn parse(args: &[&str]) -> Result<Command> {
    match args {
        [] | ["--help" | "-h"] => Ok(Command::Help),
        ["queue", flags @ ..] => {
            let mut source = Source::Auto;
            let mut live = false;
            let mut minutes = None;
            let mut it = flags.iter();
            while let Some(&flag) = it.next() {
                match flag {
                    "--desktop" if source == Source::Auto => source = Source::Desktop,
                    "--prompt" if source == Source::Auto => source = Source::Prompt,
                    "--run" if !live => live = true,
                    "--minutes" if minutes.is_none() => {
                        minutes = Some(
                            it.next()
                                .and_then(|s| s.parse::<u64>().ok())
                                .filter(|n| (1..=1440).contains(n))
                                .ok_or(USAGE)?,
                        )
                    }
                    _ => return Err(USAGE),
                }
            }
            Ok(Command::Queue(source, live, minutes.unwrap_or(120)))
        }
        ["forget"] => Ok(Command::Forget),
        [
            name @ ("check-steam" | "--check-steam" | "badges"),
            flags @ ..,
        ] => {
            let mut source = Source::Auto;
            let mut remember = false;
            let mut summary = false;
            for flag in flags {
                match *flag {
                    "--desktop" if source == Source::Auto => source = Source::Desktop,
                    "--prompt" if source == Source::Auto => source = Source::Prompt,
                    "--remember" if !remember => remember = true,
                    "--summary" if !summary && *name == "badges" => summary = true,
                    _ => return Err(USAGE),
                }
            }
            Ok(Command::Web {
                check: *name != "badges",
                source,
                remember,
                summary,
            })
        }
        ["test-game", id, rest @ ..] if rest.len() <= 1 => {
            let id = id
                .parse::<u32>()
                .ok()
                .filter(|n| *n > 0)
                .ok_or("Invalid AppID")?;
            let secs = rest
                .first()
                .unwrap_or(&"60")
                .parse::<u64>()
                .ok()
                .filter(|s| (1..=900).contains(s))
                .ok_or("Invalid duration (1..900 seconds)")?;
            Ok(Command::Test(id, Duration::from_secs(secs)))
        }
        _ => Err(USAGE),
    }
}

fn run() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args == ["__bench"] {
        return badges::benchmark();
    }
    if args == ["simulate"] {
        return queue::simulate(true, 3, false, recovery::Mode::Off);
    }
    if args == ["__queue-worker"] {
        return worker::serve();
    }
    if args.first().is_some_and(|s| s == "__desktop") {
        let [_, action, delay, source, flags @ ..] = args.as_slice() else {
            return Err(USAGE);
        };
        let minutes = delay
            .parse::<u64>()
            .ok()
            .filter(|n| (1..=1440).contains(n))
            .ok_or(USAGE)?;
        let mode = recovery::parse(flags, source, action)?;
        if action == "discard" {
            if source == "demo" {
                return recovery::Store::Demo.clear();
            }
            let _guard = guard::exclusive()?;
            return recovery::Store::Saved(0).clear();
        }
        if !matches!(action.as_str(), "preview" | "run" | "diagnose") {
            return Err(USAGE);
        }
        if action == "run" {
            queue::configure()?;
        }
        if source == "demo" {
            queue::connect();
            let result = queue::simulate(action == "run", minutes, true, mode);
            if let Err(message) = result {
                queue::report_error(message)
            }
            return result;
        }
        let input = match source.as_str() {
            "rust" => auth::obtain(Source::Saved),
            "desktop" => auth::obtain(Source::Desktop),
            "manual" => auth::from_pipe(std::io::stdin().lock()),
            "remember" if action == "preview" => auth::from_pipe(std::io::stdin().lock()),
            _ => return Err(USAGE),
        };
        queue::connect();
        let result = input.and_then(|value| {
            queue::start_with(
                value,
                source == "remember",
                action == "run",
                minutes,
                action == "diagnose",
                mode,
            )
        });
        if let Err(message) = result {
            queue::report_error(message)
        }
        return result;
    }
    if args.first().is_some_and(|s| s == "diagnose") {
        let source = match &args[1..] {
            [] => Source::Auto,
            [s] if s == "--prompt" => Source::Prompt,
            [s] if s == "--desktop" => Source::Desktop,
            _ => return Err(USAGE),
        };
        return queue::start(source, false, 120, true);
    }
    match parse(&args.iter().map(String::as_str).collect::<Vec<_>>())? {
        Command::Help => println!("{USAGE}"),
        Command::Web {
            check,
            source,
            remember,
            summary,
        } => badges::fetch(check, source, remember, summary)?,
        Command::Queue(source, live, minutes) => queue::start(source, live, minutes, false)?,
        Command::Forget => {
            let _guard = guard::exclusive()?;
            auth::forget()?;
            recovery::Store::Saved(0).clear()?;
            println!("Rust session cleared.");
        }
        Command::Test(id, duration) => {
            let _lock = guard::exclusive()?;
            game::test(id, duration)?
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

#[test]
fn single_game_only() {
    assert_eq!(
        parse(&["test-game", "397270"]),
        Ok(Command::Test(397270, Duration::from_secs(60)))
    );
    for args in [
        &["test-game", "0"][..],
        &["test-game", "1", "0"],
        &["test-game", "1", "901"],
        &["test-game", "1", "2", "3"],
        &["badges", "secret"],
    ] {
        assert!(parse(args).is_err());
    }
}

#[test]
fn remember_is_explicit() {
    assert_eq!(
        parse(&["badges", "--desktop", "--summary"]),
        Ok(Command::Web {
            check: false,
            source: Source::Desktop,
            remember: false,
            summary: true
        })
    );
    assert!(parse(&["badges", "--desktop", "--prompt"]).is_err());
    assert!(parse(&["forget", "--desktop"]).is_err());
    assert_eq!(
        parse(&["check-steam", "--prompt", "--remember"]),
        Ok(Command::Web {
            check: true,
            source: Source::Prompt,
            remember: true,
            summary: false
        })
    );
}
#[test]
fn preview_by_default() {
    assert_eq!(
        parse(&["queue", "--desktop"]),
        Ok(Command::Queue(Source::Desktop, false, 120))
    );
    assert_eq!(
        parse(&["queue", "--run", "--minutes", "3"]),
        Ok(Command::Queue(Source::Auto, true, 3))
    );
    for n in ["0", "1441", "-1", "bad"] {
        assert!(parse(&["queue", "--minutes", n]).is_err());
    }
}
