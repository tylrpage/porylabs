//! The trial's numbers (#154, ADR 0010): on a kept game's node, "X is Active" answered by the
//! site's solver (the line rules, at the site's default thinning, No thinning, within the
//! site's 2,000,000 positions) beside the map of ways (at the width `WIDTH`, no position
//! budget unless `CAP` is set). By hand, a node at a time, to debug beside the dev map page:
//!
//! `GAME=<game> NODE=<n> [NAME=<name>] [DUMP=1] [CAP=<positions>] [SITE=0] cargo test --release --test map_vs_site -- --ignored --nocapture`
//!
//! Without `GAME` and `NODE`, the real-node sample's kept nodes (`map_real_nodes`: the last 2
//! kept nodes of each game) one after the other, as for the speed table in `docs/solver.md`.
//!
//! Without `NAME`, every Pokémon on the player's Bench or in the hand at the node. A row where
//! the map's floor is below the site's odds is marked `LOST`. `SITE=0` skips the site's solver.
//! Each row has the map's floor when its positions passed 5,000, 20,000 and 100,000 (with the
//! valuing's time then; "stopped" when it stopped before), and its reads: how many, at how many
//! distinct positions, and the reads of the most read ones (`ReadCounts`).
//! The map's progress (build, read, the floor and time every 5,000 positions, the reads) goes to
//! stderr.

use std::time::{Duration, Instant};

use porylabs_solver::card_data::Cards;
use porylabs_solver::engine::Session;
use porylabs_solver::game::Record;
use porylabs_solver::solver::map::{FloorAt, Limits, Stop, WIDTH, map_answer_timed};
use porylabs_solver::solver::reported_attempt;
use porylabs_solver::solver::{
    Attempt, CardGroup, Expand, Goal, GoalAnswer, Horizon, Place, Question, SpeedUps, Thinning,
};

mod common;
use common::cards;
use common::solver::import_log;
use common::wide_run::{GAMES, kept};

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

/// The real-node sample's kept nodes (`map_real_nodes`): the last 2 kept nodes of each game.
fn sample() -> Vec<(&'static str, usize)> {
    let kept = kept();
    let mut out = Vec::new();
    for game in GAMES {
        let mut nodes: Vec<usize> = kept.iter().filter(|k| k.game == game).map(|k| k.node).collect();
        nodes.sort_unstable();
        nodes.dedup();
        let mut last: Vec<usize> = nodes.iter().rev().take(2).copied().collect();
        last.reverse();
        out.extend(last.into_iter().map(|n| (game, n)));
    }
    out
}

/// The floor when the positions first passed `at`, with the valuing's time then, or the last
/// floor when the map stopped before.
fn floor_at(floors: &[FloorAt], at: u64) -> String {
    match floors.iter().find(|f| f.positions >= at) {
        Some(f) => format!("{:.2}% ({} ms)", f.floor * 100.0, f.time.as_millis()),
        None => floors.last().map_or("-".into(), |f| {
            format!("{:.2}%, stopped at {}", f.floor * 100.0, f.positions)
        }),
    }
}

#[test]
#[ignore]
fn the_map_beside_the_site_on_one_node() {
    let runs: Vec<(String, usize)> = match (std::env::var("GAME"), std::env::var("NODE")) {
        (Ok(game), Ok(node)) => vec![(game, node.parse().unwrap())],
        (Err(_), Err(_)) => sample().into_iter().map(|(g, n)| (g.to_string(), n)).collect(),
        _ => panic!("set GAME and NODE, or neither for the sample"),
    };
    porylabs_solver::solver::map::report_progress(true);
    let cap: u64 = std::env::var("CAP").ok().map_or(u64::MAX, |c| c.parse().unwrap());
    let cards = cards();
    println!(
        "| game | node | X is Active | site | site positions | site time | map range | stop | positions | pieces | ways | build | valuing | floor at 5k | 20k | 100k | reads | distinct | most read | |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|");
    for (game, node) in runs {
        let record = import_log(&cards, &game);
        let picked = match std::env::var("NAME") {
            Ok(n) => vec![n],
            Err(_) => names(&cards, &record, node),
        };
        let dumps = picked
            .into_iter()
            .filter_map(|name| one_row(&cards, &record, &game, node, name, cap))
            .collect::<Vec<_>>();
        for (name, dump, not_judged) in dumps {
            for case in &not_judged {
                println!("{game} node {node}, {name}: not judged yet: {case}");
            }
            if std::env::var("DUMP").is_ok() {
                println!("\n=== {name} is Active: the map ===\n{dump}");
            }
        }
    }
}

/// One row of the trial: "`name` is Active" at the node by the site's solver and the map. The
/// map's dump and cases not judged, when it answered.
fn one_row(
    cards: &Cards,
    record: &Record,
    game: &str,
    node: usize,
    name: String,
    cap: u64,
) -> Option<(String, String, Vec<String>)> {
    let goal = active(&name);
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
    let mut dump = None;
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
            dump = Some((name.clone(), a.dump.clone(), a.not_judged.clone()));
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
    let (reads, distinct, most) = cost
        .reads
        .as_ref()
        .map_or(("-".into(), "-".into(), "-".into()), |r| {
            let most: Vec<String> = r.most.iter().map(u64::to_string).collect();
            (r.reads.to_string(), r.distinct.to_string(), most.join(", "))
        });
    println!(
        "| {game} | {node} | {name} | {site_text} | {site_positions} | {} ms | {range} | {stop} | {positions} | {} | {} | {} ms | {} ms | {} | {} | {} | {reads} | {distinct} | {most} | {} |",
        site_time.as_millis(),
        cost.pieces,
        cost.ways,
        cost.build.as_millis(),
        cost.valuing.as_millis(),
        floor_at(&cost.floors, 5_000),
        floor_at(&cost.floors, 20_000),
        floor_at(&cost.floors, 100_000),
        if lost { "LOST" } else { "" },
    );
    dump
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
/// with 1 Riolu prized (28%), which the range waits on, so they are valued first. 2,528 with
/// a way's needs made lazily (#200): each way to a need goes on to the rest of the line, where
/// only the need's line with the fewest plays did, so more lines reach a chance step (2,201
/// tried, 996 before) and more groups are listed (69, 37 before).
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
    // 11,029 since Team Rocket's Petrel got its card file (#274): it finds any Trainer card of the deck.
    assert!(a.positions < 12_000, "{} positions\n{}", a.positions, a.dump);
    let line: Vec<&str> = a.line.iter().map(|p| p.way.as_str()).collect();
    assert!(line.contains(&"Fighting Gong"), "{line:?}\n{}", a.dump);
    assert_eq!(line.last(), Some(&"retreat"), "{}", a.dump);
}
