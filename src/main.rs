use std::fmt::Write as _;
use std::io::{self, IsTerminal as _, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use clap::{Parser, Subcommand};
use ratatui::crossterm::event::{self, Event, KeyEventKind};
use ratatui::layout::{Alignment, Constraint, Layout, Rect, Size};
use ratatui::widgets::Paragraph;

use rs_nim::game::{Game, nim_sum};
use rs_nim::graphics::{self, GraphicsPreference, TerminalPixelSize};
use rs_nim::i18n::{GraphicsReasonText as _, Lang, Msg};
use rs_nim::record::Record;
use rs_nim::{app, record, ui};
use term_graphics::image_cache::{ImageCache, place_image};
use term_graphics::terminal;

const TICK: Duration = Duration::from_millis(33);
const DEFAULT_REPLAY_INTERVAL_MS: u64 = 1_500;

#[derive(Debug, Parser)]
#[command(name = "rs-nim")]
struct Cli {
    /// Directory used when saving records from a normal game.
    #[arg(long, default_value = ".")]
    record_dir: PathBuf,

    /// Language used by the TUI and printed replay output.
    #[arg(long, default_value = "en", global = true)]
    lang: Lang,

    /// Terminal image protocol.
    #[arg(long, default_value = "auto", global = true)]
    graphics: GraphicsPreference,

    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Report terminal graphics support and show a test image when available.
    Graphics,

    /// Replay a .nimrec game record.
    Replay {
        /// Record file, or - to read from standard input.
        file: PathBuf,

        /// Automatic playback interval in milliseconds.
        #[arg(long, default_value_t = DEFAULT_REPLAY_INTERVAL_MS)]
        interval: u64,

        /// Start playback paused.
        #[arg(long)]
        paused: bool,

        /// Exit three seconds after reaching a finished record's end.
        #[arg(long)]
        exit_on_end: bool,

        /// Print the replay as text instead of starting the TUI.
        #[arg(long)]
        print: bool,
    },
}

fn main() -> ExitCode {
    match execute(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("rs-nim: {error}");
            ExitCode::from(1)
        }
    }
}

fn execute(cli: Cli) -> Result<(), String> {
    match cli.command {
        None => {
            let mut app = app::App::new();
            app.lang = cli.lang;
            app.set_record_dir(cli.record_dir);
            run_tui(app, cli.graphics).map_err(|error| error.to_string())
        }
        Some(Command::Graphics) => run_graphics_command(cli.graphics, cli.lang).map_err(|error| error.to_string()),
        Some(Command::Replay {
            file,
            interval,
            paused,
            exit_on_end,
            print,
        }) => {
            let text = read_record_text(&file)?;
            let record = record::parse(&text).map_err(|error| format!("{}: {error}", file.display()))?;
            if print {
                io::stdout()
                    .write_all(format_replay(&record, cli.lang).as_bytes())
                    .map_err(|error| format!("failed to write replay: {error}"))?;
                return Ok(());
            }
            let app = app::App::new_replay(record, Duration::from_millis(interval), paused, exit_on_end, cli.lang);
            run_tui(app, cli.graphics).map_err(|error| error.to_string())
        }
    }
}

fn read_record_text(path: &Path) -> Result<String, String> {
    if path.as_os_str() == "-" {
        let mut text = String::new();
        io::stdin()
            .read_to_string(&mut text)
            .map_err(|error| format!("failed to read stdin: {error}"))?;
        Ok(text)
    } else {
        std::fs::read_to_string(path).map_err(|error| format!("failed to read {}: {error}", path.display()))
    }
}

fn format_replay(record: &Record, lang: Lang) -> String {
    let mut output = String::new();
    let mut game = Game::new(record.heaps.clone(), record.rule, record.first);

    for (index, mv) in record.moves.iter().copied().enumerate() {
        let side = game.to_move;
        game.apply(mv).expect("moves in a parsed record are always legal");
        let _ = writeln!(
            output,
            "{}",
            lang.print_move(index + 1, record.side_name(side, lang), ui::heap_label(mv.heap), mv.take)
        );
        let _ = writeln!(output, "{}", lang.print_heaps(&format_heaps(&game.heaps)));
        let _ = writeln!(output, "{}", lang.print_nim_sum(nim_sum(&game.heaps)));
    }

    if let Some(winner) = game.winner() {
        let _ = writeln!(output, "{}", lang.print_winner(record.side_name(winner, lang)));
    } else {
        output.push_str(Msg::PrintEndUnfinished.text(lang));
        output.push('\n');
    }
    output
}

