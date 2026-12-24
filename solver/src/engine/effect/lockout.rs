//! `Effect::Lockout`: a lasting "can't" effect of an attack. The Lockouts query (`engine/lockout.rs`)
//! reads it from the attack in the history.

use crate::engine::{EngineError, Pause, Session};
use crate::game::{Id, Player};

use super::{Effect, Handler};

/// The engine's side of `Effect::Lockout`.
pub(super) struct Lockout;

impl Handler for Lockout {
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
