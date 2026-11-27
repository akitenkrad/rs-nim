**English** | [日本語](development.ja.md)

# Development

## Building

```sh
cargo build --release
cargo run --release                      # play
cargo run --release -- replay FILE       # replay a record
```

rs-nim uses Rust edition 2024, [ratatui](https://ratatui.rs) for drawing and [clap](https://docs.rs/clap) for the command line.

## Source layout

| File | Role |
|---|---|
| `build.rs` | Embeds the short git commit hash of the build as `RS_NIM_GIT_HASH` (`unknown` when git is not available) |
| `src/main.rs` | Command-line parsing, terminal set-up and restoration through term-graphics (`terminal::init_terminal`, which also deletes kitty images on exit), the event loop (33 ms tick; the cell size in pixels is recomputed on resize), `replay --print` and the `graphics` subcommand |
| `src/lib.rs` | The library crate: declares the modules below so that `src/main.rs` and the integration tests in `tests/` can use them |
| `src/game.rs` | Rules, nim-sum and the winning move for normal and misère play. Independent of the UI |
| `src/ai.rs` | CPU move selection (per-difficulty accuracy) and a small xorshift RNG |
| `src/record.rs` | Reading and writing `.nimrec` records, and rebuilding the position after any number of moves |
| `src/app.rs` | Screens, input, normal and replay modes, CPU "thinking", animations, confetti and rain |
| `src/ui.rs` | Drawing (title with the version in the bottom-right corner, About screen, game, result and replay screens) |
| `src/i18n.rs` | English and Japanese text, including the wording of the image protocol decision (`GraphicsReasonText`) |
| `src/graphics.rs` | Re-exports `term_graphics::graphics` (choosing the terminal image protocol: `--graphics`, tmux / screen, terminal query, cell size in pixels, and the test image) as `crate::graphics` |
| `src/build_info.rs` | The version string shown on the title and About screens (formatted by `term_graphics::version::short_version_for`) |

The image parts shared with the other rs-games terminal games come from [term-graphics](https://github.com/akitenkrad/rs-term-graphics), pinned to a git revision in `Cargo.toml`. This version uses image protocol detection (`graphics`), terminal set-up and teardown with the panic hook (`terminal`), the image protocol cache and placement for the `graphics` test image (`image_cache`) and the version format (`version`). Their tests live in that crate.

`App` runs in one of two modes: `Mode::Normal` (play against the CPU) and `Mode::Replay` (play back a `Record`). Replay mode reuses the same board drawing; stepping backwards rebuilds the position from the record instead of undoing moves.

## Tests

```sh
cargo test                              # regular tests
cargo test -- --ignored --nocapture     # text dump of the screens (including About) and a full game against the CPU
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

Highlights:

- `game::tests::strategy_matches_brute_force` checks `winning_move` against exhaustive minimax for every position with three heaps of 0–6 stones, under both rules.
- `record` tests cover parsing, every error kind with its line number, the `to_text` → `parse` round trip and every file in `examples/records/`.
- `app` and `ui` tests drive replay forward, backward, to the start and to the end, and render replay screens at the minimum 90 × 26 size. The About screen is checked at 80 × 24 in both languages.
- `tests/regression.rs` is the only integration test binary; tests are added as modules under `tests/regression/` (`graphics.rs` checks the embedded version string and how `App` keeps the image detection; the detection itself is tested in term-graphics).
- `tests/regression/ui_baseline/` holds text dumps of the title, game, game-over and replay screens in both languages, taken before the image work began. `ui::tests::ui_text_dumps_match_pre_graphics_baseline` checks that the screens still match them (on the title, only the `a About` entry and the version line may differ).
