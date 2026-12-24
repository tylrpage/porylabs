//! Which small boards a by-hand run asks (#331): with no filter all of them, else every board a change to
//! a named card or word can move. When a filter is enough is in `docs/forward-search.md`, "When to run what".
//!
//! `CARD`, `WORD` and `BOARD` each take one or more, `;` between them, and what any of them picks is asked:
//! - `CARD="PRE-80;Rare Candy"`: a print, or a name (every card of that name).
//! - `WORD="Draw;Attach from Deck"`: a word as the runs name it. For the parts of words, also one part.
//! - `BOARD="PRE-80 + ASC-105"`: the cards that are all on it. Or a board's own name, as a failure prints it.
//!
//! A name that picks nothing fails: a run that asks nothing would pass.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use super::described::{label, lasting_words};
use super::every_word::{Case, card_of, defs, every_card};
use super::*;
use crate::cards::testing::MAY_DISCARD_ITEM;
use crate::cards::{CardDef, CardEffect, Script};
use crate::engine::{Condition, Effect};

/// Every word anywhere in the card file: those of attacks, of what runs in the opponent's turn, and those
/// inside a choice the player may decline (`described::words_of` leaves the last out, as the search does).
pub(super) fn words_in_file(def: &CardDef) -> BTreeSet<String> {
    fn asked(c: &Condition, out: &mut BTreeSet<String>) {
        out.insert(label(&format!("if {c:?}")));
    }
    fn lasting(e: &crate::engine::ContinuousEffect, out: &mut BTreeSet<String>) {
        out.extend(lasting_words(e).iter().map(|(text, _)| label(text)));
    }
    fn effect(e: &Effect, out: &mut BTreeSet<String>) {
        out.insert(label(&format!("{e:?}")));
        match e {
            Effect::ThisTurn(e) => lasting(e, out),
            Effect::Lasting(e) => lasting(&e.effect, out),
            Effect::When { condition, then } => {
                asked(condition, out);
                effect(then, out);
            }
            Effect::Draw {
                instead: Some((c, _)),
                ..
            } => asked(c, out),
            Effect::FlipCoin { heads } => heads.iter().for_each(|e| effect(e, out)),
            Effect::Modes { modes, may: _ } => modes.iter().flatten().for_each(|e| effect(e, out)),
            _ => {}
        }
    }
    fn script(s: &Script, out: &mut BTreeSet<String>) {
        let conditions = s.conditions.iter().chain(&s.rules.unless);
        conditions.for_each(|c| asked(c, out));
        s.costs.iter().chain(&s.steps).for_each(|e| effect(e, out));
    }
    // Every field, so that a new one with a text doesn't compile until it is read here.
    let CardDef {
        name: _,
        print: _,
        review: _,
        effect: of_kind,
        continuous,
        when_damaged,
        stadium_use,
        when_benched,
    } = def;
    let mut out = BTreeSet::new();
    match of_kind {
        CardEffect::Item(s) | CardEffect::Supporter(s) => script(s, &mut out),
        CardEffect::Pokemon(p) => {
            p.ability.iter().for_each(|a| script(&a.script, &mut out));
            p.attacks.iter().for_each(|(_, s)| script(s, &mut out));
        }
        CardEffect::Energy(e) => {
            if let Some(t) = &e.on_attach {
                out.extend(t.onto.iter().map(|_| ATTACHED_TO.to_string()));
                script(&t.script, &mut out);
            }
        }
        CardEffect::Tool | CardEffect::Stadium => {}
    }
    continuous.iter().for_each(|e| lasting(e, &mut out));
    when_damaged.iter().for_each(|t| script(&t.script, &mut out));
    stadium_use.iter().for_each(|s| script(s, &mut out));
    when_benched.iter().for_each(|t| script(&t.script, &mut out));
    out
}

/// The name of `Word::AttachedTo`, which no effect or condition is.
pub(super) const ATTACHED_TO: &str = "attached to";

