//! Looks at the top cards of the deck (`look_at_top`, #278): what they find, where the others go, and
//! what a later draw, look, search or shuffle makes of that, on small boards. The seam is the
//! forward search's odds, against odds worked out by hand from the card text and against the plain
//! reference (`every_word.rs`), which reads no description.

use super::described::searched;
use super::every_word::{Board, Case, InPlayNow, MOST, assert_right, run};
use super::inert::SOLROCK;
use super::*;
use crate::cards::testing::{DRAW_2_POKEMON, FILLER_STAGE_2 as F};

const DREEPY: &str = "ASC-158";
const DRAKLOAK: &str = "ASC-159"; // the top 2: 1 to the hand, the other on the bottom
const DELIBIRD: &str = "DLR-79"; // Active: the top 6, an Energy to the hand, the others on the bottom
const TATSUGIRI: &str = "TWM-131"; // Active: the top 6, a Supporter to the hand, the others shuffled in
const EXPLORER: &str = "PRE-107"; // the top 6: 2 to the hand, the others discarded
const POKEGEAR: &str = "BLK-84"; // the top 7, a Supporter to the hand, the others shuffled in
const ULTRA_BALL: &str = "MEG-131"; // discard 2: a Pokémon from the deck
const NIGHT_STRETCHER: &str = "SFA-61"; // a Pokémon or a Basic Energy from the discard pile
const BOSS: &str = "ASC-183";
const PETREL: &str = "ASC-207"; // Supporter: a Trainer from the deck
const PSYCHIC: &str = "MEE-5";

