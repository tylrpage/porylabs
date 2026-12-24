//! A card whose text nobody has read is never played (#286, `unread.rs`): one with no card file, of
//! each kind and for each reason a play of it could look useful. The seam is the odds of the forward
//! search and of the exhaustive search the tests compare it with, both against odds worked out by hand
//! from what the player may do without that card.

use super::described::{in_play, question, searched};
use super::every_word::{Board, InPlayNow, PLAIN};
use super::*;
use crate::cards::testing::{
    ANY_ENERGY_ATTACH_ITEM, ANY_ENERGY_MOVE_ITEM, BLANK_STAGE_2, DRAW_2_POKEMON, FILLER_STAGE_2, GUARD_TOOL,
    HAND_SIZE_SUPPORTER, HEAVY_STADIUM, MAY_DISCARD_ITEM, PLAIN_STADIUM, UNCLASSIFIED_ITEM,
    UNREAD_DISCOUNT_POKEMON, UNSUPPORTED_ENERGY, UNSUPPORTED_POKEMON, UNSUPPORTED_STADIUM, UNSUPPORTED_TOOL,
};
use crate::solver::describe::Word;
use crate::solver::forward::Odds;
use crate::solver::{Place, odds_with_known_cards};

const ABRA: &str = "MEG-54"; // Basic, Retreat Cost 1
const KADABRA: &str = "MEG-55";

/// A card with no card file of each kind that has a text of its own.
const UNREAD: [&str; 5] = [
    BLANK_ITEM,
    BLANK_SUPPORTER,
    UNSUPPORTED_TOOL,
    UNSUPPORTED_STADIUM,
    UNSUPPORTED_ENERGY,
];

