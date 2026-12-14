//! Draws on the map (ticket M6c 07, `docs/solver.md`, "The map of ways"): the goal "X is
//! Active" on small boards where a card the line needs arrives by a draw. A drawing effect is
//! one way to every piece that wants a card in the hand, whatever gives it (a Supporter, an
//! Ability, an attach trigger); the draw's outcomes are the draw groups keyed by the lookup,
//! and at each the map is read again from the goal. Each board is checked three ways
//! (`map_active::checked`): never above the reference search, never below the site's solver at
//! any thinning level, and the dump naming each way of the line.
//!
//! The cards, from their text: Makuhita (MEG-72), Basic, Retreat Cost 2; Riolu (MEG-76) and
//! Pawniard (PR-SV-111), Basic; Hariyama (MEG-73), Stage 1 from Makuhita, no Rule Box;
//! Bisharp (PR-SV-112), Stage 1 from Pawniard. Switch:
//! "Switch your Active Pokémon with 1 of your Benched Pokémon." Gwynn: "Discard up to 2
//! Pokémon that don't have a Rule Box from your hand, and draw 3 cards for each card you
//! discarded in this way." (with exactly one such Pokémon it is discarded with no choice,
//! TPCi Rules Team 2026-02-19, https://compendium.pokegym.net/ruling/2301/). Draw 4 Supporter
//! (test-only, Lillie's Determination's shape): "Shuffle your hand into your deck. Then, draw 4
//! cards." Draw 2 Pokémon (test-only), Basic: "Once during your turn, you may draw 2 cards."
//! Enriching Energy: "When you attach this card from your hand to a Pokémon, draw 4 cards."
//! Dunsparce (PRE-79), Basic, Retreat Cost 1; Dudunsparce (PRE-80), Stage 1 from Dunsparce,
//! Run Away Draw: "Once during your turn, you may draw 3 cards. If you drew any cards in this
//! way, shuffle this Pokémon and all attached cards into your deck." Ultra Ball: "You can use
//! this card only if you discard 2 other cards from your hand. Search your deck for a Pokémon,
//! reveal it, and put it into your hand. Then, shuffle your deck." The rulebook: when the
//! Active Pokémon leaves play, its player puts a Benched Pokémon into the Active Spot; the 6
//! Prize cards are face down, unseen until taken, so before the player's first look at their
//! deck a card of their unseen cards is as likely to be prized as any other.

use super::can_attack::decklist;
use super::in_play_piece::in_play;
use super::inert::{LUNATONE, SOLROCK, SWITCH, contents};
use super::map_active::{checked, checked_with, checked_with_hole_line, played, ways};
use super::*;
use crate::cards::testing::{
    BLANK_ITEM, DRAW_2_POKEMON, DRAW_4_SUPPORTER, as_you_saw_it, in_hand as hand_cards, with_in_discard,
};
use crate::engine::{Command, Session};
use crate::solver::map::Stop;
use crate::solver::{CardGroup, Place};

pub(super) const GWYNN: &str = "PBL-78";
/// Gwynn's hole, named for a decklist that holds it (the holes list, #199): its draw counts
/// what the discard took, and a line that brings a second Pokémon to the hand first for a
/// bigger draw is never proposed.
pub(super) const GWYNN_HOLE: &str = "Gwynn (PBL-78): a draw for each card an earlier step discarded";
/// Run Away Draw's holes (#199): its `when` (the condition isn't a need), and the cards
/// attached to Dudunsparce shuffled into the deck with it.
pub(super) const RUN_AWAY_DRAW_HOLES: [&str; 2] = [
    "Dudunsparce (PRE-80): the condition of a `when` isn't a need",
    "Dudunsparce (PRE-80): the cards attached to the Pokémon, shuffled into the deck",
];
pub(super) const ENRICHING_ENERGY: &str = "SSP-191";
const DUNSPARCE: &str = "PRE-79";
const DUDUNSPARCE: &str = "PRE-80";
const PAWNIARD: &str = "PR-SV-111";
const PSYCHIC: &str = "MEE-5";
/// Stage 1, evolves from Pawniard.
const BISHARP: &str = "PR-SV-112";

fn choose(n: u32, k: u32) -> f64 {
    if k > n {
        return 0.0;
    }
    (0..k).fold(1.0, |acc, i| acc * (n - i) as f64 / (i + 1) as f64)
}

