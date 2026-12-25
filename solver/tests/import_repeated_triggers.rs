//! Repeated triggers (`docs/live-import.md`, Implementation, "Repeated triggers"): Live logs
//! a protecting trigger once per Benched Pokémon it protects, so a run of one card's
//! activations whose lines change nothing on the table is one Trigger action, the Pokémon
//! its lines name listed under it. The questions and the tables don't change.

use porylabs_solver::game::{self, ActionKind, State};
use porylabs_solver::import::{self, ImportInput, ImportResult};

mod common;
use common::{cards, decklist, line_of, read};

const FIXTURES: &[&str] = &["alakazam-dragapult", "alakazam-gengar", "alakazam-mgolisopod"];

fn import_fixture(name: &str) -> (String, ImportResult) {
    let log = read(&format!("tests/fixtures/live/{name}.txt"));
    let input = ImportInput {
        decklist: decklist(&read(&format!("tests/fixtures/live/{name}.deck.txt"))),
        ..Default::default()
    };
    let r = import::import(&log, &cards(), &input);
    assert_eq!(r.stop, None, "{name}");
    (log, r)
}

fn fnv(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

/// The table without its history (which counts actions, not what's on the table), nor the decks the game
/// started with, which a state didn't hold when the fingerprints were taken.
fn table(mut s: State) -> String {
    s.history.clear();
    let start = format!("\"start\":{},", serde_json::to_string(&s.start).unwrap());
    let all = serde_json::to_string(&s).unwrap();
    assert!(all.contains(&start));
    all.replacen(&start, "", 1)
}

/// The questions (all but their node, which counts actions) and the tables at every node,
/// a table the same as the one before it written once.
fn fingerprint(r: &ImportResult) -> String {
    let mut out = String::new();
    for q in &r.questions {
        out.push_str(&format!(
            "{:?}|{}|{}|{:?}|{:?}\n",
            q.key, q.text, q.prompt, q.options, q.current
        ));
    }
    out.push_str(&format!("{:?}\n", r.prints));
    let mut last = String::new();
    for n in 0..r.record.nodes.len() {
        let t = table(game::fold(&r.record, Some(n)).unwrap());
        if t != last {
            out.push_str(&format!("{:016x}\n", fnv(&t)));
            last = t;
        }
    }
    format!("{:016x}", fnv(&out))
}

/// The fingerprints from before this change (the importer making one Trigger action per
/// line): merging a run must leave them as they were. alakazam-mgolisopod's since #224: Risky
/// Ruins' counters are on the Dunsparce Buddy-Buddy Poffin just Benched, not on the identical
/// one Benched before (`import_follow_effect.rs`); its questions are the same. Since #225 it
/// no longer asks which Munkidori used Adrena-Brain on the opponent's turns (three questions);
/// its tables are the same. Since it stopped asking what no node you could analyse tells
/// apart, it doesn't ask which Dunsparce evolved first (both do that turn); same tables.
#[test]
fn the_questions_and_tables_are_as_before() {
    let before = [
        ("alakazam-dragapult", "27d70df8fbd0122f"),
        ("alakazam-gengar", "ac8a885a02e88a18"),
        ("alakazam-mgolisopod", "e57e63cffc6db010"),
    ];
    let mut got = Vec::new();
    for (name, _) in before {
        let (_, r) = import_fixture(name);
        got.push((name, fingerprint(&r)));
    }
    let got: Vec<(&str, &str)> = got.iter().map(|(n, f)| (*n, f.as_str())).collect();
    assert_eq!(got, before);
}

/// Each run of "Battle Cage was activated." lines in the log, with the Pokémon its "Damage to
/// X was prevented." lines name, in order. A run between a Knock Out and the prize card it
/// gives ("A card was added to …'s hand.") isn't one: the importer writes the prize with the
/// Knock Out and drops the quiet triggers between (`take_prizes`).
fn runs_in_log(log: &str) -> Vec<Vec<String>> {
    let mut runs: Vec<Vec<String>> = Vec::new();
    let mut in_run = false;
    for line in log.lines().map(str::trim) {
        if in_run && line.starts_with("A card was added to ") {
            runs.pop();
            in_run = false;
        } else if line == "Battle Cage was activated." {
            if !in_run {
                runs.push(Vec::new());
                in_run = true;
            }
        } else if let Some(name) = line
            .strip_prefix("- Damage to ")
            .and_then(|r| r.strip_suffix(" was prevented."))
            && in_run
        {
            runs.last_mut().unwrap().push(name.to_string());
        } else {
            in_run = false;
        }
    }
    runs
}

/// The Battle Cage Trigger actions in the record, each with the Pokémon listed under it.
fn battle_cage_triggers(r: &ImportResult) -> Vec<Vec<String>> {
    let cards = cards();
    r.record
        .nodes
        .iter()
        .enumerate()
        .filter_map(|(at, n)| match &n.action.kind {
            ActionKind::Trigger { card, affected, .. } => {
                let table = game::fold(&r.record, Some(at)).unwrap();
                let print = table.cards[card].card.as_deref()?;
                (cards.of_print(print)?.name == "Battle Cage").then(|| affected.clone())
            }
            _ => None,
        })
        .collect()
}

#[test]
fn a_run_of_one_cards_quiet_activations_is_one_trigger() {
    for name in FIXTURES {
        let (log, r) = import_fixture(name);
        let runs = runs_in_log(&log);
        assert!(runs.len() >= 2, "{name}: {runs:?}");
        assert_eq!(battle_cage_triggers(&r), runs, "{name}");
    }
}

/// The first run after Phantom Dive in alakazam-dragapult (from the log: Abra twice,
/// Dunsparce three times).
#[test]
fn the_run_lists_the_pokemon_it_protected() {
    let (log, r) = import_fixture("alakazam-dragapult");
    let first = line_of(&log, "Battle Cage was activated.", 0);
    let triggers = battle_cage_triggers(&r);
    assert_eq!(
        triggers[0],
        ["Abra", "Abra", "Dunsparce", "Dunsparce", "Dunsparce"]
    );
    // The Knock Out after the run follows the one Trigger action.
    let at = r
        .record
        .nodes
        .iter()
        .position(|n| matches!(&n.action.kind, ActionKind::Trigger { affected, .. } if !affected.is_empty()))
        .unwrap();
    assert!(
        matches!(r.record.nodes[at + 1].action.kind, ActionKind::KnockOut { .. }),
        "line {first}"
    );
}
