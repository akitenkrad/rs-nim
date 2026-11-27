//! 画像方式の判定そのもののテストは term-graphics にある．ここではゲーム側のつなぎ目を確かめる．

use rs_nim::app::{App, Screen};
use rs_nim::graphics::{CellPixels, GraphicsDetection, GraphicsMode, GraphicsReason, TerminalPixelSize};
use rs_nim::i18n::{GraphicsReasonText as _, Lang};

#[test]
fn embedded_version_has_the_title_screen_format() {
    let version = rs_nim::build_info::short_version();
    assert!(version.starts_with(concat!("v", env!("CARGO_PKG_VERSION"))), "{version}");
    assert_eq!(version.contains('('), version.contains(')'), "{version}");
}

#[test]
fn app_starts_without_images_and_keeps_the_detection_it_is_given() {
    let mut app = App::new();
    assert_eq!(app.graphics, GraphicsDetection::default());
    assert_eq!(app.graphics.mode, GraphicsMode::Off);
    assert_eq!(app.screen, Screen::Title);

    let detection = GraphicsDetection {
        mode: GraphicsMode::Kitty,
        cell_pixels: Some(CellPixels::new(9, 20)),
        reason: GraphicsReason::Detected(GraphicsMode::Kitty),
    };
    app.set_graphics_detection(detection.clone());
    assert_eq!(app.graphics, detection);

    // 端末の大きさが変わったら 1 セルの画素数を求め直す．
    app.update_graphics_cell_pixels(TerminalPixelSize {
        columns: 100,
        rows: 40,
        width: 1000,
        height: 1000,
    });
    assert_eq!(app.graphics.cell_pixels, Some(CellPixels::new(10, 25)));
    assert_eq!(app.graphics.mode, GraphicsMode::Kitty);
}

#[test]
fn detection_reasons_are_worded_in_both_languages() {
    let reason = GraphicsReason::NotTerminal;
    assert_ne!(reason.text(Lang::En), reason.text(Lang::Ja));
}
