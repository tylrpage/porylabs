//! A choice the way doesn't settle is not judged yet (ticket M6c 22, `docs/solver.md`, "The map
//! of ways"). When a play pauses at a choice, the map gives its fixed answer; the choice is
//! settled when it has one allowed answer, or when the way's own pieces ask for picks that
//! leave one (the card the search takes, the card a discard puts in the discard pile, the
//! Pokémon that fits). Any other choice with more than one allowed answer is named, listed in
//! the answer and counted toward its read's ceiling; the line is still played with the map's
//! answer, so floors and lines don't change. Each board is checked three ways
//! (`map_active::checked`).
//!
//! The cards, from their text (see also `map_draws.rs`): Gwynn: "Discard up to 2 Pokémon that
//! don't have a Rule Box from your hand, and draw 3 cards for each card you discarded in this
//! way." In a Trainer, "up to" is 1 to the maximum (TPCi Rules Team 2026-02-19,
//! https://compendium.pokegym.net/ruling/2301/). Switch: "Switch your Active Pokémon with 1 of
//! your Benched Pokémon." Ultra Ball: "You can use this card only if you discard 2 other cards
//! from your hand. Search your deck for a Pokémon, reveal it, and put it into your hand. Then,
//! shuffle your deck." Hariyama (MEG-73), Stage 1, no Rule Box; Makuhita, Retreat Cost 2, can't
//! retreat with no Energy.

use super::can_attack::{active, attach, decklist};
use super::in_play_piece::in_play;
use super::inert::SWITCH;
use super::map_active::{checked, checked_with, played, ways};
use super::map_draws::{GWYNN, GWYNN_HOLE, makuhita_stuck};
use super::*;
use crate::cards::testing::{
    BLANK_ITEM, ITEM_RECOVERY_ITEM, as_you_saw_it, in_hand as hand_cards, with_in_discard,
};
use crate::engine::{Command, Pause, Pick};
use crate::solver::Place;
use crate::solver::map::{Stop, settled};

const PAWNIARD: &str = "PR-SV-111";
const DISCARD: &str = "a choice the way doesn't settle (which cards and how many to discard)";
const RETREAT_COST: &str = "a choice the way doesn't settle (which Energy pays the Retreat Cost)";
const FIGHTING: &str = "MEE-14";
const PSYCHIC: &str = "MEE-5";

fn choose(n: u32, k: u32) -> f64 {
    (0..k).fold(1.0, |acc, i| acc * (n - i) as f64 / (i + 1) as f64)
}

/// The chance that `n` cards drawn from `pool` hold at least one of `k`.
fn at_least_one(pool: u32, k: u32, n: u32) -> f64 {
    1.0 - choose(pool - k, n) / choose(pool, n)
}

fn active_is(s: &crate::engine::Session, print: &str) -> bool {
    let top = *s.state().players[0]
        .active
        .as_ref()
        .unwrap()
        .stack
        .last()
        .unwrap();
    s.state().print_of(top) == Some(print)
}

#[test]
fn gwynn_with_two_pokemon_to_discard_is_not_judged_yet() {
    // Two Hariyama in the hand: Gwynn may discard 1 (draw 3) or 2 (draw 6). The map discards
    // the minimum, so it draws 3: 1 − C(50,3)/C(52,3) ≈ 11.3%, where drawing 6 gives
    // 1 − C(50,6)/C(52,6) ≈ 21.9%, the reference's. The count isn't settled by the way (a
    // draw), so the case is named and the reference is inside the range.
    let s = makuhita_stuck(
        &[(GWYNN, 1), (SWITCH, 2), (BLANK_ITEM, 4)],
        &[GWYNN, HARIYAMA, HARIYAMA, BLANK_ITEM, BLANK_ITEM],
        BLANK_ITEM,
    );
    let answer = checked_with(&s, &in_play(RIOLU, Place::Active), &[DISCARD, GWYNN_HOLE]);
    let three = at_least_one(52, 2, 3);
    assert!((answer.floor - three).abs() < 1e-12, "{}", answer.dump);
    let reference = odds_at(
        s.record(),
        s.record().main_line_end(),
        &in_play(RIOLU, Place::Active),
    );
    assert!((reference - at_least_one(52, 2, 6)).abs() < 1e-9, "{reference}");
    assert!(answer.ceiling >= reference - 1e-9, "{}", answer.dump);
    assert_eq!(answer.stop, Stop::NotJudged);
    assert_eq!(ways(&answer), ["Gwynn", "Switch"]);
    assert!(
        answer
            .not_judged
            .iter()
            .any(|c| c.starts_with("Gwynn → p") && c.contains(DISCARD)),
        "{:?}",
        answer.not_judged
    );
}

