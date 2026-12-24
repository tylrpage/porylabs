//! `Effect::Modes`: "Choose 1:", and "You may …. If you do, …" (one mode the player may leave).

use crate::engine::{Choice, ChoiceKind, EngineError, Input, Pause, Pick, Session, Step};
use crate::game::{Id, Player};

use super::shared::answer::picks_of;
use super::shared::running::{building_source, user};
use super::{Effect, Handler, another, condition_met, does_nothing};

/// The engine's side of `Effect::Modes`.
pub(super) struct Modes;

impl Handler for Modes {
    /// A step the player may leave sets no condition for playing the card.
    fn condition_met(&self, s: &Session, player: Player, effect: &Effect) -> bool {
        let Effect::Modes { modes, may } = effect else {
            another(effect)
        };
        may.is_some()
            || modes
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
        let Effect::Modes { modes, may } = effect else {
            another(effect)
        };
        modes
            .iter()
            .all(|mode| mode_does_nothing(s, player, card, mode, *may))
    }

    fn run(&self, s: &mut Session, player: Player, effect: &Effect) -> Result<Option<Pause>, EngineError> {
        let &Effect::Modes { ref modes, may } = effect else {
            another(effect)
        };
        match s.listing(|| offered_modes(s, player, modes, may))[..] {
            [] => Ok(None),
            ref offered => {
                let choice = Choice {
                    player,
                    kind: ChoiceKind::Mode,
                    options: offered.iter().map(|&i| Pick::Count(i as u32)).collect(),
                    min: u32::from(may.is_none()),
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
        let Effect::Modes { modes, may } = effect else {
            another(effect)
        };
        match picks_of(input)[..] {
            [Pick::Count(mode)] => {
                #[cfg(test)]
                s.goes_on();
                queue_mode(s, player, &modes[mode as usize])
            }
            // Left: nothing of it runs.
            [] if may.is_some() => {}
            ref picks => unreachable!("a mode is picked by its index, not {picks:?}"),
        }
        Ok(())
    }
}

/// Whether every step of a mode would do nothing (its earlier steps are its `before`); of one the player
/// may leave, whether the step the text makes optional (`may`) would, since the others run only with it.
fn mode_does_nothing(s: &Session, player: Player, card: Id, mode: &[Effect], may: Option<usize>) -> bool {
    let nothing = |i: usize| does_nothing(s, player, card, &mode[..i], &mode[i]);
    match may {
        Some(step) => nothing(step),
        None => (0..mode.len()).all(nothing),
    }
}

/// The modes the player is offered, by index: those whose conditions hold and that wouldn't do
/// nothing.
fn offered_modes(s: &Session, player: Player, modes: &[Vec<Effect>], may: Option<usize>) -> Vec<usize> {
    // In an attack too, the Pokémon whose text it is.
    let card = match user(s) {
        Id::MAX => building_source(s),
        pokemon => pokemon,
    };
    (0..modes.len())
        .filter(|&i| {
            modes[i].iter().all(|e| condition_met(s, player, e))
                && !mode_does_nothing(s, player, card, &modes[i], may)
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
