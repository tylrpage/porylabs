//! No question on the opponent's turn about a difference the engine clears by its end
//! (`docs/live-import.md`, Implementation, "No question whose answer changes nothing", third
//! rule; #225, #219).

use porytools_solver::card_data::Cards;
use porytools_solver::import::{self, ImportInput, ImportResult};

mod common;
use common::{cards, decklist, line_of, read};

/// Two copies of `{MON}`, one Active with a Basic Darkness Energy and 3 damage counters, one
/// on the Bench with a Basic Darkness Energy, before one uses `{ABILITY}`. `{O}` is the side
/// that owns them, `{P}` the other.
const TWO_COPIES: &str = "Setup
Player chose heads for the opening coin flip.
{FIRST} won the coin toss.
{FIRST} decided to go first.
Player drew 7 cards for the opening hand.
- 7 drawn cards.
   • {HAND}
Opponent drew 7 cards for the opening hand.
- 7 drawn cards.
{O} played {MON} to the Active Spot.
{P} played Skarmory to the Active Spot.

{O}'s Turn
{O} drew a card.
{O} played {MON} to the Bench.
{O} attached Basic Darkness Energy to {MON} on the Bench.
{O} ended their turn.

{P}'s Turn
{P} drew a card.
{P} attached Basic Metal Energy to Skarmory in the Active Spot.
{P}'s Skarmory used Cutting Wind on {O}'s {MON} for 30 damage.

{O}'s Turn
{O} drew a card.
{O} attached Basic Darkness Energy to {MON} in the Active Spot.
{O}'s {MON} used {ABILITY}.{SUBLINE}
{O} ended their turn.
";

/// A copy-choosing Ability and what follows its use in the log.
struct Mon {
    name: &'static str,
    ability: &'static str,
    subline: &'static str,
    deck: &'static str,
}

/// Munkidori's Adrena-Brain ("Once during your turn, if this Pokémon has any Darkness Energy
/// attached, you may move up to 3 damage counters from 1 of your Pokémon to 1 of your
/// opponent's Pokémon."): both copies have a Darkness Energy, so its card file allows either.
const MUNKIDORI: Mon = Mon {
    name: "Munkidori",
    ability: "Adrena-Brain",
    subline: "\n- {O} moved 2 damage counters from {O}'s Munkidori to {P}'s Skarmory.",
    deck: "4 Munkidori TWM 95\n56 Basic {D} Energy MEE 7\n",
};

/// A test-only Basic Pokémon with a once-a-turn Ability of the Pokémon and no card file (the
/// importer reads the limit from its text). Test-only, so it never gets a card file: test
/// prints are kept out of the card files the integration tests build with.
const QUIET_TEST_POKEMON: &str = r#"[
    {"kind": "pokemon", "name": "Look Test Pokémon", "stage": "Basic", "hp": 70,
     "types": ["Darkness"], "tags": [],
     "abilities": [{"name": "Look Ahead",
                    "text": "Once during your turn, you may look at the top card of your deck."}],
     "attacks": [], "retreat": 1, "rules": [], "id": "TEST-I1"}
]"#;

const LOOK_TEST_POKEMON: Mon = Mon {
    name: "Look Test Pokémon",
    ability: "Look Ahead",
    subline: "",
    deck: "4 Look Test Pokémon TEST I1\n56 Basic {D} Energy MEE 7\n",
};

/// The real card data plus the test-only Pokémon.
fn with_test_pokemon() -> Cards {
    let extra = Cards::from_json(QUIET_TEST_POKEMON).unwrap();
    Cards::new(cards().iter().chain(extra.iter()).cloned().collect())
}

/// The log with `owner` ("Player" or "Opponent") owning two copies of `mon` and going first.
fn log(mon: &Mon, owner: &str) -> String {
    let other = if owner == "Player" { "Opponent" } else { "Player" };
    let hand = if owner == "Player" {
        format!(
            "{0}, {0}, Basic Darkness Energy, Basic Darkness Energy, Basic Darkness Energy, Basic Darkness Energy, Basic Darkness Energy",
            mon.name
        )
    } else {
        "Skarmory, Skarmory, Basic Metal Energy, Basic Metal Energy, Basic Metal Energy, Basic Metal Energy, Basic Metal Energy".to_string()
    };
    TWO_COPIES
        .replace("{SUBLINE}", mon.subline)
        .replace("{MON}", mon.name)
        .replace("{ABILITY}", mon.ability)
        .replace("{FIRST}", owner)
        .replace("{HAND}", &hand)
        .replace("{O}", owner)
        .replace("{P}", other)
}

fn import(log: &str, deck: &str) -> ImportResult {
    let input = ImportInput {
        decklist: decklist(deck),
        ..Default::default()
    };
    let r = import::import(log, &with_test_pokemon(), &input);
    assert_eq!(r.stop, None);
    r
}

const SKARMORY_DECK: &str = "4 Skarmory TWM 119\n56 Basic {M} Energy MEE 8\n";

/// The questions on the Ability's line: (prompt, number of options).
fn asked(r: &ImportResult, log: &str, mon: &Mon, owner: &str) -> Vec<(String, usize)> {
    let line = line_of(log, &format!("{owner}'s {} used {}.", mon.name, mon.ability), 0);
    r.questions
        .iter()
        .filter(|q| q.key.line == line)
        .map(|q| (q.prompt.clone(), q.options.len()))
        .collect()
}

/// #219: on the opponent's turn, which copy used the Ability only decides which one is
/// marked as having used it, a mark the engine clears at the end of that turn. Read from the
/// card file (Munkidori) or, with none, from the text (the test Pokémon).
#[test]
fn which_copy_used_an_ability_on_the_opponents_turn_is_not_asked() {
    for mon in [&MUNKIDORI, &LOOK_TEST_POKEMON] {
        let log = log(mon, "Opponent");
        let r = import(&log, SKARMORY_DECK);
        assert_eq!(asked(&r, &log, mon, "Opponent"), vec![], "{}", mon.name);
    }
}

/// On your turn the mark is still read (the other copy can still use the Ability this turn,
/// the one that used it can't), so the same choice is asked, with a card file or without.
#[test]
fn which_copy_used_a_once_a_turn_ability_on_your_turn_is_asked() {
    for mon in [&MUNKIDORI, &LOOK_TEST_POKEMON] {
        let log = log(mon, "Player");
        let r = import(&log, mon.deck);
        assert_eq!(
            asked(&r, &log, mon, "Player"),
            vec![(format!("Which {} used {}?", mon.name, mon.ability), 2)],
            "{}",
            mon.name
        );
    }
}

/// Lunar Cycle ("You can't use more than 1 Lunar Cycle Ability each turn") limits the player,
/// so nothing reads which Lunatone used it: still quiet on your turn.
#[test]
fn which_lunatone_used_lunar_cycle_is_still_quiet() {
    let log = read("tests/fixtures/live/q-board-you.txt");
    let r = import(&log, &read("tests/fixtures/live/q-board-you.deck.txt"));
    let line = line_of(&log, "Player's Lunatone used Lunar Cycle.", 0);
    let at: Vec<_> = r.questions.iter().filter(|q| q.key.line == line).collect();
    assert!(at.is_empty(), "{at:?}");
}
