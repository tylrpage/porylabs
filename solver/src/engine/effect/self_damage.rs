//! `Effect::SelfDamage`: "This Pokémon also does … damage to itself."

use crate::engine::{EngineError, Pause, Session};
use crate::game::{Id, Player};

use super::{Effect, Handler, another};

/// The engine's side of `Effect::SelfDamage`.
pub(super) struct SelfDamage;

impl Handler for SelfDamage {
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

    fn run(&self, s: &mut Session, player: Player, effect: &Effect) -> Result<Option<Pause>, EngineError> {
        let &Effect::SelfDamage { amount } = effect else {
            another(effect)
        };
        if let Some(pk) = &s.state.players[player as usize].active {
            let attacker = pk.stack[0];
            crate::engine::turn::attack_damages(s, player, amount, &[attacker])?;
        }
        Ok(None)
    }
}
