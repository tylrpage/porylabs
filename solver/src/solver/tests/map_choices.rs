//! A choice the way doesn't settle (ticket M6c 22, `docs/solver.md`, "The map of ways"). When a
//! play pauses at a choice, the map gives its fixed answer; the choice is settled when it has
//! one allowed answer, or when the way's own pieces ask for picks that leave one (the card the
//! search takes, the card a discard puts in the discard pile, the Pokémon that fits). Since
//! #201 (ADR 0014) a choice not settled among cards not in play is a node of answers: the fixed
//! answer first, the others (one per count of each lookup class) listed one at a time as the
//! ranking reaches them, each a line. Any other choice not settled (among cards in play) is
//! still named, listed in the answer and counted toward its read's ceiling. Each board is
//! checked three ways (`map_active::checked`).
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
use super::map_draws::ENRICHING_ENERGY;
use super::map_draws::{GWYNN, GWYNN_HOLE, makuhita_stuck};
use super::*;
use crate::cards::testing::{
    BLANK_ITEM, DISCARD_DRAW_ITEM, ITEM_RECOVERY_ITEM, as_you_saw_it, in_hand as hand_cards, with_in_discard,
};
use crate::engine::{Command, Pause, Pick};
use crate::solver::Place;
use crate::solver::map::settled;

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
fn gwynn_with_two_pokemon_to_discard_discards_both_and_draws_6() {
    // Two Hariyama in the hand: Gwynn may discard 1 (draw 3) or 2 (draw 6). The first answer
    // is the map's (the minimum, nothing asked), 1 − C(50,3)/C(52,3) ≈ 11.3%; it is below the
    // read's ceiling, so the other answer is listed (ADR 0014): discarding both draws 6, the
    // reference's 1 − C(50,6)/C(52,6) ≈ 21.9%. The choice is no longer named.
    let s = makuhita_stuck(
        &[(GWYNN, 1), (SWITCH, 2), (BLANK_ITEM, 4)],
        &[GWYNN, HARIYAMA, HARIYAMA, BLANK_ITEM, BLANK_ITEM],
        BLANK_ITEM,
    );
    let answer = checked_with(&s, &in_play(RIOLU, Place::Active), &[GWYNN_HOLE]);
    let six = at_least_one(52, 2, 6);
    assert!((answer.floor - six).abs() < 1e-12, "{}", answer.dump);
    let reference = odds_at(
        s.record(),
        s.record().main_line_end(),
        &in_play(RIOLU, Place::Active),
    );
    assert!((reference - six).abs() < 1e-9, "{reference}");
    assert_eq!(ways(&answer), ["Gwynn", "Switch"]);
    assert!(
        !answer.not_judged.iter().any(|c| c.contains(DISCARD)),
        "{:?}",
        answer.not_judged
    );
    assert!(
        answer
            .dump
            .contains("Gwynn: another answer of its choice listed: Hariyama, Hariyama"),
        "{}",
        answer.dump
    );
    // The line discards both.
    let discards = answer.line.iter().flat_map(|p| &p.moves).find_map(|m| match m {
        crate::solver::Move::Choice { picks } => Some(picks.len()),
        _ => None,
    });
    assert_eq!(discards, Some(2), "{:?}", answer.line);
}

#[test]
fn enriching_energy_then_gwynn_drawn_discards_what_draws_most() {
    // The Enriching Energy range board with Gwynn as the second draw (#176, from #173's
    // default 6: map 15.76%, reference 16.54%). Enriching Energy draws 4 of the 52 unseen
    // cards; Gwynn drawn discards the Hariyama drawn with it, up to 2, and draws 3 for each.
    // A group with two Hariyama drawn needs Gwynn's count above the minimum: the floor is the
    // reference's.
    let s = makuhita_stuck(
        &[(ENRICHING_ENERGY, 1), (SWITCH, 2), (GWYNN, 1), (BLANK_ITEM, 5)],
        &[ENRICHING_ENERGY, BLANK_ITEM, BLANK_ITEM, BLANK_ITEM, BLANK_ITEM],
        BLANK_ITEM,
    );
    let goal = in_play(RIOLU, Place::Active);
    let answer = checked_with(&s, &goal, &[GWYNN_HOLE]);
    let reference = odds_at(s.record(), s.record().main_line_end(), &goal);
    assert!((reference - 0.1654).abs() < 5e-5, "{reference}");
    assert!(
        (answer.floor - reference).abs() < 1e-9,
        "{reference}\n{}",
        answer.dump
    );
    assert!(
        !answer.not_judged.iter().any(|c| c.contains(DISCARD)),
        "{:?}",
        answer.not_judged
    );
}

#[test]
fn an_item_whose_draw_reads_its_discards_count_discards_both() {
    // Discard Draw Item (test-only): "Discard up to 2 Pokémon from your hand, and draw 2 cards
    // for each card you discarded in this way." Gwynn's words on an Item (#176's seam: another
    // kind of effect whose later step reads the choice's count). Two Hariyama in the hand: the
    // first answer discards 1 and draws 2; the other count is another answer of the same node,
    // with no rule of its own: discarding both draws 4, the reference's 1 − C(50,4)/C(52,4).
    let s = makuhita_stuck(
        &[(DISCARD_DRAW_ITEM, 1), (SWITCH, 2), (BLANK_ITEM, 4)],
        &[DISCARD_DRAW_ITEM, HARIYAMA, HARIYAMA, BLANK_ITEM, BLANK_ITEM],
        BLANK_ITEM,
    );
    let goal = in_play(RIOLU, Place::Active);
    let answer = checked_with(&s, &goal, &[DISCARD_DRAW_ITEM_HOLE]);
    let four = at_least_one(52, 2, 4);
    assert!((answer.floor - four).abs() < 1e-12, "{}", answer.dump);
    let reference = odds_at(s.record(), s.record().main_line_end(), &goal);
    assert!((reference - four).abs() < 1e-9, "{reference}");
    assert_eq!(ways(&answer), ["Discard Draw Item", "Switch"]);
    assert!(
        !answer.not_judged.iter().any(|c| c.contains(DISCARD)),
        "{:?}",
        answer.not_judged
    );
    assert!(
        answer
            .dump
            .contains("Discard Draw Item: another answer of its choice listed: Hariyama, Hariyama"),
        "{}",
        answer.dump
    );
}

