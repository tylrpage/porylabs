//! Whether lower odds are lower only by thinning (tests only; `docs/forward-search.md`,
//! "Checks"). The forward search leaves out the plays whose only gain is a thinner deck, so its
//! odds may be below the exhaustive search's by that and by nothing else. This decides which it
//! is on the engine, for any board, with no list of boards.
//!
//! **A play only thins** when the exhaustive search's line after it, played by the engine without
//! it, still reaches the goal after every draw with which the line reaches it: every later
//! play, pick and draw goes through the same, but for the ones the line can do without, and a
//! pick that can't be the same is any the player could make there. Where
//! the thinner deck ran out in a draw, the other one takes the same cards and more. A play that
//! leaves a card more in the deck for a later draw doesn't only thin. Then nothing later needed a card the play moved, and all it changed is how
//! likely each draw is. The same is asked of a pick that takes more cards than another answer.
//!
//! The odds are then worked out again with those plays left out, wherever a line would make
//! one. Lower odds than that aren't thinning.
//!
//! Why not only what each command **read** (`Session::reads`): every command reads every Pokémon
//! in play (the Knock Out check), so a Pokémon Benched only to thin would count as needed, and a
//! count of the hand reads no card, so a play that makes a "draw until you have 6" draw more
//! would count as thinning. Playing the line without the play answers both.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};

use super::key::Key;
use super::{Opened, Question, Search, SolveError, SpeedUps, answer_sets, open, their_answers};
use crate::engine::{Chance, ChanceKind, Choice, Command, Outcome, Pause, Pick, Session};
use crate::game::record::Contents;
use crate::game::{Id, Print};

/// Sums of chances may differ in the last bits.
const NEAR: f64 = 1e-9;

/// The most steps one line is followed for without a play. Past it the play counts as needed:
/// a wrong "needed" fails a test, a wrong "only thins" would hide a gap.
const STEPS: u32 = 20_000;

/// The exhaustive search's odds of the question's goal, playing no card nobody has read
/// (`odds_with_known_cards`), and the same with every play that only thins left out. `speed_ups` are the exhaustive search's; `TooBig` past `most` positions.
pub fn without_thinning(
    question: &Question,
    speed_ups: SpeedUps,
    most: u64,
) -> Result<(f64, f64), SolveError> {
    without_thinning_or(question, speed_ups, most, &[])
}

/// The same with these cards' texts left out too (an Item or a Supporter not played, an Ability or a
/// Stadium not used): those the forward search named as not supported, which the engine runs as
/// their card files say.
pub fn without_thinning_or(
    question: &Question,
    speed_ups: SpeedUps,
    most: u64,
    texts: &[Print],
) -> Result<(f64, f64), SolveError> {
    let opened = open(
        question.cards,
        question.record,
        question.node,
        question.goal,
        question.horizon,
        question.going,
        speed_ups,
        most,
    )?;
    let (search, s) = match opened {
        Opened::AlreadyTrue => return Ok((1.0, 1.0)),
        Opened::Search(search, s) => (search.within_what_is_read(&s, texts.to_vec()), s),
    };
    let of = Unthinned {
        search,
        table: RefCell::default(),
        steps: Cell::new(0),
    };
    Ok((of.exhaustive(&s)?, of.value(&s)?))
}

struct Unthinned<'a> {
    search: Search<'a>,
    /// The odds without thinning from each position of the player's commands.
    table: RefCell<HashMap<Key, f64>>,
    /// Steps left of the line being followed.
    steps: Cell<u32>,
}

/// The cards of the line that aren't in the position before the play, by the same card in the
/// line played without it.
type Same = HashMap<Id, Id>;

/// Two positions of one line: as the line has it, and without the play.
struct Pair<'a> {
    with: Session<'a>,
    without: Session<'a>,
    same: Same,
}

impl<'a> Unthinned<'a> {
    fn exhaustive(&self, s: &Session<'a>) -> Result<f64, SolveError> {
        self.search.value(s, &[])
    }

    fn mine(&self, s: &Session) -> bool {
        matches!(s.pause(), Pause::Commands(p) if *p == self.search.player)
    }

