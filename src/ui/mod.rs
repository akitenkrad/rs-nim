//! 描画．石は背景色付きのセルで描くので，フォントに依存せずに「塊」として見える．
//! 端末が画像を出せるときは，石の山（[`heap_image`]）・タイトルロゴ（[`title_image`]）・
//! 結果画面の対局の縮図と評価の推移の帯（[`result_image`]）を画像で描く．

pub mod heap_image;
pub mod result_image;
pub mod title_image;

use ratatui::{
    Frame,
    buffer::Buffer,
    layout::{Alignment, Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Clear, Paragraph, Wrap},
};
use term_graphics::image_cache::{ImageRegions, place_image};

use crate::analysis::{TrailPoint, blunder_counts};
use crate::app::{App, CONFETTI, Hint, MAX_STONES, Screen};
use crate::build_info;
use crate::game::{self, Rule, Side};
use crate::i18n::{Lang, Msg};

type Rgb = (u8, u8, u8);

const BG: Rgb = (16, 16, 26);
const COLUMN_BG: Rgb = (30, 30, 50);
const GROUND: Rgb = (55, 55, 82);
const DIM: Rgb = (110, 110, 140);
const TEXT: Rgb = (222, 222, 236);
const ACCENT: Rgb = (120, 200, 255);
const HUMAN: Rgb = (110, 220, 160);
const CPU: Rgb = (245, 176, 65);
const DANGER: Rgb = (255, 88, 110);
const ODD_BIT_BG: Rgb = (70, 30, 44);

pub const MIN_WIDTH: u16 = 90;
pub const MIN_HEIGHT: u16 = 26;
/// About 画面だけは対局画面より小さい 80×24 で読めるようにする．
pub const ABOUT_MIN_WIDTH: u16 = 80;
pub const ABOUT_MIN_HEIGHT: u16 = 24;

fn c(rgb: Rgb) -> Color {
    Color::Rgb(rgb.0, rgb.1, rgb.2)
}

fn fg(rgb: Rgb) -> Style {
    Style::new().fg(c(rgb))
}

fn shade(rgb: Rgb, d: i16) -> Rgb {
    let f = |v: u8| (i16::from(v) + d).clamp(0, 255) as u8;
    (f(rgb.0), f(rgb.1), f(rgb.2))
}

fn lerp(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let f = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    (f(a.0, b.0), f(a.1, b.1), f(a.2, b.2))
}

fn hsv(h: f32, s: f32, v: f32) -> Rgb {
    let chroma = v * s;
    let hp = (h % 360.0) / 60.0;
    let x = chroma * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r, g, b) = match hp as u32 {
        0 => (chroma, x, 0.0),
        1 => (x, chroma, 0.0),
        2 => (0.0, chroma, x),
        3 => (0.0, x, chroma),
        4 => (x, 0.0, chroma),
        _ => (chroma, 0.0, x),
    };
    let m = v - chroma;
    let to = |u: f32| ((u + m) * 255.0).round() as u8;
    (to(r), to(g), to(b))
}

pub fn heap_label(i: usize) -> char {
    (b'A' + i as u8) as char
}

fn heap_color(i: usize) -> Rgb {
    CONFETTI[i % CONFETTI.len()]
}

fn side_color(side: Side) -> Rgb {
    match side {
        Side::Human => HUMAN,
        Side::Cpu => CPU,
    }
}

fn spinner(frame: u64) -> char {
    ['|', '/', '-', '\\'][(frame / 3 % 4) as usize]
}

fn centered(area: Rect, w: u16, h: u16) -> Rect {
    let w = w.min(area.width);
    let h = h.min(area.height);
    Rect::new(area.x + (area.width - w) / 2, area.y + (area.height - h) / 2, w, h)
}

/// 全角文字を幅2として右側を空白で埋める．
fn pad(s: &str, width: usize) -> String {
    let w: usize = s.chars().map(|ch| if ch.is_ascii() { 1 } else { 2 }).sum();
    format!("{s}{}", " ".repeat(width.saturating_sub(w)))
}

fn panel(title: &str) -> Block<'_> {
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(fg(DIM))
        .title(Span::styled(title, fg(TEXT).add_modifier(Modifier::BOLD)))
}

fn key(k: &str) -> Span<'static> {
    Span::styled(format!(" {k} "), Style::new().fg(c(BG)).bg(c(ACCENT)).add_modifier(Modifier::BOLD))
}

pub fn draw(frame: &mut Frame, app: &App) {
    let area = frame.area();
    frame.render_widget(Block::new().style(Style::new().bg(c(BG)).fg(c(TEXT))), area);
    let (min_width, min_height) = if app.screen == Screen::About {
        (ABOUT_MIN_WIDTH, ABOUT_MIN_HEIGHT)
    } else {
        (MIN_WIDTH, MIN_HEIGHT)
    };
    if area.width < min_width || area.height < min_height {
        let msg = app.lang.terminal_too_small(min_width, min_height, area.width, area.height);
        frame.render_widget(Paragraph::new(msg).alignment(Alignment::Center), centered(area, area.width, 1));
        return;
    }
    let image_area = match app.screen {
        Screen::Title => draw_title(frame, app, area),
        Screen::About => {
            draw_about(frame, app, area);
            None
        }
        Screen::Playing | Screen::GameOver => draw_game(frame, app, area),
    };
    draw_particles(frame.buffer_mut(), app, area, &ImageRegions::from(image_area));
    if app.screen == Screen::GameOver {
        // 結果の枠は右の列全体に置き，石の山（画像）とは重ならない（`result_area` のテストを参照）．
        draw_result(frame, app, result_area(area));
    }
}

/// 対局画面の 4 つの領域: 上の状況行，石の山の列，右の列，下のヘルプ．
fn game_areas(area: Rect) -> [Rect; 4] {
    let [top, mid, bottom] = Layout::vertical([Constraint::Length(3), Constraint::Fill(1), Constraint::Length(3)]).areas(area);
    let [board, side] = Layout::horizontal([Constraint::Fill(1), Constraint::Length(36)]).areas(mid);
    [top, board, side, bottom]
}

/// 終局の結果の枠の領域（右の列全体）．
fn result_area(area: Rect) -> Rect {
    let [_, _, side, _] = game_areas(area);
    side
}

// ---------------------------------------------------------------- title

const LOGO: [&str; 5] = [
    "#   #  ###  #   #",
    "##  #   #   ## ##",
    "# # #   #   # # #",
    "#  ##   #   #   #",
    "#   #  ###  #   #",
];

/// 画像を使えるか（画像方式が決まっていて，1 セルの画素数が分かっている）．
fn graphics_enabled(app: &App) -> bool {
    app.graphics.mode != crate::graphics::GraphicsMode::Off && app.graphics.cell_pixels.is_some()
}

/// タイトル画面を描く．ロゴを画像で描いたときはその領域を返す．
fn draw_title(frame: &mut Frame, app: &App, area: Rect) -> Option<Rect> {
    let [_, logo, stones, sub, menu, footer, _] = Layout::vertical([
        Constraint::Fill(1),
        Constraint::Length(6),
        Constraint::Length(3),
        Constraint::Length(2),
        Constraint::Length(11),
        Constraint::Length(2),
        Constraint::Fill(1),
    ])
    .areas(area);

    let logo_image = draw_title_image(frame, app, logo);
    if logo_image.is_none() {
        draw_logo(frame.buffer_mut(), logo, app.frame);
    }
    draw_wave(frame.buffer_mut(), stones, app.frame);

    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(format!("{} ", Msg::TaglineLead.text(app.lang)), fg(TEXT)),
            Span::styled(Msg::TaglineDetail.text(app.lang), fg(DIM)),
        ]))
        .alignment(Alignment::Center),
        sub,
    );

    let row = |k: &str, name: &str, value: String| {
        Line::from(vec![
            Span::raw("  "),
            key(k),
            Span::styled(format!("  {} ", pad(name, 10)), fg(DIM)),
            Span::styled(value, fg(TEXT).add_modifier(Modifier::BOLD)),
        ])
    };
    let lines = vec![
        row("Enter", Msg::StartGame.text(app.lang), String::new()),
        row("d", Msg::DifficultyLabel.text(app.lang), app.difficulty.label(app.lang).to_string()),
        row("r", Msg::RulesLabel.text(app.lang), app.rule.label(app.lang).to_string()),
        row("f", Msg::FirstPlayerLabel.text(app.lang), app.first.label(app.lang).to_string()),
        row("p", Msg::HeapSetupLabel.text(app.lang), app.setup.label(app.lang).to_string()),
        row("l", Msg::LanguageLabel.text(app.lang), Msg::LanguageValue.text(app.lang).to_string()),
        Line::from(vec![
            Span::raw("  "),
            key("q"),
            Span::styled(format!("  {} ", pad(Msg::Quit.text(app.lang), 10)), fg(DIM)),
            key("a"),
            Span::styled(format!("  {}", Msg::About.text(app.lang)), fg(DIM)),
        ]),
    ];
    let menu_area = centered(menu, 62, menu.height);
    frame.render_widget(
        Paragraph::new(lines).block(panel(Msg::SettingsPanel.text(app.lang)).padding(ratatui::widgets::Padding::vertical(1))),
        menu_area,
    );

    if (app.frame / 18).is_multiple_of(2) {
        frame.render_widget(
            Paragraph::new(Span::styled(Msg::PressEnterStart.text(app.lang), fg(ACCENT).add_modifier(Modifier::BOLD))).alignment(Alignment::Center),
            footer,
        );
    }
    frame.render_widget(
        Paragraph::new(Span::styled(build_info::short_version(), fg(DIM))).alignment(Alignment::Right),
        Rect::new(area.x, area.bottom().saturating_sub(1), area.width.saturating_sub(1), 1),
    );
    logo_image
}

/// タイトルロゴを画像で置く．画像を使えないときやロゴの領域が足りないときは何もせず `None` を返す（文字のロゴで描く）．
fn draw_title_image(frame: &mut Frame, app: &App, logo: Rect) -> Option<Rect> {
    if !graphics_enabled(app) {
        return None;
    }
    let rect = title_image::logo_area(logo)?;
    let mut cache = app.title_images.borrow_mut();
    let protocol = cache.protocol(&app.graphics, rect.width, rect.height)?;
    Some(place_image(frame.buffer_mut(), protocol, rect))
}

// ---------------------------------------------------------------- about

fn draw_about(frame: &mut Frame, app: &App, area: Rect) {
    let heading = |message: Msg| Line::styled(message.text(app.lang), fg(ACCENT).add_modifier(Modifier::BOLD));
    let text = |message: Msg| Line::styled(format!("  {}", message.text(app.lang)), fg(TEXT));
    let lines = vec![
        Line::styled(Msg::AboutDescription.text(app.lang), fg(TEXT).add_modifier(Modifier::BOLD)),
        Line::raw(""),
        heading(Msg::AboutRules),
        text(Msg::AboutRuleTake),
        text(Msg::AboutRuleEnd),
        heading(Msg::AboutNimSum),
        text(Msg::AboutNimSumBinary),
        text(Msg::AboutNimSumZero),
        text(Msg::AboutNimSumMove),
        text(Msg::AboutNimSumMisere),
        heading(Msg::AboutDifficulty),
        text(Msg::AboutEasy),
        text(Msg::AboutNormal),
        text(Msg::AboutPerfect),
        heading(Msg::AboutControls),
        text(Msg::AboutControlPlay),
        text(Msg::AboutControlGame),
        text(Msg::AboutControlTitle),
        Line::raw(""),
        Line::from(vec![
            Span::styled(format!("{}: ", Msg::AboutVersion.text(app.lang)), fg(DIM)),
            Span::styled(build_info::short_version(), fg(TEXT)),
        ]),
        Line::from(vec![
            Span::styled(format!("{}: ", Msg::AboutRepository.text(app.lang)), fg(DIM)),
            Span::styled(env!("CARGO_PKG_REPOSITORY"), fg(TEXT)),
        ]),
    ];
    let title = format!(" {} ", Msg::About.text(app.lang));
    let block = panel(&title);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let [content, footer] = Layout::vertical([Constraint::Fill(1), Constraint::Length(1)]).areas(inner);
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), content);
    frame.render_widget(
        Paragraph::new(Span::styled(Msg::AboutBack.text(app.lang), fg(ACCENT))).alignment(Alignment::Center),
        footer,
    );
}

