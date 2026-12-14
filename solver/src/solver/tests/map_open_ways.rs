//! The read joins the ranking (#186, ADR 0011, "The read joins the ranking"): at a read, a way
//! to the goal not followed yet is an open way, worth nothing to the floor and the read's
//! ceiling to the ceiling, ranked with the open groups; on a tie, what is quickest to check
//! first (not a draw, then the fewest needs not holding, then the map's order). Once a line
//! reaches the read's ceiling, the read's other ways are left open.
//!
//! The cards, from their text: Makuhita (MEG-72), Basic, Retreat Cost 2; Riolu (MEG-76),
//! Basic; Switch: "Switch your Active Pokémon with 1 of your Benched Pokémon."; Lillie's
//! Determination: "Shuffle your hand into your deck. Then, draw 6 cards. If you have exactly 6
//! Prize cards remaining, draw 8 cards instead."; Judge: "Each player shuffles their hand into
//! their deck and draws 4 cards." A player can retreat once a turn, discarding Energy attached
//! to the Active for its Retreat Cost (rulebook).

use super::can_attack::{active, attach, decklist};
use super::in_play_piece::in_play;
use super::inert::SWITCH;
use super::map_active::{checked_with, checked_with_hole_line, played, ways};
use super::*;
use crate::cards::testing::{ITEM_RECOVERY_ITEM, in_hand as hand_cards, with_in_discard};
use crate::engine::Session;
use crate::solver::Place;

const LILLIES_DETERMINATION: &str = "MEG-119";
const JUDGE: &str = "POR-76";

/// Going second, Makuhita Active, `energy` Fighting Energy attached to it (0, or 2: its Retreat
/// Cost paid, this turn's attachment used), Riolu on the Bench when `riolu_benched` (else in
/// the deck), Switch, Lillie's Determination and Judge in the hand with Hariyama. The prizes
/// are known (all Hariyama).
fn board(energy: u32, riolu_benched: bool) -> Session<'static> {
    board_with(energy, riolu_benched, &[])
}

