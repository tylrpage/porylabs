//! At least N Energy in total, across all of the player's Pokémon, of one type, several or any (#283).
//! The seam is the forward search's odds, against odds worked out by hand from the card text and
//! against the plain reference (`every_word.rs`), which reads no description. Every speed-up of the
//! exhaustive search has the same odds.
//!
//! Prism Energy counts as every type on a Basic Pokémon and as Colorless, which is no type, on
//! another; Neo Upper Energy as 2 of any types on a Stage 2, and as Colorless on another.

use super::can_attack::can_attack;
use super::described::{in_play, question};
use super::every_word::{Board, InPlayNow};
use super::looking::has;
use super::*;
use crate::cards::testing::{
    ANY_ENERGY_ATTACH_ITEM, ANY_ENERGY_MOVE_ITEM, DOUBLE_COLORLESS_ENERGY, DRAW_2_POKEMON,
    FILLER_STAGE_2 as F,
};
use crate::solver::{Attempt, Place, SolveError, rules_attempt};

const PRISM: &str = "ASC-216";
const NEO_UPPER: &str = "TEF-162";
const FIRE: &str = "MEE-2";
const LIGHTNING: &str = "MEE-4";
const PSYCHIC: &str = "MEE-5";
const SNIVY: &str = "BLK-1"; // Basic, Retreat Cost 1
const SERVINE: &str = "BLK-2"; // Stage 1, Retreat Cost 1
const SERPERIOR: &str = "POR-6"; // Stage 2, no Ability, Retreat Cost 2
const CRISPIN: &str = "PRE-105"; // 2 of different types from the deck: 1 to the hand, the other attached
const ABRA: &str = "MEG-54";
const KADABRA: &str = "MEG-55"; // Stage 1
const TIMEPIECE: &str = "MEG-128"; // devolves a {P} Pokémon
const SOLOSIS: &str = "TEF-70";
const DUOSION: &str = "TEF-71"; // Stage 1
const REUNICLUS: &str = "TEF-72"; // Stage 2, no Ability
const SWITCH: &str = "30C-127";
const TYNAMO: &str = "ASC-59";
const EELEKTRIK: &str = "ASC-60"; // from the discard pile, a Basic {L} Energy to a Benched Pokémon
const RARE_CANDY: &str = "MEG-125";

