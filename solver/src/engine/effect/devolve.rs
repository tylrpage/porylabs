//! `Effect::Devolve`: the player devolves one of their evolved Pokémon.

use crate::engine::setup::at;
use crate::engine::{Choice, ChoiceKind, EngineError, Input, Pause, Pick, Session, Step};
use crate::game::action::{ChangeKind, Zone};
use crate::game::{Id, Player};

use super::shared::answer::one_card;
use super::shared::filter::{Filter, passes};
use super::{Effect, Handler, NextStep, another};

/// The engine's side of `Effect::Devolve`.
pub(super) struct Devolve;

impl Handler for Devolve {
    fn does_nothing(
        &self,
        s: &Session,
        player: Player,
        _card: Id,
        _before: &[Effect],
        effect: &Effect,
    ) -> bool {
        let Effect::Devolve { filter } = effect else {
            another(effect)
        };
        devolve_targets(s, player, filter).is_empty()
    }

    fn run(&self, s: &mut Session, player: Player, effect: &Effect) -> Result<Option<Pause>, EngineError> {
        let Effect::Devolve { filter } = effect else {
            another(effect)
        };
        let targets = s.listed(|| devolve_targets(s, player, filter));
        if targets.is_empty() {
            return Ok(None);
        }
        let choice = Choice {
            player,
            kind: ChoiceKind::InPlay,
            options: targets.into_iter().map(Pick::Card).collect(),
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
        s.queue.push_front(Step::next(DevolveTo {
            player,
            pokemon: one_card(input),
        }));
        Ok(())
    }
}

/// A `Devolve`, once its Pokémon (by bottom card) is chosen: how far it devolves.
#[derive(Debug)]
struct DevolveTo {
    player: Player,
    pokemon: Id,
}

impl NextStep for DevolveTo {
    fn names(&self, id: Id) -> bool {
        self.pokemon == id
    }

    fn exec(&self, s: &mut Session) -> Result<Option<Pause>, EngineError> {
        let &DevolveTo { player, pokemon } = self;
        // The cards it can devolve to: every card of its stack but the top one.
        let below = s.listed(|| devolve_options(s, player, pokemon));
        let choice = Choice {
            player,
            kind: ChoiceKind::Devolve,
            options: below.into_iter().map(Pick::Card).collect(),
            min: 1,
            max: 1,
            only: Vec::new(),
            alike: Vec::new(),
        };
        Ok(Some(Pause::Choice(choice)))
    }

    fn resume(&self, s: &mut Session, input: Input) -> Result<(), EngineError> {
        devolve(s, self.player, self.pokemon, one_card(input))
    }
}

/// The player's evolved Pokémon (2 or more cards in the stack) whose top card passes `filter`,
/// by bottom card, the Active first.
fn devolve_targets(s: &Session, player: Player, filter: &Filter) -> Vec<Id> {
    let me = &s.state.players[player as usize];
    me.active
        .iter()
        .chain(&me.bench)
        .filter(|pk| pk.stack.len() > 1)
        .filter(|pk| pk.stack.last().is_some_and(|&id| passes(s, id, filter)))
        .map(|pk| pk.stack[0])
        .collect()
}

/// The cards the Pokémon whose bottom card is `pokemon` can devolve to: each card of its stack
/// below the top, top first.
fn devolve_options(s: &Session, player: Player, pokemon: Id) -> Vec<Id> {
    let me = &s.state.players[player as usize];
    let pk = me
        .active
        .iter()
        .chain(&me.bench)
        .find(|pk| pk.stack[0] == pokemon)
        .expect("a devolve target is in play");
    pk.stack[..pk.stack.len() - 1].iter().rev().copied().collect()
}

/// The Evolution cards above `to` on the Pokémon whose bottom card is `pokemon` into the hand,
/// top first. The fold clears its Special Conditions (devolving, owner 2026-12-04).
fn devolve(s: &mut Session, player: Player, pokemon: Id, to: Id) -> Result<(), EngineError> {
    let me = &s.state.players[player as usize];
    let stack = &me
        .active
        .iter()
        .chain(&me.bench)
        .find(|pk| pk.stack[0] == pokemon)
        .expect("a devolve target is in play")
        .stack;
    let i = stack
        .iter()
        .position(|&id| id == to)
        .expect("a card of its stack");
    let cards = stack[i + 1..].iter().rev().copied().collect();
    s.change(ChangeKind::Move {
        cards,
        to: at(Zone::Hand),
    })
}
