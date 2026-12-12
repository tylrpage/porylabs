//! The answer is a range (ticket M6c 08, ADR 0011, `docs/solver.md`, "The map of ways"): the
//! floor counts each draw group not valued for nothing, the ceiling for the most it could give;
//! one ranking values the groups by the chance of reaching them times the gap there; it stops
//! at the width or the position budget and says which, with what it left out. Every board of
//! the earlier tickets, run to the end, has its floor and ceiling meet (`map_active::checked`).
//!
//! The cards, from their text (see also `map_draws.rs`): Gwynn: "Discard up to 2 Pokémon that
//! don't have a Rule Box from your hand, and draw 3 cards for each card you discarded in this
//! way." Enriching Energy: "When you attach this card from your hand to a Pokémon, draw 4
//! cards." Draw 2 Pokémon (test-only), Basic: "Once during your turn, you may draw 2 cards."
//! Switch: "Switch your Active Pokémon with 1 of your Benched Pokémon." Makuhita, Retreat Cost
//! 2, can't retreat with no Energy; Riolu Benched.

use super::can_attack::decklist;
use super::in_play_piece::in_play;
use super::inert::SWITCH;
use super::line_rules::question;
use super::map_active::{checked, checked_with, played};
use super::map_draws::{ENRICHING_ENERGY, GWYNN, makuhita_stuck};
use super::*;
use crate::cards::testing::{BLANK_ITEM, DRAW_2_POKEMON, as_you_saw_it, in_hand as hand_cards};
use crate::engine::{Command, Outcome, Pause, Session};
use crate::solver::map::{Limits, MapAnswer, Stop, map_answer_with};
use crate::solver::{Place, Question, Thinning};

fn riolu_active() -> Goal {
    in_play(RIOLU, Place::Active)
}

fn range(s: &Session, width: f64, max_positions: u64) -> MapAnswer {
    let record = s.record();
    let goal = riolu_active();
    map_answer_with(
        &Question {
            thinning: Thinning::All,
            ..question(record, &goal)
        },
        Limits {
            width,
            max_positions,
            group_ceilings: true,
        },
    )
    .unwrap()
}

fn reference(s: &Session) -> f64 {
    odds_at(s.record(), s.record().main_line_end(), &riolu_active())
}

/// The reference's odds inside the range.
fn inside(answer: &MapAnswer, reference: f64) {
    assert!(
        answer.floor <= reference + 1e-9 && reference <= answer.ceiling + 1e-9,
        "{reference} outside {}..{}\n{}",
        answer.floor,
        answer.ceiling,
        answer.dump
    );
}

/// Enriching Energy attached draws 4 of the 52 unseen cards (prizes face down); 2 Switch and
/// a Draw 2 Pokémon among them: a Draw 2 Pokémon drawn is benched and draws 2 more. Some
/// dozens of draw groups over two chance steps.
fn enriching_energy_board() -> Session<'static> {
    makuhita_stuck(
        &[
            (ENRICHING_ENERGY, 1),
            (SWITCH, 2),
            (DRAW_2_POKEMON, 1),
            (BLANK_ITEM, 5),
        ],
        &[ENRICHING_ENERGY, BLANK_ITEM, BLANK_ITEM, BLANK_ITEM, BLANK_ITEM],
        BLANK_ITEM,
    )
}

#[test]
fn the_likelier_group_is_valued_first() {
    // Gwynn discards the one Hariyama and draws 3 of the 52 unseen cards, one of them Switch:
    // two groups, "Switch drawn" (3/52, worth 100%: Switch is played) and the other cards
    // (49/52, worth 0%: no way is left). The other cards come last in the chance's order, so
    // only the ranking puts them first.
    let s = makuhita_stuck(
        &[(GWYNN, 1), (SWITCH, 1), (BLANK_ITEM, 4)],
        &[GWYNN, HARIYAMA, BLANK_ITEM, BLANK_ITEM, BLANK_ITEM],
        BLANK_ITEM,
    );
    let drawn = 3.0 / 52.0;
    let full = checked(&s, &riolu_active());
    assert!((full.floor - drawn).abs() < 1e-12, "{}", full.dump);
    // The map read once, no group valued: 0% to 100%, both groups left out.
    let none = range(&s, 0.0, 0);
    assert_eq!(none.stop, Stop::Budget);
    assert_eq!((none.floor, none.ceiling), (0.0, 1.0), "{}", none.dump);
    assert_eq!(none.left_out.len(), 1);
    assert_eq!(none.left_out[0].line, "Gwynn");
    assert_eq!(none.left_out[0].groups, 2);
    // One group more: the likelier one, worth nothing, so the ceiling falls to the other's
    // chance and only it is left out.
    let one = range(&s, 0.0, none.positions + 1);
    assert_eq!(one.stop, Stop::Budget);
    assert_eq!(one.floor, 0.0, "{}", one.dump);
    assert!((one.ceiling - drawn).abs() < 1e-12, "{}", one.dump);
    assert_eq!(one.left_out.len(), 1);
    assert_eq!(one.left_out[0].groups, 1);
    assert!((one.left_out[0].chance - drawn).abs() < 1e-12);
    assert!(
        one.dump.contains("STOPPED  at the position budget"),
        "{}",
        one.dump
    );
    assert!(one.dump.contains("LEFT OUT  Gwynn: 1 groups"), "{}", one.dump);
    inside(&one, reference(&s));
}

