[English](development.md) | **日本語**

# 開発者向け情報

## ビルド

```sh
cargo build --release
cargo run --release                      # play
cargo run --release -- replay FILE       # replay a record
```

rs-nim は Rust edition 2024 で，描画に [ratatui](https://ratatui.rs)，コマンドラインに [clap](https://docs.rs/clap) を使っています．

## ソース構成

| ファイル | 役割 |
|---|---|
| `build.rs` | ビルドした時点の git のコミットの短いハッシュを `RS_NIM_GIT_HASH` として埋め込む（git が使えないときは `unknown`） |
| `src/main.rs` | コマンドラインの解析，term-graphics による端末の準備と後始末（`terminal::init_terminal`．終了時に kitty の画像も消す），イベントループ（33 ms ごとの tick．リサイズ時に 1 セルの画素数を求め直す），`replay --print`，`graphics` サブコマンド |
| `src/lib.rs` | ライブラリ crate．下のモジュールを宣言し，`src/main.rs` と `tests/` の結合テストから使えるようにする |
| `src/game.rs` | ルール，ニム和，必勝手（通常・ミゼール）．UI に依存しない |
| `src/ai.rs` | CPU の着手選択（難易度ごとの正答率）と小さな xorshift 乱数 |
| `src/record.rs` | `.nimrec` 棋譜の読み書きと，任意の手数の局面の再構成 |
| `src/app.rs` | 画面遷移，入力，通常モードとリプレイモード，CPU の思考演出，アニメーション，紙吹雪と雨 |
| `src/ui.rs` | 描画（右下にバージョンを出すタイトル，About 画面，対局・結果・リプレイの画面） |
| `src/i18n.rs` | 英語と日本語の文言．画像方式の判定理由の文言（`GraphicsReasonText`）も持つ |
| `src/graphics.rs` | `term_graphics::graphics`（端末の画像方式の判定: `--graphics`，tmux / screen，端末への問い合わせ，1 セルの画素数，試験画像）を `crate::graphics` として再エクスポートする |
| `src/build_info.rs` | タイトル画面と About 画面に出すバージョン文字列（整形は `term_graphics::version::short_version_for`） |

ほかの rs-games のターミナルゲームと共通の画像まわりの部品は [term-graphics](https://github.com/akitenkrad/rs-term-graphics) にあり，`Cargo.toml` で git のリビジョンを固定して使います．このバージョンで使うのは，画像方式の判定（`graphics`），panic フック付きの端末の準備と後始末（`terminal`），`graphics` の試験画像に使う画像のキャッシュと配置（`image_cache`），バージョンの整形（`version`）です．これらのテストはその crate にあります．

`App` は 2 つのモードのどちらかで動きます．`Mode::Normal`（CPU との対局）と `Mode::Replay`（`Record` の再生）です．リプレイモードは盤面の描画を通常モードと共有します．1 手戻るときは着手を取り消すのではなく，棋譜から局面を作り直します．

## テスト

```sh
cargo test                              # regular tests
cargo test -- --ignored --nocapture     # text dump of the screens (including About) and a full game against the CPU
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

主なテスト:

- `game::tests::strategy_matches_brute_force` は，3 つの山（各 0〜6 個）の全局面について，通常とミゼールの両方で `winning_move` を全探索（ミニマックス）と照合します．
- `record` のテストは，パースの正常系，行番号付きの各エラー，`to_text` → `parse` の往復，`examples/records/` の全ファイルを確かめます．
- `app` と `ui` のテストは，リプレイの前進・後退・先頭・末尾への移動を確かめ，最小サイズ 90 × 26 でリプレイ画面を描画します．About 画面は英日とも 80 × 24 で確かめます．
- 結合テストの実行ファイルは `tests/regression.rs` の 1 本だけです．テストは `tests/regression/` の下にモジュールとして足します（`graphics.rs` は埋め込んだバージョン文字列と，`App` が画像の判定結果を持つことを確かめます．判定そのもののテストは term-graphics にあります）．
- `tests/regression/ui_baseline/` には，画像対応を始める前に取ったタイトル・対局・終局・リプレイの画面のテキストダンプ（英日）があります．`ui::tests::ui_text_dumps_match_pre_graphics_baseline` が今の画面と一致することを確かめます（タイトルで変わってよいのは `a About` の項目とバージョンの行だけです）．
