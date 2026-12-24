//! An Ability used from the hand (#320): Talonflame ex puts itself onto the Bench with a Colorless Mega
//! Evolution Pokémon ex in play. The seam is the forward search's odds, against odds worked out by hand from
//! the card text and against the plain reference (`every_word.rs`), which reads no description.

use super::described::{in_play, used_from_the_hand};
use super::every_word::{Board, InPlayNow};
use super::inert::{SOLROCK, SWITCH};
use super::looking::has;
use super::*;
use crate::cards::dsl::*;
use crate::cards::testing::{DRAW_2_POKEMON, FILLER_STAGE_2 as F};
use crate::cards::{self, CardDef, CardEffect};
use crate::solver::Place;

const AUDINO: &str = "ASC-172"; // Mega Audino ex: Basic, Colorless, Retreat Cost 1, no Ability
const CYRANO: &str = "SSP-170"; // Supporter: up to 3 Pokémon ex from the deck
const NIGHT_STRETCHER: &str = "ASC-196"; // a Pokémon or a Basic Energy from the discard pile
const PRECIOUS_TROLLEY: &str = "SSP-185"; // any number of Basic Pokémon from the deck onto the Bench
const SCOOP_UP_CYCLONE: &str = "PRE-128"; // one of your Pokémon and all attached to it, to the hand
const SECRET_BOX: &str = "TWM-163"; // discard 3: an Item, a Tool, a Supporter and a Stadium from the deck
const AIR_BALLOON: &str = "ASC-181"; // Tool
const DUNSPARCE: &str = "PRE-79";
const DUDUNSPARCE: &str = "PRE-80"; // draw 3, then it is shuffled into the deck
const FLETCHLING: &str = "DLR-86";
const FLETCHINDER: &str = "DLR-87";

/// These in play, your hand (the turn's draw, a filler, joins it), and the deck with this many fillers.
fn board(stacks: &[&[&'static str]], hand: &[&'static str], deck: &[&'static str], fillers: usize) -> Board {
    let of = |stack: &&[&'static str]| InPlayNow {
        stack: stack.to_vec(),
        attached: Vec::new(),
    };
    Board {
        pokemon: stacks.iter().map(of).collect(),
        hand: hand.to_vec(),
        deck: [deck, &vec![F; fillers]].concat(),
        ..Board::default()
    }
}

fn there() -> Goal {
    in_play(TALONFLAME_EX, Place::InPlay)
}

#[test]
fn from_the_hand_it_goes_onto_the_bench_only_with_what_its_text_asks_for() {
    has(board(&[&[AUDINO]], &[TALONFLAME_EX], &[], 6), there(), 1.0);
    has(board(&[&[RIOLU]], &[TALONFLAME_EX], &[], 6), there(), 0.0);
    // Each copy has its own use.
    let mut two = in_play(TALONFLAME_EX, Place::Bench);
    let Goal::InPlay { at_least, .. } = &mut two else {
        unreachable!("in play")
    };
    *at_least = 2;
    has(board(&[&[AUDINO]], &[TALONFLAME_EX; 2], &[], 6), two, 1.0);
}

#[test]
fn the_card_is_drawn_searched_for_or_taken_back_first() {
    // 2 of 8 cards are drawn.
    let draws: &[&[&str]] = &[&[AUDINO], &[DRAW_2_POKEMON]];
    has(board(draws, &[], &[TALONFLAME_EX], 7), there(), 2.0 / 8.0);
    has(board(&[&[AUDINO]], &[CYRANO], &[TALONFLAME_EX], 6), there(), 1.0);
    let discarded = Board {
        discard: vec![TALONFLAME_EX],
        ..board(&[&[AUDINO]], &[NIGHT_STRETCHER], &[], 6)
    };
    has(discarded, there(), 1.0);
}

#[test]
fn a_play_this_turn_makes_its_condition_true() {
    has(board(&[&[RIOLU]], &[TALONFLAME_EX, AUDINO], &[], 6), there(), 1.0);
    let trolley = [TALONFLAME_EX, PRECIOUS_TROLLEY];
    has(board(&[&[RIOLU]], &trolley, &[AUDINO], 6), there(), 1.0);
    // Both are found by one search, or drawn: 1 of the 28 pairs of 8 cards.
    let both = [TALONFLAME_EX, AUDINO];
    has(board(&[&[RIOLU]], &[CYRANO], &both, 6), there(), 1.0);
    has(
        board(&[&[RIOLU], &[DRAW_2_POKEMON]], &[], &both, 6),
        there(),
        1.0 / 28.0,
    );
    // Only the one it asks for is missing.
    let draws: &[&[&str]] = &[&[RIOLU], &[DRAW_2_POKEMON]];
    has(board(draws, &[TALONFLAME_EX], &[AUDINO], 7), there(), 2.0 / 8.0);
}

#[test]
fn a_full_bench_waits_for_a_play_that_makes_room() {
    let bench = |last: &'static [&'static str]| -> Vec<&'static [&'static str]> {
        vec![&[AUDINO], &[RIOLU], &[RIOLU], &[RIOLU], &[RIOLU], last]
    };
    let hand = [TALONFLAME_EX];
    has(board(&bench(&[RIOLU]), &hand, &[], 6), there(), 0.0);
    has(
        board(&bench(&[DUNSPARCE, DUDUNSPARCE]), &hand, &[], 6),
        there(),
        1.0,
    );
}

