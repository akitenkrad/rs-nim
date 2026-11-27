//! タイトルロゴを 1 枚の画像に描き，端末の画像プロトコルで置く．
//!
//! «NIM» を内蔵の線画フォント（[`term_graphics::strokes`]）で描く．線の端は丸め，
//! 太い半透明の線を下に重ねて外側に弱い光を出す．色は列ごとに色相をずらした虹色のグラデーションで，
//! 文字のロゴ（毎フレーム色相が回る）と違い，画像は動かさない（送り直さないため）．
//! 画像の大きさは文字のロゴの領域（ロゴ 5 行と影 1 行，影を含む幅）と同じ
//! [`LOGO_COLUMNS`] × [`LOGO_ROWS`] セルにぴったり合わせる．
//! [`TitleImageCache`] は «1 セルの画素数＋セル数» を鍵に，画像と protocol を作り直さずに使い回す．

use ratatui::layout::{Rect, Size};
use ratatui_image::protocol::Protocol;
use term_graphics::image_cache::ImageCache;
use term_graphics::strokes::{TextStyle, draw_glyph, glyph, glyph_aspect};
use tiny_skia::{Pixmap, PremultipliedColorU8};

use super::{BG, LOGO, Rgb, hsv};
use crate::graphics::{CellPixels, GraphicsDetection};

/// 文字のロゴの幅（セル）．1 画素を横 2 セルで描く．
pub const TEXT_LOGO_COLUMNS: u16 = LOGO[0].len() as u16 * 2;
/// ロゴの画像の幅（セル）．文字のロゴの幅と，右へ 1 セルずれた影の分．
pub const LOGO_COLUMNS: u16 = TEXT_LOGO_COLUMNS + 1;
/// ロゴの画像の高さ（セル）．文字のロゴの 5 行と，下へ 1 行ずれた影の分．
pub const LOGO_ROWS: u16 = LOGO.len() as u16 + 1;

/// ロゴの文字列．
pub const LOGO_TEXT: &str = "NIM";

/// 字と字の間の空き（字の高さに対する比）．
const LETTER_GAP: f32 = 0.42;
/// 字の高さの上限（画像の高さに対する比）．
const FILL: f32 = 0.7;
/// 線の太さ（字の高さに対する比）と最小値（画素）．
const STROKE: f32 = 0.13;
const MIN_STROKE: f32 = 2.0;
/// 光の線の太さ（本体の線の太さに対する倍率）と不透明度．
const GLOW_FACTOR: f32 = 2.6;
const GLOW_ALPHA: f32 = 0.22;
/// 色相: 文字のロゴの 1 画素（2 セル）ごとに 14° ずらす（文字のロゴの最初のフレームと同じ並び）．
const HUE_PER_LOGO_PIXEL: f32 = 14.0;
const SATURATION: f32 = 0.55;
const VALUE: f32 = 0.97;

/// 置いた 1 字（字形の箱と線の太さ）．
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlacedGlyph {
    pub character: char,
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
    pub stroke: f32,
}

impl PlacedGlyph {
    /// 光を含めた，この字が画素を描きうる範囲 `(left, top, right, bottom)`（画素）．
    pub fn ink_box(&self) -> (f32, f32, f32, f32) {
        let reach = glow_reach(self.stroke);
        (
            self.left - reach,
            self.top - reach,
            self.left + self.width + reach,
            self.top + self.height + reach,
        )
    }
}

/// 字形の箱から光の外縁（アンチエイリアスの 1 画素を含む）までの距離．
fn glow_reach(stroke: f32) -> f32 {
    stroke * GLOW_FACTOR / 2.0 + 1.0
}

/// ロゴの画像の大きさ（画素）．
pub fn logo_pixel_size(cell_pixels: CellPixels, columns: u16, rows: u16) -> (u32, u32) {
    (
        u32::from(columns) * u32::from(cell_pixels.width),
        u32::from(rows) * u32::from(cell_pixels.height),
    )
}

