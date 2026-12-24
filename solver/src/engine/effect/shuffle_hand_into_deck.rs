//! `Effect::ShuffleHandIntoDeck`: the player's hand, or each player's, into their deck.

use crate::engine::{EngineError, Pause, Session};
use crate::game::action::{ChangeKind, DeckPos};
use crate::game::{Id, Player};

use super::shared::pokemon::Whose;
use super::{Effect, Handler, another};

/// The engine's side of `Effect::ShuffleHandIntoDeck`.
pub(super) struct ShuffleHandIntoDeck;

impl Handler for ShuffleHandIntoDeck {
    /// Lillie's Determination: nothing to shuffle in and nothing to draw (owner, 2026-11-28).
    /// Judge: nor in the opponent's hand or deck.
    fn does_nothing(
        &self,
        s: &Session,
        player: Player,
        card: Id,
        _before: &[Effect],
        effect: &Effect,
    ) -> bool {
        let &Effect::ShuffleHandIntoDeck { each_player } = effect else {
            another(effect)
        };
        let me = &s.state.players[player as usize];
        me.hand.iter().all(|&id| id == card)
            && (!each_player
                || s.state.players[Whose::Opponents.of(player) as usize]
                    .hand
                    .is_empty())
    }

    fn run(&self, s: &mut Session, player: Player, effect: &Effect) -> Result<Option<Pause>, EngineError> {
        let &Effect::ShuffleHandIntoDeck { each_player } = effect else {
            another(effect)
        };
        let players = if each_player {
            vec![player, Whose::Opponents.of(player)]
        } else {
            vec![player]
        };
        for p in players {
            let hand = s.state.players[p as usize].hand.clone();
            if !hand.is_empty() {
                s.change(ChangeKind::ToDeck {
                    cards: hand,
                    pos: DeckPos::Pool,
                })?;
            }
            s.change(ChangeKind::Shuffle { player: p })?;
        }
        Ok(None)
    }
}
