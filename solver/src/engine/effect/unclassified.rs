//! `Effect::Unclassified`: test-only, does nothing.

use crate::engine::{EngineError, Pause, Session};
use crate::game::{Id, Player};

use super::{Effect, Handler};

/// The engine's side of `Effect::Unclassified`.
pub(super) struct Unclassified;

impl Handler for Unclassified {
    fn does_nothing(
        &self,
        _s: &Session,
        _player: Player,
        _card: Id,
        _before: &[Effect],
        _effect: &Effect,
    ) -> bool {
        false
    }

    fn run(&self, _s: &mut Session, _player: Player, _effect: &Effect) -> Result<Option<Pause>, EngineError> {
        Ok(None)
    }
}