/// As `board`, with `more` in the decklist (in the deck).
fn board_with(energy: u32, riolu_benched: bool, more: &[(&'static str, u32)]) -> Session<'static> {
    let mut list = vec![
        (MAKUHITA, 1),
        (RIOLU, 1),
        (FIGHTING, 2),
        (SWITCH, 1),
        (LILLIES_DETERMINATION, 1),
        (JUDGE, 1),
    ];
    list.extend_from_slice(more);
    let mut opening = vec![MAKUHITA];
    let bench = if riolu_benched {
        opening.push(RIOLU);
        1
    } else {
        0
    };
    opening.extend([FIGHTING, SWITCH, LILLIES_DETERMINATION, JUDGE]);
    while opening.len() < 7 {
        opening.push(HARIYAMA);
    }
    let mut s = your_turn_1_going_second(decklist(&list), &opening, bench, &[HARIYAMA; 6], FIGHTING);
    if energy == 2 {
        let pk = active(&s);
        attach(&mut s, FIGHTING, pk);
        next_turn(&mut s, HARIYAMA);
        attach(&mut s, FIGHTING, pk);
    }
    s
}

/// The hand's shuffle of Lillie's Determination and Judge, a hole of the decklist (#180), and
/// Lillie's Determination's "instead" amount (#199).
const SHUFFLE: [&str; 2] = [
    "the hand shuffled into the deck",
    "a draw with an amount under a condition (`instead`)",
];

fn riolu_active() -> Goal {
    in_play(RIOLU, Place::Active)
}

fn riolu_is_active(s: &Session) -> bool {
    let top = *s.state().players[0]
        .active
        .as_ref()
        .unwrap()
        .stack
        .last()
        .unwrap();
    s.state().print_of(top) == Some(RIOLU)
}

#[test]
fn two_draw_free_ways_each_make_the_goal_and_no_draw_is_followed() {
    // The retreat (its cost paid) and Switch each make it, and every need of both holds: the
    // retreat comes first in the map's order, makes the goal (the read's ceiling, 100%), and
    // Switch is left open. Lillie's Determination and Judge, under no way followed, are never
    // played.
    let s = board(2, true);
    let answer = checked_with(&s, &riolu_active(), &SHUFFLE);
    assert_eq!((answer.floor, answer.ceiling), (1.0, 1.0));
    assert_eq!(ways(&answer), ["retreat"]);
    assert!(riolu_is_active(&played(&s, &answer)));
    assert_eq!(answer.positions, 1, "{}", answer.dump);
    assert!(!answer.dump.contains("chance step"), "{}", answer.dump);
    assert!(
        answer.dump.contains("OPEN WAY  ") && answer.dump.contains(" Switch at the node: not followed"),
        "{}",
        answer.dump
    );
}

#[test]
fn with_no_energy_switch_alone_makes_it_and_the_retreat_is_left_open() {
    // The retreat's cost doesn't hold (one need short), Switch's needs all hold: Switch is
    // followed first, makes the goal, and the retreat (whose cost the draws could reach) is
    // left open.
    let s = board(0, true);
    let answer = checked_with(&s, &riolu_active(), &SHUFFLE);
    assert_eq!((answer.floor, answer.ceiling), (1.0, 1.0));
    assert_eq!(ways(&answer), ["Switch"]);
    assert!(riolu_is_active(&played(&s, &answer)));
    assert_eq!(answer.positions, 1, "{}", answer.dump);
    assert!(!answer.dump.contains("chance step"), "{}", answer.dump);
    assert!(
        answer
            .dump
            .contains("OPEN WAY  w0 retreat at the node: not followed"),
        "{}",
        answer.dump
    );
}

#[test]
fn with_riolu_only_in_the_deck_only_a_draw_makes_it() {
    // No way is draw-free: Riolu must be drawn (Lillie's Determination or Judge), benched,
    // then the retreat (its cost paid) brings it up. Run to the end, the reference search is
    // inside the range: the floor at or below it, the ceiling (the hand's shuffle, a hole,
    // counts the goal's ceiling) at or above it and the site's solver.
    let s = board(2, false);
    let answer = checked_with_hole_line(&s, &riolu_active(), &SHUFFLE);
    assert!(answer.floor > 0.0, "{}", answer.dump);
    assert!(answer.dump.contains("past a chance step"), "{}", answer.dump);
    assert!(riolu_is_active(&played(&s, &answer)));
}

#[test]
fn a_way_three_ways_deep_is_left_open_and_none_of_its_needs_ways_is_followed() {
    // Switch is in the discard pile and Item Recovery Item in the deck: Switch's way to the
    // goal needs Switch in the hand, whose way (Item Recovery Item) needs Item Recovery Item in
    // the hand, whose ways are the draws (ADR 0014: each way to a need is an open way, made
    // only when the ranking reaches it). The retreat (its cost paid, every need holding) makes
    // the goal at once: 100% in one position, Switch left open, and no way under it followed.
    let s = board_with(2, true, &[(ITEM_RECOVERY_ITEM, 1)]);
    let switch = hand_cards(&s, SWITCH)[0];
    let s = with_in_discard(&s, &[switch]);
    let answer = checked_with(&s, &riolu_active(), &SHUFFLE);
    assert_eq!((answer.floor, answer.ceiling), (1.0, 1.0));
    assert_eq!(ways(&answer), ["retreat"]);
    assert!(riolu_is_active(&played(&s, &answer)));
    assert_eq!(answer.positions, 1, "{}", answer.dump);
    assert!(
        answer.dump.contains(" Switch at the node: not followed"),
        "{}",
        answer.dump
    );
    let lines = &answer.dump[answer.dump.find("LINES").unwrap()..answer.dump.find("ANSWER").unwrap()];
    assert_eq!(
        lines.trim(),
        "LINES\n  by w0: retreat: makes it",
        "{}",
        answer.dump
    );
}
