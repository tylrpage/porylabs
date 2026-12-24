//! `Effect::FlipCoin`: "Flip a coin. If heads, …".

use crate::engine::{Chance, ChanceKind, EngineError, Input, Outcome, Pause, Session, Step};
use crate::game::action::{ChangeKind, Coin};
use crate::game::{Id, Player};

use super::{Effect, Handler, another};

/// The engine's side of `Effect::FlipCoin`.
pub(super) struct FlipCoin;

impl Handler for FlipCoin {
    fn does_nothing(
        &self,
        _s: &Session,
        _player: Player,
        _card: Id,
        _before: &[Effect],
        _effect: &Effect,
    ) -> bool {
        false
    }

    fn run(&self, _s: &mut Session, _player: Player, _effect: &Effect) -> Result<Option<Pause>, EngineError> {
        Ok(Some(Pause::Chance(Chance {
            kind: ChanceKind::CoinFlip,
            pool: Vec::new(),
            unknown: None,
        })))
    }

    fn resume(
        &self,
        s: &mut Session,
        player: Player,
        effect: &Effect,
        input: Input,
    ) -> Result<(), EngineError> {
        let Effect::FlipCoin { heads } = effect else {
            another(effect)
        };
        let Input::Outcome(Outcome::Coin(result)) = input else {
            unreachable!("{effect:?} got an outcome it didn't ask for")
        };
        s.change(ChangeKind::CoinFlip { result })?;
        if let (Coin::Heads, Some(heads)) = (result, heads) {
            s.queue.push_front(Step::Effect {
                player,
                effect: (**heads).clone(),
            });
        }
        Ok(())
    }
}
