//! `Effect::ThisTurn`: "During this turn, …".

use crate::cards;
use crate::engine::{EngineError, Pause, Session};
use crate::game::action::{ActionKind, ChangeKind};
use crate::game::{Id, Player};

use super::{Effect, Handler, another};

/// The engine's side of `Effect::ThisTurn`.
pub(super) struct ThisTurn;

impl Handler for ThisTurn {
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

    fn run(&self, s: &mut Session, _player: Player, effect: &Effect) -> Result<Option<Pause>, EngineError> {
        let Effect::ThisTurn(effect) = effect else {
            another(effect)
        };
        // Marks it in force: `continuous::this_turn` reads the mark (M8 12).
        if let Some(at) = this_turn_place(s, effect) {
            s.change(ChangeKind::Choose {
                what: crate::engine::continuous::DURING_THIS_TURN.into(),
                value: at.to_string(),
            })?;
        }
        Ok(None)
    }
}

/// The place of a "During this turn" effect that runs now among those of the script of the
/// card being played (`Script::during_this_turn`). None outside a `playCard`.
fn this_turn_place(s: &Session, effect: &crate::engine::ContinuousEffect) -> Option<usize> {
    let Some(ActionKind::PlayCard { card, .. }) = s.building.as_ref().map(|b| &b.action.kind) else {
        return None;
    };
    let script = s.card(*card).and_then(|c| cards::of(&c.id)?.effect.script())?;
    script.during_this_turn().iter().position(|e| **e == *effect)
}
