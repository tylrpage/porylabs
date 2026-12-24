//! `Effect::SpecialCondition`: an Active Pokémon is now affected by a Special Condition.

use crate::engine::{EngineError, Pause, Session};
use crate::game::action::ChangeKind;
use crate::game::{Id, Player};

use super::shared::running::in_attack;
use super::{Effect, Handler, another};

/// The engine's side of `Effect::SpecialCondition`.
pub(super) struct SpecialCondition;

impl Handler for SpecialCondition {
    fn does_nothing(
        &self,
        s: &Session,
        player: Player,
        _card: Id,
        _before: &[Effect],
        effect: &Effect,
    ) -> bool {
        let &Effect::SpecialCondition { whose, .. } = effect else {
            another(effect)
        };
        s.state.players[whose.of(player) as usize].active.is_none()
    }

    fn run(&self, s: &mut Session, player: Player, effect: &Effect) -> Result<Option<Pause>, EngineError> {
        let &Effect::SpecialCondition { whose, condition } = effect else {
            another(effect)
        };
        if let Some(pk) = &s.state.players[whose.of(player) as usize].active {
            let pokemon = pk.stack[0];
            let target = whose.of(player);
            // "can't be affected by any Special Conditions" (Festival Grounds), or
            // "Prevent all effects of attacks used by your opponent's Pokémon" (Mist
            // Energy) for an attack's on the opponent's Pokémon.
            if crate::engine::continuous::protected_from_conditions(s, pokemon)
                || (in_attack(s)
                    && target != player
                    && crate::engine::continuous::attack_effects_prevented(s, target, pokemon))
            {
                return Ok(None);
            }
            s.change(ChangeKind::Condition {
                pokemon,
                add: Some(condition),
                remove: None,
            })?;
        }
        Ok(None)
    }
}
