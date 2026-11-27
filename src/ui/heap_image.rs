//! 石の山を 1 枚の画像に描き，端末の画像プロトコルで置く．
//!
//! 画像の領域は文字の描画（`draw_heaps`）の «山の列と地面» の部分，つまり盤面の枠の内側の
//! 上端から地面の行までにぴったり合わせる．山の下のラベル・個数・メッセージの行は文字のまま．
//! 石の並び（1 段 1 石，`heap_color` と偶数段・奇数段の濃淡）は文字の描画と同じで，
//! 石は角を丸めた長方形で描く．取る予定の石は，文字の描画のような明滅はさせず
//! DANGER 色の枠で示す（画像を送り直さないため）．取られた石は浮かびながら細く暗くなって消える．
//! [`HeapImageCache`] は «山の状態・選択・取る数・アニメーションの進み（量子化）・1 セルの画素数» を鍵に，
//! 同じ鍵の画像と protocol を作り直さずに使い回す．

use ratatui::layout::{Rect, Size};
use ratatui_image::protocol::Protocol;
use term_graphics::image_cache::ImageCache;
use tiny_skia::{Color, FillRule, Paint, Path, PathBuilder, Pixmap, Transform};

use super::{BG, COLUMN_BG, CPU, DANGER, GROUND, HUMAN, Rgb, heap_color, lerp, shade};
use crate::app::{App, MAX_STONES};
use crate::game::Side;
use crate::graphics::{CellPixels, GraphicsDetection};

/// 山と山の間の空き（セル）．
pub const HEAP_GAP: u16 = 3;
/// 取られた石のアニメーションの進みを何段に量子化するか．
pub const REMOVAL_STEPS: u16 = 12;
/// キャッシュに持つ画像の数の上限（アニメーションの 1 回分が収まる数）．
const CACHE_LIMIT: usize = 32;
/// 取る予定の石の DANGER 色の枠の太さ（1 セルの幅に対する比）と最小値（画素）．
const MARK_FRAME: f32 = 0.34;
const MIN_MARK_FRAME: f32 = 3.0;

/// 山の列の横の配置（セル）．文字の描画と画像で同じものを使う．
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeapColumns {
    /// 1 つの山の列の幅．
    pub width: u16,
    /// 山と山の間の空き．
    pub gap: u16,
    /// 全部の山の列の幅．
    pub total: u16,
    /// 最初の列の左端（領域の左端からの距離）．
    pub left: u16,
}

impl HeapColumns {
    /// 幅 `width` の領域に `count` 個の山を並べる．
    pub fn new(width: u16, count: u16) -> Self {
        let count = count.max(1);
        let gap = HEAP_GAP;
        let column = (width.saturating_sub(gap * (count - 1)) / count).clamp(5, 11);
        let total = column * count + gap * (count - 1);
        Self {
            width: column,
            gap,
            total,
            left: width.saturating_sub(total) / 2,
        }
    }

    /// `index` 番目の山の列の左端（領域の左端からの距離）．
    pub fn column_left(&self, index: usize) -> u16 {
        self.left + index as u16 * (self.width + self.gap)
    }
}

/// 盤面の枠の内側 `area` のうち，画像で描く領域（上端から地面の行まで）．
/// 文字の描画の地面は `area.bottom() - 5` の行なので，高さは `area.height - 4`．
pub fn heap_image_area(area: Rect) -> Rect {
    Rect::new(area.x, area.y, area.width, area.height.saturating_sub(4))
}

/// 画像で描けるだけの大きさがあるか（全部の石と選択中の背景が入る高さ）．
pub fn fits(image_area: Rect) -> bool {
    image_area.width >= 5 && image_area.height >= MAX_STONES as u16 + 2
}

/// 取られた石のアニメーションの状態．
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RemovalScene {
    pub heap: usize,
    /// 取る前の個数．
    pub from: u32,
    pub take: u32,
    /// 人間が取ったか（光の色が変わる）．
    pub by_human: bool,
    /// 進み（0..=[`REMOVAL_STEPS`]）．
    pub step: u16,
}

