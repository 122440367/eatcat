//! EatCat (吃掉小猫猫), now memory-safe and completely free of `eval()`.

#![forbid(unsafe_code)]

pub mod pattern;

use std::collections::VecDeque;
use std::fmt;

pub use pattern::{Lane, Pattern, PatternGenerator, PatternSymbol, Rng};

/// Default time limit in seconds (matches `__Time = 20` in `static/index.js`).
pub const DEFAULT_TIME_LIMIT_SECS: u64 = 20;

/// Allowed clock drift tolerance in milliseconds before a run is flagged as invalidated.
pub const CLOCK_DEVIATION_TOLERANCE_MS: u64 = 3_000;

/// Number of upcoming rows kept visible in the viewport.
pub const VISIBLE_ROWS: usize = 4;

/// Typed errors returned across configuration, input parsing, and gameplay evaluation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GameError {
    /// The provided pattern string was empty.
    EmptyPattern,
    /// A pattern string contained an unsupported symbol.
    InvalidPatternSymbol(char),
    /// Key bindings must be four distinct ASCII alphabetic characters.
    InvalidKeyBindings(String),
    /// The configured time limit must be greater than zero seconds.
    InvalidTimeLimit(u64),
    /// A pressed key is not bound to any lane.
    UnboundKey(char),
    /// An input was supplied after the game already ended.
    GameAlreadyOver(EndReason),
    /// Invalid command-line argument.
    InvalidArgument(String),
}

impl fmt::Display for GameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyPattern => write!(f, "pattern must not be empty"),
            Self::InvalidPatternSymbol(ch) => {
                write!(f, "invalid pattern symbol '{ch}'; expected '0'..'6'")
            }
            Self::InvalidKeyBindings(raw) => {
                write!(
                    f,
                    "invalid key bindings '{raw}'; expected 4 distinct ASCII letters"
                )
            }
            Self::InvalidTimeLimit(secs) => {
                write!(f, "invalid time limit {secs}; expected at least 1 second")
            }
            Self::UnboundKey(ch) => write!(f, "key '{ch}' is not bound to any lane"),
            Self::GameAlreadyOver(reason) => write!(f, "game is already over ({reason})"),
            Self::InvalidArgument(arg) => write!(f, "invalid argument: {arg}"),
        }
    }
}

impl std::error::Error for GameError {}

/// Case-insensitive bindings mapping four distinct ASCII letters to [`Lane`]s.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyBindings {
    keys: [char; 4],
}

impl KeyBindings {
    /// Parses four distinct ASCII letters (e.g. `"dfjk"` or `"DFJK"`).
    pub fn parse(raw: &str) -> Result<Self, GameError> {
        let chars: Vec<char> = raw.chars().map(|c| c.to_ascii_lowercase()).collect();
        if chars.len() != 4 || !chars.iter().all(|c| c.is_ascii_alphabetic()) {
            return Err(GameError::InvalidKeyBindings(raw.to_string()));
        }
        for i in 0..4 {
            for j in (i + 1)..4 {
                if chars[i] == chars[j] {
                    return Err(GameError::InvalidKeyBindings(raw.to_string()));
                }
            }
        }
        Ok(Self {
            keys: [chars[0], chars[1], chars[2], chars[3]],
        })
    }

    /// Resolves a pressed key character to its mapped [`Lane`], if any.
    pub fn resolve(self, ch: char) -> Option<Lane> {
        let lower = ch.to_ascii_lowercase();
        self.keys
            .iter()
            .position(|&k| k == lower)
            .map(Lane::from_index)
    }

    /// Returns the bound key characters in lane order.
    pub fn keys(self) -> [char; 4] {
        self.keys
    }
}

impl Default for KeyBindings {
    fn default() -> Self {
        Self {
            keys: ['d', 'f', 'j', 'k'],
        }
    }
}

impl fmt::Display for KeyBindings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for ch in self.keys {
            write!(f, "{ch}")?;
        }
        Ok(())
    }
}

/// Validated game configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameConfig {
    pub key_bindings: KeyBindings,
    pub time_limit_secs: u64,
    pub pattern: Pattern,
}

impl GameConfig {
    /// Validates and constructs a new [`GameConfig`].
    pub fn new(
        key_bindings: KeyBindings,
        time_limit_secs: u64,
        pattern: Pattern,
    ) -> Result<Self, GameError> {
        if time_limit_secs == 0 {
            return Err(GameError::InvalidTimeLimit(time_limit_secs));
        }
        Ok(Self {
            key_bindings,
            time_limit_secs,
            pattern,
        })
    }
}

impl Default for GameConfig {
    fn default() -> Self {
        Self {
            key_bindings: KeyBindings::default(),
            time_limit_secs: DEFAULT_TIME_LIMIT_SECS,
            pattern: Pattern::default(),
        }
    }
}

/// Why a game session ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndReason {
    WrongLane { expected: Lane, pressed: Lane },
    TimeUp,
}

impl fmt::Display for EndReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WrongLane { expected, pressed } => {
                write!(f, "expected lane {:?}, got {:?}", expected, pressed)
            }
            Self::TimeUp => write!(f, "time up"),
        }
    }
}

/// Current lifecycle state of a [`GameSession`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameStatus {
    Idle,
    Playing,
    GameOver(EndReason),
}

/// End-of-game evaluation mirroring `shareText()` in `static/index.js`.
#[derive(Debug, Clone, PartialEq)]
pub enum ScoreVerdict {
    Invalidated { overtime_secs: f64 },
    KeepGoing,
    RisingStar,
    Impressive,
    Legendary,
    Alien,
}

