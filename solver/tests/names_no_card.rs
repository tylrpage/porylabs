//! The naming test (ADR 0009, pillar 5; ADR 0017): the forward search, relevance and the bound name no card
//! and no word of a card file. What a card does reaches them only through its description
//! (`src/solver/describe.rs`).
//!
//! Read from the files' code (comments may give examples). Not allowed there:
//!
//! - **a card**: a name of the card data, in an identifier or a string, in any case
//!   (`HILDA`, `is_rare_candy`, "Rare Candy"); an Ability's or attack's name the same way (one of a
//!   single word only as a whole string: "Return" is also a word of Rust); a print ("MEG-125");
//! - **a word**: a value of a type a card file is written in (`Effect::Draw`,
//!   `Property::Tera`, `CardEffect::Item`), by path, by `*`, under another name
//!   or taken apart (`Filter { all, .. }`); a field of one (`def.stadium_use`, `filter.all`), but
//!   those whose name a description or another type shares (`SHARED_FIELDS`); and anything of
//!   `crate::cards` but the lookup of a card file (`cards::of`), to hand to the description.
//!
//! The types and the fields are read from the source, so a new one is covered.

mod common;

use std::collections::BTreeSet;
use std::path::Path;

const FILES: [&str; 4] = [
    "src/solver/forward.rs",
    "src/solver/relevance.rs",
    "src/solver/bound.rs",
    "src/solver/unread.rs",
];

/// Where the types card files are written in are declared, with every file of `EFFECTS`.
const WORDS: [&str; 7] = [
    "src/engine/effect.rs",
    "src/engine/continuous.rs",
    "src/engine/trigger.rs",
    "src/engine/lockout.rs",
    "src/cards/dsl.rs",
    "src/cards/mod.rs",
    "src/game/action.rs",
];

/// Each effect's own file, and what they share: read whole, so a type in a new one is covered.
const EFFECTS: &str = "src/engine/effect";

/// The types of an effect, wherever under `EFFECTS` each is declared: one that isn't found there is no
/// longer read.
const OF_EFFECTS: [&str; 22] = [
    "Effect",
    "LookTo",
    "Rest",
    "Leaving",
    "LeavingFrom",
    "WhichPokemon",
    "AttachFrom",
    "AttachTo",
    "AttachAmong",
    "Share",
    "Pokemons",
    "DamageCount",
    "CountersOn",
    "Flips",
    "Each",
    "Whose",
    "Condition",
    "Filter",
    "Property",
    "Stage",
    "Type",
    "Count",
];

/// Of the record's own types (`action.rs`), those a card file writes.
const IN_CARD_FILES: [&str; 2] = ["Zone", "ConditionKind"];

/// Fields a word's type shares with a type the files may read: a card of the card data
/// (`attacks`), a choice (`only`, `max`), its and a chance's `kind`, a Pokémon's Special Conditions, a
/// play's place in its text (`which`).
const SHARED_FIELDS: [&str; 8] = [
    "name",
    "print",
    "kind",
    "conditions",
    "attacks",
    "only",
    "max",
    "which",
];

/// All the files may take from `crate::cards`.
const LOOKUP: [&str; 3] = ["of", "CardDef", "self"];

fn source(path: &str) -> String {
    let at = Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
    std::fs::read_to_string(&at).unwrap_or_else(|e| panic!("{}: {e}", at.display()))
}

/// The Rust files in the folder and the folders in it.
fn files_in(folder: &str) -> Vec<String> {
    let at = Path::new(env!("CARGO_MANIFEST_DIR")).join(folder);
    let entries = std::fs::read_dir(&at).unwrap_or_else(|e| panic!("{}: {e}", at.display()));
    let mut out = Vec::new();
    for entry in entries {
        let entry = entry.unwrap();
        let path = format!("{folder}/{}", entry.file_name().to_string_lossy());
        if entry.path().is_dir() {
            out.extend(files_in(&path));
        } else if path.ends_with(".rs") {
            out.push(path);
        }
    }
    out
}