    /// The odds with no play that only thins.
    fn value(&self, s: &Session<'a>) -> Result<f64, SolveError> {
        if self.search.left_out(s) {
            return Ok(0.0);
        }
        if s.state().turn > self.search.last_turn {
            return Ok(self.search.checked(s));
        }
        match s.pause() {
            Pause::Commands(p) if *p == self.search.player => self.commands(s),
            Pause::Commands(_) => Ok(self.search.checked(s)),
            Pause::Ended => Ok(0.0),
            Pause::Stopped(e) => Err(SolveError::Engine(e.clone())),
            Pause::Choice(choice) if choice.player == self.search.player => self.picks(s, choice, None),
            Pause::Choice(choice) => {
                let mut sum = 0.0;
                for (picks, p) in their_answers(choice)? {
                    sum += p * self.value(&answered(s, &picks))?;
                }
                Ok(sum)
            }
            Pause::Chance(chance) => {
                let mut sum = 0.0;
                for (outcome, p) in self.search.chance_outcomes(s, chance)? {
                    sum += p * self.value(&called(s, outcome))?;
                }
                Ok(sum)
            }
        }
    }

    fn commands(&self, s: &Session<'a>) -> Result<f64, SolveError> {
        let mut best = self.search.checked(s);
        if best >= 1.0 || self.search.took_a_prize(s) {
            return Ok(best);
        }
        let key = self.search.keys.position(s, self.search.player);
        if let Some(odds) = key.as_ref().and_then(|k| self.table.borrow().get(k).copied()) {
            return Ok(odds);
        }
        let state = s.state();
        let table = self.search.keys.table(s);
        let mut tried = HashSet::new();
        let mut plays = Vec::new();
        for (command, legal) in s.legal_commands() {
            // They end the turn: where the goal is checked.
            let ends = matches!(command, Command::Attack { .. } | Command::EndTurn);
            if legal.is_err() || ends || self.search.leaves_out(s, &command) {
                continue;
            }
            if tried.insert(self.search.keys.command(state, &table, &command)) {
                let mut next = s.clone();
                next.submit(command).expect("a legal command runs");
                plays.push((self.exhaustive(&next)?, next));
            }
        }
        plays.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (most, next) in plays {
            // Left out plays never do better.
            if most <= best + NEAR {
                break;
            }
            best = best.max(self.play(&next, s)?);
        }
        if let Some(key) = key {
            self.table.borrow_mut().insert(key, best);
        }
        Ok(best)
    }

    /// The odds partway through a play made from `before`: 0 where the picks so far make it one
    /// that only thins.
    fn play(&self, s: &Session<'a>, before: &Session<'a>) -> Result<f64, SolveError> {
        if let Pause::Choice(choice) = s.pause()
            && choice.player == self.search.player
        {
            return self.picks(s, choice, Some(before));
        }
        match self.only_thins(s, before)? {
            true => Ok(0.0),
            false => self.value(s),
        }
    }

    /// The best answer that doesn't only thin: neither the play it belongs to, made from
    /// `before`, nor what it takes beside another answer's cards.
    fn picks(
        &self,
        s: &Session<'a>,
        choice: &Choice,
        before: Option<&Session<'a>>,
    ) -> Result<f64, SolveError> {
        let mut answers = Vec::new();
        for picks in answers_of(choice) {
            let next = answered(s, &picks);
            answers.push((self.exhaustive(&next)?, picks, next));
        }
        answers.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut best = 0.0f64;
        for (most, picks, next) in &answers {
            if *most <= best + NEAR {
                break;
            }
            let mut thins = false;
            for (_, fewer, without) in &answers {
                if fewer.len() < picks.len() && within(fewer, picks) && self.only_thins(next, without)? {
                    thins = true;
                    break;
                }
            }
            if !thins {
                best = best.max(match before {
                    Some(before) => self.play(next, before)?,
                    None => self.value(next)?,
                });
            }
        }
        Ok(best)
    }

    /// Whether the line from `with` reaches the goal from `without` too, wherever it does.
    fn only_thins(&self, with: &Session<'a>, without: &Session<'a>) -> Result<bool, SolveError> {
        self.steps.set(STEPS);
        // A card on the table in both is the same card. One number may also be two cards that
        // came from the deck since: those are paired by print.
        let print = |s: &Session, id: Id| s.state().print_of(id).map(String::from);
        let all = |s: &Session| -> Vec<Id> { s.state().cards.keys().copied().collect() };
        let both = |id: &Id| {
            let there = without.state().cards.contains_key(id);
            there && print(with, *id) == print(without, *id)
        };
        let (kept, rest): (Vec<Id>, Vec<Id>) = all(with).into_iter().partition(both);
        let mut others = all(without);
        others.retain(|id| !kept.contains(id));
        let mut same: Same = kept.into_iter().map(|id| (id, id)).collect();
        for id in rest {
            if let Some(at) = others.iter().position(|o| print(without, *o) == print(with, id)) {
                same.insert(id, others.remove(at));
            }
        }
        self.follows(Pair {
            with: with.clone(),
            without: without.clone(),
            same,
        })
    }

