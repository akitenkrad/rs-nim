//! 結果画面の評価の推移の帯（`analysis::evaluation_trail`）の値と悪手の判定を，同梱の全棋譜で確かめる．

use std::path::PathBuf;

use rs_nim::analysis::{BlunderCounts, TrailPoint, blunder_counts, evaluation_trail, initial_heaps, is_blunder, position_wins};
use rs_nim::game::{Game, Rule, Side};
use rs_nim::record::{Record, parse};

const RECORDS: [&str; 3] = ["classic-1357.nimrec", "misere.nimrec", "unfinished.nimrec"];

fn record(name: &str) -> Record {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/records").join(name);
    parse(&std::fs::read_to_string(&path).unwrap()).unwrap()
}

fn final_game(record: &Record) -> Game {
    record.game_at(record.moves.len()).unwrap()
}

/// `position_wins`（手番の側から見た値）を `viewer` の側から見た値に直す．
fn viewer_wins(game: &Game, viewer: Side) -> bool {
    let to_move_wins = position_wins(&game.heaps, game.rule);
    if game.to_move == viewer { to_move_wins } else { !to_move_wins }
}

fn trail_of(name: &str, perspective: Side) -> Vec<TrailPoint> {
    let record = record(name);
    let game = final_game(&record);
    evaluation_trail(&game.history, &record.heaps, record.rule, perspective)
}

#[test]
fn trail_values_match_position_wins_ply_by_ply_from_both_sides() {
    for name in RECORDS {
        let record = record(name);
        let game = final_game(&record);
        assert_eq!(initial_heaps(&game.heaps, &game.history), record.heaps, "{name}");
        for perspective in [Side::Human, Side::Cpu] {
            let points = evaluation_trail(&game.history, &record.heaps, record.rule, perspective);
            assert_eq!(points.len(), record.moves.len(), "{name} {perspective:?}");
            for (index, point) in points.iter().enumerate() {
                let before = record.game_at(index).unwrap();
                let after = record.game_at(index + 1).unwrap();
                let mover = before.to_move;
                assert_eq!(point.mover, mover, "{name} ply {}", index + 1);
                assert_eq!(
                    point.perspective_wins,
                    viewer_wins(&after, perspective),
                    "{name} {perspective:?} ply {}",
                    index + 1
                );
                let blunder = is_blunder(viewer_wins(&before, mover), !viewer_wins(&after, mover));
                assert_eq!(point.blunder, blunder, "{name} ply {}", index + 1);
            }
        }
    }
}

#[test]
fn finished_records_end_with_the_actual_winner() {
    for name in ["classic-1357.nimrec", "misere.nimrec"] {
        let record = record(name);
        let winner = final_game(&record).winner().expect("the record is finished");
        for perspective in [Side::Human, Side::Cpu] {
            let last = *trail_of(name, perspective).last().unwrap();
            assert_eq!(last.perspective_wins, winner == perspective, "{name} {perspective:?}");
        }
    }
    // classic-1357 は Bob（CPU 側）が最後の石を取って勝つ．misere は最後の石を取った人間側が負ける．
    assert_eq!(final_game(&record("classic-1357.nimrec")).winner(), Some(Side::Cpu));
    assert_eq!(final_game(&record("misere.nimrec")).winner(), Some(Side::Cpu));

    // 終わっていない棋譜の最後の点は理論値（実際の勝敗ではない）．
    let unfinished = record("unfinished.nimrec");
    let game = final_game(&unfinished);
    assert!(game.winner().is_none());
    assert_eq!(
        trail_of("unfinished.nimrec", Side::Cpu).last().unwrap().perspective_wins,
        viewer_wins(&game, Side::Cpu)
    );
}

/// 悪手の手（1 始まりの手数）．
fn blunder_plies(points: &[TrailPoint]) -> Vec<usize> {
    points
        .iter()
        .enumerate()
        .filter(|(_, point)| point.blunder)
        .map(|(index, _)| index + 1)
        .collect()
}

#[test]
fn blunder_counts_of_the_bundled_records_are_fixed() {
    for perspective in [Side::Human, Side::Cpu] {
        // classic-1357: 1 3 5 7 はニム和 0 で先手（Alice）の負け．Bob は毎回ニム和 0 に戻すので，
        // Alice は一度も勝ちの局面を持たず（悪手にならない），Bob は勝ちを手放さない．
        let classic = trail_of("classic-1357.nimrec", perspective);
        assert_eq!(blunder_counts(&classic), BlunderCounts { human: 0, cpu: 0 });

        // misere（1 2，ミゼール）: 先手（人間側）は B を 2 個とも取れば勝ち（相手に 1 の山を 1 つ渡す）．
        // B 1 で 1 1 を渡したのは悪手（1 の山が偶数個なら手番の勝ち）．
        let misere = trail_of("misere.nimrec", perspective);
        assert_eq!(blunder_counts(&misere), BlunderCounts { human: 1, cpu: 0 });
        assert_eq!(blunder_plies(&misere), vec![1]);

        // unfinished（3 4 5，CPU 先手）: CPU の A 2 は 1 4 5（ニム和 0）にする正しい手．
        // 人間は負けの局面から指したので悪手にならない．
        let unfinished = trail_of("unfinished.nimrec", perspective);
        assert_eq!(blunder_counts(&unfinished), BlunderCounts { human: 0, cpu: 0 });
    }
    assert!(position_wins(&[1, 2], Rule::Misere), "the first player wins 1 2 in misere");
    assert!(position_wins(&[1, 1], Rule::Misere), "1 1 is a win for the side to move in misere");
    assert!(!position_wins(&[1, 3, 5, 7], Rule::Normal), "1 3 5 7 has nim-sum 0");
    assert!(!position_wins(&[1, 4, 5], Rule::Normal), "1 4 5 has nim-sum 0");
}
