//! What the queries read of the history up to one point, worked out once (`State::settle`).
//! A solver plays thousands of short lines from one node of a long game: without this, every
//! query of every position reads the whole game again. It only saves reading: a query answers
//! the same with it and without (`queries.rs`).

use std::sync::Arc;

use super::action::ActionKind;
use super::lives::Lives;
use super::queries::{
    KnockOuts, devolved_this_turn, has_seen_deck, knock_outs_last_turn, play_turns, stack_before,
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
    /// Every Pokémon in play, and the turn's Ability uses.
    pub(super) lives: Lives,
    pub(super) uses: Vec<(Player, Id)>,
    /// The Pokémon (by their bottom cards) that devolved this turn.
    pub(super) devolved: Vec<Id>,
    /// By player: `has_seen_deck`, and `knock_outs_last_turn`, which nothing in a turn changes.
    pub(super) seen_deck: [bool; 2],
    pub(super) knocked_out: [KnockOuts; 2],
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
        let mut lives = Lives::default();
        let mut uses = Vec::new();
        lives.follow(&self.history, self.turn, &mut uses);
        let settled = Settled {
            len: self.history.len(),
            turn: self.turn,
            turns: in_play()
                .filter_map(|pk| Some((pk.stack.clone(), play_turns(self, pk.stack[0])?)))
                .collect(),
            lives,
            uses,
            devolved: in_play()
                .map(|pk| pk.stack[0])
                .filter(|&id| devolved_this_turn(self, id))
                .collect(),
            seen_deck: [0, 1].map(|p| has_seen_deck(self, p, self.turn)),
            knocked_out: [0, 1].map(|p| knock_outs_last_turn(self, p)),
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
    use crate::card_data::Card;
    use crate::cards::testing::*;
    use crate::engine::{Command, Pause, Session};
    use crate::game::fold;
    use crate::game::queries::{
        KnockedOutHow, abilities_used_this_turn, ability_uses_this_turn, knocked_out_by_attack_damage,
        knocked_out_last_turn, knocked_out_last_turn_that,
    };
    use crate::game::record::Record;
    use crate::game::record::Viewer;
    use crate::game::{ChangeKind, Taken, Zone, check, move_by_hand};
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
        let mut used = abilities_used_this_turn(state);
        used.sort_unstable();
        let of_steps: Vec<Vec<Id>> = (0..state.history.len())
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
                [
                    None,
                    Some(&(|c: &Card| c.is_basic_pokemon()) as &dyn Fn(&Card) -> bool),
                ]
                .map(|fits| {
                    knocked_out_last_turn_that(state, cards(), p, KnockedOutHow::ByAttackDamage, fits)
                }),
            )
        });
        format!(
            "{of_pokemon:?} {used:?} {of_steps:?} {of_players:?} {:?}",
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

    /// What the queries say of every Pokémon in play, and what `Lives` says of it, which follows every
    /// Pokémon through every change.
    fn agrees_with_lives(state: &State, why: &str) {
        let lives = Lives::after(state, state.history.len());
        let used = abilities_used_this_turn(state);
        for pk in state.players.iter().flat_map(|p| p.active.iter().chain(&p.bench)) {
            let id = pk.stack[0];
            let life = lives.of(id).unwrap_or_else(|| panic!("{why}: {id} not followed"));
            assert_eq!(life.stack(), pk.stack, "{why}: the stack of {id}");
            assert_eq!(
                play_turns(state, id),
                Some((life.entered, life.evolved())),
                "{why}: when {id} came into play and evolved"
            );
            assert_eq!(
                devolved_this_turn(state, id),
                life.devolved == Some(state.turn),
                "{why}: whether {id} devolved"
            );
            assert_eq!(
                used.contains(&id),
                life.used == Some(state.turn),
                "{why}: whether {id} used its Ability"
            );
            for index in 0..=state.history.len() {
                let then = Lives::after(state, index);
                assert_eq!(
                    stack_before(state, id, index),
                    then.of(id).map(|l| l.stack()).unwrap_or_default(),
                    "{why}: the stack of {id} before {index}"
                );
            }
        }
    }

    #[test]
    fn real_games_answer_as_following_every_pokemon_does() {
        let cards = cards();
        for name in ["alakazam-mirror", "mlucario-ceruledge"] {
            let record: Record = import_log(cards, name);
            let path = record.path_to(record.main_line_end().unwrap());
            for &n in path.iter().step_by(7) {
                agrees_with_lives(&fold(&record, Some(n)).unwrap(), &format!("{name}, node {n}"));
            }
        }
    }

    /// Moves by hand and plays, mixed at random: after each, every query answers as following every
    /// Pokémon does, and the same settled at every earlier node of the turn as read whole.
    #[test]
    fn after_moves_by_hand_and_plays_in_any_order_every_query_is_right() {
        const ABRA: &str = "MEG-54";
        const KADABRA: &str = "MEG-55";
        const PSYCHIC: &str = "MEE-5";
        let deck = vec![(ABRA.into(), 4), (KADABRA.into(), 4), (PSYCHIC.into(), 52)];
        let hand = [ABRA, ABRA, KADABRA, KADABRA, PSYCHIC, PSYCHIC, PSYCHIC];
        let mut start = your_turn_1(deck, &hand, 1, &[PSYCHIC; 6], PSYCHIC);
        next_turn(&mut start, KADABRA);
        // How many plays of each kind came after a move by hand in the same turn.
        let (mut evolved, mut used, mut devolved, mut settled_from) = (0, 0, 0, 0);
        for seed in 0..60u64 {
            let mut random = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
            let mut pick = |n: usize| {
                random ^= random << 13;
                random ^= random >> 7;
                random ^= random << 17;
                (random % n as u64) as usize
            };
            let mut s: Session<'static> = start.clone();
            let mut states = vec![s.state().clone()];
            let mut log = Vec::new();
            for _ in 0..9 {
                let by_hand = pick(3) > 0;
                if by_hand {
                    let me = &s.state().players[0];
                    let mons: Vec<_> = me.active.iter().chain(&me.bench).collect();
                    let mut from: Vec<Taken> = Vec::new();
                    let printed = |id: &Id| s.state().print_of(*id) != Some(PSYCHIC);
                    let loose = me.hand.iter().chain(&me.discard).chain(&me.deck.top);
                    let on = mons.iter().flat_map(|pk| pk.stack.iter().chain(&pk.attached));
                    from.extend(
                        loose
                            .filter(|id| printed(id))
                            .chain(on)
                            .map(|&card| Taken::Card { card }),
                    );
                    from.extend(mons.iter().map(|pk| Taken::Pokemon { card: pk.stack[0] }));
                    for print in [ABRA, KADABRA] {
                        let print = Some(print.to_string());
                        from.push(Taken::Deck { player: 0, print });
                    }
                    let taken = from[pick(from.len())].clone();
                    let onto = mons[pick(mons.len())].stack[0];
                    let to: Vec<Zone> = Zone::every(onto).collect();
                    // Onto a Pokémon or into play half the time.
                    let to = if pick(2) == 0 {
                        [Zone::Bench, Zone::Stack { on: onto }][pick(2)]
                    } else {
                        to[pick(to.len())]
                    };
                    let end = s.record().nodes.len() - 1;
                    let Ok(record) = move_by_hand(s.record(), Some(end), &taken, to) else {
                        continue;
                    };
                    log.push(format!("{taken:?} to {to:?}"));
                    assert_eq!(check(&record), []);
                    let left = fold(&record, Some(end + 1)).unwrap();
                    // The game goes on only with an Active Pokémon.
                    if left.players[0].active.is_none() {
                        continue;
                    }
                    s = Session::at(cards(), record, Some(end + 1), s.passive(), 1).unwrap();
                } else {
                    let commands = s.legal_commands();
                    let legal: Vec<Command> = commands
                        .into_iter()
                        .filter(|(c, ok)| ok.is_ok() && matches!(c, Command::Evolve { .. }))
                        .map(|(c, _)| c)
                        .collect();
                    let me = &s.state().players[0];
                    let mons: Vec<_> = me.active.iter().chain(&me.bench).cloned().collect();
                    let mon = mons[pick(mons.len())].clone();
                    if !legal.is_empty() && pick(2) == 0 {
                        let play = legal[pick(legal.len())].clone();
                        log.push(format!("{play:?}"));
                        s.submit(play).unwrap();
                        s = Session::at(
                            cards(),
                            s.record().clone(),
                            Some(s.record().nodes.len() - 1),
                            s.passive(),
                            1,
                        )
                        .unwrap();
                        evolved += 1;
                    } else if mon.stack.len() > 1 && pick(2) == 0 {
                        // As a card's effect devolves it: its top card back to the hand.
                        log.push(format!("devolve {:?}", mon.stack));
                        let to = crate::game::Loc {
                            zone: Zone::Hand,
                            player: None,
                        };
                        let card = *mon.stack.last().unwrap();
                        let effect = ActionKind::Trigger {
                            player: 0,
                            card,
                            affected: Vec::new(),
                        };
                        s = with_changes(
                            &with_action(&s, effect),
                            vec![ChangeKind::Move {
                                cards: vec![card],
                                to,
                            }],
                        );
                        devolved += 1;
                    } else {
                        log.push(format!("Ability of {:?}", mon.stack));
                        let pokemon = mon.stack[0];
                        s = with_action(&s, ActionKind::UseAbility { player: 0, pokemon });
                        used += 1;
                    }
                }
                assert!(!matches!(s.pause(), Pause::Stopped(_)), "{log:?}");
                let now = s.state().clone();
                let why = format!("seed {seed}: {}", log.join("; "));
                agrees_with_lives(&now, &why);
                let plain = answers(&now);
                for from in &states {
                    let mut settled = from.clone();
                    settled.settle();
                    let mut later = now.clone();
                    later.past = settled.past;
                    assert_eq!(answers(&later), plain, "{why}, from {}", from.history.len());
                    settled_from += 1;
                }
                states.push(now);
            }
        }
        assert_eq!(start.record().viewpoint, Viewer::All);
        assert!(
            evolved > 20 && used > 20 && devolved > 10 && settled_from > 500,
            "{evolved} {used} {devolved} {settled_from}"
        );
    }
}
