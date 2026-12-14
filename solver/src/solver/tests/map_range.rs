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
use super::map_active::{checked, checked_with, map_reads, played};
use super::map_draws::{ENRICHING_ENERGY, GWYNN, GWYNN_HOLE, makuhita_stuck};
use super::*;
use crate::cards::testing::{BLANK_ITEM, DRAW_2_POKEMON, as_you_saw_it, in_hand as hand_cards};
use crate::engine::{Command, Outcome, Pause, Session};
use crate::solver::map::{Limits, MapAnswer, ReadCounts, Stop, map_answer_with};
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

/// Gwynn discards the one Hariyama and draws 3 of the 52 unseen cards, one of them Switch.
fn gwynn_board() -> Session<'static> {
    makuhita_stuck(
        &[(GWYNN, 1), (SWITCH, 1), (BLANK_ITEM, 4)],
        &[GWYNN, HARIYAMA, BLANK_ITEM, BLANK_ITEM, BLANK_ITEM],
        BLANK_ITEM,
    )
}

/// The map's reads counted by position (#197), on Gwynn's board, by hand: the node; Gwynn's
/// coarse group, its outcome 3 cards that aren't Switch; that group split by every lookup
/// class (its line closed below its own ceiling), its sub-group with no Switch drawn the same 3
/// cards, so the same position read again; the sub-group with Switch drawn. 4 reads at 3
/// positions, the one read twice.
#[test]
fn the_reads_and_the_distinct_positions_are_counted() {
    let (answer, reads) = map_reads(&gwynn_board(), &riolu_active());
    assert!(
        answer.dump.contains("SPLIT  a group of Gwynn's chance step"),
        "{}",
        answer.dump
    );
    assert_eq!(
        reads,
        ReadCounts {
            reads: 4,
            distinct: 3,
            unkeyed: 0,
            most: vec![2, 1, 1],
        },
        "{}",
        answer.dump
    );
}

#[test]
fn the_likelier_group_is_valued_first() {
    // Gwynn discards the one Hariyama and draws 3 of the 52 unseen cards, one of them Switch:
    // two groups, "Switch drawn" (3/52, worth 100%: Switch is played) and the other cards
    // (49/52, worth 0%: no way is left). The other cards come last in the chance's order, so
    // only the ranking puts them first. Since #199 Gwynn's hole is named (a second Pokémon
    // brought to the hand first would draw 6): the floor and line are as before, and the
    // ceiling is the goal's at the node (Riolu is on the Bench) at every budget, so the
    // ranking shows in what is left out.
    let s = gwynn_board();
    let drawn = 3.0 / 52.0;
    let full = checked_with(&s, &riolu_active(), &[GWYNN_HOLE]);
    assert!((full.floor - drawn).abs() < 1e-12, "{}", full.dump);
    assert_eq!(full.ceiling, 1.0, "{}", full.dump);
    // The read's open ways, at every depth (each worth up to the read's ceiling, #186, ADR
    // 0014), are followed first: while one is left out, Gwynn's groups are all not listed yet
    // (#187), 0% to 100%. The last of them drops at no position, so the budget where none is
    // left out already has Gwynn's first group listed.
    let mut budget = 0;
    let none = loop {
        let a = range(&s, 0.0, budget);
        if a.left_out.iter().all(|l| l.ways == 0) {
            break a;
        }
        assert_eq!((a.floor, a.ceiling), (0.0, 1.0), "{}", a.dump);
        for l in a.left_out.iter().filter(|l| l.line == "Gwynn") {
            assert_eq!(l.groups, 0, "{}", a.dump);
            assert!(
                l.unlisted == 0.0 || (l.unlisted - 1.0).abs() < 1e-12,
                "{}",
                a.dump
            );
        }
        budget += 1;
    };
    assert_eq!(none.stop, Stop::Budget);
    assert_eq!((none.floor, none.ceiling), (0.0, 1.0), "{}", none.dump);
    assert_eq!(none.left_out.len(), 1);
    assert_eq!(none.left_out[0].line, "Gwynn");
    // Then the groups are listed one at a time (#189), the likelier first, and it is valued
    // first, worth nothing (its read's open ways followed, none makes the goal): the other,
    // listed, is all that is left out (before #199 the ceiling fell to its chance).
    let listed = (none.positions..)
        .map(|budget| range(&s, 0.0, budget))
        .find(|a| {
            a.left_out
                .iter()
                .any(|l| l.line == "Gwynn" && l.groups == 1 && (l.chance - drawn).abs() < 1e-12)
        })
        .unwrap();
    assert_eq!(listed.stop, Stop::Budget);
    assert_eq!(listed.floor, 0.0, "{}", listed.dump);
    assert_eq!(listed.ceiling, 1.0, "{}", listed.dump);
    assert_eq!(listed.left_out.len(), 1, "{}", listed.dump);
    assert_eq!(listed.left_out[0].line, "Gwynn");
    assert_eq!((listed.left_out[0].groups, listed.left_out[0].ways), (1, 0));
    assert_eq!(listed.left_out[0].unlisted, 0.0, "{}", listed.dump);
    assert!(
        (listed.left_out[0].chance - drawn).abs() < 1e-12,
        "{:?}\n{}",
        listed.left_out,
        listed.dump
    );
    // Once it is valued, only the open ways of its read are left out.
    let one = (listed.positions..)
        .map(|budget| range(&s, 0.0, budget))
        .find(|a| a.left_out.iter().all(|l| l.groups == 0))
        .unwrap();
    assert_eq!(one.stop, Stop::Budget);
    assert_eq!(one.floor, 0.0, "{}", one.dump);
    assert_eq!(one.ceiling, 1.0, "{}", one.dump);
    assert!(!one.left_out.is_empty());
    for l in &one.left_out {
        assert_eq!((l.groups, l.ways), (0, 1), "{}", one.dump);
        assert!(l.line.starts_with("Gwynn, "), "{}", one.dump);
        assert!((l.chance - drawn).abs() < 1e-12);
    }
    assert!(
        one.dump.contains("STOPPED  at the position budget"),
        "{}",
        one.dump
    );
    assert!(
        one.dump
            .contains("LEFT OUT  Gwynn, Switch: 0 groups, 1 open ways"),
        "{}",
        one.dump
    );
    assert!(
        one.dump
            .contains("OPEN WAY  w28 Switch after Gwynn: not followed"),
        "{}",
        one.dump
    );
    inside(&one, reference(&s));
}

