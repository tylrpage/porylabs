//! Playing an attack or the end of the turn from every position of the imported Live games
//! (`docs/adding-plays.md`, "Playing"): the plays end, the records they make are sound, and nothing stops
//! the engine but what the page says it can't ask yet.

mod common;

use std::collections::BTreeMap;

use common::{cards, decklist, read};
use porylabs_solver::card_data::Cards;
use porylabs_solver::engine::{Command, Outcome, Pick, PlayMove, PlayWaits, play_on};
use porylabs_solver::game::action::Coin;
use porylabs_solver::game::{Record, check, fold};
use porylabs_solver::import::{self, ImportInput};

fn fixtures() -> Vec<String> {
    let dir = format!("{}/tests/fixtures/live", env!("CARGO_MANIFEST_DIR"));
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| {
            let name = e.unwrap().file_name().into_string().unwrap();
            name.strip_suffix(".deck.txt").map(String::from)
        })
        .collect();
    names.sort();
    names
}

fn game(name: &str, cards: &Cards) -> Record {
    let input = ImportInput {
        decklist: decklist(&read(&format!("tests/fixtures/live/{name}.deck.txt"))),
        ..Default::default()
    };
    import::import(&read(&format!("tests/fixtures/live/{name}.txt")), cards, &input).record
}

/// What came of the plays of one game: how many were kept, how many the page can't ask or that need a
/// card named, and everything wrong.
#[derive(Default)]
struct Found {
    kept: usize,
    not_yet: BTreeMap<String, usize>,
    wrong: Vec<String>,
}

/// Every answer the engine may take to this, one after another. A flip is heads while `heads`, then tails ("Flip a coin until you get tails").
fn answers(waits: &PlayWaits, heads: bool) -> Vec<PlayMove> {
    match waits {
        PlayWaits::Pick {
            options, min, only, ..
        } => {
            let picks = match only.first() {
                Some(set) => set.clone(),
                None => options.iter().take(*min.max(&1) as usize).map(|o| o.id).collect(),
            };
            vec![PlayMove::Picks(picks.into_iter().map(Pick::Card).collect())]
        }
        PlayWaits::YesNo { yes, .. } => vec![PlayMove::Picks(yes.clone())],
        PlayWaits::Flip { .. } => {
            let coin = if heads { Coin::Heads } else { Coin::Tails };
            vec![PlayMove::Outcome(Outcome::Coin(coin))]
        }
        PlayWaits::Cards { count, pool, .. } => {
            let all: Vec<&String> = pool
                .iter()
                .flat_map(|(p, n)| std::iter::repeat_n(p, *n as usize))
                .collect();
            let count = *count as usize;
            (0..=all.len().saturating_sub(count))
                .map(|i| {
                    let cards = all[i..].iter().take(count).map(|p| p.to_string()).collect();
                    PlayMove::Outcome(Outcome::Cards(cards))
                })
                .collect()
        }
        _ => Vec::new(),
    }
}

fn play_out(cards: &Cards, record: &Record, node: usize, command: Command, found: &mut Found) {
    let what = format!("node {node}, {command:?}");
    let mut moves = vec![PlayMove::Command(command)];
    let mut played = match play_on(cards, record, Some(node), &moves) {
        Ok(played) => played,
        Err(e) => return found.wrong.push(format!("{what}: {e}")),
    };
    for _ in 0..40 {
        if let Some(nodes) = played.nodes {
            let mut after = record.clone();
            after.nodes.extend(nodes);
            let errors = check(&after);
            if !errors.is_empty() {
                found.wrong.push(format!("{what}: {moves:?} makes {errors:?}"));
            }
            found.kept += 1;
            return;
        }
        let said = match &played.waits {
            PlayWaits::CantAsk => Some("can't ask".to_string()),
            PlayWaits::NotNamed => Some("not named".to_string()),
            PlayWaits::Stuck { why } if why.starts_with("Unsupported") => Some(why.clone()),
            _ => None,
        };
        if let Some(said) = said {
            *found.not_yet.entry(said).or_default() += 1;
            return;
        }
        let heads = moves.len() < 6;
        let next = answers(&played.waits, heads).into_iter().find_map(|answer| {
            moves.push(answer);
            let next = play_on(cards, record, Some(node), &moves).ok();
            if next.is_none() {
                moves.pop();
            }
            next
        });
        match next {
            Some(next) => played = next,
            None => {
                return found
                    .wrong
                    .push(format!("{what}: no answer to {:?}", played.waits));
            }
        }
    }
    found.wrong.push(format!("{what}: 40 answers and not over"));
}

/// Each position where a turn stands: the end of the turn and every attack offered.
fn every_play(name: &str, cards: &Cards) -> Found {
    let record = game(name, cards);
    let mut found = Found::default();
    for node in 0..record.nodes.len() {
        let state = fold(&record, Some(node)).unwrap();
        let opened = match play_on(cards, &record, Some(node), &[]) {
            Ok(opened) => opened,
            Err(e) => {
                found.wrong.push(format!("node {node}: {e}"));
                continue;
            }
        };
        let PlayWaits::Turn { player, attacks, .. } = opened.waits else {
            continue;
        };
        if opened.nodes.is_none() && state.turn_player() != Some(player) {
            found
                .wrong
                .push(format!("node {node}: player {player}'s attacks out of turn"));
        }
        if opened.nodes.is_some() {
            continue;
        }
        play_out(cards, &record, node, Command::EndTurn, &mut found);
        for a in attacks.iter().filter(|a| a.refused.is_none()) {
            play_out(
                cards,
                &record,
                node,
                Command::Attack { attack: a.attack },
                &mut found,
            );
        }
    }
    found
}

#[test]
fn every_attack_and_turn_end_of_the_live_games_plays_out() {
    let names = fixtures();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let all = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                let cards = cards();
                while let Some(name) = names.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    let start = std::time::Instant::now();
                    let found = every_play(name, &cards);
                    let secs = start.elapsed().as_secs_f32();
                    println!("{name}: {} kept, {:?}, {secs:.1} s", found.kept, found.not_yet);
                    all.lock().unwrap().push((name, found));
                }
            });
        }
    });
    let all = all.into_inner().unwrap();
    let wrong: Vec<String> = all
        .iter()
        .flat_map(|(name, f)| f.wrong.iter().map(move |w| format!("{name}, {w}")))
        .collect();
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
    let kept: usize = all.iter().map(|(_, f)| f.kept).sum();
    assert!(kept > names.len(), "{kept} plays kept");
}
