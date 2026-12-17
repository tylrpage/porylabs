//! A logged effect's targets are those its card file allows (`docs/live-import.md`,
//! Implementation, "No question whose answer changes nothing", second rule): the importer
//! follows the effect the engine runs, and a target the card's text fixes isn't asked.

use porytools_solver::game::{self, ActionKind, Id, Player, State};
use porytools_solver::import::{self, ImportInput, ImportResult};

mod common;
use common::{cards, decklist, line_of, read};

const OPPONENT: Player = 1;

fn import(log: &str) -> ImportResult {
    let input = ImportInput {
        decklist: decklist(&read("tests/fixtures/live/alakazam-dragapult.deck.txt")),
        ..Default::default()
    };
    let r = import::import(log, &cards(), &input);
    assert_eq!(r.stop, None);
    r
}

/// The questions about damage counters asked on the line `text` or the one after it (its
/// sub-line).
fn counters_asked<'r>(r: &'r ImportResult, log: &str, text: &str) -> Vec<&'r import::Question> {
    let line = line_of(log, text, 0);
    r.questions
        .iter()
        .filter(|q| (q.key.line == line || q.key.line == line + 1) && q.prompt.contains("damage counters"))
        .collect()
}

fn end(r: &ImportResult) -> State {
    game::fold(&r.record, r.record.main_line_end()).unwrap()
}

/// The opponent's Pokémon in play (Active first), each as its bottom card, how many cards
/// are attached and its damage counters.
fn theirs(s: &State) -> Vec<(Id, usize, u32)> {
    let p = &s.players[OPPONENT as usize];
    p.active
        .iter()
        .chain(&p.bench)
        .map(|pk| (pk.stack[0], pk.attached.len(), pk.counters))
        .collect()
}

/// The #218 excerpt, hand-written: the opponent has a Munkidori in play (`first`: "Active
/// Spot" or "Bench", with a Basic Darkness Energy), plays Risky Ruins, Benches a second
/// Munkidori, and "Risky Ruins was activated.": "Whenever any player puts a Basic
/// non-Darkness Pokémon onto their Bench during their turn, place 2 damage counters on that
/// Pokémon." (Munkidori is Psychic.)
fn risky_ruins_log(first: &str) -> String {
    let (setup, benched, spot) = match first {
        "Active Spot" => (
            "Opponent played Munkidori to the Active Spot.",
            "",
            "in the Active Spot",
        ),
        _ => (
            "Opponent played Dunsparce to the Active Spot.",
            "Opponent played Munkidori to the Bench.\n",
            "on the Bench",
        ),
    };
    format!(
        "Setup
Player chose heads for the opening coin flip.
Opponent won the coin toss.
Opponent decided to go first.
Player drew 7 cards for the opening hand.
- 7 drawn cards.
   • Abra, Dawn, Basic Psychic Energy, Basic Psychic Energy, Rare Candy, Dawn, Nighttime Mine
Opponent drew 7 cards for the opening hand.
- 7 drawn cards.
Player played Abra to the Active Spot.
{setup}

Opponent's Turn
Opponent drew a card.
{benched}Opponent attached Basic Darkness Energy to Munkidori {spot}.
Opponent played Risky Ruins to the Stadium spot.
Opponent played Munkidori to the Bench.
Risky Ruins was activated.
- Opponent put 2 damage counters on Opponent's Munkidori.
Opponent ended their turn.
"
    )
}

/// The Munkidori just Benched: the last one on the Bench, with nothing attached.
fn just_benched(s: &State) -> Id {
    let bench = &s.players[OPPONENT as usize].bench;
    let pk = bench.last().unwrap();
    assert!(pk.attached.is_empty());
    pk.stack[0]
}

#[test]
fn risky_ruins_puts_its_counters_on_the_pokemon_just_benched_without_asking() {
    for first in ["Bench", "Active Spot"] {
        let log = risky_ruins_log(first);
        let r = import(&log);
        let asked = counters_asked(&r, &log, "Risky Ruins was activated.");
        assert!(asked.is_empty(), "{first}: {asked:?}");
        let s = end(&r);
        let new = just_benched(&s);
        for (id, attached, counters) in theirs(&s) {
            let want = if id == new { 2 } else { 0 };
            assert_eq!(counters, want, "{first}: {id} with {attached} attached");
        }
    }
}

