//! 対局の評価の推移（結果画面の帯）と悪手の判定．UI に依存しない．
//!
//! Nim は完全に解けているので，帯の値は推定ではなく理論値（厳密）である．
//! [`position_wins`] は «その局面で手番の側» が勝てるかを返す．山が残っていれば
//! [`game::winning_move`] が手を返すか（正規形は Bouton の定理，ミゼールは古典的な修正），
//! 山がすべて 0 なら «直前の手番が最後の石を取った» 局面として，ルールで勝敗を決める．
//! この関数が定義どおりの全探索（`game::brute_wins`）と全局面で一致することをテストで確かめている．
//! 結果画面では手番の側の値を，表示する側（`perspective`）の値に直して並べる．

use crate::game::{self, Move, Rule, Side};

/// 帯の 1 区画（1 手）．
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrailPoint {
    /// この手を指した側．
    pub mover: Side,
    /// この手を指した後の局面で，`perspective` の側が勝ちか（Nim に引き分けは無い）．
    /// 終局した局面は実際の勝敗（`Game::winner`）と一致する．
    pub perspective_wins: bool,
    /// 悪手か（指した側から見て，指す前は勝ちの局面だったのに，指した後に相手へ勝ちの局面を渡した手）．
    pub blunder: bool,
}

/// 手番の側が勝てるか（理論値）．
///
/// 山がすべて 0 の局面は «直前の手番が最後の石を取った» 局面なので，
/// 通常ルールでは手番の側の負け，ミゼールでは手番の側の勝ち．
pub fn position_wins(heaps: &[u32], rule: Rule) -> bool {
    if heaps.iter().all(|&h| h == 0) {
        return rule == Rule::Misere;
    }
    game::winning_move(heaps, rule).is_some()
}

/// 指す前と後の局面から悪手かを決める．`before_wins` は指す前の局面で指す側が勝ちか，
/// `opponent_wins_after` は指した後の局面で（次の手番の）相手が勝ちか．
pub fn is_blunder(before_wins: bool, opponent_wins_after: bool) -> bool {
    before_wins && opponent_wins_after
}

/// `history`（`Game::history`）の各手を指した後の局面を，`perspective` の側から見た勝ち・負けで並べる．
///
/// `initial_heaps` は開始時の山．先手は `history` の最初の手の側．
/// 合法でない手（山が無い・0 個・多すぎる・手番の順が合わない）に出会ったら，そこまでの点を返す．
pub fn evaluation_trail(history: &[(Side, Move)], initial_heaps: &[u32], rule: Rule, perspective: Side) -> Vec<TrailPoint> {
    let mut heaps = initial_heaps.to_vec();
    let mut points = Vec::with_capacity(history.len());
    let mut expected = history.first().map(|&(side, _)| side);
    for &(mover, mv) in history {
        if Some(mover) != expected {
            break;
        }
        let Some(heap) = heaps.get_mut(mv.heap) else {
            break;
        };
        if mv.take == 0 || mv.take > *heap {
            break;
        }
        let before_wins = position_wins(&heaps, rule);
        heaps[mv.heap] -= mv.take;
        // 指した後は相手の手番．
        let opponent_wins = position_wins(&heaps, rule);
        let mover_wins = !opponent_wins;
        points.push(TrailPoint {
            mover,
            perspective_wins: if mover == perspective { mover_wins } else { opponent_wins },
            blunder: is_blunder(before_wins, opponent_wins),
        });
        expected = Some(mover.other());
    }
    points
}

/// 側ごとの悪手の数．
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BlunderCounts {
    pub human: usize,
    pub cpu: usize,
}

impl BlunderCounts {
    pub fn of(&self, side: Side) -> usize {
        match side {
            Side::Human => self.human,
            Side::Cpu => self.cpu,
        }
    }
}

/// 悪手の数（側ごと）．
pub fn blunder_counts(points: &[TrailPoint]) -> BlunderCounts {
    points
        .iter()
        .filter(|point| point.blunder)
        .fold(BlunderCounts::default(), |mut counts, point| {
            match point.mover {
                Side::Human => counts.human += 1,
                Side::Cpu => counts.cpu += 1,
            }
            counts
        })
}

