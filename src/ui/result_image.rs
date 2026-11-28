//! 結果画面の画像: 対局の縮図と評価の推移の帯（設計書 §4.1・§4.2）．
//!
//! Nim の終局は石が 0 個なので，最終局面の代わりに «開始時の山» を小さく描き，各石をそれを取った側の色で塗る
//! （縮図）．勝敗を決めた最後の手で取った石は DANGER 色の枠で示す．まだ取られていない石（終わっていない棋譜）は
//! 暗い色のまま残す．
//! 帯は 1 手 1 区画で，各手を指した後の局面の理論値（`analysis::evaluation_trail`）を «勝ちの側の色» で塗り，
//! 悪手の区画の上に指した側の色の三角を付ける．
//! どちらも大きさは «セル数 × 1 セルの画素数» にぴったり合わせる．
//! [`ResultImageCache`] は «中身＋1 セルの画素数＋セル数» を鍵に，画像と protocol を作り直さずに使い回す．

use ratatui::layout::Size;
use ratatui_image::protocol::Protocol;
use term_graphics::image_cache::ImageCache;
use tiny_skia::{Color, FillRule, Paint, Path, PathBuilder, Pixmap, Rect, Transform};

use super::{BG, DANGER, GROUND, Rgb, side_color};
use crate::analysis::TrailPoint;
use crate::game::{Move, Side};
use crate::graphics::{CellPixels, GraphicsDetection};

/// 縮図の幅と高さ（セル）．
pub const MINI_COLUMNS: u16 = 12;
pub const MINI_ROWS: u16 = 6;
/// 帯の高さ（セル）．
pub const BAND_ROWS: u16 = 2;
/// 1 区画の最小の幅（画素）．これより細くなるときは最後の «帯の幅 ÷ 2» 手だけを描く．
pub const MIN_SEGMENT_PIXELS: u32 = 2;
/// まだ取られていない石の色．
pub const UNTAKEN: Rgb = (72, 72, 100);
/// 縮図で 1 つの山に使う高さの最小の段数（山が低いときに石が縦長になりすぎないように）．
const MINI_MIN_LEVELS: u32 = 5;

/// 同時に持っておく画像（protocol）の数の上限．
const CACHE_LIMIT: usize = 16;

/// 縮図の石 1 個．
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MiniStone {
    /// 取った側の色（まだ取られていなければ [`UNTAKEN`]）．
    pub color: Rgb,
    /// 勝敗を決めた最後の手で取った石か（DANGER 色の枠を付ける）．
    pub last: bool,
}

/// 縮図の中身: 開始時の山ごとに，下から順の石．
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct MiniScene {
    pub heaps: Vec<Vec<MiniStone>>,
}

impl MiniScene {
    /// 開始時の山 `initial` と着手列 `history` から作る．石は山の上から取られる．
    /// `finished` のとき（終局した対局）は，最後の手で取った石に印を付ける．
    pub fn from_history(initial: &[u32], history: &[(Side, Move)], finished: bool) -> Self {
        let mut heaps: Vec<Vec<MiniStone>> = initial
            .iter()
            .map(|&count| vec![MiniStone { color: UNTAKEN, last: false }; count as usize])
            .collect();
        let mut remaining = initial.to_vec();
        for (index, &(side, mv)) in history.iter().enumerate() {
            let Some(count) = remaining.get_mut(mv.heap) else {
                break;
            };
            if mv.take == 0 || mv.take > *count {
                break;
            }
            let last = finished && index + 1 == history.len();
            for stone in (*count - mv.take)..*count {
                heaps[mv.heap][stone as usize] = MiniStone {
                    color: side_color(side),
                    last,
                };
            }
            *count -= mv.take;
        }
        Self { heaps }
    }
}