impl ScoreVerdict {
    /// Returns the original EatCat Chinese feedback message for this verdict.
    pub fn message(&self) -> String {
        match self {
            Self::Invalidated { overtime_secs } => {
                format!("实际时间比设置时间多了{overtime_secs:.2}秒，本次成绩作废哦！")
            }
            Self::KeepGoing => "加油！我相信您可以的！".to_string(),
            Self::RisingStar => "^_^ 加把劲，底力大王就是您！".to_string(),
            Self::Impressive => "您！".to_string(),
            Self::Legendary => "太 您 了！".to_string(),
            Self::Alien => "您是外星人嘛？".to_string(),
        }
    }
}

/// Memory-safe state machine replacing the global mutable variables in `static/index.js`.
#[derive(Debug, Clone)]
pub struct GameSession {
    config: GameConfig,
    generator: PatternGenerator,
    upcoming: VecDeque<Lane>,
    status: GameStatus,
    score: u64,
    remaining_secs: u64,
}

impl GameSession {
    /// Creates a fresh session using the provided config and deterministic PRNG seed.
    pub fn new(config: GameConfig, seed: u64) -> Self {
        let mut generator = PatternGenerator::new(config.pattern.clone(), seed);
        let mut upcoming = VecDeque::with_capacity(VISIBLE_ROWS);
        for _ in 0..VISIBLE_ROWS {
            upcoming.push_back(generator.next_lane());
        }
        let remaining_secs = config.time_limit_secs;
        Self {
            config,
            generator,
            upcoming,
            status: GameStatus::Idle,
            score: 0,
            remaining_secs,
        }
    }

    /// Returns the active configuration.
    pub fn config(&self) -> &GameConfig {
        &self.config
    }

    /// Returns the current lifecycle status.
    pub fn status(&self) -> GameStatus {
        self.status
    }

    /// Returns the current score (number of cats eaten).
    pub fn score(&self) -> u64 {
        self.score
    }

    /// Returns the remaining seconds on the countdown timer.
    pub fn remaining_secs(&self) -> u64 {
        self.remaining_secs
    }

    /// Returns the next lane the player is expected to press.
    pub fn next_lane(&self) -> Lane {
        self.upcoming[0]
    }

    /// Returns a slice-like view of the upcoming visible lanes from bottom to top.
    pub fn upcoming(&self) -> &VecDeque<Lane> {
        &self.upcoming
    }

    /// Processes a press on the given [`Lane`].
    pub fn press_lane(&mut self, pressed: Lane) -> Result<(), GameError> {
        if let GameStatus::GameOver(reason) = self.status {
            return Err(GameError::GameAlreadyOver(reason));
        }

        let expected = self.next_lane();
        if pressed == expected {
            if self.status == GameStatus::Idle {
                self.status = GameStatus::Playing;
            }
            self.upcoming.pop_front();
            self.upcoming.push_back(self.generator.next_lane());
            self.score += 1;
            Ok(())
        } else if self.status == GameStatus::Playing {
            let reason = EndReason::WrongLane { expected, pressed };
            self.status = GameStatus::GameOver(reason);
            Err(GameError::GameAlreadyOver(reason))
        } else {
            // Mirrors legacy behavior: wrong taps before the first hit do not end the run.
            Ok(())
        }
    }

    /// Resolves a key character through the configured [`KeyBindings`] and presses that lane.
    pub fn press_key(&mut self, ch: char) -> Result<(), GameError> {
        let lane = self
            .config
            .key_bindings
            .resolve(ch)
            .ok_or(GameError::UnboundKey(ch))?;
        self.press_lane(lane)
    }

    /// Advances the countdown timer by `secs` seconds while playing.
    pub fn tick_secs(&mut self, secs: u64) {
        if self.status != GameStatus::Playing {
            return;
        }
        self.remaining_secs = self.remaining_secs.saturating_sub(secs);
        if self.remaining_secs == 0 {
            self.status = GameStatus::GameOver(EndReason::TimeUp);
        }
    }

    /// Returns average keys per second over the elapsed countdown duration.
    pub fn kps(&self) -> f64 {
        let elapsed = self
            .config
            .time_limit_secs
            .saturating_sub(self.remaining_secs);
        if elapsed == 0 {
            0.0
        } else {
            self.score as f64 / elapsed as f64
        }
    }

    /// Computes the final [`ScoreVerdict`], applying the legacy clock-drift check.
    pub fn verdict(&self, wall_elapsed_ms: u64) -> ScoreVerdict {
        let limit_ms = self.config.time_limit_secs * 1_000;
        if wall_elapsed_ms > limit_ms + CLOCK_DEVIATION_TOLERANCE_MS {
            let overtime_secs =
                (wall_elapsed_ms as f64 / 1_000.0) - self.config.time_limit_secs as f64;
            return ScoreVerdict::Invalidated { overtime_secs };
        }
        let score = self.score as f64;
        let limit = self.config.time_limit_secs as f64;
        if score <= 2.5 * limit {
            ScoreVerdict::KeepGoing
        } else if score <= 5.0 * limit {
            ScoreVerdict::RisingStar
        } else if score <= 7.5 * limit {
            ScoreVerdict::Impressive
        } else if score <= 10.0 * limit {
            ScoreVerdict::Legendary
        } else {
            ScoreVerdict::Alien
        }
    }
}