/// Going second at your first turn: Makuhita Active with no Energy (it can't retreat), Pawniard
/// and Riolu Benched, Switch in the hand.
fn two_benched() -> crate::engine::Session<'static> {
    let list = [
        (MAKUHITA, 1),
        (PAWNIARD, 1),
        (RIOLU, 1),
        (SWITCH, 1),
        (BLANK_ITEM, 4),
    ];
    let opening = [
        MAKUHITA, PAWNIARD, RIOLU, SWITCH, BLANK_ITEM, BLANK_ITEM, BLANK_ITEM,
    ];
    let s = your_turn_1_going_second(decklist(&list), &opening, 2, &[HARIYAMA; 6], BLANK_ITEM);
    as_you_saw_it(&s, 0)
}

#[test]
fn which_energy_pays_the_retreat_cost_is_not_settled_by_the_retreat() {
    // Makuhita Active with two Fighting Energy and a Psychic Energy (one attached each turn),
    // Retreat Cost 2, Riolu Benched: the retreat pays with two Fighting or with a Fighting and
    // the Psychic, two allowed answers the way doesn't ask between. Not a count: two Energy
    // either way. The map pays its fixed answer; the case is named.
    let list = [(MAKUHITA, 1), (RIOLU, 1), (FIGHTING, 2), (PSYCHIC, 1)];
    let opening = [MAKUHITA, RIOLU, FIGHTING, HARIYAMA, HARIYAMA, HARIYAMA, HARIYAMA];
    let mut s = your_turn_1_going_second(decklist(&list), &opening, 1, &[HARIYAMA; 6], HARIYAMA);
    let pk = active(&s);
    attach(&mut s, FIGHTING, pk);
    next_turn(&mut s, PSYCHIC);
    attach(&mut s, PSYCHIC, pk);
    next_turn(&mut s, FIGHTING);
    attach(&mut s, FIGHTING, pk);
    let answer = checked_with(&s, &in_play(RIOLU, Place::Active), &[RETREAT_COST]);
    assert_eq!(answer.floor, 1.0, "{}", answer.dump);
    assert_eq!(ways(&answer), ["retreat"]);
    assert!(
        answer
            .not_judged
            .iter()
            .any(|c| c.starts_with("retreat → p") && c.contains(RETREAT_COST)),
        "{:?}",
        answer.not_judged
    );
}

#[test]
fn switch_to_riolu_is_settled_by_the_way() {
    // The same board for Riolu Active: Riolu is the Benched Pokémon the way takes from, so the
    // choice is settled though it has two options.
    let s = two_benched();
    let answer = checked(&s, &in_play(RIOLU, Place::Active));
    assert_eq!(answer.floor, 1.0, "{}", answer.dump);
    assert!(answer.not_judged.is_empty(), "{:?}", answer.not_judged);
    assert!(active_is(&played(&s, &answer), RIOLU));
}

#[test]
fn gwynn_with_one_pokemon_to_discard_has_no_choice() {
    // One Hariyama: discarded with no choice (ruling 2301), so no choice is named. Gwynn's
    // hole is (#199): a second Pokémon brought to the hand first would draw 6, a line the map
    // doesn't propose, so the ceiling is the goal's at the node (Riolu is on the Bench) where
    // the range was closed.
    let s = makuhita_stuck(
        &[(GWYNN, 1), (SWITCH, 2), (BLANK_ITEM, 4)],
        &[GWYNN, HARIYAMA, BLANK_ITEM, BLANK_ITEM, BLANK_ITEM],
        BLANK_ITEM,
    );
    let answer = checked_with(&s, &in_play(RIOLU, Place::Active), &[GWYNN_HOLE]);
    assert!(
        !answer.not_judged.iter().any(|c| c.contains(DISCARD)),
        "{:?}",
        answer.not_judged
    );
    assert!(
        (answer.floor - at_least_one(52, 2, 3)).abs() < 1e-12,
        "{}",
        answer.dump
    );
    assert_eq!(answer.ceiling, 1.0, "{}", answer.dump);
}

