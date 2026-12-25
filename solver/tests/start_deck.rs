//! What a player's deck started as is asked of the position (`State::start_deck`, `docs/game-format.md`, "Start"): each
//! set-up board has its own decks, so code that reads the record's `start`, or the decklist the record was
//! given, answers wrongly on a board. This finds such code in `solver/src`, `web/src` and `web/scripts` (not their tests): the
//! places that may read them are listed with why, and any other fails. Then two boards and the game beside them.

mod common;

use std::path::{Path, PathBuf};

use porylabs_solver::game::record::{BLANK, Contents};
use porylabs_solver::game::{
    Id, Placed, Record, Viewer, Zone, add_by_hand, check, fold, knowledge, name_card, place_cards,
    placed_cards, project, set_up_from, type_deck,
};

/// What the code calls a record: a `start` taken from one of these is a read, whatever is done with it. Of any other
/// name, `.start.players` is one.
const RECORDS: [&str; 9] = [
    "record", "record()", "game", "known", "seen", "bare", "out", "copy", "replay",
];

/// (file, how many reads, why).
const ALLOWED: [(&str, usize, &str); 8] = [
    (
        "solver/src/game/state.rs",
        1,
        "the one answer: `State::start_deck`",
    ),
    (
        "web/src/replay/setUp.ts",
        1,
        "the page's `startDeck`, which asks the state",
    ),
    (
        "web/src/game/replay.ts",
        3,
        "puts both players' views of a state together",
    ),
    ("solver/src/game/project.rs", 1, "hides the other player's deck"),
    (
        "solver/src/game/set_up.rs",
        3,
        "makes a new board's decks from a new game's",
    ),
    (
        "solver/src/engine/blank_cards.rs",
        2,
        "tests: no board changes it",
    ),
    (
        "web/src/pages/Replay.tsx",
        2,
        "asks whether it is the same record's start, not what is in it",
    ),
    (
        "web/src/replay/replayName.ts",
        1,
        "the decklist the player gave, to use again in another Replay",
    ),
];

fn in_name(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// `code` without the folds' starts: `State::new_game(&….start)`, whose decks a board's own replace. One whose
/// decks are read at once stays.
fn without_folds(code: &str) -> String {
    const FOLD: &str = "State::new_game(&";
    let mut out = String::new();
    let mut rest = code;
    while let Some(at) = rest.find(FOLD) {
        let (before, call) = rest.split_at(at + FOLD.len());
        out.push_str(before);
        let end = call.find(".start)").map(|n| n + ".start)".len());
        let is_fold = |end: &usize| {
            let whose = &call[..*end - ".start)".len()];
            whose.chars().all(|c| in_name(c) || ".()".contains(c)) && !call[*end..].starts_with(".players")
        };
        rest = &call[end.filter(is_fold).unwrap_or(0)..];
    }
    out + rest
}

/// The reads in `code`.
fn reads(code: &str) -> usize {
    let lines = code.lines().map(|line| line.split("//").next().unwrap());
    let code: String = lines
        .flat_map(str::chars)
        .filter(|c| !c.is_whitespace())
        .collect();
    let code = without_folds(&code);
    let starts = code.match_indices(".start").filter(|(at, read)| {
        let (before, after) = (&code[..*at], &code[at + read.len()..]);
        let of_a_record = RECORDS.iter().any(|name| {
            let rest = before.strip_suffix(name);
            rest.is_some_and(|rest| !rest.ends_with(in_name))
        });
        !after.starts_with(in_name)
            && (of_a_record || after.starts_with(".players") || after.starts_with(").players"))
    });
    // Taken out of a record by a pattern; a match arm's (`=>`) is a `setUp`'s own.
    let taken = ["{start}=", ",start}="]
        .iter()
        .flat_map(|read| code.match_indices(read));
    let taken = taken.filter(|(at, read)| !code[at + read.len()..].starts_with('>'));
    let listed = ["].decklist", "]?.decklist"]
        .iter()
        .map(|read| code.matches(read).count());
    starts.count() + taken.count() + listed.sum::<usize>()
}

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.is_dir() {
            if !["tests", "types", "wasm", "fixtures"].contains(&name.as_str()) {
                sources(&path, out);
            }
        } else if (name.ends_with(".rs") || name.ends_with(".ts") || name.ends_with(".tsx"))
            && !name.contains(".test.")
        {
            out.push(path);
        }
    }
}

