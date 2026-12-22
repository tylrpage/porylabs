//! The forward search against the exhaustive search (`docs/solver.md`, "The forward search"):
//! on real nodes, never above it, and equal wherever a thinner deck isn't what makes the
//! difference.

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use porylabs_solver::card_data::Cards;
use porylabs_solver::game::Record;
use porylabs_solver::solver::by_thinning::without_thinning;
use porylabs_solver::solver::forward::{Found, forward};
use porylabs_solver::solver::{
    CardGroup, Expand, Goal, GoalOdds, Horizon, Place, Question, SpeedUps, Thinning, odds_within,
};

mod common;
use common::solver::{import_log, in_hand_all};
use common::wide_run::{GAMES, Reference, kept};

/// Why the odds are below the exhaustive search's, when it isn't only that it thins the deck
/// (`by_thinning.rs` decides it on the engine).
fn lower_by_more_than_thinning(question: &Question, odds: f64) -> Option<String> {
    match without_thinning(question, SpeedUps::ALL, 1_000_000) {
        Ok((_, most)) if odds >= most - 1e-9 => None,
        Ok((_, most)) => Some(format!("{most} with no play that only thins")),
        Err(e) => Some(format!("not known whether by thinning: {e:?}")),
    }
}

/// What is wrong with a search cut off partway: every floor it gives, on the way and at the
/// end, is at most the exact odds, and they never fall.
fn cut_off_claims_too_much(question: &Question, exact: f64) -> Option<String> {
    [1, 300, 1_000, 3_000].into_iter().find_map(|most| {
        let mut floors = Vec::new();
        let found = forward(question, &|n| n >= most, &mut |floor| floors.push(floor.odds)).unwrap();
        if let Found::Odds(odds) = found {
            floors.push(odds.odds);
        }
        let over = floors.iter().any(|floor| *floor > exact + 1e-9);
        let falls = floors.windows(2).any(|w| w[1] < w[0]);
        (over || falls).then(|| format!("cut off at {most}: {floors:?}, exactly {exact}"))
    })
}

fn active(name: &str) -> Goal {
    Goal::InPlay {
        cards: CardGroup {
            names: vec![name.into()],
            prints: Vec::new(),
        },
        at_least: 1,
        place: Place::Active,
    }
}

fn question<'a>(cards: &'a Cards, record: &'a Record, node: usize, goal: &'a Goal) -> Question<'a> {
    Question {
        cards,
        record,
        node: Some(node),
        goal,
        horizon: Horizon::ThisTurn,
        going: None,
        speed_ups: SpeedUps::ALL,
        expand: Expand::SHOWN,
        thinning: Thinning::None,
    }
}

/// The forward search's odds within `most` positions; `None` past them.
fn searched(question: &Question, most: u64) -> Option<f64> {
    match forward(question, &|n| n >= most, &mut |_| {}).unwrap() {
        Found::AlreadyTrue => Some(1.0),
        Found::Odds(odds) => {
            let apart = &odds.work.told_apart;
            assert!(apart.is_empty(), "merged at a draw, told apart later: {apart:?}");
            odds.whole.then_some(odds.odds)
        }
    }
}

/// Every `every`th of the wide run's nodes that both searches finish within `most` positions:
/// how many, and what is wrong with any.
fn against_the_exhaustive_search(every: usize, most: u64) -> (usize, Vec<String>) {
    let nodes: Vec<Reference> = kept().into_iter().step_by(every).collect();
    let next = AtomicUsize::new(0);
    let found = Mutex::new((0, Vec::new()));
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism()
            .map_or(4, |n| n.get() / 2)
            .max(1)
        {
            let work = || {
                let cards = common::cards();
                let records: HashMap<&str, _> = GAMES
                    .iter()
                    .map(|game| (*game, import_log(&cards, game)))
                    .collect();
                while let Some(at) = nodes.get(next.fetch_add(1, Ordering::SeqCst)) {
                    let names: Vec<&str> = at.goal.iter().map(String::as_str).collect();
                    let goal = in_hand_all(&names);
                    let record = &records[at.game.as_str()];
                    let node = Some(at.node);
                    let exhaustive = match odds_within(
                        &cards,
                        record,
                        node,
                        &goal,
                        Horizon::ThisTurn,
                        SpeedUps::ALL,
                        most,
                    ) {
                        Ok((GoalOdds::Odds { odds }, _)) => odds,
                        Ok((GoalOdds::AlreadyTrue, _)) => 1.0,
                        Err(_) => continue,
                    };
                    let question = question(&cards, record, at.node, &goal);
                    let Some(odds) = searched(&question, most) else {
                        continue;
                    };
                    let claim = cut_off_claims_too_much(&question, exhaustive);
                    let more = match odds < exhaustive - 1e-9 {
                        true => lower_by_more_than_thinning(&question, odds),
                        false => (odds > exhaustive + 1e-9).then(|| "above it".to_string()),
                    };
                    let mut found = found.lock().unwrap();
                    found.0 += 1;
                    if let Some(wrong) = claim {
                        found
                            .1
                            .push(format!("{} {} {:?}: {wrong}", at.game, at.node, at.goal));
                    }
                    if let Some(more) = more {
                        found.1.push(format!(
                            "{} {} {:?}: {odds}, the exhaustive search {exhaustive}: {more}",
                            at.game, at.node, at.goal
                        ));
                    }
                }
            };
            std::thread::Builder::new()
                .stack_size(256 << 20)
                .spawn_scoped(scope, work)
                .unwrap();
        }
    });
    found.into_inner().unwrap()
}

