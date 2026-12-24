//! `Effect::ShuffleDeck`: the player shuffles their deck.

use crate::engine::{EngineError, Pause, Session};
use crate::game::action::ChangeKind;
use crate::game::{Id, Player};

use super::{Effect, Handler};

/// The engine's side of `Effect::ShuffleDeck`.
pub(super) struct ShuffleDeck;

impl Handler for ShuffleDeck {
    /// "Then, shuffle your deck" only follows a search: on its own it isn't an effect.
    fn does_nothing(
        &self,
        _s: &Session,
        _player: Player,
        _card: Id,
        _before: &[Effect],
        _effect: &Effect,
    ) -> bool {
        true
    }

    fn run(&self, s: &mut Session, player: Player, _effect: &Effect) -> Result<Option<Pause>, EngineError> {
        s.change(ChangeKind::Shuffle { player })?;
        Ok(None)
    }
}