#[test]
fn a_board_stopped_early_holds_the_reference_inside_its_range() {
    let s = enriching_energy_board();
    let reference = reference(&s);
    // Switch played to put Makuhita on the Bench doesn't say who comes up (M6c 22).
    let full = checked_with(
        &s,
        &riolu_active(),
        &["a choice the way doesn't settle (which Benched Pokémon)"],
    );
    assert!((full.floor - reference).abs() < 1e-9, "{}", full.dump);
    // A small budget: stopped there, the reference inside.
    let small = range(&s, 0.0, 20);
    assert_eq!(small.stop, Stop::Budget);
    assert!(small.ceiling > small.floor);
    assert!(!small.left_out.is_empty());
    inside(&small, reference);
    // The width of 1 point: stopped narrower than it, before the end, the reference inside.
    let narrow = range(&s, 0.01, u64::MAX);
    assert_eq!(narrow.stop, Stop::Width, "{}", narrow.dump);
    // Narrower than it: the full run's floor and ceiling meet (since M6c 21 no case of the
    // board is not judged yet).
    assert_eq!(full.floor, full.ceiling, "{}", full.dump);
    assert!(narrow.ceiling - narrow.floor < 0.01);
    assert!(narrow.positions < full.positions);
    inside(&narrow, reference);
    // A wider width stops in fewer positions.
    let wide = range(&s, 0.05, u64::MAX);
    assert_eq!(wide.stop, Stop::Width);
    assert!(
        wide.positions < narrow.positions,
        "{} vs {}",
        wide.positions,
        narrow.positions
    );
    inside(&wide, reference);
    // The line kept at a stop is a real line: played out, the goal holds at its end.
    assert!(!narrow.line.is_empty());
    let at = played(&s, &narrow);
    let top = *at.state().players[0]
        .active
        .as_ref()
        .unwrap()
        .stack
        .last()
        .unwrap();
    assert_eq!(at.state().print_of(top), Some(RIOLU));
}

#[test]
fn the_range_only_narrows_as_the_budget_grows() {
    let s = enriching_energy_board();
    let reference = reference(&s);
    let full = range(&s, 0.0, u64::MAX);
    let first = range(&s, 0.0, 0).positions;
    let mut last = (0.0, 1.0);
    for budget in first..=full.positions {
        let at = range(&s, 0.0, budget);
        assert!(
            at.floor >= last.0 - 1e-12,
            "floor fell at {budget}: {} < {}",
            at.floor,
            last.0
        );
        assert!(
            at.ceiling <= last.1 + 1e-12,
            "ceiling rose at {budget}: {} > {}",
            at.ceiling,
            last.1
        );
        inside(&at, reference);
        last = (at.floor, at.ceiling);
    }
    assert!((last.0 - full.floor).abs() < 1e-12 && (last.1 - full.ceiling).abs() < 1e-12);
}

#[test]
fn a_second_pokemon_of_a_print_uses_its_ability_when_the_first_has() {
    // Two Draw 2 Pokémon benched, the first's Draw 2 used (it drew no Switch): the second's is
    // the line, its 2 cards drawn from the unseen ones, 2 Switch among them.
    let mut s = makuhita_stuck(
        &[(DRAW_2_POKEMON, 2), (SWITCH, 2), (BLANK_ITEM, 5)],
        &[DRAW_2_POKEMON, DRAW_2_POKEMON, BLANK_ITEM, BLANK_ITEM, BLANK_ITEM],
        BLANK_ITEM,
    );
    for card in hand_cards(&s, DRAW_2_POKEMON) {
        s.submit(Command::PlayBasic { card }).unwrap();
    }
    let first = s.state().players[0]
        .bench
        .iter()
        .find(|pk| s.state().print_of(pk.stack[0]) == Some(DRAW_2_POKEMON))
        .unwrap()
        .stack[0];
    s.submit(Command::UseAbility { pokemon: first }).unwrap();
    let Pause::Chance(chance) = s.pause().clone() else {
        panic!("{:?}", s.pause())
    };
    let (blank, _) = chance
        .outcomes()
        .into_iter()
        .find(|(o, _)| matches!(o, Outcome::Cards(c) if !c.iter().any(|p| p == SWITCH)))
        .unwrap();
    s.call(blank).unwrap();
    let unseen = crate::solver::map::unseen_count(&s, 0);
    // Switch played to put Makuhita on the Bench doesn't say who comes up (M6c 22).
    let answer = checked_with(
        &s,
        &riolu_active(),
        &["a choice the way doesn't settle (which Benched Pokémon)"],
    );
    let closed_form = 1.0 - (unseen - 2) as f64 * (unseen - 3) as f64 / (unseen as f64 * (unseen - 1) as f64);
    assert!((answer.floor - closed_form).abs() < 1e-12, "{}", answer.dump);
}

