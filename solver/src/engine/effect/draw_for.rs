//! `Effect::DrawFor`: the player draws cards for each of something.

use crate::engine::setup::cards as cards_step;
use crate::engine::{EngineError, Pause, Session};
use crate::game::action::{ChangeKind, Zone};
use crate::game::{Id, Player};

use super::shared::pokemon::Whose;
use super::{Effect, Handler, another, does_nothing};

/// What a `DrawFor` counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Each {
    /// "for each of your opponent's Benched Pokémon": that side's Benched Pokémon as it draws.
    Benched(Whose),
    /// "for each card you discarded in this way": the cards the player's earlier steps of this
    /// action discarded.
    Discarded,
}

/// The engine's side of `Effect::DrawFor`.
pub(super) struct DrawFor;

impl Handler for DrawFor {
    fn does_nothing(
        &self,
        s: &Session,
        player: Player,
        card: Id,
        before: &[Effect],
        effect: &Effect,
    ) -> bool {
        let &Effect::DrawFor { each, .. } = effect else {
            another(effect)
        };
        s.state.players[player as usize].deck.size() == 0
            || match each {
                Each::Benched(whose) => s.state.players[whose.of(player) as usize].bench.is_empty(),
                // Nothing to count unless an earlier step can discard.
                Each::Discarded => before
                    .iter()
                    .enumerate()
                    .filter(|(_, e)| matches!(e, Effect::Discard { .. }))
                    .all(|(i, e)| does_nothing(s, player, card, &before[..i], e)),
            }
    }

    fn run(&self, s: &mut Session, player: Player, effect: &Effect) -> Result<Option<Pause>, EngineError> {
        let &Effect::DrawFor { count, each } = effect else {
            another(effect)
        };
        let n = match each {
            Each::Benched(whose) => s.state.players[whose.of(player) as usize].bench.len() as u32,
            Each::Discarded => discarded_in_this_action(s, player),
        };
        let count = (count * n).min(s.state.players[player as usize].deck.size());
        if count > 0 {
            s.queue.push_front(cards_step(player, count, Zone::Hand));
        }
        Ok(None)
    }
}

/// The cards the player's earlier steps of this action moved to their discard pile (the card
/// being played moves there only at the end).
fn discarded_in_this_action(s: &Session, player: Player) -> u32 {
    let Some(building) = s.building.as_ref() else {
        return 0;
    };
    building
        .action
        .changes
        .iter()
        .filter_map(|c| match &c.kind {
            ChangeKind::Move { cards, to } if to.zone == Zone::Discard => Some(cards),
            _ => None,
        })
        .flatten()
        .filter(|&&id| s.state.cards.get(&id).is_some_and(|info| info.owner == player))
        .count() as u32
}
