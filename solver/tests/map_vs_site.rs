//! The trial's numbers (#154, ADR 0010): on a kept game's node, "X is Active" answered by the
//! site's solver (the line rules, at the site's default thinning, No thinning, within the
//! site's 2,000,000 positions) beside the map of ways (at the width `WIDTH`, no position
//! budget unless `CAP` is set). By hand, a node at a time, to debug beside the dev map page:
//!
//! `GAME=<game> NODE=<n> [NAME=<name>] [DUMP=1] [CAP=<positions>] [SITE=0] cargo test --release --test map_vs_site -- --ignored --nocapture`
//!
//! Without `NAME`, every Pokémon on the player's Bench or in the hand at the node. A row where
//! the map's floor is below the site's odds is marked `LOST`. `SITE=0` skips the site's solver.
//! The map's progress (build, read, every 100,000 positions) goes to stderr.

use std::time::{Duration, Instant};

use porytools_solver::card_data::Cards;
use porytools_solver::engine::Session;
use porytools_solver::game::Record;
use porytools_solver::solver::map::{Limits, Stop, WIDTH, map_answer_timed};
use porytools_solver::solver::reported_attempt;
use porytools_solver::solver::{
    Attempt, CardGroup, Expand, Goal, GoalAnswer, Horizon, Place, Question, SpeedUps, Thinning,
};

mod common;
use common::cards;
use common::solver::import_log;

/// The site's position cap (`web/src/game/analysis.ts`, `POSITION_CAP`).
const SITE_CAP: u64 = 2_000_000;

const BUILD_CAP: Duration = Duration::from_secs(60);