/// Hex Hurl (Flutter Mane PRE-43, 90 damage): "Put 2 damage counters on your opponent's
/// Benched Pokémon in any way you like." The opponent's Active and both Benched Pokémon are
/// Munkidori, one Benched with a Basic Darkness Energy: the engine's step offers the two
/// Benched ones, which differ, so which got the counters is still asked, and the Active isn't
/// an option.
const HEX_HURL: &str = "Setup
Player chose heads for the opening coin flip.
Player won the coin toss.
Player decided to go first.
Player drew 7 cards for the opening hand.
- 7 drawn cards.
   • Flutter Mane, Basic Psychic Energy, Basic Psychic Energy, Basic Psychic Energy, Dawn, Dawn, Nighttime Mine
Opponent drew 7 cards for the opening hand.
- 7 drawn cards.
Player played Flutter Mane to the Active Spot.
Opponent played Munkidori to the Active Spot.

Player's Turn
Player attached Basic Psychic Energy to Flutter Mane in the Active Spot.
Player ended their turn.

Opponent's Turn
Opponent drew a card.
Opponent played Munkidori to the Bench.
Opponent attached Basic Darkness Energy to Munkidori on the Bench.
Opponent played Munkidori to the Bench.
Opponent ended their turn.

Player's Turn
Player drew Rare Candy.
Player attached Basic Psychic Energy to Flutter Mane in the Active Spot.
Player ended their turn.

Opponent's Turn
Opponent drew a card.
Opponent ended their turn.

Player's Turn
Player drew Rare Candy.
Player attached Basic Psychic Energy to Flutter Mane in the Active Spot.
Player's Flutter Mane used Hex Hurl on Opponent's Munkidori for 90 damage.
- Player put 2 damage counters on Opponent's Munkidori.
Player ended their turn.
";

#[test]
fn hex_hurl_on_two_different_benched_pokemon_is_still_asked() {
    let r = import(HEX_HURL);
    let asked = counters_asked(
        &r,
        HEX_HURL,
        "Player's Flutter Mane used Hex Hurl on Opponent's Munkidori for 90 damage.",
    );
    let [q] = asked[..] else {
        panic!(
            "{:?}",
            r.questions
                .iter()
                .map(|q| (q.key.line, &q.prompt))
                .collect::<Vec<_>>()
        );
    };
    assert_eq!(q.prompt, "Which Munkidori got the damage counters?");
    let s = end(&r);
    let active = s.players[OPPONENT as usize].active.as_ref().unwrap();
    assert_eq!(active.counters, 9, "the attack's 90 damage, none of the counters");
    assert_eq!(q.options.len(), 2);
}

/// alakazam-mgolisopod: the opponent Benches a Dunsparce, plays Risky Ruins, then Buddy-Buddy
/// Poffin Benches a second Dunsparce and a Wimpod; one "Risky Ruins was activated." line has
/// both Pokémon's counters. They go on the two Poffin Benched, not on the first Dunsparce.
#[test]
fn risky_ruins_in_a_real_log_puts_its_counters_on_the_pokemon_poffin_benched() {
    let name = "alakazam-mgolisopod";
    let log = read(&format!("tests/fixtures/live/{name}.txt"));
    let input = ImportInput {
        decklist: decklist(&read(&format!("tests/fixtures/live/{name}.deck.txt"))),
        ..Default::default()
    };
    let r = import::import(&log, &cards(), &input);
    assert_eq!(r.stop, None);
    let cards = cards();
    let name_of = |s: &State, id: Id| {
        s.print_of(id)
            .and_then(|p| cards.of_print(p))
            .map(|c| c.name.clone())
            .unwrap_or_default()
    };
    let node = (0..r.record.nodes.len())
        .find(|&n| match r.record.nodes[n].action.kind {
            ActionKind::Trigger { card, .. } => {
                name_of(&game::fold(&r.record, Some(n)).unwrap(), card) == "Risky Ruins"
            }
            _ => false,
        })
        .expect("a Risky Ruins trigger");
    let s = game::fold(&r.record, Some(node)).unwrap();
    let bench: Vec<(String, u32)> = s.players[OPPONENT as usize]
        .bench
        .iter()
        .map(|pk| (name_of(&s, *pk.stack.last().unwrap()), pk.counters))
        .collect();
    let dunsparce: Vec<u32> = bench
        .iter()
        .filter(|(n, _)| n == "Dunsparce")
        .map(|(_, c)| *c)
        .collect();
    let wimpod: Vec<u32> = bench
        .iter()
        .filter(|(n, _)| n == "Wimpod")
        .map(|(_, c)| *c)
        .collect();
    assert_eq!(dunsparce, [0, 2], "{bench:?}");
    assert_eq!(wimpod, [2], "{bench:?}");
}
