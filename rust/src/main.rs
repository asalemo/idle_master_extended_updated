mod badges;
mod game;
use std::{process::ExitCode, time::Duration};

type Result<T> = std::result::Result<T, &'static str>;
const USAGE: &str =
    "idle-master-cli check-steam | badges | test-game <AppID> [seconds: 1..900, default 60]";

#[derive(Debug, PartialEq)]
enum Command {
    Help,
    Check,
    Badges,
    Test(u32, Duration),
}

fn parse(args: &[&str]) -> Result<Command> {
    match args {
        [] | ["--help" | "-h"] => Ok(Command::Help),
        ["check-steam" | "--check-steam"] => Ok(Command::Check),
        ["badges"] => Ok(Command::Badges),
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
        Command::Check => badges::fetch(true)?,
        Command::Badges => badges::fetch(false)?,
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
