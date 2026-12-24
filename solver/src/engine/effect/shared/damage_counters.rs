//! Placing damage counters.

use crate::engine::{EngineError, Session};
use crate::game::action::ChangeKind;
use crate::game::{Id, Player};

use super::running::in_attack;

/// Damage counters an effect of the player's puts on `pokemon` (its bottom card), owned by
/// `owner`, unless a prevention of effects stops them.
pub(in crate::engine) fn place_counters(
    s: &mut Session,
    player: Player,
    owner: Player,
    pokemon: Id,
    count: u32,
) -> Result<(), EngineError> {
    if count == 0
        || (in_attack(s)
            && owner != player
            && crate::engine::continuous::attack_effects_prevented(s, owner, pokemon))
    {
        return Ok(());
    }
    s.change(ChangeKind::Counters { pokemon, count })
}
