//! `Effect::Counters`: damage counters placed by an effect.

use crate::engine::{Choice, ChoiceKind, EngineError, Input, Pause, Pick, Session};
use crate::game::action::ActionKind;
use crate::game::{Id, Player};

use super::shared::amount::amount_now;
use super::shared::answer::picks_of;
use super::shared::damage_counters::place_counters;
use super::shared::pokemon::Whose;
use super::{Effect, Handler, another};

/// Where `Effect::Counters` puts its damage counters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CountersOn {
    /// "on your opponent's Active Pokémon".
    OpponentsActive,
    /// "on your opponent's Benched Pokémon in any way you like": one pick of a Benched Pokémon
    /// per counter, in one choice (their order doesn't matter).
    OpponentsBenched,
    /// "on the Attacking Pokémon": the opponent's Pokémon that used the latest attack, wherever
    /// it is now (a `when_damaged_by_an_attack` trigger).
    AttackingPokemon,
    /// "on that Pokémon": the Pokémon put onto a Bench that fired the trigger resolving, either
    /// player's (a `whenever_put_onto_bench` trigger, `trigger::that_pokemon`).
    ThatPokemon,
}

/// The engine's side of `Effect::Counters`.
pub(super) struct Counters;

impl Handler for Counters {
    fn does_nothing(
        &self,
        s: &Session,
        player: Player,
        card: Id,
        _before: &[Effect],
        effect: &Effect,
    ) -> bool {
        let &Effect::Counters { on, .. } = effect else {
            another(effect)
        };
        let theirs = &s.state.players[Whose::Opponents.of(player) as usize];
        match on {
            CountersOn::OpponentsActive => theirs.active.is_none(),
            CountersOn::OpponentsBenched => theirs.bench.is_empty(),
            CountersOn::AttackingPokemon => attacking_pokemon(s, 1 - player).is_none(),
            CountersOn::ThatPokemon => crate::engine::trigger::that_pokemon(s, card).is_none(),
        }
    }

    fn run(&self, s: &mut Session, player: Player, effect: &Effect) -> Result<Option<Pause>, EngineError> {
        let &Effect::Counters { per, count, on } = effect else {
            another(effect)
        };
        let Some(n) = amount_now(s, player, per, count) else {
            return Err(EngineError::Unsupported(
                "a count of damage counters from coin flips",
            ));
        };
        let owner = 1 - player;
        let theirs = &s.state.players[owner as usize];
        match on {
            CountersOn::OpponentsActive => {
                if let Some(pokemon) = theirs.active.as_ref().map(|pk| pk.stack[0]) {
                    place_counters(s, player, owner, pokemon, n)?;
                }
                Ok(None)
            }
            CountersOn::AttackingPokemon => {
                if let Some(pokemon) = attacking_pokemon(s, owner) {
                    place_counters(s, player, owner, pokemon, n)?;
                }
                Ok(None)
            }
            CountersOn::ThatPokemon => {
                let card = match s.building.as_ref().map(|b| &b.action.kind) {
                    Some(&ActionKind::Trigger { card, .. }) => Some(card),
                    Some(&ActionKind::UseAbility { pokemon, .. }) => Some(pokemon),
                    _ => None,
                };
                if let Some((owner, pokemon)) = card.and_then(|c| crate::engine::trigger::that_pokemon(s, c))
                {
                    place_counters(s, player, owner, pokemon, n)?;
                }
                Ok(None)
            }
            CountersOn::OpponentsBenched => {
                let bench: Vec<Id> = s.listed(|| theirs.bench.iter().map(|pk| pk.stack[0]).collect());
                match bench[..] {
                    [] => Ok(None),
                    _ if n == 0 => Ok(None),
                    _ => {
                        // Each Benched Pokémon listed once per counter: an answer is
                        // how many go on each.
                        let options = (0..n)
                            .flat_map(|_| bench.iter().map(|&id| Pick::Card(id)))
                            .collect();
                        let choice = Choice {
                            player,
                            kind: ChoiceKind::InPlay,
                            options,
                            min: n,
                            max: n,
                            only: Vec::new(),
                            alike: Vec::new(),
                        };
                        Ok(Some(Pause::Choice(choice)))
                    }
                }
            }
        }
    }

    fn resume(
        &self,
        s: &mut Session,
        player: Player,
        _effect: &Effect,
        input: Input,
    ) -> Result<(), EngineError> {
        let picks = picks_of(input);
        let owner = 1 - player;
        let bench: Vec<Id> = s.state.players[owner as usize]
            .bench
            .iter()
            .map(|pk| pk.stack[0])
            .collect();
        for pokemon in bench {
            let count = picks.iter().filter(|p| **p == Pick::Card(pokemon)).count() as u32;
            place_counters(s, player, owner, pokemon, count)?;
        }
        Ok(())
    }
}

/// The Pokémon (by bottom card) that used the latest attack, if it's still in play for `side`.
fn attacking_pokemon(s: &Session, side: Player) -> Option<Id> {
    let (index, attacker) = s
        .state
        .history
        .iter()
        .enumerate()
        .rev()
        .find_map(|(index, step)| match step.action.kind {
            ActionKind::Attack { player, pokemon, .. } if player == side => Some((index, pokemon)),
            _ => None,
        })?;
    let attacker = crate::game::queries::pokemon_now(&s.state, attacker, index)?;
    let theirs = &s.state.players[side as usize];
    let mut in_play = theirs.active.iter().chain(&theirs.bench);
    in_play.any(|pk| pk.stack[0] == attacker).then_some(attacker)
}
