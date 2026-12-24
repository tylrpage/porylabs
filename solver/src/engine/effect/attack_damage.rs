//! `Effect::AttackDamage`: an attack's damage worked out from its printed sign.

use crate::engine::{Chance, ChanceKind, EngineError, Input, Outcome, Pause, Session, Step};
use crate::game::action::{ChangeKind, Coin};
use crate::game::{Id, Player};

use super::shared::amount::{DamageCount, Flips, count_now};
use super::{Effect, Handler, NextStep, another};

/// The engine's side of `Effect::AttackDamage`.
pub(super) struct AttackDamage;

impl Handler for AttackDamage {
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

    fn run(&self, s: &mut Session, player: Player, effect: &Effect) -> Result<Option<Pause>, EngineError> {
        let &Effect::AttackDamage { per, count } = effect else {
            another(effect)
        };
        match count {
            DamageCount::Heads(flips) => {
                s.queue.push_front(Step::next(DamageFlip {
                    player,
                    per,
                    flips,
                    heads: 0,
                    flipped: 0,
                }));
                Ok(None)
            }
            DamageCount::PrizesTaken(_) | DamageCount::CardsInHand(_) | DamageCount::EnergyOn { .. } => {
                let n = count_now(s, player, count).expect("no coin flip");
                crate::engine::turn::place_attack_damage(s, player, per * n)?;
                Ok(None)
            }
        }
    }
}

/// An `AttackDamage` counting heads: the next of its coin flips, with the heads so far;
/// then the damage.
#[derive(Debug)]
struct DamageFlip {
    player: Player,
    per: u32,
    flips: Flips,
    heads: u32,
    flipped: u32,
}

impl NextStep for DamageFlip {
    fn names(&self, _id: Id) -> bool {
        false
    }

    fn exec(&self, _s: &mut Session) -> Result<Option<Pause>, EngineError> {
        Ok(Some(Pause::Chance(Chance {
            kind: ChanceKind::CoinFlip,
            pool: Vec::new(),
            unknown: None,
        })))
    }

    fn resume(&self, s: &mut Session, input: Input) -> Result<(), EngineError> {
        let &DamageFlip {
            player,
            per,
            flips,
            heads,
            flipped,
        } = self;
        let Input::Outcome(Outcome::Coin(result)) = input else {
            unreachable!("{self:?} got an outcome it didn't ask for")
        };
        s.change(ChangeKind::CoinFlip { result })?;
        let (heads, flipped) = (heads + u32::from(result == Coin::Heads), flipped + 1);
        let more = match flips {
            Flips::Coins(n) => flipped < n,
            Flips::UntilTails => result == Coin::Heads,
        };
        if more {
            s.queue.push_front(Step::next(DamageFlip {
                player,
                per,
                flips,
                heads,
                flipped,
            }));
            return Ok(());
        }
        crate::engine::turn::place_attack_damage(s, player, per * heads)
    }
}
