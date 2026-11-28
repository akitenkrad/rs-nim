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
| `src/analysis.rs` | 局面の厳密な理論値（`position_wins`），結果画面の評価の推移の帯（`evaluation_trail`: 各手の後にどちらが勝ちかを一方の側から見たもの），悪手（勝ちの局面から相手に勝ちを渡した手．`blunder_counts` は側ごと）．UI に依存しない |
| `src/ai.rs` | CPU の着手選択（難易度ごとの正答率）と小さな xorshift 乱数 |
| `src/record.rs` | `.nimrec` 棋譜の読み書きと，任意の手数の局面の再構成 |
| `src/app.rs` | 画面遷移，入力，通常モードとリプレイモード，CPU の思考演出，アニメーション，紙吹雪と雨，今回の戦績，終局時に 1 回だけ求める評価の推移の帯（`ResultTrail`） |
| `src/ui/mod.rs` | 描画（右下にバージョンを出すタイトル，About 画面，対局・結果・リプレイの画面）．結果の枠は右の列全体（`result_area`・`result_layout`）で，見出し・縮図とカード・評価の推移の帯・凡例と悪手の数・キーを並べる．画像を使えるときは石の山・ロゴ・結果画面の画像を置き，使えないときは文字で描く（帯は `■`/`▲`）．パーティクルは画像のセルに書かない（`ImageRegions`） |
| `src/ui/heap_image.rs` | 石の山（山の列と地面）を tiny-skia で 1 枚の画像に描く．山の列の配置（文字の描画と共通），«山・選択・取る数・量子化したアニメーションの進み・1 セルの画素数» を鍵にした画像のキャッシュ |
| `src/ui/result_image.rs` | 結果画面の画像．対局の縮図（開始時の山．各石を取った側の色で塗り，勝敗を決めた手の石に赤い枠）と評価の推移の帯（1 手 1 区画．悪手の上に三角．長すぎるときは `band_window` で切り詰める），«中身・1 セルの画素数・セル数» を鍵にしたキャッシュ |
| `src/ui/title_image.rs` | «NIM» のタイトルロゴの静止画像（term-graphics の線画フォント，丸い線の端，光，虹色のグラデーション）と，«1 セルの画素数・セル数» を鍵にしたキャッシュ |
| `src/i18n.rs` | 英語と日本語の文言．画像方式の判定理由の文言（`GraphicsReasonText`）も持つ |
| `src/graphics.rs` | `term_graphics::graphics`（端末の画像方式の判定: `--graphics`，tmux / screen，端末への問い合わせ，1 セルの画素数，試験画像）を `crate::graphics` として再エクスポートする |
| `src/build_info.rs` | タイトル画面と About 画面に出すバージョン文字列（整形は `term_graphics::version::short_version_for`） |

ほかの rs-games のターミナルゲームと共通の画像まわりの部品は [term-graphics](https://github.com/akitenkrad/rs-term-graphics) にあり，`Cargo.toml` で git のリビジョンを固定して使います．このバージョンで使うのは，画像方式の判定（`graphics`），panic フック付きの端末の準備と後始末（`terminal`），石の山・ロゴ・結果画面・`graphics` の試験画像に使う画像のキャッシュと配置（`image_cache`），«NIM» のロゴに使う線画フォント（`strokes`），バージョンの整形（`version`）です．これらのテストはその crate にあります．

`App` は 2 つのモードのどちらかで動きます．`Mode::Normal`（CPU との対局）と `Mode::Replay`（`Record` の再生）です．リプレイモードは盤面の描画を通常モードと共有します．1 手戻るときは着手を取り消すのではなく，棋譜から局面を作り直します．

## テスト

```sh
cargo test                              # regular tests
cargo test -- --ignored --nocapture     # text dump of the screens (including About) and a full game against the CPU
UI_IMAGE_PNG_DIR=/tmp/nim cargo test -- --ignored --nocapture png_export   # write the heap, logo and result images as PNG
cargo test --release -- --ignored --nocapture heap_image_render_time        # time to build one heap image (under 2 ms)
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

主なテスト:

- `game::tests::strategy_matches_brute_force` は，3 つの山（各 0〜6 個）の全局面について，通常とミゼールの両方で `winning_move` を全探索（ミニマックス）と照合します．
- `analysis::tests::position_wins_matches_brute_force_on_every_small_position` は，4 つの山（各 0〜5 個．すべて 0 の局面も含む）の全局面について，通常とミゼールの両方で `position_wins` を同じ全探索と照合します．手で作った局面で，勝ちの局面から相手に勝ちを渡す手が悪手になり，負けの局面から指す手はどれも悪手にならないことも確かめます．
- `record` のテストは，パースの正常系，行番号付きの各エラー，`to_text` → `parse` の往復，`examples/records/` の全ファイルを確かめます．
- `app` と `ui` のテストは，リプレイの前進・後退・先頭・末尾への移動を確かめ，最小サイズ 90 × 26 でリプレイ画面を描画します．About 画面は英日とも 80 × 24 で確かめます．
- `ui::heap_image` と `ui::title_image` のテストは画像を画素で確かめます．画像の大きさが «セル数 × 1 セルの画素数» であること（複数の画素数で），石のある段に山の色があり無い段には無いこと，選択中の山の背景，取る予定の石の赤い枠，取ったアニメーションの進み 0 と 1 で画素とキャッシュ鍵が違い同じ状態では鍵が同じこと，ロゴの 3 字それぞれに画素があることです．`ui::result_image` のテストは，縮図の石がそれを取った側の色であること，赤い枠は勝敗を決めた手の石だけにあること，帯の区画が値どおりの色であること，悪手の区画の上に指した側の色の三角があること，画像の大きさが «セル数 × 1 セルの画素数» であることを確かめます．`ui` のテストは，画像を使うときに画像の下へ文字の石や文字のロゴを描かないこと，記号と個数の行が文字で出ること，パーティクルが画像のセルに書かれないこと，同じ画像を作り直さないことを確かめます．
- `ui` のテストは結果の枠も確かめます．枠が右の列で，複数の端末の大きさで石の山の画像と重ならないこと，終局でも石の山が画像のままであること，90 × 26 で英日・画像の有無とも枠の文言が切れないこと，帯が対局ではあなたの側から，リプレイでは先手の側から見たものであること，帯を 1 局に 1 回だけ求めることです．
- 結合テストの実行ファイルは `tests/regression.rs` の 1 本だけです．テストは `tests/regression/` の下にモジュールとして足します（`graphics.rs` は埋め込んだバージョン文字列と，`App` が画像の判定結果を持つことを確かめます．判定そのもののテストは term-graphics にあります．`result_trail.rs` は `examples/records/` の全棋譜について両方の側から，帯の各点が `position_wins` を手ごとに呼んだ結果と一致すること，終局した棋譜の最後の点が実際の勝敗であることを確かめ，棋譜ごとの悪手の数を固定します）．
- `tests/regression/ui_baseline/` には，画像対応を始める前に取ったタイトル・対局・終局・リプレイの画面のテキストダンプ（英日）があります．`ui::tests::ui_text_dumps_match_pre_graphics_baseline` が今の画面と一致することを確かめます（タイトルで変わってよいのは `a About` の項目とバージョンの行だけです）．終局の画面は，結果の枠を右の列に移したときに取り直しました．石の山の列は，前の中央の枠に隠れていた部分を除いて変わっていません．`ui::tests::write_game_over_baseline`（ignore）が `UI_BASELINE_DIR` に書き出します．