/// 虹色に流れる "NIM" のロゴ (1ピクセル = 横2セル)．
fn draw_logo(buf: &mut Buffer, area: Rect, frame: u64) {
    let width = LOGO[0].len() as u16 * 2;
    let x0 = area.x + area.width.saturating_sub(width) / 2;
    let pixels = || {
        LOGO.iter().enumerate().flat_map(|(r, row)| {
            row.chars()
                .enumerate()
                .filter(|&(_, ch)| ch == '#')
                .map(move |(col, _)| (r as u16, col as u16))
        })
    };
    for (r, col) in pixels() {
        for dx in 1..=2 {
            let (x, y) = (x0 + col * 2 + dx, area.y + r + 1);
            if x < area.right() && y < area.bottom() {
                buf[(x, y)].set_bg(c((40, 40, 66)));
            }
        }
    }
    for (r, col) in pixels() {
        let hue = col as f32 * 14.0 + r as f32 * 6.0 + frame as f32 * 4.0;
        let color = hsv(hue, 0.55, 0.97);
        for dx in 0..2 {
            buf[(x0 + col * 2 + dx, area.y + r)].set_bg(c(color)).set_char(' ');
        }
    }
}

/// タイトル下で波打つ石の列．
fn draw_wave(buf: &mut Buffer, area: Rect, frame: u64) {
    let n = 12u16;
    let w = n * 4;
    let x0 = area.x + area.width.saturating_sub(w) / 2;
    for i in 0..n {
        let phase = frame as f32 * 0.18 + f32::from(i) * 0.6;
        let dy = ((phase.sin() + 1.0) * 1.0).round() as u16;
        let color = heap_color(i as usize);
        let y = area.y + dy.min(area.height - 1);
        let x = x0 + i * 4;
        draw_stone(buf, area, x, y, 3, color);
    }
}

// ---------------------------------------------------------------- game

/// 対局画面を描く．石の山を画像で描いたときはその領域を返す．
fn draw_game(frame: &mut Frame, app: &App, area: Rect) -> Option<Rect> {
    let [top, board, side, bottom] = game_areas(area);
    draw_status(frame, app, top);

    let block = panel(Msg::HeapsPanel.text(app.lang));
    let inner = block.inner(board);
    frame.render_widget(block, board);
    let heap_image = draw_heap_image(frame, app, inner);
    draw_heaps(frame.buffer_mut(), app, inner, heap_image.is_some());

    // 終局中は右の列全体を結果の枠にする（`draw_result`）ので，2 進数の表・情報・ログは出さない．
    if app.screen != Screen::GameOver {
        let binary_h = app.game.heaps.len() as u16 + 7;
        let [bin, info, log] = Layout::vertical([Constraint::Length(binary_h), Constraint::Length(5), Constraint::Fill(1)]).areas(side);
        draw_binary(frame, app, bin);
        draw_info(frame, app, info);
        draw_log(frame, app, log);
    }
    draw_help(frame, app, bottom);
    heap_image
}

/// 石の山（山の列と地面）を画像で置く．画像を使えないとき・狭いときは何もせず `None` を返す（文字で描く）．
/// 終局の結果の枠は右の列にあって山の領域と重ならないので，終局でも画像で描く．
fn draw_heap_image(frame: &mut Frame, app: &App, inner: Rect) -> Option<Rect> {
    if !graphics_enabled(app) {
        return None;
    }
    let rect = heap_image::heap_image_area(inner);
    if !heap_image::fits(rect) {
        return None;
    }
    let scene = heap_image::HeapScene::from_app(app, rect.width, rect.height);
    let mut cache = app.heap_images.borrow_mut();
    let protocol = cache.protocol(&app.graphics, &scene)?;
    Some(place_image(frame.buffer_mut(), protocol, rect))
}

fn draw_status(frame: &mut Frame, app: &App, area: Rect) {
    let turn = app.game.to_move;
    if let Some(replay) = app.replay() {
        let finished = replay.position == replay.record.moves.len();
        let state = if finished {
            Msg::Finished.text(app.lang)
        } else if replay.paused {
            Msg::Paused.text(app.lang)
        } else {
            Msg::Playing.text(app.lang)
        };
        let remaining: u32 = app.game.heaps.iter().sum();
        let mut spans = vec![
            Span::styled(
                format!(" {} ", Msg::AppName.text(app.lang)),
                Style::new().fg(c(BG)).bg(c(ACCENT)).add_modifier(Modifier::BOLD),
            ),
            Span::styled(format!("   {state} "), fg(ACCENT).add_modifier(Modifier::BOLD)),
            Span::styled(format!("  {} ", Msg::MoveLabel.text(app.lang)), fg(DIM)),
            Span::styled(format!("{}/{}", replay.position, replay.record.moves.len()), fg(TEXT)),
            Span::styled(format!("   {} ", Msg::SpeedLabel.text(app.lang)), fg(DIM)),
            Span::styled(format!("{}ms", replay.interval.as_millis()), fg(TEXT)),
        ];
        if !finished && app.screen == Screen::Playing {
            spans.push(Span::styled(
                format!("   {}", app.lang.turn_status(app.side_name(turn))),
                fg(side_color(turn)).add_modifier(Modifier::BOLD),
            ));
        }
        spans.extend([
            Span::styled(format!("   {} ", Msg::RemainingLabel.text(app.lang)), fg(DIM)),
            Span::styled(app.lang.remaining(remaining), fg(TEXT)),
        ]);
        frame.render_widget(Paragraph::new(Line::from(spans)).block(panel("")), area);
        return;
    }
    let mut spans = vec![Span::styled(
        format!(" {} ", Msg::AppName.text(app.lang)),
        Style::new().fg(c(BG)).bg(c(ACCENT)).add_modifier(Modifier::BOLD),
    )];
    if app.screen == Screen::Playing {
        spans.push(Span::styled(
            format!("   {}", app.lang.turn_status(app.side_name(turn))),
            fg(side_color(turn)).add_modifier(Modifier::BOLD),
        ));
    }
    if app.screen == crate::app::Screen::Playing && turn == Side::Cpu {
        spans.push(Span::styled(format!(" {}", spinner(app.frame)), fg(CPU)));
    }
    let remaining: u32 = app.game.heaps.iter().sum();
    spans.extend([
        Span::styled(format!("   {} ", Msg::RemainingLabel.text(app.lang)), fg(DIM)),
        Span::styled(app.lang.remaining(remaining), fg(TEXT)),
        Span::styled(format!("   {} ", Msg::MoveLabel.text(app.lang)), fg(DIM)),
        Span::styled(app.game.history.len().to_string(), fg(TEXT)),
        Span::styled(format!("   {} ", Msg::RuleLabel.text(app.lang)), fg(DIM)),
        Span::styled(app.game.rule.short(app.lang), fg(TEXT)),
        Span::styled(format!("   {} ", Msg::CpuName.text(app.lang)), fg(DIM)),
        Span::styled(app.difficulty.label(app.lang), fg(TEXT)),
    ]);
    frame.render_widget(Paragraph::new(Line::from(spans)).block(panel("")), area);
}

fn draw_stone(buf: &mut Buffer, area: Rect, x: u16, y: u16, w: u16, color: Rgb) {
    if y < area.y || y >= area.bottom() {
        return;
    }
    for dx in 0..w {
        let cx = x + dx;
        if cx < area.x || cx >= area.right() {
            continue;
        }
        // 左端を明るく，右端を暗くして立体感を出す．
        let col = if w >= 3 && dx == 0 {
            shade(color, 55)
        } else if w >= 4 && dx == 1 {
            shade(color, 22)
        } else if w >= 3 && dx == w - 1 {
            shade(color, -50)
        } else {
            color
        };
        buf[(cx, y)].set_bg(c(col)).set_char(' ');
    }
}

/// 石の山を描く．`image` のときは山の列と地面を画像が描いているので，ラベル・個数・メッセージの行だけを描く．
fn draw_heaps(buf: &mut Buffer, app: &App, area: Rect, image: bool) {
    let heaps = &app.game.heaps;
    let columns = heap_image::HeapColumns::new(area.width, heaps.len() as u16);
    let (gap, col_w, total) = (columns.gap, columns.width, columns.total);
    let x0 = area.x + columns.left;

    let msg_y = area.bottom() - 1;
    let count_y = area.bottom() - 3;
    let label_y = area.bottom() - 4;
    let ground_y = area.bottom() - 5;
    let base_y = area.bottom() - 6;
    let top_y = base_y.saturating_sub(MAX_STONES as u16);

    let selecting = app.show_selection();
    let pulse = (app.frame % 20) as f32 / 20.0;
    let pulse = (pulse * std::f32::consts::TAU).sin() * 0.5 + 0.5;

    // 地面．
    if !image {
        for x in x0.saturating_sub(2).max(area.x)..(x0 + total + 2).min(area.right()) {
            buf[(x, ground_y)].set_bg(c(GROUND));
        }
    }

    for (i, &h) in heaps.iter().enumerate() {
        let x = x0 + i as u16 * (col_w + gap);
        let selected = selecting && app.cursor == i;
        let base = heap_color(i);

        if selected && !image {
            for y in top_y..ground_y {
                for cx in x.saturating_sub(1)..(x + col_w + 1).min(area.right()) {
                    buf[(cx, y)].set_bg(c(COLUMN_BG));
                }
            }
        }

        // 画像のときは石を文字で描かない．
        let drawn = if image { 0 } else { h };
        for s in 0..drawn {
            let marked = selected && s >= h.saturating_sub(app.take);
            let color = if marked {
                lerp(DANGER, shade(DANGER, 60), pulse)
            } else if s % 2 == 0 {
                base
            } else {
                shade(base, -22)
            };
            draw_stone(buf, area, x + 1, base_y - s as u16, col_w - 2, color);
        }

        // 取られた石: 浮かび上がりながら細く，暗くなって消える．
        if let Some(r) = app.removal.as_ref().filter(|r| r.heap == i && !image) {
            let p = r.progress();
            let rise = (p * 3.0) as u16;
            let stone_w = col_w - 2;
            let inset = ((p * f32::from(stone_w) / 2.0) as u16).min(stone_w / 2);
            let flash = if r.by == Side::Human { HUMAN } else { CPU };
            let color = lerp(lerp(flash, base, 0.4), BG, p);
            for s in (r.from - r.take)..r.from {
                let Some(y) = base_y.checked_sub(s as u16 + rise) else {
                    continue;
                };
                if stone_w > 2 * inset {
                    draw_stone(buf, area, x + 1 + inset, y, stone_w - 2 * inset, color);
                }
            }
        }

        let label = heap_label(i);
        let (text, style) = if selected {
            (format!("[{label}]"), Style::new().fg(c(BG)).bg(c(base)).add_modifier(Modifier::BOLD))
        } else {
            (format!(" {label} "), fg(base).add_modifier(Modifier::BOLD))
        };
        let lx = x + (col_w.saturating_sub(3)) / 2;
        buf.set_string(lx, label_y, text, style);
        let count = h.to_string();
        let cx = x + (col_w.saturating_sub(count.len() as u16)) / 2;
        buf.set_string(cx, count_y, count, fg(DIM));
    }

    let message = if app.human_can_act() {
        Line::from(vec![
            Span::styled(format!("{} ", Msg::SelectLabel.text(app.lang)), fg(DIM)),
            Span::styled(
                app.lang.hint_move(heap_label(app.cursor), app.take),
                fg(DANGER).add_modifier(Modifier::BOLD),
            ),
            Span::styled(format!("   {}", Msg::PressEnterTake.text(app.lang)), fg(DIM)),
        ])
    } else if app.cpu.is_some() {
        Line::from(Span::styled(
            format!("{} {}", Msg::CpuThinking.text(app.lang), spinner(app.frame)),
            fg(CPU),
        ))
    } else {
        Line::from(Span::styled(app.message.clone(), fg(TEXT)))
    };
    let msg_area = Rect::new(area.x, msg_y, area.width, 1);
    ratatui::widgets::Widget::render(Paragraph::new(message).alignment(Alignment::Center), msg_area, buf);
}