/// A token of the code: an identifier, a string's text, or one other character.
#[derive(Clone, Debug, PartialEq)]
enum Token {
    Ident(String),
    Text(String),
    Mark(char),
}

impl Token {
    fn is(&self, mark: char) -> bool {
        *self == Token::Mark(mark)
    }

    fn ident(&self) -> Option<&str> {
        match self {
            Token::Ident(name) => Some(name),
            Token::Text(_) | Token::Mark(_) => None,
        }
    }
}

/// The code's tokens with their lines, without comments.
fn tokens(code: &str) -> Vec<(usize, Token)> {
    let mut out = Vec::new();
    for (i, line) in code.lines().enumerate() {
        let mut rest = line;
        while let Some(c) = rest.chars().next() {
            if rest.starts_with("//") {
                break;
            }
            let ident = |c: char| c.is_alphanumeric() || c == '_';
            let (token, len) = if c == '"' {
                let mut escaped = false;
                let end = rest[1..].find(|c| {
                    let ends = c == '"' && !escaped;
                    escaped = c == '\\' && !escaped;
                    ends
                });
                let end = end.map_or(rest.len(), |end| end + 1);
                (Token::Text(rest[1..end].to_string()), (end + 1).min(rest.len()))
            } else if ident(c) {
                let end = rest.find(|c| !ident(c)).unwrap_or(rest.len());
                (Token::Ident(rest[..end].to_string()), end)
            } else {
                (Token::Mark(c), c.len_utf8())
            };
            if !token.is(' ') {
                out.push((i + 1, token));
            }
            rest = &rest[len..];
        }
    }
    out
}

/// A name's words, in lower case: `is_rare_candy`, `RareCandy` and "Rare Candy" have the same two.
/// An apostrophe is no gap ("Boss's" is `bosss`), and an accent is dropped.
fn words(name: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut last_lower = false;
    for c in name.chars().filter(|c| !matches!(c, '\'' | '’')) {
        let c = match c {
            'é' | 'è' | 'ê' => 'e',
            'É' => 'E',
            c => c,
        };
        if !c.is_alphanumeric() || (c.is_uppercase() && last_lower) {
            out.push(String::new());
        }
        last_lower = c.is_lowercase() || c.is_numeric();
        if c.is_alphanumeric() {
            out.last_mut().unwrap().extend(c.to_lowercase());
        }
    }
    out.retain(|w| !w.is_empty());
    out
}

fn holds(text: &[String], name: &[String]) -> bool {
    !name.is_empty() && text.windows(name.len()).any(|part| part == name)
}

/// The names of the types declared in the text, and the fields of its structs.
fn declared(text: &str) -> (BTreeSet<String>, BTreeSet<String>) {
    let (mut types, mut fields) = (BTreeSet::new(), BTreeSet::new());
    let mut inside = false;
    for line in text.lines() {
        for kind in ["pub enum ", "pub struct "] {
            if let Some(rest) = line.strip_prefix(kind) {
                let name: String = rest.chars().take_while(|c| c.is_alphanumeric()).collect();
                inside = kind == "pub struct ";
                types.insert(name);
            }
        }
        if line == "}" {
            inside = false;
        }
        if inside
            && let Some(field) = line.trim().strip_prefix("pub ")
            && let Some((name, _)) = field.split_once(':')
        {
            fields.insert(name.to_string());
        }
    }
    (types, fields)
}

struct Names {
    /// The card names, and the Ability and attack names, each with its words.
    cards: Vec<(String, Vec<String>)>,
    parts: Vec<(String, Vec<String>)>,
    prints: BTreeSet<String>,
    types: BTreeSet<String>,
    fields: BTreeSet<String>,
}

