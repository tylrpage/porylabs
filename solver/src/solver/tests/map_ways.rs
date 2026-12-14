//! A way's unmet piece has ways of its own (ticket M6c 04, `docs/solver.md`, "The map of
//! ways"): the goal "X is Active" on small boards with no draw, where the way to it needs a
//! piece that doesn't hold and the map follows that piece's own ways. One board for each kind
//! of way below, and for each a twin where the way is dead. Each board is checked three ways
//! (`map_active::checked`): never above the reference search, never below the site's solver
//! at any thinning level, and the dump naming each way of the line.
//!
//! The cards, from their text: Makuhita (MEG-72), Basic, Retreat Cost 2; Riolu (MEG-76),
//! Basic; Hariyama (MEG-73), Stage 1, evolves from Makuhita, Retreat Cost 3; Pawniard
//! (PR-SV-111), Basic Darkness. Energy Switch: "Move a Basic Energy from 1 of your Pokémon to
//! another of your Pokémon." Latias ex's Skyliner: "Your Basic Pokémon in play have no Retreat
//! Cost." Pecharunt ex's Subjugating Chains: "Once during your turn, you may switch 1 of your
//! Benched Darkness Pokémon, except any Pecharunt ex, with your Active Pokémon. …" Switch:
//! "Switch your Active Pokémon with 1 of your Benched Pokémon." The rulebook: once a turn an
//! Energy card from the hand may be attached to one of your Pokémon, and the Active may
//! retreat by discarding Energy for its Retreat Cost; a Basic Pokémon may be put onto the
//! Bench (5 spots); a Pokémon can't evolve on the player's first turn or the turn it was put
//! into play.

use super::can_attack::{active, attach, benched, decklist};
use super::in_play_piece::in_play;
use super::inert::SWITCH;
use super::map_active::{checked, checked_with, played, ways};
use super::*;
use crate::engine::{Command, Session};
use crate::solver::Place;

const ENERGY_SWITCH: &str = "MEG-115";
const LATIAS_EX: &str = "SSP-76";
const PECHARUNT_EX: &str = "SFA-39";
const PAWNIARD: &str = "PR-SV-111";
const MIST: &str = "TEF-161"; // a Special Energy

