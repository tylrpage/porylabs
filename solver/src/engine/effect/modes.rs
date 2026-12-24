//! `Effect::Modes`: "Choose 1:".

use crate::engine::{Choice, ChoiceKind, EngineError, Input, Pause, Pick, Session, Step};
use crate::game::{Id, Player};

use super::shared::answer::picks_of;
use super::shared::running::building_source;
use super::{Effect, Handler, another, condition_met, does_nothing};

/// The engine's side of `Effect::Modes`.
pub(super) struct Modes;

impl Handler for Modes {
    fn condition_met(&self, s: &Session, player: Player, effect: &Effect) -> bool {
        let Effect::Modes(modes) = effect else {
            another(effect)
        };
        modes
            .iter()
            .any(|mode| mode.iter().all(|e| condition_met(s, player, e)))
    }

    fn does_nothing(
        &self,
        s: &Session,
        player: Player,
        card: Id,
        _before: &[Effect],
        effect: &Effect,
    ) -> bool {
        let Effect::Modes(modes) = effect else {
            another(effect)
        };
        modes.iter().all(|mode| mode_does_nothing(s, player, card, mode))
    }

    fn run(&self, s: &mut Session, player: Player, effect: &Effect) -> Result<Option<Pause>, EngineError> {
        let Effect::Modes(modes) = effect else {
            another(effect)
        };
        match s.listing(|| offered_modes(s, player, modes))[..] {
            [] => Ok(None),
            ref offered => {
                let choice = Choice {
                    player,
                    kind: ChoiceKind::Mode,
                    options: offered.iter().map(|&i| Pick::Count(i as u32)).collect(),
                    min: 1,
                    max: 1,
                    only: Vec::new(),
                    alike: Vec::new(),
                };
                Ok(Some(Pause::Choice(choice)))
            }
        }
    }

    fn resume(
        &self,
        s: &mut Session,
        player: Player,
        effect: &Effect,
        input: Input,
    ) -> Result<(), EngineError> {
        let Effect::Modes(modes) = effect else {
            another(effect)
        };
        let Some(Pick::Count(mode)) = picks_of(input).into_iter().next() else {
            unreachable!("a mode is picked by its index")
        };
        queue_mode(s, player, &modes[mode as usize]);
        Ok(())
    }
}

/// Whether every step of a mode would do nothing (its earlier steps are its `before`).
fn mode_does_nothing(s: &Session, player: Player, card: Id, mode: &[Effect]) -> bool {
    mode.iter()
        .enumerate()
        .all(|(i, e)| does_nothing(s, player, card, &mode[..i], e))
}

/// The modes of a "Choose 1" the player is offered, by index: those whose conditions hold and
/// that wouldn't do nothing.
fn offered_modes(s: &Session, player: Player, modes: &[Vec<Effect>]) -> Vec<usize> {
    let card = building_source(s);
    (0..modes.len())
        .filter(|&i| {
            modes[i].iter().all(|e| condition_met(s, player, e))
                && !mode_does_nothing(s, player, card, &modes[i])
        })
        .collect()
}

/// A mode's steps, next in the queue.
fn queue_mode(s: &mut Session, player: Player, mode: &[Effect]) {
    for effect in mode.iter().rev() {
        s.queue.push_front(Step::Effect {
            player,
            effect: effect.clone(),
        });
    }
}