/// The words of each card file, by its card's own print.
fn words_by_card() -> &'static BTreeMap<&'static str, BTreeSet<String>> {
    static ALL: LazyLock<BTreeMap<&'static str, BTreeSet<String>>> =
        LazyLock::new(|| defs().map(|d| (own(d.print), words_in_file(d))).collect());
    &ALL
}

/// The print the card data has the card under: reprints are one card.
fn own(print: &str) -> &'static str {
    &card_of(print).id
}

/// What to ask, as it was said.
#[derive(Clone, Debug, Default)]
pub(super) struct Filter {
    cards: Vec<String>,
    words: Vec<String>,
    boards: Vec<String>,
}

/// What one name of a filter picks boards by.
enum Named {
    Card(BTreeSet<&'static str>),
    Word(String),
    /// Each has to be on the board, one said twice as two copies.
    Together(Vec<BTreeSet<&'static str>>),
    Board(String),
}

impl Named {
    fn picks(&self, case: &Case) -> bool {
        let on = || case.board.cards().into_iter().map(own);
        match self {
            Named::Card(prints) => on().any(|p| prints.contains(p)),
            Named::Word(word) => on().any(|p| words_by_card().get(p).is_some_and(|w| w.contains(word))),
            Named::Together(all) => all.iter().all(|prints| {
                let copies = all.iter().filter(|other| *other == prints).count();
                on().filter(|p| prints.contains(p)).count() >= copies
            }),
            Named::Board(name) => case.name() == *name,
        }
    }
}

impl Filter {
    /// Fails on an empty one, which would ask everything or nothing.
    pub(super) fn new(card: Option<&str>, word: Option<&str>, board: Option<&str>) -> Result<Filter, String> {
        let list = |kind: &str, said: Option<&str>| -> Result<Vec<String>, String> {
            let names = said.map_or(Vec::new(), |all| all.split(';').map(str::trim).collect());
            match names.iter().any(|name| name.is_empty()) {
                true => Err(format!("{kind} has an empty name: {said:?}")),
                false => Ok(names.into_iter().map(String::from).collect()),
            }
        };
        Ok(Filter {
            cards: list("CARD", card)?,
            words: list("WORD", word)?,
            boards: list("BOARD", board)?,
        })
    }

    /// The filter the run was started with, if any.
    pub(super) fn of_this_run() -> Option<Filter> {
        let [card, word, board] = ["CARD", "WORD", "BOARD"].map(|kind| match std::env::var(kind) {
            Ok(said) => Some(said),
            Err(std::env::VarError::NotPresent) => None,
            Err(e) => panic!("{kind}: {e}"),
        });
        if [&card, &word, &board].iter().all(|said| said.is_none()) {
            return None;
        }
        let filter = Filter::new(card.as_deref(), word.as_deref(), board.as_deref());
        Some(filter.unwrap_or_else(|why| panic!("{why}")))
    }

    /// Which of the boards it picks.
    fn picks(&self, cases: &[Case]) -> Result<Vec<bool>, String> {
        let mut named: Vec<(String, Named)> = Vec::new();
        for card in &self.cards {
            named.push((format!("CARD {card}"), Named::Card(prints_of(card)?)));
        }
        for word in &self.words {
            named.push((format!("WORD {word}"), Named::Word(word_named(word)?)));
        }
        let names: BTreeSet<String> = match self.boards.is_empty() {
            true => BTreeSet::new(),
            false => cases.iter().map(Case::name).collect(),
        };
        for board in &self.boards {
            let which = match names.contains(board) {
                true => Named::Board(board.clone()),
                false => {
                    let together: Result<Vec<_>, String> =
                        board.split('+').map(|card| prints_of(card.trim())).collect();
                    Named::Together(together.map_err(|why| {
                        let close = closest(board, names.iter().map(String::as_str));
                        format!("BOARD {board}: no board of this run is named so, the closest: {close:#?}; and as cards that are all on it: {why}")
                    })?)
                }
            };
            named.push((format!("BOARD {board}"), which));
        }

        let mut each = vec![0; named.len()];
        let mut out = Vec::new();
        for case in cases {
            let mut any = false;
            for ((_, named), n) in named.iter().zip(&mut each) {
                let so = named.picks(case);
                *n += so as usize;
                any |= so;
            }
            out.push(any);
        }
        let mut none = Vec::new();
        for ((said, _), n) in named.iter().zip(each) {
            println!("{said}: {n} boards");
            if n == 0 {
                none.push(format!("{said}: known, but on no board of this run"));
            }
        }
        if !none.is_empty() {
            return Err(none.join("\n"));
        }
        let picked = out.iter().filter(|any| **any).count();
        println!(
            "{picked} boards picked of {}, {} left out",
            out.len(),
            out.len() - picked
        );
        Ok(out)
    }

    /// The parts it picks, by name: those of the word, or of any word of the card. `parts` has each with
    /// its word.
    pub(super) fn parts<'p>(&self, parts: &BTreeMap<&'p str, &str>) -> Result<BTreeSet<&'p str>, String> {
        if !self.boards.is_empty() {
            return Err("this run picks parts of words, not boards: use CARD or WORD".into());
        }
        let mut named: Vec<(String, BTreeSet<&'p str>)> = Vec::new();
        let of = |words: &BTreeSet<String>| {
            let of_them = parts.iter().filter(|(_, word)| words.contains(**word));
            of_them.map(|(part, _)| *part).collect()
        };
        for card in &self.cards {
            let files = prints_of(card)?;
            let files = files.iter().filter_map(|p| words_by_card().get(p));
            let words = files.flatten().cloned().collect();
            named.push((format!("CARD {card}"), of(&words)));
        }
        for word in &self.words {
            let picked = match parts.get_key_value(word.as_str()) {
                // One part. A word whole has its own name.
                Some((part, whole)) if part != whole => BTreeSet::from([*part]),
                _ => of(&BTreeSet::from([word_named(word).map_err(|why| {
                    let close = closest(word, parts.keys().copied());
                    format!("{why}; the closest parts: {close:#?}")
                })?])),
            };
            named.push((format!("WORD {word}"), picked));
        }
        let mut none = Vec::new();
        for (said, picked) in &named {
            println!("{said}: {} words and parts", picked.len());
            if picked.is_empty() {
                none.push(format!("{said}: known, but with no part of a word this turn"));
            }
        }
        match none.is_empty() {
            true => Ok(named.into_iter().flat_map(|(_, picked)| picked).collect()),
            false => Err(none.join("\n")),
        }
    }
}

/// Every word of every card file.
fn every_word() -> BTreeSet<&'static str> {
    words_by_card().values().flatten().map(String::as_str).collect()
}

