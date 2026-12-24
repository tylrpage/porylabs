//! `Effect::Lasting`: an attack's effect during the next turn.

use crate::cards;
use crate::engine::{EngineError, Pause, Session};
use crate::game::action::{ActionKind, ChangeKind};
use crate::game::{Id, Player};

use super::{Effect, Handler, another};

/// The engine's side of `Effect::Lasting`.
pub(super) struct Lasting;

impl Handler for Lasting {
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
        let Effect::Lasting(lasting) = effect else {
            another(effect)
        };
        // Marks it in force: `continuous::left_by_attacks` reads the mark (M8 14).
        let Some(at) = lasting_place(s, lasting) else {
            return Err(EngineError::Unsupported(
                "a lasting effect outside an attack's card file",
            ));
        };
        let prevented = match lasting.held_by {
            crate::engine::continuous::HeldBy::ThisPokemon => false,
            crate::engine::continuous::HeldBy::DefendingPokemon => {
                let opponent = 1 - player;
                match s.state.players[opponent as usize].active.as_ref() {
                    Some(pk) => crate::engine::continuous::attack_effects_prevented(s, opponent, pk.stack[0]),
                    None => true,
                }
            }
        };
        if !prevented {
            s.change(ChangeKind::Choose {
                what: crate::engine::continuous::DURING_NEXT_TURN.into(),
                value: at.to_string(),
            })?;
        }
        Ok(None)
    }
}

/// The place of a lasting effect that runs now among those of the script of the attack being
/// used (`Script::lasting`), from the attacking Pokémon's card file. None outside an attack.
fn lasting_place(s: &Session, lasting: &crate::engine::continuous::Lasting) -> Option<usize> {
    let Some(&ActionKind::Attack {
        player,
        pokemon,
        attack,
        from,
    }) = s.building.as_ref().map(|b| &b.action.kind)
    else {
        return None;
    };
    let source = match from {
        Some(tool) => tool,
        None => {
            let active = s.state.players[player as usize].active.as_ref()?;
            *active.stack.last().filter(|_| active.stack[0] == pokemon)?
        }
    };
    let script = cards::attack_script(s.card(source)?, attack as usize)?;
    script.lasting().iter().position(|l| **l == *lasting)
}