/// The first Active; the deck is a Psychic Energy and 7 cards that do nothing, and this turn's
/// draw is one more of those.
fn board(pokemon: &[(&[&'static str], &[&'static str])], hand: &[&'static str]) -> Board {
    let of = |(stack, attached): &(&[&'static str], &[&'static str])| InPlayNow {
        stack: stack.to_vec(),
        attached: attached.to_vec(),
    };
    Board {
        pokemon: pokemon.iter().map(of).collect(),
        hand: hand.to_vec(),
        deck: [&[PSYCHIC][..], &[FILLER_STAGE_2; 7]].concat(),
        ..Board::default()
    }
}

/// The exhaustive search's odds, playing no card with no card file.
fn reference(board: &Board, goal: &Goal) -> f64 {
    let s = board.build();
    match odds_with_known_cards(&question(s.record(), goal), PLAIN, 1_000_000)
        .unwrap()
        .0
    {
        GoalOdds::Odds { odds } => odds,
        GoalOdds::AlreadyTrue => panic!("already true"),
    }
}

/// Both searches have these odds.
fn has(board: &Board, goal: &Goal, expected: f64) -> Odds {
    let found = searched(&board.build(), goal, None);
    assert!(close(found.odds, expected), "{}, not {expected}", found.odds);
    let plain = reference(board, goal);
    assert!(close(plain, expected), "the reference: {plain}, not {expected}");
    found
}

/// The cards whose text the answer may rest on.
fn named(odds: &Odds) -> Vec<&str> {
    let this_turn = odds.not_supported.iter().filter(|n| n.this_turn);
    this_turn.map(|n| n.card.as_str()).collect()
}

fn energy_on(print: &str) -> Goal {
    Goal::EnergyAttached {
        pokemon: Some(name(print)),
        energy: Vec::new(),
        at_least: 1,
    }
}

/// The Hand Size Supporter draws until there are 6 cards in the hand. The unread card stays there with
/// this turn's draw, so it draws 4 of the 8, not 5.
#[test]
fn an_unread_card_stays_in_the_hand_where_its_size_matters() {
    for print in UNREAD {
        let b = board(&[(&[RIOLU], &[])], &[HAND_SIZE_SUPPORTER, print]);
        let odds = has(&b, &in_hand(PSYCHIC, 1), 4.0 / 8.0);
        assert_eq!(named(&odds), [print]);
    }
}

/// Ultra Ball's cost discards the two unread cards, and it finds nothing: 5 of the 8.
#[test]
fn an_unread_card_leaves_the_hand_for_a_known_cost() {
    for print in UNREAD {
        let hand = [HAND_SIZE_SUPPORTER, ULTRA_BALL, print, print];
        has(&board(&[(&[RIOLU], &[])], &hand), &in_hand(PSYCHIC, 1), 5.0 / 8.0);
    }
}

/// Its own text may say it can't be played now: 0, and the card is named. The Draw 2 Pokémon isn't used to look for
/// another.
#[test]
fn an_unread_stadium_the_goal_names_isnt_known() {
    let goal = in_play(UNSUPPORTED_STADIUM, Place::InPlay);
    let b = board(
        &[(&[RIOLU], &[]), (&[DRAW_2_POKEMON], &[])],
        &[UNSUPPORTED_STADIUM],
    );
    let odds = has(&b, &goal, 0.0);
    assert_eq!(named(&odds), [UNSUPPORTED_STADIUM]);
    assert!(odds.work.positions < 5, "{}", odds.work.positions);
}

/// Under the Heavy Test Stadium Abra's one Energy doesn't pay its Retreat Cost of 3. A Stadium with a
/// card file takes its place.
#[test]
fn an_unread_stadium_replaces_none_in_the_way() {
    let with = |stadium| Board {
        stadium: Some(HEAVY_STADIUM),
        ..board(&[(&[ABRA], &[FIGHTING]), (&[MAKUHITA], &[])], &[stadium])
    };
    let goal = in_play(MAKUHITA, Place::Active);
    has(&with(PLAIN_STADIUM), &goal, 1.0);
    let odds = has(&with(UNSUPPORTED_STADIUM), &goal, 0.0);
    assert_eq!(named(&odds), [UNSUPPORTED_STADIUM]);
}

/// Another card's condition asks for the Stadium by its name, or for a Tool: with one Energy the attack
/// is paid only once it is {C}{C} less. A Tool with a card file does it, and one in play already counts,
/// read or not.
#[test]
fn an_unread_card_another_cards_condition_asks_for_isnt_played() {
    let b = |attached: &[&'static str], hand: &[&'static str]| {
        board(&[(&[UNREAD_DISCOUNT_POKEMON], attached)], hand)
    };
    let can = |attack| super::can_attack::can_attack(UNREAD_DISCOUNT_POKEMON, attack);
    let odds = has(
        &b(&[FIGHTING], &[UNSUPPORTED_STADIUM]),
        &can("Stadium Tackle"),
        0.0,
    );
    assert_eq!(named(&odds), [UNSUPPORTED_STADIUM]);
    let odds = has(&b(&[FIGHTING], &[UNSUPPORTED_TOOL]), &can("Tool Tackle"), 0.0);
    assert_eq!(named(&odds), [UNSUPPORTED_TOOL]);
    has(&b(&[FIGHTING], &[GUARD_TOOL]), &can("Tool Tackle"), 1.0);
    has(&b(&[UNSUPPORTED_TOOL], &[FIGHTING]), &can("Tool Tackle"), 1.0);
    let there = Board {
        stadium: Some(UNSUPPORTED_STADIUM),
        ..b(&[], &[FIGHTING])
    };
    has(&there, &can("Stadium Tackle"), 1.0);
}

/// The goal counts Energy of any type, and the Special Energy's text may not let it go on Abra.
#[test]
fn an_unread_energy_isnt_attached_from_the_hand() {
    let on_abra = |hand: &[&'static str]| board(&[(&[ABRA], &[])], hand);
    let odds = has(&on_abra(&[UNSUPPORTED_ENERGY]), &energy_on(ABRA), 0.0);
    assert_eq!(named(&odds), [UNSUPPORTED_ENERGY]);
    has(&on_abra(&[UNSUPPORTED_ENERGY, FIGHTING]), &energy_on(ABRA), 1.0);
}

/// Nor by an effect of a card that is read, from the discard pile or from another Pokémon.
#[test]
fn an_unread_energy_isnt_attached_by_an_effect() {
    let from_discard = |discard: &[&'static str]| Board {
        discard: discard.to_vec(),
        ..board(&[(&[RIOLU], &[]), (&[ABRA], &[])], &[ANY_ENERGY_ATTACH_ITEM])
    };
    let odds = has(&from_discard(&[UNSUPPORTED_ENERGY]), &energy_on(ABRA), 0.0);
    assert_eq!(named(&odds), [UNSUPPORTED_ENERGY]);
    let both = from_discard(&[UNSUPPORTED_ENERGY, FIGHTING]);
    has(&both, &energy_on(ABRA), 1.0);
    let moved =
        |attached: &[&'static str]| board(&[(&[RIOLU], &[]), (&[ABRA], attached)], &[ANY_ENERGY_MOVE_ITEM]);
    has(&moved(&[UNSUPPORTED_ENERGY]), &energy_on(RIOLU), 0.0);
    has(&moved(&[UNSUPPORTED_ENERGY, FIGHTING]), &energy_on(RIOLU), 1.0);
}

/// A Pokémon's Ability and attacks are parts of it: without them it is Benched and evolved.
#[test]
fn a_pokemon_with_no_card_file_is_benched_and_evolved() {
    let b = board(&[(&[RIOLU], &[])], &[UNSUPPORTED_POKEMON]);
    let odds = has(&b, &in_play(UNSUPPORTED_POKEMON, Place::InPlay), 1.0);
    assert!(named(&odds).contains(&UNSUPPORTED_POKEMON));
    let b = board(&[(&[RIOLU], &[]), (&[ABRA, KADABRA], &[])], &[BLANK_STAGE_2]);
    has(&b, &in_play(BLANK_STAGE_2, Place::InPlay), 1.0);
}

/// The Unclassified Item has a card file, and what it does isn't read: the forward search keeps it in
/// the hand (4 of the 8) and names it. The engine plays it as its file says, and so does the reference
/// (5 of the 8).
#[test]
fn a_card_whose_file_isnt_read_isnt_played_for_the_hands_size() {
    let b = board(&[(&[RIOLU], &[])], &[HAND_SIZE_SUPPORTER, UNCLASSIFIED_ITEM]);
    let goal = in_hand(PSYCHIC, 1);
    let odds = searched(&b.build(), &goal, None);
    assert!(close(odds.odds, 4.0 / 8.0), "{}", odds.odds);
    assert_eq!(named(&odds), [UNCLASSIFIED_ITEM]);
    assert!(close(reference(&b, &goal), 5.0 / 8.0));
}

/// A step the player may leave isn't read either ("You may …. If you do, …"), though every step in it is: the
/// Item's draws aren't counted.
#[test]
fn a_card_with_a_step_the_player_may_leave_isnt_played() {
    let b = board(&[(&[RIOLU], &[])], &[MAY_DISCARD_ITEM, FIGHTING]);
    let odds = searched(&b.build(), &in_hand(PSYCHIC, 1), None);
    assert_eq!(odds.odds, 0.0);
    assert_eq!(named(&odds), [MAY_DISCARD_ITEM]);
}

/// The same for an Ability, of a Pokémon the goal wants in play for itself: with "draw" not read it
/// isn't used.
#[test]
fn an_ability_that_isnt_read_isnt_used() {
    let b = board(&[(&[RIOLU], &[])], &[DRAW_2_POKEMON]);
    let goal = Goal::And {
        parts: vec![in_play(DRAW_2_POKEMON, Place::InPlay), in_hand(PSYCHIC, 1)],
    };
    has(&b, &goal, 2.0 / 8.0);
    let hidden = Word::of(&crate::cards::dsl::draw(1));
    let odds = searched(&b.build(), &goal, Some(hidden));
    assert_eq!(odds.odds, 0.0);
    assert_eq!(named(&odds), [DRAW_2_POKEMON]);
}