/// タイトルの `logo` 領域の中で，ロゴの画像を置く領域．文字のロゴと同じ左端・上端．
/// 入りきらないときは `None`（文字のロゴで描く）．
pub fn logo_area(logo: Rect) -> Option<Rect> {
    if logo.width < LOGO_COLUMNS || logo.height < LOGO_ROWS {
        return None;
    }
    Some(Rect::new(logo.x + (logo.width - TEXT_LOGO_COLUMNS) / 2, logo.y, LOGO_COLUMNS, LOGO_ROWS))
}

/// 字の高さを 1 としたときの行の幅．
fn row_units() -> f32 {
    let count = LOGO_TEXT.chars().count();
    LOGO_TEXT.chars().map(glyph_aspect).sum::<f32>() + LETTER_GAP * count.saturating_sub(1) as f32
}

/// ロゴの全字の位置（«NIM» の順）．
pub fn layout_logo(cell_pixels: CellPixels, columns: u16, rows: u16) -> Vec<PlacedGlyph> {
    let (width, height) = logo_pixel_size(cell_pixels, columns, rows);
    let (width, height) = (width as f32, height as f32);
    let units = row_units();
    let mut glyph_height = (height * FILL).min(width / units);
    let stroke = (glyph_height * STROKE).max(MIN_STROKE);
    let margin = glow_reach(stroke);
    glyph_height = glyph_height.min(((width - margin * 2.0) / units).max(1.0));
    let mut x = (width - glyph_height * units) / 2.0;
    let y = (height - glyph_height) / 2.0;
    let mut placed = Vec::new();
    for character in LOGO_TEXT.chars() {
        let glyph_width = glyph_height * glyph_aspect(character);
        placed.push(PlacedGlyph {
            character,
            left: x,
            top: y,
            width: glyph_width,
            height: glyph_height,
            stroke,
        });
        x += glyph_width + glyph_height * LETTER_GAP;
    }
    placed
}

/// 画素の列 `x` の色．文字のロゴの 1 画素（2 セル）ごとに色相を 14° ずらす．
pub fn logo_color_at(x: f32, cell_pixels: CellPixels) -> Rgb {
    let logo_pixel = x / (f32::from(cell_pixels.width) * 2.0);
    hsv(logo_pixel.max(0.0) * HUE_PER_LOGO_PIXEL, SATURATION, VALUE)
}

/// 字を白で描いた覆い（不透明度だけを使う）．
fn mask(width: u32, height: u32, placed: &[PlacedGlyph], factor: f32) -> Pixmap {
    let mut pixmap = Pixmap::new(width, height).expect("nonzero logo dimensions");
    for item in placed {
        if let Some(strokes) = glyph(item.character) {
            draw_glyph(
                &mut pixmap,
                strokes,
                item.left,
                item.top,
                item.width,
                item.height,
                TextStyle {
                    height: item.height,
                    width: item.stroke * factor,
                    color: (255, 255, 255),
                    alpha: 255,
                },
            );
        }
    }
    pixmap
}

fn blend(under: Rgb, over: Rgb, alpha: f32) -> Rgb {
    let mix = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * alpha).round() as u8;
    (mix(under.0, over.0), mix(under.1, over.1), mix(under.2, over.2))
}