// #178: an open group's own ceiling, the goal's ceiling at the group's position.

const PECHARUNT_EX: &str = "SFA-39";
const PAWNIARD: &str = "PR-SV-111";

fn pecharunt_active() -> Goal {
    in_play(PECHARUNT_EX, Place::Active)
}

fn range_of(s: &Session, goal: &Goal, width: f64, max_positions: u64, group_ceilings: bool) -> MapAnswer {
    map_answer_with(
        &Question {
            thinning: Thinning::All,
            ..question(s.record(), goal)
        },
        Limits {
            width,
            max_positions,
            group_ceilings,
        },
    )
    .unwrap()
}

/// Going second at your first turn, as you saw it (no prize known): Makuhita Active with no
/// Energy, Pawniard Benched; Ultra Ball, Gwynn, Switch and 3 Hariyama in the hand; the one
/// Pecharunt ex among the 52 unseen cards, the rest Hariyama.
fn pecharunt_two_ways() -> Session<'static> {
    let list = [
        (MAKUHITA, 1),
        (PAWNIARD, 1),
        (PECHARUNT_EX, 1),
        (ULTRA_BALL, 1),
        (GWYNN, 1),
        (SWITCH, 1),
    ];
    let s = your_turn_1_going_second(
        decklist(&list),
        &[MAKUHITA, PAWNIARD, ULTRA_BALL, GWYNN, SWITCH, HARIYAMA, HARIYAMA],
        1,
        &[HARIYAMA; 6],
        HARIYAMA,
    );
    as_you_saw_it(&s, 0)
}

#[test]
fn a_group_whose_own_ceiling_is_0_is_closed_and_never_valued() {
    // Two ways to Pecharunt ex in the hand. Ultra Ball is the first look at the deck, so its
    // Prizes chance: Pecharunt ex in the deck (46/52: benched, then Switch) or prized (6/52:
    // no copy outside the prizes, so the goal's ceiling there is 0). Gwynn's 3 cards:
    // Pecharunt ex drawn (3/52) or not (49/52; the ceiling there is 43/49, the chance it isn't
    // among the 6 prizes of the 49 cards still unseen).
    let s = pecharunt_two_ways();
    let goal = pecharunt_active();
    let closed_form = 1.0 - 6.0 / 52.0;
    let reference = odds_at(s.record(), s.record().main_line_end(), &goal);
    assert!((reference - closed_form).abs() < 1e-12);
    // The map read once: four groups, each with its own ceiling; the prized one is closed, so
    // it isn't left out. Before, both of Ultra Ball's groups were.
    let first = range_of(&s, &goal, 0.0, 0, true);
    assert_eq!(first.ceiling_positions, 4, "{}", first.dump);
    assert!(
        first.dump.contains("; 1 groups closed by a ceiling of 0"),
        "{}",
        first.dump
    );
    let groups = |a: &MapAnswer, line: &str| a.left_out.iter().find(|l| l.line == line).map(|l| l.groups);
    assert_eq!(groups(&first, "Ultra Ball"), Some(1), "{}", first.dump);
    assert_eq!(groups(&first, "Gwynn"), Some(2), "{}", first.dump);
    let old_first = range_of(&s, &goal, 0.0, 0, false);
    assert_eq!(groups(&old_first, "Ultra Ball"), Some(2), "{}", old_first.dump);
    assert_eq!(old_first.ceiling_positions, 0);
    // Ranked by their own gaps, Ultra Ball's group in the deck (46/52 of 1) comes before
    // Gwynn's other cards (49/52 of 43/49 = 43/52): one group valued and the range is closed.
    let budget = first.positions + 1;
    let new = range_of(&s, &goal, 0.0, budget, true);
    assert_eq!(new.stop, Stop::Explored, "{}", new.dump);
    assert!((new.floor - closed_form).abs() < 1e-12, "{}", new.dump);
    assert!((new.ceiling - new.floor).abs() < 1e-12, "{}", new.dump);
    // The rule before, at the same budget, valued Gwynn's other cards first (49/52 of 1):
    // still 0% to 88.46%.
    let old = range_of(&s, &goal, 0.0, budget, false);
    assert_eq!(old.stop, Stop::Budget, "{}", old.dump);
    assert_eq!(old.floor, 0.0, "{}", old.dump);
    assert!((old.ceiling - closed_form).abs() < 1e-12, "{}", old.dump);
    assert!(new.ceiling - new.floor < old.ceiling - old.floor);
    // Run to the end, the rule before makes more positions, ceilings included.
    let old_full = range_of(&s, &goal, 0.0, u64::MAX, false);
    assert!((old_full.floor - closed_form).abs() < 1e-12);
    assert!(
        new.positions < old_full.positions,
        "{} vs {}",
        new.positions,
        old_full.positions
    );
}