/// The Pokémon on the player's Bench and in the hand at the node, each name once.
fn names(cards: &Cards, record: &Record, node: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let Ok(s) = Session::at(cards, record.clone(), Some(node), None, 1) else {
        return out;
    };
    let state = s.state();
    let Some(player) = state.turn_player() else {
        return out;
    };
    let p = &state.players[player as usize];
    let bench = p.bench.iter().filter_map(|pk| pk.stack.last().copied());
    for id in bench.chain(p.hand.iter().copied()) {
        if let Some(card) = state.print_of(id).and_then(|pr| cards.of_print(pr))
            && card.stage.is_some()
            && !out.contains(&card.name)
        {
            out.push(card.name.clone());
        }
    }
    out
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

#[test]
#[ignore]
fn the_map_beside_the_site_on_one_node() {
    let (Ok(game), Ok(node)) = (std::env::var("GAME"), std::env::var("NODE")) else {
        panic!("set GAME and NODE");
    };
    let node: usize = node.parse().unwrap();
    porytools_solver::solver::map::report_progress(true);
    let cap: u64 = std::env::var("CAP").ok().map_or(u64::MAX, |c| c.parse().unwrap());
    let cards = cards();
    let record = import_log(&cards, &game);
    let picked = match std::env::var("NAME") {
        Ok(n) => vec![n],
        Err(_) => names(&cards, &record, node),
    };
    println!(
        "| X is Active | site | site positions | site time | map range | stop | positions | pieces | ways | build | valuing | |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|");
    let mut dumps = Vec::new();
    for name in picked {
        let goal = active(&name);
        let question = Question {
            cards: &cards,
            record: &record,
            node: Some(node),
            goal: &goal,
            horizon: Horizon::ThisTurn,
            going: None,
            speed_ups: SpeedUps::ALL,
            expand: Expand::SHOWN,
            thinning: Thinning::None,
        };
        let started = Instant::now();
        let site = if std::env::var("SITE").is_ok_and(|v| v == "0") {
            Attempt::NotAnsweredYet
        } else {
            reported_attempt(&question, SITE_CAP)
        };
        let site_time = started.elapsed();
        let (site_text, site_odds, site_positions) = match &site {
            Attempt::Answer {
                answer: GoalAnswer::AlreadyTrue,
                ..
            } => ("already true".to_string(), Some(1.0), 0),
            Attempt::Answer {
                answer: GoalAnswer::Odds { odds, .. },
                positions,
            } => (format!("{:.4}%", odds * 100.0), Some(*odds), *positions),
            Attempt::TooBig { .. } => ("too big".into(), None, 0),
            Attempt::NotAnsweredYet => ("not answered yet".into(), None, 0),
            Attempt::Failed { message, .. } => (format!("failed: {message}"), None, 0),
        };
        let (map, cost) = map_answer_timed(
            &question,
            Limits {
                width: WIDTH,
                max_positions: cap,
                group_ceilings: true,
            },
            BUILD_CAP,
        );
        let (range, stop, positions, lost) = match &map {
            Ok(a) => {
                let stop = match a.stop {
                    Stop::Explored => "explored",
                    Stop::Width => "width",
                    Stop::Budget => "budget",
                    Stop::NotJudged => "not judged",
                };
                let floor = if a.already_true { 1.0 } else { a.floor };
                let lost = site_odds.is_some_and(|o| floor < o - 1e-9);
                dumps.push((name.clone(), a.dump.clone(), a.not_judged.clone()));
                (
                    format!("{:.4}% to {:.4}%", a.floor * 100.0, a.ceiling * 100.0),
                    stop.to_string(),
                    a.positions,
                    lost,
                )
            }
            Err(e) if cost.build_capped => (format!("build cap: {e}"), "-".into(), 0, false),
            Err(e) => (format!("error: {e}"), "-".into(), 0, false),
        };
        println!(
            "| {name} | {site_text} | {site_positions} | {} ms | {range} | {stop} | {positions} | {} | {} | {} ms | {} ms | {} |",
            site_time.as_millis(),
            cost.pieces,
            cost.ways,
            cost.build.as_millis(),
            cost.valuing.as_millis(),
            if lost { "LOST" } else { "" },
        );
    }
    for (name, dump, not_judged) in dumps {
        for case in &not_judged {
            println!("{name}: not judged yet: {case}");
        }
        if std::env::var("DUMP").is_ok() {
            println!("\n=== {name} is Active: the map ===\n{dump}");
        }
    }
}

/// The trial's first node (#154, #186): the Mega Lucario ex game, node 25, Solrock Active with
/// the Energy for its Retreat Cost, Lunatone Benched. The retreat makes it: 100%, explored, in
/// one position, the draws under the other ways left open.
#[test]
fn node_25_lunatone_is_active_is_answered_by_the_retreat_alone() {
    let cards = cards();
    let record = import_log(&cards, "mlucario-ceruledge");
    let goal = active("Lunatone");
    let question = Question {
        cards: &cards,
        record: &record,
        node: Some(25),
        goal: &goal,
        horizon: Horizon::ThisTurn,
        going: None,
        speed_ups: SpeedUps::ALL,
        expand: Expand::SHOWN,
        thinning: Thinning::None,
    };
    let (map, _) = map_answer_timed(
        &question,
        Limits {
            width: WIDTH,
            max_positions: u64::MAX,
            group_ceilings: true,
        },
        BUILD_CAP,
    );
    let a = map.unwrap();
    assert_eq!(
        (a.floor, a.ceiling, a.stop),
        (1.0, 1.0, Stop::Explored),
        "{}",
        a.dump
    );
    assert_eq!(a.positions, 1, "{}", a.dump);
    let line: Vec<&str> = a.line.iter().map(|p| p.way.as_str()).collect();
    assert_eq!(line, ["retreat"]);
    assert!(a.dump.contains("OPEN WAY  "), "{}", a.dump);
    assert!(!a.dump.contains("chance step"), "{}", a.dump);
}

/// ADR 0012's node (#191): the Mega Lucario ex game, node 23, Solrock Active alone, Fighting
/// Gong and a Basic Fighting Energy in the hand. Fighting Gong is the first look at the deck,
/// so it opens the `Prizes` chance, keyed first by the class "Riolu is Active"'s ceiling reads
/// (Riolu): Fighting Gong takes a Riolu, it's benched, the Energy attached and Solrock
/// retreated, which only all of Riolu prized stops. 99.91%, explored (before #191: 6.71% to
/// 99.91% at the 20,000 budget, the chance in 38,649 groups). In 124 positions with the draws
/// keyed by the lookup (#191); 1,300 with them coarse too (#192): Lunar Cycle's group with
/// no Riolu drawn (83%) and Lillie's Determination's (64%) now outrank Fighting Gong's group
/// with 1 Riolu prized (28%), which the range waits on, so they are valued first.
#[test]
fn node_23_riolu_is_active_is_valued_over_the_coarse_prizes_groups() {
    let cards = cards();
    let record = import_log(&cards, "mlucario-ceruledge");
    let goal = active("Riolu");
    let question = Question {
        cards: &cards,
        record: &record,
        node: Some(23),
        goal: &goal,
        horizon: Horizon::ThisTurn,
        going: None,
        speed_ups: SpeedUps::ALL,
        expand: Expand::SHOWN,
        thinning: Thinning::None,
    };
    let (map, _) = map_answer_timed(
        &question,
        Limits {
            width: WIDTH,
            max_positions: 20_000,
            group_ceilings: true,
        },
        BUILD_CAP,
    );
    let a = map.unwrap();
    println!(
        "node 23, Riolu is Active: {:.4}% to {:.4}%, {:?}, {} positions",
        a.floor * 100.0,
        a.ceiling * 100.0,
        a.stop,
        a.positions
    );
    assert_eq!(a.stop, Stop::Explored, "{}", a.dump);
    assert!(a.ceiling - a.floor < 1e-12, "{}", a.dump);
    assert_eq!(format!("{:.2}", a.floor * 100.0), "99.91", "{}", a.dump);
    assert!(a.positions < 1_500, "{} positions\n{}", a.positions, a.dump);
    let line: Vec<&str> = a.line.iter().map(|p| p.way.as_str()).collect();
    assert!(line.contains(&"Fighting Gong"), "{line:?}\n{}", a.dump);
    assert_eq!(line.last(), Some(&"retreat"), "{}", a.dump);
}
