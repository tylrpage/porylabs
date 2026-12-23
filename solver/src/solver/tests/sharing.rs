//! Attaching several Energy cards by an effect (`attach`, #279): all to one Pokémon, one to each, or
//! in any way, on small boards where the best share isn't the obvious one. The seam is the forward
//! search's odds, against odds worked out by hand from the card text and against the plain reference
//! (`every_word.rs`), which reads no description.

use super::can_attack::can_attack;
use super::every_word::{Board, InPlayNow};
use super::inert::SWITCH;
use super::looking::has;
use super::*;
use crate::cards::testing::{DRAW_2_POKEMON, FILLER_STAGE_2 as F};

const GLASS_TRUMPET: &str = "ASC-189"; // with a Tera in play: 1 to each of up to 2 Benched Colorless
const REBOOT_POD: &str = "TEF-158"; // 1 to each Future Pokémon
const PHILIPPE: &str = "CRI-79"; // up to 2 Metal to 1 Metal Pokémon
const ROSA: &str = "POR-84"; // with more Prize cards than the opponent: up to 2 to 1 Stage 2
const ARCHALUDON_EX: &str = "SSP-130"; // when it evolves: up to 2 Metal to your Metal Pokémon in any way
const DURALUDON: &str = "PFL-74";
const DRAGAPULT_EX: &str = "ASC-160"; // Stage 2, Tera; Phantom Dive {R}{P}
const DUNSPARCE: &str = "JTG-120"; // Colorless; Ram {C}{C}
const HOOTHOOT: &str = "SCR-114"; // Colorless
const IRON_HANDS: &str = "TEF-61"; // Future
const MIRAIDON_FUTURE: &str = "TEF-122"; // Miraidon ex, Future; Repulsion Bolt {L}{P}
const MIRAIDON_TERA: &str = "ASC-73"; // Miraidon ex, not Future
const ENERGY_SWITCH: &str = "MEG-115";
const WONDROUS_PATCH: &str = "PFL-94"; // a Psychic Energy from the discard pile to a Benched Psychic
const ABRA: &str = "MEG-54"; // Psychic
const BOSS: &str = "ASC-183";
const FIRE: &str = "MEE-2";
const LIGHTNING: &str = "MEE-4";
const PSYCHIC: &str = "MEE-5";
const METAL: &str = "MEE-8";

const DRAGAPULT: &[&str] = &["ASC-158", "ASC-159", DRAGAPULT_EX];

