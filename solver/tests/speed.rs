//! The speed report (`docs/solver.md`, "The forward search"): the forward search on the hard
//! goals and a sample of the wide run's nodes, run by hand, never in CI.
//!
//! `cargo test --release --features profile --test speed -- --ignored --nocapture`
//!
//! It prints a summary and writes `target/speed-report.md`: the questions over the target time,
//! the ones that search more than they did when last kept, the ones whose positions cost more
//! than the others', and for each where the time goes (with `--features profile`) and which
//! plays and draws make the positions.
//!
//! - `SPEED_TARGET=20`: the target, in seconds; `SPEED_STOP`: when a run is stopped (the target).
//! - `SPEED_EVERY=6`: every how many of the wide run's nodes (1: all of them, 0: none).
//! - `SPEED_ONLY=<text>`: only the questions whose label contains it.
//! - `SPEED_THREADS=8`: questions at once. More makes each one slower.
//! - `SPEED_KEEP=1`: keep this run's positions and odds as what to expect
//!   (`tests/fixtures/speed-expected.json`); only finished questions are kept.

use std::collections::BTreeMap;
use std::fmt::Write;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use porylabs_solver::solver::forward::{Found, Odds, forward};
use porylabs_solver::solver::{CardGroup, Expand, Goal, Horizon, Place, Question, SpeedUps, Thinning};
use serde::{Deserialize, Serialize};

mod common;
use common::report::Report;
use common::solver::{import_log, in_hand_all};
use common::wide_run::kept;

const EXPECTED: &str = "tests/fixtures/speed-expected.json";
const REPORT: &str = "target/speed-report.md";

/// Searching this much more than kept is slower than expected.
const MORE: f64 = 1.25;
/// Positions this many times the usual cost are costly.
const COSTLY: f64 = 3.0;
/// Below this a run is too short to judge.
const SHORT: f64 = 1.0;

/// Where a question comes from.
#[derive(Clone)]
enum From {
    /// A report fixture's job file, under `tests/fixtures/reports/`.
    Report(&'static str),
    /// A node of a real game under `tests/fixtures/live/`.
    Node(String, usize, Goal),
}

#[derive(Clone)]
struct Asked {
    label: String,
    from: From,
}

/// What a question searched when it was last kept.
#[derive(Serialize, Deserialize, Clone, Copy)]
struct Expected {
    positions: u64,
    odds: f64,
}

struct Ran {
    label: String,
    /// `None`: the goal already holds.
    odds: Option<Odds>,
    seconds: f64,
    parts: Vec<(&'static str, f64)>,
}

impl Ran {
    fn positions(&self) -> u64 {
        self.odds.as_ref().map_or(0, |o| o.work.positions)
    }

    fn whole(&self) -> bool {
        self.odds.as_ref().is_none_or(|o| o.whole)
    }

