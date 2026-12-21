//! Pattern definitions and deterministic lane generation for EatCat.

use std::fmt;
use std::str::FromStr;

use crate::GameError;

/// One of the four vertical rhythm-game lanes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Lane {
    One,
    Two,
    Three,
    Four,
}

impl Lane {
    /// Converts a zero-based index into a [`Lane`], wrapping modulo 4.
    pub fn from_index(index: usize) -> Self {
        match index % 4 {
            0 => Self::One,
            1 => Self::Two,
            2 => Self::Three,
            _ => Self::Four,
        }
    }

    /// Returns the zero-based index (`0..=3`) of this lane.
    pub fn as_index(self) -> usize {
        match self {
            Self::One => 0,
            Self::Two => 1,
            Self::Three => 2,
            Self::Four => 3,
        }
    }

    /// Returns the next lane in clockwise order, matching the legacy JS wrap-around logic.
    pub fn next_wrap(self) -> Self {
        Self::from_index(self.as_index() + 1)
    }
}

/// A single instruction in a legacy EatCat pattern string.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatternSymbol {
    /// `'0'`: Pure random lane.
    Random,
    /// `'1'..='4'`: Fixed lane.
    Fixed(Lane),
    /// `'5'`: Random lane without consecutive jacks (avoids previous and next fixed lane).
    RandomNoJack,
    /// `'6'`: Repeats the previous lane.
    RepeatPrevious,
}

impl PatternSymbol {
    /// Parses a single character from the legacy pattern format.
    pub fn from_char(ch: char) -> Result<Self, GameError> {
        match ch {
            '0' => Ok(Self::Random),
            '1' => Ok(Self::Fixed(Lane::One)),
            '2' => Ok(Self::Fixed(Lane::Two)),
            '3' => Ok(Self::Fixed(Lane::Three)),
            '4' => Ok(Self::Fixed(Lane::Four)),
            '5' => Ok(Self::RandomNoJack),
            '6' => Ok(Self::RepeatPrevious),
            other => Err(GameError::InvalidPatternSymbol(other)),
        }
    }

    /// Returns the canonical legacy character representation of this symbol.
    pub fn as_char(self) -> char {
        match self {
            Self::Random => '0',
            Self::Fixed(Lane::One) => '1',
            Self::Fixed(Lane::Two) => '2',
            Self::Fixed(Lane::Three) => '3',
            Self::Fixed(Lane::Four) => '4',
            Self::RandomNoJack => '5',
            Self::RepeatPrevious => '6',
        }
    }
}

/// A validated, non-empty sequence of [`PatternSymbol`]s.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pattern {
    symbols: Vec<PatternSymbol>,
}

impl Pattern {
    /// Parses a legacy pattern string (e.g. `"0"`, `"5"`, `"56"`, `"123432"`).
    pub fn parse(input: &str) -> Result<Self, GameError> {
        if input.is_empty() {
            return Err(GameError::EmptyPattern);
        }
        let symbols = input
            .chars()
            .map(PatternSymbol::from_char)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self { symbols })
    }

    /// Returns the underlying slice of symbols.
    pub fn symbols(&self) -> &[PatternSymbol] {
        &self.symbols
    }

    /// Returns the number of symbols in the pattern.
    pub fn len(&self) -> usize {
        self.symbols.len()
    }

    /// Returns `true` if the pattern has no symbols (never true for validated patterns).
    pub fn is_empty(&self) -> bool {
        self.symbols.is_empty()
    }
}

impl Default for Pattern {
    fn default() -> Self {
        Self {
            symbols: vec![PatternSymbol::Random],
        }
    }
}

impl FromStr for Pattern {
    type Err = GameError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

impl fmt::Display for Pattern {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for symbol in &self.symbols {
            write!(f, "{}", symbol.as_char())?;
        }
        Ok(())
    }
}

/// Minimal dependency-free PRNG (`xorshift64`) for deterministic lane generation.
#[derive(Debug, Clone)]
pub struct Rng {
    state: u64,
}

impl Rng {
    /// Creates a new PRNG from a seed. Zero seeds are promoted to a fixed non-zero constant.
    pub fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 {
                0x9E37_79B9_7F4A_7C15
            } else {
                seed
            },
        }
    }

    /// Advances the generator and returns the next pseudo-random `u64`.
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        x
    }

    /// Returns a pseudo-random [`Lane`].
    pub fn next_lane(&mut self) -> Lane {
        Lane::from_index((self.next_u64() % 4) as usize)
    }
}

/// Stateful generator that yields lanes from a [`Pattern`].
#[derive(Debug, Clone)]
pub struct PatternGenerator {
    pattern: Pattern,
    cursor: usize,
    last_lane: Lane,
    rng: Rng,
}

impl PatternGenerator {
    /// Creates a new generator with the given pattern and PRNG seed.
    pub fn new(pattern: Pattern, seed: u64) -> Self {
        Self {
            pattern,
            cursor: 0,
            last_lane: Lane::One,
            rng: Rng::new(seed),
        }
    }

    /// Generates the next [`Lane`] according to the legacy EatCat pattern semantics.
    pub fn next_lane(&mut self) -> Lane {
        let len = self.pattern.len();
        let current = self.pattern.symbols[self.cursor];
        let lane = match current {
            PatternSymbol::Random => {
                let mut candidate = self.rng.next_lane();
                let prev = if self.cursor == 0 {
                    len - 1
                } else {
                    self.cursor - 1
                };
                if self.pattern.symbols[prev] == PatternSymbol::RandomNoJack
                    && candidate == self.last_lane
                {
                    candidate = candidate.next_wrap();
                }
                candidate
            }
            PatternSymbol::RandomNoJack => {
                let mut candidate = self.rng.next_lane();
                let next = if self.cursor + 1 == len {
                    0
                } else {
                    self.cursor + 1
                };
                if let PatternSymbol::Fixed(next_lane) = self.pattern.symbols[next] {
                    if candidate == next_lane {
                        candidate = candidate.next_wrap();
                    }
                }
                if candidate == self.last_lane {
                    candidate = candidate.next_wrap();
                }
                candidate
            }
            PatternSymbol::RepeatPrevious => self.last_lane,
            PatternSymbol::Fixed(fixed) => fixed,
        };
        self.last_lane = lane;
        self.cursor = (self.cursor + 1) % len;
        lane
    }
}
