//! What is in the way of analysing a position (`engine::obstacles`), at every position of the kept imports and
//! fixtures: nothing stops one the solver answers today. The page asks it first (`docs/adding-plays.md`, "When
//! analysis is off"), so an obstacle wrongly found takes the odds away.

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use porylabs_solver::card_data::Cards;
use porylabs_solver::engine::obstacles;
use porylabs_solver::game::state::Phase;
use porylabs_solver::game::{Record, Viewer, fold};
use porylabs_solver::solver::{Expand, Horizon, Question, SpeedUps, Thinning, reported_attempt_within};

mod common;
use common::solver::{import_log, in_hand_all};

/// Enough to know that the solver takes the position: past it the answer is Too big, not a refusal.
const POSITIONS: u64 = 300;

/// The names of the kept logs and records.
fn kept() -> Vec<(String, bool)> {
    let names = |dir: &str| -> Vec<String> {
        let dir = std::fs::read_dir(format!("{}/tests/fixtures{dir}", env!("CARGO_MANIFEST_DIR")));
        let files = dir
            .unwrap()
            .map(|f| f.unwrap().file_name().into_string().unwrap());
        files.collect()
    };
    let logs = names("/live").into_iter().filter_map(|f| {
        let log = f.strip_suffix(".txt").filter(|log| !log.ends_with(".deck"))?;
        Some((log.to_string(), true))
    });
    let records = names("").into_iter().filter_map(|f| {
        let name = f.strip_suffix(".json")?;
        let json = common::read(&format!("tests/fixtures/{f}"));
        Record::from_json(&json).ok().map(|_| (name.to_string(), false))
    });
    logs.chain(records).collect()
}

/// Whether the solver answers a goal of this turn at the node.
fn is_answered(cards: &Cards, record: &Record, node: usize, name: &str) -> bool {
    let goal = in_hand_all(&[name]);
    let question = Question {
        cards,
        record,
        node: Some(node),
        goal: &goal,
        horizon: Horizon::ThisTurn,
        going: None,
        speed_ups: SpeedUps::ALL,
        expand: Expand::SHOWN,
        thinning: Thinning::None,
    };
    let attempt = reported_attempt_within(&question, POSITIONS, u64::MAX, 1000, &|_| {});
    serde_json::to_value(&attempt).unwrap()["kind"] != "failed"
}

/// What is wrong at the record's positions, and how many were looked at.
fn check(cards: &Cards, name: &str, record: &Record) -> (Vec<String>, usize) {
    let (mut wrong, mut looked) = (Vec::new(), 0);
    for node in std::iter::once(None).chain((0..record.nodes.len()).map(Some)) {
        let state = fold(record, node).unwrap();
        let viewer = match record.viewpoint {
            Viewer::Player(player) => Some(player),
            Viewer::All => None,
        };
        let asker = match (state.phase, state.turn_player()) {
            (Phase::Setup, _) => viewer.unwrap_or(0),
            (Phase::Play, Some(player)) if viewer.is_none_or(|v| v == player) => player,
            _ => continue,
        };
        // The page has no goals to ask of a player whose decklist it doesn't have.
        let Some(deck) = &record.start.players[asker as usize].deck.contents else {
            continue;
        };
        let Some(first) = deck.iter().find_map(|(print, _)| cards.of_print(print)) else {
            continue;
        };
        looked += 1;
        let found = obstacles(cards, record, node, asker).unwrap();
        let stops: Vec<_> = found.into_iter().filter(|one| one.stops).collect();
        let answered = || match (state.phase, node) {
            (Phase::Play, Some(node)) => is_answered(cards, record, node, &first.name),
            // Setup goals are asked anywhere in it.
            _ => true,
        };
        if !stops.is_empty() && answered() {
            wrong.push(format!("{name} {node:?}: analysed today, stopped by {stops:?}"));
        }
    }
    (wrong, looked)
}

#[test]
fn nothing_stops_a_kept_position_that_is_analysed_today() {
    let kept = kept();
    let next = AtomicUsize::new(0);
    let all: Mutex<(Vec<String>, usize, usize)> = Mutex::default();
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get().div_ceil(2));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                let cards = common::cards();
                while let Some((name, is_log)) = kept.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let record = if *is_log {
                        import_log(&cards, name)
                    } else {
                        Record::from_json(&common::read(&format!("tests/fixtures/{name}.json"))).unwrap()
                    };
                    let (wrong, looked) = check(&cards, name, &record);
                    let mut all = all.lock().unwrap();
                    all.0.extend(wrong);
                    all.1 += looked;
                    all.2 += 1;
                }
            });
        }
    });
    let (wrong, looked, records) = all.into_inner().unwrap();
    println!("{looked} positions of {records} records");
    assert_eq!(records, kept.len());
    assert!(looked > 1500, "only {looked} positions looked at");
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}