fn draw_binary(frame: &mut Frame, app: &App, area: Rect) {
    let block = panel(Msg::NimSumPanel.text(app.lang));
    if !app.show_binary {
        let lines = vec![
            Line::raw(""),
            Line::styled(Msg::ShowBinary.text(app.lang), fg(TEXT)),
            Line::raw(""),
            Line::styled(Msg::TryWithoutHint.text(app.lang), fg(DIM)),
            Line::styled(Msg::FindWinningMove.text(app.lang), fg(DIM)),
        ];
        frame.render_widget(Paragraph::new(lines).block(block), area);
        return;
    }

    let heaps = &app.game.heaps;
    let bits = app.bits;
    let sum = game::nim_sum(heaps);
    let odd = |b: usize| (sum >> b) & 1 == 1;

    let mut lines = Vec::new();
    let mut header = vec![Span::raw("        ")];
    for b in (0..bits).rev() {
        header.push(Span::styled(format!("{:>3}", 1u32 << b), fg(DIM)));
    }
    lines.push(Line::from(header));

    for (i, &h) in heaps.iter().enumerate() {
        let color = heap_color(i);
        let mut spans = vec![
            Span::styled(format!("  {}", heap_label(i)), fg(color).add_modifier(Modifier::BOLD)),
            Span::styled(format!("{h:>3}  "), fg(TEXT)),
        ];
        for b in (0..bits).rev() {
            let bit = (h >> b) & 1;
            let mut style = if bit == 1 { fg(color).add_modifier(Modifier::BOLD) } else { fg(DIM) };
            if odd(b) {
                style = style.bg(c(ODD_BIT_BG));
            }
            spans.push(Span::styled(format!("{bit:>3}"), style));
        }
        lines.push(Line::from(spans));
    }

    lines.push(Line::styled(format!("  {}", "-".repeat(6 + 3 * bits)), fg(DIM)));
    let mut xor = vec![
        Span::styled("  =", fg(TEXT).add_modifier(Modifier::BOLD)),
        Span::styled(format!("{sum:>3}  "), fg(TEXT).add_modifier(Modifier::BOLD)),
    ];
    for b in (0..bits).rev() {
        let (bit, color) = if odd(b) { (1, DANGER) } else { (0, HUMAN) };
        xor.push(Span::styled(format!("{bit:>3}"), fg(color).add_modifier(Modifier::BOLD)));
    }
    lines.push(Line::from(xor));

    let mover = app.game.to_move;
    if !app.game.is_over() {
        let winning = game::winning_move(heaps, app.game.rule).is_some();
        let (verdict, color) = if winning {
            (Msg::Advantage.text(app.lang), HUMAN)
        } else {
            (Msg::Disadvantage.text(app.lang), DANGER)
        };
        lines.push(Line::from(vec![
            Span::styled(app.lang.turn_advantage(app.side_name(mover)), fg(DIM)),
            Span::styled(verdict, fg(color).add_modifier(Modifier::BOLD)),
        ]));
        let big = heaps.iter().filter(|&&h| h > 1).count();
        if app.game.rule == Rule::Misere && big <= 1 {
            lines.push(Line::styled(Msg::MisereEndgame.text(app.lang), fg(CPU)));
        }
    }
    frame.render_widget(Paragraph::new(lines).block(block), area);
}

fn draw_info(frame: &mut Frame, app: &App, area: Rect) {
    if let Some(replay) = app.replay() {
        let state = if replay.position == replay.record.moves.len() {
            Msg::Finished.text(app.lang)
        } else if replay.paused {
            Msg::PausedLong.text(app.lang)
        } else {
            Msg::AutoPlaying.text(app.lang)
        };
        let lines = vec![
            Line::styled(format!("  {state}"), fg(ACCENT)),
            Line::styled(
                format!("  {}", app.lang.replay_moves(replay.position, replay.record.moves.len())),
                fg(TEXT),
            ),
        ];
        frame.render_widget(Paragraph::new(lines).block(panel(Msg::ReplayPanel.text(app.lang))), area);
        return;
    }
    let hint_line = match app.hint {
        Hint::None => Line::styled(Msg::ShowWinningMove.text(app.lang), fg(DIM)),
        Hint::Move(mv) => Line::from(vec![
            Span::styled(Msg::WinningMoveLabel.text(app.lang), fg(DIM)),
            Span::styled(app.lang.hint_move(heap_label(mv.heap), mv.take), fg(HUMAN).add_modifier(Modifier::BOLD)),
        ]),
        Hint::Losing => Line::styled(Msg::NoWinningMove.text(app.lang), fg(DANGER)),
    };
    let lines = vec![
        Line::from(vec![
            Span::styled(Msg::HintsUsed.text(app.lang), fg(DIM)),
            Span::styled(app.lang.hint_count(app.hints_used), fg(TEXT)),
        ]),
        hint_line,
    ];
    frame.render_widget(
        Paragraph::new(lines).block(panel(Msg::HintPanel.text(app.lang)).padding(ratatui::widgets::Padding::top(0))),
        area,
    );
}

fn draw_log(frame: &mut Frame, app: &App, area: Rect) {
    let rows = area.height.saturating_sub(2) as usize;
    let start = app.log.len().saturating_sub(rows);
    let lines: Vec<Line> = app.log[start..]
        .iter()
        .enumerate()
        .map(|(k, (side, text))| {
            Line::from(vec![
                Span::styled(format!("  {:>2}. ", start + k + 1), fg(DIM)),
                Span::styled(format!("{:<6}", app.side_name(*side)), fg(side_color(*side))),
                Span::styled(text.clone(), fg(TEXT)),
            ])
        })
        .collect();
    frame.render_widget(Paragraph::new(lines).block(panel(Msg::RecordPanel.text(app.lang))), area);
}

fn draw_help(frame: &mut Frame, app: &App, area: Rect) {
    let items: &[(&str, &str)] = if app.replay().is_some() {
        &[
            ("Space", Msg::HelpPlayPause.text(app.lang)),
            ("←→", Msg::HelpPrevNext.text(app.lang)),
            ("g/G", Msg::HelpStartEnd.text(app.lang)),
            ("+/-", Msg::HelpSpeed.text(app.lang)),
            ("b", Msg::HelpNimSum.text(app.lang)),
            ("t", Msg::HelpTitle.text(app.lang)),
            ("q", Msg::Quit.text(app.lang)),
        ]
    } else if app.screen == Screen::GameOver {
        &[
            ("Enter", Msg::HelpAgain.text(app.lang)),
            ("s", Msg::HelpSave.text(app.lang)),
            ("t", Msg::HelpTitle.text(app.lang)),
            ("q", Msg::Quit.text(app.lang)),
        ]
    } else {
        &[
            ("←→", Msg::HelpHeap.text(app.lang)),
            ("↓↑ 1-9", Msg::HelpCount.text(app.lang)),
            ("Enter", Msg::HelpTake.text(app.lang)),
            ("h", Msg::HelpHint.text(app.lang)),
            ("b", Msg::HelpNimSum.text(app.lang)),
            ("s", Msg::HelpSave.text(app.lang)),
            ("n", Msg::HelpNew.text(app.lang)),
            ("t", Msg::HelpTitle.text(app.lang)),
            ("q", Msg::Quit.text(app.lang)),
        ]
    };
    let mut spans = Vec::new();
    for (k, desc) in items {
        spans.push(key(k));
        spans.push(Span::styled(format!(" {desc}"), fg(DIM)));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)).alignment(Alignment::Center).block(panel("")), area);
}

// ---------------------------------------------------------------- effects

/// 紙吹雪や雨粒を描く．画像を置いた領域（`images`）には書かない．
fn draw_particles(buf: &mut Buffer, app: &App, area: Rect, images: &ImageRegions) {
    for p in &app.particles {
        if !(0.0..1.0).contains(&p.x) || !(0.0..1.0).contains(&p.y) {
            continue;
        }
        let x = area.x + (p.x * f32::from(area.width)) as u16;
        let y = area.y + (p.y * f32::from(area.height)) as u16;
        // 文字や罫線の上には描かず，空白セルにだけ降らせる (文字を読めるように)．
        if x < area.right() && y < area.bottom() && buf[(x, y)].symbol() == " " {
            images.set_char(buf, ratatui::layout::Position::new(x, y), p.glyph, fg(p.color));
        }
    }
}

/// 結果の枠の中の配置（`result_layout` を参照）．
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ResultLayout {
    headline: Rect,
    /// 見出しの下の一言（最強 CPU にノーヒントで勝ったとき．2 行まで折り返す）．
    note: Rect,
    /// 対局の縮図（画像のときだけ使う）．
    mini: Rect,
    /// 手数・ルール・戦績・難しさ・ヒントのカード（画像のとき．縮図の右）．
    card: Rect,
    /// 同じカード（画像を使わないとき．縮図が無いので左に寄せる）．
    text_card: Rect,
    band: Rect,
    legend: Rect,
    blunders: Rect,
    keys: Rect,
}

/// カードの行数（手数・ルール・戦績の見出しと値・難しさの見出しと値・ヒント）．
const CARD_ROWS: u16 = 7;

/// 結果の枠（`rect`）の中の配置．上から見出し，一言（2 行），縮図とカード，帯（2 行），凡例，悪手の数，キー（2 行）．
/// 90×26 では右の列の高さは 20 行（枠の内側は 18 行）で，ちょうど収まる．
fn result_layout(rect: Rect) -> ResultLayout {
    let inner = Rect::new(rect.x + 1, rect.y + 1, rect.width.saturating_sub(2), rect.height.saturating_sub(2));
    let row = |offset: u16, height: u16| {
        let y = (inner.y + offset).min(inner.bottom());
        Rect::new(inner.x, y, inner.width, height.min(inner.bottom().saturating_sub(y)))
    };
    let mini_row = row(3, result_image::MINI_ROWS);
    let card_row = row(3, CARD_ROWS);
    let mini = Rect::new(
        mini_row.x + 1,
        mini_row.y,
        result_image::MINI_COLUMNS.min(mini_row.width.saturating_sub(1)),
        mini_row.height,
    );
    let card_x = mini.right() + 2;
    let card = Rect::new(card_x, card_row.y, inner.right().saturating_sub(card_x), card_row.height);
    let text_card = Rect::new(inner.x + 1, card_row.y, inner.width.saturating_sub(1), card_row.height);
    ResultLayout {
        headline: row(0, 1),
        note: row(1, 2),
        mini,
        card,
        text_card,
        band: row(11, result_image::BAND_ROWS),
        legend: row(13, 1),
        blunders: row(14, 1),
        keys: row(16, 2),
    }
}