/// 縮図の石 1 個の矩形（画素．左・上・幅・高さ）．整数の画素にそろえる．
pub fn mini_stone_rect(scene: &MiniScene, cell: CellPixels, columns: u16, rows: u16, heap: usize, stone: usize) -> (f32, f32, f32, f32) {
    let width = f32::from(columns) * f32::from(cell.width);
    let height = f32::from(rows) * f32::from(cell.height);
    let count = scene.heaps.len().max(1) as f32;
    let levels = scene.heaps.iter().map(Vec::len).max().unwrap_or(0).max(MINI_MIN_LEVELS as usize) as f32;
    let ground = mini_ground_top(height);
    let top_pad = (height * 0.04).round();
    let pitch = ((ground - top_pad) / levels).floor().max(2.0);
    let slot = width / count;
    let stone_width = (slot * 0.72).floor().max(1.0);
    let stone_height = (pitch * 0.8).floor().max(1.0);
    let left = (slot * heap as f32 + (slot - stone_width) / 2.0).round();
    let top = ground - pitch * (stone as f32 + 1.0) + ((pitch - stone_height) / 2.0).floor();
    (left, top, stone_width, stone_height)
}

/// 縮図の地面の上端（画素）．
fn mini_ground_top(height: f32) -> f32 {
    (height * 0.93).floor()
}

/// 縮図の DANGER 色の枠の太さ（画素）．
pub fn mini_frame_width(stone_height: f32) -> f32 {
    (stone_height * 0.25).round().clamp(1.0, 4.0)
}

/// 対局の縮図を `columns` × `rows` セルの画像に描く．
pub fn render_mini(scene: &MiniScene, cell: CellPixels, columns: u16, rows: u16) -> Pixmap {
    let width = u32::from(columns) * u32::from(cell.width);
    let height = u32::from(rows) * u32::from(cell.height);
    let mut pixmap = Pixmap::new(width.max(1), height.max(1)).expect("nonzero mini dimensions");
    pixmap.fill(color(BG, 255));
    let ground = mini_ground_top(height as f32);
    if let Some(rect) = Rect::from_xywh(0.0, ground, width as f32, (height as f32 - ground).max(1.0)) {
        pixmap.fill_rect(rect, &solid(GROUND), Transform::identity(), None);
    }
    for (heap, stones) in scene.heaps.iter().enumerate() {
        for (index, stone) in stones.iter().enumerate() {
            let (x, y, w, h) = mini_stone_rect(scene, cell, columns, rows, heap, index);
            let radius = (h * 0.3).min(w / 2.0);
            if stone.last {
                let frame = mini_frame_width(h);
                fill_round_rect(&mut pixmap, x, y, w, h, radius, DANGER);
                fill_round_rect(
                    &mut pixmap,
                    x + frame,
                    y + frame,
                    w - 2.0 * frame,
                    h - 2.0 * frame,
                    (radius - frame).max(0.0),
                    stone.color,
                );
            } else {
                fill_round_rect(&mut pixmap, x, y, w, h, radius, stone.color);
            }
        }
    }
    pixmap
}

fn fill_round_rect(pixmap: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, radius: f32, rgb: Rgb) {
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    if radius < 0.5 {
        if let Some(rect) = Rect::from_xywh(x, y, w, h) {
            pixmap.fill_rect(rect, &solid(rgb), Transform::identity(), None);
        }
        return;
    }
    if let Some(path) = round_rect(x, y, w, h, radius) {
        let mut paint = solid(rgb);
        paint.anti_alias = true;
        pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
    }
}

