//! The map of ways on real nodes (tickets M6c 07 and 08, `docs/solver.md`, "The map of ways"):
//! on a sample of the wide run's kept nodes (`common::wide_run`), the goal "X is Active" for
//! each Pokémon on the player's Bench there and each Pokémon the node's kept goals name.
//!
//! - The sample, pass/fail: the last 2 kept nodes of each game. The map values every chance
//!   step it meets (no exactness refusal: no draw group it can't take, no chance step it
//!   doesn't value, no engine stop, no case the map doesn't judge yet, ADR 0009 "No silent
//!   dead ends"), its range (ADR 0011) stops at the width (`WIDTH`) or the
//!   position budget (`CAP`), and the reference search's odds lie inside it. The reference
//!   runs within its own position cap (`REFERENCE_CAP`); a node too big for it is reported
//!   as not compared.
//! - Both check the DSL-word filter against the engine (#183, `check_the_word_filter`): a
//!   put it skips that the engine finds nearer fails the run, naming its card, place and piece.
//! - The probe, reported, never failed: the earliest kept node of each game (its biggest
//!   deck, so its biggest map), for the time the map takes to build.
//!
//! Each answer prints a row: the map's build time (with its pieces and ways) apart from the
//! valuing time, the positions with those for the groups' own ceilings apart, and the same
//! question under the rule before #178 (an open group counts 1): its range, stop, positions and
//! valuing time. The range must lie inside that one. The build stops past `BUILD_CAP`, flagged as needing optimization; the
//! position cap covers the valuing only. Stale games are run too: the map reads the card
//! files as they are, and nothing here is compared to the kept odds. The full sweep over every
//! kept node is a later ticket's.
//!
//! By hand, for one game, node, name or kind: `GAME=<game> NODE=<n> NAME=<name>
//! KIND=sample|probe` (a run per game and kind in parallel fits a few minutes each); `DUMP=1`
//! prints each answer's dump.

use std::time::Duration;

use porytools_solver::card_data::Cards;
use porytools_solver::engine::Session;
use porytools_solver::game::Record;
use porytools_solver::solver::map::{Limits, Stop, WIDTH, map_answer_timed};
use porytools_solver::solver::{
    CardGroup, Expand, Goal, GoalOdds, Horizon, Place, Question, SolveError, SpeedUps, Thinning, odds_within,
};

mod common;
use common::cards;
use common::solver::import_log;
use common::wide_run::{GAMES, kept};

/// The names to ask "X is Active" for at the node: the player's Benched Pokémon, then the
/// Pokémon the kept goals name, each once.
fn names(cards: &Cards, record: &Record, node: usize, goals: &[&Vec<String>]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut add = |name: &str| {
        if !out.iter().any(|n| n == name) {
            out.push(name.to_string());
        }
    };
    if let Ok(s) = Session::at(cards, record.clone(), Some(node), None, 1) {
        let state = s.state();
        if let Some(player) = state.turn_player() {
            for pk in &state.players[player as usize].bench {
                if let Some(card) = pk
                    .stack
                    .last()
                    .and_then(|&id| state.print_of(id))
                    .and_then(|p| cards.of_print(p))
                {
                    add(&card.name);
                }
            }
        }
    }
    for goal in goals {
        for name in goal.iter() {
            if cards.named(name).iter().any(|c| c.stage.is_some()) {
                add(name);
            }
        }
    }
    out
}

/// The positions each answer's valuing may make before the range stops at the budget.
const CAP: u64 = 20_000;

/// The positions the reference search may make on one question; past it, not compared.
const REFERENCE_CAP: u64 = 2_000_000;

/// The time the map's build may take.
const BUILD_CAP: Duration = Duration::from_secs(60);

