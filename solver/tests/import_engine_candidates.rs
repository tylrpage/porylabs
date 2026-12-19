//! A logged play's candidates are the copies the engine allows (`docs/live-import.md`,
//! Implementation, "No question whose answer changes nothing", second rule).

use porylabs_solver::import::{self, ImportInput, ImportResult, PlayedPrints};

mod common;
use common::{cards, decklist, line_of, read};

/// Every fixture log with a decklist.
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

/// The fixture imported twice: as is, then with every print the first import offered for
/// the opponent's names, so the per-copy questions stay. Its print questions and the
/// questions of the second import.
fn questions(name: &str) -> (ImportResult, ImportResult) {
    let cards = cards();
    let log = read(&format!("tests/fixtures/live/{name}.txt"));
    let mut input = ImportInput {
        decklist: decklist(&read(&format!("tests/fixtures/live/{name}.deck.txt"))),
        ..Default::default()
    };
    let first = import::import(&log, &cards, &input);
    input.played = first
        .prints
        .iter()
        .map(|p| PlayedPrints {
            name: p.name.clone(),
            prints: p.options.clone(),
        })
        .collect();
    let second = import::import(&log, &cards, &input);
    (first, second)
}

/// Per fixture: the opponent's print questions of the first import and the questions of
/// the second, from before the importer asked the engine (#222).
const BEFORE: &[(&str, usize, usize)] = &[
    ("alakazam-dragapult", 0, 3),
    ("alakazam-dragapult-2", 0, 2),
    ("alakazam-gengar", 1, 8),
    ("alakazam-hydrapple", 2, 14),
    ("alakazam-igglybuff", 0, 0),
    ("alakazam-mabomasnow", 0, 5),
    ("alakazam-mgolisopod", 2, 10),
    ("alakazam-mirror", 2, 13),
    ("alakazam-mkangaskhan", 0, 0),
    ("alakazam-mlucario", 1, 5),
    ("alakazam-mlucario-2", 1, 4),
    ("alakazam-mrayquaza", 0, 0),
    ("alakazam-mrayquaza-2", 0, 0),
    ("alakazam-mrayquaza-3", 0, 3),
    ("alakazam-ogerpon-meganium", 0, 10),
    ("alakazam-ogerpon-venusaur", 0, 7),
    ("alakazam-ragingbolt", 0, 4),
    ("alakazam-talonflame", 0, 3),
    ("dhelmise-dipplin", 4, 23),
    ("dipplin-academy-at-night", 0, 5),
    ("flead-nszoro", 0, 0),
    ("mlucario-ceruledge", 1, 7),
    ("mlucario-ogerpon-gravity", 1, 4),
    ("mrayquaza-meganium-ids", 0, 4),
    ("mrayquaza-ogerpon", 0, 2),
    ("opponent-search-finds-bottom", 0, 0),
    ("ptcgl-game", 1, 2),
    ("q-board-opponent", 0, 3),
    ("q-board-you", 0, 3),
    ("q-dialogs", 1, 5),
    ("search-finds-bottom", 0, 0),
    ("special-red-card-bottom", 0, 0),
    ("special-red-card-own-bottom", 0, 0),
    ("venusaur-solar-transfer", 0, 4),
];

#[test]
fn no_fixture_asks_more_than_before_and_every_one_imports() {
    let names = fixtures();
    assert_eq!(
        names,
        BEFORE.iter().map(|(n, ..)| n.to_string()).collect::<Vec<_>>(),
        "a fixture added: give it its count"
    );
    let mut fewer = Vec::new();
    for &(name, prints, asked) in BEFORE {
        let (first, second) = questions(name);
        assert_eq!(first.stop, None, "{name}");
        assert_eq!(second.stop, None, "{name}");
        assert!(first.prints.len() <= prints, "{name}: {:?}", first.prints);
        assert!(second.questions.len() <= asked, "{name}: {:?}", second.questions);
        if (first.prints.len(), second.questions.len()) != (prints, asked) {
            fewer.push((name, first.prints.len(), second.questions.len()));
        }
    }
    println!("fewer than before: {fewer:?}");
}

