//! A draw's groups in the forward search (#273, ADR 0012): the passes whose draws start in few groups
//! and split where a line needs it. The seam is the forward search's odds, on the way and finished,
//! against the exhaustive search and odds worked out by hand. Every small board of the word and
//! pair checks is searched with and without them too (`every_word.rs`, `check`).

use super::described::in_play;
use super::described::question;
use super::every_word::{Board, InPlayNow};
use super::inert::{LUNATONE, SOLROCK, contents, play_first};
use super::keys::import_log;
use super::small_boards::all_in_hand;
use super::*;
use crate::cards::testing::FILLER_STAGE_2 as FILLER;
use crate::cards::testing::{
    DRAW_2_POKEMON, ENERGY_DRAW_2_POKEMON, ENERGY_DRAW_3_SUPPORTER, ENERGY_HAND_DRAW_SUPPORTER,
    MAY_DISCARD_ITEM, NEW_HAND_ITEM,
};
use crate::solver::Place;
use crate::solver::by_thinning::without_thinning;
use crate::solver::forward::{Found, Odds, With, forward_with};
use crate::solver::{Question, choose};

const CARMINE: &str = "PRE-103";
const MAKUHITA: &str = "MEG-72";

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

/// Draw 2 Pokémon Active, then a Supporter: Carmine ("Discard your hand and draw 5 cards") or the test-only
/// "Discard all Basic Energy cards from your hand, and draw a card for each". In a hand of Energy both leave
/// the same position before their draw, but the second read every card to get there: a group that counts the
/// drawn card with others doesn't have that line, though Carmine's odds from there are known. By hand: 4
/// Fighting Energy in the hand, 2 cards drawn of a Riolu, one of each of the two, `threes` Supporters that
/// discard a Fighting Energy to draw 3, and `energy` Fighting Energy; then the best Supporter's draw.
#[test]
fn a_play_that_read_a_card_the_group_doesnt_know_has_no_odds_from_another_plays_draw() {
    for (threes, energy) in [(3, 3), (4, 3), (2, 4), (3, 4), (2, 5)] {
        let deck = contents(&[
            (DRAW_2_POKEMON, 1),
            (MAKUHITA, 2),
            (POKE_PAD, 1),
            (RIOLU, 1),
            (ENERGY_HAND_DRAW_SUPPORTER, 1),
            (CARMINE, 1),
            (ENERGY_DRAW_3_SUPPORTER, threes),
            (FIGHTING, 10 + energy),
        ]);
        let hand = [
            DRAW_2_POKEMON,
            MAKUHITA,
            MAKUHITA,
            POKE_PAD,
            FIGHTING,
            FIGHTING,
            FIGHTING,
        ];
        let mut s = your_turn_1_going_second(deck, &hand, 2, &[FIGHTING; 6], FIGHTING);
        play_first(&mut s, POKE_PAD);
        let record = s.record().clone();

        let cards = 3 + threes + energy;
        // The Riolu is one of the cards left: `n` of them drawn.
        let then = |n: u32| f64::from(n) / f64::from(cards - 2);
        let with_carmine = f64::from(cards - 2) * then(5);
        let reads_two_energy = f64::from(energy) * then(5);
        let reads_one_other = f64::from(threes) * then(4);
        let draws_3 = (choose(threes, 2) + f64::from(threes * energy)) * then(3);
        let riolu = f64::from(cards - 1);
        let by_hand =
            (riolu + with_carmine + reads_two_energy + reads_one_other + draws_3) / choose(cards, 2);

        let goal = in_hand(RIOLU, 1);
        for fine_groups in [false, true] {
            let found = searched(&question(&record, &goal), fine_groups, u64::MAX);
            assert!(found.whole);
            assert!(close(found.odds, by_hand), "{} vs {by_hand}", found.odds);
            let over = found.floors.iter().find(|floor| floor.odds > by_hand + 1e-9);
            assert!(over.is_none(), "{over:?} over {by_hand}");
        }
    }
}