fn names() -> Names {
    let cards = common::cards();
    let listed = |names: BTreeSet<String>| names.into_iter().map(|n| (n.clone(), words(&n))).collect();
    let parts = cards.iter().flat_map(|c| {
        let abilities = c.abilities.iter().map(|a| a.name.clone());
        abilities.chain(c.attacks.iter().map(|a| a.name.clone()))
    });
    let (mut types, mut fields) = (BTreeSet::new(), BTreeSet::new());
    let effects = files_in(EFFECTS);
    for file in WORDS.map(String::from).iter().chain(&effects) {
        let (mut t, mut f) = declared(&source(file));
        if file.ends_with("action.rs") {
            t.retain(|t| IN_CARD_FILES.contains(&t.as_str()));
            f.clear();
        }
        types.extend(t);
        fields.extend(f);
    }
    let missed: Vec<&&str> = OF_EFFECTS.iter().filter(|t| !types.contains(**t)).collect();
    assert!(
        missed.is_empty(),
        "types of an effect that aren't read: {missed:?}"
    );
    // A description has fields of its own by the same names (`Move::from`).
    let (_, described) = declared(&source("src/solver/describe.rs").replace("pub(crate)", "pub"));
    fields.retain(|f| !SHARED_FIELDS.contains(&f.as_str()) && !described.contains(f));
    assert!(fields.contains("stadium_use") && described.contains("moves"));
    Names {
        cards: listed(cards.iter().map(|c| c.name.clone()).collect()),
        parts: listed(parts.collect()),
        prints: cards.iter().flat_map(|c| c.prints.clone()).collect(),
        types,
        fields,
    }
}

/// What the code names that it may not, with the line.
fn named(code: &str, names: &Names) -> Vec<String> {
    let tokens = tokens(code);
    let mut out = Vec::new();
    let mut found = |line: usize, what: String| {
        let one = format!("{line}: {what}");
        if !out.contains(&one) {
            out.push(one);
        }
    };
    let mark = |i: usize, c: char| tokens.get(i).is_some_and(|(_, t)| t.is(c));
    let ident = |i: usize| tokens.get(i).and_then(|(_, t)| t.ident());
    for (i, (line, token)) in tokens.iter().enumerate() {
        let (text, quoted) = match token {
            Token::Ident(text) => (text, false),
            Token::Text(text) => (text, true),
            Token::Mark(_) => continue,
        };
        let has = words(text);
        for (name, _) in names.cards.iter().filter(|(_, w)| holds(&has, w)) {
            found(*line, format!("the card {name:?}"));
        }
        for (name, w) in &names.parts {
            if (w.len() > 1 && holds(&has, w)) || (quoted && text == name) {
                found(*line, format!("the Ability or attack {name:?}"));
            }
        }
        if quoted {
            let print = |part: &&str| names.prints.contains(*part);
            for part in text
                .split(|c: char| !(c.is_alphanumeric() || c == '-'))
                .filter(print)
            {
                found(*line, format!("the print {part:?}"));
            }
            continue;
        }
        let path = mark(i + 1, ':') && mark(i + 2, ':');
        if names.types.contains(text) && (path || ident(i + 1) == Some("as")) {
            found(
                *line,
                format!("a word: `{text}::{}`", ident(i + 3).unwrap_or("…")),
            );
        }
        if names.fields.contains(text) && i > 0 && mark(i - 1, '.') && !mark(i + 1, '(') {
            found(*line, format!("a card file's field: `.{text}`"));
        }
        // Not another type's value of the same name (`Goal::InPlay { … }`).
        let of_another = i > 0 && mark(i - 1, ':');
        if names.types.contains(text) && mark(i + 1, '{') && !of_another {
            found(*line, format!("a word's fields: `{text} {{ … }}`"));
        }
        if text == "cards" && ident(i + 1) == Some("as") {
            found(*line, "`cards` under another name".to_string());
        }
        if text == "cards" && path {
            // `cards::x`, or each of `cards::{x, y::z}`.
            let taken: Vec<&str> = match mark(i + 3, '{') {
                false => ident(i + 3).into_iter().collect(),
                true => {
                    let list = (i + 4..tokens.len()).take_while(|&j| !mark(j, '}'));
                    let first = |j: &usize| mark(j - 1, '{') || mark(j - 1, ',');
                    list.filter(first).filter_map(ident).collect()
                }
            };
            for one in taken.iter().filter(|one| !LOOKUP.contains(one)) {
                found(*line, format!("`cards::{one}`"));
            }
            if mark(i + 3, '*') {
                found(*line, "`cards::*`".to_string());
            }
        }
    }
    out
}