fn in_play(stacks: &[&[&'static str]]) -> Vec<InPlayNow> {
    let of = |stack: &&[&'static str]| InPlayNow {
        stack: stack.to_vec(),
        attached: Vec::new(),
    };
    stacks.iter().map(of).collect()
}

const RECON: &[&str] = &[DREEPY, DRAKLOAK];

fn board(stacks: &[&[&'static str]], hand: &[&'static str], deck: &[&'static str]) -> Board {
    Board {
        pokemon: in_play(stacks),
        hand: hand.to_vec(),
        deck: deck.to_vec(),
        ..Board::default()
    }
}

fn all_of(prints: &[&str]) -> Goal {
    Goal::And {
        parts: prints.iter().map(|p| in_hand(p, 1)).collect(),
    }
}

/// The goal has the odds given, and the plain reference's.
fn has(board: Board, goal: Goal, odds: f64) {
    let found = searched(&board.build(), &goal, None);
    assert!(
        (found.odds - odds).abs() < 1e-9,
        "{goal:?}: {} not {odds}",
        found.odds
    );
    let case = Case {
        cards: Vec::new(),
        asleep: false,
        board,
        goals: vec![goal],
    };
    assert_right(&run(&[case], 1, false, MOST));
}

#[test]
fn a_look_finds_what_is_among_the_cards_it_sees() {
    let deck = [BOSS, F, F, F, F, F, F, F];
    has(board(&[RECON], &[], &deck), in_hand(BOSS, 1), 2.0 / 8.0);
    has(board(&[&[TATSUGIRI]], &[], &deck), in_hand(BOSS, 1), 6.0 / 8.0);
    has(
        board(&[&[RIOLU]], &[POKEGEAR], &deck),
        in_hand(BOSS, 1),
        7.0 / 8.0,
    );
    has(
        board(&[&[RIOLU]], &[EXPLORER], &deck),
        in_hand(BOSS, 1),
        6.0 / 8.0,
    );
}

/// The second look sees the 2 cards under the first's: the one left goes below them.
#[test]
fn two_looks_in_a_row_see_different_cards() {
    let deck = [BOSS, F, F, F, F, F, F, F];
    has(board(&[RECON, RECON], &[], &deck), in_hand(BOSS, 1), 4.0 / 8.0);
    // With 3 cards the second sees the one the first put on the bottom.
    let both = || all_of(&[BOSS, SOLROCK]);
    has(board(&[RECON, RECON], &[], &[BOSS, SOLROCK, F]), both(), 1.0);
}

/// Poké Pad takes Solrock out and shuffles: with it first, the two looks see 4 of the 7 left.
#[test]
fn looks_before_and_after_a_search_that_shuffles() {
    let deck = [BOSS, SOLROCK, F, F, F, F, F, F];
    let both = || all_of(&[BOSS, SOLROCK]);
    has(board(&[RECON], &[POKE_PAD], &deck), both(), 2.0 / 7.0);
    has(board(&[RECON, RECON], &[POKE_PAD], &deck), both(), 4.0 / 7.0);
}

/// Draw 2 after the look: the 2 above the card put on the bottom, and with 2 cards left, that one too.
#[test]
fn a_draw_reaches_the_card_put_on_the_bottom() {
    let both = || all_of(&[BOSS, SOLROCK]);
    let two = [RECON, &[DRAW_2_POKEMON]];
    has(board(&two, &[], &[BOSS, SOLROCK, F]), both(), 1.0);
    // Of 4: lost only when the look sees both (one goes under the other 2).
    has(board(&two, &[], &[BOSS, SOLROCK, F, F]), both(), 5.0 / 6.0);
}

/// Delibird looks at 6 of the 7 cards. Both seen (5 of 7): the draw takes the 7th and 1 of the 5 on the
/// bottom. The Energy not seen (1 of 7): it is the 7th, and Boss's Orders 1 of 6 on the bottom. Boss's
/// Orders not seen (1 of 7): it is the 7th.
#[test]
fn a_draw_takes_any_card_of_a_group_on_the_bottom() {
    let one_draw = [&[DELIBIRD][..], &[DRAW_2_POKEMON]];
    has(
        board(&one_draw, &[], &[BOSS, PSYCHIC, F, F, F, F, F]),
        all_of(&[BOSS, PSYCHIC]),
        5.0 / 7.0 / 5.0 + 1.0 / 7.0 / 6.0 + 1.0 / 7.0,
    );
}

/// With the turn's draw Ultra Ball lacks one card to discard; any the look takes will do.
#[test]
fn a_card_a_look_takes_pays_a_cost() {
    let hand = [ULTRA_BALL];
    has(
        board(&[RECON], &hand, &[SOLROCK, F, F, F, F, F, F, F]),
        in_hand(SOLROCK, 1),
        1.0,
    );
    let deck = [SOLROCK, PSYCHIC, F, F, F, F, F, F];
    has(
        board(&[&[DELIBIRD]], &hand, &deck),
        in_hand(SOLROCK, 1),
        6.0 / 8.0,
    );
    let deck = [SOLROCK, BOSS, F, F, F, F, F, F];
    has(
        board(&[&[TATSUGIRI]], &hand, &deck),
        in_hand(SOLROCK, 1),
        6.0 / 8.0,
    );
}

/// The Supporter the look finds is played: one seen and not taken isn't one being played.
#[test]
fn a_supporter_a_look_finds_is_played() {
    let deck = [PETREL, NIGHT_STRETCHER, BOSS, F, F, F, F, F];
    has(
        board(&[&[TATSUGIRI]], &[], &deck),
        in_hand(NIGHT_STRETCHER, 1),
        6.0 / 8.0,
    );
}

/// Explorer's Guidance takes 2 of the 3 wanted and Night Stretcher the third, from the discard pile.
#[test]
fn a_card_a_look_discards_is_taken_from_the_discard_pile() {
    has(
        board(
            &[&[RIOLU]],
            &[EXPLORER, NIGHT_STRETCHER],
            &[BOSS, SOLROCK, PSYCHIC, F, F, F, F, F],
        ),
        all_of(&[BOSS, SOLROCK, PSYCHIC]),
        // All 3 among the 6 of 8.
        20.0 / 56.0,
    );
}
