//! What the queries read of the history up to one point, worked out once (`State::settle`).
//! A solver plays thousands of short lines from one node of a long game: without this, every
//! query of every position reads the whole game again. It only saves reading: a query answers
//! the same with it and without (`queries.rs`).

use std::sync::Arc;

use super::action::ActionKind;
use super::queries::{
    Stacks, devolved_this_turn, has_seen_deck, knocked_out_last_turn, play_turns, stack_before,
};
use super::record::{Id, Player};
use super::state::State;

/// A state's `Settled`, if it has one. Not part of what the state says: equal to any other.
#[derive(Clone, Debug, Default)]
pub struct Past(Option<Arc<Settled>>);

impl PartialEq for Past {
    fn eq(&self, _: &Past) -> bool {
        true
    }
}

/// When a Pokémon came into play and last evolved (`play_turns`).
type PlayTurns = (u32, Option<u32>);

/// The facts of the history's first `len` actions, for queries later in the same turn.
#[derive(Debug)]
pub struct Settled {
    /// How many actions it covers.
    pub(super) len: usize,
    turn: u32,
    /// Each Pokémon in play: its stack then, and its `play_turns`.
    pub(super) turns: Vec<(Vec<Id>, PlayTurns)>,
    /// Every Pokémon's cards as `Stacks` follows them, and the turn's Ability uses.
    pub(super) stacks: Stacks,
    pub(super) uses: Vec<(Player, Id)>,
    /// The Pokémon (by their bottom cards) that devolved this turn.
    pub(super) devolved: Vec<Id>,
    /// By player: `has_seen_deck`, and `knocked_out_last_turn`, which nothing in a turn changes.
    pub(super) seen_deck: [bool; 2],
    pub(super) knocked_out: [bool; 2],
    /// `stack_before` of the attackers of this turn and the two before: the action's index, the
    /// attacker and its stack.
    pub(super) attackers: Vec<(usize, Id, Vec<Id>)>,
}

impl State {
    /// Works out the facts of the history so far, for the rest of this turn. The history may
    /// only grow after it.
    pub fn settle(&mut self) {
        self.past = Past::default();
        let in_play = || self.players.iter().flat_map(|p| p.active.iter().chain(&p.bench));
        let mut stacks = Stacks::default();
        let mut uses = Vec::new();
        stacks.follow(&self.history, self.turn, &mut uses);
        let settled = Settled {
            len: self.history.len(),
            turn: self.turn,
            turns: in_play()
                .filter_map(|pk| Some((pk.stack.clone(), play_turns(self, pk.stack[0])?)))
                .collect(),
            stacks,
            uses,
            devolved: in_play()
                .map(|pk| pk.stack[0])
                .filter(|&id| devolved_this_turn(self, id))
                .collect(),
            seen_deck: [0, 1].map(|p| has_seen_deck(self, p, self.turn)),
            knocked_out: [0, 1].map(|p| knocked_out_last_turn(self, p)),
            attackers: self
                .history
                .iter()
                .enumerate()
                .filter(|(_, step)| step.turn + 2 >= self.turn)
                .filter_map(|(i, step)| match step.action.kind {
                    ActionKind::Attack { pokemon, .. } => Some((i, pokemon, stack_before(self, pokemon, i))),
                    _ => None,
                })
                .collect(),
        };
        self.past = Past(Some(Arc::new(settled)));
    }

    /// The settled facts, while they hold: in the turn they were worked out in.
    pub(super) fn settled(&self) -> Option<&Settled> {
        self.past.0.as_deref().filter(|s| s.turn == self.turn)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::fold;
    use crate::game::queries::{ability_uses_this_turn, knocked_out_by_attack_damage};
    use crate::game::record::Record;
    use crate::solver::tests::keys::import_log;

    /// Every query that reads the settled facts, asked of everything it can be asked of.
    fn answers(state: &State) -> String {
        let in_play = state.players.iter().flat_map(|p| p.active.iter().chain(&p.bench));
        let of_pokemon: Vec<_> = in_play
            .map(|pk| {
                let id = pk.stack[0];
                (id, play_turns(state, id), devolved_this_turn(state, id))
            })
            .collect();
        let of_steps: Vec<_> = (0..state.history.len())
            .filter_map(|i| match state.history[i].action.kind {
                ActionKind::Attack { pokemon, .. } => Some(stack_before(state, pokemon, i)),
                ActionKind::KnockOut { pokemon } => {
                    knocked_out_by_attack_damage(state, pokemon, i).map(|k| vec![k.attacker])
                }
                _ => None,
            })
            .collect();
        let of_players = [0, 1].map(|p| {
            (
                has_seen_deck(state, p, state.turn),
                knocked_out_last_turn(state, p),
            )
        });
        format!(
            "{of_pokemon:?} {of_steps:?} {of_players:?} {:?}",
            ability_uses_this_turn(state)
        )
    }

    /// Real games: at every node, settled at any earlier node of the same turn, every query
    /// answers as it does reading the whole history.
    #[test]
    fn a_settled_state_answers_as_the_whole_history_does() {
        let cards = crate::cards::testing::cards();
        let mut compared = 0;
        for name in ["alakazam-mirror", "mlucario-ceruledge", "alakazam-mlucario"] {
            let record: Record = import_log(cards, name);
            let states: Vec<State> = record
                .path_to(record.main_line_end().unwrap())
                .iter()
                .map(|&n| fold(&record, Some(n)).unwrap())
                .collect();
            for (i, at) in states.iter().enumerate() {
                let plain = answers(at);
                for from in states[..=i].iter().rev().take_while(|s| s.turn == at.turn) {
                    let mut settled = from.clone();
                    settled.settle();
                    let mut later = at.clone();
                    later.past = settled.past;
                    assert_eq!(
                        answers(&later),
                        plain,
                        "{name}, node {i}, from {}",
                        from.history.len()
                    );
                    compared += 1;
                }
            }
        }
        assert!(compared > 1000, "{compared}");
    }
}