fn format_heaps(heaps: &[u32]) -> String {
    heaps
        .iter()
        .enumerate()
        .map(|(index, heap)| format!("{}={heap}", ui::heap_label(index)))
        .collect::<Vec<_>>()
        .join(" ")
}

fn run_tui(mut app: app::App, preference: GraphicsPreference) -> io::Result<()> {
    let (mut terminal, mut terminal_guard) = terminal::init_terminal()?;
    // 問い合わせは raw モードに入った後，イベントループが入力を読み始める前に済ませる．
    let detected = graphics::detect_stdio(preference, None);
    terminal_guard.set_graphics_mode(detected.result.mode);
    app.set_graphics_detection(detected.result);
    let result = run(&mut terminal, app);
    terminal_guard.restore()?;
    result
}

fn run(terminal: &mut ratatui::DefaultTerminal, mut app: app::App) -> io::Result<()> {
    let mut last_tick = Instant::now();
    while !app.should_quit {
        terminal.draw(|frame| ui::draw(frame, &app))?;
        let timeout = TICK.saturating_sub(last_tick.elapsed());
        if event::poll(timeout)? {
            match event::read()? {
                Event::Key(key) if key.kind == KeyEventKind::Press => app.on_key(key),
                Event::Resize(_, _) => {
                    if let Ok(size) = ratatui::crossterm::terminal::window_size() {
                        app.update_graphics_cell_pixels(TerminalPixelSize {
                            columns: size.columns,
                            rows: size.rows,
                            width: size.width,
                            height: size.height,
                        });
                    }
                }
                _ => {}
            }
        }
        if last_tick.elapsed() >= TICK {
            app.on_tick();
            last_tick = Instant::now();
        }
    }
    Ok(())
}

fn run_graphics_command(preference: GraphicsPreference, lang: Lang) -> io::Result<()> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        let detected = graphics::detect_stdio(preference, None);
        print_graphics_report(&detected, lang);
        return Ok(());
    }

    let (mut terminal, mut terminal_guard) = terminal::init_terminal()?;
    // 問い合わせは raw モードに入った後，このコマンドがキー入力を読む前に済ませる．
    let detected = graphics::detect_stdio(preference, None);
    terminal_guard.set_graphics_mode(detected.result.mode);
    let result = show_graphics_demo(&mut terminal, &detected, lang);
    terminal_guard.restore()?;
    print_graphics_report(&detected, lang);
    result
}

fn show_graphics_demo(terminal: &mut ratatui::DefaultTerminal, detected: &graphics::RuntimeDetection, lang: Lang) -> io::Result<()> {
    let size = terminal.size()?;
    let columns = size.width.saturating_sub(4).clamp(1, 40);
    let rows = size.height.saturating_sub(8).clamp(1, 12);
    let mut images = ImageCache::<()>::new(1);
    let protocol = match images.prepare(&detected.result) {
        Some(prepared) => images.get_or_build_image((), Size::new(columns, rows), || {
            graphics::make_demo_image(prepared.cell_pixels, columns, rows)
        }),
        None => None,
    };

    loop {
        terminal.draw(|frame| {
            let [report, demo, hint] = Layout::vertical([Constraint::Length(4), Constraint::Fill(1), Constraint::Length(1)]).areas(frame.area());
            frame.render_widget(Paragraph::new(graphics_report_lines(detected, lang).join("\n")), report);
            if let Some(protocol) = protocol {
                let area = Rect::new(
                    demo.x + demo.width.saturating_sub(columns) / 2,
                    demo.y + demo.height.saturating_sub(rows) / 2,
                    columns.min(demo.width),
                    rows.min(demo.height),
                );
                place_image(frame.buffer_mut(), protocol, area);
            } else {
                let message = format!("{} ({})", Msg::GraphicsUnavailable.text(lang), detected.result.reason.text(lang));
                frame.render_widget(Paragraph::new(message).alignment(Alignment::Center), demo);
            }
            frame.render_widget(Paragraph::new(Msg::GraphicsDemoHint.text(lang)).alignment(Alignment::Center), hint);
        })?;
        if let Event::Key(key) = event::read()?
            && key.kind == KeyEventKind::Press
        {
            return Ok(());
        }
    }
}

