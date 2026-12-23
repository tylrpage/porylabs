//! Looks at the top cards of the deck that attach the Energy they find (`look_at_top` onto Pokémon,
//! #284), on small boards: what they find, which Pokémon gets it, and what a play before or after makes
//! of the deck. The seam is the forward search's odds, against odds worked out by hand from the card
//! text and against the plain reference (`every_word.rs`), which reads no description.

use super::described::searched;
use super::every_word::{Board, InPlayNow};
use super::inert::SOLROCK;
use super::looking::has;
use super::*;
use crate::cards::testing::{DRAW_2_POKEMON, FILLER_STAGE_2 as F};
use crate::solver::describe::Word;

const METANG: &[&str] = &["CRI-59", "TEF-114"]; // the top 4: any Metal in any way, the others on the bottom
const RAYQUAZA_EX: &str = "DLR-84"; // Benched from the hand, the top 4: 1 to itself, the others on the bottom
const KOMMO_O: &[&str] = &["30C-110", "30C-111", "DLR-75"]; // the top 6: any to Dragon Pokémon, shuffled in
const SPOINK: &str = "MEG-62";
const GRUMPIG: &str = "MEG-63"; // evolved from the hand, the top 4: any in any way, shuffled in
const WAITRESS: &str = "ASC-215"; // Supporter, the top 6: 1 to 1 Pokémon, shuffled in
const DRAKLOAK: &[&str] = &["ASC-158", "ASC-159"]; // the top 2: 1 to the hand, the other on the bottom
const ENERGY_SWITCH: &str = "MEG-115";
const BOSS: &str = "ASC-183";
const FIRE: &str = "MEE-2";
const LIGHTNING: &str = "MEE-4";
const METAL: &str = "MEE-8";