#[test]
fn a_sample_of_real_nodes_has_the_exhaustive_searchs_odds() {
    let (compared, wrong) = against_the_exhaustive_search(24, 5_000);
    assert!(compared >= 15, "only {compared} compared");
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// "X is Active" on real nodes, where switches, retreats and Bench spots matter: every goal
/// both searches finish has the same odds.
#[test]
#[ignore = "by hand: about a minute in release"]
fn who_is_active_has_the_exhaustive_searchs_odds() {
    let cards = common::cards();
    let mut compared = 0;
    let mut wrong = Vec::new();
    for game in GAMES {
        let record = import_log(&cards, game);
        let path = record.path_to(record.main_line_end().unwrap());
        for &node in path.iter().step_by(9) {
            for name in [
                "Riolu",
                "Hariyama",
                "Lunatone",
                "Abra",
                "Alakazam",
                "Dudunsparce",
                "Genesect",
            ] {
                let goal = active(name);
                let exhaustive = match odds_within(
                    &cards,
                    &record,
                    Some(node),
                    &goal,
                    Horizon::ThisTurn,
                    SpeedUps::ALL,
                    3_000,
                ) {
                    Ok((GoalOdds::Odds { odds }, _)) => odds,
                    _ => continue,
                };
                let question = question(&cards, &record, node, &goal);
                let Some(odds) = searched(&question, 20_000) else {
                    continue;
                };
                compared += 1;
                if let Some(claim) = cut_off_claims_too_much(&question, exhaustive) {
                    wrong.push(format!("{game} {node} {name}: {claim}"));
                }
                if (odds - exhaustive).abs() > 1e-9 {
                    wrong.push(format!(
                        "{game} {node} {name}: {odds}, the exhaustive search {exhaustive}"
                    ));
                }
            }
        }
    }
    println!("{compared} compared, {} wrong", wrong.len());
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
#[ignore = "by hand: about a minute in release"]
fn every_real_node_has_the_exhaustive_searchs_odds() {
    let every = std::env::var("EVERY").map_or(1, |n| n.parse().unwrap());
    let (compared, wrong) = against_the_exhaustive_search(every, 20_000);
    println!("{compared} compared, {} wrong", wrong.len());
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Alakazam mirror, node 109: the Bench is full, Genesect is in the hand, a Dunsparce that can
/// evolve is on the Bench and Lillie's Clefairy ex, with 2 Energy, is Active. Dawn finds
/// Dudunsparce, its Run Away Draw shuffles it into the deck, Genesect takes the free spot, and
/// the Active retreats to it. Every step is certain.
#[test]
fn an_ability_that_leaves_the_bench_makes_room_for_a_basic() {
    let cards = common::cards();
    let record = import_log(&cards, "alakazam-mirror");
    let goal = active("Genesect");
    let question = question(&cards, &record, 109, &goal);
    let odds = searched(&question, 400_000).expect("found within the cap");
    assert!((odds - 1.0).abs() < 1e-9, "{odds}");
}

/// Mega Lucario game, node 47: Solrock, Lunatone and Meowth ex are in play, with Riolu, Mega
/// Lucario ex and Hariyama in the hand. A Pokémon can't evolve the turn it comes into play, so
/// neither Evolution can be Active this turn, whatever is drawn: 0, and at once.
#[test]
fn a_pokemon_that_cant_come_into_play_this_turn_is_a_final_0() {
    let cards = common::cards();
    let record = import_log(&cards, "mlucario-ceruledge");
    for name in ["Mega Lucario ex", "Hariyama"] {
        let goal = active(name);
        let odds = searched(&question(&cards, &record, 47, &goal), 300);
        assert_eq!(odds, Some(0.0), "{name}");
    }
}
