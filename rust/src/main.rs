mod auth;
use auth::Source;
mod badges;
mod game;
use std::{process::ExitCode, time::Duration};

type Result<T> = std::result::Result<T, &'static str>;
const USAGE: &str = "idle-master-cli (check-steam | badges) [--desktop | --prompt] [--remember] [--summary] | forget | test-game <AppID> [seconds: 1..900, default 60]";

#[derive(Debug, PartialEq)]
enum Command {
    Help,
    Web {
        check: bool,
        source: Source,
        remember: bool,
        summary: bool,
    },
    Forget,
    Test(u32, Duration),
}

fn parse(args: &[&str]) -> Result<Command> {
    match args {
        [] | ["--help" | "-h"] => Ok(Command::Help),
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
    match parse(&args.iter().map(String::as_str).collect::<Vec<_>>())? {
        Command::Help => println!("{USAGE}"),
        Command::Web {
            check,
            source,
            remember,
            summary,
        } => badges::fetch(check, source, remember, summary)?,
        Command::Forget => {
            auth::forget()?;
            println!("Rust session cleared.");
        }
        Command::Test(id, duration) => game::test(id, duration)?,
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