/// Ultra Ball played from a hand of Switch, Riolu and `rest`: paused at its discard of 2.
fn ultra_ball_discard(rest: &[&'static str]) -> (crate::engine::Session<'static>, crate::engine::Choice) {
    let mut opening = vec![MAKUHITA, ULTRA_BALL, SWITCH, RIOLU];
    opening.extend_from_slice(rest);
    let mut list = vec![(MAKUHITA, 1), (ULTRA_BALL, 1), (SWITCH, 1), (RIOLU, 1)];
    for &r in rest {
        match list.iter_mut().find(|(p, _)| *p == r) {
            Some((_, n)) => *n += 1,
            None => list.push((r, 1)),
        }
    }
    let mut s = your_turn_1_going_second(decklist(&list), &opening, 0, &[HARIYAMA; 6], HARIYAMA);
    let card = hand_cards(&s, ULTRA_BALL)[0];
    s.submit(Command::PlayCard { card }).unwrap();
    let Pause::Choice(choice) = s.pause().clone() else {
        panic!("{:?}", s.pause())
    };
    (s, choice)
}

#[test]
fn settled_is_one_allowed_answer_holding_the_picks_the_way_asks_for() {
    // Hand: Switch, Riolu, 3 Blank Items and the turn's Hariyama; Ultra Ball discards 2.
    let (s, choice) = ultra_ball_discard(&[BLANK_ITEM, BLANK_ITEM, BLANK_ITEM]);
    let card = |print: &str| Pick::Card(hand_cards(&s, print)[0]);
    let blanks: Vec<Pick> = hand_cards(&s, BLANK_ITEM).into_iter().map(Pick::Card).collect();
    // Nothing asked: many answers.
    assert!(!settled(&s, &choice, &[]));
    // The way asks for Switch (the discard puts it in the discard pile): one more card of the
    // others, which differ (Riolu, a Blank Item, Hariyama), so not settled.
    assert!(!settled(&s, &choice, &[card(SWITCH)]));
    // Asked for both cards: one answer.
    assert!(settled(&s, &choice, &[card(SWITCH), card(RIOLU)]));
    // Two Blank Items are one answer whichever copies.
    assert!(settled(&s, &choice, &blanks[..2]));
    // Only copies of one print to choose from: one answer.
    let only_blanks = crate::engine::Choice {
        options: blanks.clone(),
        ..choice.clone()
    };
    assert!(settled(&s, &only_blanks, &[]));
    // A count above the minimum is another answer, even of one print.
    let up_to = crate::engine::Choice {
        min: 1,
        max: 2,
        ..only_blanks.clone()
    };
    assert!(!settled(&s, &up_to, &[]));
    assert!(!settled(&s, &up_to, &blanks[..1]));
    // A Pokémon in play is told apart by the card, whatever its print.
    let benched = crate::engine::Choice {
        kind: crate::engine::ChoiceKind::Benched,
        options: vec![Pick::Card(1000), Pick::Card(1001)],
        min: 1,
        max: 1,
        ..choice.clone()
    };
    assert!(!settled(&s, &benched, &[]));
    assert!(settled(&s, &benched, &[Pick::Card(1001)]));
}

#[test]
fn a_search_for_the_wanted_card_names_nothing() {
    // Item Recovery Item (test-only: "Put an Item card from your discard pile into your
    // hand.") with Switch and a Blank Item in the discard pile: two options, and the way asks
    // for Switch, which leaves one answer. Nothing is named.
    let list = [
        (MAKUHITA, 1),
        (RIOLU, 1),
        (SWITCH, 1),
        (ITEM_RECOVERY_ITEM, 1),
        (BLANK_ITEM, 1),
    ];
    let hand = [
        MAKUHITA,
        RIOLU,
        ITEM_RECOVERY_ITEM,
        SWITCH,
        BLANK_ITEM,
        HARIYAMA,
        HARIYAMA,
    ];
    let s = your_turn_1_going_second(decklist(&list), &hand, 1, &[HARIYAMA; 6], HARIYAMA);
    let discarded = [hand_cards(&s, SWITCH)[0], hand_cards(&s, BLANK_ITEM)[0]];
    let s = with_in_discard(&s, &discarded);
    let answer = checked(&s, &in_play(RIOLU, Place::Active));
    assert!(answer.not_judged.is_empty(), "{:?}", answer.not_judged);
    assert_eq!(answer.floor, 1.0, "{}", answer.dump);
    assert_eq!(ways(&answer), ["Item Recovery Item", "Switch"]);
}
