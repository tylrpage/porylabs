//! `Effect::When`: a step that runs only if a condition holds.

use crate::engine::{EngineError, Pause, Session, Step};
use crate::game::{Id, Player};

use super::shared::condition::Condition;
use super::shared::running::building_source;
use super::{Effect, Handler, another, does_nothing};

/// The engine's side of `Effect::When`.
pub(super) struct When;

impl Handler for When {
    fn does_nothing(
        &self,
        s: &Session,
        player: Player,
        card: Id,
        before: &[Effect],
        effect: &Effect,
    ) -> bool {
        let Effect::When { condition, then } = effect else {
            another(effect)
        };
        // "If they put any cards … in this way", "If you do": not when every earlier step
        // does nothing.
        let none_put = matches!(
            condition,
            Condition::PutAnyInDeck | Condition::Switched | Condition::AttachedToActive
        ) && before
            .iter()
            .enumerate()
            .all(|(i, e)| does_nothing(s, player, card, &before[..i], e));
        condition.cannot_hold(s, player) || none_put || does_nothing(s, player, card, before, then)
    }

    fn run(&self, s: &mut Session, player: Player, effect: &Effect) -> Result<Option<Pause>, EngineError> {
        let Effect::When { condition, then } = effect else {
            another(effect)
        };
        if condition.holds(s, player, building_source(s)) {
            #[cfg(test)]
            {
                s.condition_held(condition);
                s.goes_on();
            }
            s.queue.push_front(Step::Effect {
                player,
                effect: (**then).clone(),
            });
        }
        Ok(None)
    }
}
