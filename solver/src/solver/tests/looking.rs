//! Looks at the top cards of the deck (`look_at_top`, #278): what they find, where the others go, and
//! what a later draw, look, search or shuffle makes of that, on small boards. The seam is the
//! forward search's odds, against odds worked out by hand from the card text and against the plain
//! reference (`every_word.rs`), which reads no description.

use super::described::searched;
use super::every_word::{Board, Case, InPlayNow, MOST, Stuck, assert_right, run};
use super::inert::SOLROCK;
use super::*;
use crate::cards::testing::{DRAW_2_POKEMON, FILLER_STAGE_2 as F};
use crate::engine::Command;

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
pub(super) fn has(board: Board, goal: Goal, odds: f64) {
    let found = searched(&board.build(), &goal, None);
    assert!(
        (found.odds - odds).abs() < 1e-9,
        "{goal:?}: {} not {odds}",
        found.odds
    );
    let case = Case {
        cards: Vec::new(),
        stuck: Stuck::No,
        moved: None,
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

/// Which cards are prizes isn't known: 6 of the 10 unseen are, and a look sees the deck's.
fn unknown_prizes(hand: [&'static str; 7], unseen: [&'static str; 10]) -> Session<'static> {
    let mut deck: Contents = Vec::new();
    for print in hand.iter().chain(&unseen).chain(&[F, F]) {
        match deck.iter_mut().find(|(p, _)| p == print) {
            Some((_, n)) => *n += 1,
            None => deck.push((print.to_string(), 1)),
        }
    }
    let mut s = your_turn_1_going_second(deck, &hand, 0, &unseen[4..], F);
    crate::cards::testing::next_turn(&mut s, F);
    let onto = s.state().players[0].active.as_ref().unwrap().stack[0];
    if let Some(&card) = crate::cards::testing::in_hand(&s, DRAKLOAK).first() {
        s.submit(Command::Evolve { card, onto }).unwrap();
    }
    s
}

fn has_with_unknown_prizes(s: &Session<'static>, goal: &Goal, odds: f64) {
    let found = searched(s, goal, None).odds;
    let record = s.record();
    let at = record.main_line_end();
    let reference = number(super::odds(cards(), record, at, goal, Horizon::ThisTurn).unwrap());
    assert!(close(reference, odds), "the reference: {reference} not {odds}");
    assert!(close(found, odds), "{found} not {odds}");
}

#[test]
fn a_look_sees_the_deck_and_not_the_prizes() {
    let unseen = [BOSS, F, F, F, F, F, F, F, F, F];
    let s = unknown_prizes([RIOLU, POKEGEAR, F, F, F, F, F], unseen);
    has_with_unknown_prizes(&s, &in_hand(BOSS, 1), 4.0 / 10.0);
    let s = unknown_prizes([DREEPY, DRAKLOAK, F, F, F, F, F], unseen);
    has_with_unknown_prizes(&s, &in_hand(BOSS, 1), 2.0 / 10.0);
}

/// Boss's Orders is among the 10 unseen, 6 of them prizes; the look puts a card on the bottom, and
/// Poké Pad's shuffle and search tell the rest. Solrock takes the Poké Pad.
#[test]
fn a_look_before_the_first_search_with_unknown_prizes() {
    let unseen = [BOSS, SOLROCK, F, F, F, F, F, F, F, F];
    let s = unknown_prizes([DREEPY, DRAKLOAK, POKE_PAD, F, F, F, F], unseen);
    // Solrock in the deck (4/10), out of it first: then Boss's Orders among the 3 left is 3/9, and the
    // look sees 2 of them. With Solrock prized or not, taking Boss's Orders first is no better.
    has_with_unknown_prizes(&s, &all_of(&[BOSS, SOLROCK]), 0.4 * 3.0 / 9.0 * 2.0 / 3.0);
}

/// 1 of a Trainer only Petrel finds and an Energy only Hilda finds; blind, either Supporter finds its
/// own in 4 of 10. A play that shows the deck first says which one to play: only with both among the 6
/// prizes is it lost, in C(8,4) = 70 of the C(10,6) = 210 ways to set them.
#[test]
fn a_play_that_only_shows_which_cards_are_prizes_helps_the_next_choice() {
    const HILDA: &str = "WHT-84"; // Supporter: an Evolution Pokémon and an Energy from the deck
    const BUG_CATCHING_SET: &str = "PRE-102"; // the top 7: Grass Pokémon and Basic Grass Energy
    const POFFIN: &str = "ASC-184"; // up to 2 Basics with 70 HP or less from the deck to the Bench
    let either = Goal::Or {
        parts: vec![in_hand(NIGHT_STRETCHER, 1), in_hand(PSYCHIC, 1)],
    };
    let unseen = [NIGHT_STRETCHER, PSYCHIC, F, F, F, F, F, F, F, F];
    let blind = unknown_prizes([RIOLU, PETREL, HILDA, F, F, F, F], unseen);
    has_with_unknown_prizes(&blind, &either, 4.0 / 10.0);
    for shows in [BUG_CATCHING_SET, POFFIN] {
        let s = unknown_prizes([RIOLU, PETREL, HILDA, shows, F, F, F], unseen);
        has_with_unknown_prizes(&s, &either, 1.0 - 70.0 / 210.0);
    }
}

/// Boss's Orders is seen among the 6 (6 of 7) and goes to the bottom: Poké Pad's shuffle and 2 draws
/// from 7 find it. Not seen, it is the one card left on top. The look takes nothing wanted.
#[test]
fn a_look_that_only_puts_cards_on_the_bottom_helps_a_draw() {
    has(
        board(
            &[&[DELIBIRD], &[DRAW_2_POKEMON]],
            &[POKE_PAD],
            &[BOSS, F, F, F, F, F, F],
        ),
        in_hand(BOSS, 1),
        1.0 / 7.0 + 6.0 / 7.0 * 2.0 / 7.0,
    );
}
