//! `Effect::SwitchActive`: a side's Active switches with one of its Benched Pokémon.

use crate::engine::{Choice, ChoiceKind, EngineError, Input, Pause, Pick, Session};
use crate::game::action::ChangeKind;
use crate::game::{Id, Player};

use super::shared::answer::one_card;
use super::shared::filter::{Filter, passes};
use super::shared::pokemon::Whose;
use super::{Effect, Handler, another};

/// The engine's side of `Effect::SwitchActive`.
pub(super) struct SwitchActive;

impl Handler for SwitchActive {
    fn does_nothing(
        &self,
        s: &Session,
        player: Player,
        _card: Id,
        _before: &[Effect],
        effect: &Effect,
    ) -> bool {
        let &Effect::SwitchActive {
            whose,
            ref filter,
            ref active,
        } = effect
        else {
            another(effect)
        };
        let side = &s.state.players[whose.of(player) as usize];
        let active_passes = side
            .active
            .as_ref()
            .and_then(|pk| pk.stack.last())
            .and_then(|&id| s.card(id))
            .is_some_and(|c| active.passes(c));
        !active_passes || switchable(s, whose.of(player), filter).is_empty()
    }

    fn run(&self, s: &mut Session, player: Player, effect: &Effect) -> Result<Option<Pause>, EngineError> {
        let &Effect::SwitchActive {
            whose,
            ref filter,
            ref active,
        } = effect
        else {
            another(effect)
        };
        let side = whose.of(player);
        let bench = s.listed(|| switchable(s, side, filter));
        let active_passes = s.state.players[side as usize]
            .active
            .as_ref()
            .and_then(|pk| pk.stack.last())
            .is_some_and(|&id| passes(s, id, active));
        // A card's switch is checked before (`does_nothing`); an attack's switch with
        // an empty Bench, or an Active that doesn't pass, does nothing.
        if bench.is_empty() || !active_passes {
            return Ok(None);
        }
        let choice = Choice {
            player,
            kind: match whose {
                Whose::Yours => ChoiceKind::Benched,
                Whose::Opponents => ChoiceKind::OpponentsBenched,
            },
            options: bench.into_iter().map(Pick::Card).collect(),
            min: 1,
            max: 1,
            only: Vec::new(),
            alike: Vec::new(),
        };
        Ok(Some(Pause::Choice(choice)))
    }

    fn resume(
        &self,
        s: &mut Session,
        player: Player,
        effect: &Effect,
        input: Input,
    ) -> Result<(), EngineError> {
        let &Effect::SwitchActive { whose, .. } = effect else {
            another(effect)
        };
        s.change(ChangeKind::Switch {
            player: whose.of(player),
            bench: one_card(input),
        })
    }
}

/// The side's Benched Pokémon (by bottom card) whose top card passes `filter`.
fn switchable(s: &Session, side: Player, filter: &Filter) -> Vec<Id> {
    s.state.players[side as usize]
        .bench
        .iter()
        .filter(|pk| pk.stack.last().is_some_and(|&id| passes(s, id, filter)))
        .map(|pk| pk.stack[0])
        .collect()
}