/// 角を丸めた長方形．
fn round_rect(x: f32, y: f32, width: f32, height: f32, radius: f32) -> Option<Path> {
    let radius = radius.min(width / 2.0).min(height / 2.0).max(0.0);
    let (right, bottom) = (x + width, y + height);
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

/// 帯の 1 区画の絵．
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BandSegment {
    /// 区画の色（その手の後で勝ちの側の色）．
    pub color: Rgb,
    /// 悪手なら，指した側の色（三角の印の色）．
    pub blunder: Option<Rgb>,
}

/// `perspective` の側から見た値の色: 勝ち＝`perspective` の色，負け＝相手の色．
pub fn trail_color(perspective_wins: bool, perspective: Side) -> Rgb {
    if perspective_wins {
        side_color(perspective)
    } else {
        side_color(perspective.other())
    }
}

/// 帯の値を区画の絵にする．
pub fn band_segments(points: &[TrailPoint], perspective: Side) -> Vec<BandSegment> {
    points
        .iter()
        .map(|point| BandSegment {
            color: trail_color(point.perspective_wins, perspective),
            blunder: point.blunder.then(|| side_color(point.mover)),
        })
        .collect()
}

/// 帯をどう切り詰めるか．
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BandWindow {
    /// 前を省いたか（左端の 1 セルに «…» を出し，画像はその右から始まる）．
    pub ellipsis: bool,
    /// 描く最初の手（0 始まり）．
    pub start: usize,
    /// 画像の幅（セル）．
    pub columns: u16,
}

/// `count` 手を `columns` セルの帯に描くときの切り詰め方．1 区画が 2 px 未満になるなら，
/// 左端の 1 セルを «…» に使い，残りの幅で最後の «帯の幅 ÷ 2» 手だけを描く．
pub fn band_window(count: usize, columns: u16, cell_pixels: CellPixels) -> BandWindow {
    let width = u32::from(columns) * u32::from(cell_pixels.width);
    if count as u64 * u64::from(MIN_SEGMENT_PIXELS) <= u64::from(width) || columns < 2 {
        return BandWindow {
            ellipsis: false,
            start: 0,
            columns,
        };
    }
    let columns = columns - 1;
    let visible = (u32::from(columns) * u32::from(cell_pixels.width) / MIN_SEGMENT_PIXELS) as usize;
    BandWindow {
        ellipsis: true,
        start: count.saturating_sub(visible),
        columns,
    }
}

/// `count` 区画のうち `index` 番目の左右の端（画素．右端は含まない）．
pub fn segment_span(index: usize, count: usize, width: u32) -> (u32, u32) {
    let count = count.max(1) as u64;
    let left = (index as u64 * u64::from(width) / count) as u32;
    let right = ((index as u64 + 1) * u64::from(width) / count) as u32;
    (left, right)
}

/// 帯の画像の縦の配置（画素）: 上の `marker` に悪手の三角，下の `bar` に区画を描く．
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BandRows {
    pub marker_top: f32,
    pub marker_bottom: f32,
    pub bar_top: f32,
    pub bar_bottom: f32,
}

pub fn band_rows(height: u32) -> BandRows {
    let height = height as f32;
    BandRows {
        marker_top: (height * 0.04).floor(),
        marker_bottom: (height * 0.4).round(),
        bar_top: (height * 0.48).round(),
        bar_bottom: (height * 0.94).round(),
    }
}

/// 評価の推移の帯を `columns` × `rows` セルの画像に描く．
pub fn render_band(segments: &[BandSegment], cell_pixels: CellPixels, columns: u16, rows: u16) -> Pixmap {
    let width = u32::from(columns) * u32::from(cell_pixels.width);
    let height = u32::from(rows) * u32::from(cell_pixels.height);
    let mut pixmap = Pixmap::new(width.max(1), height.max(1)).expect("nonzero band dimensions");
    pixmap.fill(color(BG, 255));
    let layout = band_rows(height);
    let count = segments.len();
    for (index, segment) in segments.iter().enumerate() {
        let (left, right) = segment_span(index, count, width);
        // 区画が広いときは右に 1 px の隙間を空けて区切りを見せる．
        let right = if right - left >= 4 { right - 1 } else { right };
        if right <= left {
            continue;
        }
        if let Some(rect) = Rect::from_ltrb(left as f32, layout.bar_top, right as f32, layout.bar_bottom) {
            pixmap.fill_rect(rect, &solid(segment.color), Transform::identity(), None);
        }
        if let Some(tint) = segment.blunder {
            let center = (left + right) as f32 / 2.0;
            let marker_height = layout.marker_bottom - layout.marker_top;
            let half = (marker_height * 0.6).max(3.0);
            let mut builder = PathBuilder::new();
            builder.move_to(center, layout.marker_top);
            builder.line_to(center + half, layout.marker_bottom);
            builder.line_to(center - half, layout.marker_bottom);
            builder.close();
            if let Some(path) = builder.finish() {
                let mut paint = solid(tint);
                paint.anti_alias = true;
                pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
            }
        }
    }
    pixmap
}

fn color(rgb: Rgb, alpha: u8) -> Color {
    Color::from_rgba8(rgb.0, rgb.1, rgb.2, alpha)
}

fn solid(rgb: Rgb) -> Paint<'static> {
    let mut paint = Paint {
        anti_alias: false,
        ..Paint::default()
    };
    paint.set_color(color(rgb, 255));
    paint
}

