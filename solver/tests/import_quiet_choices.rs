//! No question on the opponent's turn about a difference the engine clears by its end
//! (`docs/live-import.md`, Implementation, "No question whose answer changes nothing", third
//! rule; #225, #219).

use porytools_solver::import::{self, ImportInput, ImportResult};

mod common;
use common::{cards, decklist, line_of, read};

/// Two Munkidori, one Active with a Basic Darkness Energy and 3 damage counters, one on the
/// Bench with a Basic Darkness Energy, before one uses Adrena-Brain ("Once during your
/// turn, if this Pokémon has any Darkness Energy attached, you may move up to 3 damage
/// counters from 1 of your Pokémon to 1 of your opponent's Pokémon."). Neither has a card
/// file. `{O}` is the side that owns them, `{P}` the other.
const TWO_MUNKIDORI: &str = "Setup
Player chose heads for the opening coin flip.
{FIRST} won the coin toss.
{FIRST} decided to go first.
Player drew 7 cards for the opening hand.
- 7 drawn cards.
   • {HAND}
Opponent drew 7 cards for the opening hand.
- 7 drawn cards.
{O} played Munkidori to the Active Spot.
{P} played Skarmory to the Active Spot.

{O}'s Turn
{O} drew a card.
{O} played Munkidori to the Bench.
{O} attached Basic Darkness Energy to Munkidori on the Bench.
{O} ended their turn.

{P}'s Turn
{P} drew a card.
{P} attached Basic Metal Energy to Skarmory in the Active Spot.
{P}'s Skarmory used Cutting Wind on {O}'s Munkidori for 30 damage.

{O}'s Turn
{O} drew a card.
{O} attached Basic Darkness Energy to Munkidori in the Active Spot.
{O}'s Munkidori used Adrena-Brain.
- {O} moved 2 damage counters from {O}'s Munkidori to {P}'s Skarmory.
{O} ended their turn.
";

const ADRENA_BRAIN: &str = "{O}'s Munkidori used Adrena-Brain.";

/// The log with `owner` ("Player" or "Opponent") owning the Munkidori and going first.
fn log(owner: &str) -> String {
    let other = if owner == "Player" { "Opponent" } else { "Player" };
    let hand = if owner == "Player" {
        "Munkidori, Munkidori, Basic Darkness Energy, Basic Darkness Energy, Basic Darkness Energy, Basic Darkness Energy, Basic Darkness Energy"
    } else {
        "Skarmory, Skarmory, Basic Metal Energy, Basic Metal Energy, Basic Metal Energy, Basic Metal Energy, Basic Metal Energy"
    };
    TWO_MUNKIDORI
        .replace("{FIRST}", owner)
        .replace("{HAND}", hand)
        .replace("{O}", owner)
        .replace("{P}", other)
}

fn import(log: &str, deck: &str) -> ImportResult {
    let input = ImportInput {
        decklist: decklist(deck),
        ..Default::default()
    };
    let r = import::import(log, &cards(), &input);
    assert_eq!(r.stop, None);
    r
}

const SKARMORY_DECK: &str = "4 Skarmory TWM 119\n56 Basic {M} Energy MEE 8\n";
const MUNKIDORI_DECK: &str = "4 Munkidori TWM 95\n56 Basic {D} Energy MEE 7\n";

/// The questions on the Adrena-Brain line: (prompt, number of options).
fn asked(r: &ImportResult, log: &str, owner: &str) -> Vec<(String, usize)> {
    let line = line_of(log, &ADRENA_BRAIN.replace("{O}", owner), 0);
    r.questions
        .iter()
        .filter(|q| q.key.line == line)
        .map(|q| (q.prompt.clone(), q.options.len()))
        .collect()
}

#[test]
fn munkidori_has_no_card_file() {
    let cards = cards();
    let munkidori = cards.named("Munkidori");
    assert!(!munkidori.is_empty());
    assert!(
        munkidori
            .iter()
            .all(|c| porytools_solver::cards::of(&c.id).is_none())
    );
}

/// #219: on the opponent's turn, which Munkidori used Adrena-Brain only decides which one
/// is marked as having used it, a mark the engine clears at the end of that turn.
#[test]
fn which_copy_used_an_ability_on_the_opponents_turn_is_not_asked() {
    let log = log("Opponent");
    let r = import(&log, SKARMORY_DECK);
    assert_eq!(asked(&r, &log, "Opponent"), Vec::<(String, usize)>::new());
}

/// On your turn the mark is still read (the other Munkidori can still use Adrena-Brain this
/// turn, the one that used it can't), so the same choice is asked.
#[test]
fn which_copy_used_a_once_a_turn_ability_on_your_turn_is_asked() {
    let log = log("Player");
    let r = import(&log, MUNKIDORI_DECK);
    assert_eq!(
        asked(&r, &log, "Player"),
        vec![("Which Munkidori used Adrena-Brain?".to_string(), 2)]
    );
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