fn draw_result(frame: &mut Frame, app: &App, rect: Rect) {
    let (headline, color) = if app.replay().is_some() {
        (app.message.clone(), app.winner().map_or(ACCENT, side_color))
    } else if app.winner() == Some(Side::Human) {
        (Msg::HumanWinHeadline.text(app.lang).to_string(), HUMAN)
    } else {
        (Msg::CpuWinHeadline.text(app.lang).to_string(), DANGER)
    };
    let t = (app.frame % 30) as f32 / 30.0;
    let border = lerp(color, shade(color, -80), (t * std::f32::consts::TAU).sin() * 0.5 + 0.5);
    frame.render_widget(Clear, rect);
    frame.render_widget(
        Block::bordered()
            .border_type(BorderType::Double)
            .border_style(fg(border))
            .style(Style::new().bg(c(BG))),
        rect,
    );
    let layout = result_layout(rect);
    frame.render_widget(
        Paragraph::new(Line::styled(headline, fg(color).add_modifier(Modifier::BOLD))).alignment(Alignment::Center),
        layout.headline,
    );
    let perfect =
        app.replay().is_none() && app.winner() == Some(Side::Human) && app.hints_used == 0 && app.difficulty == crate::ai::Difficulty::Perfect;
    if perfect {
        frame.render_widget(
            Paragraph::new(Line::styled(Msg::PerfectNoHintWin.text(app.lang), fg(CPU).add_modifier(Modifier::BOLD)))
                .alignment(Alignment::Center)
                .wrap(Wrap { trim: true }),
            layout.note,
        );
    }

    let trail = app.result_trail();
    let mini = draw_result_mini(frame, app, layout.mini, &trail.initial_heaps);
    let card = if mini { layout.card } else { layout.text_card };
    frame.render_widget(Paragraph::new(result_card(app)).wrap(Wrap { trim: true }), card);

    let segments = result_image::band_segments(&trail.points, trail.perspective);
    if !draw_result_band(frame, app, layout.band, &segments) {
        frame.render_widget(Paragraph::new(text_band(&trail.points, &segments, layout.band.width)), layout.band);
    }
    let perspective = trail.perspective;
    let other = perspective.other();
    let names = [app.side_name(perspective), app.side_name(other)];
    frame.render_widget(
        Paragraph::new(trail_legend(app.lang, perspective, names, layout.legend.width)).alignment(Alignment::Center),
        layout.legend,
    );
    let counts = blunder_counts(&trail.points);
    frame.render_widget(
        Paragraph::new(blunder_line(
            app.lang,
            perspective,
            names,
            [counts.of(perspective), counts.of(other)],
            layout.blunders.width,
        ))
        .alignment(Alignment::Center),
        layout.blunders,
    );

    let items: &[(&str, &str)] = if app.replay().is_some() {
        &[
            ("←", Msg::HelpBackOne.text(app.lang)),
            ("g", Msg::HelpBeginning.text(app.lang)),
            ("t", Msg::HelpTitle.text(app.lang)),
            ("q", Msg::Quit.text(app.lang)),
        ]
    } else {
        &[
            ("Enter", Msg::HelpAgain.text(app.lang)),
            ("t", Msg::HelpTitle.text(app.lang)),
            ("q", Msg::Quit.text(app.lang)),
        ]
    };
    frame.render_widget(
        Paragraph::new(key_lines(items, layout.keys.width)).alignment(Alignment::Center),
        layout.keys,
    );
}

/// キーの説明を `width` に収まるように行に分ける（日本語などで 1 行に入りきらないときは折り返し，文言を切らない）．
fn key_lines(items: &[(&str, &str)], width: u16) -> Vec<Line<'static>> {
    let width = usize::from(width);
    let mut lines: Vec<Vec<Span<'static>>> = Vec::new();
    let mut current: Vec<Span<'static>> = Vec::new();
    let mut used = 0;
    for &(k, desc) in items {
        let item = [key(k), Span::styled(format!(" {desc}"), fg(DIM))];
        let item_width: usize = item.iter().map(Span::width).sum();
        let gap = if current.is_empty() { 0 } else { 3 };
        if !current.is_empty() && used + gap + item_width > width {
            lines.push(std::mem::take(&mut current));
            used = 0;
        }
        if !current.is_empty() {
            current.push(Span::raw("   "));
            used += 3;
        }
        current.extend(item);
        used += item_width;
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines.into_iter().map(Line::from).collect()
}

/// 結果のカード: 手数，ルール，（通常の対局だけ）セッション戦績・難しさ・ヒントを使った回数．
fn result_card(app: &App) -> Vec<Line<'static>> {
    let mut lines = vec![
        Line::styled(
            app.lang.replay_result_summary(app.game.history.len()),
            fg(TEXT).add_modifier(Modifier::BOLD),
        ),
        Line::styled(app.lang.card_rule(app.game.rule.short(app.lang)), fg(TEXT)),
    ];
    if app.replay().is_none() {
        lines.push(Line::styled(Msg::SessionScore.text(app.lang), fg(DIM)));
        lines.push(Line::styled(app.lang.session_record(app.stats.wins, app.stats.losses), fg(TEXT)));
        lines.push(Line::styled(Msg::DifficultyLabel.text(app.lang), fg(DIM)));
        lines.push(Line::styled(app.difficulty.label(app.lang), fg(TEXT)));
        lines.push(Line::styled(app.lang.card_hints(app.hints_used), fg(TEXT)));
    }
    lines
}

/// 対局の縮図を画像で置く．画像を使えないときは何もせず `false` を返す（縮図は出さない）．
fn draw_result_mini(frame: &mut Frame, app: &App, rect: Rect, initial_heaps: &[u32]) -> bool {
    if !graphics_enabled(app) || rect.width < result_image::MINI_COLUMNS || rect.height < result_image::MINI_ROWS {
        return false;
    }
    let scene = result_image::MiniScene::from_history(initial_heaps, &app.game.history, app.winner().is_some());
    let mut cache = app.result_images.borrow_mut();
    let Some(protocol) = cache.mini_protocol(&app.graphics, &scene, rect.width, rect.height) else {
        return false;
    };
    place_image(frame.buffer_mut(), protocol, rect);
    true
}

/// 評価の推移の帯を画像で置く．画像を使えないときは何もせず `false` を返す（文字の帯で描く）．
fn draw_result_band(frame: &mut Frame, app: &App, rect: Rect, segments: &[result_image::BandSegment]) -> bool {
    let Some(cell_pixels) = app.graphics.cell_pixels else {
        return false;
    };
    if !graphics_enabled(app) || rect.width < 2 || rect.height < result_image::BAND_ROWS || segments.is_empty() {
        return false;
    }
    let window = result_image::band_window(segments.len(), rect.width, cell_pixels);
    let image_rect = Rect::new(rect.right() - window.columns, rect.y, window.columns, result_image::BAND_ROWS);
    let mut cache = app.result_images.borrow_mut();
    let Some(protocol) = cache.band_protocol(&app.graphics, &segments[window.start..], image_rect.width, image_rect.height) else {
        return false;
    };
    place_image(frame.buffer_mut(), protocol, image_rect);
    if window.ellipsis {
        frame.render_widget(Paragraph::new(Span::styled("…", fg(DIM))), Rect::new(rect.x, rect.bottom() - 1, 1, 1));
    }
    true
}

/// 画像を使わないときの帯: 1 手 1 字の色付き «■»（悪手は «▲»）．折り返さず，入りきらない分は前を省いて «…» を付ける．
fn text_band(points: &[TrailPoint], segments: &[result_image::BandSegment], width: u16) -> Line<'static> {
    let width = usize::from(width);
    let (ellipsis, start) = if points.len() > width {
        (true, points.len() - width.saturating_sub(1))
    } else {
        (false, 0)
    };
    let mut spans = Vec::with_capacity(points.len() - start + 1);
    if ellipsis {
        spans.push(Span::styled("…", fg(DIM)));
    }
    for (point, segment) in points[start..].iter().zip(&segments[start..]) {
        spans.push(Span::styled(if point.blunder { "▲" } else { "■" }, fg(segment.color)));
    }
    Line::from(spans)
}

/// 表示の幅が `max` を超える名前を «…» で切り詰める．
fn fit_name(name: &str, max: usize) -> String {
    if Span::raw(name).width() <= max {
        return name.to_string();
    }
    let mut out = String::new();
    let mut used = 0;
    for ch in name.chars() {
        let w = Span::raw(ch.to_string()).width();
        if used + w + 1 > max {
            break;
        }
        out.push(ch);
        used += w;
    }
    out.push('…');
    out
}

/// 2 つの名前を，`fixed` の幅の文言と合わせて `width` に収まる長さにする．
/// 両方が入るならそのまま，入らなければ短い方を残して長い方を切り詰める（どちらも長ければ半分ずつ）．
fn fit_names(names: [&str; 2], fixed: usize, width: u16) -> [String; 2] {
    let available = usize::from(width).saturating_sub(fixed);
    let widths = names.map(|name| Span::raw(name).width());
    let limits = if widths[0] + widths[1] <= available {
        widths
    } else if widths[0].min(widths[1]) <= available / 2 {
        if widths[0] <= widths[1] {
            [widths[0], available - widths[0]]
        } else {
            [available - widths[1], widths[1]]
        }
    } else {
        [available / 2, available / 2]
    };
    [fit_name(names[0], limits[0].max(2)), fit_name(names[1], limits[1].max(2))]
}

/// 帯の凡例: 色は «その手の後で勝ちの側» の色（表示する側が先），悪手は指した側の色の三角．
fn trail_legend(lang: Lang, perspective: Side, names: [&str; 2], width: u16) -> Line<'static> {
    let winning = Msg::WinningLegend.text(lang);
    let blunder = Msg::BlunderLegend.text(lang);
    let fixed = Line::raw(format!("{winning} ■   ■   ▲ {blunder}")).width();
    let [first, second] = fit_names(names, fixed, width);
    Line::from(vec![
        Span::styled(format!("{winning} "), fg(DIM)),
        Span::styled("■ ", fg(side_color(perspective))),
        Span::styled(format!("{first}  "), fg(DIM)),
        Span::styled("■ ", fg(side_color(perspective.other()))),
        Span::styled(format!("{second}  "), fg(DIM)),
        Span::styled("▲ ", fg(TEXT)),
        Span::styled(blunder, fg(DIM)),
    ])
}

