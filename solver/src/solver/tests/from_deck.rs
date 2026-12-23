//! Attaching Energy an effect finds in the deck (`attach` from the deck, #280): which card to
//! attach and which to keep for the turn's own attachment, on small boards. The seam is the forward
//! search's odds, against odds worked out by hand from the card text and against the plain
//! reference (`every_word.rs`), which reads no description.

use super::can_attack::can_attack;
use super::described::{in_play, searched};
use super::every_word::{Board, InPlayNow};
use super::looking::has;
use super::*;
use crate::cards::testing::{DRAW_2_POKEMON, FILLER_STAGE_2 as F};
use crate::solver::Place;
use crate::solver::describe::Word;

const CRISPIN: &str = "PRE-105"; // up to 2 of different types: 1 to the hand, the other attached
const JANINE: &str = "PRE-112"; // 1 Darkness to each of up to 2 Darkness Pokémon
const METAGROSS: &[&str] = &["DRI-143", "DRI-144", "DRI-145"]; // X-Boot: a Psychic, a Metal or 1 of each
const METAGROSS_EX: &str = "DRI-145"; // Metal
const MORGREM: &[&str] = &["DRI-134", "DRI-135"];
const GRIMMSNARL_EX: &str = "DRI-136"; // Punk Up: up to 5 Darkness; Shadow Bullet {D}{D}
const MORPEKO: &str = "DRI-137"; // Marnie's Morpeko
const SABLEYE: &str = "TEF-107"; // Darkness
const CHIEN_PAO: &str = "POR-54"; // Darkness
const ENERGY_SWITCH: &str = "MEG-115";
const DRAGAPULT_EX: &str = "ASC-160"; // Phantom Dive {R}{P}
const DRAGAPULT: &[&str] = &["ASC-158", "ASC-159", DRAGAPULT_EX];
const ENRICHING_ENERGY: &str = "SSP-191"; // attached from the hand: draw 4
const PHILIPPE: &str = "CRI-79"; // up to 2 Metal from the discard pile to 1 Metal Pokémon
const DURALUDON: &str = "PFL-74"; // Metal
const DUNSPARCE: &str = "JTG-120";
const ABRA: &str = "MEG-54"; // Psychic
const FIRE: &str = "MEE-2";
const WATER: &str = "MEE-3";
const PSYCHIC: &str = "MEE-5";
const DARKNESS: &str = "MEE-7";
const METAL: &str = "MEE-8";

/// The Pokémon in play, the Active first, with no Energy.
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

fn energy_on(pokemon: &str, energy: Option<&str>, at_least: u32) -> Goal {
    Goal::EnergyAttached {
        pokemon: Some(name(pokemon)),
        energy: energy.map(Into::into).into_iter().collect(),
        at_least,
    }
}

fn both(a: Goal, b: Goal) -> Goal {
    Goal::And { parts: vec![a, b] }
}

/// Crispin attaches one and the turn's attachment is the other. A second Energy of the same type
/// isn't found with the first, and the only one found goes to the hand.
#[test]
fn one_is_attached_and_the_other_is_the_turns_attachment() {
    let phantom_dive = || can_attack(DRAGAPULT_EX, "Phantom Dive");
    let two = || energy_on(DRAGAPULT_EX, None, 2);
    for goal in [phantom_dive, two] {
        has(
            board(&[DRAGAPULT], &[CRISPIN], &[FIRE, PSYCHIC, F, F]),
            goal(),
            1.0,
        );
        has(board(&[DRAGAPULT], &[CRISPIN], &[FIRE, FIRE, F, F]), goal(), 0.0);
        // The Psychic in hand and the Fire found are 2 for one attachment.
        has(
            board(&[DRAGAPULT], &[CRISPIN, PSYCHIC], &[FIRE, F, F]),
            goal(),
            0.0,
        );
    }
}

/// An Energy the attack can't use is found all the same: it goes to the hand, so the other is attached.
#[test]
fn an_energy_no_goal_needs_goes_to_the_hand_so_that_the_other_is_attached() {
    for goal in [
        can_attack(DRAGAPULT_EX, "Phantom Dive"),
        both(
            energy_on(DRAGAPULT_EX, Some("Fire"), 1),
            energy_on(DRAGAPULT_EX, Some("Psychic"), 1),
        ),
    ] {
        let deck = [FIRE, WATER, F, F];
        has(board(&[DRAGAPULT], &[CRISPIN, PSYCHIC], &deck), goal, 1.0);
    }
}

