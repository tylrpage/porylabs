//! `Effect::BenchThis`: the card in the hand whose Ability is being used goes onto its player's Bench.

use crate::engine::setup::at;
use crate::engine::{EngineError, Pause, Session};
use crate::game::action::{ChangeKind, Zone};
use crate::game::{Id, Player};

use super::shared::moving_cards::room;
use super::shared::running::user;
use super::{Effect, Handler};

/// The engine's side of `Effect::BenchThis`.
pub(super) struct BenchThis;

impl Handler for BenchThis {
    /// A full Bench, or a card that isn't in the hand.
    fn does_nothing(
        &self,
        s: &Session,
        player: Player,
        card: Id,
        _before: &[Effect],
        _effect: &Effect,
    ) -> bool {
        room(s, player, Zone::Bench) == 0 || !s.state.players[player as usize].hand.contains(&card)
    }

    fn run(&self, s: &mut Session, player: Player, effect: &Effect) -> Result<Option<Pause>, EngineError> {
        let card = user(s);
        if !self.does_nothing(s, player, card, &[], effect) {
            s.change(ChangeKind::Move {
                cards: vec![card],
                to: at(Zone::Bench),
            })?;
        }
        Ok(None)
    }
}