type InPlay<'a> = (&'a [&'static str], &'a [&'static str]);

fn board(pokemon: &[InPlay], hand: &[&'static str], deck: &[&'static str]) -> Board {
    let of = |(stack, attached): &InPlay| InPlayNow {
        stack: stack.to_vec(),
        attached: attached.to_vec(),
    };
    Board {
        pokemon: pokemon.iter().map(of).collect(),
        hand: hand.to_vec(),
        deck: [deck, &[F; 3]].concat(),
        ..Board::default()
    }
}

fn total(types: &[&str], at_least: u32) -> Goal {
    Goal::EnergyAttached {
        pokemon: None,
        energy: types.iter().map(|t| t.to_string()).collect(),
        at_least,
    }
}

/// `has`, and the exhaustive search says so with every speed-up on, and with each alone.
fn all_say(board: Board, goal: Goal, odds: f64) {
    let s = board.build();
    let node = s.record().main_line_end();
    let alone = SpeedUps::each_alone().into_iter();
    for (which, speed_ups) in alone.chain([("all".into(), SpeedUps::ALL)]) {
        let found = odds_with(cards(), s.record(), node, &goal, Horizon::ThisTurn, speed_ups).unwrap();
        assert!(
            close(number(found.0), odds),
            "{which}, {goal:?}: {found:?} not {odds}"
        );
    }
    has(board, goal, odds);
}

#[test]
fn the_energy_may_be_on_any_of_your_pokemon() {
    let two = || board(&[(&[RIOLU], &[FIRE]), (&[MAKUHITA], &[LIGHTNING])], &[FIRE], &[]);
    all_say(two(), total(&["Fire"], 2), 1.0);
    all_say(two(), total(&["Lightning"], 2), 0.0);
    all_say(two(), total(&["Fire", "Lightning"], 3), 1.0);
    all_say(two(), total(&["Fire", "Lightning"], 4), 0.0);
    all_say(two(), total(&[], 3), 1.0);
    all_say(two(), total(&[], 4), 0.0);
    all_say(two(), total(&["Fire", "Psychic"], 3), 0.0);
}

/// 2 of the 5 cards are drawn, and 2 of them are Fire or Lightning: 1 - 3/10.
#[test]
fn an_energy_of_any_of_the_types_is_drawn_for() {
    let b = || {
        board(
            &[(&[RIOLU], &[FIRE]), (&[DRAW_2_POKEMON], &[])],
            &[],
            &[LIGHTNING, FIRE],
        )
    };
    all_say(b(), total(&["Fire", "Lightning"], 2), 0.7);
    all_say(b(), total(&["Lightning"], 1), 0.4);
}

/// Crispin attaches one and the turn's attachment is the other.
#[test]
fn an_effect_and_the_turns_attachment_both_add_to_it() {
    let b = |deck| board(&[(&[RIOLU], &[]), (&[MAKUHITA], &[FIRE])], &[CRISPIN], deck);
    all_say(b(&[FIRE, PSYCHIC]), total(&["Fire", "Psychic"], 3), 1.0);
    all_say(b(&[FIRE, PSYCHIC]), total(&["Fire"], 3), 0.0);
    all_say(b(&[FIRE, FIRE]), total(&["Fire", "Psychic"], 3), 0.0);
}

#[test]
fn a_unit_that_counts_as_two_of_the_types_is_one() {
    let b = |energy| board(&[(&[RIOLU], &[PRISM])], &[energy], &[]);
    all_say(b(F), total(&["Fire", "Lightning"], 2), 0.0);
    all_say(b(FIRE), total(&["Fire", "Lightning"], 2), 1.0);
    all_say(b(FIRE), total(&["Fire", "Lightning"], 3), 0.0);
}

/// Two units on one card are 2 Energy of a type, but one card when no type is asked, and a Colorless
/// unit counts for no type.
#[test]
fn with_no_type_asked_cards_are_counted() {
    let on_stage_2 = || {
        board(
            &[(&[SNIVY, SERVINE, SERPERIOR], &[NEO_UPPER]), (&[RIOLU], &[])],
            &[FIRE],
            &[],
        )
    };
    all_say(on_stage_2(), total(&["Fire"], 3), 1.0);
    all_say(on_stage_2(), total(&["Fire", "Water"], 4), 0.0);
    all_say(on_stage_2(), total(&[], 2), 1.0);
    all_say(on_stage_2(), total(&[], 3), 0.0);
    let colorless = || board(&[(&[RIOLU], &[DOUBLE_COLORLESS_ENERGY])], &[FIRE], &[]);
    all_say(colorless(), total(&[], 2), 1.0);
    all_say(colorless(), total(&["Fire"], 2), 0.0);
}

/// Neo Upper Energy counts for 2 once its Pokémon is a Stage 2, Benched or not, evolved by the rules
/// or by Rare Candy: the evolution is wanted for the Energy alone.
#[test]
fn an_energy_that_provides_more_once_its_pokemon_evolves() {
    let on_stage_1 =
        |hand: &[&'static str]| board(&[(&[RIOLU], &[]), (&[SNIVY, SERVINE], &[NEO_UPPER])], hand, &[]);
    all_say(on_stage_1(&[SERPERIOR]), total(&["Fire"], 2), 1.0);
    all_say(on_stage_1(&[SERPERIOR]), total(&["Fire", "Water"], 3), 0.0);
    all_say(on_stage_1(&[F]), total(&["Fire"], 1), 0.0);
    let on_basic = |hand: &[&'static str]| board(&[(&[SNIVY], &[NEO_UPPER]), (&[RIOLU], &[])], hand, &[]);
    all_say(on_basic(&[SERPERIOR, RARE_CANDY]), total(&["Fire"], 2), 1.0);
    all_say(on_basic(&[SERPERIOR, F]), total(&["Fire"], 1), 0.0);
    // Drawn for: Serperior is 1 of the 4 cards, 2 are drawn.
    let drawn = board(
        &[(&[DRAW_2_POKEMON], &[]), (&[SNIVY, SERVINE], &[NEO_UPPER])],
        &[],
        &[SERPERIOR],
    );
    all_say(drawn, total(&["Fire"], 2), 0.5);
}

/// Prism Energy counts for nothing once its Pokémon evolves, for a type; the card still counts for any.
#[test]
fn an_energy_that_provides_less_once_its_pokemon_evolves() {
    let and = |a, b| Goal::And { parts: vec![a, b] };
    let b = || board(&[(&[SNIVY], &[PRISM]), (&[RIOLU], &[])], &[SERVINE, F], &[]);
    let servine = || in_play(SERVINE, Place::InPlay);
    all_say(b(), and(total(&["Fire"], 1), servine()), 0.0);
    all_say(b(), and(total(&[], 1), servine()), 1.0);
    // Another Snivy takes the evolution.
    let two = || board(&[(&[SNIVY], &[PRISM]), (&[SNIVY], &[])], &[SERVINE, F], &[]);
    all_say(two(), and(total(&["Fire"], 1), servine()), 1.0);
}

/// Prism Energy on a Stage 1 counts once that is devolved, or once it is moved to a Basic Pokémon.
#[test]
fn an_energy_that_provides_more_where_it_is_moved_or_once_devolved() {
    let b = |item, other| board(&[(&[SNIVY, SERVINE], &[PRISM]), (other, &[])], &[item], &[]);
    let kadabra = |item| board(&[(&[ABRA, KADABRA], &[PRISM])], &[item], &[]);
    all_say(kadabra(TIMEPIECE), total(&["Fire"], 1), 1.0);
    all_say(kadabra(F), total(&["Fire"], 1), 0.0);
    all_say(b(ANY_ENERGY_MOVE_ITEM, &[RIOLU]), total(&["Fire"], 1), 1.0);
    all_say(
        b(ANY_ENERGY_MOVE_ITEM, &[SNIVY, SERVINE]),
        total(&["Fire"], 1),
        0.0,
    );
    // A Basic in hand is Benched for it, also to have the turn's attachment.
    let bench = |hand: &[&'static str], on: &[&'static str]| {
        board(&[(&[SNIVY, SERVINE], on), (&[SNIVY, SERVINE], &[])], hand, &[])
    };
    all_say(
        bench(&[ANY_ENERGY_MOVE_ITEM, RIOLU], &[PRISM]),
        total(&["Fire"], 1),
        1.0,
    );
    all_say(bench(&[PRISM, RIOLU], &[]), total(&["Fire"], 1), 1.0);
    all_say(bench(&[PRISM, F], &[]), total(&["Fire"], 1), 0.0);
}

/// The retreat discards the Energy it takes: Snivy's leaves 1 of the 2 and the turn's attachment.
#[test]
fn a_retreat_takes_its_energy_from_the_total() {
    let both = |n| Goal::And {
        parts: vec![total(&["Fighting"], n), in_play(RIOLU, Place::Active)],
    };
    let b = || {
        board(
            &[(&[SNIVY], &[FIGHTING, FIGHTING]), (&[RIOLU], &[])],
            &[FIGHTING],
            &[],
        )
    };
    all_say(b(), both(2), 1.0);
    all_say(b(), both(3), 0.0);
}

/// The Energy that pays the attack counts for the total too.
#[test]
fn the_same_energy_counts_for_an_attack_and_the_total() {
    let goal = |n| Goal::And {
        parts: vec![
            can_attack(RIOLU, "Accelerating Stab"), // {F}
            total(&["Fighting", "Fire"], n),
        ],
    };
    let b = || board(&[(&[RIOLU], &[]), (&[MAKUHITA], &[FIRE])], &[FIGHTING], &[]);
    all_say(b(), goal(2), 1.0);
    all_say(b(), goal(3), 0.0);
}

/// A part that can't hold takes nothing from the other: no Mega Lucario ex can come into play.
#[test]
fn a_total_or_something_that_cannot_hold() {
    let goal = Goal::Or {
        parts: vec![can_attack(MEGA_LUCARIO_EX, "Mega Brave"), total(&["Fire"], 2)],
    };
    let b = board(&[(&[RIOLU], &[FIRE])], &[FIRE], &[]);
    all_say(b, goal, 1.0);
}

/// Neo Upper Energy pays 1 on Duosion and 2 on Reuniclus, both with Retreat Cost 2: Duosion evolves to
/// retreat, though its new Retreat Cost is no less.
#[test]
fn an_active_evolves_to_retreat_by_what_its_energy_then_provides() {
    let b = |hand: &[&'static str], energy| {
        board(&[(&[SOLOSIS, DUOSION], &[energy]), (&[RIOLU], &[])], hand, &[])
    };
    let goal = || in_play(RIOLU, Place::Active);
    all_say(b(&[REUNICLUS], NEO_UPPER), goal(), 1.0);
    all_say(b(&[F], NEO_UPPER), goal(), 0.0);
    all_say(b(&[REUNICLUS], FIRE), goal(), 0.0);
}

/// The same count serves one named Pokémon: several types, on one copy.
#[test]
fn several_types_on_one_pokemon() {
    let on_riolu = |n| Goal::EnergyAttached {
        pokemon: Some(name(RIOLU)),
        energy: vec!["Fire".into(), "Lightning".into()],
        at_least: n,
    };
    let b = || {
        board(
            &[(&[RIOLU], &[FIRE]), (&[RIOLU], &[LIGHTNING])],
            &[LIGHTNING],
            &[],
        )
    };
    all_say(b(), on_riolu(2), 1.0);
    all_say(b(), on_riolu(3), 0.0);
}

/// Any Energy Attach Item attaches to a Benched Pokémon only, and Reuniclus, the one Neo Upper Energy
/// counts 2 on, comes into the Active Spot by the retreat that discards it: Switch puts it back.
#[test]
fn a_pokemon_brought_in_goes_back_for_an_effect_that_attaches_to_the_bench() {
    let kadabra: InPlay = (&[ABRA, KADABRA], &[NEO_UPPER]);
    let reuniclus: InPlay = (&[SOLOSIS, DUOSION, REUNICLUS], &[]);
    let b = |hand: &[&'static str]| board(&[kadabra, reuniclus], hand, &[]);
    all_say(b(&[SWITCH, ANY_ENERGY_ATTACH_ITEM]), total(&["Fire"], 2), 1.0);
    all_say(b(&[ANY_ENERGY_ATTACH_ITEM]), total(&["Fire"], 2), 0.0);
}

/// The same for one named: Eelektrik's Ability attaches to a Benched Pokémon only.
#[test]
fn a_named_pokemon_brought_in_goes_back_for_an_ability_that_attaches_to_the_bench() {
    let on_riolu = || Goal::EnergyAttached {
        pokemon: Some(name(RIOLU)),
        energy: vec!["Lightning".into()],
        at_least: 1,
    };
    let eelektrik: InPlay = (&[TYNAMO, EELEKTRIK], &[LIGHTNING, LIGHTNING]);
    let b = |hand: &[&'static str]| board(&[eelektrik, (&[RIOLU], &[])], hand, &[]);
    all_say(b(&[SWITCH]), on_riolu(), 1.0);
    all_say(b(&[]), on_riolu(), 0.0);
}

/// Every Energy that counts is on another Pokémon, and moves.
#[test]
fn an_energy_of_several_types_moves_to_the_pokemon_named() {
    let on_riolu = Goal::EnergyAttached {
        pokemon: Some(name(RIOLU)),
        energy: vec!["Fire".into(), "Lightning".into()],
        at_least: 1,
    };
    let b = board(
        &[(&[RIOLU], &[]), (&[MAKUHITA], &[FIRE])],
        &[ANY_ENERGY_MOVE_ITEM],
        &[],
    );
    all_say(b, on_riolu, 1.0);
}

/// Goals saved before there was a total, or a list of types.
#[test]
fn a_goal_saved_with_one_type_or_null_still_reads() {
    let read = |json: &str| serde_json::from_str::<Goal>(json).unwrap();
    let on_riolu = |energy: &[&str]| Goal::EnergyAttached {
        pokemon: Some("Riolu".into()),
        energy: energy.iter().map(|t| t.to_string()).collect(),
        at_least: 2,
    };
    for (energy, types) in [
        (r#""energy":"Fire","#, &["Fire"][..]),
        (r#""energy":null,"#, &[]),
        ("", &[]),
        (r#""energy":["Fire","Water"],"#, &["Fire", "Water"]),
    ] {
        let json = format!(r#"{{"part":"energyAttached","pokemon":"Riolu",{energy}"atLeast":2}}"#);
        assert_eq!(read(&json), on_riolu(types));
    }
    let all = total(&["Fire"], 7);
    assert_eq!(read(&serde_json::to_string(&all).unwrap()), all);
}

/// The site's solver says it has no answer, also with other parts, never 0%.
#[test]
fn the_line_rules_dont_answer_a_total() {
    let s = board(&[(&[RIOLU], &[FIRE])], &[FIRE], &[]).build();
    let several = Goal::EnergyAttached {
        pokemon: Some(name(RIOLU)),
        energy: vec!["Fire".into(), "Water".into()],
        at_least: 2,
    };
    let with_a_card = Goal::And {
        parts: vec![in_hand(FIRE, 1), total(&["Fire"], 2)],
    };
    let either = Goal::Or {
        parts: vec![in_play(MAKUHITA, Place::InPlay), total(&["Fire"], 2)],
    };
    for goal in [total(&["Fire"], 2), several, with_a_card, either] {
        let attempt = rules_attempt(&question(s.record(), &goal), 1_000);
        assert!(
            matches!(
                attempt,
                Err(SolveError::NotAnsweredYet) | Ok(Attempt::NotAnsweredYet)
            ),
            "{goal:?}: {attempt:?}"
        );
    }
}