    fn follows(&self, pair: Pair<'a>) -> Result<bool, SolveError> {
        let left = self.steps.get();
        if left == 0 {
            return Ok(false);
        }
        self.steps.set(left - 1);
        if self.exhaustive(&pair.with)? <= NEAR {
            return Ok(true);
        }
        let Pair { with, without, same } = &pair;
        if self.search.left_out(without) {
            return Ok(false);
        }
        // The other one ended there, with the goal checked.
        if self.mine(without) && self.search.took_a_prize(without) {
            return Ok(self.search.holds(without));
        }
        // The line is in a play that the other one leaves out.
        let alone = self.mine(without) && !self.mine(with);
        // A choice only the other one has: a search that finds something there and nothing here.
        if self.asked(without).is_some() && self.asked(with).is_none() {
            return self.answers_itself(&pair, with);
        }
        match with.pause() {
            Pause::Commands(p) if *p == self.search.player => {
                if !self.mine(without) {
                    return Ok(false);
                }
                if self.search.holds(with) {
                    return Ok(self.search.holds(without));
                }
                let (_, chosen) = self.search.best_command(with, &[], None)?;
                let Some(chosen) = chosen else {
                    return Ok(false);
                };
                let next = chosen.next;
                if let Some(command) = mapped(&chosen.command, same) {
                    let mut other = without.clone();
                    if other.submit(command).is_ok() && self.follows(pair.stepped(next.clone(), other))? {
                        return Ok(true);
                    }
                }
                self.follows(pair.stepped(next, without.clone()))
            }
            // The turn ended on the way: the goal was checked.
            Pause::Commands(_) | Pause::Ended => {
                Ok(self.search.holds(without) && without.state().turn == with.state().turn)
            }
            Pause::Stopped(e) => Err(SolveError::Engine(e.clone())),
            Pause::Choice(choice) if choice.player == self.search.player => {
                let (_, chosen) = self.search.best_picks(with, choice)?;
                let Some((picks, next)) = chosen else {
                    return Ok(false);
                };
                if alone {
                    return self.follows(pair.stepped(next, without.clone()));
                }
                if self.asked(without).is_none_or(|other| other.kind != choice.kind) {
                    return Ok(false);
                }
                let mut then = without.clone();
                match picked(&picks, same).map(|picks| then.answer(&picks)) {
                    Some(Ok(())) => self.follows(pair.stepped(next, then)),
                    // Not the same cards: a hand discarded whole is another hand there.
                    _ => self.answers_itself(&pair, &next),
                }
            }
            Pause::Choice(choice) => {
                for (picks, _) in their_answers(choice)? {
                    let mut other = without.clone();
                    let same_answer = alone
                        || matches!(without.pause(), Pause::Choice(o) if o.kind == choice.kind)
                            && picked(&picks, same).is_some_and(|picks| other.answer(&picks).is_ok());
                    if !same_answer || !self.follows(pair.stepped(answered(with, &picks), other))? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            Pause::Chance(chance) => {
                for (outcome, _) in self.search.chance_outcomes(with, chance)? {
                    let next = called(with, outcome.clone());
                    if self.exhaustive(&next)? <= NEAR {
                        continue;
                    }
                    if alone {
                        if !self.follows(pair.stepped(next, without.clone()))? {
                            return Ok(false);
                        }
                        continue;
                    }
                    let draws = self.with_these(chance, &outcome, without)?;
                    if draws.is_empty() {
                        return Ok(false);
                    }
                    for draw in draws {
                        let other = called(without, draw);
                        if !self.follows(pair.stepped(next.clone(), other))? {
                            return Ok(false);
                        }
                    }
                }
                Ok(true)
            }
        }
    }

    /// The choice of the player's that the position waits on.
    fn asked<'s>(&self, s: &'s Session<'a>) -> Option<&'s Choice> {
        match s.pause() {
            Pause::Choice(choice) if choice.player == self.search.player => Some(choice),
            _ => None,
        }
    }

    /// Whether the line, now at `with`, is followed from some answer of its own to the choice the
    /// one without the play waits on: it is the player's line too.
    fn answers_itself(&self, pair: &Pair<'a>, with: &Session<'a>) -> Result<bool, SolveError> {
        let choice = self.asked(&pair.without).expect("it waits on one");
        for picks in answers_of(choice) {
            let then = answered(&pair.without, &picks);
            if self.follows(pair.stepped(with.clone(), then))? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// The outcomes of the chance `without` waits on that have what this one of `chance` has: the
    /// same one, or, where the deck without the play has more cards left for the draw, each draw
    /// of those cards and more. None: another kind of chance, or one that can't give them, or a deck with
    /// a card more than without the play.
    fn with_these(
        &self,
        chance: &Chance,
        outcome: &Outcome,
        without: &Session<'a>,
    ) -> Result<Vec<Outcome>, SolveError> {
        let Pause::Chance(other) = without.pause() else {
            return Ok(Vec::new());
        };
        // A card the play put into the deck: this draw may be of it, and is likelier for it.
        let count = |pool: &Contents, print: &str| {
            pool.iter()
                .filter(|(p, _)| p == print)
                .map(|(_, n)| n)
                .sum::<u32>()
        };
        if chance
            .pool
            .iter()
            .any(|(print, n)| *n > count(&other.pool, print))
        {
            return Ok(Vec::new());
        }
        if other.kind == chance.kind {
            let possible = other.probability(outcome) > 0.0;
            return Ok(possible.then(|| outcome.clone()).into_iter().collect());
        }
        match (&chance.kind, &other.kind, outcome) {
            (
                ChanceKind::Cards { player, count },
                ChanceKind::Cards {
                    player: whose,
                    count: more,
                },
                Outcome::Cards(cards),
            ) if player == whose && more > count => {
                let all = self.search.chance_outcomes(without, other)?;
                let has = |(draw, _): &(Outcome, f64)| matches!(draw, Outcome::Cards(d) if within(cards, d));
                Ok(all.into_iter().filter(has).map(|(draw, _)| draw).collect())
            }
            _ => Ok(Vec::new()),
        }
    }
}

impl<'a> Pair<'a> {
    /// The pair a step later. A card that came from the deck by it is the same card in both
    /// when it is of one print: the engine deals both in the same order.
    fn stepped(&self, with: Session<'a>, without: Session<'a>) -> Pair<'a> {
        let came = |before: &Session, after: &Session| -> Vec<Id> {
            let new = |id: &&Id| !before.state().cards.contains_key(id);
            after.state().cards.keys().filter(new).copied().collect()
        };
        let mut same = self.same.clone();
        let mut others = came(&self.without, &without);
        for id in came(&self.with, &with) {
            let print = with.state().print_of(id);
            let at = others
                .iter()
                .position(|other| without.state().print_of(*other) == print);
            match at {
                Some(at) => same.insert(id, others.remove(at)),
                None => same.remove(&id),
            };
        }
        Pair { with, without, same }
    }
}

fn answered<'a>(s: &Session<'a>, picks: &[Pick]) -> Session<'a> {
    let mut next = s.clone();
    next.answer(picks).expect("an allowed answer");
    next
}

fn called<'a>(s: &Session<'a>, outcome: Outcome) -> Session<'a> {
    let mut next = s.clone();
    next.call(outcome).expect("a possible outcome");
    next
}

