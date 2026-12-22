//! What a play needs, read from its description whoever gives it, a card or the rulebook (#267):
//! lines where a play only works once another play has met its condition or its cost, and
//! Pokémon that can't evolve this turn. The seam is the forward search's odds, against odds
//! worked out by hand from the card text and the rules.

use super::can_attack::{active, attach};
use super::described::{in_play, searched};
use super::inert::{SOLROCK, contents, play_first};
use super::*;
use crate::engine::Condition;
use crate::solver::Place;
use crate::solver::describe::Word;

const ABRA: &str = "MEG-54"; // Basic, Retreat Cost 1
const PECHARUNT_EX: &str = "SFA-39"; // switches in a Benched Darkness Pokémon, not a Pecharunt ex
const SABLEYE: &str = "TEF-107"; // Basic, Darkness, Retreat Cost 1
const HILDA: &str = "WHT-84"; // Supporter: an Evolution Pokémon and an Energy from the deck
const NIGHT_STRETCHER: &str = "ASC-196"; // Item: a Pokémon or Basic Energy from the discard pile
const WATER_3: &str = "SSP-48"; // Black Kyurem ex: Basic, Water, Retreat Cost 3 or more
const WATER_1: &str = "TWM-56"; // Froakie: Basic, Water, Retreat Cost 1
const MEGA_KANGASKHAN_EX: &str = "MEG-104"; // Run Errand: while Active, draw 2
const AIR_BALLOON: &str = "ASC-181"; // Tool: Retreat Cost 2 less
const TOOL_SCRAPPER: &str = "ASC-212"; // Item: discards up to 2 Tools in play
const SURFING_BEACH: &str = "MEG-129"; // switches your Active Water Pokémon with a Benched one