/// Its draw for each card discarded is a hole of the decklist, as Gwynn's is (#199).
const DISCARD_DRAW_ITEM_HOLE: &str =
    "Discard Draw Item (TEST-54): a draw for each card an earlier step discarded";

const LATIAS_EX: &str = "SSP-76";
const PECHARUNT_EX: &str = "SFA-39";
const PRECIOUS_TROLLEY: &str = "SSP-185";

/// Going second at your first turn: Makuhita Active with no Energy (Retreat Cost 2), `benched`
/// Benched, Precious Trolley, Poké Pad and Hariyama in the hand, Poké Pad played first and
/// finding nothing (the prizes are 6 Hariyama), so the deck is seen and the search has no
/// chance step. `deck` in the deck with Hariyama.
fn trolley_board(benched: &[&'static str], deck: &[&'static str]) -> crate::engine::Session<'static> {
    let mut list = vec![(MAKUHITA, 1), (PRECIOUS_TROLLEY, 1), (POKE_PAD, 1)];
    for &card in benched.iter().chain(deck) {
        match list.iter_mut().find(|(p, _)| *p == card) {
            Some((_, n)) => *n += 1,
            None => list.push((card, 1)),
        }
    }
    let mut hand = vec![MAKUHITA];
    hand.extend_from_slice(benched);
    hand.extend([PRECIOUS_TROLLEY, POKE_PAD]);
    while hand.len() < 7 {
        hand.push(HARIYAMA);
    }
    let mut s = your_turn_1_going_second(decklist(&list), &hand, benched.len(), &[HARIYAMA; 6], HARIYAMA);
    let card = hand_cards(&s, POKE_PAD)[0];
    s.submit(Command::PlayCard { card }).unwrap();
    if let Pause::Chance(_) = s.pause() {
        s.call(crate::engine::Outcome::Cards(crate::cards::testing::prints(
            &[HARIYAMA; 6],
        )))
        .unwrap();
    }
    s.answer(&[]).unwrap();
    assert_eq!(s.pause(), &Pause::Commands(0));
    s
}

#[test]
fn precious_trolley_benching_only_latias_ex_reaches_the_ceiling_and_lists_nothing_else() {
    // Precious Trolley: "Search your deck for any number of Basic Pokémon and put them onto
    // your Bench." Latias ex's Skyliner: "Your Basic Pokémon in play have no Retreat Cost."
    // Latias ex, 2 Pawniard and a Makuhita in the deck, Riolu Benched: the first answer takes
    // only Latias ex (what the way's pieces ask for), then the retreat: 100%, the read's
    // ceiling, so no other answer is listed.
    let s = trolley_board(&[RIOLU], &[LATIAS_EX, PAWNIARD, PAWNIARD, MAKUHITA]);
    let answer = checked(&s, &in_play(RIOLU, Place::Active));
    assert_eq!(answer.floor, 1.0, "{}", answer.dump);
    assert_eq!(ways(&answer), ["Precious Trolley", "retreat"]);
    assert!(active_is(&played(&s, &answer), RIOLU));
    assert!(
        !answer.dump.contains("another answer of its choice listed"),
        "{}",
        answer.dump
    );
    // The answers not listed are left in the tree, never taken.
    assert!(answer.dump.contains("another answer of w"), "{}", answer.dump);
}

#[test]
fn precious_trolley_takes_both_basics_when_a_second_is_needed() {
    // The twin: no Latias ex, Pawniard and Pecharunt ex in the deck, nothing Benched, goal
    // "Pawniard is Active". Pecharunt ex's Subjugating Chains switches a Benched Darkness
    // Pokémon (not a Pecharunt ex) into the Active Spot, so it needs both on the Bench, and
    // there is one Precious Trolley: the first answer takes only the one the need being made
    // asks for, and the line taking both is another answer, listed and kept.
    let s = trolley_board(&[], &[PAWNIARD, PECHARUNT_EX, MAKUHITA]);
    let goal = in_play(PAWNIARD, Place::Active);
    // Subjugating Chains as a way to put Makuhita on the Bench (for the retreat's piece) with
    // no Darkness Pokémon Benched is refused: a case not judged yet of its own (#198).
    let answer = checked_with(&s, &goal, &["Subjugating Chains → p"]);
    assert_eq!(answer.floor, 1.0, "{}", answer.dump);
    assert_eq!(
        ways(&answer),
        ["Precious Trolley", "Pecharunt ex's Subjugating Chains"]
    );
    assert!(active_is(&played(&s, &answer), PAWNIARD));
    let taken = answer.line.iter().flat_map(|p| &p.moves).find_map(|m| match m {
        crate::solver::Move::Choice { picks } => Some(picks.len()),
        _ => None,
    });
    assert_eq!(taken, Some(2), "{:?}", answer.line);
    assert!(
        answer.dump.contains("another answer of its choice listed"),
        "{}",
        answer.dump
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