/// The word of this name. Says which others have the name in theirs: they aren't picked.
fn word_named(said: &str) -> Result<String, String> {
    let all = every_word();
    if !all.contains(said) {
        let close = closest(said, all.into_iter());
        return Err(format!(
            "WORD {said}: no card file has it; the closest: {close:?}"
        ));
    }
    let has = |word: &&str| *word != said && word.split(' ').any(|w| w == said);
    let others: Vec<&str> = all.into_iter().filter(has).collect();
    if !others.is_empty() {
        println!("WORD {said}: other words, not picked by it: {others:?}");
    }
    Ok(said.into())
}

/// The cards of this print or name, each by its own print.
fn prints_of(said: &str) -> Result<BTreeSet<&'static str>, String> {
    if let Some(card) = cards().of_print(said) {
        return Ok(BTreeSet::from([card.id.as_str()]));
    }
    let named = every_card().filter(|c| c.name == said);
    let found: BTreeSet<&str> = named.map(|c| own(&c.id)).collect();
    if !found.is_empty() {
        return Ok(found);
    }
    let names: BTreeSet<&str> = every_card()
        .flat_map(|c| [c.name.as_str(), c.id.as_str()])
        .collect();
    let close = closest(said, names.into_iter());
    Err(format!(
        "CARD {said}: no card has this print or name; the closest: {close:?}"
    ))
}