/// The goal says which one stays in the hand, and which goes to which Pokémon.
#[test]
fn the_goal_says_which_to_keep() {
    let pokemon: &[&[&str]] = &[DRAGAPULT, &[DUNSPARCE]];
    let deck = [FIRE, PSYCHIC, F, F];
    for (kept, attached) in [(FIRE, "Psychic"), (PSYCHIC, "Fire")] {
        let goal = both(in_hand(kept, 1), energy_on(DRAGAPULT_EX, Some(attached), 1));
        has(board(pokemon, &[CRISPIN], &deck), goal, 1.0);
        let goal = both(
            energy_on(DUNSPARCE, Some(attached), 1),
            energy_on(DRAGAPULT_EX, None, 1),
        );
        has(board(pokemon, &[CRISPIN], &deck), goal, 1.0);
    }
    has(
        board(pokemon, &[CRISPIN], &deck),
        both(in_hand(FIRE, 1), in_hand(PSYCHIC, 1)),
        0.0,
    );
}

/// 2 of 5 cards are drawn and Crispin must be one. With just the Fire and the Psychic in the deck, the
/// other must be neither: 2 of the 10 pairs. With a Water too, whatever comes with Crispin will do.
#[test]
fn a_third_type_left_in_the_deck_helps() {
    let pokemon: &[&[&str]] = &[&[DRAW_2_POKEMON], DRAGAPULT];
    let on_it = || energy_on(DRAGAPULT_EX, None, 2);
    has(board(pokemon, &[], &[CRISPIN, FIRE, PSYCHIC, F, F]), on_it(), 0.2);
    has(
        board(pokemon, &[], &[CRISPIN, FIRE, PSYCHIC, WATER, F]),
        on_it(),
        0.4,
    );
}

/// One for each Pokémon chosen: the second of one Pokémon comes from the hand, or from another
/// Darkness Pokémon by Energy Switch.
#[test]
fn one_for_each_of_the_pokemon_chosen() {
    let deck = [DARKNESS, DARKNESS, F, F];
    let one: &[&[&str]] = &[&[CHIEN_PAO], &[DUNSPARCE]];
    let two: &[&[&str]] = &[&[CHIEN_PAO], &[SABLEYE]];
    let on_it = || energy_on(CHIEN_PAO, None, 2);
    has(board(one, &[JANINE, DARKNESS], &deck), on_it(), 1.0);
    has(board(one, &[JANINE, ENERGY_SWITCH], &deck), on_it(), 0.0);
    has(board(two, &[JANINE, ENERGY_SWITCH], &deck), on_it(), 1.0);
    let each = || both(energy_on(CHIEN_PAO, None, 1), energy_on(SABLEYE, None, 1));
    has(board(two, &[JANINE], &deck), each(), 1.0);
    has(board(two, &[JANINE], &[DARKNESS, F, F]), each(), 0.0);
}

/// 1 of each, to one Pokémon or to two.
#[test]
fn one_of_each_type_in_any_way() {
    let pokemon: &[&[&str]] = &[&[ABRA], METAGROSS];
    let on = |p, energy, n| energy_on(p, energy, n);
    let deck = [PSYCHIC, METAL, F, F];
    has(board(pokemon, &[], &deck), on(ABRA, None, 2), 1.0);
    has(board(pokemon, &[], &deck), on(METAGROSS_EX, None, 2), 1.0);
    for (abra, metagross) in [("Psychic", "Metal"), ("Metal", "Psychic")] {
        let goal = both(on(ABRA, Some(abra), 1), on(METAGROSS_EX, Some(metagross), 1));
        has(board(pokemon, &[], &deck), goal, 1.0);
    }
    // Never 2 of one type; the hand's attachment is the second.
    let metals = [METAL, METAL, F, F];
    let two = || on(METAGROSS_EX, Some("Metal"), 2);
    has(board(pokemon, &[], &metals), two(), 0.0);
    has(board(pokemon, &[METAL], &metals), two(), 1.0);
}

/// Up to 5, shared between two of Marnie's Pokémon as the goal asks.
#[test]
fn up_to_5_shared_in_any_way() {
    let pokemon: &[&[&str]] = &[MORGREM, &[MORPEKO], &[SABLEYE]];
    let deck = |n| [vec![DARKNESS; n], vec![F, F]].concat();
    let bullet = || can_attack(GRIMMSNARL_EX, "Shadow Bullet");
    has(board(pokemon, &[GRIMMSNARL_EX], &deck(2)), bullet(), 1.0);
    has(board(pokemon, &[GRIMMSNARL_EX], &deck(1)), bullet(), 0.0);
    has(
        board(pokemon, &[GRIMMSNARL_EX, DARKNESS], &deck(1)),
        bullet(),
        1.0,
    );
    let shared = || both(bullet(), energy_on(MORPEKO, None, 3));
    has(board(pokemon, &[GRIMMSNARL_EX], &deck(5)), shared(), 1.0);
    has(board(pokemon, &[GRIMMSNARL_EX], &deck(4)), shared(), 0.0);
    // Sableye isn't one of Marnie's.
    has(
        board(pokemon, &[GRIMMSNARL_EX], &deck(5)),
        energy_on(SABLEYE, None, 1),
        0.0,
    );
}