#[test]
fn it_is_what_a_later_play_needs() {
    // Switched in.
    let active = in_play(TALONFLAME_EX, Place::Active);
    has(board(&[&[AUDINO]], &[TALONFLAME_EX, SWITCH], &[], 6), active, 1.0);
    // The only Pokémon in play can't be taken to the hand: the game would be lost.
    let taken = |hand: &[&'static str]| board(&[&[AUDINO]], hand, &[], 6);
    has(taken(&[TALONFLAME_EX, SCOOP_UP_CYCLONE]), in_hand(AUDINO, 1), 1.0);
    has(taken(&[SCOOP_UP_CYCLONE]), in_hand(AUDINO, 1), 0.0);
}

#[test]
fn it_still_evolves_as_the_game_says() {
    let evolves: &[&[&str]] = &[&[RIOLU], &[FLETCHLING, FLETCHINDER]];
    has(board(evolves, &[TALONFLAME_EX], &[], 6), there(), 1.0);
}

/// Secret Box needs 3 other cards, and there are 2: Talonflame ex and the turn's draw. Used from the hand, an
/// Ability leaves its card there, so one that draws 1 is enough; one that Benches its card has to draw 2.
#[test]
fn what_it_leaves_in_the_hand_pays_a_cost() {
    let odds = |does: Script, expected: f64| {
        let def = used_from_the_hand(provided(in_play_any()).then(does));
        cards::with_instead(def, || {
            let hand = [TALONFLAME_EX, SECRET_BOX];
            has(
                board(&[&[AUDINO]], &hand, &[AIR_BALLOON], 9),
                in_hand(AIR_BALLOON, 1),
                expected,
            );
        });
    };
    odds(draw(1).into(), 1.0);
    odds(put_this_pokemon_onto_your_bench().then(draw(2)), 1.0);
    // 1 of 10 cards drawn, and too few to pay.
    odds(put_this_pokemon_onto_your_bench().then(draw(1)), 1.0 / 10.0);
}

fn in_play_any() -> crate::engine::Condition {
    crate::cards::dsl::in_play(pokemon())
}

/// The Mega Evolution Pokémon ex is among 7 cards, 2 of them drawn, so its own way holds that often. Put on
/// top of the deck, a search that Benches an Evolution Pokémon from there always gets it into play. No card
/// file Benches one from the deck: the Unclassified Item's stands in.
#[test]
fn from_the_deck_when_its_own_way_may_not_hold() {
    let mut def: CardDef = cards::of(UNCLASSIFIED_ITEM).unwrap().clone();
    let benches = search(Deck, evolution_pokemon().of_type(Colorless), up_to(1), Bench);
    def.effect = CardEffect::Item(benches.then(shuffle_deck()));
    cards::with_instead(Box::leak(Box::new(def)), || {
        let with = |stadium| Board {
            stadium,
            ..board(
                &[&[SOLROCK], &[DRAW_2_POKEMON]],
                &[TALONFLAME_EX, UNCLASSIFIED_ITEM],
                &[AUDINO],
                6,
            )
        };
        has(with(None), there(), 2.0 / 7.0);
        has(with(Some(ACADEMY_AT_NIGHT)), there(), 1.0);
    });
}