#[test]
fn nothing_reads_the_records_start_for_what_a_deck_started_as() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut files = Vec::new();
    for dir in ["solver/src", "web/src", "web/scripts"] {
        sources(&root.join(dir), &mut files);
    }
    assert!(files.len() > 100, "{}", files.len());
    let mut wrong = Vec::new();
    for file in files {
        let name = file
            .strip_prefix(root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        let found = reads(&std::fs::read_to_string(&file).unwrap());
        let allowed = ALLOWED
            .iter()
            .find(|(f, ..)| *f == name)
            .map_or(0, |(_, n, _)| *n);
        if found != allowed {
            wrong.push(format!("{name}: {found} reads, {allowed} allowed"));
        }
    }
    assert!(
        wrong.is_empty(),
        "ask the position (`State::start_deck`, or `startDeck` on the page):\n{wrong:#?}"
    );
}

#[test]
fn a_reader_that_goes_around_the_position_is_found() {
    for (code, expected) in [
        ("let d = &s.record()\n    .start\n    .players[0].deck;", 1),
        (
            "let deck = self.record.start.players[p as usize].deck.contents.as_ref();",
            1,
        ),
        ("const { deck } = record.start.players[player]", 1),
        (
            "const list = record.players[you]?.decklist ?? record.players[1].decklist",
            2,
        ),
        ("const { deck } = bare.start.players[you]", 1),
        ("const { deck } = anything.start.players[you]", 1),
        ("const { start } = replay.record", 1),
        ("let start = &game.start;", 1),
        ("State::new_game(&record.start).players[0].deck.contents", 1),
        ("let state = State::new_game(&self.record.start);", 0),
        ("let state = State::new_game(&s.record().start);", 0),
        ("let middle = self.start + self.width;", 0),
        ("// record.start\nlet n = record.started;", 0),
        ("s.state().start_deck(player)", 0),
    ] {
        assert_eq!(reads(code), expected, "{code}");
    }
}

const RIOLU: &str = "MEG-76";
const BOSS: &str = "ASC-183";
const FIGHTING: &str = "MEE-14";

/// A real game, and two boards of one of its positions beside it: the first's deck typed as `one`, the
/// second's as `two`. The game's decklist doesn't change a typed deck here, so the boards are made typed by hand.
fn game_and_boards(one: &[(&str, u32)], two: &[(&str, u32)]) -> (Record, Record) {
    let json = common::read("tests/fixtures/engine-sample.json");
    let game = project(&Record::from_json(&json).unwrap(), 0).unwrap();
    let mut value: serde_json::Value = serde_json::from_str(&game.to_json()).unwrap();
    let board = serde_json::json!({ "parent": null, "action": { "type": "setUp", "player": 0, "changes": [],
        "start": { "players": [
            { "deck": { "count": 60, "contents": [[BLANK, 60]], "typed": true, "fills": true } },
            { "deck": { "count": 60 } } ] } } });
    let nodes = value["nodes"].as_array_mut().unwrap();
    nodes.extend([board.clone(), board]);
    let mut record = Record::from_json(&value.to_string()).unwrap();
    let first = game.nodes.len();
    for (node, typed) in [(first, one), (first + 1, two)] {
        let id = record.next_card_id();
        let mut placed = vec![Placed::new(id, 0, Some(RIOLU.into()), Zone::Active)];
        placed.push(Placed::new(id + 1, 1, None, Zone::Hand));
        placed.extend((2..8).map(|n| Placed::new(id + n, 0, None, Zone::Prizes)));
        record = place_cards(&record, node, placed).unwrap();
        let typed: Contents = typed.iter().map(|(p, n)| (p.to_string(), *n)).collect();
        record = type_deck(&record, node, typed, None).unwrap();
    }
    (game, record)
}

