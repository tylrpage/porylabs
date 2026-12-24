//! `Effect::EvolveSkippingStage1`: a Basic Pokémon in play evolves into a Stage 2 from the hand.

use crate::card_data::{Card, Cards};
use crate::engine::setup::at;
use crate::engine::turn::can_evolve_now;
use crate::engine::{Choice, ChoiceKind, EngineError, Input, Pause, Pick, Session, Step};
use crate::game::action::{ChangeKind, Zone};
use crate::game::{Id, Player};

use super::shared::answer::one_card;
use super::{Effect, Handler, NextStep};

/// The engine's side of `Effect::EvolveSkippingStage1`.
pub(super) struct EvolveSkippingStage1;

impl Handler for EvolveSkippingStage1 {
    /// A Basic that can evolve now, and a Stage 2 in hand for it.
    fn condition_met(&self, s: &Session, player: Player, _effect: &Effect) -> bool {
        !stage_2_targets(s, player).is_empty()
    }

    /// Its condition already asks for a Basic to evolve and a Stage 2 to do it with.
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

    fn run(&self, s: &mut Session, player: Player, _effect: &Effect) -> Result<Option<Pause>, EngineError> {
        let basics: Vec<Id> = s.listed(|| {
            stage_2_targets(s, player)
                .into_iter()
                .map(|(onto, _)| onto)
                .collect()
        });
        let choice = Choice {
            player,
            kind: ChoiceKind::InPlay,
            options: basics.into_iter().map(Pick::Card).collect(),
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
        _effect: &Effect,
        input: Input,
    ) -> Result<(), EngineError> {
        s.queue.push_front(Step::next(Stage2Onto {
            player,
            onto: one_card(input),
        }));
        Ok(())
    }
}

/// Once the Basic is chosen: a Stage 2 from the hand onto it.
#[derive(Debug)]
struct Stage2Onto {
    player: Player,
    onto: Id,
}

impl NextStep for Stage2Onto {
    fn names(&self, id: Id) -> bool {
        self.onto == id
    }

    fn exec(&self, s: &mut Session) -> Result<Option<Pause>, EngineError> {
        let &Stage2Onto { player, onto } = self;
        let stage_2s = s.listed(|| {
            stage_2_targets(s, player)
                .into_iter()
                .find(|(basic, _)| *basic == onto)
                .map(|(_, cards)| cards)
                .expect("checked")
        });
        let choice = Choice {
            player,
            kind: ChoiceKind::Evolution,
            options: stage_2s.into_iter().map(Pick::Card).collect(),
            min: 1,
            max: 1,
            only: Vec::new(),
            alike: Vec::new(),
        };
        Ok(Some(Pause::Choice(choice)))
    }

    fn resume(&self, s: &mut Session, input: Input) -> Result<(), EngineError> {
        evolve(s, one_card(input), self.onto)
    }
}

/// Rare Candy's targets: each of the player's Basic Pokémon in play (by its bottom card) that
/// can evolve now, with the Stage 2 cards in the hand that evolve from it, one per print.
fn stage_2_targets(s: &Session, player: Player) -> Vec<(Id, Vec<Id>)> {
    let me = &s.state.players[player as usize];
    me.active
        .iter()
        .chain(&me.bench)
        .filter_map(|pk| {
            let basic = s.card(*pk.stack.last()?)?;
            if basic.stage.as_deref() != Some("Basic") || can_evolve_now(s, pk.stack[0]).is_err() {
                return None;
            }
            let mut stage_2s: Vec<Id> = Vec::new();
            for &id in &me.hand {
                let print = s.state.print_of(id);
                let new_print = stage_2s.iter().all(|&other| s.state.print_of(other) != print);
                if new_print && s.card(id).is_some_and(|c| skips_stage_1(s.cards, c, &basic.name)) {
                    stage_2s.push(id);
                }
            }
            (!stage_2s.is_empty()).then_some((pk.stack[0], stage_2s))
        })
        .collect()
}

/// Whether `card` is a Stage 2 that evolves from a Stage 1 that evolves from `basic` (by
/// name).
pub fn skips_stage_1(cards: &Cards, card: &Card, basic: &str) -> bool {
    card.stage.as_deref() == Some("Stage 2")
        && card.evolves_from.as_deref().is_some_and(|stage_1| {
            cards
                .named(stage_1)
                .iter()
                .any(|c| c.stage.as_deref() == Some("Stage 1") && c.evolves_from.as_deref() == Some(basic))
        })
}

/// `card` from the hand onto the stack of the Pokémon whose bottom card is `onto`.
fn evolve(s: &mut Session, card: Id, onto: Id) -> Result<(), EngineError> {
    s.change(ChangeKind::Move {
        cards: vec![card],
        to: at(Zone::Stack { on: onto }),
    })
}