impl RemovalScene {
    /// 進み（0.0..=1.0）．
    pub fn progress(&self) -> f32 {
        f32::from(self.step.min(REMOVAL_STEPS)) / f32::from(REMOVAL_STEPS)
    }
}

/// 画像 1 枚の中身．画像の大きさ（セル数）を含む．
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct HeapScene {
    pub columns: u16,
    pub rows: u16,
    pub heaps: Vec<u32>,
    /// 選択中の山（選択を見せないときは `None`）．
    pub selected: Option<usize>,
    /// 取る予定の数（選択を見せないときは 0）．
    pub take: u32,
    pub removal: Option<RemovalScene>,
}

/// 進み `progress`（0.0..=1.0）を量子化する．
pub fn removal_step(progress: f32) -> u16 {
    (progress.clamp(0.0, 1.0) * f32::from(REMOVAL_STEPS)).round() as u16
}

impl HeapScene {
    /// アプリの状態から，`columns` × `rows` セルの画像の中身を作る．
    pub fn from_app(app: &App, columns: u16, rows: u16) -> Self {
        let selected = app.show_selection().then_some(app.cursor);
        Self {
            columns,
            rows,
            heaps: app.game.heaps.clone(),
            selected,
            take: if selected.is_some() { app.take } else { 0 },
            removal: app.removal.as_ref().map(|removal| RemovalScene {
                heap: removal.heap,
                from: removal.from,
                take: removal.take,
                by_human: removal.by == Side::Human,
                step: removal_step(removal.progress()),
            }),
        }
    }

    /// 地面の行（画像の上端からの距離）．
    pub fn ground_row(&self) -> u16 {
        self.rows.saturating_sub(1)
    }

    /// 一番下の石の行．
    pub fn base_row(&self) -> u16 {
        self.rows.saturating_sub(2)
    }

    /// 選択中の背景の上端の行．
    pub fn top_row(&self) -> u16 {
        self.base_row().saturating_sub(MAX_STONES as u16)
    }

    /// 山の列の横の配置．
    pub fn layout(&self) -> HeapColumns {
        HeapColumns::new(self.columns, self.heaps.len() as u16)
    }

    /// `heap` 番目の山の `stone` 段目（0 が一番下）が取る予定の石か．
    pub fn is_marked(&self, heap: usize, stone: u32) -> bool {
        self.selected == Some(heap) && stone >= self.heaps[heap].saturating_sub(self.take)
    }

    /// `heap` 番目の山の `stone` 段目の石の色（取る予定の印を除く）．
    pub fn stone_color(heap: usize, stone: u32) -> Rgb {
        let base = heap_color(heap);
        if stone.is_multiple_of(2) { base } else { shade(base, -22) }
    }
}

/// 画像の大きさ（画素）．
pub fn heap_pixel_size(cell_pixels: CellPixels, columns: u16, rows: u16) -> (u32, u32) {
    (
        u32::from(columns) * u32::from(cell_pixels.width),
        u32::from(rows) * u32::from(cell_pixels.height),
    )
}

fn color(rgb: Rgb, alpha: u8) -> Color {
    Color::from_rgba8(rgb.0, rgb.1, rgb.2, alpha)
}

fn fill(pixmap: &mut Pixmap, path: &Path, rgb: Rgb, alpha: u8) {
    let mut paint = Paint::default();
    paint.set_color(color(rgb, alpha));
    paint.anti_alias = true;
    pixmap.fill_path(path, &paint, FillRule::Winding, Transform::identity(), None);
}