#[test]
fn two_boards_and_the_game_beside_them_each_know_their_own_deck() {
    let (game, record) = game_and_boards(&[(BOSS, 2)], &[(FIGHTING, 4)]);
    let (one, two) = (game.nodes.len(), game.nodes.len() + 1);
    assert_eq!(record.viewpoint, Viewer::Player(0));
    assert_eq!(check(&record), []);
    // Unseen, and what may be prized: nothing typed is a Prize card.
    let deck = |record: &Record, node| {
        knowledge(record, Some(node), 0).unwrap().players[0]
            .own_deck
            .clone()
            .unwrap()
    };
    let can_hold = |record: &Record, node, print: &str| {
        let own = deck(record, node);
        let all = own.known_in_deck.iter().chain(&own.not_seen_yet);
        all.filter(|(p, _)| p == print).map(|(_, n)| n).sum::<u32>()
    };
    let held = [one, two].map(|n| [BOSS, FIGHTING].map(|p| can_hold(&record, n, p)));
    assert_eq!(held, [[2, 0], [0, 4]]);
    for node in 0..game.nodes.len() {
        let (was, is) = (
            fold(&game, Some(node)).unwrap(),
            fold(&record, Some(node)).unwrap(),
        );
        assert_eq!(was, is, "node {node}");
        assert_eq!(deck(&game, node), deck(&record, node), "node {node}");
    }
    // Typing on one changes nothing on the other or in the game.
    let changed = type_deck(&record, one, vec![(RIOLU.into(), 1)], Some(5)).unwrap();
    assert_eq!(check(&changed), []);
    assert_eq!(deck(&changed, two), deck(&record, two));
    assert_eq!(changed.nodes[..one], record.nodes[..one]);
    assert_eq!(changed.start, game.start);
    // A board set up from a position of the game starts with the game's list.
    let from_game = set_up_from(&record, game.nodes.len() - 1, 0).unwrap();
    let start = |node| fold(&from_game, Some(node)).unwrap().start_deck(0).clone();
    assert_eq!(start(from_game.nodes.len() - 1), start(0));
    assert_ne!(start(from_game.nodes.len() - 1), start(one));
}

/// An unknown card of yours drawn after the placing is one the board's own deck holds.
#[test]
fn a_card_is_named_from_its_own_boards_deck() {
    let (_, record) = game_and_boards(&[(BOSS, 2)], &[(FIGHTING, 4)]);
    let boards = [record.nodes.len() - 2, record.nodes.len() - 1];
    for (board, (yes, no)) in boards.into_iter().zip([(BOSS, FIGHTING), (FIGHTING, BOSS)]) {
        let id: Id = record.next_card_id();
        let draw = serde_json::json!({ "type": "draw", "player": 0, "cards": [{ "id": id }] });
        let drawn = add_by_hand(&record, Some(board), vec![serde_json::from_value(draw).unwrap()]).unwrap();
        let end = Some(drawn.nodes.len() - 1);
        assert!(
            name_card(&drawn, end, &[id], &yes.to_string()).is_ok(),
            "{yes} on {board}"
        );
        let why = name_card(&drawn, end, &[id], &no.to_string())
            .unwrap_err()
            .message;
        assert_eq!(why, "that card isn't in the decklist", "{no} on {board}");
    }
}

/// The other player's view of an all-seeing record has nothing of the cards in a board's deck.
#[test]
fn the_other_player_does_not_see_what_a_boards_deck_started_as() {
    let json = common::read("tests/fixtures/engine-sample.json");
    let game = Record::from_json(&json).unwrap();
    assert_eq!(game.viewpoint, Viewer::All);
    let record = set_up_from(&game, 10, 0).unwrap();
    let node = record.nodes.len() - 1;
    for viewer in [0, 1] {
        let seen = fold(&project(&record, viewer).unwrap(), Some(node)).unwrap();
        // The sample's opponent has no decklist at all.
        assert_eq!(seen.start_deck(viewer).contents.is_some(), viewer == 0);
        assert_eq!(seen.start_deck(1 - viewer).contents, None);
    }
    assert!(placed_cards(&record, node).is_ok());
}