fn graphics_report_lines(detected: &graphics::RuntimeDetection, lang: Lang) -> Vec<String> {
    let cell = detected
        .result
        .cell_pixels
        .map_or_else(|| "-".to_owned(), |value| format!("{}x{} px", value.width, value.height));
    vec![
        format!("{}: {}", Msg::GraphicsModeLabel.text(lang), detected.result.mode),
        format!("{}: {cell}", Msg::GraphicsCellPixelsLabel.text(lang)),
        format!("{}: {}", Msg::GraphicsReasonLabel.text(lang), detected.result.reason.text(lang)),
    ]
}

fn print_graphics_report(detected: &graphics::RuntimeDetection, lang: Lang) {
    for line in graphics_report_lines(detected, lang) {
        println!("{line}");
    }
    let present = Msg::Yes.text(lang);
    let absent = Msg::No.text(lang);
    println!("TERM: {}", detected.environment.term.as_deref().unwrap_or("-"));
    println!("TERM_PROGRAM: {}", detected.environment.term_program.as_deref().unwrap_or("-"));
    println!("tmux: {}", if detected.environment.in_tmux { present } else { absent });
    println!("screen: {}", if detected.environment.in_screen { present } else { absent });
    println!("SSH: {}", if detected.environment.ssh { present } else { absent });
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use clap::Parser;

    use super::*;
    use rs_nim::game::{Move, Rule, Side};
    use rs_nim::i18n::Lang;
    use rs_nim::record::Record;

    #[test]
    fn cli_defaults_to_normal_play_in_current_directory() {
        let cli = Cli::try_parse_from(["rs-nim"]).unwrap();

        assert_eq!(cli.record_dir, PathBuf::from("."));
        assert_eq!(cli.lang, Lang::En);
        assert_eq!(cli.graphics, GraphicsPreference::Auto);
        assert!(cli.command.is_none());
    }

    #[test]
    fn graphics_help_lists_the_values_without_descriptions() {
        use clap::CommandFactory;
        let help = Cli::command().render_help().to_string();
        assert!(help.contains("[possible values: auto, kitty, sixel, iterm2, off]"), "{help}");
    }

    #[test]
    fn graphics_is_global_for_normal_replay_and_diagnostics() {
        let normal = Cli::try_parse_from(["rs-nim", "--graphics", "kitty"]).unwrap();
        assert_eq!(normal.graphics, GraphicsPreference::Kitty);

        let replay = Cli::try_parse_from(["rs-nim", "replay", "game.nimrec", "--graphics", "off"]).unwrap();
        assert_eq!(replay.graphics, GraphicsPreference::Off);

        let diagnostics = Cli::try_parse_from(["rs-nim", "graphics", "--graphics", "iterm2", "--lang", "ja"]).unwrap();
        assert_eq!(diagnostics.graphics, GraphicsPreference::Iterm2);
        assert_eq!(diagnostics.lang, Lang::Ja);
        assert!(matches!(diagnostics.command, Some(Command::Graphics)));

        assert!(Cli::try_parse_from(["rs-nim", "--graphics", "halfblocks"]).is_err());
    }

    #[test]
    fn cli_accepts_global_language_before_or_after_replay() {
        let normal = Cli::try_parse_from(["rs-nim", "--lang", "JA"]).unwrap();
        assert_eq!(normal.lang, Lang::Ja);

        let replay = Cli::try_parse_from(["rs-nim", "replay", "game.nimrec", "--lang", "ja"]).unwrap();
        assert_eq!(replay.lang, Lang::Ja);
    }

    #[test]
    fn cli_replay_options_have_documented_defaults() {
        let cli = Cli::try_parse_from(["rs-nim", "replay", "game.nimrec"]).unwrap();

        assert_eq!(cli.record_dir, PathBuf::from("."));
        let Some(Command::Replay {
            file,
            interval,
            paused,
            exit_on_end,
            print,
        }) = cli.command
        else {
            panic!("expected replay command");
        };
        assert_eq!(file, PathBuf::from("game.nimrec"));
        assert_eq!(interval, DEFAULT_REPLAY_INTERVAL_MS);
        assert!(!paused);
        assert!(!exit_on_end);
        assert!(!print);
    }

    #[test]
    fn cli_parses_all_replay_options_and_record_directory() {
        let cli = Cli::try_parse_from([
            "rs-nim",
            "--record-dir",
            "saved-games",
            "replay",
            "game.nimrec",
            "--interval",
            "700",
            "--paused",
            "--exit-on-end",
            "--print",
        ])
        .unwrap();

        assert_eq!(cli.record_dir, PathBuf::from("saved-games"));
        let Some(Command::Replay {
            file,
            interval,
            paused,
            exit_on_end,
            print,
        }) = cli.command
        else {
            panic!("expected replay command");
        };
        assert_eq!(file, PathBuf::from("game.nimrec"));
        assert_eq!(interval, 700);
        assert!(paused);
        assert!(exit_on_end);
        assert!(print);
    }

    #[test]
    fn print_output_contains_names_moves_positions_nim_sums_and_winner() {
        let record = Record {
            rule: Rule::Normal,
            first: Side::Human,
            heaps: vec![1, 1],
            names: [Some("Alice".into()), Some("Bob".into())],
            moves: vec![Move { heap: 0, take: 1 }, Move { heap: 1, take: 1 }],
        };

        let output = format_replay(&record, Lang::En);

        assert!(output.contains("Move 1: Alice A 1"), "{output}");
        assert!(output.contains("Heaps: A=0 B=1"), "{output}");
        assert!(output.contains("Nim-sum: 1"), "{output}");
        assert!(output.contains("Move 2: Bob B 1"), "{output}");
        assert!(output.contains("Heaps: A=0 B=0"), "{output}");
        assert!(output.contains("Nim-sum: 0"), "{output}");
        assert!(output.contains("Winner: Bob"), "{output}");

        let ja = format_replay(&record, Lang::Ja);
        assert!(ja.contains("手数 1: Alice A 1"), "{ja}");
        assert!(ja.contains("山: A=0 B=1"), "{ja}");
        assert!(ja.contains("ニム和: 1"), "{ja}");
        assert!(ja.contains("勝者: Bob"), "{ja}");
    }

    #[test]
    fn print_output_marks_an_unfinished_record() {
        let record = Record {
            rule: Rule::Normal,
            first: Side::Human,
            heaps: vec![2],
            names: [Some("Alice".into()), Some("Bob".into())],
            moves: vec![Move { heap: 0, take: 1 }],
        };

        let output = format_replay(&record, Lang::En);

        assert!(output.contains("Move 1: Alice A 1"), "{output}");
        assert!(output.contains("Heaps: A=1"), "{output}");
        assert!(output.contains("End of record (unfinished)"), "{output}");

        let ja = format_replay(&record, Lang::Ja);
        assert!(ja.contains("棋譜の終わり（未終局）"), "{ja}");
    }

    #[test]
    fn print_output_localizes_omitted_default_names() {
        let record = record::parse("heaps = 1\nA 1\n").unwrap();

        let en = format_replay(&record, Lang::En);
        assert!(en.contains("Move 1: You A 1"), "{en}");
        assert!(en.contains("Winner: You"), "{en}");

        let ja = format_replay(&record, Lang::Ja);
        assert!(ja.contains("手数 1: あなた A 1"), "{ja}");
        assert!(ja.contains("勝者: あなた"), "{ja}");
    }

    #[test]
    fn record_dir_is_not_a_replay_option() {
        assert!(Cli::try_parse_from(["rs-nim", "replay", "game.nimrec", "--record-dir", "x"]).is_err());
    }
}