/// alakazam-mkangaskhan with the opponent's second Mega Kangaskhan ex Benched before the
/// Active one uses Run Errand ("if this Pokémon is in the Active Spot"): only the Active can
/// have used it, so it isn't asked.
#[test]
fn an_ability_only_one_copy_may_use_is_not_asked() {
    let played = "Opponent played Mega Kangaskhan ex to the Bench.\n";
    let used = "Opponent's Mega Kangaskhan ex used Run Errand.\n- Opponent drew 2 cards.\n";
    let log = read("tests/fixtures/live/alakazam-mkangaskhan.txt").replacen(
        &format!("{used}{played}"),
        &format!("{played}{used}"),
        1,
    );
    let input = ImportInput {
        decklist: decklist(&read("tests/fixtures/live/alakazam-mkangaskhan.deck.txt")),
        ..Default::default()
    };
    let r = import::import(&log, &cards(), &input);
    assert_eq!(r.stop, None);
    let line = line_of(&log, "Opponent's Mega Kangaskhan ex used Run Errand.", 1);
    // The Bench holds the second one by then.
    assert_eq!(
        line_of(&log, "Opponent played Mega Kangaskhan ex to the Bench.", 1),
        line - 1
    );
    let asked: Vec<_> = r.questions.iter().filter(|q| q.key.line == line).collect();
    assert!(asked.is_empty(), "{asked:?}");
}

/// A hand-written log: the opponent's two Dudunsparce on the Bench, one damaged by your
/// attack while it was their Active, then one uses Run Away Draw ("Once during your turn …").
/// Either may use it, and the log never tells which (the shuffle names the same cards), so
/// which one did is still asked.
const TWO_DUDUNSPARCE: &str = "Setup
Player chose heads for the opening coin flip.
Opponent won the coin toss.
Opponent decided to go first.
Player drew 7 cards for the opening hand.
- 7 drawn cards.
   • Riolu, Mega Lucario ex, Basic Fighting Energy, Basic Fighting Energy, Basic Fighting Energy, Ultra Ball, Ultra Ball
Opponent drew 7 cards for the opening hand.
- 7 drawn cards.
Player played Riolu to the Active Spot.
Opponent played Dunsparce to the Active Spot.

Opponent's Turn
Opponent drew a card.
Opponent played Dunsparce to the Bench.
Opponent played Riolu to the Bench.
Opponent ended their turn.

Player's Turn
Player drew Basic Fighting Energy.
Player attached Basic Fighting Energy to Riolu in the Active Spot.
Player's Riolu used Accelerating Stab on Opponent's Dunsparce for 60 damage. Opponent's Dunsparce took 30 more damage because of Fighting Weakness.
- Damage breakdown:
   • Base damage: 30 damage
   • Weakness to Fighting: 30 damage
   • Total damage: 60 damage


Opponent's Turn
Opponent drew a card.
Opponent attached Basic Fire Energy to Dunsparce in the Active Spot.
Opponent retreated Dunsparce to the Bench.
- Basic Fire Energy was discarded from Opponent's Dunsparce.
Opponent's Riolu is now in the Active Spot.
Opponent evolved Dunsparce to Dudunsparce on the Bench.
Opponent evolved Dunsparce to Dudunsparce on the Bench.
Opponent's Dudunsparce used Run Away Draw.
- Opponent drew 3 cards.
- Opponent shuffled 2 cards into their deck.
   • Dudunsparce, Dunsparce
Opponent ended their turn.
";

#[test]
fn an_ability_two_copies_may_use_is_still_asked() {
    let input = ImportInput {
        decklist: decklist(&read("tests/fixtures/live/q-board-opponent.deck.txt")),
        ..Default::default()
    };
    let log = TWO_DUDUNSPARCE;
    let r = import::import(log, &cards(), &input);
    assert_eq!(r.stop, None);
    let line = line_of(log, "Opponent's Dudunsparce used Run Away Draw.", 0);
    let asked: Vec<_> = r.questions.iter().filter(|q| q.key.line == line).collect();
    let [q] = asked[..] else {
        panic!(
            "{:?}",
            r.questions
                .iter()
                .map(|q| (q.key.line, &q.prompt))
                .collect::<Vec<_>>()
        );
    };
    assert_eq!(q.prompt, "Which Dudunsparce used Run Away Draw?");
    assert_eq!(q.options.len(), 2);
}