/// Going second, at your first turn: `opening[0]` Active, the next `bench` Benched, the rest in
/// the hand with Hariyama. The deck holds the opening's cards and Hariyama.
fn opening(opening: &[&'static str], bench: usize) -> Session<'static> {
    let mut list: Vec<(&str, u32)> = Vec::new();
    for &p in opening.iter().filter(|&&p| p != HARIYAMA) {
        match list.iter_mut().find(|(q, _)| *q == p) {
            Some((_, n)) => *n += 1,
            None => list.push((p, 1)),
        }
    }
    let mut hand = opening.to_vec();
    while hand.len() < 7 {
        hand.push(HARIYAMA);
    }
    your_turn_1_going_second(decklist(&list), &hand, bench, &[HARIYAMA; 6], HARIYAMA)
}

fn active_is(s: &Session, print: &str) -> bool {
    let top = *s.state().players[0]
        .active
        .as_ref()
        .unwrap()
        .stack
        .last()
        .unwrap();
    s.state().print_of(top) == Some(print)
}

fn riolu_active() -> Goal {
    in_play(RIOLU, Place::Active)
}

/// Makuhita Active with a Fighting Energy from turn 1, Riolu Benched, at your turn 2 with a
/// Fighting Energy in the hand and `hand`.
fn one_energy_short(hand: &[&'static str]) -> Session<'static> {
    let mut cards = vec![MAKUHITA, RIOLU, FIGHTING, FIGHTING];
    cards.extend_from_slice(hand);
    let mut s = opening(&cards, 1);
    let pk = active(&s);
    attach(&mut s, FIGHTING, pk);
    next_turn(&mut s, HARIYAMA);
    s
}

#[test]
fn the_retreat_short_of_its_cost_is_paid_by_the_turns_attachment() {
    let s = one_energy_short(&[]);
    let answer = checked(&s, &riolu_active());
    assert_eq!(answer.floor, 1.0);
    assert_eq!(ways(&answer), ["attach an Energy", "retreat"]);
    assert!(active_is(&played(&s, &answer), RIOLU));
}

#[test]
fn with_the_attachment_already_made_the_retreat_short_of_its_cost_is_dead() {
    let mut s = one_energy_short(&[]);
    let riolu = benched(&s, 0);
    attach(&mut s, FIGHTING, riolu);
    let answer = checked(&s, &riolu_active());
    assert_eq!(answer.floor, 0.0);
    assert_eq!(answer.no_way.as_deref(), Some("Riolu in the Active Spot"));
    assert!(
        answer
            .dump
            .contains("the Energy attachment not used this turn: doesn't hold, never again this turn"),
        "{}",
        answer.dump
    );
}

/// Makuhita Active with a Fighting Energy, Riolu Benched with `on_riolu` attached this turn
/// (the attachment used), Energy Switch in the hand.
fn energy_switch_board(on_riolu: &'static str) -> Session<'static> {
    let mut s = one_energy_short(&[ENERGY_SWITCH, on_riolu]);
    let riolu = benched(&s, 0);
    attach(&mut s, on_riolu, riolu);
    s
}

/// Energy Switch's hole, named for a decklist that holds it (the holes list, #199): a card
/// moved between two Benched Pokémon.
const ENERGY_SWITCH_HOLE: &str = "Energy Switch (MEG-115): a card moved between two Benched Pokémon";

#[test]
fn energy_switch_moves_a_basic_energy_onto_the_active_to_pay_the_retreat() {
    let s = energy_switch_board(FIGHTING);
    let answer = checked_with(&s, &riolu_active(), &[ENERGY_SWITCH_HOLE]);
    assert_eq!((answer.floor, answer.ceiling), (1.0, 1.0));
    assert_eq!(ways(&answer), ["Energy Switch", "retreat"]);
    assert!(active_is(&played(&s, &answer), RIOLU));
}

#[test]
fn with_only_a_special_energy_on_the_bench_energy_switch_is_dead() {
    let s = energy_switch_board(MIST);
    let answer = checked_with(&s, &riolu_active(), &[ENERGY_SWITCH_HOLE]);
    assert_eq!(answer.floor, 0.0);
    // Since #199 Energy Switch's hole is named: the ceiling is the goal's at the node (Riolu
    // is on the Bench), where it was 0%.
    assert_eq!(answer.ceiling, 1.0, "{}", answer.dump);
    assert!(answer.dump.contains("Energy Switch → p2"), "{}", answer.dump);
}

#[test]
fn the_attachment_and_energy_switch_together_pay_a_retreat_cost_of_two() {
    // Makuhita Active with no Energy, Riolu Benched with a Fighting Energy from turn 1, at turn
    // 2 with a Fighting Energy and Energy Switch in the hand.
    let mut s = opening(&[MAKUHITA, RIOLU, FIGHTING, FIGHTING, ENERGY_SWITCH], 1);
    let riolu = benched(&s, 0);
    attach(&mut s, FIGHTING, riolu);
    next_turn(&mut s, HARIYAMA);
    let answer = checked_with(&s, &riolu_active(), &[ENERGY_SWITCH_HOLE]);
    assert_eq!((answer.floor, answer.ceiling), (1.0, 1.0));
    assert_eq!(ways(&answer), ["attach an Energy", "Energy Switch", "retreat"]);
    assert!(active_is(&played(&s, &answer), RIOLU));
}

#[test]
fn benching_latias_ex_makes_a_basic_actives_retreat_free() {
    let s = opening(&[MAKUHITA, RIOLU, LATIAS_EX], 1);
    let answer = checked(&s, &riolu_active());
    assert_eq!(answer.floor, 1.0);
    // Benching Latias ex is a way to the Retreat Cost paid because the engine, on a copy of
    // the position with it on the Bench, finds Makuhita's cost paid. Its card file is read
    // only for the word `retreat_cost(…)`, which makes it a card to try (M6c 14), never for
    // what it does.
    assert_eq!(ways(&answer), ["bench", "retreat"]);
    assert!(active_is(&played(&s, &answer), RIOLU));
}

#[test]
fn with_the_bench_full_latias_ex_cant_be_benched() {
    let s = opening(
        &[MAKUHITA, RIOLU, MAKUHITA, MAKUHITA, MAKUHITA, MAKUHITA, LATIAS_EX],
        5,
    );
    let answer = checked_with(&s, &riolu_active(), &["a Bench spot free"]);
    assert_eq!(answer.floor, 0.0);
    assert!(
        answer
            .dump
            .contains("a Bench spot free: doesn't hold, not judged yet"),
        "{}",
        answer.dump
    );
}

#[test]
fn latias_ex_does_nothing_for_an_evolved_active() {
    // Hariyama (Stage 1) Active, evolved from Makuhita at turn 2; Latias ex in the hand.
    let mut s = opening(&[MAKUHITA, RIOLU, LATIAS_EX, HARIYAMA], 1);
    next_turn(&mut s, HARIYAMA);
    let card = crate::cards::testing::in_hand(&s, HARIYAMA)[0];
    let onto = active(&s);
    s.submit(Command::Evolve { card, onto }).unwrap();
    let answer = checked(&s, &riolu_active());
    assert_eq!(answer.floor, 0.0);
    // The engine, on a copy with Latias ex benched, finds the cost no lower.
    assert!(
        answer
            .dump
            .contains("on a copy with the way's moves made, p2 is no nearer"),
        "{}",
        answer.dump
    );
}

fn pawniard_active() -> Goal {
    in_play(PAWNIARD, Place::Active)
}

#[test]
fn subjugating_chains_switches_a_benched_darkness_pokemon_up() {
    let s = opening(&[MAKUHITA, PECHARUNT_EX, PAWNIARD], 2);
    let answer = checked(&s, &pawniard_active());
    assert_eq!(answer.floor, 1.0);
    assert_eq!(ways(&answer), ["Pecharunt ex's Subjugating Chains"]);
    assert!(active_is(&played(&s, &answer), PAWNIARD));
}

#[test]
fn a_darkness_pokemon_in_the_hand_is_benched_then_switched_up_by_subjugating_chains() {
    let s = opening(&[MAKUHITA, PECHARUNT_EX, PAWNIARD], 1);
    let answer = checked(&s, &pawniard_active());
    assert_eq!(answer.floor, 1.0);
    assert_eq!(ways(&answer), ["bench", "Pecharunt ex's Subjugating Chains"]);
    assert!(active_is(&played(&s, &answer), PAWNIARD));
}

#[test]
fn pecharunt_ex_in_the_hand_is_benched_to_use_subjugating_chains() {
    let s = opening(&[MAKUHITA, PAWNIARD, PECHARUNT_EX], 1);
    let answer = checked(&s, &pawniard_active());
    assert_eq!(answer.floor, 1.0);
    assert_eq!(ways(&answer), ["bench", "Pecharunt ex's Subjugating Chains"]);
    assert!(active_is(&played(&s, &answer), PAWNIARD));
}

#[test]
fn subjugating_chains_is_no_way_for_a_pokemon_not_passing_its_filter() {
    let s = opening(&[MAKUHITA, PECHARUNT_EX, RIOLU], 2);
    // Subjugating Chains as the way to Makuhita on the Bench (from the Active Spot) is refused
    // for its own text, with no Benched Darkness Pokémon to switch in: a need of the play the
    // map doesn't read yet (#179), so a case not judged yet (#198), and the answer names no
    // piece as having no way.
    let answer = checked_with(&s, &riolu_active(), &["Pecharunt ex's Subjugating Chains"]);
    assert_eq!(answer.floor, 0.0);
    assert!(
        answer.dump.contains("refused by the engine: WouldHaveNoEffect"),
        "{}",
        answer.dump
    );
    assert_eq!(answer.no_way, None);
    // Riolu passing its filter on the Bench has no way. (The goal still has an unmet way on
    // the map: Makuhita evolved on the Bench, once moved there, is judged by the engine only
    // then, so no piece is named.)
    assert!(
        answer
            .dump
            .contains("Riolu passing [Pokemon, OfType(Darkness), NotNamed(\"Pecharunt ex\")] on the Bench: doesn't hold, no way"),
        "{}",
        answer.dump
    );
}

#[test]
fn subjugating_chains_is_never_a_way_for_pecharunt_ex_itself() {
    let s = opening(&[MAKUHITA, PECHARUNT_EX, PAWNIARD], 2);
    let answer = checked(&s, &in_play(PECHARUNT_EX, Place::Active));
    assert_eq!(answer.floor, 0.0);
    assert!(
        answer
            .dump
            .contains("Pecharunt ex passing [Pokemon, OfType(Darkness), NotNamed(\"Pecharunt ex\")] on the Bench: doesn't hold, no way"),
        "{}",
        answer.dump
    );
}

fn hariyama_active() -> Goal {
    in_play(HARIYAMA, Place::Active)
}

#[test]
fn x_evolved_on_the_bench_then_moved_up_when_the_goal_names_the_evolved_pokemon() {
    // Riolu Active, Makuhita Benched since turn 1, at turn 2 with Hariyama and Switch.
    let mut s = opening(&[RIOLU, MAKUHITA, SWITCH, HARIYAMA], 1);
    next_turn(&mut s, HARIYAMA);
    let answer = checked(&s, &hariyama_active());
    assert_eq!(answer.floor, 1.0);
    let mut line = ways(&answer);
    line.sort();
    assert_eq!(line, ["Switch", "evolve"]);
    // Both orders are lines: Switch Makuhita up then evolve it in the Active Spot, and evolve
    // on the Bench then Switch. Each way to the goal has one need not holding; the evolve
    // comes first in the map's order, so it is followed first (#186), reaching Makuhita Active
    // by Switch, and makes the goal: Switch to the goal is left open.
    assert!(
        answer.dump.contains("Switch, evolve: makes it"),
        "{}",
        answer.dump
    );
    assert!(
        answer
            .dump
            .contains("OPEN WAY  w22 Switch at the node: not followed"),
        "{}",
        answer.dump
    );
    assert!(active_is(&played(&s, &answer), HARIYAMA));
}

#[test]
fn a_pokemon_put_on_the_bench_this_turn_cant_evolve_to_be_moved_up() {
    // As above, but Makuhita is benched from the hand this turn.
    let mut s = opening(&[RIOLU, SWITCH, MAKUHITA, HARIYAMA], 0);
    next_turn(&mut s, HARIYAMA);
    let card = crate::cards::testing::in_hand(&s, MAKUHITA)[0];
    s.submit(Command::PlayBasic { card }).unwrap();
    // Evolving it has every need of its way holding (Hariyama in the hand, Makuhita on the
    // Bench), but by the rulebook the Pokémon evolved has been in play since the turn began: a
    // need of the play the map doesn't read yet (#179), so a case not judged yet (#198).
    let answer = checked_with(&s, &hariyama_active(), &["evolve → "]);
    assert_eq!(answer.floor, 0.0);
    assert!(
        answer.dump.contains("refused by the engine: PutIntoPlayThisTurn"),
        "{}",
        answer.dump
    );
    assert_eq!(answer.no_way, None);
}

/// The same card by every route (ticket M6c 17, ADR 0009): going second at your first turn,
/// as you saw it (no prize known). Makuhita Active with no Energy (Retreat Cost 2), Riolu
/// Benched, `hand` in the hand with Hariyama (and the turn's draw, `draw`). Latias ex is only
/// in the deck, with 4 Pawniard (Basic, which do nothing for the retreat); the rest of the 60
/// Hariyama. 52 cards unseen, 6 of them prized.
fn latias_ex_in_the_deck(
    list: &[(&'static str, u32)],
    hand: &[&'static str],
    draw: &'static str,
) -> Session<'static> {
    let mut all = vec![(MAKUHITA, 1), (RIOLU, 1), (PAWNIARD, 4), (LATIAS_EX, 1)];
    all.extend_from_slice(list);
    let mut opening = vec![MAKUHITA, RIOLU];
    opening.extend_from_slice(hand);
    while opening.len() < 7 {
        opening.push(HARIYAMA);
    }
    let s = your_turn_1_going_second(decklist(&all), &opening, 1, &[HARIYAMA; 6], draw);
    crate::cards::testing::as_you_saw_it(&s, 0)
}

const PRECIOUS_TROLLEY: &str = "SSP-185";

/// The case an answer filling the Bench meets: the bench's way to a free spot.
const BENCH_FULL: &str = "a Bench spot free: no way to it is grown yet";

fn assert_odds(answer: &crate::solver::map::MapAnswer, closed_form: f64) {
    assert!(
        (answer.floor - closed_form).abs() < 1e-12,
        "{} vs {closed_form}\n{}",
        answer.floor,
        answer.dump
    );
}

/// Precious Trolley (SSP-185: "Search your deck for any number of Basic Pokémon and put them
/// onto your Bench.") benches Latias ex straight from the deck. Its way to the Retreat Cost paid
/// is judged by Latias ex's print on a copy with it on the Bench (Skyliner: "Your Basic Pokémon
/// in play have no Retreat Cost."), as if it were in the hand. The search is the first look at
/// the deck, so it finds Latias ex unless it is prized: 1 - 6/52. It picks Latias ex over the
/// Pawniard.
#[test]
fn a_search_benching_latias_ex_from_the_deck_is_judged_by_its_card() {
    let s = latias_ex_in_the_deck(&[(PRECIOUS_TROLLEY, 1)], &[PRECIOUS_TROLLEY], HARIYAMA);
    // Precious Trolley may bench any number of Basic Pokémon: it takes Latias ex, and the
    // other answers are listed where that line is below the ceiling (ADR 0014: Latias ex
    // prized). Those benching four Pawniard fill the Bench, where the bench's way to its free
    // spot is a case not judged yet (`Piece::not_grown`).
    let answer = checked_with(&s, &riolu_active(), &[BENCH_FULL]);
    assert_odds(&answer, 1.0 - 6.0 / 52.0);
    assert_eq!(ways(&answer), ["Precious Trolley", "retreat"]);
    assert!(active_is(&played(&s, &answer), RIOLU));
    assert!(
        !answer.not_judged.iter().any(|c| c.contains("doesn't settle")),
        "{:?}",
        answer.not_judged
    );
}

/// Ultra Ball ("You can use this card only if you discard 2 other cards from your hand. Search
/// your deck for a Pokémon, reveal it, and put it into your hand.") then the bench: the same
/// judgment of Latias ex, so the search picks it, and the same odds.
#[test]
fn a_search_to_the_hand_then_the_bench_gives_latias_ex_the_same_judgment() {
    let s = latias_ex_in_the_deck(&[(ULTRA_BALL, 1)], &[ULTRA_BALL], HARIYAMA);
    // With Latias ex prized, the search takes nothing, and taking a Pawniard is another
    // answer, listed and valued (ADR 0014): the range closes at the reference.
    let answer = checked(&s, &riolu_active());
    assert_odds(&answer, 1.0 - 6.0 / 52.0);
    assert_eq!(answer.ceiling, answer.floor, "{}", answer.dump);
    assert_eq!(ways(&answer), ["Ultra Ball", "bench", "retreat"]);
    assert!(active_is(&played(&s, &answer), RIOLU));
}

/// Gwynn (PBL-78) discards the one Hariyama in the hand and draws 3: Latias ex is drawn when it
/// is one of the 3 of the 52 unseen cards, 3/52. The way benching it is alive under the draw.
#[test]
fn a_draw_brings_latias_ex_to_the_hand_and_its_way_is_alive_under_it() {
    const GWYNN: &str = "PBL-78";
    let s = latias_ex_in_the_deck(
        &[(GWYNN, 1), (crate::cards::testing::BLANK_ITEM, 4)],
        &[
            GWYNN,
            HARIYAMA,
            crate::cards::testing::BLANK_ITEM,
            crate::cards::testing::BLANK_ITEM,
            crate::cards::testing::BLANK_ITEM,
        ],
        crate::cards::testing::BLANK_ITEM,
    );
    let answer = checked_with(&s, &riolu_active(), &[super::map_draws::GWYNN_HOLE]);
    assert_odds(&answer, 3.0 / 52.0);
    // Since #199 Gwynn's hole is named: the ceiling is the goal's at the node (Riolu is on
    // the Bench), where the range was closed.
    assert_eq!(answer.ceiling, 1.0, "{}", answer.dump);
    assert_eq!(ways(&answer), ["Gwynn", "bench", "retreat"]);
    assert!(active_is(&played(&s, &answer), RIOLU));
}

/// With no search or draw, Latias ex in the deck can't reach the Bench: no line, and the bench's
/// need (a Basic Pokémon in the hand) doesn't hold and has no way. Nothing is "not judged yet".
#[test]
fn latias_ex_in_the_deck_with_no_search_or_draw_left_is_no_line() {
    let s = latias_ex_in_the_deck(&[], &[], HARIYAMA);
    let answer = checked(&s, &riolu_active());
    assert_eq!(answer.floor, 0.0);
    assert_eq!(answer.ceiling, 0.0);
    assert_eq!(answer.line, []);
    assert!(answer.not_judged.is_empty(), "{:?}", answer.not_judged);
    assert!(
        answer
            .dump
            .contains("passing [Pokemon, Stage(Basic)] in the hand: doesn't hold, no way"),
        "{}",
        answer.dump
    );
}

/// Ways to a piece the engine judges are proposed by DSL word (ticket M6c 14): a card is tried
/// on a copy of the position only when its card file has a word that can change the piece
/// (for the Retreat Cost paid, a continuous `retreat_cost(…)`), or the put reaches what the
/// piece reads (the Active Pokémon) or covers or replaces a card with such a word. Going
/// second at your first turn, Makuhita Active with no Energy (Retreat Cost 2), Riolu Benched;
/// `hand` in the hand with Blank Items (the turn's draw one too); the rest of the 60 and the
/// prizes Blank Items, so no Hariyama could evolve the Active (that put reaches the Active, so
/// it is tried). `deck` adds cards to the decklist.
pub(super) fn by_word(deck: &[(&'static str, u32)], hand: &[&'static str]) -> Session<'static> {
    const BLANK: &str = crate::cards::testing::BLANK_ITEM;
    let mut all = vec![(MAKUHITA, 1), (RIOLU, 1), (BLANK, 6)];
    for &(p, n) in deck {
        match all.iter_mut().find(|(q, _)| *q == p) {
            Some((_, m)) => *m += n,
            None => all.push((p, n)),
        }
    }
    let mut opening = vec![MAKUHITA, RIOLU];
    opening.extend_from_slice(hand);
    while opening.len() < 7 {
        opening.push(BLANK);
    }
    let used: u32 = all.iter().map(|(_, n)| n).sum();
    all[2].1 += 60 - used;
    let s = your_turn_1_going_second(decklist(&all), &opening, 1, &[BLANK; 6], BLANK);
    crate::cards::testing::as_you_saw_it(&s, 0)
}

/// The prints tried on a copy while the map answers the goal on the board.
pub(super) fn tried_on_a_copy(
    s: &Session<'static>,
    not_judged: &[&str],
) -> (crate::solver::map::MapAnswer, Vec<String>) {
    crate::solver::map::take_copied();
    let answer = checked_with(s, &riolu_active(), not_judged);
    let mut tried = crate::solver::map::take_copied();
    tried.sort();
    tried.dedup();
    (answer, tried)
}

#[test]
fn with_makuhita_and_riolu_in_the_hand_beside_latias_ex_only_latias_ex_is_tried_on_a_copy() {
    let s = by_word(
        &[(LATIAS_EX, 1), (MAKUHITA, 1), (RIOLU, 1)],
        &[MAKUHITA, RIOLU, LATIAS_EX],
    );
    let (answer, tried) = tried_on_a_copy(&s, &[]);
    assert_eq!(answer.floor, 1.0);
    assert_eq!(ways(&answer), ["bench", "retreat"]);
    assert!(active_is(&played(&s, &answer), RIOLU));
    assert_eq!(tried, [LATIAS_EX]);
}

/// Precious Trolley benches from the deck: Latias ex there is a candidate by its word and
/// judged (1 - 6/52, as in `a_search_benching_latias_ex_from_the_deck_is_judged_by_its_card`);
/// Makuhita and Pawniard in the deck are never tried.
#[test]
fn a_candidate_in_the_deck_is_taken_by_its_word_and_makuhita_there_is_not_tried() {
    let s = by_word(
        &[
            (LATIAS_EX, 1),
            (MAKUHITA, 1),
            (PAWNIARD, 4),
            (PRECIOUS_TROLLEY, 1),
        ],
        &[PRECIOUS_TROLLEY],
    );
    // Precious Trolley may bench any number of Basic Pokémon: more than Latias ex is another
    // answer, listed where Latias ex is prized (ADR 0014); four Pawniard fill the Bench (a
    // case not judged yet).
    let (answer, tried) = tried_on_a_copy(&s, &[BENCH_FULL]);
    assert_odds(&answer, 1.0 - 6.0 / 52.0);
    assert_eq!(ways(&answer), ["Precious Trolley", "retreat"]);
    assert_eq!(tried, [LATIAS_EX]);
}
