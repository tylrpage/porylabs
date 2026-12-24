//! `Effect::OpponentDraws`: the player's opponent draws cards.

use crate::engine::setup::cards as cards_step;
use crate::engine::{EngineError, Pause, Session};
use crate::game::action::Zone;
use crate::game::{Id, Player};

use super::shared::pokemon::Whose;
use super::{Effect, Handler, another};

/// The engine's side of `Effect::OpponentDraws`.
pub(super) struct OpponentDraws;

impl Handler for OpponentDraws {
    fn does_nothing(
        &self,
        s: &Session,
        player: Player,
        _card: Id,
        _before: &[Effect],
        _effect: &Effect,
    ) -> bool {
        s.state.players[Whose::Opponents.of(player) as usize].deck.size() == 0
    }

    fn run(&self, s: &mut Session, player: Player, effect: &Effect) -> Result<Option<Pause>, EngineError> {
        let &Effect::OpponentDraws { count } = effect else {
            another(effect)
        };
        let them = Whose::Opponents.of(player);
        let count = count.min(s.state.players[them as usize].deck.size());
        if count > 0 {
            s.queue.push_front(cards_step(them, count, Zone::Hand));
        }
        Ok(None)
    }
}