/// The 5 names the fewest letters away, those that have it in them first.
fn closest<'n>(said: &str, names: impl Iterator<Item = &'n str>) -> Vec<&'n str> {
    let said = said.to_lowercase();
    let away = |name: &str| {
        let name = name.to_lowercase();
        // The edit distance, a row at a time.
        let letters: Vec<char> = name.chars().collect();
        let mut row: Vec<usize> = (0..=letters.len()).collect();
        for (i, a) in said.chars().enumerate() {
            let mut diagonal = std::mem::replace(&mut row[0], i + 1);
            for (j, b) in letters.iter().enumerate() {
                let changed = diagonal + (a != *b) as usize;
                diagonal = row[j + 1];
                row[j + 1] = changed.min(row[j] + 1).min(diagonal + 1);
            }
        }
        (!name.contains(&said), row[letters.len()])
    };
    let mut all: Vec<_> = names.map(|name| (away(name), name)).collect();
    all.sort();
    all.into_iter().take(5).map(|(_, name)| name).collect()
}

/// The boards a by-hand run asks: `whole` with no filter, else those the filter picks of `all`, which may be
/// more than the whole run takes.
pub(super) fn by_hand(whole: impl FnOnce() -> Vec<Case>, all: impl FnOnce() -> Vec<Case>) -> Vec<Case> {
    match Filter::of_this_run() {
        None => whole(),
        Some(filter) => {
            let all = all();
            let picks = filter.picks(&all).unwrap_or_else(|why| panic!("{why}"));
            let picked = all.into_iter().zip(picks).filter(|(_, picked)| *picked);
            picked.map(|(case, _)| case).collect()
        }
    }
}

/// The longest filter printed on one line: an environment variable on Windows holds 32,767 characters.
const LONGEST: usize = 20_000;

/// The commands that ask these alone, in this by-hand run; `kind` is the filter that takes them.
pub(super) fn again<'n>(run: &str, kind: &str, names: impl Iterator<Item = &'n str>) -> String {
    let mut lists: Vec<String> = Vec::new();
    for name in names.collect::<BTreeSet<_>>() {
        match lists.last_mut() {
            Some(list) if list.len() + name.len() < LONGEST => {
                list.push(';');
                list.push_str(name);
            }
            _ => lists.push(name.into()),
        }
    }
    let command =
        |list: &String| format!("{kind}=\"{list}\" cargo test --lib {run} -- --ignored --nocapture");
    let commands: Vec<String> = lists.iter().map(command).collect();
    format!("These alone:\n{}", commands.join("\n"))
}

// ---- what a filter picks -----------------------------------------------------------------------

const DUDUNSPARCE: &str = "PRE-80"; // draws 3, then goes into the deck
const BOSS_S_ORDERS: &str = "ASC-183"; // 1 of the opponent's Benched Pokémon becomes their Active
const LUXIO: &str = "POR-27"; // evolves early while the opponent's Active is a Pokémon ex
const FLUTTER_MANE: &str = "PRE-43"; // Active: the opponent's Active has no Abilities
const LUNATONE: &str = "ASC-105"; // with Solrock, discards {F}: draws 3