/// Your turn 2 going second: `pokemon` in play since last turn, the first Active; `hand` in
/// hand with what is in `drawn`, this turn's draw last; Hariyama fills the deck and the opening hand.
fn board(pokemon: &[&'static str], hand: &[&'static str], drawn: [&'static str; 2]) -> Session<'static> {
    let mut opening = pokemon.to_vec();
    opening.extend(hand);
    opening.resize(7, HARIYAMA);
    let mut list: Vec<(&str, u32)> = Vec::new();
    super::can_attack::add(&mut list, &opening);
    super::can_attack::add(&mut list, &drawn);
    super::can_attack::add(&mut list, &[HARIYAMA; 12]);
    let bench = pokemon.len() - 1;
    let mut s = your_turn_1_going_second(contents(&list), &opening, bench, &[HARIYAMA; 6], drawn[0]);
    next_turn(&mut s, drawn[1]);
    s
}

/// Riolu Active (Retreat Cost 2), no Energy; Pecharunt ex and Makuhita Benched; Sableye and one
/// Energy in hand. Subjugating Chains can only bring in a Darkness Pokémon that isn't a Pecharunt
/// ex, so Sableye is Benched first, comes in, and retreats for the Energy.
#[test]
fn a_switch_wants_a_pokemon_it_can_bring_in() {
    let s = board(
        &[RIOLU, PECHARUNT_EX, MAKUHITA],
        &[SABLEYE, FIGHTING],
        [HARIYAMA, HARIYAMA],
    );
    let odds = searched(&s, &in_play(MAKUHITA, Place::Active), None);
    assert_eq!(odds.odds, 1.0);
    // Its "If you do" not known, the Ability isn't supported.
    let switched = Word::of_condition(Condition::Switched);
    let hidden = searched(&s, &in_play(MAKUHITA, Place::Active), Some(switched));
    assert_eq!(hidden.odds, 0.0);
    // With no Darkness Pokémon to bring in, 1 Energy doesn't pay for Riolu.
    let s = board(
        &[RIOLU, PECHARUNT_EX, MAKUHITA],
        &[ABRA, FIGHTING],
        [HARIYAMA, HARIYAMA],
    );
    let odds = searched(&s, &in_play(MAKUHITA, Place::Active), None);
    assert_eq!(odds.odds, 0.0);
}

/// Run Errand draws 2 only while Mega Kangaskhan ex is Active: Abra retreats to it for the Energy
/// in hand. Every card left is a Solrock.
#[test]
fn an_ability_of_the_active_wants_its_pokemon_active() {
    let deck = contents(&[
        (ABRA, 1),
        (MEGA_KANGASKHAN_EX, 1),
        (FIGHTING, 1),
        (HARIYAMA, 6),
        (SOLROCK, 11),
    ]);
    let hand = [
        ABRA,
        MEGA_KANGASKHAN_EX,
        FIGHTING,
        HARIYAMA,
        HARIYAMA,
        HARIYAMA,
        HARIYAMA,
    ];
    let mut s = your_turn_1_going_second(deck, &hand, 1, &[SOLROCK; 6], HARIYAMA);
    next_turn(&mut s, HARIYAMA);
    let goal = in_hand(SOLROCK, 1);
    assert_eq!(searched(&s, &goal, None).odds, 1.0);
    let active = Word::of_condition(Condition::ThisPokemonActive);
    assert_eq!(searched(&s, &goal, Some(active)).odds, 0.0);
}

/// The same with the Stadium in play: Surfing Beach takes a Water Active and a Water Benched
/// Pokémon.
#[test]
fn a_stadiums_use_wants_a_pokemon_it_can_bring_in() {
    let at = |second: &'static str| {
        let mut s = board(
            &[WATER_3, MAKUHITA],
            &[SURFING_BEACH, second, FIGHTING],
            [HARIYAMA, HARIYAMA],
        );
        play_first(&mut s, SURFING_BEACH);
        searched(&s, &in_play(MAKUHITA, Place::Active), None).odds
    };
    assert_eq!(at(WATER_1), 1.0);
    assert_eq!(at(ABRA), 0.0);
}

/// Ultra Ball and Hilda are the whole hand: Ultra Ball's cost is 2 other cards, so Hilda is
/// played first for two cards that are only discarded. Solrock can't be prized 7 times.
#[test]
fn a_cost_with_too_few_cards_in_hand_wants_any_cards() {
    let deck = contents(&[
        (RIOLU, 1),
        (MAKUHITA, 4),
        (ULTRA_BALL, 1),
        (HILDA, 1),
        (FIGHTING, 9),
        (SOLROCK, 7),
        (HARIYAMA, 7),
    ]);
    let hand = [RIOLU, MAKUHITA, MAKUHITA, MAKUHITA, MAKUHITA, ULTRA_BALL, HILDA];
    let mut s = your_turn_1_going_second(deck, &hand, 4, &[HARIYAMA; 6], FIGHTING);
    let riolu = active(&s);
    attach(&mut s, FIGHTING, riolu);
    next_turn(&mut s, FIGHTING);
    let riolu = active(&s);
    attach(&mut s, FIGHTING, riolu);
    let odds = searched(&s, &in_hand(SOLROCK, 1), None);
    assert_eq!(odds.odds, 1.0);
}

/// The only Fighting Energy is on Abra, the Active: retreating discards it, and Night Stretcher
/// takes it back.
#[test]
fn a_retreats_cost_puts_an_energy_where_a_card_can_take_it() {
    let mut s = board(&[ABRA, RIOLU], &[NIGHT_STRETCHER], [FIGHTING, HARIYAMA]);
    let goal = in_hand(FIGHTING, 1);
    // Still in the hand of the board's own draw: attach it, this turn's attachment.
    let abra = active(&s);
    attach(&mut s, FIGHTING, abra);
    assert_eq!(searched(&s, &goal, None).odds, 1.0);
}

/// Abra (Retreat Cost 1) is Active with no Energy and a Tool that changes nothing here, so Air
/// Balloon has no room on it. Tool Scrapper makes some, and Abra retreats for nothing.
#[test]
fn a_tool_with_no_room_wants_another_discarded() {
    let at = |scrapper: &'static str| {
        let s = board(
            &[ABRA, RIOLU],
            &[AIR_BALLOON, GUARD_TOOL, scrapper],
            [HARIYAMA, HARIYAMA],
        );
        let s = with_on_active(&s, 0, &[GUARD_TOOL]);
        searched(&s, &in_play(RIOLU, Place::Active), None).odds
    };
    assert_eq!(at(TOOL_SCRAPPER), 1.0);
    assert_eq!(at(HARIYAMA), 0.0);
}

/// Hariyama in play, one in hand: certain with a Makuhita in play since last turn, and 0 at once
/// with one Benched this turn, though the deck could still be drawn from: the engine says it
/// can't evolve.
#[test]
fn a_pokemon_the_engine_wont_let_evolve_is_a_final_0() {
    let goal = in_play(HARIYAMA, Place::InPlay);
    let since = board(&[RIOLU, MAKUHITA], &[HILDA], [ABRA, ABRA]);
    assert_eq!(searched(&since, &goal, None).odds, 1.0);
    let now = board(&[RIOLU, ABRA], &[HILDA, MAKUHITA], [ABRA, ABRA]);
    let odds = searched(&now, &goal, None);
    assert_eq!((odds.odds, odds.whole), (0.0, true));
    assert!(odds.work.positions < 5, "{}", odds.work.positions);
}
