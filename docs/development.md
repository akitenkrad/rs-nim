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
| `src/ui/mod.rs` | Drawing (title with the version in the bottom-right corner, About screen, game, result and replay screens). Places the heap and logo images when images can be used, keeps the text drawing otherwise, and keeps particles off image cells (`ImageRegions`) |
| `src/ui/heap_image.rs` | The heaps (columns and ground) as one image drawn with tiny-skia, the heap column layout shared with the text drawing, and the image cache keyed by heaps, selection, take count, quantized removal progress and cell size |
| `src/ui/title_image.rs` | The «NIM» title logo as a still image (term-graphics stroke font, rounded ends, glow, rainbow gradient) and its cache keyed by cell size and cell count |
| `src/i18n.rs` | English and Japanese text, including the wording of the image protocol decision (`GraphicsReasonText`) |
| `src/graphics.rs` | Re-exports `term_graphics::graphics` (choosing the terminal image protocol: `--graphics`, tmux / screen, terminal query, cell size in pixels, and the test image) as `crate::graphics` |
| `src/build_info.rs` | The version string shown on the title and About screens (formatted by `term_graphics::version::short_version_for`) |

The image parts shared with the other rs-games terminal games come from [term-graphics](https://github.com/akitenkrad/rs-term-graphics), pinned to a git revision in `Cargo.toml`. This version uses image protocol detection (`graphics`), terminal set-up and teardown with the panic hook (`terminal`), the image protocol cache and placement for the heap, logo and `graphics` test images (`image_cache`), the stroke font for the «NIM» logo (`strokes`) and the version format (`version`). Their tests live in that crate.

`App` runs in one of two modes: `Mode::Normal` (play against the CPU) and `Mode::Replay` (play back a `Record`). Replay mode reuses the same board drawing; stepping backwards rebuilds the position from the record instead of undoing moves.

## Tests

```sh
cargo test                              # regular tests
cargo test -- --ignored --nocapture     # text dump of the screens (including About) and a full game against the CPU
UI_IMAGE_PNG_DIR=/tmp/nim cargo test -- --ignored --nocapture png_export   # write the heap and logo images as PNG
cargo test --release -- --ignored --nocapture heap_image_render_time        # time to build one heap image (under 2 ms)
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

Highlights:

- `game::tests::strategy_matches_brute_force` checks `winning_move` against exhaustive minimax for every position with three heaps of 0–6 stones, under both rules.
- `record` tests cover parsing, every error kind with its line number, the `to_text` → `parse` round trip and every file in `examples/records/`.
- `app` and `ui` tests drive replay forward, backward, to the start and to the end, and render replay screens at the minimum 90 × 26 size. The About screen is checked at 80 × 24 in both languages.
- `ui::heap_image` and `ui::title_image` tests check the images pixel by pixel: the image size is the cell count times the cell size in pixels (for several cell sizes), rows with stones have the heap colour and empty rows do not, the selected heap has its column background, the stones to take have a red frame, removal progress 0 and 1 give different pixels and cache keys while the same state keeps its key, and each of the three logo letters has pixels. `ui` tests check that with images on no text stones or text logo are drawn under the images, the labels and counts stay text, particles skip image cells and the same image is not rebuilt.
- `tests/regression.rs` is the only integration test binary; tests are added as modules under `tests/regression/` (`graphics.rs` checks the embedded version string and how `App` keeps the image detection; the detection itself is tested in term-graphics).
- `tests/regression/ui_baseline/` holds text dumps of the title, game, game-over and replay screens in both languages, taken before the image work began. `ui::tests::ui_text_dumps_match_pre_graphics_baseline` checks that the screens still match them (on the title, only the `a About` entry and the version line may differ).
