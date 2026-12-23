//! An attack's damage to Pokémon other than the Active (`damage_to`, #276): its attack ends the
//! turn, so a goal for this turn keeps its odds and the positions searched with the card in play
//! and in the deck, as with a card alike but for the text, and nothing of the card is left out.

use super::described::question;
use super::inert::contents;
use super::*;
use crate::cards::testing;
use crate::engine::Command;
use crate::solver::forward::{Found, With, forward_with};

/// Two Basic {L} Pokémon with no Retreat Cost and one attack for {C}: Emolga's Sky Wave also does
/// damage to every Benched Pokémon, Pikachu's has no text.
const EMOLGA: &str = "TWM-69";
const PIKACHU: &str = "30C-31";

/// Your turn 1 going second: `attacker` Active with an Energy on it, 2 more in the deck.
fn board(attacker: &'static str) -> Session<'static> {
    let deck = contents(&[
        (attacker, 3),
        (DRAW_4_SUPPORTER, 1),
        (RIOLU, 3),
        (POKE_PAD, 2),
        (PSYCHIC, 13),
    ]);
    let mut hand = [PSYCHIC; 7];
    hand[..3].copy_from_slice(&[attacker, DRAW_4_SUPPORTER, POKE_PAD]);
    let prizes = [RIOLU, RIOLU, RIOLU, PSYCHIC, PSYCHIC, PSYCHIC];
    let s = your_turn_1_going_second(deck, &hand, 0, &prizes, PSYCHIC);
    testing::with_on_active(&s, 0, &[PSYCHIC])
}

#[test]
fn this_turns_goals_keep_their_odds_and_positions_beside_an_attack_with_no_text() {
    for wanted in [Some(RIOLU), None] {
        let [with, without] = [EMOLGA, PIKACHU].map(|attacker| {
            // `None`: the attacker's own card.
            let goal = in_hand(wanted.unwrap_or(attacker), 1);
            let s = board(attacker);
            let attack = (Command::Attack { attack: 0 }, Ok(()));
            assert!(s.legal_commands().contains(&attack));
            let record = s.record().clone();
            let asked = question(&record, &goal);
            match forward_with(&asked, With::default(), &|_| false, &mut |_| {}).unwrap() {
                Found::Odds(odds) => {
                    assert!(odds.not_supported.is_empty(), "{:?}", odds.not_supported);
                    Some((odds.odds, odds.whole, odds.work.positions))
                }
                Found::AlreadyTrue => None,
            }
        });
        assert_eq!(with, without);
    }
}