/// 角を丸めた長方形．
fn round_rect(x: f32, y: f32, width: f32, height: f32, radius: f32) -> Option<Path> {
    if width <= 0.0 || height <= 0.0 {
        return None;
    }
    let radius = radius.min(width / 2.0).min(height / 2.0).max(0.0);
    let (right, bottom) = (x + width, y + height);
    // 円弧を 3 次ベジェで近似する係数．
    let c = radius * 0.552_284_8;
    let mut builder = PathBuilder::new();
    builder.move_to(x + radius, y);
    builder.line_to(right - radius, y);
    builder.cubic_to(right - radius + c, y, right, y + radius - c, right, y + radius);
    builder.line_to(right, bottom - radius);
    builder.cubic_to(right, bottom - radius + c, right - radius + c, bottom, right - radius, bottom);
    builder.line_to(x + radius, bottom);
    builder.cubic_to(x + radius - c, bottom, x, bottom - radius + c, x, bottom - radius);
    builder.line_to(x, y + radius);
    builder.cubic_to(x, y + radius - c, x + radius - c, y, x + radius, y);
    builder.close();
    builder.finish()
}

/// 1 個の石を描く．`left`・`row` はセル単位（小数可），`width` はセル数．`frame` は枠の色．
fn draw_stone(pixmap: &mut Pixmap, cell: CellPixels, left: f32, row: f32, width: f32, rgb: Rgb, frame: Option<Rgb>) {
    let (cw, ch) = (f32::from(cell.width), f32::from(cell.height));
    let x = left * cw + 1.0;
    let w = width * cw - 2.0;
    let y = row * ch + ch * 0.1;
    let h = ch * 0.8;
    if w <= 0.0 {
        return;
    }
    let radius = h * 0.45;
    let mut body = (x, y, w, h);
    if let Some(frame) = frame {
        // 枠は外側の丸い長方形を塗り，その内側に石を重ねて作る．
        if let Some(path) = round_rect(x, y, w, h, radius) {
            fill(pixmap, &path, frame, 255);
        }
        let inset = (cw * MARK_FRAME).max(MIN_MARK_FRAME).min(h / 3.0);
        body = (x + inset, y + inset, w - 2.0 * inset, h - 2.0 * inset);
    }
    let (bx, by, bw, bh) = body;
    if let Some(path) = round_rect(bx, by, bw, bh, (radius - (h - bh) / 2.0).max(1.0)) {
        fill(pixmap, &path, rgb, 255);
    }
    // 上の縁に明るい筋，下の縁に影を入れて丸みを出す．
    let light = shade(rgb, 55);
    if let Some(path) = round_rect(bx + bw * 0.12, by + bh * 0.14, bw * 0.5, bh * 0.2, bh * 0.1) {
        fill(pixmap, &path, light, 150);
    }
    let dark = shade(rgb, -50);
    if let Some(path) = round_rect(bx + bw * 0.2, by + bh * 0.8, bw * 0.6, bh * 0.12, bh * 0.06) {
        fill(pixmap, &path, dark, 120);
    }
}