fn board(pokemon: &[&[&'static str]], hand: &[&'static str], deck: &[&'static str]) -> Board {
    let of = |stack: &&[&'static str]| InPlayNow {
        stack: stack.to_vec(),
        attached: Vec::new(),
    };
    Board {
        pokemon: pokemon.iter().map(of).collect(),
        hand: hand.to_vec(),
        deck: deck.to_vec(),
        ..Board::default()
    }
}

fn energy(pokemon: Option<&str>, types: &[&str], at_least: u32) -> Goal {
    Goal::EnergyAttached {
        pokemon: pokemon.map(name),
        energy: types.iter().map(|t| t.to_string()).collect(),
        at_least,
    }
}

fn both(a: Goal, b: Goal) -> Goal {
    Goal::And { parts: vec![a, b] }
}

/// 1 Energy among 8 cards.
fn one_in_8(print: &'static str) -> [&'static str; 8] {
    [print, F, F, F, F, F, F, F]
}

#[test]
fn a_look_attaches_what_is_among_the_cards_it_sees() {
    let one = |pokemon: &str| energy(Some(pokemon), &[], 1);
    has(board(&[METANG], &[], &one_in_8(METAL)), one("TEF-114"), 4.0 / 8.0);
    // Not a Metal Energy.
    has(board(&[METANG], &[], &one_in_8(FIRE)), one("TEF-114"), 0.0);
    has(board(&[KOMMO_O], &[], &one_in_8(FIRE)), one("DLR-75"), 6.0 / 8.0);
    let waitress = board(&[&[RIOLU], &[MAKUHITA]], &[WAITRESS], &one_in_8(FIRE));
    has(waitress, one(MAKUHITA), 6.0 / 8.0);
    let grumpig = board(&[&[SPOINK]], &[GRUMPIG], &one_in_8(FIRE));
    has(grumpig, one(GRUMPIG), 4.0 / 8.0);
    let rayquaza = board(&[&[RIOLU]], &[RAYQUAZA_EX], &one_in_8(FIRE));
    has(rayquaza, one(RAYQUAZA_EX), 4.0 / 8.0);
}

/// With one in hand for the turn's attachment. All 3 are among 4 of 6 cards in 3 of 15 ways, 2 of them in
/// 9. Mega Rayquaza ex takes 1 however many it sees: none only with the 3 others, never among 4.
#[test]
fn any_number_takes_every_one_it_sees_and_one_takes_one() {
    let deck = [METAL, METAL, METAL, F, F, F];
    let metang = || board(&[METANG], &[METAL], &deck);
    has(metang(), energy(None, &["Metal"], 4), 3.0 / 15.0);
    has(metang(), energy(None, &["Metal"], 3), 12.0 / 15.0);
    let rayquaza = || board(&[&[RIOLU]], &[RAYQUAZA_EX, METAL], &deck);
    has(rayquaza(), energy(None, &["Metal"], 2), 1.0);
    has(rayquaza(), energy(None, &["Metal"], 3), 0.0);
}

/// To this Pokémon, or to Dragon Pokémon: Energy Switch takes it on to another.
#[test]
fn only_the_pokemon_the_text_says_get_it() {
    let on_riolu = || energy(Some(RIOLU), &["Fire"], 1);
    for (pokemon, hand, sees) in [
        (&[&[RIOLU][..]][..], &[RAYQUAZA_EX][..], 4.0),
        (&[&[RIOLU], KOMMO_O], &[], 6.0),
    ] {
        has(board(pokemon, hand, &one_in_8(FIRE)), on_riolu(), 0.0);
        let hand = [hand, &[ENERGY_SWITCH]].concat();
        has(board(pokemon, &hand, &one_in_8(FIRE)), on_riolu(), sees / 8.0);
    }
}

/// Any number in any way: 1 on each of two Pokémon, both among 4 of 8 cards.
#[test]
fn the_cards_are_shared_as_the_goal_asks() {
    let deck = [METAL, METAL, F, F, F, F, F, F];
    let each = both(
        energy(Some(RIOLU), &["Metal"], 1),
        energy(Some("TEF-114"), &["Metal"], 1),
    );
    has(board(&[&[RIOLU], METANG], &[], &deck), each, 15.0 / 70.0);
}

/// Poké Pad takes Solrock out of the deck: the look after it sees 4 of 7.
#[test]
fn a_search_before_the_look_thins_the_deck() {
    let deck = [METAL, SOLROCK, F, F, F, F, F, F];
    let goal = both(in_hand(SOLROCK, 1), energy(None, &["Metal"], 1));
    has(board(&[METANG], &[POKE_PAD], &deck), goal, 4.0 / 7.0);
}

/// Each look on the way puts what it saw under the cards the next one sees. Recon Directive takes the
/// Energy to the hand.
#[test]
fn two_looks_see_different_cards() {
    let one = || energy(None, &["Metal"], 1);
    has(board(&[METANG, METANG], &[], &one_in_8(METAL)), one(), 1.0);
    has(
        board(&[METANG, DRAKLOAK], &[], &one_in_8(METAL)),
        one(),
        6.0 / 8.0,
    );
}

/// Waitress shuffles the others in, so she comes after Metal Maker: the 4 cards it didn't see are among
/// the 6 she sees. She first would be 6/8 + 2/8 × 4/8.
#[test]
fn the_look_that_shuffles_comes_after_the_one_that_puts_cards_on_the_bottom() {
    has(
        board(&[METANG], &[WAITRESS], &one_in_8(METAL)),
        energy(None, &["Metal"], 1),
        1.0,
    );
}

/// Boss's Orders goes to the bottom when Metal Maker sees it (4 of 7), and Poké Pad's shuffle and the 2
/// draws find it among 7. Else it is one of the 3 on top. The look attaches nothing.
#[test]
fn a_look_that_only_puts_cards_on_the_bottom_helps_a_draw() {
    has(
        board(
            &[METANG, &[DRAW_2_POKEMON]],
            &[POKE_PAD],
            &[BOSS, F, F, F, F, F, F],
        ),
        in_hand(BOSS, 1),
        3.0 / 7.0 * 2.0 / 3.0 + 4.0 / 7.0 * 2.0 / 7.0,
    );
}

/// The turn's attachment is the Fire in hand. The 2 cards drawn must be Waitress and no Energy (4 of the
/// 15 pairs): then she sees all 4 cards left.
#[test]
fn a_supporter_drawn_after_the_turns_attachment_still_finds_energy() {
    has(
        board(&[&[DRAW_2_POKEMON]], &[FIRE], &[WAITRESS, FIRE, F, F, F, F]),
        energy(None, &["Fire"], 2),
        4.0 / 15.0,
    );
}

/// Fire and Lightning in total: Mega Rayquaza ex's own look is one, the turn's attachment another. With
/// a Metal Energy seen too, the one of a type that counts is taken.
#[test]
fn a_look_takes_the_energy_of_a_type_that_counts() {
    let deck = [LIGHTNING, METAL, F, F, F, F, F, F];
    has(
        board(&[&[RIOLU]], &[RAYQUAZA_EX, FIRE], &deck),
        energy(None, &["Fire", "Lightning"], 2),
        4.0 / 8.0,
    );
}

/// A look that attaches is a word of its own to the checks: hidden, its boards are lower.
#[test]
fn hiding_the_look_lowers_the_odds() {
    use crate::cards::dsl::*;
    let word = Word::of(&look_at_top(
        4,
        basic_energy(),
        up_to(1),
        this_pokemon(),
        OnTheBottom,
    ));
    let to_hand = Word::of(&look_at_top(4, basic_energy(), up_to(1), Hand, OnTheBottom));
    let s = board(&[METANG], &[], &one_in_8(METAL)).build();
    let goal = self::energy(None, &["Metal"], 1);
    assert_eq!(searched(&s, &goal, Some(word)).odds, 0.0);
    assert_eq!(searched(&s, &goal, Some(to_hand)).odds, 0.5);
}