/// ロゴを 1 枚の画像に描く．大きさは «セル数 × 1 セルの画素数» にぴったり合う．
pub fn render_logo(cell_pixels: CellPixels, columns: u16, rows: u16) -> Pixmap {
    let (width, height) = logo_pixel_size(cell_pixels, columns, rows);
    let (width, height) = (width.max(1), height.max(1));
    let placed = layout_logo(cell_pixels, columns, rows);
    // 光と本体の線を白い覆いに描き，列ごとの色で背景に重ねる（光の上に本体を重ねる）．
    let glow = mask(width, height, &placed, GLOW_FACTOR);
    let body = mask(width, height, &placed, 1.0);
    let mut pixmap = Pixmap::new(width, height).expect("nonzero logo dimensions");
    let colors: Vec<Rgb> = (0..width).map(|x| logo_color_at(x as f32 + 0.5, cell_pixels)).collect();
    let (glow, body) = (glow.pixels(), body.pixels());
    for (index, pixel) in pixmap.pixels_mut().iter_mut().enumerate() {
        let hue = colors[index % width as usize];
        let mut rgb = blend(BG, hue, f32::from(glow[index].alpha()) / 255.0 * GLOW_ALPHA);
        rgb = blend(rgb, hue, f32::from(body[index].alpha()) / 255.0);
        *pixel = PremultipliedColorU8::from_rgba(rgb.0, rgb.1, rgb.2, 255).expect("opaque colour");
    }
    pixmap
}

/// 画像のキャッシュ鍵．
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TitleImageKey {
    pub cell_pixels: CellPixels,
    pub columns: u16,
    pub rows: u16,
}

/// ロゴの画像と protocol のキャッシュ（[`ImageCache`] を 1 枚だけ持つ形で使う）．
///
/// ロゴは状態を持たないので，鍵が変わらない限り 1 枚を使い回す．タイトル画面に戻っても作り直さない．
pub struct TitleImageCache {
    images: ImageCache<TitleImageKey>,
}

impl Default for TitleImageCache {
    fn default() -> Self {
        Self::new()
    }
}

impl TitleImageCache {
    pub fn new() -> Self {
        Self { images: ImageCache::new(1) }
    }

    /// これまでに画像と protocol を作った回数．
    pub fn build_count(&self) -> usize {
        self.images.build_count()
    }

    pub fn is_empty(&self) -> bool {
        self.images.is_empty()
    }

    pub fn clear(&mut self) {
        self.images.clear();
    }