/// 石の山を 1 枚の画像に描く．大きさは «セル数 × 1 セルの画素数» にぴったり合う．
pub fn render_heaps(scene: &HeapScene, cell: CellPixels) -> Pixmap {
    let (width, height) = heap_pixel_size(cell, scene.columns, scene.rows);
    let mut pixmap = Pixmap::new(width.max(1), height.max(1)).expect("nonzero heap image dimensions");
    pixmap.fill(color(BG, 255));
    let (cw, ch) = (f32::from(cell.width), f32::from(cell.height));
    let layout = scene.layout();
    let ground_row = scene.ground_row();
    let base_row = scene.base_row();
    let top_row = scene.top_row();

    // 地面．文字の描画と同じく，列の左右に 2 セルはみ出す．
    let ground_left = layout.left.saturating_sub(2);
    let ground_right = (layout.left + layout.total + 2).min(scene.columns);
    if let Some(path) = round_rect(
        f32::from(ground_left) * cw,
        f32::from(ground_row) * ch + ch * 0.15,
        f32::from(ground_right.saturating_sub(ground_left)) * cw,
        ch * 0.7,
        ch * 0.2,
    ) {
        fill(&mut pixmap, &path, GROUND, 255);
    }

    for (index, &count) in scene.heaps.iter().enumerate() {
        let x = layout.column_left(index);
        let base = heap_color(index);
        if scene.selected == Some(index) {
            let left = f32::from(x.saturating_sub(1));
            let right = f32::from((x + layout.width + 1).min(scene.columns));
            if let Some(path) = round_rect(
                left * cw,
                f32::from(top_row) * ch,
                (right - left) * cw,
                f32::from(ground_row - top_row) * ch,
                cw * 0.6,
            ) {
                fill(&mut pixmap, &path, COLUMN_BG, 255);
            }
        }
        let stone_width = f32::from(layout.width.saturating_sub(2));
        for stone in 0..count {
            let Some(row) = base_row.checked_sub(stone as u16) else {
                continue;
            };
            let marked = scene.is_marked(index, stone);
            let rgb = HeapScene::stone_color(index, stone);
            let (rgb, frame) = if marked { (lerp(rgb, DANGER, 0.5), Some(DANGER)) } else { (rgb, None) };
            draw_stone(&mut pixmap, cell, f32::from(x + 1), f32::from(row), stone_width, rgb, frame);
        }

        // 取られた石: 浮かび上がりながら細く，暗くなって消える．
        if let Some(removal) = scene.removal.filter(|removal| removal.heap == index) {
            let progress = removal.progress();
            let rise = progress * 3.0;
            let inset = progress * stone_width / 2.0;
            let flash = if removal.by_human { HUMAN } else { CPU };
            let rgb = lerp(lerp(flash, base, 0.4), BG, progress);
            let width = stone_width - 2.0 * inset;
            if width > 0.05 {
                for stone in removal.from.saturating_sub(removal.take)..removal.from {
                    let row = f32::from(base_row) - stone as f32 - rise;
                    draw_stone(&mut pixmap, cell, f32::from(x + 1) + inset, row, width, rgb, None);
                }
            }
        }
    }
    pixmap
}

/// 画像のキャッシュ鍵．
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct HeapImageKey {
    pub scene: HeapScene,
    pub cell_pixels: CellPixels,
}

/// 石の山の画像と protocol のキャッシュ．
pub struct HeapImageCache {
    images: ImageCache<HeapImageKey>,
}

impl Default for HeapImageCache {
    fn default() -> Self {
        Self::new()
    }
}

impl HeapImageCache {
    pub fn new() -> Self {
        Self {
            images: ImageCache::new(CACHE_LIMIT),
        }
    }

    /// これまでに画像と protocol を作った回数．
    pub fn build_count(&self) -> usize {
        self.images.build_count()
    }

    pub fn len(&self) -> usize {
        self.images.len()
    }

    pub fn is_empty(&self) -> bool {
        self.images.is_empty()
    }

    pub fn clear(&mut self) {
        self.images.clear();
    }

