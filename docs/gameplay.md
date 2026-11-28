**English** | [日本語](gameplay.ja.md)

# Playing rs-nim

## Rules

The board holds several heaps of stones. Players alternate turns; on each turn you pick **one** heap and remove **one or more** stones from it.

| Rule | Who wins |
|---|---|
| Normal | The player who takes the last stone wins. |
| Misère | The player who takes the last stone **loses**. |

## Starting a game

Run `rs-nim` (or `cargo run --release`) to open the title screen. Change the settings there, then press `Enter` / `Space` to start.

| Key | Setting | Values |
|---|---|---|
| `d` | Difficulty | Easy / Normal / Perfect |
| `r` | Rule | Normal / Misère |
| `f` | First player | You / CPU |
| `p` | Heap layout | Random (3–5 heaps of 1–9 stones) / 1-3-5-7 (classic) |
| `l` | Language | English / 日本語 |
| `a` | About screen | One-line summary, rules, how to read the nim-sum panel, difficulty levels, controls, version and repository URL. `Esc`, `a` or `q` goes back to the title (`q` does not quit here). The About screen fits in 80 × 24 cells |

The CPU plays the winning move (see [strategy](strategy.md)) with a probability that depends on the difficulty: 20 % on Easy, 65 % on Normal and 100 % on Perfect. When no winning move exists, Perfect takes a single stone from the largest heap and waits for you to slip; the other levels play a random legal move.

The version is shown in the bottom-right corner of the title screen, e.g. `v0.1.0 (abc1234)`: the package version and the short git commit hash of the build (just the version when the hash could not be read at build time).

## Controls during a game

| Key | Action |
|---|---|
| `←` `→` / `Tab` | Select a heap |
| `↓` / `↑` | Take one more stone / one fewer (the marked stones grow downward from the top of the heap) |
| `1`-`9` | Number of stones to take |
| `Enter` / `Space` | Take the selected stones |
| `h` | Hint: highlight the winning move (or tell you the position is lost) |
| `b` | Toggle the nim-sum panel |
| `s` | Save the current game as a record file (see [replay](replay.md)) |
| `n` | New game |
| `t` / `Esc` | Back to the title screen |
| `q` / `Ctrl-C` | Quit |

The selected stones are highlighted before you commit. Removed stones float up, thin out and fade away. Winning showers the screen with confetti; losing makes it rain.

## The result screen

When the game ends, the whole right-hand column (where the nim-sum panel, the hint box and the move log were) becomes the result box. The heaps stay where they are, so nothing is drawn over them. From top to bottom:

- **Headline**: who won, with the box border pulsing in that colour. Beating the Perfect CPU without hints adds a line under it.
- **Game summary** (images only): Nim ends with no stones left, so instead of the final position the box shows the *starting* heaps in miniature. Every stone is painted in the colour of the side that took it (green for you, orange for the CPU). The stones taken by the last, deciding move have a red frame.
- **Card**: number of moves, the rule (Normal or Misere), your score in this session (wins and losses since the program started), the CPU difficulty and how many hints you used.
- **Evaluation strip**: one segment per move. Nim is solved, so each segment shows the exact theoretical result of the position after that move: it is painted in the colour of the side that wins with perfect play from there. On the result screen of a game you played, the strip is seen from your side. The last segment always matches the real winner.
- **Legend and blunders**: a *blunder* is a move that turned a won position into a lost one, i.e. the player could have kept a winning position but handed the win to the opponent. Moves made from an already lost position are never blunders. Blunders get a small triangle in the mover's colour above their segment, and the line under the legend counts them for each side.
- **Keys**: `Enter` again, `t` title, `q` quit (wrapped over two lines when they do not fit on one).

Without images, the miniature is left out and the strip is drawn as one coloured `■` per move (`▲` for a blunder). When there are more moves than fit, the oldest ones are dropped and the strip starts with `…`.

## The nim-sum panel

Press `b` to show each heap in binary together with their XOR (the *nim-sum*). Bit columns that contain an odd number of 1s are highlighted — those are exactly the columns you need to fix to hand your opponent a losing position. See [strategy](strategy.md) for why.

## Language

The interface is in English by default. Switch to Japanese with `l` on the title screen, or start the game with `--lang ja` (this also works for `replay`).

## Terminal images

`--graphics` chooses the terminal image protocol. It also works with `replay` and `graphics`.

| Value | Meaning |
|---|---|
| `auto` (default) | Ask the terminal at start-up and use kitty, iTerm2 or Sixel, in that order, when it supports one. No images inside tmux or GNU screen, when standard input or output is not a terminal, or when the terminal does not answer within two seconds |
| `kitty`, `sixel`, `iterm2` | Use that protocol whatever the terminal answers, also inside tmux or GNU screen. The terminal is still asked for the size of one cell in pixels; no images when standard input or output is not a terminal or when that size is unknown |
| `off` | Never use images |

When images can be used, the heaps, the game summary and evaluation strip on the result screen, and the title logo are drawn as images:

- **Heaps**: the heap columns and the ground are one image. Stones are rounded, keep the heap colours and the light and dark rows, and the selected heap keeps its darker column. The stones you are about to take get a steady red frame instead of the blinking red of the text drawing, so the image is not re-sent every few frames. Taken stones rise, get thinner and fade out as before. The heap letters, the counts and the message line under the heaps stay text, and so does the nim-sum table. On the result screen the heaps stay an image, because the result box is in the right-hand column and does not cover them.
- **Result screen**: the game summary (the starting heaps, each stone in the colour of the side that took it, with a red frame on the stones of the deciding move) and the evaluation strip (one segment per move with a triangle over blunders) are images. Everything else in the result box is text. See [the result screen](#the-result-screen).
- **Title logo**: «NIM» is drawn with rounded strokes, a soft glow and a rainbow gradient across the letters. The image does not move; without images (or when the screen is too narrow) the text logo keeps cycling its colours.

With `--graphics off`, or when no protocol is found, every screen is drawn with text as before. `rs-nim graphics` prints the chosen protocol, the size of one cell in pixels and the reason for the choice, plus `TERM`, `TERM_PROGRAM`, tmux, screen and SSH, and shows a test image when images can be used (press any key to close it). `replay --print` never asks the terminal. With kitty, images are deleted when the game exits, also on `Ctrl-C` or a crash.

## Terminal requirements

- At least **90 × 26** cells.
- A true-colour (24-bit) terminal is recommended: WezTerm, iTerm2, kitty, Alacritty, …
- Stones are drawn with background-coloured cells, so no special font is required.
- If box-drawing characters or arrows look misaligned in a CJK locale, set your terminal's *East Asian Ambiguous width* to 1 (narrow).