/// A turn of many draws in any order: the draw 4 Supporter, Lunar Cycle, a Pokémon that discards a Fighting
/// Energy to draw 2 and an Item, "Discard your hand and draw 3 cards". A position met again after it was
/// found to be worth at most some odds with few draws left still has its other plays to try with more.
#[test]
fn a_position_worth_at_most_some_odds_with_few_draws_left_isnt_done() {
    let deck = contents(&[
        (SOLROCK, 1),
        (DRAW_4_SUPPORTER, 1),
        (RIOLU, 1),
        (NEW_HAND_ITEM, 2),
        (ENERGY_DRAW_2_POKEMON, 2),
        (LUNATONE, 1),
        (FIGHTING, 18),
    ]);
    let mut hand = [FIGHTING; 7];
    hand[..2].copy_from_slice(&[SOLROCK, DRAW_4_SUPPORTER]);
    let s = your_turn_1_going_second(deck, &hand, 0, &[FIGHTING; 6], FIGHTING);
    let record = s.record().clone();
    let goal = in_hand(RIOLU, 1);
    let question = question(&record, &goal);
    // The exhaustive search's, with no play that only thins (`without_thinning`, 2026-12-22, about 10 s).
    let plain = 0.259_007_613_758_269_64;
    for fine_groups in [false, true] {
        let found = searched(&question, fine_groups, u64::MAX);
        assert!(found.whole);
        assert!(close(found.odds, plain), "{} vs {plain}", found.odds);
    }
}

const JUDGE: &str = "POR-76"; // each player shuffles their hand into their deck and draws 4

/// The prizes unknown: Solrock is one of 14 cards not seen, 6 of them prizes. Draw 4 Supporter shuffles the
/// Energy and a filler in, 10 cards, and Draw 2 Pokémon draws after it: Solrock is in the deck in 8 of 14 and
/// among 6 of its 10 cards. The Energy matters to no play, but it was seen going in, so it is no prize: drawn, it says
/// less of where Solrock is than a card that might have been one, and the two aren't one group.
#[test]
fn a_card_seen_going_into_the_deck_isnt_alike_with_one_that_may_be_a_prize() {
    let pokemon = |print: &'static str| InPlayNow {
        stack: vec![print],
        attached: Vec::new(),
    };
    for goal in [in_hand(SOLROCK, 1), in_play(SOLROCK, Place::InPlay)] {
        for supporter in [DRAW_4_SUPPORTER, JUDGE] {
            let board = Board {
                pokemon: vec![pokemon(RIOLU), pokemon(DRAW_2_POKEMON)],
                hand: vec![FIGHTING, supporter],
                deck: [&[SOLROCK][..], &[FILLER; 7]].concat(),
                prizes_unknown: true,
                ..Board::default()
            };
            let odds = super::described::searched(&board.build(), &goal, None).odds;
            let by_hand = 8.0 / 14.0 * 6.0 / 10.0;
            assert!(close(odds, by_hand), "{supporter}, {goal:?}: {odds}, {by_hand}");
        }
    }
}

const DUNSPARCE: &str = "JTG-120";
const DUDUNSPARCE: &str = "PRE-80"; // Ability: draw 3, then it and all cards attached are shuffled into the deck

/// The prizes unknown: Solrock is one of 14 cards not seen, 6 of them prizes. Dudunsparce draws 3 of the 8 in the
/// deck, then it and its Dunsparce are shuffled into the other 5, and May Discard Item draws 1 of those 7, then 2
/// for the Energy. Solrock is among the first 3 (3/14) and Dudunsparce among the next 3 (3/7), or both are among
/// the next 3 (5/14 × 1/7). The 1 card may be Dunsparce, seen going in, or a filler that might have been a prize:
/// neither matters to a play, but the draws of 2 after them aren't alike.
#[test]
fn a_later_draw_isnt_alike_after_a_card_seen_going_in_and_one_that_may_have_been_a_prize() {
    let pokemon = |stack: &[&'static str]| InPlayNow {
        stack: stack.to_vec(),
        attached: Vec::new(),
    };
    let board = Board {
        pokemon: vec![pokemon(&[RIOLU]), pokemon(&[DUNSPARCE, DUDUNSPARCE])],
        hand: vec![MAY_DISCARD_ITEM, FIGHTING],
        deck: [&[SOLROCK][..], &[FILLER; 7]].concat(),
        prizes_unknown: true,
        ..Board::default()
    };
    let goal = Goal::And {
        parts: vec![in_hand(SOLROCK, 1), in_hand(DUDUNSPARCE, 1)],
    };
    let odds = super::described::searched(&board.build(), &goal, None).odds;
    let by_hand = 3.0 / 14.0 * 3.0 / 7.0 + 5.0 / 14.0 / 7.0;
    assert!(close(odds, by_hand), "{odds}, {by_hand}");
}