    fn answer(&self) -> String {
        match &self.odds {
            None => "already true".into(),
            Some(o) if o.whole => format!("{:.4}%", o.odds * 100.0),
            Some(o) => format!("at least {:.4}%", o.odds * 100.0),
        }
    }
}

fn number(name: &str, otherwise: f64) -> f64 {
    std::env::var(name).map_or(otherwise, |v| {
        v.parse().unwrap_or_else(|_| panic!("{name}: a number"))
    })
}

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

/// The hard goals (the ten of `tests/measure.rs`), "X is Active" on real nodes, then every
/// `every`th node of the wide run, each name of its goal in hand.
fn questions(every: usize) -> Vec<Asked> {
    let mut out: Vec<Asked> = [
        (
            "Lucario 23, Riolu and Makuhita",
            "lucario-node-23-riolu-and-makuhita.job.json",
        ),
        ("Lucario 23, Riolu", "lucario-node-23-riolu-many-groups.job.json"),
        (
            "Lucario 26, 2 Riolu and Makuhita",
            "lucario-node-26-ultra-ball-prizes.job.json",
        ),
        ("Lucario 67, Unfair Stamp", "lucario-node-67-air-balloon.job.json"),
        ("Festival Lead 25, 2 Applin", "flead-node-25-two-applin.job.json"),
    ]
    .map(|(label, job)| Asked {
        label: format!("hard: {label}"),
        from: From::Report(job),
    })
    .to_vec();
    let node = |kind: &str, game: &str, node: usize, words: String, goal: Goal| Asked {
        label: format!("{kind}: {game} {node}, {words}"),
        from: From::Node(game.to_string(), node, goal),
    };
    for (game, n, names) in [
        ("alakazam-dragapult", 37, &["Kadabra", "Dudunsparce"][..]),
        ("alakazam-dragapult", 37, &["Abra", "Alakazam"]),
        ("alakazam-mlucario", 119, &["Dunsparce", "Alakazam"]),
        ("alakazam-mirror", 14, &["Abra"]),
        ("alakazam-gengar", 30, &["Abra"]),
    ] {
        out.push(node("hard", game, n, names.join(" and "), in_hand_all(names)));
    }
    for (game, n, name) in [
        ("mlucario-ceruledge", 23, "Riolu"),
        ("mlucario-ceruledge", 47, "Mega Lucario ex"),
        ("mlucario-ceruledge", 47, "Hariyama"),
        ("mlucario-ceruledge", 47, "Makuhita"),
        ("mlucario-ceruledge", 125, "Lunatone"),
        ("mlucario-ceruledge", 149, "Hariyama"),
        ("alakazam-hydrapple", 141, "Abra"),
        ("alakazam-mirror", 109, "Genesect"),
        ("alakazam-mirror", 109, "Alakazam"),
        ("alakazam-mirror", 110, "Kadabra"),
        ("alakazam-gengar", 146, "Alakazam"),
    ] {
        out.push(node("active", game, n, format!("{name} Active"), active(name)));
    }
    if every > 0 {
        for k in kept().iter().step_by(every) {
            let names: Vec<&str> = k.goal.iter().map(String::as_str).collect();
            out.push(node(
                "wide run",
                &k.game,
                k.node,
                names.join(" and "),
                in_hand_all(&names),
            ));
        }
    }
    out
}

fn run(asked: &Asked, stop: f64) -> Ran {
    let search = |question: &Question| {
        // Loading the game isn't the search's.
        #[cfg(feature = "profile")]
        porylabs_solver::profile::take();
        let started = Instant::now();
        let found = forward(question, &|_| started.elapsed().as_secs_f64() > stop, &mut |_| {});
        let seconds = started.elapsed().as_secs_f64();
        #[cfg(feature = "profile")]
        let parts = {
            let parts = porylabs_solver::profile::take().0;
            parts.into_iter().map(|(part, time, _)| (part, time)).collect()
        };
        #[cfg(not(feature = "profile"))]
        let parts = Vec::new();
        Ran {
            label: asked.label.clone(),
            odds: match found.unwrap_or_else(|e| panic!("{}: {e}", asked.label)) {
                Found::AlreadyTrue => None,
                Found::Odds(odds) => Some(odds),
            },
            seconds,
            parts,
        }
    };
    match &asked.from {
        From::Report(job) => search(&Report::load(&format!("tests/fixtures/reports/{job}")).question()),
        From::Node(game, node, goal) => {
            let cards = common::cards();
            let record = import_log(&cards, game);
            search(&Question {
                cards: &cards,
                record: &record,
                node: Some(*node),
                goal,
                horizon: Horizon::ThisTurn,
                going: None,
                speed_ups: SpeedUps::ALL,
                expand: Expand::SHOWN,
                thinning: Thinning::None,
            })
        }
    }
}

fn percent(part: f64, all: f64) -> f64 {
    100.0 * part / all.max(f64::MIN_POSITIVE)
}

/// One question's row: its answer, its depths, and what it spent the time and positions on.
fn details(ran: &Ran, expected: Option<&Expected>) -> String {
    let mut out = String::new();
    let positions = ran.positions();
    writeln!(
        out,
        "- **{}**: {}, {:.1} s, {positions} positions{}",
        ran.label,
        ran.answer(),
        ran.seconds,
        expected.map_or(String::new(), |e| format!(" (kept: {})", e.positions)),
    )
    .unwrap();
    let Some(odds) = &ran.odds else { return out };
    let floors: Vec<String> = odds
        .floors
        .iter()
        .map(|f| {
            format!(
                "1 in {:.0}: {:.2}% ({})",
                1.0 / f.least_likely,
                f.odds * 100.0,
                f.positions
            )
        })
        .collect();
    writeln!(
        out,
        "  - Passes finished (lines this likely): {}",
        floors.join(", ")
    )
    .unwrap();
    let work = &odds.work;
    writeln!(
        out,
        "  - Met before in another order: {:.0}%; dropped by a bound: {:.0}%",
        percent(work.repeats as f64, positions as f64),
        percent(work.bounded as f64, positions as f64),
    )
    .unwrap();
    let mut plays: Vec<_> = work.plays.iter().collect();
    plays.sort_by_key(|(_, n)| std::cmp::Reverse(**n));
    let plays: Vec<String> = plays
        .iter()
        .take(6)
        .map(|(play, n)| format!("{play} {:.0}%", percent(**n as f64, positions as f64)))
        .collect();
    writeln!(out, "  - Positions by play: {}", plays.join(", ")).unwrap();
    let mut draws: Vec<_> = work.draws.iter().collect();
    draws.sort_by_key(|(_, d)| std::cmp::Reverse(d.groups));
    let draws: Vec<String> = draws
        .iter()
        .take(4)
        .map(|(play, d)| {
            format!(
                "{play}: {} times, {} groups (widest {}, {} kinds of cards)",
                d.times, d.groups, d.widest, d.kinds
            )
        })
        .collect();
    if !draws.is_empty() {
        writeln!(out, "  - Draws: {}", draws.join("; ")).unwrap();
    }
    let parts: Vec<String> = ran
        .parts
        .iter()
        .take(8)
        .map(|(part, time)| format!("{part} {:.0}%", percent(*time, ran.seconds)))
        .collect();
    if !parts.is_empty() {
        writeln!(out, "  - Time: {}", parts.join(", ")).unwrap();
    }
    out
}

#[test]
#[ignore = "measuring by hand: minutes"]
fn the_speed_report() {
    let target = number("SPEED_TARGET", 20.0);
    let stop = number("SPEED_STOP", target);
    let threads = number("SPEED_THREADS", 8.0) as usize;
    let only = std::env::var("SPEED_ONLY").ok();
    let mut questions = questions(number("SPEED_EVERY", 6.0) as usize);
    questions.retain(|q| only.as_ref().is_none_or(|o| q.label.contains(o.as_str())));
    let mut expected: BTreeMap<String, Expected> = std::fs::read_to_string(EXPECTED)
        .map(|json| serde_json::from_str(&json).unwrap())
        .unwrap_or_default();

    let next = AtomicUsize::new(0);
    let rows = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..threads.max(1) {
            // The search is as deep as the turn is long.
            let thread = std::thread::Builder::new().stack_size(256 << 20);
            let work = || {
                while let Some(asked) = questions.get(next.fetch_add(1, Ordering::SeqCst)) {
                    let ran = run(asked, stop);
                    rows.lock().unwrap().push(ran);
                }
            };
            thread.spawn_scoped(scope, work).unwrap();
        }
    });
    let mut rows = rows.into_inner().unwrap();
    rows.sort_by(|a, b| b.seconds.total_cmp(&a.seconds));

