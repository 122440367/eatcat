#![forbid(unsafe_code)]

use std::env;
use std::io::{self, Write};
use std::process::ExitCode;

use eatcat::{
    GameConfig, GameError, GameSession, KeyBindings, Lane, Pattern, DEFAULT_TIME_LIMIT_SECS,
};

fn parse_args<I>(args: I) -> Result<(GameConfig, u64, bool), GameError>
where
    I: IntoIterator<Item = String>,
{
    let mut keys = KeyBindings::default();
    let mut time_limit_secs = DEFAULT_TIME_LIMIT_SECS;
    let mut pattern = Pattern::default();
    let mut seed = 0xCA75_1234_u64;
    let mut demo = false;

    let mut iter = args.into_iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--keys" => {
                let raw = iter
                    .next()
                    .ok_or_else(|| GameError::InvalidArgument("--keys requires a value".into()))?;
                keys = KeyBindings::parse(&raw)?;
            }
            "--time" => {
                let raw = iter
                    .next()
                    .ok_or_else(|| GameError::InvalidArgument("--time requires a value".into()))?;
                time_limit_secs = raw
                    .parse::<u64>()
                    .map_err(|_| GameError::InvalidArgument(format!("invalid --time '{raw}'")))?;
            }
            "--pattern" => {
                let raw = iter.next().ok_or_else(|| {
                    GameError::InvalidArgument("--pattern requires a value".into())
                })?;
                pattern = Pattern::parse(&raw)?;
            }
            "--seed" => {
                let raw = iter
                    .next()
                    .ok_or_else(|| GameError::InvalidArgument("--seed requires a value".into()))?;
                seed = raw
                    .parse::<u64>()
                    .map_err(|_| GameError::InvalidArgument(format!("invalid --seed '{raw}'")))?;
            }
            "--demo" => {
                demo = true;
            }
            other => {
                return Err(GameError::InvalidArgument(format!(
                    "unknown flag '{other}'"
                )));
            }
        }
    }

    Ok((GameConfig::new(keys, time_limit_secs, pattern)?, seed, demo))
}

fn render_row(lane: Lane, keys: [char; 4]) -> String {
    let mut row = String::from("|");
    for (idx, key) in keys.iter().enumerate() {
        if idx == lane.as_index() {
            row.push_str(&format!(" [{key}] |"));
        } else {
            row.push_str("  .  |");
        }
    }
    row
}

fn run() -> Result<(), GameError> {
    let (config, seed, demo) = parse_args(env::args().skip(1))?;
    let mut session = GameSession::new(config, seed);
    let keys = session.config().key_bindings.keys();

    if demo {
        for _ in 0..8 {
            let target = session.next_lane();
            println!("{}", render_row(target, keys));
            session.press_lane(target)?;
        }
        session.tick_secs(session.config().time_limit_secs);
        let verdict = session.verdict(session.config().time_limit_secs * 1_000);
        println!(
            "score={} kps={:.2} pattern={} verdict={}",
            session.score(),
            session.kps(),
            session.config().pattern,
            verdict.message()
        );
        return Ok(());
    }

    println!(
        "EatCat (Rust Edition) — keys: {} | time: {}s | pattern: {}",
        session.config().key_bindings,
        session.config().time_limit_secs,
        session.config().pattern
    );
    println!("Type one bound key per line (or 'q' to quit):");

    let stdin = io::stdin();
    let mut input = String::new();
    loop {
        println!("{}", render_row(session.next_lane(), keys));
        print!("> ");
        let _ = io::stdout().flush();
        input.clear();
        let Ok(bytes) = stdin.read_line(&mut input) else {
            break;
        };
        if bytes == 0 {
            break;
        }
        let trimmed = input.trim();
        if trimmed == "q" {
            break;
        }
        let Some(ch) = trimmed.chars().next() else {
            continue;
        };
        if let Err(err) = session.press_key(ch) {
            eprintln!("error: {err}");
            break;
        }
    }

    session.tick_secs(session.config().time_limit_secs);
    let verdict = session.verdict(session.config().time_limit_secs * 1_000);
    println!("score={} verdict={}", session.score(), verdict.message());
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("eatcat: {err}");
            ExitCode::FAILURE
        }
    }
}
