//! Writes the questions both solvers are asked in the browser's build (`npm run both-solvers`,
//! `web/scripts/solvers/`), but for the test lines, which are kept in
//! `tests/fixtures/test-lines.json`. The tool runs this itself:
//!
//! `QUESTIONS=<file.json> EVERY=4 cargo test --test both_solvers -- --ignored`
//!
//! `EVERY`: every how many of the wide run's nodes. A question has the odds known for it, if
//! any, and why they are stale when they are: they are only named then, never compared with.

use std::collections::HashMap;

use porylabs_solver::solver::Horizon;
use serde_json::{Value, json};

mod common;
use common::questions::{From, questions};
use common::report::Report;
use common::solver::import_log;
use common::wide_run::stale_games;

#[test]
#[ignore = "run by npm run both-solvers"]
fn write_the_questions() {
    let out = std::env::var("QUESTIONS").expect("QUESTIONS: the file to write");
    let every = std::env::var("EVERY").map_or(4, |n| n.parse().expect("EVERY: a number"));
    let cards = common::cards();
    let stale = stale_games(&cards);
    let value = |json: String| serde_json::from_str::<Value>(&json).unwrap();
    let mut games: HashMap<String, Value> = HashMap::new();
    let written: Vec<Value> = questions(every)
        .into_iter()
        .map(|asked| {
            let (record, node, goal) = match asked.from {
                From::Report(job) => {
                    let report = Report::load(&format!("tests/fixtures/reports/{job}"));
                    assert_eq!(report.horizon, Horizon::ThisTurn, "{job}");
                    (value(report.record.to_json()), report.node, report.goal)
                }
                From::Node(game, node, goal) => {
                    let record = games
                        .entry(game)
                        .or_insert_with_key(|game| value(import_log(&cards, game).to_json()));
                    (record.clone(), Some(node), goal)
                }
            };
            let known = asked.kept.map(|kept| {
                let stale = stale
                    .contains(&kept.game.as_str())
                    .then(|| format!("card files of {} changed since its run", kept.game));
                json!({ "odds": kept.odds, "stale": stale })
            });
            json!({ "label": asked.label, "record": record, "node": node, "goal": goal, "known": known })
        })
        .collect();
    std::fs::write(out, serde_json::to_string(&written).unwrap()).unwrap();
}