#[test]
fn the_forward_search_and_relevance_name_no_card_and_no_word() {
    let names = names();
    let mut wrong = Vec::new();
    for file in FILES {
        wrong.extend(named(&source(file), &names).iter().map(|n| format!("{file}:{n}")));
    }
    assert!(
        wrong.is_empty(),
        "the solver knows no card and no word (ADR 0009, pillar 5): read it from the description \
         (`describe.rs`) or ask the engine.\n{}",
        wrong.join("\n")
    );
}

/// Each way to name one is found, in either file's code.
#[test]
fn a_card_a_print_or_a_word_written_into_them_is_found() {
    let names = names();
    let cases = [
        ("if card.name == \"Hilda\" {}", "the card \"Hilda\""),
        (
            "let a = matches!(name, \"Boss’s Orders\");",
            "the card \"Boss's Orders\"",
        ),
        ("fn is_rare_candy() {}", "the card \"Rare Candy\""),
        ("use crate::keys::POKE_PAD;", "the card \"Poké Pad\""),
        ("struct NightStretcherTurn;", "the card \"Night Stretcher\""),
        (
            "Limit::Named(\"Lunar Cycle\")",
            "the Ability or attack \"Lunar Cycle\"",
        ),
        ("let print = \"MEG-125\";", "the print \"MEG-125\""),
        ("if let Effect::Draw { .. } = e {}", "a word: `Effect::Draw`"),
        ("use crate::engine::Effect::*;", "a word: `Effect::…`"),
        (
            "use crate::engine::{Session, Effect as E};",
            "a word: `Effect::…`",
        ),
        ("Condition::DrewCards => {}", "a word: `Condition::DrewCards`"),
        ("Restriction::NoAceSpec => {}", "a word: `Restriction::NoAceSpec`"),
        (
            "cards::CardEffect::Energy(e) => {}",
            "a word: `CardEffect::Energy`",
        ),
        (
            "if def.stadium_use.is_some() {}",
            "a card file's field: `.stadium_use`",
        ),
        (
            "let CardDef { effect, .. } = def;",
            "a word's fields: `CardDef { … }`",
        ),
        (
            "let Filter { all, .. } = m.cards;",
            "a word's fields: `Filter { … }`",
        ),
        ("if m.cards.all.is_empty() {}", "a card file's field: `.all`"),
        (
            "let a = ability.once_per_turn;",
            "a card file's field: `.once_per_turn`",
        ),
        ("if from == Zone::Discard {}", "a word: `Zone::Discard`"),
        ("ConditionKind::Asleep => {}", "a word: `ConditionKind::Asleep`"),
        ("let a = crate::cards::dsl::draw(1);", "`cards::dsl`"),
        ("use crate::cards::{self, CardDef, dsl::draw};", "`cards::dsl`"),
        ("use crate::cards as c;", "`cards` under another name"),
        ("let s = cards::attach_script(card);", "`cards::attach_script`"),
    ];
    for file in FILES {
        let code = source(file);
        let before = named(&code, &names);
        let line = code.lines().count() + 1;
        for (added, what) in cases {
            let after = named(&format!("{}\n{added}\n", code.trim_end_matches('\n')), &names);
            let new: Vec<&String> = after.iter().filter(|n| !before.contains(n)).collect();
            assert!(
                new.contains(&&format!("{line}: {what}")),
                "{file}: {added}: {new:?}"
            );
        }
        // Examples in comments, and the lookup, are fine.
        let fine =
            "// Hilda (MEG-125) is an `Effect::Search`.\nlet def = cards::of(&card.id);\nlet p = def.print;";
        assert_eq!(named(&format!("{code}\n{fine}\n"), &names), before, "{file}");
    }
}