/// Whether a card file has a word, read off its data as Rust writes it out, whatever holds the word and
/// however deep: apart from the filter's own reading.
fn written(print: &str, word: &str) -> bool {
    let Some(def) = crate::cards::of(print) else {
        return false;
    };
    let text = format!("{def:?}");
    let has = |what: &str| {
        text.match_indices(what).any(|(at, _)| {
            let before = text[..at].chars().next_back().unwrap();
            let after = text[at + what.len()..].chars().next().unwrap();
            !before.is_alphanumeric() && !after.is_alphanumeric()
        })
    };
    match word {
        "Attach from Deck" => has("Attach { from: Zone(Deck)"),
        "Attach from AnotherPokemon" => has("Attach { from: AnotherPokemon"),
        "Attach" => has("Attach { from: Zone(Discard)") || has("Attach { from: Zone(Hand)"),
        ATTACHED_TO => has("onto: Some"),
        // An effect of no fields, whose name a card's `Filter` may have too.
        "ShuffleDeck" | "BenchThis" | "EvolveSkippingStage1" | "Unclassified" => has(word),
        _ => match word.strip_prefix("if ") {
            Some(condition) => {
                let mut at = ["condition: ", "when: Some(", "instead: Some((", "unless: Some("].iter();
                // Or among those a script starts with.
                let first = |list: &str| {
                    let list = &list[..list.find("], costs").unwrap()];
                    list.split(|c: char| !c.is_alphanumeric()).any(|w| w == condition)
                };
                at.any(|at| has(&format!("{at}{condition}")))
                    || text.split("conditions: [").skip(1).any(first)
            }
            None => {
                let of_an_effect = ["[", ", ", "Some(", "then: "];
                has(&format!("Modifier({word}"))
                    || has(&format!("Restriction({word}"))
                    || of_an_effect.iter().any(|before| {
                        text.contains(&format!("{before}{word} {{"))
                            || text.contains(&format!("{before}{word}("))
                    })
            }
        },
    }
}

/// The cards the engine has anywhere on the board, the decks too.
fn on_the_table(case: &Case) -> BTreeSet<&'static str> {
    let s = case.board.build();
    let state = s.state();
    let known = state.cards.keys().filter_map(|id| state.print_of(*id));
    let decks = state
        .players
        .iter()
        .flat_map(|p| p.deck.contents.iter().flatten());
    known.chain(decks.map(|(p, _)| p.as_ref())).map(own).collect()
}

/// The boards of each of these cards alone, and of each two of them.
static SOME: LazyLock<Vec<Case>> = LazyLock::new(|| {
    let these = [DUDUNSPARCE, LUXIO, FLUTTER_MANE, LUNATONE, MAY_DISCARD_ITEM];
    let singles = these.into_iter().flat_map(super::every_word::cases_of);
    let pairs = super::every_pair::some_of_cards(
        |a, b| a != b && [a, b].iter().all(|p| these.contains(p)),
        usize::MAX,
    );
    singles.chain(pairs).collect()
});

fn picked(card: Option<&str>, word: Option<&str>, board: Option<&str>) -> BTreeSet<String> {
    let filter = Filter::new(card, word, board).unwrap();
    let picks = filter.picks(&SOME).unwrap();
    let picked = SOME.iter().zip(picks).filter(|(_, picked)| *picked);
    picked.map(|(case, _)| case.name()).collect()
}

