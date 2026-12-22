//! A draw's groups in the forward search (#273, ADR 0012): the passes whose draws start in few groups
//! and split where a line needs it. The seam is the forward search's odds, on the way and finished,
//! against the exhaustive search and odds worked out by hand. Every small board of the word and
//! pair checks is searched with and without them too (`every_word.rs`, `check`).

use super::described::question;
use super::inert::{LUNATONE, SOLROCK, contents, play_first};
use super::keys::import_log;
use super::small_boards::all_in_hand;
use super::*;
use crate::solver::by_thinning::without_thinning;
use crate::solver::forward::{Found, Odds, With, forward_with};
use crate::solver::{Question, choose};

fn searched(question: &Question, fine_groups: bool, most: u64) -> Odds {
    let with = With {
        fine_groups,
        ..With::default()
    };
    match forward_with(question, with, &|n| n >= most, &mut |_| {}).unwrap() {
        Found::Odds(odds) => odds,
        Found::AlreadyTrue => panic!("already true"),
    }
}

/// Going second, after a Poké Pad that found nothing (the prizes a Riolu and 5 Psychic Energy):
/// Lunatone Active, Solrock on the Bench, the test-only Draw 4 Supporter ("Shuffle your hand into your deck.
/// Then, draw 4 cards") and 3 Psychic Energy in hand. The deck: 2 Riolu, 4 Basic Fighting Energy and 6
/// Psychic Energy.
fn draw_4_then_lunar_cycle() -> Session<'static> {
    let deck = contents(&[
        (LUNATONE, 1),
        (SOLROCK, 1),
        (POKE_PAD, 1),
        (DRAW_4_SUPPORTER, 1),
        (RIOLU, 3),
        (FIGHTING, 4),
        (PSYCHIC, 14),
    ]);
    let hand = [
        LUNATONE,
        SOLROCK,
        POKE_PAD,
        DRAW_4_SUPPORTER,
        PSYCHIC,
        PSYCHIC,
        PSYCHIC,
    ];
    let prizes = [RIOLU, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC];
    let mut s = your_turn_1_going_second(deck, &hand, 1, &prizes, PSYCHIC);
    play_first(&mut s, POKE_PAD);
    s
}

/// Hands with no Riolu start in one group, but one with a Basic Fighting Energy has the cost of Lunar
/// Cycle ("discard a Basic Fighting Energy card from your hand in order to use this Ability. Draw 3
/// cards"), and they leave different decks for it. By hand: 4 of the 15 cards shuffled together (2
/// Riolu, 4 Fighting, 9 Psychic Energy), then 3 of the 11 left if there is a Fighting Energy among them.
#[test]
fn hands_of_one_group_that_leave_different_decks_for_a_later_draw() {
    let s = draw_4_then_lunar_cycle();
    let record = s.record().clone();
    for wanted in [1, 2] {
        let mut by_hand = 0.0;
        for riolu in 0..=2 {
            for energy in 0..=4 - riolu {
                let first =
                    choose(2, riolu) * choose(4, energy) * choose(9, 4 - riolu - energy) / choose(15, 4);
                for more in 0..=2 - riolu {
                    let then = match (energy, more) {
                        (0, 0) => 1.0,
                        (0, _) => 0.0,
                        _ => choose(2 - riolu, more) * choose(9 + riolu, 3 - more) / choose(11, 3),
                    };
                    if riolu + more >= wanted {
                        by_hand += first * then;
                    }
                }
            }
        }
        let goal = in_hand(RIOLU, wanted);
        let found = searched(&question(&record, &goal), false, u64::MAX);
        assert!(found.whole);
        assert!(close(found.odds, by_hand), "{} vs {by_hand}", found.odds);
        // The exhaustive search does better, but only by thinning the deck first.
        let (_, plain) = without_thinning(&question(&record, &goal), SpeedUps::ALL, 1_000_000).unwrap();
        assert!(close(plain, by_hand), "{plain} vs {by_hand}");
        // On the way there it never falls and is never above.
        let floors: Vec<f64> = found.floors.iter().map(|floor| floor.odds).collect();
        assert!(floors.len() > 3, "{floors:?}");
        assert!(floors.windows(2).all(|w| w[0] <= w[1]), "{floors:?}");
        assert!(floors.iter().all(|floor| *floor <= by_hand + 1e-9), "{floors:?}");
    }
}

/// Alakazam and Gengar game, node 30, "Abra": a turn that chains draws. Once each kind of pass has
/// been through its first draws, the groups that start coarse have found lines through several draws
/// that the others' first pass can't reach.
#[test]
fn a_turn_that_chains_draws_has_its_likely_lines_early() {
    let record = import_log(cards(), "alakazam-gengar");
    let goal = all_in_hand(&["Abra"]);
    let question = Question {
        node: Some(30),
        ..question(&record, &goal)
    };
    let [coarse, fine] = [false, true].map(|fine| searched(&question, fine, 75_000).odds);
    assert!(coarse > fine + 0.1, "{coarse}, {fine}");
}