/// The ranges a board stops at, budget by budget from the first read to the end, each once in
/// the order met.
fn ranges(s: &Session, goal: &Goal, group_ceilings: bool) -> Vec<(f64, f64)> {
    let reference = odds_at(s.record(), s.record().main_line_end(), goal);
    let full = range_of(s, goal, 0.0, u64::MAX, group_ceilings).positions;
    let mut out: Vec<(f64, f64)> = Vec::new();
    for budget in 0..=full {
        let at = range_of(s, goal, 0.0, budget, group_ceilings);
        inside(&at, reference);
        if out
            .last()
            .is_none_or(|&(f, c)| (f - at.floor).abs() > 1e-12 || (c - at.ceiling).abs() > 1e-12)
        {
            out.push((at.floor, at.ceiling));
        }
    }
    out
}

#[test]
fn the_reference_is_inside_at_every_budget_and_the_ranges_only_narrow_sooner() {
    // Riolu is on the Bench in both boards, so every group's own ceiling is 1: the same groups
    // are valued in the same order and the ranges are the old ones, each reached one position
    // per group later (the cost of the ceilings, with nothing saved).
    let gwynn = makuhita_stuck(
        &[(GWYNN, 1), (SWITCH, 1), (BLANK_ITEM, 4)],
        &[GWYNN, HARIYAMA, BLANK_ITEM, BLANK_ITEM, BLANK_ITEM],
        BLANK_ITEM,
    );
    for s in [enriching_energy_board(), gwynn] {
        assert_eq!(
            ranges(&s, &riolu_active(), true),
            ranges(&s, &riolu_active(), false)
        );
    }
    // With a group closed by its ceiling of 0, the ranking goes straight to the group that
    // settles the answer: the same ranges, the last at a smaller budget (15 positions, 18
    // before).
    let s = pecharunt_two_ways();
    let goal = pecharunt_active();
    assert_eq!(ranges(&s, &goal, true), ranges(&s, &goal, false));
    let closed_at = |group_ceilings: bool| {
        (0..)
            .find(|&b| range_of(&s, &goal, 0.0, b, group_ceilings).stop == Stop::Explored)
            .unwrap()
    };
    assert!(
        closed_at(true) < closed_at(false),
        "{} vs {}",
        closed_at(true),
        closed_at(false)
    );
}

/// The #152 budget and width boards, before and after #178: the positions (the groups' own
/// ceilings apart) and the time to reach each stop. By hand:
/// `cargo test --release --lib positions_and_time_before_and_after -- --ignored --nocapture`.
#[test]
#[ignore]
fn positions_and_time_before_and_after_178() {
    let gwynn = makuhita_stuck(
        &[(GWYNN, 1), (SWITCH, 1), (BLANK_ITEM, 4)],
        &[GWYNN, HARIYAMA, BLANK_ITEM, BLANK_ITEM, BLANK_ITEM],
        BLANK_ITEM,
    );
    let boards = [
        ("Enriching Energy", enriching_energy_board(), riolu_active()),
        ("Gwynn, one Switch", gwynn, riolu_active()),
        (
            "Ultra Ball or Gwynn for Pecharunt ex",
            pecharunt_two_ways(),
            pecharunt_active(),
        ),
    ];
    println!("| board | stop at | rule | range | positions (ceilings) | time |");
    println!("|---|---|---|---|---|---|");
    for (name, s, goal) in &boards {
        for (at, width, budget) in [
            ("budget 20", 0.0, 20),
            ("width 1 point", 0.01, u64::MAX),
            ("width 5 points", 0.05, u64::MAX),
            ("the end", 0.0, u64::MAX),
        ] {
            for (rule, on) in [("before", false), ("after", true)] {
                let started = std::time::Instant::now();
                let mut a = range_of(s, goal, width, budget, on);
                for _ in 1..20 {
                    a = range_of(s, goal, width, budget, on);
                }
                let time = started.elapsed() / 20;
                println!(
                    "| {name} | {at} | {rule} | {:.2}% to {:.2}% | {} ({}) | {:.1} ms |",
                    a.floor * 100.0,
                    a.ceiling * 100.0,
                    a.positions,
                    a.ceiling_positions,
                    time.as_secs_f64() * 1000.0
                );
            }
        }
    }
}
