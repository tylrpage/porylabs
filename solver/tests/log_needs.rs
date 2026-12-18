//! What a decklist needs to fit a PTCG Live log (`import::log_needs`), on the real games
//! (60-card decks; the made-up logs with smaller decks reach the bottom of the deck sooner
//! than a 60-card deck would): the game's own decklist always has it.

use std::collections::BTreeMap;

use porytools_solver::import;

mod common;
use common::{cards, decklist, read};

/// The real games' fixture names: every log whose decklist has 60 cards.
fn real_games() -> Vec<String> {
    let dir = format!("{}/tests/fixtures/live", env!("CARGO_MANIFEST_DIR"));
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| {
            let file = e.unwrap().file_name().into_string().unwrap();
            let name = file.strip_suffix(".deck.txt")?.to_string();
            let deck = decklist(&read(&format!("tests/fixtures/live/{file}")));
            (deck.iter().map(|(_, n)| n).sum::<u32>() == 60).then_some(name)
        })
        .collect();
    names.sort();
    names
}

#[test]
fn the_games_own_decklist_has_what_its_log_needs() {
    let cards = cards();
    let games = real_games();
    assert!(games.len() >= 20, "{games:?}");
    for name in games {
        let log = read(&format!("tests/fixtures/live/{name}.txt"));
        let mut listed: BTreeMap<String, u32> = BTreeMap::new();
        for (print, count) in decklist(&read(&format!("tests/fixtures/live/{name}.deck.txt"))) {
            let card = cards
                .of_print(&print)
                .unwrap_or_else(|| panic!("{name}: {print}"));
            *listed.entry(card.name.clone()).or_default() += count;
        }
        let needs = import::log_needs(&log, &cards);
        assert!(!needs.is_empty(), "{name}");
        for need in &needs {
            let has = listed.get(&need.name).copied().unwrap_or(0);
            assert!(
                has >= need.copies,
                "{name}: {} needs {}, has {has}",
                need.name,
                need.copies
            );
        }
    }
}

#[test]
fn copies_are_the_most_the_log_shows_at_once() {
    let needs = import::log_needs(&read("tests/fixtures/live/flead-nszoro.txt"), &cards());
    let copies = |name: &str| needs.iter().find(|n| n.name == name).map(|n| n.copies);
    // Line 165: your Dipplin is Knocked Out (to the discard pile); line 189: Poké Pad draws
    // a Dipplin, evolved onto Applin; line 214: a Dipplin is a prize you take. Three at once.
    assert_eq!(copies("Dipplin"), Some(3));
    // Your one Ultra Ball (line 21); the one at lines 147-149 is the opponent's.
    assert_eq!(copies("Ultra Ball"), Some(1));
    // Only the opponent's cards aren't yours to need.
    assert_eq!(copies("N's Zorua"), None);
    assert_eq!(copies("Budew"), None);
}