    let cost = |r: &Ran| r.seconds / r.positions().max(1) as f64;
    let mut costs: Vec<f64> = rows.iter().filter(|r| r.seconds > SHORT).map(cost).collect();
    costs.sort_by(f64::total_cmp);
    let usual = costs.get(costs.len() / 2).copied().unwrap_or(0.0);

    let over: Vec<&Ran> = rows.iter().filter(|r| !r.whole() || r.seconds > target).collect();
    let more: Vec<&Ran> = rows
        .iter()
        .filter(|r| {
            expected
                .get(&r.label)
                .is_some_and(|e| r.positions() as f64 > MORE * e.positions as f64)
        })
        .collect();
    let costly: Vec<&Ran> = rows
        .iter()
        .filter(|r| r.seconds > SHORT && cost(r) > COSTLY * usual)
        .collect();
    let changed: Vec<String> = rows
        .iter()
        .filter(|r| r.whole())
        .filter_map(|r| {
            let (was, now) = (expected.get(&r.label)?.odds, r.odds.as_ref()?.odds);
            ((was - now).abs() > 1e-9)
                .then(|| format!("- {}: {:.4}%, was {:.4}%\n", r.label, now * 100.0, was * 100.0))
        })
        .collect();

    let mut summary = String::new();
    for kind in ["hard", "active", "wide run"] {
        let of: Vec<&Ran> = rows
            .iter()
            .filter(|r| r.label.starts_with(&format!("{kind}: ")))
            .collect();
        if !of.is_empty() {
            let done = of.iter().filter(|r| r.whole() && r.seconds <= target).count();
            writeln!(summary, "- {kind}: {done} of {} within {target} s", of.len()).unwrap();
        }
    }
    writeln!(
        summary,
        "- A position costs {:.0} µs (the middle one of the runs over {SHORT} s), {threads} at once",
        usual * 1e6
    )
    .unwrap();

