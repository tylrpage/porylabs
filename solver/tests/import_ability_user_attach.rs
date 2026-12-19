//! An Ability that attaches "to this Pokémon" (Teal Dance) names its user: the Pokémon the
//! log says got the card is the one that used it, never asked (`docs/live-import.md`, "Which
//! Pokémon used an Ability").

use porylabs_solver::import::{self, ImportInput};

mod common;
use common::{cards, decklist, read};

#[test]
fn teal_dance_user_is_the_pokemon_that_got_the_energy() {
    let log = read("tests/fixtures/live/mrayquaza-ogerpon.txt");
    let input = ImportInput {
        decklist: decklist(&read("tests/fixtures/live/mrayquaza-ogerpon.deck.txt")),
        ..Default::default()
    };
    let r = import::import(&log, &cards(), &input);
    assert_eq!(r.stop, None);
    // The Energy went to the Ogerpon in the Active Spot, with another on the Bench.
    for line in [161, 229] {
        assert_eq!(
            log.lines().nth(line).map(str::trim),
            Some(
                "- Opponent attached (mee_1) Basic Grass Energy to (sv6_25) Teal Mask Ogerpon ex in the Active Spot."
            ),
        );
        let at: Vec<_> = r.questions.iter().filter(|q| q.key.line == line).collect();
        assert!(at.is_empty(), "line {line}: {at:?}");
    }
}
