//! A hole counts toward the ceiling (ticket M6c 25, #180; ADR 0009 pillar 8, "The holes list",
//! "No silent dead ends"; ADR 0011; `docs/solver.md`, "The map of ways"). A card of the
//! player's decklist with a word the holes list sorts as not read yet (`map::holes`) may be the
//! line the map can't see, so the root read counts it as a case not judged yet: the ceiling
//! is the goal's ceiling at the node, the floor and every line found are untouched, and the
//! answer names the hole with its card. Each board is checked three ways
//! (`map_active::checked_with`): the floor never above the reference search, never below the
//! site's solver at any thinning level, the ceiling at the reference's odds or above, and the
//! dump naming each way of the line.
//!
//! The cards, from their text: Abra (MEG-54), Basic; Alakazam (MEG-56), Stage 2 from Kadabra.
//! Rare Candy (MEG-125): "Choose 1 of your Basic Pokémon in play. If you have a Stage 2 card in
//! your hand that evolves from that Pokémon, put that card onto the Basic Pokémon to evolve it,
//! skipping the Stage 1. You can't use this card during your first turn or on a Basic Pokémon
//! that was put into play this turn." Lillie's Determination (MEG-119): "Shuffle your hand into
//! your deck. Then, draw 6 cards. If you have exactly 6 Prize cards remaining, draw 8 cards
//! instead." Switch: "Switch your Active Pokémon with 1 of your Benched Pokémon." Makuhita
//! (MEG-72), Basic, Retreat Cost 2, can't retreat with no Energy; Riolu Benched.

use super::can_attack::decklist;
use super::in_play_piece::in_play;
use super::inert::SWITCH;
use super::line_rules::question;
use super::map_active::{checked, checked_with, checked_with_hole_line, ways};
use super::map_draws::makuhita_stuck;
use super::*;
use crate::cards::testing::as_you_saw_it;
use crate::solver::map::{Limits, Stop, WIDTH, map_answer_with};
use crate::solver::{Place, Question, Thinning};

const ABRA: &str = "MEG-54";
const ALAKAZAM: &str = "MEG-56";
const RARE_CANDY: &str = "MEG-125";
const PSYCHIC: &str = "MEE-5";
const LILLIES_DETERMINATION: &str = "MEG-119";
const BISHARP: &str = "PR-SV-112";

fn at_least_one(pool: u32, k: u32, n: u32) -> f64 {
    1.0 - choose(pool - k, n) / choose(pool, n)
}

#[test]
fn rare_candys_skip_of_the_stage_1_is_named_and_the_ceiling_is_the_goals() {
    // Going second at your turn 2: Abra Active since your turn 1, Rare Candy and Alakazam (just
    // drawn) in the hand, no Kadabra in the decklist. Rare Candy makes Abra Alakazam, so the
    // reference gives 100%; the map can't read the skip, finds no line (floor 0), and the hole
    // keeps the ceiling at the goal's: Alakazam is in the hand, so 100%.
    let list = [(ABRA, 4), (ALAKAZAM, 4), (RARE_CANDY, 4), (PSYCHIC, 48)];
    let hand = [ABRA, RARE_CANDY, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC];
    let mut s = your_turn_1_going_second(decklist(&list), &hand, 0, &[PSYCHIC; 6], PSYCHIC);
    next_turn(&mut s, ALAKAZAM);
    let s = as_you_saw_it(&s, 0);
    // The site's solver plays Rare Candy (100%): checked against the ceiling.
    let answer = checked_with_hole_line(
        &s,
        &in_play(ALAKAZAM, Place::Active),
        &[
            "Rare Candy (MEG-125): a Stage 2 from the hand evolving a Basic, skipping the Stage 1",
            // Psychic Draw fires on Alakazam's evolving, a way to a card in the hand (M6c 16).
            "Alakazam's Psychic Draw → p",
        ],
    );
    assert_eq!(answer.floor, 0.0, "{}", answer.dump);
    assert_eq!(answer.ceiling, 1.0, "{}", answer.dump);
    assert!(answer.line.is_empty());
    // The map can't say there is no way: the hole may be one.
    assert_eq!(answer.no_way, None);
    assert_eq!(
        odds_at(
            s.record(),
            s.record().main_line_end(),
            &in_play(ALAKAZAM, Place::Active)
        ),
        1.0
    );
}

#[test]
fn a_draw_that_shuffles_the_hand_back_is_named_and_its_line_keeps_its_odds() {
    // Lillie's Determination shuffles the hand's 5 Bisharp into the deck and, with 6 prizes
    // left, draws 8 of the 51 cards. The 2 Switch are among the 52 unseen cards, prizes face
    // down: j of them in the deck (the rest prized), then at least one in the 8 drawn. The map
    // reads the draw and plays it: the floor is that; the shuffle is the hole, and the ceiling
    // is the goal's at the node (Riolu is on the Bench: 100%).
    let s = makuhita_stuck(
        &[(LILLIES_DETERMINATION, 1), (SWITCH, 2), (BISHARP, 5)],
        &[LILLIES_DETERMINATION, BISHARP, BISHARP, BISHARP, BISHARP],
        BISHARP,
    );
    let answer = checked_with(
        &s,
        &in_play(RIOLU, Place::Active),
        &[
            "Lillie's Determination (MEG-119): the hand shuffled into the deck",
            // Its "instead" amount, named since #199: the ceiling was already the goal's.
            "Lillie's Determination (MEG-119): a draw with an amount under a condition (`instead`)",
        ],
    );
    let closed_form: f64 = (0..=2)
        .map(|j| choose(2, j) * choose(50, 46 - j) / choose(52, 46) * at_least_one(51, j, 8))
        .sum();
    assert!(
        (answer.floor - closed_form).abs() < 1e-12,
        "{} vs {closed_form}\n{}",
        answer.floor,
        answer.dump
    );
    assert_eq!(answer.ceiling, 1.0, "{}", answer.dump);
    assert_eq!(ways(&answer), ["Lillie's Determination", "Switch"]);
    // Run to the end it stops with the case. At the 1 point width the hole spends no
    // positions (valuing can't narrow it): the range stops once the open groups' part is under
    // the width, far inside the budget, with the same ceiling.
    assert_eq!(answer.stop, Stop::NotJudged);
    let at_width = map_answer_with(
        &Question {
            thinning: Thinning::All,
            ..question(s.record(), &in_play(RIOLU, Place::Active))
        },
        Limits {
            width: WIDTH,
            max_positions: 20_000,
            group_ceilings: true,
        },
    )
    .unwrap();
    assert_eq!(at_width.stop, Stop::Width, "{}", at_width.dump);
    assert!(at_width.positions < 100, "{}", at_width.dump);
    assert_eq!(at_width.ceiling, 1.0);
    assert!(at_width.floor <= answer.floor && answer.floor - at_width.floor < WIDTH);
}

#[test]
fn with_no_hole_in_the_decklist_the_range_closes() {
    // Switch in the hand, nothing the catalogue can't read: no case not judged yet, the floor
    // and the ceiling meet at 100% (`checked` refuses any "not judged yet").
    let s = makuhita_stuck(
        &[(SWITCH, 1), (BISHARP, 5)],
        &[SWITCH, BISHARP, BISHARP, BISHARP, BISHARP],
        BISHARP,
    );
    let answer = checked(&s, &in_play(RIOLU, Place::Active));
    assert!(answer.not_judged.is_empty(), "{:?}", answer.not_judged);
    assert_eq!((answer.floor, answer.ceiling), (1.0, 1.0));
    assert_eq!(ways(&answer), ["Switch"]);
}
