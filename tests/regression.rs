//! 結合テストの入口．テストは `tests/regression/` に置き，ここに `mod` で足す（実行ファイルを増やさない）．

#[path = "regression/graphics.rs"]
mod graphics;

#[path = "regression/result_trail.rs"]
mod result_trail;