/// 画像のキャッシュ鍵．
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ResultImageKey {
    Mini {
        scene: MiniScene,
        cell_pixels: CellPixels,
        columns: u16,
        rows: u16,
    },
    Band {
        segments: Vec<BandSegment>,
        cell_pixels: CellPixels,
        columns: u16,
        rows: u16,
    },
}

/// 結果画面の画像と protocol のキャッシュ（[`ImageCache`] を縮図と帯で共有する）．
pub struct ResultImageCache {
    images: ImageCache<ResultImageKey>,
}

impl Default for ResultImageCache {
    fn default() -> Self {
        Self::new()
    }
}

impl ResultImageCache {
    pub fn new() -> Self {
        Self {
            images: ImageCache::new(CACHE_LIMIT),
        }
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

    /// 対局の縮図の protocol．
    pub fn mini_protocol(&mut self, detection: &GraphicsDetection, scene: &MiniScene, columns: u16, rows: u16) -> Option<&Protocol> {
        let cell_pixels = self.images.prepare(detection)?.cell_pixels;
        let key = ResultImageKey::Mini {
            scene: scene.clone(),
            cell_pixels,
            columns,
            rows,
        };
        self.images
            .get_or_build(key, Size::new(columns, rows), || render_mini(scene, cell_pixels, columns, rows))
    }

    /// 評価の推移の帯の protocol．
    pub fn band_protocol(&mut self, detection: &GraphicsDetection, segments: &[BandSegment], columns: u16, rows: u16) -> Option<&Protocol> {
        let cell_pixels = self.images.prepare(detection)?.cell_pixels;
        let key = ResultImageKey::Band {
            segments: segments.to_vec(),
            cell_pixels,
            columns,
            rows,
        };
        self.images
            .get_or_build(key, Size::new(columns, rows), || render_band(segments, cell_pixels, columns, rows))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::{evaluation_trail, initial_heaps};
    use crate::game::Rule;
    use crate::graphics::GraphicsMode;
    use crate::record::{Record, parse};
    use crate::ui::{CPU, HUMAN};
    use term_graphics::image_cache::pixmap_to_image;

    const CELLS: [CellPixels; 4] = [
        CellPixels::new(9, 20),
        CellPixels::new(8, 16),
        CellPixels::new(10, 21),
        CellPixels::new(7, 15),
    ];

    fn rgb_at(pixmap: &Pixmap, x: u32, y: u32) -> Rgb {
        let pixel = pixmap.pixel(x, y).expect("pixel inside the image");
        (pixel.red(), pixel.green(), pixel.blue())
    }

    fn record(name: &str) -> Record {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/records").join(name);
        parse(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    /// 棋譜を最後まで進めた縮図．
    fn mini_of(record: &Record) -> MiniScene {
        let game = record.game_at(record.moves.len()).unwrap();
        MiniScene::from_history(&record.heaps, &game.history, game.winner().is_some())
    }

    #[test]
    fn image_sizes_are_cells_times_cell_pixels() {
        let scene = mini_of(&record("classic-1357.nimrec"));
        let segments = vec![BandSegment { color: HUMAN, blunder: None }; 7];
        for cell in CELLS {
            let mini = render_mini(&scene, cell, MINI_COLUMNS, MINI_ROWS);
            assert_eq!(
                (mini.width(), mini.height()),
                (
                    u32::from(MINI_COLUMNS) * u32::from(cell.width),
                    u32::from(MINI_ROWS) * u32::from(cell.height)
                ),
                "{cell:?}"
            );
            let band = render_band(&segments, cell, 34, BAND_ROWS);
            assert_eq!(
                (band.width(), band.height()),
                (34 * u32::from(cell.width), u32::from(BAND_ROWS) * u32::from(cell.height)),
                "{cell:?}"
            );
            assert_eq!(
                pixmap_to_image(band).dimensions(),
                (34 * u32::from(cell.width), 2 * u32::from(cell.height))
            );
        }
    }

    #[test]
    fn mini_stones_take_the_colour_of_the_side_that_took_them_and_the_last_move_is_framed() {
        // classic-1357: Alice（人間側・先手）と Bob（CPU 側）．最後の手は Bob の D 1．
        let record = record("classic-1357.nimrec");
        let game = record.game_at(record.moves.len()).unwrap();
        let scene = mini_of(&record);
        assert_eq!(scene.heaps.iter().map(Vec::len).collect::<Vec<_>>(), vec![1, 3, 5, 7]);
        // 期待する色を手から求め直す（石は山の上から取られる）．
        let mut remaining = record.heaps.clone();
        let mut expected = record.heaps.iter().map(|&count| vec![None; count as usize]).collect::<Vec<_>>();
        for &(side, mv) in &game.history {
            for stone in remaining[mv.heap] - mv.take..remaining[mv.heap] {
                expected[mv.heap][stone as usize] = Some(side);
            }
            remaining[mv.heap] -= mv.take;
        }
        let last = *game.history.last().unwrap();
        assert_eq!(last.0, Side::Cpu);
        for cell in CELLS {
            let pixmap = render_mini(&scene, cell, MINI_COLUMNS, MINI_ROWS);
            for (heap, stones) in expected.iter().enumerate() {
                for (index, side) in stones.iter().enumerate() {
                    let side = side.expect("every stone is taken in a finished game");
                    let (x, y, w, h) = mini_stone_rect(&scene, cell, MINI_COLUMNS, MINI_ROWS, heap, index);
                    let center = rgb_at(&pixmap, (x + w / 2.0) as u32, (y + h / 2.0) as u32);
                    assert_eq!(center, side_color(side), "{cell:?} heap {heap} stone {index}");
                    let is_last = heap == last.1.heap && index == 0;
                    assert_eq!(scene.heaps[heap][index].last, is_last, "{cell:?} heap {heap} stone {index}");
                    // 枠: 石の左端の内側（縦の中央）が DANGER 色か．
                    let edge = rgb_at(&pixmap, x as u32, (y + h / 2.0) as u32);
                    assert_eq!(edge == DANGER, is_last, "{cell:?} heap {heap} stone {index}: edge {edge:?}");
                }
            }
            // DANGER 色は最後の手の石だけ．
            let danger = (0..pixmap.height())
                .flat_map(|py| (0..pixmap.width()).map(move |px| (px, py)))
                .filter(|&(px, py)| rgb_at(&pixmap, px, py) == DANGER)
                .count();
            assert!(danger > 0, "{cell:?}");
        }
        // 人間・CPU の両方の色が使われている．
        let colours = scene
            .heaps
            .iter()
            .flatten()
            .map(|stone| stone.color)
            .collect::<std::collections::HashSet<_>>();
        assert_eq!(colours, [HUMAN, CPU].into_iter().collect());
    }

    #[test]
    fn unfinished_records_leave_untaken_stones_without_a_frame() {
        let record = record("unfinished.nimrec");
        let game = record.game_at(record.moves.len()).unwrap();
        assert!(game.winner().is_none());
        let scene = mini_of(&record);
        // 3 4 5 から CPU が A 2，人間が C 1．
        assert_eq!(scene.heaps[0][2].color, CPU);
        assert_eq!(scene.heaps[0][1].color, CPU);
        assert_eq!(scene.heaps[0][0].color, UNTAKEN);
        assert_eq!(scene.heaps[2][4].color, HUMAN);
        assert!(scene.heaps[1].iter().all(|stone| stone.color == UNTAKEN));
        assert!(scene.heaps.iter().flatten().all(|stone| !stone.last));
        let pixmap = render_mini(&scene, CELLS[0], MINI_COLUMNS, MINI_ROWS);
        assert!(!pixmap.pixels().iter().any(|p| (p.red(), p.green(), p.blue()) == DANGER));
    }

    #[test]
    fn band_segments_have_the_colour_of_their_value_and_blunders_have_a_marker() {
        let segments = [
            BandSegment { color: HUMAN, blunder: None },
            BandSegment {
                color: CPU,
                blunder: Some(HUMAN),
            },
            BandSegment {
                color: HUMAN,
                blunder: Some(CPU),
            },
            BandSegment { color: CPU, blunder: None },
        ];
        for cell in CELLS {
            let pixmap = render_band(&segments, cell, 34, BAND_ROWS);
            let rows = band_rows(pixmap.height());
            let bar_y = ((rows.bar_top + rows.bar_bottom) / 2.0) as u32;
            let marker_y = ((rows.marker_top + rows.marker_bottom) / 2.0 + 1.0) as u32;
            for (index, segment) in segments.iter().enumerate() {
                let (left, right) = segment_span(index, segments.len(), pixmap.width());
                let center = (left + right) / 2;
                assert_eq!(rgb_at(&pixmap, center, bar_y), segment.color, "{cell:?} segment {index}");
                match segment.blunder {
                    Some(tint) => assert_eq!(rgb_at(&pixmap, center, marker_y), tint, "{cell:?} marker {index}"),
                    None => assert_eq!(rgb_at(&pixmap, center, marker_y), BG, "{cell:?} no marker {index}"),
                }
            }
        }
    }

    #[test]
    fn band_colours_follow_the_trail_values_of_a_real_game() {
        // misere: 人間（先手）の B 1 は勝ちを渡す悪手．
        let record = record("misere.nimrec");
        let game = record.game_at(record.moves.len()).unwrap();
        for perspective in [Side::Human, Side::Cpu] {
            let points = evaluation_trail(&game.history, &initial_heaps(&game.heaps, &game.history), Rule::Misere, perspective);
            let segments = band_segments(&points, perspective);
            let cell = CellPixels::new(9, 20);
            let pixmap = render_band(&segments, cell, 34, BAND_ROWS);
            let rows = band_rows(pixmap.height());
            let bar_y = ((rows.bar_top + rows.bar_bottom) / 2.0) as u32;
            let marker_y = ((rows.marker_top + rows.marker_bottom) / 2.0 + 1.0) as u32;
            for (index, point) in points.iter().enumerate() {
                let (left, right) = segment_span(index, points.len(), pixmap.width());
                let center = (left + right) / 2;
                assert_eq!(
                    rgb_at(&pixmap, center, bar_y),
                    trail_color(point.perspective_wins, perspective),
                    "segment {index}"
                );
                let expected_marker = if point.blunder { side_color(point.mover) } else { BG };
                assert_eq!(rgb_at(&pixmap, center, marker_y), expected_marker, "marker {index}");
            }
            assert_eq!(points.iter().map(|point| point.blunder).collect::<Vec<_>>(), [true, false, false]);
            // どちらから見ても，帯の色は «その手の後で勝ちの側» の色になる（CPU の勝ち）．
            assert_eq!(segments.iter().map(|segment| segment.color).collect::<Vec<_>>(), [CPU, CPU, CPU]);
            assert_eq!(segments[0].blunder, Some(HUMAN));
        }
    }

    #[test]
    fn long_trails_keep_the_last_half_width_moves_and_show_an_ellipsis() {
        let cell = CellPixels::new(9, 20);
        // 34 セル × 9 px = 306 px．153 手までは 2 px 以上になる（Nim は最大 45 手）．
        assert!(!band_window(153, 34, cell).ellipsis);
        assert!(!band_window(45, 34, cell).ellipsis);
        let window = band_window(200, 34, cell);
        assert!(window.ellipsis);
        assert_eq!(window.columns, 33);
        assert_eq!(200 - window.start, 33 * 9 / 2);
        let width = u32::from(window.columns) * 9;
        for index in 0..200 - window.start {
            let (left, right) = segment_span(index, 200 - window.start, width);
            assert!(right - left >= MIN_SEGMENT_PIXELS, "segment {index} is {left}..{right}");
        }
    }

    #[test]
    fn cache_reuses_the_same_images() {
        let detection = GraphicsDetection {
            mode: GraphicsMode::Kitty,
            cell_pixels: Some(CellPixels::new(9, 20)),
            reason: crate::graphics::GraphicsReason::QueryUnavailable,
        };
        let mut cache = ResultImageCache::new();
        let scene = mini_of(&record("classic-1357.nimrec"));
        let segments = vec![BandSegment { color: HUMAN, blunder: None }; 5];
        for _ in 0..3 {
            assert!(cache.mini_protocol(&detection, &scene, MINI_COLUMNS, MINI_ROWS).is_some());
            assert!(cache.band_protocol(&detection, &segments, 34, BAND_ROWS).is_some());
        }
        assert_eq!(cache.build_count(), 2);
        let off = GraphicsDetection::default();
        assert!(cache.mini_protocol(&off, &scene, MINI_COLUMNS, MINI_ROWS).is_none());
    }

    /// 結果画面の画像を PNG に書き出す（目で確かめる用）．`UI_IMAGE_PNG_DIR` に出力先のディレクトリを渡す．
    /// 結果の枠の中と同じ並び（縮図は内側の左から 1 セル，帯は縮図の下）にまとめた 1 枚を書く．
    #[test]
    #[ignore]
    fn result_image_png_export() {
        let Some(dir) = std::env::var_os("UI_IMAGE_PNG_DIR") else {
            println!("UI_IMAGE_PNG_DIR is not set; nothing written");
            return;
        };
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).unwrap();
        let blunders = "# rs-nim record v1\nrule = normal\nfirst = human\nheaps = 3 4 5\n\nA 1\nC 2\nB 4\nA 2\nC 1\nC 2\n";
        let records = [
            ("classic", record("classic-1357.nimrec")),
            ("misere", record("misere.nimrec")),
            ("blunders", parse(blunders).unwrap()),
        ];
        let cell = CellPixels::new(9, 20);
        for (name, record) in records {
            let game = record.game_at(record.moves.len()).unwrap();
            let perspective = Side::Human;
            let points = evaluation_trail(&game.history, &record.heaps, record.rule, perspective);
            println!("{name}: winner {:?}, trail {points:?}", game.winner());
            let mini = render_mini(&mini_of(&record), cell, MINI_COLUMNS, MINI_ROWS);
            let band = render_band(&band_segments(&points, perspective), cell, 34, BAND_ROWS);
            let columns = 34_u32;
            let mut sheet = Pixmap::new(columns * u32::from(cell.width), 9 * u32::from(cell.height)).unwrap();
            sheet.fill(color(BG, 255));
            let paint = tiny_skia::PixmapPaint::default();
            sheet.draw_pixmap(i32::from(cell.width), 0, mini.as_ref(), &paint, Transform::identity(), None);
            sheet.draw_pixmap(0, 7 * i32::from(cell.height), band.as_ref(), &paint, Transform::identity(), None);
            let path = dir.join(format!("result_{name}_9x20.png"));
            pixmap_to_image(sheet).save(&path).unwrap();
            println!("wrote {}", path.display());
        }
    }
}