#[test]
fn a_board_stopped_early_holds_the_reference_inside_its_range() {
    let s = enriching_energy_board();
    let reference = reference(&s);
    // Switch played to put Makuhita on the Bench doesn't say who comes up (M6c 22), but it is
    // under the retreat, left open once each read's line reaches its ceiling (#186).
    let full = checked(&s, &riolu_active());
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
    // Switch played to put Makuhita on the Bench doesn't say who comes up (M6c 22), but it is
    // under the retreat, left open once each read's line reaches its ceiling (#186).
    let answer = checked(&s, &riolu_active());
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
    // Switch, the first open way, followed: its lines reach Ultra Ball and Gwynn, each a
    // chance step with its own ceiling (#186), their groups not listed yet (#187). Ultra
    // Ball's discard of 2 from Gwynn, Switch and three Hariyama and Gwynn's discard of 1 or 2
    // Hariyama are nodes of answers (#201): their items rank with the read's ceiling, above
    // any group, so every answer is listed before the first group (4 Ultra Ball lines, one
    // per grouped discard keeping a Pokémon search, and 2 Gwynn lines, one per count), each
    // a chance step with its own ceiling. Ultra Ball's groups are listed first (the first
    // made, on a tie), one group at a time (#189): the likelier, Pecharunt ex in the deck,
    // with its own ceiling; the prized one is still unlisted (6/52), and the other lines'
    // groups are all unlisted. The left-out lines add up by name.
    let followed = |a: &MapAnswer| a.left_out.iter().any(|l| l.groups > 0);
    let first = (0..)
        .map(|budget| range_of(&s, &goal, 0.0, budget, true))
        .find(followed)
        .unwrap();
    assert_eq!(first.ceiling_positions, 7, "{}", first.dump);
    let groups = |a: &MapAnswer, line: &str| a.left_out.iter().find(|l| l.line == line).map(|l| l.groups);
    assert_eq!(groups(&first, "Ultra Ball"), Some(1), "{}", first.dump);
    let ultra_ball = first.left_out.iter().find(|l| l.line == "Ultra Ball").unwrap();
    assert!(
        (ultra_ball.unlisted - (3.0 + 6.0 / 52.0)).abs() < 1e-12,
        "{}",
        first.dump
    );
    assert_eq!(groups(&first, "Gwynn"), Some(0), "{}", first.dump);
    let gwynn = first.left_out.iter().find(|l| l.line == "Gwynn").unwrap();
    assert!((gwynn.unlisted - 2.0).abs() < 1e-12, "{}", first.dump);
    // The group in the deck is worth the read's ceiling (benched, then Switch), which already
    // counts the prized Pecharunt ex: the prized group, whose own ceiling is 0, is never
    // listed, let alone valued (with the batch of 4 before #189 it was listed and closed).
    let full = range_of(&s, &goal, 0.0, u64::MAX, true);
    assert!(
        full.dump.contains("; 0 groups closed by a ceiling of 0"),
        "{}",
        full.dump
    );
    // The rule before #178 (an open group counts 1) lists the same group first, with no
    // ceilings of its own.
    let old_first = (0..)
        .map(|budget| range_of(&s, &goal, 0.0, budget, false))
        .find(followed)
        .unwrap();
    assert_eq!(groups(&old_first, "Ultra Ball"), Some(1), "{}", old_first.dump);
    assert_eq!(old_first.ceiling_positions, 0);
    // Run to the end, both rules close at the closed form.
    for on in [true, false] {
        let full = range_of(&s, &goal, 0.0, u64::MAX, on);
        assert_eq!(full.stop, Stop::Explored, "{}", full.dump);
        assert!((full.floor - closed_form).abs() < 1e-12, "{}", full.dump);
        assert!((full.ceiling - full.floor).abs() < 1e-12, "{}", full.dump);
    }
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
    // With a group whose own ceiling is 0: the same ranges. Since #186 a read's open ways
    // carry the read's own ceiling, which already counts the prized Pecharunt ex, so on this
    // board the groups' and chance steps' own ceilings save nothing: closed at 46 positions,
    // 35 without them (before #186, 15 and 18; before #187, 18 and 13; with #187's batch of
    // 4 groups, 22 and 17: since #189 a group is listed only when the ranking reaches it;
    // 18 and 15 before #201 listed the answers of Ultra Ball's and Gwynn's discards, which
    // rank above every group).
    let s = pecharunt_two_ways();
    let goal = pecharunt_active();
    assert_eq!(ranges(&s, &goal, true), ranges(&s, &goal, false));
    let closed_at = |group_ceilings: bool| {
        (0..)
            .find(|&b| range_of(&s, &goal, 0.0, b, group_ceilings).stop == Stop::Explored)
            .unwrap()
    };
    assert_eq!((closed_at(true), closed_at(false)), (46, 35));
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