/// 着手列と今の山から，開始時の山を戻す（取った数を足し戻す）．
pub fn initial_heaps(heaps: &[u32], history: &[(Side, Move)]) -> Vec<u32> {
    let mut initial = heaps.to_vec();
    for &(_, mv) in history {
        if let Some(heap) = initial.get_mut(mv.heap) {
            *heap += mv.take;
        }
    }
    initial
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{Game, brute_wins};
    use std::collections::HashMap;

    #[test]
    fn position_wins_matches_brute_force_on_every_small_position() {
        // 山 4 つ・各 0〜5 の全局面（6^4 = 1296 局面）を両ルールで照合する．山がすべて 0 の局面も含める．
        for rule in [Rule::Normal, Rule::Misere] {
            let mut memo = HashMap::new();
            let mut checked = 0;
            for a in 0..=5 {
                for b in 0..=5 {
                    for c in 0..=5 {
                        for d in 0..=5 {
                            let heaps = vec![a, b, c, d];
                            let brute = brute_wins(&mut heaps.clone(), rule, &mut memo);
                            assert_eq!(position_wins(&heaps, rule), brute, "{heaps:?} {rule:?}");
                            checked += 1;
                        }
                    }
                }
            }
            assert_eq!(checked, 1296);
        }
    }

    #[test]
    fn empty_heaps_follow_the_rule() {
        assert!(!position_wins(&[0, 0, 0], Rule::Normal));
        assert!(position_wins(&[0, 0, 0], Rule::Misere));
        assert!(!position_wins(&[], Rule::Normal));
    }

    #[test]
    fn handmade_blunder_is_a_win_handed_to_the_opponent() {
        // 1 3 5 6 はニム和 1 で手番の勝ち．A を 1 取ると 0 3 5 6（ニム和 0）で勝ちを保つが，
        // D を 1 取ると 1 3 5 5（ニム和 2）で相手に勝ちを渡す．
        let start = vec![1, 3, 5, 6];
        assert!(position_wins(&start, Rule::Normal));
        let good = [(Side::Human, Move { heap: 0, take: 1 })];
        let points = evaluation_trail(&good, &start, Rule::Normal, Side::Human);
        assert_eq!(
            points,
            [TrailPoint {
                mover: Side::Human,
                perspective_wins: true,
                blunder: false
            }]
        );
        let bad = [(Side::Human, Move { heap: 3, take: 1 })];
        let points = evaluation_trail(&bad, &start, Rule::Normal, Side::Human);
        assert_eq!(
            points,
            [TrailPoint {
                mover: Side::Human,
                perspective_wins: false,
                blunder: true
            }]
        );
        assert_eq!(blunder_counts(&points), BlunderCounts { human: 1, cpu: 0 });
    }

    #[test]
    fn no_move_from_a_losing_position_is_a_blunder() {
        // 1 3 5 7 はニム和 0 で手番の負け．どの手を指しても相手の勝ちになるが，悪手には数えない．
        let start = vec![1, 3, 5, 7];
        for rule in [Rule::Normal, Rule::Misere] {
            assert!(!position_wins(&start, rule));
            for heap in 0..start.len() {
                for take in 1..=start[heap] {
                    let history = [(Side::Cpu, Move { heap, take })];
                    let points = evaluation_trail(&history, &start, rule, Side::Cpu);
                    assert_eq!(points.len(), 1);
                    assert!(!points[0].perspective_wins, "{rule:?} {heap} {take}");
                    assert!(!points[0].blunder, "{rule:?} {heap} {take}");
                }
            }
        }
    }

    #[test]
    fn finished_games_end_with_the_actual_winner_from_both_sides() {
        for rule in [Rule::Normal, Rule::Misere] {
            let mut game = Game::new(vec![1, 2], rule, Side::Human);
            for mv in [Move { heap: 1, take: 1 }, Move { heap: 0, take: 1 }, Move { heap: 1, take: 1 }] {
                game.apply(mv).unwrap();
            }
            let winner = game.winner().unwrap();
            for perspective in [Side::Human, Side::Cpu] {
                let points = evaluation_trail(&game.history, &[1, 2], rule, perspective);
                assert_eq!(points.len(), 3);
                assert_eq!(points.last().unwrap().perspective_wins, winner == perspective, "{rule:?} {perspective:?}");
            }
        }
    }

    #[test]
    fn illegal_or_out_of_turn_moves_stop_the_trail() {
        let history = [(Side::Human, Move { heap: 0, take: 1 }), (Side::Human, Move { heap: 1, take: 1 })];
        assert_eq!(evaluation_trail(&history, &[1, 2], Rule::Normal, Side::Human).len(), 1);
        let history = [(Side::Human, Move { heap: 0, take: 3 })];
        assert!(evaluation_trail(&history, &[1, 2], Rule::Normal, Side::Human).is_empty());
        assert!(evaluation_trail(&[], &[1, 2], Rule::Normal, Side::Human).is_empty());
        assert_eq!(blunder_counts(&[]), BlunderCounts::default());
    }

    #[test]
    fn initial_heaps_are_restored_from_the_history() {
        let mut game = Game::new(vec![1, 3, 5, 7], Rule::Normal, Side::Human);
        game.apply(Move { heap: 3, take: 2 }).unwrap();
        game.apply(Move { heap: 1, take: 3 }).unwrap();
        assert_eq!(initial_heaps(&game.heaps, &game.history), vec![1, 3, 5, 7]);
    }
}