fn answers_of(choice: &Choice) -> Vec<Vec<Pick>> {
    match choice.only_answer() {
        Some(one) => vec![one],
        None => answer_sets(choice),
    }
}

/// Whether each of `fewer` is one of `more`, each as often.
fn within<T: PartialEq>(fewer: &[T], more: &[T]) -> bool {
    let times = |of: &[T], pick: &T| of.iter().filter(|p| *p == pick).count();
    fewer.iter().all(|pick| times(fewer, pick) <= times(more, pick))
}

fn picked(picks: &[Pick], same: &Same) -> Option<Vec<Pick>> {
    let one = |pick: &Pick| match pick {
        Pick::Card(id) => same.get(id).map(|id| Pick::Card(*id)),
        other => Some(other.clone()),
    };
    picks.iter().map(one).collect()
}

fn mapped(command: &Command, same: &Same) -> Option<Command> {
    let of = |id: &Id| same.get(id).copied();
    Some(match command {
        Command::PlaceStart { active, bench } => Command::PlaceStart {
            active: match active {
                Some(id) => Some(of(id)?),
                None => None,
            },
            bench: bench.iter().map(of).collect::<Option<_>>()?,
        },
        Command::PlayBasic { card } => Command::PlayBasic { card: of(card)? },
        Command::AttachEnergy { card, onto } => Command::AttachEnergy {
            card: of(card)?,
            onto: of(onto)?,
        },
        Command::PlayCard { card } => Command::PlayCard { card: of(card)? },
        Command::Evolve { card, onto } => Command::Evolve {
            card: of(card)?,
            onto: of(onto)?,
        },
        Command::Retreat { to } => Command::Retreat { to: of(to)? },
        Command::UseAbility { pokemon } => Command::UseAbility {
            pokemon: of(pokemon)?,
        },
        Command::UseStadium => Command::UseStadium,
        Command::Attack { attack } => Command::Attack { attack: *attack },
        Command::EndTurn => Command::EndTurn,
    })
}
