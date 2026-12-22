//! The questions the solver is measured on by hand: the speed report's (`tests/speed.rs`) and
//! the ones both solvers are asked (`tests/both_solvers.rs`).

use porylabs_solver::solver::{CardGroup, Goal, Place};

use super::solver::in_hand_all;
use super::wide_run::{Reference, kept};

/// Where a question comes from.
#[derive(Clone)]
pub enum From {
    /// A report fixture's job file, under `tests/fixtures/reports/`.
    Report(&'static str),
    /// A node of a real game under `tests/fixtures/live/`.
    Node(String, usize, Goal),
}

#[derive(Clone)]
pub struct Asked {
    pub label: String,
    pub from: From,
    /// The odds kept for it in the wide run.
    pub kept: Option<Reference>,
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
pub fn questions(every: usize) -> Vec<Asked> {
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
        kept: None,
    })
    .to_vec();
    let node = |kind: &str, game: &str, node: usize, words: String, goal: Goal| Asked {
        label: format!("{kind}: {game} {node}, {words}"),
        from: From::Node(game.to_string(), node, goal),
        kept: None,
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
            let asked = node(
                "wide run",
                &k.game,
                k.node,
                names.join(" and "),
                in_hand_all(&names),
            );
            out.push(Asked {
                kept: Some(k.clone()),
                ..asked
            });
        }
    }
    out
}
