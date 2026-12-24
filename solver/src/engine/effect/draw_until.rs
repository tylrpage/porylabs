//! `Effect::DrawUntil`: the player draws until they have a number of cards in their hand.

use crate::engine::setup::cards as cards_step;
use crate::engine::{EngineError, Pause, Session};
use crate::game::action::Zone;
use crate::game::{Id, Player};

use super::{Effect, Handler, another};

/// The engine's side of `Effect::DrawUntil`.
pub(super) struct DrawUntil;

impl Handler for DrawUntil {
    fn does_nothing(
        &self,
        s: &Session,
        player: Player,
        card: Id,
        _before: &[Effect],
        effect: &Effect,
    ) -> bool {
        let &Effect::DrawUntil { hand_size } = effect else {
            another(effect)
        };
        let me = &s.state.players[player as usize];
        let others = me.hand.iter().filter(|&&id| id != card).count() as u32;
        me.deck.size() == 0 || others >= hand_size
    }

    fn run(&self, s: &mut Session, player: Player, effect: &Effect) -> Result<Option<Pause>, EngineError> {
        let &Effect::DrawUntil { hand_size } = effect else {
            another(effect)
        };
        let me = &s.state.players[player as usize];
        let count = hand_size.saturating_sub(me.hand.len() as u32).min(me.deck.size());
        if count > 0 {
            s.queue.push_front(cards_step(player, count, Zone::Hand));
        }
        Ok(None)
    }
}
