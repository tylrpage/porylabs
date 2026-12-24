//! A card taken only to pay with (#317): while something still to come this turn can take cards of any
//! kind from the hand, every choice that takes cards into the hand may take one for that, whatever its
//! play was made for. The seam is the forward search's odds, against odds worked out by hand from the
//! card text and against the plain reference (`every_word.rs`), which reads no description.

use super::every_word::{Board, InPlayNow};
use super::inert::SOLROCK;
use super::looking::has;
use super::*;
use crate::cards::testing::{
    FILLER_STAGE_2 as F, SEARCH_DISCARD_DRAW_SUPPORTER, SEARCH_DISCARD_POKEMON_SUPPORTER,
};
use crate::solver::Place;

const DREEPY: &str = "ASC-158";
const DRAKLOAK: &str = "ASC-159"; // the top 2: 1 to the hand, the other on the bottom
const SECRET_BOX: &str = "TWM-163"; // discard 3: an Item, a Tool, a Supporter and a Stadium from the deck
const AIR_BALLOON: &str = "ASC-181"; // Tool
const POKEGEAR: &str = "BLK-84"; // the top 7, a Supporter to the hand, the others shuffled in
const MEOWTH_EX: &str = "POR-62"; // Basic; Benched from the hand, a Supporter from the deck
const LANA_S_AID: &str = "TWM-155"; // Supporter: 3 Pokémon or Basic Energy from the discard pile
const BOSS: &str = "ASC-183";
const SALVATORE: &str = "TEF-160"; // evolves one of your Pokémon with a card from the deck
const LUCARIO: &str = "30C-83"; // from Riolu, no Ability

fn board(stacks: &[&[&'static str]], hand: &[&'static str], deck: &[&'static str]) -> Board {
    let of = |stack: &&[&'static str]| InPlayNow {
        stack: stack.to_vec(),
        attached: Vec::new(),
    };
    Board {
        pokemon: stacks.iter().map(of).collect(),
        hand: hand.to_vec(),
        deck: deck.to_vec(),
        ..Board::default()
    }
}

/// `costs`, whose cost is one card more than `hand` and the turn's draw, is known to be on the bottom of the
/// deck. `play` shuffles it in and takes a card no goal asks for: Drakloak then sees 2 of 12 cards, and `goal`
/// or the card that searches for it is one of them in 1 - (10 x 9) / (12 x 11) = 7/22.
fn shuffled_in_by(
    play: &'static str,
    found: &[&'static str],
    costs: &'static str,
    hand: &[&'static str],
    goal: &'static str,
) {
    let mut deck = found.to_vec();
    deck.push(goal);
    deck.resize(12, F);
    let board = Board {
        bottom: vec![costs],
        ..board(&[&[RIOLU], &[DREEPY, DRAKLOAK]], &[hand, &[play]].concat(), &deck)
    };
    has(board, in_hand(goal, 1), 7.0 / 22.0);
}

#[test]
fn a_search_made_to_shuffle_takes_a_card_to_pay_with() {
    shuffled_in_by(POKE_PAD, &[MAKUHITA], SECRET_BOX, &[FIGHTING], AIR_BALLOON);
    shuffled_in_by(POKE_PAD, &[MAKUHITA], ULTRA_BALL, &[], MEOWTH_EX);
}

/// 6 of the other 12 cards are Boss's Orders, so one is among the 7 it looks at.
#[test]
fn a_look_made_to_shuffle_takes_a_card_to_pay_with() {
    shuffled_in_by(POKEGEAR, &[BOSS; 6], ULTRA_BALL, &[], SOLROCK);
}

/// Meowth ex is Benched for its Ability's shuffle, or because the goal asks for it in play.
#[test]
fn an_ability_that_searches_takes_a_card_to_pay_with() {
    shuffled_in_by(MEOWTH_EX, &[BOSS], ULTRA_BALL, &[], SOLROCK);
    let board = board(
        &[&[RIOLU]],
        &[MEOWTH_EX, ULTRA_BALL],
        &[BOSS, SOLROCK, F, F, F, F],
    );
    let goal = Goal::And {
        parts: vec![
            super::described::in_play(MEOWTH_EX, Place::InPlay),
            in_hand(SOLROCK, 1),
        ],
    };
    has(board, goal, 1.0);
}

/// Riolu is Benched this turn, so only Salvatore evolves it, and only into the one Lucario in the deck. Poké
/// Pad shuffles Secret Box in and takes Makuhita to pay with, not that Lucario: Drakloak then sees 2 of 12
/// cards, and Salvatore or Secret Box, which finds it, is one of them in 7/22.
#[test]
fn a_card_the_goal_wants_stays_in_the_deck_and_another_pays() {
    let mut deck = vec![LUCARIO, MAKUHITA, SALVATORE];
    deck.resize(12, F);
    let board = Board {
        bottom: vec![SECRET_BOX],
        ..board(
            &[&[SOLROCK], &[DREEPY, DRAKLOAK]],
            &[RIOLU, POKE_PAD, FIGHTING],
            &deck,
        )
    };
    has(
        board,
        super::described::in_play(LUCARIO, Place::InPlay),
        7.0 / 22.0,
    );
}

/// The cost is a later step of the same play, the only Supporter of the turn: with a Pokémon found and
/// the turn's draw it discards 2 and draws 4 of the 8 cards left, not 2.
#[test]
fn a_later_step_of_the_same_play_is_paid_with_what_it_found() {
    has(
        board(
            &[&[RIOLU]],
            &[SEARCH_DISCARD_DRAW_SUPPORTER],
            &[BOSS, F, F, F, F, F, F, F, F],
        ),
        in_hand(BOSS, 1),
        4.0 / 8.0,
    );
}

/// The same with a cost of a kind: with the turn's draw, a Pokémon, the one found makes 2.
#[test]
fn a_later_step_that_takes_a_kind_is_paid_with_what_it_found() {
    let mut deck = vec![BOSS, MAKUHITA];
    deck.resize(9, FIGHTING);
    has(
        board(&[&[RIOLU]], &[SEARCH_DISCARD_POKEMON_SUPPORTER], &deck),
        in_hand(BOSS, 1),
        4.0 / 8.0,
    );
}

/// From the discard pile: Secret Box needs 3 cards. Lana's Aid and the turn's draw are 2; what it takes and
/// the turn's draw are 3.
#[test]
fn a_recovery_takes_cards_to_pay_with() {
    let board = Board {
        discard: vec![MAKUHITA, MAKUHITA],
        ..board(&[&[RIOLU]], &[LANA_S_AID, SECRET_BOX], &[AIR_BALLOON, F, F, F])
    };
    has(board, in_hand(AIR_BALLOON, 1), 1.0);
}
