# eatcat

## Now Written in Rust

The original architecture relied on untyped global JavaScript state, duplicated pattern generation branches, `document.write()`, and an `eval()` call inside cookie parsing. EatCat now provides exhaustive pattern matching, typed errors, zero external dependencies, and zero `unsafe` blocks. The browser implementation remains intact as the legacy DOM/JS ABI.

```bash
cargo run -- --demo
cargo run -- --pattern 123432 --keys dfjk --time 20 --demo
cargo test
```

Cats are eaten subject to `Result`.

```rust
use eatcat::{GameConfig, GameSession, KeyBindings, Lane, Pattern};

let config = GameConfig::new(
    KeyBindings::default(),
    20,
    Pattern::parse("123432")?,
)?;
let mut session = GameSession::new(config, 42);

assert_eq!(session.press_lane(Lane::One), Ok(()));
assert_eq!(session.score(), 1);
```
