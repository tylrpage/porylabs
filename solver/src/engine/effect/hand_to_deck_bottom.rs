//! `Effect::HandToDeckBottom`: a side's hand goes on the bottom of its deck.

use crate::engine::{EngineError, Pause, Session};
use crate::game::action::{ChangeKind, DeckPos};
use crate::game::{Id, Player};

use super::{Effect, Handler, another};

/// The engine's side of `Effect::HandToDeckBottom`.
pub(super) struct HandToDeckBottom;

impl Handler for HandToDeckBottom {
    fn does_nothing(
        &self,
        s: &Session,
        player: Player,
        _card: Id,
        _before: &[Effect],
        effect: &Effect,
    ) -> bool {
        let &Effect::HandToDeckBottom { whose } = effect else {
            another(effect)
        };
        s.state.players[whose.of(player) as usize].hand.is_empty()
    }

    fn run(&self, s: &mut Session, player: Player, effect: &Effect) -> Result<Option<Pause>, EngineError> {
        let &Effect::HandToDeckBottom { whose } = effect else {
            another(effect)
        };
        // Shuffled first, so no one knows their order: one bottom group.
        let hand = s.state.players[whose.of(player) as usize].hand.clone();
        if !hand.is_empty() {
            s.change(ChangeKind::ToDeck {
                cards: hand,
                pos: DeckPos::BottomGroup,
            })?;
        }
        Ok(None)
    }
}
