//! `Effect::Discard`: the player discards cards of their choice.

use crate::engine::setup::at;
use crate::engine::{Choice, ChoiceKind, EngineError, Input, Pause, Pick, Session};
use crate::game::action::{ChangeKind, Zone};
use crate::game::{Id, Player};

use super::shared::answer::cards_of;
use super::shared::filter::{Filter, passes};
use super::shared::running::in_attack;
use super::{Effect, Handler, another};

/// The engine's side of `Effect::Discard`.
pub(super) struct Discard;

impl Handler for Discard {
    fn does_nothing(
        &self,
        s: &Session,
        player: Player,
        card: Id,
        _before: &[Effect],
        effect: &Effect,
    ) -> bool {
        let &Effect::Discard {
            count, ref filter, ..
        } = effect
        else {
            another(effect)
        };
        let passing = discardable(s, player, card, filter);
        passing == 0 || (!count.is_all() && passing < count.least(in_attack(s)))
    }

    fn is_a_cost(&self, cost: &Effect) -> bool {
        matches!(cost, Effect::Discard { from: Zone::Hand, .. })
    }

    fn can_pay(&self, s: &Session, player: Player, card: Id, cost: &Effect) -> bool {
        match cost {
            Effect::Discard {
                from: Zone::Hand,
                count,
                filter,
            } => discardable(s, player, card, filter) >= count.least(in_attack(s)),
            _ => false,
        }
    }

    fn run(&self, s: &mut Session, player: Player, effect: &Effect) -> Result<Option<Pause>, EngineError> {
        let &Effect::Discard {
            from,
            count,
            ref filter,
        } = effect
        else {
            another(effect)
        };
        if from != Zone::Hand {
            return Err(EngineError::Unsupported("a discard from anywhere but the hand"));
        }
        let hand: Vec<Id> = s.listed(|| {
            s.state.players[player as usize]
                .hand
                .iter()
                .copied()
                .filter(|&id| passes(s, id, filter))
                .collect()
        });
        // A cost is checked before (`can_pay`); an attack's discard takes what it can.
        let max = count.max.min(hand.len() as u32);
        let min = count.least(in_attack(s)).min(max);
        if max == 0 {
            return Ok(None);
        }
        let choice = Choice {
            player,
            kind: ChoiceKind::Discard,
            options: hand.into_iter().map(Pick::Card).collect(),
            min,
            max,
            only: Vec::new(),
            alike: Vec::new(),
        };
        Ok(Some(Pause::Choice(choice)))
    }

    fn resume(
        &self,
        s: &mut Session,
        _player: Player,
        _effect: &Effect,
        input: Input,
    ) -> Result<(), EngineError> {
        let cards = cards_of(input);
        // "Up to": none chosen.
        if cards.is_empty() {
            return Ok(());
        }
        discard(s, cards)
    }
}

/// How many of the player's other cards in hand pass `filter` (`card` is the one played).
fn discardable(s: &Session, player: Player, card: Id, filter: &Filter) -> u32 {
    s.state.players[player as usize]
        .hand
        .iter()
        .filter(|&&id| id != card && passes(s, id, filter))
        .count() as u32
}

fn discard(s: &mut Session, cards: Vec<Id>) -> Result<(), EngineError> {
    s.change(ChangeKind::Move {
        cards,
        to: at(Zone::Discard),
    })
}