/// 悪手の数の行（表示する側が先）．
fn blunder_line(lang: Lang, perspective: Side, names: [&str; 2], counts: [usize; 2], width: u16) -> Line<'static> {
    let label = Msg::Blunders.text(lang);
    let fixed = Line::raw(format!("{label}   {}   {}", counts[0], counts[1])).width();
    let [first, second] = fit_names(names, fixed, width);
    Line::from(vec![
        Span::styled(format!("{label}  "), fg(DIM)),
        Span::styled(format!("{first} {}", counts[0]), fg(side_color(perspective)).add_modifier(Modifier::BOLD)),
        Span::raw("  "),
        Span::styled(
            format!("{second} {}", counts[1]),
            fg(side_color(perspective.other())).add_modifier(Modifier::BOLD),
        ),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::App;
    use crate::game::{Move, Rule};
    use crate::i18n::Lang;
    use crate::record::Record;
    use ratatui::crossterm::event::KeyCode;
    use ratatui::{Terminal, backend::TestBackend};
    use std::time::Duration;

    fn render(app: &App, w: u16, h: u16) -> String {
        let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
        terminal.draw(|f| draw(f, app)).unwrap();
        let buf = terminal.backend().buffer().clone();
        let mut out = String::new();
        for y in 0..h {
            let mut skip = 0;
            for x in 0..w {
                if skip > 0 {
                    skip -= 1;
                    continue;
                }
                let cell = &buf[(x, y)];
                let sym = cell.symbol();
                // 背景色付きの空白 (石やロゴ) を可視化する．
                if sym == " " && cell.bg != c(BG) && cell.bg != Color::Reset {
                    out.push('#');
                } else {
                    out.push_str(sym);
                    skip = unicode_width(sym).saturating_sub(1);
                }
            }
            out.push('\n');
        }
        out
    }

    fn unicode_width(s: &str) -> usize {
        s.chars()
            .map(|ch| {
                if (ch as u32) >= 0x1100 && !ch.is_ascii() && (ch as u32) > 0x2FFF {
                    2
                } else {
                    1
                }
            })
            .sum()
    }

    #[test]
    fn renders_all_screens_without_panic() {
        for lang in [Lang::En, Lang::Ja] {
            let mut app = App::new_with_lang(lang);
            for (w, h) in [(90, 26), (120, 40), (60, 20)] {
                let _ = render(&app, w, h);
            }
            app.start();
            for _ in 0..5 {
                app.on_tick();
            }
            for (w, h) in [(90, 26), (120, 40)] {
                let _ = render(&app, w, h);
            }
        }
    }

    #[test]
    fn title_uses_selected_language_and_shows_language_setting() {
        let en = render(&App::new_with_lang(Lang::En), MIN_WIDTH, MIN_HEIGHT);
        assert!(en.contains("Settings"), "{en}");
        assert!(en.contains("Start Game"), "{en}");
        assert!(en.contains("Language"), "{en}");
        assert!(en.contains("English"), "{en}");

        let ja = render(&App::new_with_lang(Lang::Ja), MIN_WIDTH, MIN_HEIGHT);
        assert!(ja.contains("設定"), "{ja}");
        assert!(ja.contains("ゲーム開始"), "{ja}");
        assert!(ja.contains("言語"), "{ja}");
        assert!(ja.contains("日本語"), "{ja}");
    }

    fn assert_lines_fit(screen: &str, width: usize) {
        for (index, line) in screen.lines().enumerate() {
            assert!(unicode_width(line) <= width, "line {} is too wide: {line:?}", index + 1);
        }
    }

    #[test]
    fn minimum_size_lines_fit_in_both_languages_on_all_screens() {
        for lang in [Lang::En, Lang::Ja] {
            let title = App::new_with_lang(lang);
            assert_lines_fit(&render(&title, MIN_WIDTH, MIN_HEIGHT), usize::from(MIN_WIDTH));

            let mut playing = App::new_with_lang(lang);
            playing.setup = crate::app::Setup::Classic;
            playing.start();
            playing.show_binary = true;
            let playing_screen = render(&playing, MIN_WIDTH, MIN_HEIGHT);
            if lang == Lang::En {
                assert!(playing_screen.contains("Your turn"), "{playing_screen}");
                assert!(!playing_screen.contains("Turn You"), "{playing_screen}");
            }
            assert_lines_fit(&playing_screen, usize::from(MIN_WIDTH));

            let mut game_over = App::new_with_lang(lang);
            game_over.game = crate::game::Game::new(vec![1], Rule::Normal, Side::Human);
            game_over.game.apply(Move { heap: 0, take: 1 }).unwrap();
            game_over.screen = Screen::GameOver;
            game_over.message = Msg::HumanWonMessage.text(lang).to_string();
            assert_lines_fit(&render(&game_over, MIN_WIDTH, MIN_HEIGHT), usize::from(MIN_WIDTH));

            let replay = App::new_replay(replay_record(true), Duration::from_millis(1_500), true, false, lang);
            assert_lines_fit(&render(&replay, MIN_WIDTH, MIN_HEIGHT), usize::from(MIN_WIDTH));

            let mut result = App::new_replay(replay_record(true), Duration::from_millis(1_500), true, false, lang);
            result.on_key(ratatui::crossterm::event::KeyEvent::from(KeyCode::End));
            assert_lines_fit(&render(&result, MIN_WIDTH, MIN_HEIGHT), usize::from(MIN_WIDTH));
        }
    }

    fn replay_record(complete: bool) -> Record {
        Record {
            rule: Rule::Normal,
            first: Side::Human,
            heaps: vec![1, 2],
            names: [Some("Alice".to_string()), Some("Bob".to_string())],
            moves: if complete {
                vec![Move { heap: 0, take: 1 }, Move { heap: 1, take: 1 }, Move { heap: 1, take: 1 }]
            } else {
                vec![Move { heap: 0, take: 1 }]
            },
        }
    }

    #[test]
    fn renders_replay_midway_at_minimum_size_with_names_and_status() {
        for (lang, status) in [(Lang::En, "Paused"), (Lang::Ja, "一時停止")] {
            let mut app = App::new_replay(replay_record(true), Duration::from_millis(1_500), true, false, lang);
            app.on_key(ratatui::crossterm::event::KeyEvent::from(KeyCode::Right));

            let screen = render(&app, 90, 26);

            assert!(screen.contains("Alice"), "{screen}");
            assert!(screen.contains(status), "{screen}");
            assert!(screen.contains("1/3"), "{screen}");
            assert!(screen.contains("1500ms"), "{screen}");
        }
    }

    #[test]
    fn renders_complete_replay_result_at_minimum_size() {
        for (lang, result) in [(Lang::En, "Alice wins"), (Lang::Ja, "Alice の勝ち")] {
            let mut app = App::new_replay(replay_record(true), Duration::from_millis(1_500), true, false, lang);
            app.on_key(ratatui::crossterm::event::KeyEvent::from(KeyCode::End));

            let screen = render(&app, 90, 26);

            assert!(screen.contains(result), "{screen}");
        }
    }

    #[test]
    fn replay_end_is_finished_without_turn_or_rule_and_step_back_restores_playing() {
        for (lang, finished, playing, turn, rule_summary, moves) in [
            (Lang::En, "Finished", "Playing", "'s turn", "Normal   3 moves", "3 moves"),
            (Lang::Ja, "再生終了", "再生中", "手番 ", "通常   手数 3", "手数 3"),
        ] {
            let mut app = App::new_replay(replay_record(true), Duration::from_millis(1_500), false, false, lang);
            app.on_key(ratatui::crossterm::event::KeyEvent::from(KeyCode::End));

            let finished_screen = render(&app, MIN_WIDTH, MIN_HEIGHT);
            let finished_header = finished_screen.lines().nth(1).unwrap();
            assert!(finished_header.contains(finished), "{finished_screen}");
            assert!(!finished_header.contains(turn), "{finished_screen}");
            assert!(finished_screen.contains(moves), "{finished_screen}");
            assert!(!finished_screen.contains(rule_summary), "{finished_screen}");
            assert!(!finished_screen.contains("Auto-playing"), "{finished_screen}");
            assert!(!finished_screen.contains("自動再生中"), "{finished_screen}");

            app.on_key(ratatui::crossterm::event::KeyEvent::from(KeyCode::Left));
            let playing_screen = render(&app, MIN_WIDTH, MIN_HEIGHT);
            let playing_header = playing_screen.lines().nth(1).unwrap();
            assert!(playing_header.contains(playing), "{playing_screen}");
            assert!(!playing_header.contains(finished), "{playing_screen}");
        }
    }

    #[test]
    fn normal_game_over_header_omits_turn_indicator() {
        for (lang, turn) in [(Lang::En, "turn"), (Lang::Ja, "手番")] {
            let mut app = App::new_with_lang(lang);
            app.game = crate::game::Game::new(vec![1], Rule::Normal, Side::Human);
            app.game.apply(Move { heap: 0, take: 1 }).unwrap();
            app.screen = Screen::GameOver;

            let screen = render(&app, MIN_WIDTH, MIN_HEIGHT);
            let header = screen.lines().nth(1).unwrap();
            assert!(!header.contains(turn), "{screen}");
        }
    }

    #[test]
    fn renders_unfinished_replay_end_at_minimum_size() {
        for (lang, result) in [(Lang::En, "End of record"), (Lang::Ja, "棋譜の終わり")] {
            let mut app = App::new_replay(replay_record(false), Duration::from_millis(1_500), true, false, lang);
            app.on_key(ratatui::crossterm::event::KeyEvent::from(KeyCode::End));

            let screen = render(&app, 90, 26);

            assert!(screen.contains(result), "{screen}");
        }
    }

    /// 画像対応の前に記録した文字の画面（`tests/regression/ui_baseline/`）と同じ状態を作る．
    /// アニメーションと紙吹雪は時刻と乱数に依存するので，局面は手を直接適用して作る．
    fn baseline_screens(lang: Lang) -> [(&'static str, App); 4] {
        let title = App::new_with_lang(lang);

        let mut playing = App::new_with_lang(lang);
        playing.setup = crate::app::Setup::Classic;
        playing.start();
        for mv in [
            Move { heap: 3, take: 2 },
            Move { heap: 1, take: 1 },
            Move { heap: 2, take: 3 },
            Move { heap: 3, take: 4 },
        ] {
            let side = playing.game.to_move;
            playing.game.apply(mv).unwrap();
            playing.log.push((side, lang.take_from(heap_label(mv.heap), mv.take)));
        }
        playing.show_binary = true;

        let mut game_over = App::new_with_lang(lang);
        game_over.game = crate::game::Game::new(vec![1, 2], Rule::Normal, Side::Human);
        for mv in [Move { heap: 0, take: 1 }, Move { heap: 1, take: 1 }, Move { heap: 1, take: 1 }] {
            let side = game_over.game.to_move;
            game_over.game.apply(mv).unwrap();
            game_over.log.push((side, lang.take_from(heap_label(mv.heap), mv.take)));
        }
        game_over.screen = Screen::GameOver;
        game_over.message = Msg::HumanWonMessage.text(lang).to_string();

        let record = Record {
            rule: Rule::Normal,
            first: Side::Human,
            heaps: vec![1, 3, 5, 7],
            names: [Some("Alice".to_string()), Some("Bob".to_string())],
            moves: vec![
                Move { heap: 3, take: 2 },
                Move { heap: 1, take: 1 },
                Move { heap: 2, take: 3 },
                Move { heap: 3, take: 4 },
            ],
        };
        let mut replay = App::new_replay(record, Duration::from_millis(1_500), true, false, lang);
        // `→` は消える石のアニメーション（実時間）を始めるので，`End` と `←` で途中の局面へ移る．
        replay.on_key(ratatui::crossterm::event::KeyEvent::from(KeyCode::End));
        replay.on_key(ratatui::crossterm::event::KeyEvent::from(KeyCode::Left));
        replay.on_key(ratatui::crossterm::event::KeyEvent::from(KeyCode::Left));

        [("title", title), ("playing", playing), ("game_over", game_over), ("replay", replay)]
    }

    const ABOUT_MESSAGES: [Msg; 21] = [
        Msg::About,
        Msg::AboutDescription,
        Msg::AboutRules,
        Msg::AboutRuleTake,
        Msg::AboutRuleEnd,
        Msg::AboutNimSum,
        Msg::AboutNimSumBinary,
        Msg::AboutNimSumZero,
        Msg::AboutNimSumMove,
        Msg::AboutNimSumMisere,
        Msg::AboutDifficulty,
        Msg::AboutEasy,
        Msg::AboutNormal,
        Msg::AboutPerfect,
        Msg::AboutControls,
        Msg::AboutControlPlay,
        Msg::AboutControlGame,
        Msg::AboutControlTitle,
        Msg::AboutVersion,
        Msg::AboutRepository,
        Msg::AboutBack,
    ];

    fn about_app(lang: Lang) -> App {
        let mut app = App::new_with_lang(lang);
        app.on_key(ratatui::crossterm::event::KeyEvent::from(KeyCode::Char('a')));
        assert_eq!(app.screen, Screen::About);
        app
    }

    #[test]
    fn about_fits_in_80x24_in_both_languages() {
        for lang in [Lang::En, Lang::Ja] {
            let app = about_app(lang);
            let screen = render(&app, ABOUT_MIN_WIDTH, ABOUT_MIN_HEIGHT);
            // 1 行に収まっている（折り返されていない）ことを，文言がそのまま見つかることで確かめる．
            for message in ABOUT_MESSAGES {
                let expected = message.text(lang);
                assert!(screen.contains(expected), "{lang:?} missing {expected:?}:\n{screen}");
            }
            assert!(screen.contains("https://github.com/akitenkrad/rs-nim"), "{screen}");
            assert!(screen.contains(build_info::short_version()), "{screen}");
            assert_lines_fit(&screen, usize::from(ABOUT_MIN_WIDTH));
            // 文言が右の縁を突き抜けていない（枠の行は縁で終わる）．
            for line in screen.lines().filter(|line| line.starts_with('│')) {
                assert!(line.ends_with('│'), "{lang:?} text runs over the frame: {line:?}");
            }
            assert!(!screen.contains("Terminal must be"), "{screen}");
            assert!(!screen.contains("端末を"), "{screen}");
        }
    }

    #[test]
    fn about_shows_the_size_message_below_80x24() {
        let screen = render(&about_app(Lang::En), ABOUT_MIN_WIDTH - 1, ABOUT_MIN_HEIGHT);
        assert!(screen.contains("at least 80x24"), "{screen}");
    }

    #[test]
    fn title_shows_about_key_and_version_at_bottom_right() {
        for lang in [Lang::En, Lang::Ja] {
            let screen = render(&App::new_with_lang(lang), MIN_WIDTH, MIN_HEIGHT);
            assert!(screen.contains(Msg::About.text(lang)), "{screen}");
            let last = screen.lines().last().unwrap();
            assert!(last.ends_with(&format!("{} ", build_info::short_version())), "{last:?}");
        }
    }

    #[test]
    #[ignore]
    fn dump_about_screens() {
        for lang in [Lang::En, Lang::Ja] {
            println!("=== {lang:?} About (80x24) ===");
            println!("{}", render(&about_app(lang), ABOUT_MIN_WIDTH, ABOUT_MIN_HEIGHT));
        }
    }

    #[test]
    fn ui_text_dumps_match_pre_graphics_baseline() {
        let expected = [
            (
                Lang::En,
                [
                    include_str!("../../tests/regression/ui_baseline/en/title.txt"),
                    include_str!("../../tests/regression/ui_baseline/en/playing.txt"),
                    include_str!("../../tests/regression/ui_baseline/en/game_over.txt"),
                    include_str!("../../tests/regression/ui_baseline/en/replay.txt"),
                ],
            ),
            (
                Lang::Ja,
                [
                    include_str!("../../tests/regression/ui_baseline/ja/title.txt"),
                    include_str!("../../tests/regression/ui_baseline/ja/playing.txt"),
                    include_str!("../../tests/regression/ui_baseline/ja/game_over.txt"),
                    include_str!("../../tests/regression/ui_baseline/ja/replay.txt"),
                ],
            ),
        ];

        for (lang, expected) in expected {
            for ((name, app), expected) in baseline_screens(lang).into_iter().zip(expected) {
                let actual = render(&app, MIN_WIDTH, MIN_HEIGHT);
                if name != "title" {
                    assert_eq!(actual, expected, "{lang:?} {name}");
                    continue;
                }

                // タイトルで変わってよいのは，操作の行の `a About` と右下のバージョンの 1 行だけ．
                let actual_lines = actual.lines().collect::<Vec<_>>();
                let expected_lines = expected.lines().collect::<Vec<_>>();
                assert_eq!(actual_lines.len(), expected_lines.len(), "{lang:?} {name}");
                let quit_row = expected_lines
                    .iter()
                    .position(|line| line.contains(Msg::Quit.text(lang)))
                    .expect("baseline title has the quit row");
                let last_row = expected_lines.len() - 1;
                for (row, (actual, expected)) in actual_lines.iter().zip(&expected_lines).enumerate() {
                    if row == quit_row {
                        let quit_end = expected.find(Msg::Quit.text(lang)).unwrap() + Msg::Quit.text(lang).len();
                        assert_eq!(&actual[..quit_end], &expected[..quit_end], "{lang:?} title quit prefix");
                        assert!(actual.contains(Msg::About.text(lang)), "{lang:?} title lacks About: {actual}");
                        let actual_border = Line::raw(&actual[..actual.rfind('│').unwrap()]).width();
                        let expected_border = Line::raw(&expected[..expected.rfind('│').unwrap()]).width();
                        assert_eq!(actual_border, expected_border, "{lang:?} title quit border");
                        assert_eq!(
                            actual[actual.rfind('│').unwrap()..],
                            expected[expected.rfind('│').unwrap()..],
                            "{lang:?} title quit suffix"
                        );
                    } else if row == last_row {
                        assert_eq!(expected.trim(), "", "{lang:?} baseline title bottom line");
                        assert_eq!(actual.trim(), crate::build_info::short_version(), "{lang:?} title version");
                        assert!(
                            actual.ends_with(&format!("{} ", crate::build_info::short_version())),
                            "{lang:?} {actual:?}"
                        );
                    } else {
                        assert_eq!(actual, expected, "{lang:?} title row {row}");
                    }
                }
            }
        }
    }

    fn render_buffer(app: &App, w: u16, h: u16) -> Buffer {
        let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
        terminal.draw(|f| draw(f, app)).unwrap();
        terminal.backend().buffer().clone()
    }

    fn graphics_on(app: &mut App) {
        app.set_graphics_detection(crate::graphics::GraphicsDetection {
            mode: crate::graphics::GraphicsMode::Kitty,
            cell_pixels: Some(crate::graphics::CellPixels::new(9, 20)),
            reason: crate::graphics::GraphicsReason::QueryUnavailable,
        });
    }

    /// 90×26 の対局画面で，盤面の枠の内側と，そのうち画像で描く領域．
    const HEAPS_INNER: Rect = Rect::new(1, 4, 52, 18);

    fn playing_app(lang: Lang) -> App {
        let mut app = App::new_with_lang(lang);
        app.setup = crate::app::Setup::Classic;
        app.first = Side::Human;
        app.start();
        app.take = 2;
        assert!(app.human_can_act());
        app
    }

    /// 文字の石・地面・選択中の背景の色（文字の描画が使う色）．
    fn text_heap_colours(heaps: usize) -> Vec<Color> {
        let mut colours = vec![c(GROUND), c(COLUMN_BG)];
        for i in 0..heaps {
            for base in [heap_color(i), shade(heap_color(i), -22)] {
                for d in [0, 55, 22, -50] {
                    colours.push(c(shade(base, d)));
                }
            }
        }
        colours
    }

    #[test]
    fn heaps_are_an_image_with_text_labels_when_graphics_are_on() {
        for lang in [Lang::En, Lang::Ja] {
            let mut app = playing_app(lang);
            let image_area = heap_image::heap_image_area(HEAPS_INNER);
            assert_eq!(image_area, Rect::new(1, 4, 52, 14));
            let colours = text_heap_colours(app.game.heaps.len());
            let stone_cells = |buffer: &Buffer| {
                (image_area.y..image_area.bottom())
                    .flat_map(|y| (image_area.x..image_area.right()).map(move |x| (x, y)))
                    .filter(|&(x, y)| colours.contains(&buffer[(x, y)].bg))
                    .count()
            };
            let text = render(&app, MIN_WIDTH, MIN_HEIGHT);
            assert!(
                stone_cells(&render_buffer(&app, MIN_WIDTH, MIN_HEIGHT)) > 0,
                "no text stones without graphics"
            );
            assert!(app.heap_images.borrow().is_empty());

            graphics_on(&mut app);
            let buffer = render_buffer(&app, MIN_WIDTH, MIN_HEIGHT);
            assert_eq!(stone_cells(&buffer), 0, "text stones drawn under the heap image");
            assert_eq!(app.heap_images.borrow().build_count(), 1);
            let screen = render(&app, MIN_WIDTH, MIN_HEIGHT);
            assert_eq!(app.heap_images.borrow().build_count(), 1, "the same heaps were rebuilt");

            // ラベル・個数・メッセージの行は文字のまま（文字の描画と同じ行）．
            let label_y = usize::from(HEAPS_INNER.bottom() - 4);
            let count_y = usize::from(HEAPS_INNER.bottom() - 3);
            let msg_y = usize::from(HEAPS_INNER.bottom() - 1);
            for row in [label_y, count_y, msg_y] {
                assert_eq!(screen.lines().nth(row), text.lines().nth(row), "{lang:?} row {row}");
            }
            let labels = screen.lines().nth(label_y).unwrap();
            for label in ["A", "B", "C", "D"] {
                assert!(labels.contains(label), "{labels}");
            }
            let counts = screen.lines().nth(count_y).unwrap();
            for count in app.game.heaps.iter().map(u32::to_string) {
                assert!(counts.contains(&count), "{counts}");
            }

            // 取る数を変えると作り直す．
            app.on_key(ratatui::crossterm::event::KeyEvent::from(KeyCode::Down));
            render(&app, MIN_WIDTH, MIN_HEIGHT);
            assert_eq!(app.heap_images.borrow().build_count(), 2);
        }
    }

    /// 通常の対局を `moves` まで進め，最後の手の消えるアニメーションが終わって終局したところの App．
    fn completed_app(heaps: &[u32], rule: Rule, first: Side, moves: &[Move], lang: Lang) -> App {
        let mut app = App::new_with_lang(lang);
        app.start();
        app.game = crate::game::Game::new(heaps.to_vec(), rule, first);
        let mut from = 0;
        for &mv in moves {
            from = app.game.heaps[mv.heap];
            let side = app.game.to_move;
            app.game.apply(mv).unwrap();
            app.log.push((side, lang.take_from(heap_label(mv.heap), mv.take)));
        }
        let (by, last) = *app.game.history.last().unwrap();
        app.removal = Some(crate::app::Removal {
            heap: last.heap,
            from,
            take: last.take,
            by,
            started: std::time::Instant::now()
                .checked_sub(crate::app::REMOVE_ANIM)
                .expect("the clock is past the animation length"),
        });
        app.on_tick();
        assert_eq!(app.screen, Screen::GameOver);
        app
    }

    /// 1 2 の山で人間が先手．人間の A 1 と CPU の B 1 はどちらも悪手で，人間が最後の石を取って勝つ．
    fn human_win(lang: Lang) -> App {
        let moves = [Move { heap: 0, take: 1 }, Move { heap: 1, take: 1 }, Move { heap: 1, take: 1 }];
        completed_app(&[1, 2], Rule::Normal, Side::Human, &moves, lang)
    }

    fn record_app(name: &str, lang: Lang) -> App {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/records").join(name);
        let record = crate::record::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
        let mut app = App::new_replay(record, Duration::from_millis(1_500), true, false, lang);
        app.on_key(ratatui::crossterm::event::KeyEvent::from(KeyCode::End));
        assert_eq!(app.screen, Screen::GameOver);
        app
    }

    /// 結果の枠（右の列）の文字だけを取り出す．
    fn result_text(app: &App) -> String {
        let buffer = render_buffer(app, MIN_WIDTH, MIN_HEIGHT);
        let result = result_area(Rect::new(0, 0, MIN_WIDTH, MIN_HEIGHT));
        let mut text = String::new();
        for y in result.y..result.bottom() {
            let mut skip = false;
            for x in result.x..result.right() {
                if std::mem::take(&mut skip) {
                    continue;
                }
                let symbol = buffer[(x, y)].symbol();
                text.push_str(symbol);
                // 全角の 1 字の後ろの続きのセルは読まない（画像の protocol の文字列は 1 字ではないので対象外）．
                skip = symbol.chars().count() == 1 && unicode_width(symbol) == 2;
            }
            text.push('\n');
        }
        text
    }

    #[test]
    fn game_over_draws_the_heap_image_beside_the_result_frame() {
        for lang in [Lang::En, Lang::Ja] {
            let mut app = human_win(lang);
            graphics_on(&mut app);
            let text = result_text(&app);
            assert_eq!(app.heap_images.borrow().build_count(), 1, "no heap image at the game over");
            assert_eq!(app.result_images.borrow().build_count(), 2, "mini and band");
            assert!(text.contains(Msg::HumanWinHeadline.text(lang)), "{text}");
            // 石の山の画像の領域と結果の枠は重ならない．
            let heap = heap_image::heap_image_area(HEAPS_INNER);
            assert!(!heap.intersects(result_area(Rect::new(0, 0, MIN_WIDTH, MIN_HEIGHT))));
            // 同じ状態をもう一度描いても作り直さない．
            render(&app, MIN_WIDTH, MIN_HEIGHT);
            assert_eq!(app.heap_images.borrow().build_count(), 1);
            assert_eq!(app.result_images.borrow().build_count(), 2);
        }
    }

    #[test]
    fn result_frame_never_overlaps_the_heap_image_area() {
        for width in [MIN_WIDTH, 91, 100, 120, 160, 240] {
            for height in [MIN_HEIGHT, 27, 30, 40, 60] {
                let area = Rect::new(0, 0, width, height);
                let [_, board, side, _] = game_areas(area);
                let inner = panel("").inner(board);
                let heap = heap_image::heap_image_area(inner);
                assert!(heap_image::fits(heap), "{width}x{height}: {heap:?}");
                let result = result_area(area);
                assert_eq!(result, side, "{width}x{height}");
                assert!(!heap.intersects(result), "{width}x{height}: heaps {heap:?} result {result:?}");
                assert!(!board.intersects(result), "{width}x{height}");
                // 枠の中の画像（縮図と帯）も枠の内側にあり，石の山と重ならない．
                let layout = result_layout(result);
                let frame_inner = Rect::new(result.x + 1, result.y + 1, result.width - 2, result.height - 2);
                for (name, rect) in [("mini", layout.mini), ("band", layout.band)] {
                    assert_eq!(frame_inner.intersection(rect), rect, "{width}x{height}: {name} {rect:?} leaves the frame");
                    assert!(!heap.intersects(rect), "{width}x{height}: {name} {rect:?} overlaps the heaps");
                }
                assert_eq!(
                    (layout.mini.width, layout.mini.height),
                    (result_image::MINI_COLUMNS, result_image::MINI_ROWS),
                    "{width}x{height}"
                );
                assert_eq!((layout.band.width, layout.band.height), (34, 2), "{width}x{height}");
                assert_eq!(layout.keys.height, 2, "{width}x{height}");
                assert!(!layout.mini.intersects(layout.card), "{width}x{height}");
                assert!(!layout.band.intersects(layout.mini), "{width}x{height}");
                assert!(!layout.band.intersects(layout.card), "{width}x{height}");
                assert!(layout.card.bottom() <= layout.band.y, "{width}x{height}");
            }
        }
    }

    #[test]
    fn minimum_size_result_frame_keeps_every_text_whole_in_both_languages() {
        for lang in [Lang::En, Lang::Ja] {
            for graphics in [false, true] {
                for difficulty in [crate::ai::Difficulty::Easy, crate::ai::Difficulty::Normal, crate::ai::Difficulty::Perfect] {
                    let mut normal = human_win(lang);
                    normal.difficulty = difficulty;
                    normal.stats = crate::app::Stats { wins: 12, losses: 10 };
                    normal.hints_used = 0;
                    let mut replay = record_app("classic-1357.nimrec", lang);
                    if graphics {
                        graphics_on(&mut normal);
                        graphics_on(&mut replay);
                    }
                    let stats = lang.session_record(12, 10);
                    let rule = lang.card_rule(Rule::Normal.short(lang));
                    let legend_of = |app: &App| {
                        let perspective = app.trail_perspective();
                        trail_legend(lang, perspective, [app.side_name(perspective), app.side_name(perspective.other())], 34)
                            .spans
                            .iter()
                            .map(|span| span.content.to_string())
                            .collect::<String>()
                    };
                    let normal_legend = legend_of(&normal);
                    let replay_legend = legend_of(&replay);
                    let blunders = Msg::Blunders.text(lang);
                    let hints = lang.card_hints(0);
                    let normal_moves = lang.replay_result_summary(3);
                    let replay_moves = lang.replay_result_summary(10);
                    let mut normal_expected = vec![
                        Msg::HumanWinHeadline.text(lang),
                        normal_moves.as_str(),
                        rule.as_str(),
                        Msg::SessionScore.text(lang),
                        stats.as_str(),
                        Msg::DifficultyLabel.text(lang),
                        difficulty.label(lang),
                        hints.as_str(),
                        normal_legend.as_str(),
                        blunders,
                        Msg::HelpAgain.text(lang),
                        Msg::HelpTitle.text(lang),
                        Msg::Quit.text(lang),
                    ];
                    if difficulty == crate::ai::Difficulty::Perfect {
                        normal_expected.push(Msg::PerfectNoHintWin.text(lang));
                    }
                    let replay_expected = vec![
                        if lang == Lang::En { "Bob wins" } else { "Bob の勝ち" },
                        replay_moves.as_str(),
                        rule.as_str(),
                        replay_legend.as_str(),
                        blunders,
                        Msg::HelpBackOne.text(lang),
                        Msg::HelpBeginning.text(lang),
                        Msg::HelpTitle.text(lang),
                        Msg::Quit.text(lang),
                    ];
                    for (app, expected) in [(&normal, normal_expected), (&replay, replay_expected)] {
                        if !graphics {
                            assert_lines_fit(&render(app, MIN_WIDTH, MIN_HEIGHT), usize::from(MIN_WIDTH));
                        }
                        let text = result_text(app);
                        // 折り返した文言（カード・一言）も読めるように，行をつないで空白を除いて探す．
                        let compact = text.replace([' ', '\n', '║'], "");
                        for expected in expected {
                            assert!(
                                compact.contains(&expected.replace(' ', "")),
                                "{lang:?} graphics={graphics} {difficulty:?}: missing {expected:?} in\n{text}"
                            );
                        }
                        // 1 行の文言（凡例・悪手の数）は折り返さずに 1 行に収まっている．
                        let lines = text.lines().collect::<Vec<_>>();
                        let layout = result_layout(result_area(Rect::new(0, 0, MIN_WIDTH, MIN_HEIGHT)));
                        let row = |rect: Rect| lines[usize::from(rect.y - layout.headline.y + 1)].to_string();
                        assert!(row(layout.legend).contains(Msg::BlunderLegend.text(lang)), "{text}");
                        assert!(row(layout.blunders).contains(blunders), "{text}");
                        // 枠の右の縁が欠けていない（文字が枠を突き抜けていない）．
                        let result = result_area(Rect::new(0, 0, MIN_WIDTH, MIN_HEIGHT));
                        let buffer = render_buffer(app, MIN_WIDTH, MIN_HEIGHT);
                        for y in result.y + 1..result.bottom() - 1 {
                            assert_eq!(
                                buffer[(result.right() - 1, y)].symbol(),
                                "║",
                                "{lang:?} graphics={graphics}: broken frame row {y}"
                            );
                        }
                    }
                    // セッション戦績・難しさ・ヒントはリプレイでは出さない．
                    let replay_text = result_text(&replay);
                    for absent in [Msg::SessionScore.text(lang), Msg::DifficultyLabel.text(lang), hints.as_str()] {
                        assert!(!replay_text.contains(absent), "{replay_text}");
                    }
                }
            }
        }
    }

    #[test]
    fn game_over_hides_the_side_panels_and_replay_restores_them_on_step_back() {
        for lang in [Lang::En, Lang::Ja] {
            let normal = human_win(lang);
            let screen = render(&normal, MIN_WIDTH, MIN_HEIGHT);
            for absent in [Msg::NimSumPanel.text(lang), Msg::HintPanel.text(lang), Msg::RecordPanel.text(lang)] {
                assert!(!screen.contains(absent), "{lang:?}: unexpected {absent:?}: {screen}");
            }

            let mut replay = record_app("classic-1357.nimrec", lang);
            let screen = render(&replay, MIN_WIDTH, MIN_HEIGHT);
            assert!(screen.contains('╔'), "{screen}");
            assert!(!screen.contains(Msg::RecordPanel.text(lang)), "{screen}");
            replay.on_key(ratatui::crossterm::event::KeyEvent::from(KeyCode::Left));
            let screen = render(&replay, MIN_WIDTH, MIN_HEIGHT);
            assert!(!screen.contains('╔'), "{screen}");
            for present in [Msg::NimSumPanel.text(lang), Msg::ReplayPanel.text(lang), Msg::RecordPanel.text(lang)] {
                assert!(screen.contains(present), "{lang:?}: missing {present:?}: {screen}");
            }
        }
    }

    #[test]
    fn text_band_colours_squares_by_value_and_marks_blunders() {
        let app = human_win(Lang::En);
        let trail = app.result_trail();
        assert_eq!(trail.perspective, Side::Human);
        let buffer = render_buffer(&app, MIN_WIDTH, MIN_HEIGHT);
        let layout = result_layout(result_area(Rect::new(0, 0, MIN_WIDTH, MIN_HEIGHT)));
        let cells = (layout.band.x..layout.band.right())
            .map(|x| &buffer[(x, layout.band.y)])
            .filter(|cell| ["■", "▲"].contains(&cell.symbol()))
            .collect::<Vec<_>>();
        assert_eq!(cells.len(), trail.points.len());
        for (cell, point) in cells.iter().zip(&trail.points) {
            assert_eq!(cell.symbol(), if point.blunder { "▲" } else { "■" });
            assert_eq!(cell.fg, c(result_image::trail_color(point.perspective_wins, trail.perspective)));
        }
        // 人間の A 1（勝ち→負けを渡す）と CPU の B 1（同じく）が悪手．最後は人間の勝ち．
        assert_eq!(cells.iter().map(|cell| cell.symbol()).collect::<Vec<_>>(), ["▲", "▲", "■"]);
        assert_eq!(cells[0].fg, c(CPU), "after the human's blunder the CPU is winning");
        assert_eq!(cells[1].fg, c(HUMAN), "after the CPU's blunder the human is winning");
        assert_eq!(cells[2].fg, c(HUMAN), "the human took the last stone");
    }

    #[test]
    fn band_is_seen_from_the_human_in_play_and_from_the_first_player_in_replays() {
        // CPU が先手で 1 個の山を取って勝つ．人間から見ると最後は負けなので，帯の最後は CPU の色．
        let loss = completed_app(&[1], Rule::Normal, Side::Cpu, &[Move { heap: 0, take: 1 }], Lang::En);
        assert_eq!(loss.stats, crate::app::Stats { wins: 0, losses: 1 });
        let trail = loss.result_trail();
        assert_eq!(trail.perspective, Side::Human);
        assert!(!trail.points.last().unwrap().perspective_wins);
        assert_eq!(result_image::trail_color(false, Side::Human), CPU);

        // unfinished.nimrec は CPU 側（名前は既定の CPU）が先手．帯は先手から見る．
        let replay = record_app("unfinished.nimrec", Lang::En);
        let trail = replay.result_trail();
        assert_eq!(trail.perspective, Side::Cpu);
        assert_eq!(trail.initial_heaps, vec![3, 4, 5]);
        let classic = record_app("classic-1357.nimrec", Lang::En);
        let trail = classic.result_trail();
        assert_eq!(trail.perspective, Side::Human);
        // Alice（先手）から見て最後は負け（Bob が最後の石を取った）．
        assert!(!trail.points.last().unwrap().perspective_wins);
    }

    #[test]
    fn trail_is_computed_once_per_game_not_every_frame() {
        let mut app = human_win(Lang::En);
        assert_eq!(app.trail_computation_count(), 1, "computed when the game ended");
        assert_eq!(app.stats, crate::app::Stats { wins: 1, losses: 0 });
        for _ in 0..5 {
            app.on_tick();
            render(&app, MIN_WIDTH, MIN_HEIGHT);
        }
        assert_eq!(app.trail_computation_count(), 1, "recomputed while drawing");
        app.start();
        app.game = crate::game::Game::new(vec![2], Rule::Misere, Side::Human);
        app.game.apply(Move { heap: 0, take: 2 }).unwrap();
        app.screen = Screen::GameOver;
        render(&app, MIN_WIDTH, MIN_HEIGHT);
        render(&app, MIN_WIDTH, MIN_HEIGHT);
        assert_eq!(app.trail_computation_count(), 2, "a new game gets a new trail once");
    }

    #[test]
    fn text_band_drops_the_oldest_moves_with_an_ellipsis() {
        let segments = vec![result_image::BandSegment { color: HUMAN, blunder: None }; 45];
        let points = vec![
            TrailPoint {
                mover: Side::Human,
                perspective_wins: true,
                blunder: false,
            };
            45
        ];
        let line = text_band(&points, &segments, 34);
        assert_eq!(line.width(), 34);
        assert_eq!(line.spans[0].content, "…");
        assert_eq!(line.spans.len(), 34);
        let short = text_band(&points[..34], &segments[..34], 34);
        assert_eq!(short.width(), 34);
        assert_ne!(short.spans[0].content, "…");
    }

    #[test]
    fn long_names_are_shortened_to_keep_the_legend_on_one_line() {
        let names = ["Alexandria-the-Great", "Bartholomew-the-Second"];
        for lang in [Lang::En, Lang::Ja] {
            let legend = trail_legend(lang, Side::Human, names, 34);
            assert!(legend.width() <= 34, "{legend:?}");
            let blunders = blunder_line(lang, Side::Human, names, [12, 3], 34);
            assert!(blunders.width() <= 34, "{blunders:?}");
        }
        assert_eq!(fit_name("Alice", 8), "Alice");
        assert_eq!(fit_names(["Alice", "Bob"], 26, 34), ["Alice".to_string(), "Bob".to_string()]);
        assert_eq!(fit_names(["Alexandria", "Bob"], 26, 34), ["Alex…".to_string(), "Bob".to_string()]);
        assert_eq!(fit_name("Alexandria", 5), "Alex…");
    }

    #[test]
    fn result_images_are_not_used_without_graphics() {
        let app = record_app("misere.nimrec", Lang::En);
        let text = result_text(&app);
        // 文字の帯は 3 手分（凡例の 2 つと別に）．画像は作らない．
        assert_eq!(text.matches('■').count() + text.matches('▲').count(), 3 + 3, "{text}");
        assert!(app.result_images.borrow().is_empty());
    }

    /// 90×26 の受け皿（画像なし）の終局画面を出す（目で確かめる用）．
    #[test]
    #[ignore]
    fn dump_result_fallback_screens() {
        for lang in [Lang::En, Lang::Ja] {
            println!("=== {lang:?} normal game over (90x26) ===");
            println!("{}", render(&human_win(lang), MIN_WIDTH, MIN_HEIGHT));
            println!("=== {lang:?} replay classic-1357 end (90x26) ===");
            println!("{}", render(&record_app("classic-1357.nimrec", lang), MIN_WIDTH, MIN_HEIGHT));
        }
    }

    #[test]
    fn particles_are_not_written_over_images() {
        let mut app = App::new_with_lang(Lang::En);
        let area = Rect::new(0, 0, MIN_WIDTH, MIN_HEIGHT);
        let image = heap_image::heap_image_area(HEAPS_INNER);
        app.particles = (0..MIN_WIDTH)
            .flat_map(|x| (0..MIN_HEIGHT).map(move |y| (x, y)))
            .map(|(x, y)| crate::app::Particle {
                x: (f32::from(x) + 0.5) / f32::from(MIN_WIDTH),
                y: (f32::from(y) + 0.5) / f32::from(MIN_HEIGHT),
                vx: 0.0,
                vy: 0.0,
                glyph: '*',
                color: (255, 255, 255),
            })
            .collect();
        let mut buffer = Buffer::empty(area);
        draw_particles(&mut buffer, &app, area, &ImageRegions::from(image));
        for y in 0..MIN_HEIGHT {
            for x in 0..MIN_WIDTH {
                let inside = image.contains(ratatui::layout::Position::new(x, y));
                assert_eq!(buffer[(x, y)].symbol() == "*", !inside, "particle at {x},{y}");
            }
        }
    }

    #[test]
    fn title_logo_is_an_image_when_graphics_are_on_and_is_not_rebuilt_on_return() {
        let mut app = App::new_with_lang(Lang::En);
        // タイトルの `logo` 領域は 90×26 で y = 1 から 6 行．
        let logo = title_image::logo_area(Rect::new(0, 1, MIN_WIDTH, 6)).unwrap();
        assert_eq!(logo, Rect::new(28, 1, 35, 6));
        let logo_cells = |buffer: &Buffer| {
            (logo.y..logo.bottom())
                .flat_map(|y| (logo.x..logo.right()).map(move |x| (x, y)))
                .filter(|&(x, y)| buffer[(x, y)].bg != c(BG) && buffer[(x, y)].bg != Color::Reset)
                .count()
        };
        assert!(
            logo_cells(&render_buffer(&app, MIN_WIDTH, MIN_HEIGHT)) > 0,
            "text logo missing without graphics"
        );
        assert!(app.title_images.borrow().is_empty());

        graphics_on(&mut app);
        let buffer = render_buffer(&app, MIN_WIDTH, MIN_HEIGHT);
        assert_eq!(logo_cells(&buffer), 0, "text logo drawn under the image");
        assert_eq!(app.title_images.borrow().build_count(), 1);
        for _ in 0..30 {
            app.on_tick();
            render(&app, MIN_WIDTH, MIN_HEIGHT);
        }
        assert_eq!(app.title_images.borrow().build_count(), 1, "the logo image changed with the frame");

        app.on_key(ratatui::crossterm::event::KeyEvent::from(KeyCode::Char('a')));
        render(&app, ABOUT_MIN_WIDTH, ABOUT_MIN_HEIGHT);
        app.on_key(ratatui::crossterm::event::KeyEvent::from(KeyCode::Esc));
        assert_eq!(app.screen, Screen::Title);
        render(&app, MIN_WIDTH, MIN_HEIGHT);
        assert_eq!(
            app.title_images.borrow().build_count(),
            1,
            "the logo was rebuilt on returning to the title"
        );
    }

    /// 90×26 のリプレイで，画面下の操作の行（局面の途中・結果画面）と結果の枠のキーの文言が切れずに出ている．
    #[test]
    fn replay_help_row_and_result_keys_are_complete_at_minimum_size() {
        for lang in [Lang::En, Lang::Ja] {
            let replay_app = || baseline_screens(lang).into_iter().find(|(name, _)| *name == "replay").unwrap().1;
            let middle = replay_app();
            assert_eq!(middle.screen, Screen::Playing);
            let mut result_app = replay_app();
            result_app.on_key(ratatui::crossterm::event::KeyEvent::from(KeyCode::End));
            assert_eq!(result_app.screen, Screen::GameOver);
            let help: [(&str, &str); 7] = [
                ("Space", Msg::HelpPlayPause.text(lang)),
                ("←→", Msg::HelpPrevNext.text(lang)),
                ("g/G", Msg::HelpStartEnd.text(lang)),
                ("+/-", Msg::HelpSpeed.text(lang)),
                ("b", Msg::HelpNimSum.text(lang)),
                ("t", Msg::HelpTitle.text(lang)),
                ("q", Msg::Quit.text(lang)),
            ];
            let expected_help: String = help.iter().map(|(k, desc)| format!("#{k}# {desc}")).collect();
            for app in [&middle, &result_app] {
                let screen = render(app, MIN_WIDTH, MIN_HEIGHT);
                assert_lines_fit(&screen, usize::from(MIN_WIDTH));
                let lines = screen.lines().collect::<Vec<_>>();
                let row = lines[lines.len() - 2];
                let inner = row.trim_start_matches('│').trim_end_matches('│').trim();
                assert_eq!(inner, expected_help, "{lang:?} {:?}: help row\n{screen}", app.screen);
                assert!(!row.contains("Home") && !row.contains("End"), "{row}");
            }

            // 結果の枠のキー: ← 1 手戻る・g 先頭へ・t タイトル・q 終了．
            let screen = render(&result_app, MIN_WIDTH, MIN_HEIGHT);
            let lines = screen.lines().collect::<Vec<_>>();
            let layout = result_layout(result_area(Rect::new(0, 0, MIN_WIDTH, MIN_HEIGHT)));
            let keys = (layout.keys.y..layout.keys.bottom())
                .map(|y| lines[usize::from(y)].split('║').nth(1).unwrap_or("").trim().to_string())
                .collect::<Vec<_>>()
                .join("   ");
            let expected_keys = [
                ("←", Msg::HelpBackOne.text(lang)),
                ("g", Msg::HelpBeginning.text(lang)),
                ("t", Msg::HelpTitle.text(lang)),
                ("q", Msg::Quit.text(lang)),
            ]
            .iter()
            .map(|(k, desc)| format!("#{k}# {desc}"))
            .collect::<Vec<_>>()
            .join("   ");
            assert_eq!(keys, expected_keys, "{lang:?}: result keys\n{screen}");
            // キーの行は凡例・悪手の数の行より下にあり，重ならない．
            assert!(layout.keys.y > layout.blunders.y, "{layout:?}");
        }
    }

    /// 対局・終局・リプレイの基準の画面（`ui_baseline/{en,ja}/{playing,game_over,replay}.txt`）を
    /// `UI_BASELINE_DIR` に書き出す（基準を作り直す用）．`title.txt` は書かない．
    #[test]
    #[ignore]
    fn write_game_over_baseline() {
        let Some(dir) = std::env::var_os("UI_BASELINE_DIR") else {
            println!("UI_BASELINE_DIR is not set; nothing written");
            return;
        };
        for (lang, lang_dir) in [(Lang::En, "en"), (Lang::Ja, "ja")] {
            for (screen, app) in baseline_screens(lang) {
                if screen == "title" {
                    continue;
                }
                let path = std::path::PathBuf::from(&dir).join(lang_dir).join(format!("{screen}.txt"));
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(&path, render(&app, MIN_WIDTH, MIN_HEIGHT)).unwrap();
                println!("wrote {}", path.display());
            }
        }
    }

    /// CPU 先手で1局を最後まで進められること (実時間で進むので ignore)．
    #[test]
    #[ignore]
    fn plays_full_game_against_cpu() {
        for lang in [Lang::En, Lang::Ja] {
            let mut app = App::new_with_lang(lang);
            app.first = Side::Cpu;
            app.difficulty = crate::ai::Difficulty::Perfect;
            app.start();
            app.game.heaps = vec![2, 3];
            let enter = ratatui::crossterm::event::KeyEvent::from(ratatui::crossterm::event::KeyCode::Enter);
            let started = std::time::Instant::now();
            while app.screen == Screen::Playing && started.elapsed().as_secs() < 30 {
                if app.human_can_act() {
                    app.on_key(enter);
                }
                app.on_tick();
                let _ = render(&app, 90, 26);
                std::thread::sleep(std::time::Duration::from_millis(33));
            }
            assert_eq!(app.screen, Screen::GameOver);
            println!("lang = {lang:?}, winner = {:?}, moves = {:?}", app.winner(), app.log);
        }
    }

    #[test]
    #[ignore]
    fn dump_screens() {
        for lang in [Lang::En, Lang::Ja] {
            let mut app = App::new_with_lang(lang);
            println!("{lang:?}\n{}", render(&app, 100, 30));
            app.show_binary = true;
            app.start();
            println!("{}", render(&app, 90, 26));

            // 人間が最後の1個を取る局面を作って終局画面を確認する．
            app.game = crate::game::Game::new(vec![0, 1, 0], crate::game::Rule::Normal, Side::Human);
            app.cursor = 1;
            app.take = 1;
            app.on_key(ratatui::crossterm::event::KeyEvent::from(ratatui::crossterm::event::KeyCode::Enter));
            std::thread::sleep(crate::app::REMOVE_ANIM);
            for _ in 0..20 {
                app.on_tick();
            }
            println!("{}", render(&app, 90, 26));

            let mut replay = App::new_replay(replay_record(true), Duration::from_millis(1_500), false, false, lang);
            replay.on_key(ratatui::crossterm::event::KeyEvent::from(KeyCode::End));
            println!("replay end\n{}", render(&replay, 90, 26));
        }
    }
}