/// The Pokémon in play, the Active first, each with the Energy attached to it.
fn board(
    pokemon: &[(&[&'static str], &[&'static str])],
    hand: &[&'static str],
    discard: &[&'static str],
    deck: &[&'static str],
) -> Board {
    let of = |(stack, attached): &(&[&'static str], &[&'static str])| InPlayNow {
        stack: stack.to_vec(),
        attached: attached.to_vec(),
    };
    Board {
        pokemon: pokemon.iter().map(of).collect(),
        hand: hand.to_vec(),
        discard: discard.to_vec(),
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

/// One each: the second Dunsparce holds an Energy only for Energy Switch to move across.
#[test]
fn one_each_onto_a_pokemon_that_only_passes_its_energy_on() {
    let hand = [GLASS_TRUMPET, ENERGY_SWITCH, SWITCH];
    let pile = [FIRE, FIRE];
    let one: &[(&[&str], &[&str])] = &[(DRAGAPULT, &[]), (&[DUNSPARCE], &[])];
    let two: &[(&[&str], &[&str])] = &[(DRAGAPULT, &[]), (&[DUNSPARCE], &[]), (&[DUNSPARCE], &[])];
    let ram = || can_attack(DUNSPARCE, "Ram");
    let on_it = || energy_on(DUNSPARCE, None, 2);
    for goal in [ram, on_it] {
        has(board(two, &hand, &pile, &[F, F]), goal(), 1.0);
        has(board(one, &hand, &pile, &[F, F]), goal(), 0.0);
        // The second one from the hand, benched first.
        let with_it = [GLASS_TRUMPET, ENERGY_SWITCH, SWITCH, DUNSPARCE];
        has(board(one, &with_it, &pile, &[F, F]), goal(), 1.0);
    }
}

/// The second Dunsparce is one of 4 cards, and the draw takes 2. The drawing Pokémon is Colorless too,
/// but Active.
#[test]
fn a_second_pokemon_to_get_one_is_drawn_for() {
    let pokemon: &[(&[&str], &[&str])] = &[(&[DRAW_2_POKEMON], &[]), (DRAGAPULT, &[]), (&[DUNSPARCE], &[])];
    let deck = [DUNSPARCE, F, F, F];
    let on_it = || energy_on(DUNSPARCE, None, 2);
    let pile = [FIRE, FIRE];
    has(
        board(pokemon, &[GLASS_TRUMPET, ENERGY_SWITCH], &pile, &deck),
        on_it(),
        0.5,
    );
    // With an Energy to attach, one Dunsparce is enough.
    has(board(pokemon, &[GLASS_TRUMPET, FIRE], &pile, &deck), on_it(), 1.0);
}

/// The same with a Pokémon the goal never names: Hoothoot is wanted only to hold the second Energy
/// until Energy Switch moves it.
#[test]
fn a_pokemon_of_another_name_is_drawn_for_to_get_one() {
    let pokemon: &[(&[&str], &[&str])] = &[(&[DRAW_2_POKEMON], &[]), (DRAGAPULT, &[]), (&[DUNSPARCE], &[])];
    let hand = [GLASS_TRUMPET, ENERGY_SWITCH];
    has(
        board(pokemon, &hand, &[FIRE, FIRE], &[HOOTHOOT, F, F, F]),
        energy_on(DUNSPARCE, None, 2),
        0.5,
    );
    // Reboot Pod, which has no "up to": Iron Hands holds the one for Miraidon ex.
    let pokemon: &[(&[&str], &[&str])] = &[(&[DRAW_2_POKEMON], &[]), (&[MIRAIDON_FUTURE], &[])];
    has(
        board(
            pokemon,
            &[REBOOT_POD, ENERGY_SWITCH],
            &[LIGHTNING, PSYCHIC],
            &[IRON_HANDS, F, F, F],
        ),
        energy_on(MIRAIDON_FUTURE, None, 2),
        0.5,
    );
}

/// One each, which card to which: Miraidon ex needs the one the hand doesn't have.
#[test]
fn one_each_gives_each_pokemon_the_type_it_lacks() {
    let pokemon: &[(&[&str], &[&str])] = &[(&[MIRAIDON_FUTURE], &[]), (&[IRON_HANDS], &[])];
    let pile = [LIGHTNING, PSYCHIC];
    let bolt = || can_attack(MIRAIDON_FUTURE, "Repulsion Bolt");
    let and_hands = || both(bolt(), energy_on(IRON_HANDS, Some("Lightning"), 1));
    for hand in [[REBOOT_POD, LIGHTNING], [REBOOT_POD, PSYCHIC]] {
        has(board(pokemon, &hand, &pile, &[F, F]), bolt(), 1.0);
    }
    // Psychic to Miraidon ex and Lightning to Iron Hands, the hand's Lightning to Miraidon ex.
    has(
        board(pokemon, &[REBOOT_POD, LIGHTNING], &pile, &[F, F]),
        and_hands(),
        1.0,
    );
    // Two Lightning are needed and only one is there.
    has(
        board(pokemon, &[REBOOT_POD, PSYCHIC], &pile, &[F, F]),
        and_hands(),
        0.0,
    );
}

/// With one Energy for two Pokémon, the player says which gets it.
#[test]
fn one_each_with_fewer_energy_than_pokemon() {
    let pokemon: &[(&[&str], &[&str])] = &[(&[MIRAIDON_FUTURE], &[]), (&[IRON_HANDS], &[])];
    let lone = || board(pokemon, &[REBOOT_POD], &[LIGHTNING], &[F, F]);
    has(lone(), energy_on(MIRAIDON_FUTURE, None, 1), 1.0);
    has(lone(), energy_on(IRON_HANDS, None, 1), 1.0);
    let on_both = both(
        energy_on(MIRAIDON_FUTURE, None, 1),
        energy_on(IRON_HANDS, None, 1),
    );
    has(lone(), on_both, 0.0);
}

/// The Miraidon ex in play isn't Future: the one that is must come, 1 of the 4 cards, 2 drawn.
#[test]
fn a_pokemon_of_the_name_that_does_not_pass_gets_none() {
    let pokemon: &[(&[&str], &[&str])] = &[(&[MIRAIDON_TERA], &[]), (&[DRAW_2_POKEMON], &[])];
    has(
        board(pokemon, &[REBOOT_POD], &[LIGHTNING], &[MIRAIDON_FUTURE, F, F, F]),
        energy_on(MIRAIDON_FUTURE, None, 1),
        0.5,
    );
}

/// In any way: Metal Defender costs 3, so with the hand's Energy both go to Archaludon ex, and with one
/// on it already, one of them is free for Duraludon.
#[test]
fn any_way_all_to_one_or_split_as_the_goal_asks() {
    let hand = [ARCHALUDON_EX, METAL];
    let pile = [METAL, METAL];
    let defender = || can_attack(ARCHALUDON_EX, "Metal Defender");
    let and_one = || both(defender(), energy_on(DURALUDON, None, 1));
    let bare: &[(&[&str], &[&str])] = &[(&[DURALUDON], &[]), (&[DURALUDON], &[])];
    let one_on: &[(&[&str], &[&str])] = &[(&[DURALUDON], &[METAL]), (&[DURALUDON], &[])];
    has(board(bare, &hand, &pile, &[F, F]), defender(), 1.0);
    has(board(bare, &hand, &pile, &[F, F]), and_one(), 0.0);
    has(board(one_on, &hand, &pile, &[F, F]), and_one(), 1.0);
    // 2 on each: the one there, one more to each from the discard pile or the hand.
    let two_each = both(energy_on(ARCHALUDON_EX, None, 2), energy_on(DURALUDON, None, 2));
    has(board(one_on, &hand, &pile, &[F, F]), two_each, 1.0);
}

/// All to one: Philippe can't share, so the Pokémon it leaves out needs the turn's attachment.
#[test]
fn all_to_one_leaves_the_other_to_the_attachment() {
    let pokemon: &[(&[&str], &[&str])] = &[(&[DURALUDON, ARCHALUDON_EX], &[]), (&[DURALUDON], &[])];
    let pile = [METAL, METAL];
    let goal = |n| both(energy_on(ARCHALUDON_EX, None, n), energy_on(DURALUDON, None, 1));
    has(board(pokemon, &[PHILIPPE, METAL], &pile, &[F, F]), goal(2), 1.0);
    has(board(pokemon, &[PHILIPPE], &pile, &[F, F]), goal(1), 0.0);
}

/// Rosa's Encouragement takes the types the attack lacks, not the first two cards.
#[test]
fn all_to_one_takes_the_types_the_attack_costs() {
    let pokemon: &[(&[&str], &[&str])] = &[(DRAGAPULT, &[])];
    let dive = || can_attack(DRAGAPULT_EX, "Phantom Dive");
    let ahead = |hand: &[&'static str], pile: &[&'static str], left| Board {
        their_prizes: Some(left),
        ..board(pokemon, hand, pile, &[F, F])
    };
    has(ahead(&[ROSA], &[FIRE, FIRE, PSYCHIC], 5), dive(), 1.0);
    has(ahead(&[ROSA, PSYCHIC], &[FIRE, FIRE], 5), dive(), 1.0);
    has(ahead(&[ROSA], &[FIRE, FIRE], 5), dive(), 0.0);
    // Both players have 6 Prize cards.
    has(ahead(&[ROSA], &[FIRE, FIRE, PSYCHIC], 6), dive(), 0.0);
}

/// A cost gives up a card that can't help first, but not when an Energy is worth more in the discard
/// pile: from there it is attached beside the turn's attachment.
#[test]
fn a_cost_discards_the_energy_to_attach_not_only_cards_that_cannot_help() {
    let dive = || can_attack(DRAGAPULT_EX, "Phantom Dive");
    let pokemon: &[(&[&str], &[&str])] = &[(&DRAGAPULT[..2], &[])];
    let behind = |hand: &[&'static str], deck: &[&'static str]| Board {
        their_prizes: Some(3),
        ..board(pokemon, hand, &[], deck)
    };
    let hand = [ULTRA_BALL, ROSA, FIRE, PSYCHIC, BOSS];
    has(behind(&hand, &[DRAGAPULT_EX, F, F, F]), dive(), 1.0);
    // Ultra Ball discards Fire and shuffles, then Recon Directive sees 2 of the 3 cards left.
    let hand = [ULTRA_BALL, ROSA, FIRE, BOSS];
    has(behind(&hand, &[DRAGAPULT_EX, PSYCHIC, F, F]), dive(), 2.0 / 3.0);
    // Another card that attaches, another goal, and a search that finds nothing wanted.
    let pokemon: &[(&[&str], &[&str])] = &[(&[RIOLU], &[]), (&[ABRA], &[])];
    let hand = [ULTRA_BALL, WONDROUS_PATCH, PSYCHIC, PSYCHIC, BOSS, BOSS];
    has(board(pokemon, &hand, &[], &[F, F]), energy_on(ABRA, None, 2), 1.0);
}