/// Riolu Active (Retreat Cost 2), Makuhita on the Bench, Enriching Energy and a Fighting Energy in hand:
/// Enriching Energy draws 4 of the 11 cards for Crispin, which needs both of the deck's Energy left there
/// to attach one: C(8,3) of the C(11,4) draws.
#[test]
fn a_supporter_drawn_attaches_from_what_the_draw_left() {
    let pokemon: &[&[&str]] = &[&[RIOLU], &[MAKUHITA]];
    let deck = [&[CRISPIN, FIRE, PSYCHIC][..], &[F; 8]].concat();
    has(
        board(pokemon, &[ENRICHING_ENERGY, FIGHTING], &deck),
        in_play(MAKUHITA, Place::Active),
        56.0 / 330.0,
    );
}

/// The same with an Ability: Enriching Energy on Marnie's Morgrem draws Marnie's Grimmsnarl ex, and Punk Up
/// needs both Darkness Energy left in the deck to make it 3.
#[test]
fn a_pokemon_drawn_attaches_from_what_the_draw_left() {
    let deck = [&[GRIMMSNARL_EX, DARKNESS, DARKNESS][..], &[F; 8]].concat();
    has(
        board(&[MORGREM], &[ENRICHING_ENERGY], &deck),
        energy_on(GRIMMSNARL_EX, None, 3),
        56.0 / 330.0,
    );
}

/// The same from the discard pile, where nothing drawn is missed: Philippe is 1 of the 11, and pays
/// Duraludon's Retreat Cost of 2 only by attaching both Metal Energy.
#[test]
fn a_supporter_drawn_attaches_both_from_the_discard_pile() {
    let deck = [&[PHILIPPE][..], &[F; 10]].concat();
    let board = Board {
        discard: vec![METAL, METAL],
        ..board(&[&[DURALUDON], &[MAKUHITA]], &[ENRICHING_ENERGY], &deck)
    };
    has(
        board,
        both(in_play(MAKUHITA, Place::Active), energy_on(MAKUHITA, None, 1)),
        4.0 / 11.0,
    );
}

/// With the word's description hidden, nothing says the Energy comes: certain, then never.
#[test]
fn without_its_description_the_energy_is_never_attached() {
    use crate::cards::dsl;
    let deck = [FIRE, PSYCHIC, DARKNESS, DARKNESS];
    let from_deck = dsl::attach(
        dsl::Deck,
        dsl::energy(),
        dsl::up_to(2),
        dsl::all_on_1(dsl::pokemon_in_play(dsl::Yours)),
    );
    let attach = Word::of(&from_deck);
    let to_active = Word::of_condition(&dsl::attached_to_your_active());
    let dive = can_attack(DRAGAPULT_EX, "Phantom Dive");
    let on_it = energy_on(CHIEN_PAO, None, 1);
    for (board, goal, word) in [
        (board(&[DRAGAPULT], &[CRISPIN], &deck), dive, attach),
        (board(&[&[CHIEN_PAO]], &[JANINE], &deck), on_it.clone(), attach),
        (board(&[&[CHIEN_PAO]], &[JANINE], &deck), on_it, to_active),
    ] {
        let s = board.build();
        assert_eq!(searched(&s, &goal, None).odds, 1.0);
        assert_eq!(searched(&s, &goal, Some(word)).odds, 0.0);
    }
}

/// Energy moved from another Pokémon isn't attached to an effect that asks for that
/// (https://compendium.pokegym.net/ruling/1653/): no text may ask it of a move.
#[test]
#[should_panic(expected = "moving Energy isn't attaching it")]
fn a_move_between_pokemon_is_never_asked_whether_it_attached() {
    use crate::cards::dsl::*;
    let moved = attach(
        AnotherPokemon,
        energy(),
        exactly(1),
        all_on_1(pokemon_in_play(Yours)),
    );
    let _ = moved.then(when(attached_to_your_active(), draw(1)));
}

/// One each is chosen before the search, so none of what is found can go into the hand first.
#[test]
#[should_panic(expected = "not one each")]
fn one_each_puts_none_into_the_hand() {
    use crate::cards::dsl::*;
    let each = one_on_each(pokemon_in_play(Yours));
    let _ = attach(Deck, energy(), up_to(2), each).first_into_your_hand(1);
}