    /// ロゴの protocol を返す．同じ鍵の protocol があれば作り直さない．
    pub fn protocol(&mut self, detection: &GraphicsDetection, columns: u16, rows: u16) -> Option<&Protocol> {
        self.images.protocol(
            detection,
            Size::new(columns, rows),
            |cell_pixels| TitleImageKey { cell_pixels, columns, rows },
            |cell_pixels| render_logo(cell_pixels, columns, rows),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphics::{GraphicsMode, GraphicsReason};
    use term_graphics::image_cache::pixmap_to_image;

    const CELLS: [CellPixels; 4] = [
        CellPixels::new(9, 20),
        CellPixels::new(8, 16),
        CellPixels::new(10, 21),
        CellPixels::new(7, 15),
    ];

    fn inked_in(pixmap: &Pixmap, (left, top, right, bottom): (f32, f32, f32, f32)) -> usize {
        let x0 = left.max(0.0).floor() as u32;
        let x1 = (right.ceil() as u32).min(pixmap.width());
        let y0 = top.max(0.0).floor() as u32;
        let y1 = (bottom.ceil() as u32).min(pixmap.height());
        (y0..y1)
            .flat_map(|y| (x0..x1).map(move |x| (x, y)))
            .filter(|&(x, y)| {
                let pixel = pixmap.pixel(x, y).unwrap();
                (pixel.red(), pixel.green(), pixel.blue()) != BG
            })
            .count()
    }

    #[test]
    fn logo_size_is_cells_times_cell_pixels() {
        assert_eq!((LOGO_COLUMNS, LOGO_ROWS), (35, 6));
        for cell in CELLS {
            let pixmap = render_logo(cell, LOGO_COLUMNS, LOGO_ROWS);
            assert_eq!(pixmap.width(), 35 * u32::from(cell.width), "{cell:?}");
            assert_eq!(pixmap.height(), 6 * u32::from(cell.height), "{cell:?}");
            assert_eq!(pixmap_to_image(pixmap).dimensions(), logo_pixel_size(cell, LOGO_COLUMNS, LOGO_ROWS));
        }
    }

    #[test]
    fn each_of_the_three_letters_has_pixels_inside_the_image() {
        for cell in CELLS {
            let (width, height) = logo_pixel_size(cell, LOGO_COLUMNS, LOGO_ROWS);
            let pixmap = render_logo(cell, LOGO_COLUMNS, LOGO_ROWS);
            let placed = layout_logo(cell, LOGO_COLUMNS, LOGO_ROWS);
            assert_eq!(placed.iter().map(|item| item.character).collect::<String>(), "NIM");
            for item in &placed {
                let (left, top, right, bottom) = item.ink_box();
                assert!(left >= -0.01 && right <= width as f32 + 0.01, "{cell:?} {item:?}");
                assert!(top >= -0.01 && bottom <= height as f32 + 0.01, "{cell:?} {item:?}");
                let inked = inked_in(&pixmap, (item.left, item.top, item.left + item.width, item.top + item.height));
                assert!(inked > 50, "{cell:?} letter {} drew {inked} pixels", item.character);
            }
            for pair in placed.windows(2) {
                assert!(pair[0].ink_box().2 < pair[1].left, "{cell:?} {pair:?}");
            }
            assert!(placed[0].height > f32::from(cell.height) * 3.0, "{cell:?} logo is too small");
        }
    }

    #[test]
    fn colours_shift_from_left_to_right_and_do_not_depend_on_time() {
        let cell = CELLS[0];
        let placed = layout_logo(cell, LOGO_COLUMNS, LOGO_ROWS);
        let (n, m) = (placed[0], placed[2]);
        assert_ne!(logo_color_at(n.left, cell), logo_color_at(m.left + m.width, cell));
        assert_eq!(
            render_logo(cell, LOGO_COLUMNS, LOGO_ROWS).data(),
            render_logo(cell, LOGO_COLUMNS, LOGO_ROWS).data()
        );
    }

    #[test]
    fn logo_area_matches_the_text_logo_and_falls_back_when_narrow() {
        let logo = Rect::new(3, 7, 80, 6);
        assert_eq!(logo_area(logo), Some(Rect::new(3 + (80 - 34) / 2, 7, 35, 6)));
        assert_eq!(logo_area(Rect::new(0, 0, 34, 6)), None);
        assert_eq!(logo_area(Rect::new(0, 0, 80, 5)), None);
    }

    #[test]
    fn cache_builds_once_per_key() {
        let mut detection = GraphicsDetection {
            mode: GraphicsMode::Kitty,
            cell_pixels: Some(CELLS[0]),
            reason: GraphicsReason::QueryUnavailable,
        };
        let mut cache = TitleImageCache::new();
        assert!(cache.protocol(&GraphicsDetection::default(), LOGO_COLUMNS, LOGO_ROWS).is_none());
        assert!(cache.is_empty());
        assert!(cache.protocol(&detection, LOGO_COLUMNS, LOGO_ROWS).is_some());
        assert!(cache.protocol(&detection, LOGO_COLUMNS, LOGO_ROWS).is_some());
        assert_eq!(cache.build_count(), 1, "the logo was rebuilt for the same key");
        detection.cell_pixels = Some(CELLS[1]);
        assert!(cache.protocol(&detection, LOGO_COLUMNS, LOGO_ROWS).is_some());
        assert_eq!(cache.build_count(), 2);
    }

    /// ロゴを PNG に書き出す（目で確かめる用）．`UI_IMAGE_PNG_DIR` に出力先のディレクトリを渡す．
    #[test]
    #[ignore]
    fn logo_png_export() {
        let Some(dir) = std::env::var_os("UI_IMAGE_PNG_DIR") else {
            println!("UI_IMAGE_PNG_DIR is not set; nothing written");
            return;
        };
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("logo_9x20.png");
        pixmap_to_image(render_logo(CELLS[0], LOGO_COLUMNS, LOGO_ROWS)).save(&path).unwrap();
        println!("wrote {}", path.display());
    }
}
