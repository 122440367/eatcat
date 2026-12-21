use std::path::Path;
use std::process::Command;

use eatcat::{
    EndReason, GameConfig, GameError, GameSession, GameStatus, KeyBindings, Lane, Pattern,
    PatternGenerator, ScoreVerdict,
};

#[test]
fn legacy_dom_abi_is_preserved() {
    assert!(Path::new("index.html").exists());
    assert!(Path::new("static/index.js").exists());
    assert!(Path::new("static/index.css").exists());
}

#[test]
fn all_builtin_pattern_presets_parse_and_roundtrip() {
    for preset in ["0", "5", "56", "2", "23", "123432", "566"] {
        let parsed = Pattern::parse(preset).expect("preset should parse");
        assert_eq!(parsed.to_string(), preset);
    }
    assert_eq!(Pattern::parse(""), Err(GameError::EmptyPattern));
    assert_eq!(
        Pattern::parse("129"),
        Err(GameError::InvalidPatternSymbol('9'))
    );
}

#[test]
fn no_jack_pattern_never_repeats_consecutive_lanes() {
    let mut gen = PatternGenerator::new(Pattern::parse("5").unwrap(), 42);
    let mut prev = gen.next_lane();
    for _ in 0..500 {
        let next = gen.next_lane();
        assert_ne!(next, prev, "RandomNoJack produced a jack");
        prev = next;
    }
}

#[test]
fn staircase_and_jack_patterns_are_exact() {
    let mut stair = PatternGenerator::new(Pattern::parse("123432").unwrap(), 1);
    let lanes: Vec<Lane> = (0..8).map(|_| stair.next_lane()).collect();
    assert_eq!(
        lanes,
        vec![
            Lane::One,
            Lane::Two,
            Lane::Three,
            Lane::Four,
            Lane::Three,
            Lane::Two,
            Lane::One,
            Lane::Two,
        ]
    );

    let mut jack = PatternGenerator::new(Pattern::parse("2").unwrap(), 1);
    for _ in 0..10 {
        assert_eq!(jack.next_lane(), Lane::Two);
    }
}

#[test]
fn key_bindings_validate_and_resolve_case_insensitively() {
    let bindings = KeyBindings::parse("ASDF").unwrap();
    assert_eq!(bindings.resolve('a'), Some(Lane::One));
    assert_eq!(bindings.resolve('S'), Some(Lane::Two));
    assert_eq!(bindings.resolve('d'), Some(Lane::Three));
    assert_eq!(bindings.resolve('F'), Some(Lane::Four));
    assert_eq!(bindings.resolve('x'), None);

    assert!(KeyBindings::parse("dfj").is_err());
    assert!(KeyBindings::parse("ddjk").is_err());
    assert!(KeyBindings::parse("1234").is_err());
}

#[test]
fn session_handles_scoring_wrong_lane_and_timeout() {
    let config = GameConfig::new(
        KeyBindings::default(),
        20,
        Pattern::parse("123432").unwrap(),
    )
    .unwrap();
    let mut session = GameSession::new(config, 7);
    assert_eq!(session.status(), GameStatus::Idle);

    // Wrong tap while Idle does not end the game.
    assert_eq!(session.press_lane(Lane::Four), Ok(()));
    assert_eq!(session.status(), GameStatus::Idle);

    // Correct hit starts the session.
    assert_eq!(session.press_key('d'), Ok(()));
    assert_eq!(session.status(), GameStatus::Playing);
    assert_eq!(session.score(), 1);

    // Wrong hit while Playing ends the game cleanly via typed error.
    let err = session.press_key('k').unwrap_err();
    assert_eq!(
        err,
        GameError::GameAlreadyOver(EndReason::WrongLane {
            expected: Lane::Two,
            pressed: Lane::Four,
        })
    );
    assert!(matches!(
        session.status(),
        GameStatus::GameOver(EndReason::WrongLane { .. })
    ));

    // Timeout ends an active session.
    let mut timed = GameSession::new(GameConfig::default(), 7);
    timed.press_lane(timed.next_lane()).unwrap();
    timed.tick_secs(20);
    assert_eq!(timed.status(), GameStatus::GameOver(EndReason::TimeUp));
}

#[test]
fn score_verdicts_match_legacy_thresholds() {
    let mut session = GameSession::new(
        GameConfig::new(KeyBindings::default(), 2, Pattern::parse("1").unwrap()).unwrap(),
        1,
    );
    assert_eq!(session.verdict(2_000), ScoreVerdict::KeepGoing);
    assert!(matches!(
        session.verdict(6_000),
        ScoreVerdict::Invalidated { .. }
    ));

    for _ in 0..10 {
        session.press_lane(Lane::One).unwrap();
    }
    assert_eq!(session.verdict(2_000), ScoreVerdict::RisingStar);

    for _ in 0..5 {
        session.press_lane(Lane::One).unwrap();
    }
    assert_eq!(session.verdict(2_000), ScoreVerdict::Impressive);

    for _ in 0..5 {
        session.press_lane(Lane::One).unwrap();
    }
    assert_eq!(session.verdict(2_000), ScoreVerdict::Legendary);

    session.press_lane(Lane::One).unwrap();
    assert_eq!(session.verdict(2_000), ScoreVerdict::Alien);
}

#[test]
fn cli_demo_and_error_handling() {
    let output = Command::new(env!("CARGO_BIN_EXE_eatcat"))
        .args(["--pattern", "123432", "--time", "10", "--demo"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("score=8"));
    assert!(stdout.contains("pattern=123432"));

    for bad_args in [
        ["--pattern", "invalid"],
        ["--keys", "aaaa"],
        ["--time", "0"],
        ["--unknown", "flag"],
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_eatcat"))
            .args(bad_args)
            .output()
            .unwrap();
        assert!(!out.status.success());
    }
}