    /// 石の山の protocol を返す．同じ鍵の protocol があれば作り直さない．
    pub fn protocol(&mut self, detection: &GraphicsDetection, scene: &HeapScene) -> Option<&Protocol> {
        self.images.protocol(
            detection,
            Size::new(scene.columns, scene.rows),
            |cell_pixels| HeapImageKey {
                scene: scene.clone(),
                cell_pixels,
            },
            |cell_pixels| render_heaps(scene, cell_pixels),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphics::{GraphicsMode, GraphicsReason};
    use std::time::Instant;
    use term_graphics::image_cache::pixmap_to_image;

    const CELL: CellPixels = CellPixels::new(9, 20);
    const CELLS: [CellPixels; 4] = [CELL, CellPixels::new(8, 16), CellPixels::new(10, 21), CellPixels::new(7, 15)];
    /// 90×26 の対局画面での画像の大きさ（盤面の枠の内側 52×18 のうち上の 14 行）．
    const COLUMNS: u16 = 52;
    const ROWS: u16 = 14;

    fn scene(heaps: &[u32]) -> HeapScene {
        HeapScene {
            columns: COLUMNS,
            rows: ROWS,
            heaps: heaps.to_vec(),
            selected: None,
            take: 0,
            removal: None,
        }
    }

    fn rgb_at(pixmap: &Pixmap, x: u32, y: u32) -> Rgb {
        let pixel = pixmap.pixel(x, y).expect("pixel inside the image");
        (pixel.red(), pixel.green(), pixel.blue())
    }

    /// セルの矩形（画像の左上からのセル単位）の中の画素．
    fn cells_pixels(pixmap: &Pixmap, cell: CellPixels, area: Rect) -> Vec<Rgb> {
        let (cw, ch) = (u32::from(cell.width), u32::from(cell.height));
        let (x0, y0) = (u32::from(area.x) * cw, u32::from(area.y) * ch);
        let (x1, y1) = (u32::from(area.right()) * cw, u32::from(area.bottom()) * ch);
        (y0..y1.min(pixmap.height()))
            .flat_map(|y| (x0..x1.min(pixmap.width())).map(move |x| (x, y)))
            .map(|(x, y)| rgb_at(pixmap, x, y))
            .collect()
    }

    /// `heap` 番目の山の `row` 行の石の領域（セル）．
    fn stone_cells(scene: &HeapScene, heap: usize, row: u16) -> Rect {
        let layout = scene.layout();
        Rect::new(layout.column_left(heap) + 1, row, layout.width - 2, 1)
    }

    #[test]
    fn heap_columns_match_the_text_layout_at_minimum_size() {
        // 90×26 の盤面の内側は幅 52．山 4 つで列の幅 10，全体 49，左の余白 1．
        let layout = HeapColumns::new(52, 4);
        assert_eq!(
            layout,
            HeapColumns {
                width: 10,
                gap: 3,
                total: 49,
                left: 1
            }
        );
        assert_eq!(layout.column_left(2), 1 + 2 * 13);
        assert_eq!(heap_image_area(Rect::new(1, 4, 52, 18)), Rect::new(1, 4, 52, 14));
        assert!(fits(Rect::new(0, 0, 52, 14)));
        assert!(!fits(Rect::new(0, 0, 52, 10)));
    }

    #[test]
    fn image_size_is_cells_times_cell_pixels() {
        for cell in CELLS {
            for (columns, rows) in [(COLUMNS, ROWS), (80, 20)] {
                let mut scene = scene(&[1, 3, 5, 7]);
                scene.columns = columns;
                scene.rows = rows;
                let pixmap = render_heaps(&scene, cell);
                assert_eq!(pixmap.width(), u32::from(columns) * u32::from(cell.width), "{cell:?}");
                assert_eq!(pixmap.height(), u32::from(rows) * u32::from(cell.height), "{cell:?}");
                assert_eq!(pixmap_to_image(pixmap).dimensions(), heap_pixel_size(cell, columns, rows));
            }
        }
    }

    #[test]
    fn rows_with_stones_have_the_heap_colour_and_empty_rows_do_not() {
        for cell in CELLS {
            let scene = scene(&[1, 3, 5, 7]);
            let pixmap = render_heaps(&scene, cell);
            let base_row = scene.base_row();
            for (heap, &count) in scene.heaps.iter().enumerate() {
                for stone in 0..MAX_STONES {
                    let row = base_row - stone as u16;
                    let pixels = cells_pixels(&pixmap, cell, stone_cells(&scene, heap, row));
                    let expected = HeapScene::stone_color(heap, stone);
                    assert_eq!(pixels.contains(&expected), stone < count, "{cell:?} heap {heap} stone {stone}");
                    // 無い段は背景だけ．
                    if stone >= count {
                        assert!(pixels.iter().all(|&pixel| pixel == BG), "{cell:?} heap {heap} stone {stone}");
                    }
                }
            }
            // 地面．
            let ground = Rect::new(0, scene.ground_row(), COLUMNS, 1);
            assert!(cells_pixels(&pixmap, cell, ground).contains(&GROUND), "{cell:?}");
        }
    }

    #[test]
    fn selected_heap_has_the_column_background_and_marked_stones_a_danger_frame() {
        for cell in CELLS {
            let mut scene = scene(&[1, 3, 5, 7]);
            let plain = render_heaps(&scene, cell);
            scene.selected = Some(2);
            scene.take = 2;
            let pixmap = render_heaps(&scene, cell);
            let layout = scene.layout();
            let column = Rect::new(
                layout.column_left(2) - 1,
                scene.top_row(),
                layout.width + 2,
                scene.ground_row() - scene.top_row(),
            );
            assert!(cells_pixels(&pixmap, cell, column).contains(&COLUMN_BG), "{cell:?}");
            assert!(!cells_pixels(&plain, cell, column).contains(&COLUMN_BG), "{cell:?}");
            for other in [0, 1, 3] {
                let rect = Rect::new(layout.column_left(other), 0, layout.width, ROWS);
                assert!(!cells_pixels(&pixmap, cell, rect).contains(&COLUMN_BG), "{cell:?} heap {other}");
            }

            let base_row = scene.base_row();
            for stone in 0..5 {
                let pixels = cells_pixels(&pixmap, cell, stone_cells(&scene, 2, base_row - stone as u16));
                assert_eq!(pixels.contains(&DANGER), stone >= 3, "{cell:?} stone {stone}");
            }
            assert!(!cells_pixels(&plain, cell, Rect::new(0, 0, COLUMNS, ROWS)).contains(&DANGER));
        }
    }

    #[test]
    fn removal_progress_changes_pixels_and_key_and_the_same_state_keeps_the_key() {
        let mut start = scene(&[1, 3, 2, 7]);
        start.removal = Some(RemovalScene {
            heap: 2,
            from: 5,
            take: 3,
            by_human: true,
            step: 0,
        });
        let mut end = start.clone();
        end.removal.as_mut().unwrap().step = REMOVAL_STEPS;
        assert_ne!(render_heaps(&start, CELL).data(), render_heaps(&end, CELL).data());
        let key = |scene: &HeapScene| HeapImageKey {
            scene: scene.clone(),
            cell_pixels: CELL,
        };
        assert_ne!(key(&start), key(&end));
        assert_eq!(key(&start), key(&start.clone()));
        assert_eq!(removal_step(0.0), 0);
        assert_eq!(removal_step(1.0), REMOVAL_STEPS);
        assert_eq!(removal_step(0.51), removal_step(0.52), "nearby progress shares one image");

        // 進み 0 では取られた石が元の位置に見え，1 では消えている．
        let rows = |scene: &HeapScene| {
            let pixmap = render_heaps(scene, CELL);
            let layout = scene.layout();
            cells_pixels(&pixmap, CELL, Rect::new(layout.column_left(2), 0, layout.width, scene.base_row() - 1))
                .into_iter()
                .filter(|&pixel| pixel != BG)
                .count()
        };
        assert!(rows(&start) > 0);
        assert_eq!(rows(&end), 0);
    }

    #[test]
    fn scene_from_app_follows_selection_and_removal() {
        let mut app = App::new();
        app.setup = crate::app::Setup::Classic;
        app.first = Side::Human;
        app.start();
        app.cursor = 3;
        app.take = 2;
        assert!(app.human_can_act());
        let scene = HeapScene::from_app(&app, COLUMNS, ROWS);
        assert_eq!((scene.selected, scene.take, scene.removal), (Some(3), 2, None));
        assert_eq!(scene.heaps, app.game.heaps);
        assert_eq!(scene, HeapScene::from_app(&app, COLUMNS, ROWS));

        app.on_key(ratatui::crossterm::event::KeyEvent::from(ratatui::crossterm::event::KeyCode::Enter));
        let scene = HeapScene::from_app(&app, COLUMNS, ROWS);
        assert_eq!((scene.selected, scene.take), (None, 0), "selection shown during the removal");
        let removal = scene.removal.expect("removal after taking");
        assert_eq!((removal.heap, removal.take, removal.by_human), (3, 2, true));
        assert!(removal.step <= REMOVAL_STEPS);
    }

    #[test]
    fn cache_builds_once_per_key() {
        let mut detection = GraphicsDetection {
            mode: GraphicsMode::Kitty,
            cell_pixels: Some(CELL),
            reason: GraphicsReason::QueryUnavailable,
        };
        let mut cache = HeapImageCache::new();
        assert!(cache.protocol(&GraphicsDetection::default(), &scene(&[1, 2])).is_none());
        assert_eq!(cache.build_count(), 0);
        let one = scene(&[1, 3, 5, 7]);
        assert!(cache.protocol(&detection, &one).is_some());
        assert!(cache.protocol(&detection, &one.clone()).is_some());
        assert_eq!(cache.build_count(), 1, "rebuilt for the same scene");
        let mut two = one.clone();
        two.selected = Some(1);
        two.take = 1;
        assert!(cache.protocol(&detection, &two).is_some());
        assert_eq!(cache.build_count(), 2);
        detection.cell_pixels = Some(CELLS[1]);
        assert!(cache.protocol(&detection, &two).is_some());
        assert_eq!((cache.build_count(), cache.len()), (3, 1));
    }

    /// 石の山の画像を PNG に書き出す（目で確かめる用）．`UI_IMAGE_PNG_DIR` に出力先のディレクトリを渡す．
    #[test]
    #[ignore]
    fn heap_image_png_export() {
        let Some(dir) = std::env::var_os("UI_IMAGE_PNG_DIR") else {
            println!("UI_IMAGE_PNG_DIR is not set; nothing written");
            return;
        };
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).unwrap();

        let mut select = scene(&[1, 3, 5, 7]);
        select.selected = Some(3);
        select.take = 3;
        let mut removal = scene(&[1, 3, 2, 7]);
        removal.removal = Some(RemovalScene {
            heap: 2,
            from: 5,
            take: 3,
            by_human: true,
            step: REMOVAL_STEPS * 2 / 5,
        });
        for (name, scene) in [("heaps_select_9x20.png", select), ("heaps_removal_9x20.png", removal)] {
            let path = dir.join(name);
            pixmap_to_image(render_heaps(&scene, CELL)).save(&path).unwrap();
            println!("wrote {}", path.display());
        }
    }

    /// 石の山の画像 1 回の作成時間（1 セル 9×20 画素，山 4 つ・最大の石の数）．release で 2 ms 以内．
    #[test]
    #[ignore]
    fn heap_image_render_time() {
        let mut scene = scene(&[MAX_STONES; 4]);
        scene.selected = Some(1);
        scene.take = MAX_STONES;
        let runs = 300_u32;
        for _ in 0..20 {
            std::hint::black_box(render_heaps(&scene, CELL));
        }
        let started = Instant::now();
        for _ in 0..runs {
            std::hint::black_box(pixmap_to_image(render_heaps(std::hint::black_box(&scene), CELL)));
        }
        let elapsed = started.elapsed() / runs;
        println!(
            "heap image {}x{} cells ({}x{} px): {:.3} ms per image",
            scene.columns,
            scene.rows,
            u32::from(scene.columns) * 9,
            u32::from(scene.rows) * 20,
            elapsed.as_secs_f64() * 1000.0
        );
        if !cfg!(debug_assertions) {
            assert!(elapsed.as_secs_f64() < 0.002, "heap image took {elapsed:?}");
        }
    }
}