/// The chance that `n` cards drawn from `pool` hold at least one of `k`.
fn at_least_one(pool: u32, k: u32, n: u32) -> f64 {
    1.0 - choose(pool - k, n) / choose(pool, n)
}

fn assert_odds(answer: &crate::solver::map::MapAnswer, closed_form: f64) {
    assert!(
        (answer.floor - closed_form).abs() < 1e-12,
        "{} vs {closed_form}\n{}",
        answer.floor,
        answer.dump
    );
}

fn active_is(s: &Session, prints: &[&str]) -> bool {
    let top = *s.state().players[0]
        .active
        .as_ref()
        .unwrap()
        .stack
        .last()
        .unwrap();
    s.state().print_of(top).is_some_and(|p| prints.contains(&p))
}

fn riolu_active() -> Goal {
    in_play(RIOLU, Place::Active)
}

/// Going second at your first turn, as you saw it (no prize known): Makuhita Active with no
/// Energy (it can't retreat), Riolu Benched, `hand` in the hand, the turn's draw `draw`; the
/// decklist `list` and Riolu, Makuhita, the rest Hariyama. 52 cards unseen.
pub(super) fn makuhita_stuck(
    list: &[(&'static str, u32)],
    hand: &[&'static str],
    draw: &'static str,
) -> Session<'static> {
    let mut all = vec![(MAKUHITA, 1), (RIOLU, 1)];
    all.extend_from_slice(list);
    let mut opening = vec![MAKUHITA, RIOLU];
    opening.extend_from_slice(hand);
    assert_eq!(opening.len(), 7);
    let s = your_turn_1_going_second(decklist(&all), &opening, 1, &[HARIYAMA; 6], draw);
    as_you_saw_it(&s, 0)
}

#[test]
fn a_supporter_that_draws_3_with_2_switch_in_the_deck() {
    // Gwynn discards the one Hariyama in the hand and draws 3. The 2 Switch are among the 52
    // unseen cards, prizes face down: the 3 drawn are any 3 of the 52, as likely as any other.
    let s = makuhita_stuck(
        &[(GWYNN, 1), (SWITCH, 2), (BLANK_ITEM, 4)],
        &[GWYNN, HARIYAMA, BLANK_ITEM, BLANK_ITEM, BLANK_ITEM],
        BLANK_ITEM,
    );
    let answer = checked_with(&s, &riolu_active(), &[GWYNN_HOLE]);
    assert_odds(&answer, at_least_one(52, 2, 3));
    // Since #199 Gwynn's hole is named: the ceiling is the goal's at the node (Riolu is on
    // the Bench), where the range was closed.
    assert_eq!(answer.ceiling, 1.0, "{}", answer.dump);
    assert_eq!(ways(&answer), ["Gwynn", "Switch"]);
    assert!(active_is(&played(&s, &answer), &[RIOLU]));
    // The draw is one way to the piece Switch in the hand, with nothing grown under it.
    assert!(answer.dump.contains("Gwynn (a draw) → p"), "{}", answer.dump);
    assert!(
        answer.dump.contains("past a chance step, the map read again"),
        "{}",
        answer.dump
    );
}

#[test]
fn a_supporter_that_shuffles_the_hand_back_and_draws_4() {
    // Draw 4 Supporter shuffles the hand's 5 other cards (Bisharp, which nothing in play
    // evolves into, so none can be played first) into the deck: the 46 cards of the deck and
    // the 6 prizes, face down, hold the 2 Switch; then it draws 4 of the 51.
    let s = makuhita_stuck(
        &[(DRAW_4_SUPPORTER, 1), (SWITCH, 2), (BISHARP, 5)],
        &[DRAW_4_SUPPORTER, BISHARP, BISHARP, BISHARP, BISHARP],
        BISHARP,
    );
    let answer = checked_with(&s, &riolu_active(), &["the hand shuffled into the deck"]);
    // j of the 2 Switch in the deck (the rest prized), then at least one in the 4 drawn.
    let closed_form: f64 = (0..=2)
        .map(|j| choose(2, j) * choose(50, 46 - j) / choose(52, 46) * at_least_one(51, j, 4))
        .sum();
    assert_odds(&answer, closed_form);
    assert_eq!(ways(&answer), ["Draw 4 Supporter", "Switch"]);
    assert!(active_is(&played(&s, &answer), &[RIOLU]));
}

#[test]
fn an_ability_that_draws_2() {
    // Draw 2 Pokémon benched from the hand, then its Ability draws 2 of the 52.
    let s = makuhita_stuck(
        &[(DRAW_2_POKEMON, 1), (SWITCH, 2), (BLANK_ITEM, 5)],
        &[DRAW_2_POKEMON, BLANK_ITEM, BLANK_ITEM, BLANK_ITEM, BLANK_ITEM],
        BLANK_ITEM,
    );
    // Switch played to put Makuhita on the Bench (for Hariyama to evolve it there) doesn't
    // say which Benched Pokémon comes up (M6c 22), but it is under the retreat, left open: at
    // each read the line reaches the read's ceiling first (#186).
    let answer = checked(&s, &riolu_active());
    assert_odds(&answer, at_least_one(52, 2, 2));
    assert_eq!(ways(&answer), ["bench", "Draw 2 Pokémon's Draw 2", "Switch"]);
    assert!(active_is(&played(&s, &answer), &[RIOLU]));
}

#[test]
fn an_attach_trigger_that_draws_4() {
    // Enriching Energy attached from the hand (the turn's attachment) draws 4 of the 52. One
    // Colorless Energy doesn't pay Makuhita's Retreat Cost of 2.
    let s = makuhita_stuck(
        &[(ENRICHING_ENERGY, 1), (SWITCH, 2), (BLANK_ITEM, 5)],
        &[ENRICHING_ENERGY, BLANK_ITEM, BLANK_ITEM, BLANK_ITEM, BLANK_ITEM],
        BLANK_ITEM,
    );
    let answer = checked(&s, &riolu_active());
    assert_odds(&answer, at_least_one(52, 2, 4));
    assert_eq!(ways(&answer)[1..], ["Switch"]);
    assert!(answer.line[0].way.contains("Enriching Energy") || answer.line[0].way == "attach an Energy");
    assert!(
        answer.dump.contains("Enriching Energy (a draw) → p"),
        "{}",
        answer.dump
    );
    assert!(active_is(&played(&s, &answer), &[RIOLU]));
}

/// Going first, your turn 2, as you saw it: two Dunsparce in play since your first turn and
/// Riolu Benched; the turn's retreat used (Dunsparce's Retreat Cost is 0) to move the other
/// Dunsparce up, so the Active can't leave the Active Spot by the retreat. With `evolved`,
/// Dudunsparce from the hand evolved the Active this turn. `hand` (4 cards) in the hand
/// besides, and both turns' draws, Psychic Energy.
fn dunsparce_active(evolved: bool, list: &[(&'static str, u32)], hand: &[&'static str]) -> Session<'static> {
    let mut all = vec![(DUNSPARCE, 2), (RIOLU, 1), (PSYCHIC, 6)];
    all.extend_from_slice(list);
    let mut opening = vec![DUNSPARCE, DUNSPARCE, RIOLU];
    opening.extend_from_slice(hand);
    assert_eq!(opening.len(), 7);
    let used: u32 = all.iter().map(|(_, n)| n).sum();
    all.push((HARIYAMA, 60 - used));
    let mut s = your_turn_1(contents(&all), &opening, 2, &[HARIYAMA; 6], PSYCHIC);
    next_turn(&mut s, PSYCHIC);
    let to = s.state().players[0].bench[0].stack[0];
    assert_eq!(s.state().print_of(to), Some(DUNSPARCE));
    s.submit(Command::Retreat { to }).unwrap();
    if evolved {
        let card = hand_cards(&s, DUDUNSPARCE)[0];
        let onto = s.state().players[0].active.as_ref().unwrap().stack[0];
        s.submit(Command::Evolve { card, onto }).unwrap();
    }
    as_you_saw_it(&s, 0)
}

#[test]
fn run_away_draw_by_an_active_dudunsparce_promotes_x_from_the_bench() {
    // Run Away Draw draws 3 and shuffles Dudunsparce into the deck: the Active Spot is empty,
    // and a Benched Pokémon is promoted whatever was drawn: Riolu, the one the way takes from.
    // The draw is still a chance step the engine makes.
    let s = dunsparce_active(
        true,
        &[(DUDUNSPARCE, 1), (BLANK_ITEM, 3)],
        &[DUDUNSPARCE, BLANK_ITEM, BLANK_ITEM, BLANK_ITEM],
    );
    // Run Away Draw's holes are named (#199); the floor is 100%, so the range is unchanged.
    let answer = checked_with(&s, &riolu_active(), &RUN_AWAY_DRAW_HOLES);
    assert_eq!((answer.floor, answer.ceiling), (1.0, 1.0), "{}", answer.dump);
    assert_eq!(ways(&answer), ["Dudunsparce's Run Away Draw"]);
    assert!(active_is(&played(&s, &answer), &[RIOLU]));
    // The rulebook's promotion is a move of the Ability's entry: a Benched Pokémon to the
    // Active Spot, once Dudunsparce leaves it.
    assert!(
        answer
            .dump
            .contains("moves Active Spot → deck; Bench → Active Spot"),
        "{}",
        answer.dump
    );
    assert!(
        answer.dump.contains("Dudunsparce in the Active Spot: holds"),
        "{}",
        answer.dump
    );
}

#[test]
fn dudunsparce_drawn_evolved_and_its_run_away_draw_used() {
    // Gwynn discards the one Hariyama and draws 3 of the unseen cards: the one Dudunsparce is
    // among them with chance 3/U. Then the Active Dunsparce evolves and Run Away Draw promotes
    // Riolu.
    let s = dunsparce_active(
        false,
        &[(DUDUNSPARCE, 1), (GWYNN, 1), (BLANK_ITEM, 2)],
        &[GWYNN, HARIYAMA, BLANK_ITEM, BLANK_ITEM],
    );
    let unseen: u32 = crate::solver::map::unseen_count(&s, 0);
    let holes = [RUN_AWAY_DRAW_HOLES[0], RUN_AWAY_DRAW_HOLES[1], GWYNN_HOLE];
    let answer = checked_with(&s, &riolu_active(), &holes);
    assert_odds(&answer, at_least_one(unseen, 1, 3));
    // Since #199 the holes of Gwynn and Run Away Draw are named: the ceiling is the goal's at
    // the node (Riolu is on the Bench), where the range was closed.
    assert_eq!(answer.ceiling, 1.0, "{}", answer.dump);
    assert_eq!(ways(&answer), ["Gwynn", "evolve", "Dudunsparce's Run Away Draw"]);
    assert!(active_is(&played(&s, &answer), &[RIOLU]));
    // Run Away Draw by a Benched Dudunsparce takes it out of play, which changes nothing about
    // the Active's Retreat Cost: on a copy with it taken out the engine finds the piece no
    // nearer, and no case is named (#181).
    assert!(
        answer
            .dump
            .lines()
            .any(|l| l.contains("Dudunsparce's Run Away Draw → p2 ")
                && l.contains(
                    "moves Bench → deck: dead (on a copy with the way's moves made, p2 is no nearer)"
                )),
        "{}",
        answer.dump
    );
}

fn riolu_or_pawniard_active() -> Goal {
    Goal::InPlay {
        cards: CardGroup {
            names: vec!["Riolu".into(), "Pawniard".into()],
            prints: Vec::new(),
        },
        at_least: 1,
        place: Place::Active,
    }
}

/// Going second at your first turn, as you saw it: Makuhita Active (it can't retreat) and
/// `bench` Makuhita Benched, `hand` in the hand with the turn's draw, Draw 4 Supporter. One
/// Riolu and one Pawniard in the deck, the rest Hariyama.
fn conflict(bench: usize, hand: &[&'static str]) -> Session<'static> {
    let list = [
        (MAKUHITA, 1 + bench as u32),
        (RIOLU, 1),
        (PAWNIARD, 1),
        (ULTRA_BALL, 1),
        (SWITCH, 1),
        (DRAW_4_SUPPORTER, 1),
        (BLANK_ITEM, 3),
    ];
    let mut opening = vec![MAKUHITA; 1 + bench];
    opening.extend_from_slice(hand);
    assert_eq!(opening.len(), 7);
    let s = your_turn_1_going_second(decklist(&list), &opening, bench, &[HARIYAMA; 6], DRAW_4_SUPPORTER);
    as_you_saw_it(&s, 0)
}

#[test]
fn two_ways_that_conflict_over_the_switch_are_each_valued_and_the_better_kept() {
    // Ultra Ball (a search for Riolu or Pawniard, then bench it and Switch) and Draw 4 Supporter
    // (which shuffles the Switch back) conflict: each moves away what the other needs.
    //
    // With Blank Items to discard, Ultra Ball keeps the Switch: it finds one of the two
    // unless both are prized (C(6,2) / C(52,2)), and wins.
    let s = conflict(1, &[ULTRA_BALL, SWITCH, BLANK_ITEM, BLANK_ITEM, BLANK_ITEM]);
    // Ultra Ball's 2 cards discarded: the way doesn't settle them, so they are a node of
    // answers (ADR 0014), one per count of each lookup class (Switch, the Blank Items).
    // Keeping the Switch reaches the read's ceiling first.
    let answer = checked_with(
        &s,
        &riolu_or_pawniard_active(),
        &["the hand shuffled into the deck"],
    );
    assert_odds(&answer, 1.0 - choose(6, 2) / choose(52, 2));
    assert_eq!(ways(&answer), ["Ultra Ball", "bench", "Switch"]);
    assert!(active_is(&played(&s, &answer), &[RIOLU, PAWNIARD]));
    assert!(answer.dump.contains("by w"), "{}", answer.dump);
    assert!(answer.dump.contains("Draw 4 Supporter"), "{}", answer.dump);
    //
    // With only Ultra Ball and the Switch besides it, Ultra Ball must discard the Switch and
    // Draw 4 Supporter: what it finds can't be moved up, so the draw wins.
    let s = conflict(4, &[ULTRA_BALL, SWITCH]);
    // After the draw Ultra Ball's discard has more than one answer: each grouped answer is
    // valued (ADR 0014). With both prized, its search would take nothing where it could take
    // another Pokémon, but that group's own ceiling is 0 (no Riolu or Pawniard left outside
    // the prizes): it is closed, never played (#178).
    let answer = checked_with(
        &s,
        &riolu_or_pawniard_active(),
        &["the hand shuffled into the deck"],
    );
    assert!(
        answer
            .dump
            .contains("Ultra Ball: another answer of its choice listed"),
        "{}",
        answer.dump
    );
    assert!(
        answer.dump.contains("; 1 groups closed by a ceiling of 0"),
        "{}",
        answer.dump
    );
    // Before #178 that case counted toward the ceiling: 1.41% to 1.70%. Since #180 Draw 4
    // Supporter's shuffle of the hand (a hole) counts: the ceiling is the goal's at the node,
    // both Riolu and Pawniard not prized.
    assert!(
        (answer.ceiling - (1.0 - choose(6, 2) / choose(52, 2))).abs() < 1e-12,
        "{}",
        answer.dump
    );
    assert!(answer.floor > 0.0, "{}", answer.dump);
    assert_eq!(ways(&answer)[0], "Draw 4 Supporter", "{}", answer.dump);
    assert!(
        answer.dump.contains("by w") && answer.dump.contains("Ultra Ball"),
        "{}",
        answer.dump
    );
}

/// Night Stretcher: "Put a Pokémon or a Basic Energy card from your discard pile into your
/// hand." Lunatone (MEG-74), Lunar Cycle: "Once during your turn, if you have Solrock in play,
/// you may discard a Basic Fighting Energy card from your hand in order to use this Ability.
/// Draw 3 cards."
const NIGHT_STRETCHER: &str = "ASC-196";

// A missed line of the map (owner, 2026-12-13): Lunar Cycle's cost is read as a move (the
// Energy from the hand to the discard pile) but not as a need of its draw, so no way is
// followed to "a Basic Fighting Energy in the hand" for it. The engine refuses Lunar Cycle
// with no Energy in the hand, and the map answers 0% to 0%, below the reference search and
// the site's solver (both 11.31%). Run with `--ignored` until the cost is a need.
#[test]
#[ignore = "missed line: a way's cost isn't one of its needs yet"]
fn night_stretcher_takes_back_the_energy_lunar_cycle_discards() {
    let s = night_stretcher_board();
    let answer = checked(&s, &riolu_active());
    assert_odds(&answer, at_least_one(52, 2, 3));
    assert_eq!(
        ways(&answer),
        ["Night Stretcher", "Lunatone's Lunar Cycle", "Switch"]
    );
    assert!(active_is(&played(&s, &answer), &[RIOLU]));
}

/// The board above, as the map judges it until a way's cost is one of its needs (#179): Lunar
/// Cycle is proposed with every need of its way holding and refused for its own cost (no Basic
/// Fighting Energy in the hand), a need of the play the map doesn't read. Nothing in the floor;
/// the ceiling is the goal's at the root, at or above the reference search's odds (#198).
#[test]
fn lunar_cycle_refused_for_its_own_cost_is_not_judged_yet() {
    assert_refused_for_its_own_need(&night_stretcher_board());
}

/// The board above, as the map judges it until a way's condition is one of its needs (#179):
/// Lunar Cycle refused for "if you have Solrock in play" (#198).
#[test]
fn lunar_cycle_refused_for_its_own_condition_is_not_judged_yet() {
    assert_refused_for_its_own_need(&solrock_board());
}

/// Lunar Cycle refused for a need of its own: nothing in the floor, the ceiling at or above the
/// reference's odds, the range stopped with cases not judged yet, and the dump naming the play
/// and the reason.
fn assert_refused_for_its_own_need(s: &Session) {
    // The site's solver finds the line the map misses: its odds are checked against the
    // ceiling, as for a hole that is its line.
    let answer = checked_with_hole_line(s, &riolu_active(), &["Lunatone's Lunar Cycle"]);
    assert_eq!(answer.floor, 0.0, "{}", answer.dump);
    assert!(answer.ceiling + 1e-9 >= at_least_one(52, 2, 3), "{}", answer.dump);
    assert_eq!(answer.stop, Stop::NotJudged, "{}", answer.dump);
    assert!(
        answer
            .dump
            .lines()
            .any(|l| l.contains("not judged yet: Lunatone's Lunar Cycle")
                && l.contains("its play can't be made (refused by the engine: ConditionNotMet)")),
        "{}",
        answer.dump
    );
}

/// Makuhita Active with no Energy (it can't retreat); Riolu, Lunatone and Solrock Benched;
/// Night Stretcher in the hand, the one Basic Fighting Energy in the discard pile, 2 Switch
/// among the 52 unseen cards. The only line: Night Stretcher takes the Energy back, Lunar
/// Cycle discards it and draws 3, and a Switch drawn makes Riolu Active.
fn night_stretcher_board() -> Session<'static> {
    let s = your_turn_1_going_second(
        decklist(&[
            (MAKUHITA, 1),
            (RIOLU, 1),
            (LUNATONE, 1),
            (SOLROCK, 1),
            (NIGHT_STRETCHER, 1),
            (FIGHTING, 1),
            (SWITCH, 2),
            (BLANK_ITEM, 2),
        ]),
        &[
            MAKUHITA,
            RIOLU,
            LUNATONE,
            SOLROCK,
            NIGHT_STRETCHER,
            FIGHTING,
            BLANK_ITEM,
        ],
        3,
        &[HARIYAMA; 6],
        BLANK_ITEM,
    );
    let energy = hand_cards(&s, FIGHTING)[0];
    as_you_saw_it(&with_in_discard(&s, &[energy]), 0)
}

// A missed line of the map (owner, 2026-12-13), the condition beside the cost above: "if you
// have Solrock in play" is not a need of Lunar Cycle's draw, so no way is followed to
// "Solrock in play" for it.
#[test]
#[ignore = "missed line: a way's condition isn't one of its needs yet"]
fn solrock_is_benched_for_lunar_cycles_condition() {
    let s = solrock_board();
    let answer = checked(&s, &riolu_active());
    assert_odds(&answer, at_least_one(52, 2, 3));
    assert_eq!(ways(&answer), ["bench", "Lunatone's Lunar Cycle", "Switch"]);
    assert!(active_is(&played(&s, &answer), &[RIOLU]));
}

/// Makuhita Active with no Energy; Riolu and Lunatone Benched; Solrock and a Basic Fighting
/// Energy in the hand, 2 Switch among the 52 unseen cards. The only line: bench Solrock, Lunar
/// Cycle discards the Energy and draws 3, and a Switch drawn makes Riolu Active.
fn solrock_board() -> Session<'static> {
    let s = your_turn_1_going_second(
        decklist(&[
            (MAKUHITA, 1),
            (RIOLU, 1),
            (LUNATONE, 1),
            (SOLROCK, 1),
            (FIGHTING, 1),
            (SWITCH, 2),
            (BLANK_ITEM, 3),
        ]),
        &[
            MAKUHITA, RIOLU, LUNATONE, SOLROCK, FIGHTING, BLANK_ITEM, BLANK_ITEM,
        ],
        2,
        &[HARIYAMA; 6],
        BLANK_ITEM,
    );
    as_you_saw_it(&s, 0)
}