fn active(name: &str) -> Goal {
    Goal::InPlay {
        cards: CardGroup {
            names: vec![name.to_string()],
            prints: Vec::new(),
        },
        at_least: 1,
        place: Place::Active,
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Sample,
    Probe,
}

/// Some minutes: `cargo test --release --test map_real_nodes -- --ignored --nocapture`.
#[test]
#[ignore]
fn on_a_sample_of_real_nodes_the_range_holds_the_reference_for_x_is_active() {
    // Every put the DSL-word filter skips is tried on the copy too (#183): one the engine
    // finds nearer panics with its card, place and piece.
    porytools_solver::solver::map::check_the_word_filter(true);
    let cards = cards();
    let kept = kept();
    let mut failures = Vec::new();
    let mut flagged = Vec::new();
    let mut answered = 0;
    let only = |var: &str, value: &str| std::env::var(var).is_ok_and(|v| v != value);
    println!(
        "| game | node | kind | X is Active | range | stop | positions (groups' ceilings) | reference | pieces | ways | build | valuing | reference time | before #178 |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|---|---|");
    let mut runs: Vec<(&str, usize, Kind)> = Vec::new();
    for kind in [Kind::Sample, Kind::Probe] {
        for game in GAMES {
            let mut nodes: Vec<usize> = kept.iter().filter(|k| k.game == game).map(|k| k.node).collect();
            nodes.sort_unstable();
            nodes.dedup();
            let sample: Vec<usize> = nodes.iter().rev().take(2).copied().collect();
            let picked = match kind {
                Kind::Sample => sample,
                Kind::Probe => nodes
                    .first()
                    .filter(|n| !sample.contains(n))
                    .into_iter()
                    .copied()
                    .collect(),
            };
            runs.extend(picked.into_iter().map(|n| (game, n, kind)));
        }
    }
    let mut records = std::collections::BTreeMap::new();
    for (game, node, kind) in runs {
        let kind_name = if kind == Kind::Sample { "sample" } else { "probe" };
        if only("GAME", game) || only("NODE", &node.to_string()) || only("KIND", kind_name) {
            continue;
        }
        let record = records.entry(game).or_insert_with(|| import_log(&cards, game));
        let goals: Vec<&Vec<String>> = kept
            .iter()
            .filter(|k| k.game == game && k.node == node)
            .map(|k| &k.goal)
            .collect();
        for name in names(&cards, record, node, &goals) {
            if only("NAME", &name) {
                continue;
            }
            let goal = active(&name);
            let question = Question {
                cards: &cards,
                record,
                node: Some(node),
                goal: &goal,
                horizon: Horizon::ThisTurn,
                going: None,
                speed_ups: SpeedUps::ALL,
                expand: Expand::SHOWN,
                thinning: Thinning::All,
            };
            let (answer, cost) = map_answer_timed(
                &question,
                Limits {
                    width: WIDTH,
                    max_positions: CAP,
                    group_ceilings: true,
                },
                BUILD_CAP,
            );
            // The rule before #178 (an open group counts 1), for its positions and time, and
            // to check the new range lies inside its range.
            let old = match &answer {
                Ok(a) if !a.already_true => Some(map_answer_timed(
                    &question,
                    Limits {
                        width: WIDTH,
                        max_positions: CAP,
                        group_ceilings: false,
                    },
                    BUILD_CAP,
                )),
                _ => None,
            };
            let what = format!("{game} node {node}, {name} is Active");
            let mut problems = Vec::new();
            let (mut stop, mut positions, mut compared) = (String::new(), 0, "-".to_string());
            let mut ceiling_positions = 0;
            let mut before = "-".to_string();
            let mut reference_time = Duration::ZERO;
            let shown = match &answer {
                Ok(a) => {
                    answered += 1;
                    for refusal in [
                        "a chance step the map doesn't value",
                        "not judged yet",
                        "the engine stopped at",
                        "outcome refused",
                    ] {
                        if a.dump.contains(refusal) {
                            problems.push(format!("{what}: {refusal}"));
                        }
                    }
                    // Each case the map doesn't judge yet, by name: those met on a line, and
                    // those of the ways and pieces at the node.
                    let mut cases: Vec<String> = a.not_judged.clone();
                    for line in a.dump.lines() {
                        if let Some((_, case)) = line.split_once("not judged yet (") {
                            let case = case.trim_end_matches(')').to_string();
                            if !cases.contains(&case) {
                                cases.push(case);
                            }
                        }
                    }
                    for case in &cases {
                        problems.push(format!("{what}: not judged yet: {case}"));
                    }
                    if !(0.0 <= a.floor && a.floor <= a.ceiling + 1e-12 && a.ceiling <= 1.0 + 1e-9) {
                        problems.push(format!("{what}: range {}..{}", a.floor, a.ceiling));
                    }
                    stop = match a.stop {
                        Stop::Explored => "explored",
                        Stop::Width => "width",
                        Stop::Budget => "budget",
                        Stop::NotJudged => "not judged",
                    }
                    .to_string();
                    positions = a.positions;
                    ceiling_positions = a.ceiling_positions;
                    if let Some((Ok(o), old_cost)) = &old {
                        if a.floor < o.floor - 1e-9 || a.ceiling > o.ceiling + 1e-9 {
                            problems.push(format!(
                                "{what}: {:.4}% to {:.4}% not inside the old rule's {:.4}% to {:.4}%",
                                a.floor * 100.0,
                                a.ceiling * 100.0,
                                o.floor * 100.0,
                                o.ceiling * 100.0
                            ));
                        }
                        before = format!(
                            "{:.2}% to {:.2}%, {:?}, {} positions, {} ms",
                            o.floor * 100.0,
                            o.ceiling * 100.0,
                            o.stop,
                            o.positions,
                            old_cost.valuing.as_millis()
                        );
                    }
                    if a.stop == Stop::Budget {
                        for l in a.left_out.iter().take(3) {
                            println!(
                                "  left out: {} ({} groups, {:.2}%)",
                                l.line,
                                l.groups,
                                l.chance * 100.0
                            );
                        }
                    }
                    if !a.already_true {
                        let started = std::time::Instant::now();
                        let reference = odds_within(
                            &cards,
                            record,
                            Some(node),
                            &goal,
                            Horizon::ThisTurn,
                            SpeedUps::ALL,
                            REFERENCE_CAP,
                        );
                        reference_time = started.elapsed();
                        compared = match reference {
                            Ok((GoalOdds::Odds { odds }, _)) => {
                                if odds < a.floor - 1e-9 || odds > a.ceiling + 1e-9 {
                                    problems.push(format!(
                                        "{what}: the reference's {:.4}% outside {:.4}% to {:.4}%",
                                        odds * 100.0,
                                        a.floor * 100.0,
                                        a.ceiling * 100.0
                                    ));
                                }
                                format!("{:.2}%", odds * 100.0)
                            }
                            Ok((GoalOdds::AlreadyTrue, _)) => "already true".into(),
                            Err(SolveError::TooBig) => "too big".into(),
                            Err(e) => format!("error: {e}"),
                        };
                    }
                    if std::env::var("DUMP").is_ok() {
                        println!("{}", a.dump);
                    }
                    format!("{:.2}% to {:.2}%", a.floor * 100.0, a.ceiling * 100.0)
                }
                Err(SolveError::TooBig) if cost.build_capped => {
                    flagged.push(what.clone());
                    "build cap".to_string()
                }
                Err(SolveError::NotATurn | SolveError::NotYourTurn) => continue,
                Err(e) => {
                    problems.push(format!("{what}: {e}"));
                    format!("error: {e}")
                }
            };
            println!(
                "| {game} | {node} | {} | {name} | {shown} | {stop} | {positions} ({ceiling_positions}) | {compared} | {} | {} | {} ms | {} ms | {} ms | {before} |",
                kind_name,
                cost.pieces,
                cost.ways,
                cost.build.as_millis(),
                cost.valuing.as_millis(),
                reference_time.as_millis(),
            );
            match kind {
                Kind::Sample => failures.extend(problems),
                Kind::Probe => {
                    for p in problems {
                        println!("probe, not failed: {p}");
                    }
                }
            }
        }
    }
    println!("{answered} answered");
    for f in &flagged {
        println!("build cap ({BUILD_CAP:?}) hit, needs optimization: {f}");
    }
    assert!(answered + flagged.len() > 0);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
