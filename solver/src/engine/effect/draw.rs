//! `Effect::Draw`: the player, or each player, draws a number of cards.

use crate::engine::setup::cards as cards_step;
use crate::engine::{EngineError, Pause, Session};
use crate::game::action::Zone;
use crate::game::{Id, Player};

use super::shared::pokemon::Whose;
use super::shared::running::building_source;
use super::{Effect, Handler, another};

/// The engine's side of `Effect::Draw`.
pub(super) struct Draw;

impl Handler for Draw {
    fn does_nothing(
        &self,
        s: &Session,
        player: Player,
        _card: Id,
        _before: &[Effect],
        effect: &Effect,
    ) -> bool {
        let &Effect::Draw { each_player, .. } = effect else {
            another(effect)
        };
        let me = &s.state.players[player as usize];
        me.deck.size() == 0
            && (!each_player || s.state.players[Whose::Opponents.of(player) as usize].deck.size() == 0)
    }

    fn run(&self, s: &mut Session, player: Player, effect: &Effect) -> Result<Option<Pause>, EngineError> {
        let &Effect::Draw {
            count,
            ref instead,
            each_player,
        } = effect
        else {
            another(effect)
        };
        let count = match instead {
            Some((condition, n)) if condition.holds(s, player, building_source(s)) => {
                #[cfg(test)]
                s.condition_held(condition);
                *n
            }
            _ => count,
        };
        // Queued at the front: the opponent's draw first, so it comes after yours.
        if each_player {
            let them = Whose::Opponents.of(player);
            let theirs = count.min(s.state.players[them as usize].deck.size());
            if theirs > 0 {
                s.queue.push_front(cards_step(them, theirs, Zone::Hand));
            }
        }
        let count = count.min(s.state.players[player as usize].deck.size());
        if count > 0 {
            s.queue.push_front(cards_step(player, count, Zone::Hand));
        }
        Ok(None)
    }
}
