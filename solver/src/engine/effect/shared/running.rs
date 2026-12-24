//! What the action being built is: the card or Pokémon whose text runs, and whether in an attack.

use crate::engine::Session;
use crate::game::action::ActionKind;
use crate::game::{Id, Player};

use super::pokemon::owner_in_play;

/// The Pokémon whose Ability or attack is being used (`Id::MAX` for none).
pub(in crate::engine) fn user(s: &Session) -> Id {
    match s.building.as_ref().map(|b| &b.action.kind) {
        Some(ActionKind::UseAbility { pokemon, .. } | ActionKind::Attack { pokemon, .. }) => *pokemon,
        _ => Id::MAX,
    }
}

/// The card played or the Pokémon using its Ability in the action being built: not one of the
/// hand's other cards (`Id::MAX` for none).
pub(in crate::engine) fn building_source(s: &Session) -> Id {
    match s.building.as_ref().map(|b| &b.action.kind) {
        Some(ActionKind::PlayCard { card, .. }) | Some(ActionKind::AttachEnergy { card, .. }) => *card,
        Some(ActionKind::UseAbility { pokemon, .. }) => *pokemon,
        Some(ActionKind::UseStadium { card, .. }) => *card,
        _ => Id::MAX,
    }
}

/// The card whose text runs in the action being built: of a Pokémon its top card, a triggered
/// text's its own (`Id::MAX` for none).
#[cfg(test)]
pub(in crate::engine) fn running_card(s: &Session) -> Id {
    match s.building.as_ref().map(|b| &b.action.kind) {
        Some(ActionKind::Trigger { card, .. }) => *card,
        Some(ActionKind::UseAbility { pokemon, .. }) => {
            let players = s.state.players.iter();
            let mut all = players.flat_map(|p| p.active.iter().chain(&p.bench));
            let top = all
                .find(|pk| pk.stack[0] == *pokemon)
                .and_then(|pk| pk.stack.last());
            top.copied().unwrap_or(*pokemon)
        }
        _ => building_source(s),
    }
}

/// Whether the step runs inside an attack (its text), not a Trainer, an Ability or a trigger.
pub(in crate::engine) fn in_attack(s: &Session) -> bool {
    matches!(
        s.building.as_ref().map(|b| &b.action.kind),
        Some(ActionKind::Attack { .. })
    )
}

/// Whether an attack is running and the Pokémon (by bottom card) is an opponent's protected from
/// its effects.
pub(in crate::engine) fn protected_from_attack(s: &Session, player: Player, pokemon: Id) -> bool {
    in_attack(s) && {
        let owner = owner_in_play(s, pokemon);
        owner != player && crate::engine::continuous::attack_effects_prevented(s, owner, pokemon)
    }
}