#[test]
fn a_filter_picks_the_boards_the_card_files_say() {
    let cases = &*SOME;
    let tables: Vec<(String, BTreeSet<&str>)> = cases.iter().map(|c| (c.name(), on_the_table(c))).collect();
    let where_so = |so: &dyn Fn(&BTreeSet<&str>) -> bool| -> BTreeSet<String> {
        let picked = tables.iter().filter(|(_, table)| so(table));
        picked.map(|(name, _)| name.clone()).collect()
    };
    let has = |table: &BTreeSet<&str>, word: &str| table.iter().any(|p| written(p, word));
    let (dudunsparce, lunatone) = (own(DUDUNSPARCE), own(LUNATONE));
    let mut wrong = Vec::new();
    let mut same = |what: &str, picked: BTreeSet<String>, right: BTreeSet<String>| {
        assert!(
            !right.is_empty() && right.len() < tables.len(),
            "{what}: {}",
            right.len()
        );
        let differ: Vec<&String> = picked.symmetric_difference(&right).collect();
        if !differ.is_empty() {
            wrong.push(format!("{what}: {differ:#?}"));
        }
    };
    let of_card = where_so(&|t| t.contains(dudunsparce));
    same("a card", picked(Some(DUDUNSPARCE), None, None), of_card.clone());
    // One of two cards has it, in its effect; one the board needs; one is inside "you may".
    for word in ["Leave", "EvolveEarly", "NoAbilities", "SwitchActive", "Discard"] {
        same(word, picked(None, Some(word), None), where_so(&|t| has(t, word)));
    }
    let both = where_so(&|t| t.contains(dudunsparce) || has(t, "EvolveEarly"));
    same(
        "two filters",
        picked(Some(DUDUNSPARCE), Some("EvolveEarly"), None),
        both,
    );
    let two = where_so(&|t| t.contains(dudunsparce) || has(t, "EvolveEarly") || has(t, "Discard"));
    same(
        "two words and a card",
        picked(Some(DUDUNSPARCE), Some("EvolveEarly; Discard"), None),
        two,
    );
    let together = where_so(&|t| t.contains(dudunsparce) && t.contains(lunatone));
    let said = format!("{DUDUNSPARCE} + {LUNATONE}");
    same("two cards together", picked(None, None, Some(&said)), together);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));

    // The cases the words above are for are among the boards.
    let some = |word: &str, so: &dyn Fn(&[bool]) -> bool| {
        cases.iter().any(|case| {
            let its: Vec<bool> = case.cards.iter().map(|(p, _)| written(p, word)).collect();
            so(&its) && has(&on_the_table(case), word)
        })
    };
    assert!(some("EvolveEarly", &|its| its.len() == 2 && its[0] != its[1]));
    assert!(
        some("SwitchActive", &|its| !its.contains(&true)),
        "only a card the board needs"
    );
}

/// The words of every card file, those of its attacks and those inside a choice the player may decline too.
#[test]
fn a_word_is_found_wherever_a_card_file_has_it() {
    let may = words_in_file(crate::cards::of(MAY_DISCARD_ITEM).unwrap());
    assert!(may.contains("Discard") && may.contains("Draw"), "{may:?}");
    let mut wrong = Vec::new();
    for def in defs() {
        let found = words_in_file(def);
        for word in every_word() {
            if found.contains(word) != written(def.print, word) {
                wrong.push(format!(
                    "{} ({}): {word}, found {}",
                    def.name,
                    def.print,
                    found.contains(word)
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{} {wrong:#?}", wrong.len());
}

/// What a failure prints asks its board and no other.
#[test]
fn a_boards_own_name_picks_it_alone() {
    let names: Vec<String> = SOME.iter().map(Case::name).collect();
    let (one, other) = (names[1].clone(), names[names.len() - 1].clone());
    let said = format!("{one};{other}");
    assert_eq!(picked(None, None, Some(&said)), BTreeSet::from([one, other]));
}

#[test]
fn a_name_that_picks_nothing_fails_and_says_what_is_close() {
    let fails = |card, word, board| -> String {
        let filter = Filter::new(card, word, board);
        filter.and_then(|f| f.picks(&SOME)).unwrap_err()
    };
    assert!(fails(Some("Dudunsparse"), None, None).contains("\"Dudunsparce\""));
    assert!(fails(Some("PRE-8O"), None, None).contains("\"PRE-80\""));
    assert!(fails(None, Some("attach from deck"), None).contains("\"Attach from Deck\""));
    assert!(fails(None, None, Some("PRE-80 + Lunatome")).contains("\"Lunatone\""));
    // One name that is right doesn't hide one that isn't.
    assert!(fails(Some("PRE-80;Dudunsparse"), None, None).contains("Dudunsparse"));
    // Known, but on none of these boards.
    let none = format!("{DUDUNSPARCE} + {BOSS_S_ORDERS} + {LUNATONE} + {LUXIO}");
    assert!(fails(None, None, Some(&none)).contains("on no board of this run"));
    assert!(fails(Some(""), None, None).contains("empty name"));
}