    let mut report = format!("# Speed report\n\n{summary}");
    let mut section = |title: String, rows: &[&Ran]| {
        writeln!(report, "\n## {title} ({})\n", rows.len()).unwrap();
        for ran in rows {
            report.push_str(&details(ran, expected.get(&ran.label)));
        }
    };
    section(format!("Over {target} s"), &over);
    section(format!("Searches more than {MORE} times what was kept"), &more);
    section(
        format!("Each position costs more than {COSTLY} times the usual"),
        &costly,
    );
    let rest: Vec<&Ran> = rows
        .iter()
        .filter(|r| r.whole() && r.seconds <= target)
        .take(25)
        .collect();
    section("The slowest of the others".into(), &rest);
    writeln!(report, "\n## Odds changed ({})\n", changed.len()).unwrap();
    report.push_str(&changed.concat());
    let apart: Vec<String> = rows
        .iter()
        .filter_map(|r| Some((r, r.odds.as_ref().filter(|o| !o.work.told_apart.is_empty())?)))
        .map(|(r, o)| format!("- {}: {}\n", r.label, o.work.told_apart.join(", ")))
        .collect();
    writeln!(report, "\n## Merged cards told apart later ({})\n", apart.len()).unwrap();
    report.push_str(&apart.concat());
    std::fs::write(REPORT, &report).unwrap();

    println!("{summary}");
    println!(
        "{} over the target, {} search more than kept, {} costly, {} odds changed, {} with merged cards told apart; {REPORT}",
        over.len(),
        more.len(),
        costly.len(),
        changed.len(),
        apart.len()
    );
    for ran in over.iter().chain(&more).chain(&costly) {
        println!(
            "  {}: {}, {:.1} s, {} positions",
            ran.label,
            ran.answer(),
            ran.seconds,
            ran.positions()
        );
    }
    if std::env::var("SPEED_KEEP").is_ok() {
        for ran in rows.iter().filter(|r| r.whole()) {
            if let Some(odds) = &ran.odds {
                expected.insert(
                    ran.label.clone(),
                    Expected {
                        positions: odds.work.positions,
                        odds: odds.odds,
                    },
                );
            }
        }
        std::fs::write(EXPECTED, serde_json::to_string_pretty(&expected).unwrap() + "\n").unwrap();
    }
}
