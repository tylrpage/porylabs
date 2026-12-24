//! Whether lower odds are lower only by thinning (tests only; `docs/forward-search.md`,
//! "Checks"). The forward search leaves out the plays whose only gain is a thinner deck, so its
//! odds may be below the exhaustive search's by that and by nothing else. This decides which it
//! is on the engine, for any board, with no list of boards.
//!
//! **A play only thins** when one line without it is as likely to reach the goal, were its deck as thin.
//! That line:
//! - makes only plays that the line after the play makes too (`Plays`), none more often, so that two ways to
//!   the same card aren't each called needless because of the other;
//! - goes by what its player sees: it is played once for all the outcomes of the play (`World`), and which
//!   one it is shows only in how likely each draw is. So a play that shows the player something
//!   they then choose by, as a first search shows which cards are prizes, does more than thin;
//! - draws from a deck that has lost the cards the play took out (`thinner`), and that is all it has of the play.
//!   Where the play left the other cards of the deck counts for the play.
//!
//! The same is asked of a pick that takes more cards than another answer, and of one beside an answer that
//! leaves as many cards out of the deck.
//!
//! The odds are then worked out again with those plays left out, wherever a line would make
//! one. Lower odds than that aren't thinning.
//!
//! Why the line's odds and not its cards: a look that takes an Energy out and puts the others on the bottom has
//! the next draw see other cards, though a smaller deck may be its whole gain (Hassel after Mega Rayquaza ex).

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

use super::key::{Key, own_deck};
use super::line_path::LinePath;
use super::{Opened, Question, Search, SolveError, SpeedUps, answer_sets, open, their_answers};
use crate::engine::{Chance, ChanceKind, Choice, Command, Outcome, Pause, Pick, Session, UnknownDeck};
use crate::game::record::Contents;
use crate::game::{Id, Print};

/// Sums of chances may differ in the last bits.
const NEAR: f64 = 1e-9;

/// The most steps the line without a play is searched for. Past it the play counts as needed:
/// a wrong "needed" fails a test, a wrong "only thins" would hide a gap.
const STEPS: u32 = 20_000;

/// The exhaustive search's odds of the question's goal, playing no card nobody has read
/// (`odds_with_known_cards`), and the same with every play that only thins left out. `speed_ups` are the
/// exhaustive search's; `TooBig` past `most` positions.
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
        path: LinePath::default(),
        steps: Cell::new(0),
        allowed: Cell::new(0),
    };
    Ok((of.exhaustive(&s)?, of.value(&s)?.odds))
}

/// The plays of a line, each the most often any one way through it makes it.
type Plays = BTreeMap<Play, u32>;

/// A play by what it is, whichever copy of a card makes it: its kind, the card, and for one onto a Pokémon the
/// Basic that is under it.
type Play = (u8, Option<Print>, Option<Print>);

/// How many of each card.
type Count = BTreeMap<Print, u32>;

/// The odds of a position with no play that only thins, and the plays of the line that has them.
#[derive(Clone)]
struct Worth {
    odds: f64,
    plays: Rc<Plays>,
}

impl Worth {
    fn of(odds: f64) -> Worth {
        Worth {
            odds,
            plays: Rc::default(),
        }
    }
}

/// Where a play leads, as far as the player's next command, picking the best answers on the way.
struct Outcomes<'a> {
    odds: f64,
    plays: Plays,
    ends: Vec<End<'a>>,
}

struct End<'a> {
    chance: f64,
    session: Session<'a>,
    /// The prizes, where the play showed them.
    prizes: Option<Count>,
}

/// What the player of the line without the play can't tell: which outcome of the play it is.
#[derive(Clone)]
struct World {
    chance: f64,
    /// The unknown prizes. `None`: not worked out, as likely as the engine says.
    prizes: Option<Count>,
    /// The cards the play took out of the deck: for the draws before the hand goes into the deck, and
    /// after, when only those neither in the hand nor in the deck are out of it.
    out: [Rc<Count>; 2],
}

/// The outcomes of a chance step, each with the worlds it may come in.
type Thinner = Vec<(Outcome, Vec<World>)>;

struct Unthinned<'a> {
    search: Search<'a>,
    /// The odds without thinning from each position of the player's commands.
    table: RefCell<HashMap<Key, Worth>>,
    path: LinePath,
    /// Steps left of the line without the play.
    steps: Cell<u32>,
    /// How many plays that line may make in all.
    allowed: Cell<u32>,
}

impl<'a> Unthinned<'a> {
    fn exhaustive(&self, s: &Session<'a>) -> Result<f64, SolveError> {
        self.search.value(s, &[])
    }

    fn asks_me(&self, s: &Session) -> bool {
        matches!(s.pause(), Pause::Choice(choice) if choice.player == self.search.player)
    }

    /// The odds with no play that only thins.
    fn value(&self, s: &Session<'a>) -> Result<Worth, SolveError> {
        if self.search.left_out(s) {
            return Ok(Worth::of(0.0));
        }
        if s.state().turn > self.search.last_turn {
            return Ok(Worth::of(self.search.checked(s)));
        }
        match s.pause() {
            Pause::Commands(p) if *p == self.search.player => self.commands(s),
            Pause::Commands(_) => Ok(Worth::of(self.search.checked(s))),
            Pause::Ended => Ok(Worth::of(0.0)),
            Pause::Stopped(e) => Err(SolveError::Engine(e.clone())),
            _ => {
                let all = self.outcomes(s, None)?;
                Ok(Worth {
                    odds: all.odds,
                    plays: Rc::new(all.plays),
                })
            }
        }
    }

    fn commands(&self, s: &Session<'a>) -> Result<Worth, SolveError> {
        let mut best = Worth::of(self.search.checked(s));
        if best.odds >= 1.0 || self.search.took_a_prize(s) {
            return Ok(best);
        }
        let key = self.search.keys.position(s, self.search.player);
        if let Some(worth) = key.as_ref().and_then(|k| self.table.borrow().get(k).cloned()) {
            return Ok(worth);
        }
        if self.path.comes_back(key.as_ref()) {
            return Ok(Worth::of(0.0));
        }
        let entered = self.path.enter(key.as_ref());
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
                next.submit(command.clone()).expect("a legal command runs");
                plays.push((self.exhaustive(&next)?, command, next));
            }
        }
        plays.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (most, command, next) in plays {
            // Left out plays never do better.
            if most <= best.odds + NEAR {
                break;
            }
            // Then the answers that alone aren't worth less than the deck they thin: the best answers may
            // only thin where others do more.
            for than in [None, Some(s)] {
                let all = self.outcomes(&next, than)?;
                if all.odds <= best.odds + NEAR {
                    break;
                }
                if !self.only_thins(&all, s)? {
                    let mut plays = all.plays;
                    *plays.entry(play(s, &command)).or_default() += 1;
                    best = Worth {
                        odds: all.odds,
                        plays: Rc::new(plays),
                    };
                    break;
                }
            }
        }
        self.path.leave(key.as_ref(), &entered);
        if let Some(key) = key
            && self.path.may_store()
        {
            self.table.borrow_mut().insert(key, best.clone());
        }
        self.path.resume(entered);
        Ok(best)
    }

    /// The rest of a play, with the best answers. `than`: the position before the play, for answers that do
    /// more than thin where there are any.
    fn outcomes(&self, s: &Session<'a>, than: Option<&Session<'a>>) -> Result<Outcomes<'a>, SolveError> {
        let mut all = Outcomes {
            odds: 0.0,
            plays: Plays::new(),
            ends: Vec::new(),
        };
        let branches = match s.pause() {
            _ if self.search.left_out(s) || s.state().turn > self.search.last_turn => Vec::new(),
            Pause::Choice(choice) if choice.player == self.search.player => {
                return self.best_answer(s, choice, than);
            }
            Pause::Choice(choice) => their_answers(choice)?
                .into_iter()
                .map(|(picks, p)| (answered(s, &picks), p, None))
                .collect(),
            Pause::Chance(chance) => {
                let shown = |outcome: &Outcome| match (&chance.kind, outcome) {
                    (ChanceKind::Prizes { player, .. }, Outcome::Cards(cards))
                        if *player == self.search.player =>
                    {
                        Some(count(cards.iter().cloned()))
                    }
                    _ => None,
                };
                let outcomes = self.search.chance_outcomes(s, chance)?.into_iter();
                outcomes
                    .map(|(outcome, p)| {
                        let prizes = shown(&outcome);
                        (called(s, outcome), p, prizes)
                    })
                    .collect()
            }
            _ => Vec::new(),
        };
        if branches.is_empty() {
            let worth = self.value(s)?;
            all.odds = worth.odds;
            all.plays = (*worth.plays).clone();
            all.ends.push(End {
                chance: 1.0,
                session: s.clone(),
                prizes: None,
            });
            return Ok(all);
        }
        for (next, p, prizes) in branches {
            let by_chance = matches!(s.pause(), Pause::Chance(_));
            let then = match by_chance {
                true => self.path.by_chance(|| self.outcomes(&next, than))?,
                false => self.outcomes(&next, than)?,
            };
            all.odds += p * then.odds;
            for (play, n) in then.plays {
                let most = all.plays.entry(play).or_default();
                *most = n.max(*most);
            }
            all.ends.extend(then.ends.into_iter().map(|end| End {
                chance: p * end.chance,
                prizes: end.prizes.or_else(|| prizes.clone()),
                ..end
            }));
        }
        Ok(all)
    }

    /// The best answer, but for those that take a card more than another only to thin.
    fn best_answer(
        &self,
        s: &Session<'a>,
        choice: &Choice,
        than: Option<&Session<'a>>,
    ) -> Result<Outcomes<'a>, SolveError> {
        let mut answers = Vec::new();
        for picks in answers_of(choice) {
            let next = answered(s, &picks);
            answers.push((self.exhaustive(&next)?, picks, next));
        }
        answers.sort_by(|a, b| b.0.total_cmp(&a.0));
        // The best, and the best that does more than thin.
        let mut best: [Option<Outcomes>; 2] = [None, None];
        for (most, picks, next) in &answers {
            let better =
                |than: &Option<Outcomes>, odds: f64| than.as_ref().is_none_or(|b| odds > b.odds + NEAR);
            let wanted = &best[than.is_some() as usize];
            if !better(wanted, *most) {
                break;
            }
            let all = self.outcomes(next, than)?;
            if !better(wanted, all.odds) {
                continue;
            }
            let mut thins = false;
            for (_, fewer, without) in &answers {
                if fewer.len() < picks.len() && within(fewer, picks) && self.only_thins(&all, without)? {
                    thins = true;
                    break;
                }
            }
            // Nor for another answer after which the same plays do as well, itself worth less only for the plays
            // that thin: this one's own way made one of them look needed.
            for (other, _, without) in &answers {
                if thins || *other < all.odds - NEAR {
                    break;
                }
                thins = !std::ptr::eq(without, next)
                    && self.takes_no_more(&all, without)
                    && self.outcomes(without, None)?.odds < all.odds - NEAR
                    && self.only_thins(&all, without)?;
            }
            if thins {
                continue;
            }
            if let Some(before) = than
                && !self.only_thins(&all, before)?
            {
                best[1] = Some(all);
            } else if better(&best[0], all.odds) {
                best[0] = Some(all);
            }
        }
        let [any, more] = best;
        // No answer is left where each only thins beside a smaller one that gets nowhere either.
        Ok(more.or(any).unwrap_or(Outcomes {
            odds: 0.0,
            plays: Plays::new(),
            ends: vec![End {
                chance: 1.0,
                session: s.clone(),
                prizes: None,
            }],
        }))
    }

    /// Whether no card is out of the deck after `with` that isn't out of it in `without`.
    fn takes_no_more(&self, with: &Outcomes<'a>, without: &Session<'a>) -> bool {
        let before = self.outside(without);
        with.ends.iter().all(|end| {
            let after = self.outside(&end.session);
            [0, 1].iter().all(|i| more(&after[*i], &before[*i]).is_empty())
        })
    }

    /// Whether one line from `without`, making only plays of the line after `with`, does as well with as thin
    /// a deck.
    fn only_thins(&self, with: &Outcomes<'a>, without: &Session<'a>) -> Result<bool, SolveError> {
        let hand = &without.state().players[self.search.player as usize].hand;
        let before = self.outside(without);
        let mut worlds: Vec<World> = Vec::new();
        for end in &with.ends {
            let after = self.outside(&end.session);
            let out = [0, 1].map(|i| Rc::new(more(&after[i], &before[i])));
            // What the play took out of the deck says which cards are prizes, though it showed none.
            let prizes = match &end.prizes {
                None if !out[0].is_empty() => match self.prizes_after(&end.session) {
                    Some(prizes) => prizes,
                    None => return Ok(false),
                },
                shown => vec![(shown.clone(), 1.0)],
            };
            for (prizes, p) in prizes {
                let chance = end.chance * p;
                match worlds.iter_mut().find(|w| w.prizes == prizes && w.out == out) {
                    Some(world) => world.chance += chance,
                    None => worlds.push(World {
                        chance,
                        prizes,
                        out: out.clone(),
                    }),
                }
            }
        }
        self.steps.set(STEPS);
        self.allowed.set(with.plays.values().sum());
        let odds = self.as_thin(without, worlds, &with.plays, hand)?;
        Ok(odds.is_some_and(|odds| odds >= with.odds - NEAR))
    }

    /// The prizes the player may have for what they know there, each with its chance, where they don't know them.
    /// `None`: more than the steps of a line.
    #[allow(clippy::type_complexity)]
    fn prizes_after(&self, s: &Session) -> Option<Vec<(Option<Count>, f64)>> {
        let Some(Some((own, weights))) = own_deck(s, self.search.player) else {
            return Some(vec![(None, 1.0)]);
        };
        if own.split_prizes == 0 {
            return Some(vec![(None, 1.0)]);
        }
        let mut pool = own.known_in_deck;
        for (print, n) in own.not_seen_yet {
            match pool.iter_mut().find(|(p, _)| *p == print) {
                Some(entry) => entry.1 += n,
                None => pool.push((print, n)),
            }
        }
        let prizes = own.split_prizes;
        let unknown = Some(UnknownDeck { prizes, weights });
        self.splits(s, pool, unknown, prizes)
            .map(|all| all.into_iter().map(|(prizes, p)| (Some(prizes), p)).collect())
    }

    /// Every set of this many prizes the pool may have, each with its chance. `None`: more than the steps of
    /// a line.
    fn splits(
        &self,
        s: &Session,
        pool: Contents,
        unknown: Option<UnknownDeck>,
        prizes: u32,
    ) -> Option<Vec<(Count, f64)>> {
        let player = self.search.player;
        let chance = Chance {
            kind: ChanceKind::Prizes {
                player,
                count: prizes,
            },
            pool,
            unknown,
        };
        if self.search.outcome_count(s, &chance) > f64::from(STEPS) {
            return None;
        }
        let of = |(outcome, p)| match outcome {
            Outcome::Cards(cards) => (count(cards.into_iter()), p),
            Outcome::Coin(_) => unreachable!("prizes are cards"),
        };
        Some(chance.outcomes().into_iter().map(of).collect())
    }

    /// The player's cards out of their deck and prizes (one being looked at is still of the deck); and those
    /// that aren't in their hand either.
    fn outside(&self, s: &Session) -> [Count; 2] {
        let state = s.state();
        let me = &state.players[self.search.player as usize];
        let hidden = |id: &Id| {
            let there = [&me.deck.top, &me.deck.bottom, &me.prizes];
            there.iter().any(|ids| ids.contains(id)) || s.looked_at().contains(id)
        };
        let mine = |id: &&Id| state.cards[*id].owner == self.search.player && !hidden(id);
        let known = |ids: Vec<&Id>| {
            count(
                ids.into_iter()
                    .filter_map(|id| state.print_of(*id).map(Print::from)),
            )
        };
        let all: Vec<&Id> = state.cards.keys().filter(mine).collect();
        let not_in_hand = all.iter().copied().filter(|id| !me.hand.contains(id)).collect();
        [known(all), known(not_in_hand)]
    }

    /// The chance of the worlds in which the best line of these plays reaches the goal, from a position the
    /// player can't tell them apart in. `None` past the most steps.
    fn as_thin(
        &self,
        s: &Session<'a>,
        worlds: Vec<World>,
        plays: &Plays,
        hand: &[Id],
    ) -> Result<Option<f64>, SolveError> {
        let left = self.steps.get();
        if left == 0 {
            return Ok(None);
        }
        self.steps.set(left - 1);
        let all: f64 = worlds.iter().map(|w| w.chance).sum();
        let checked = || Ok(Some(all * self.search.checked(s)));
        if self.search.left_out(s) {
            return Ok(Some(0.0));
        }
        if s.state().turn > self.search.last_turn {
            return checked();
        }
        let mut best = 0.0f64;
        match s.pause() {
            Pause::Commands(p) if *p != self.search.player || self.search.took_a_prize(s) => checked(),
            Pause::Commands(_) => {
                best = all * self.search.checked(s);
                let mut tried = HashSet::new();
                let table = self.search.keys.table(s);
                for (command, legal) in s.legal_commands() {
                    if best >= all - NEAR {
                        break;
                    }
                    let name = play(s, &command);
                    if legal.is_err()
                        || plays.get(&name).is_none_or(|n| *n == 0)
                        || self.search.leaves_out(s, &command)
                        || !tried.insert(self.search.keys.command(s.state(), &table, &command))
                    {
                        continue;
                    }
                    let mut next = s.clone();
                    next.submit(command).expect("a legal command runs");
                    let mut fewer = plays.clone();
                    *fewer.get_mut(&name).expect("it is one of them") -= 1;
                    let Some(odds) = self.as_thin(&next, worlds.clone(), &fewer, hand)? else {
                        return Ok(None);
                    };
                    best = best.max(odds);
                }
                Ok(Some(best))
            }
            Pause::Ended => Ok(Some(0.0)),
            Pause::Stopped(e) => Err(SolveError::Engine(e.clone())),
            Pause::Choice(choice) if self.asks_me(s) => {
                for picks in answers_of(choice) {
                    if best >= all - NEAR {
                        break;
                    }
                    let next = answered(s, &picks);
                    let Some(odds) = self.as_thin(&next, worlds.clone(), plays, hand)? else {
                        return Ok(None);
                    };
                    best = best.max(odds);
                }
                Ok(Some(best))
            }
            Pause::Choice(choice) => {
                let mut sum = 0.0;
                for (picks, p) in their_answers(choice)? {
                    let next = answered(s, &picks);
                    let Some(odds) = self.as_thin(&next, worlds.clone(), plays, hand)? else {
                        return Ok(None);
                    };
                    sum += p * odds;
                }
                Ok(Some(sum))
            }
            Pause::Chance(chance) => {
                let Some(outcomes) = self.thinner(s, chance, worlds, hand, plays)? else {
                    return Ok(None);
                };
                let mut sum = 0.0;
                for (outcome, worlds) in outcomes {
                    let Some(odds) = self.as_thin(&called(s, outcome), worlds, plays, hand)? else {
                        return Ok(None);
                    };
                    sum += odds;
                }
                Ok(Some(sum))
            }
        }
    }

    /// The outcomes of a chance step, each with how likely each world then is. A draw of the player's never takes
    /// a card the play took out of that world's deck, unless too few are left without them. `None`: more
    /// outcomes than steps left.
    fn thinner(
        &self,
        s: &Session<'a>,
        chance: &Chance,
        worlds: Vec<World>,
        hand: &[Id],
        plays: &Plays,
    ) -> Result<Option<Thinner>, SolveError> {
        let mine = matches!(chance.kind, ChanceKind::Cards { player, .. } | ChanceKind::Prizes { player, .. }
            if player == self.search.player);
        let mut out = Thinner::new();
        // The same cards, in whatever order, are the same outcome to the player.
        let mut at: HashMap<Option<Count>, usize> = HashMap::new();
        let mut add = |outcome: Outcome, world: World| {
            let cards = match &outcome {
                Outcome::Cards(cards) if mine => Some(count(cards.iter().cloned())),
                _ => None,
            };
            let same = cards.is_some().then(|| at.get(&cards).copied()).flatten();
            match same {
                Some(i) => out[i].1.push(world),
                None => {
                    at.insert(cards, out.len());
                    out.push((outcome, vec![world]));
                }
            }
        };
        if !mine {
            for (outcome, p) in self.search.chance_outcomes(s, chance)? {
                let then = worlds.iter().map(|w| w.times(p)).collect();
                out.push((outcome, then));
            }
            return Ok(Some(out));
        }
        // Whether the hand the line started with went into the deck: then a card of it is no longer a card of its
        // own there. A hand whose every card was played may have gone in too, with none to tell by: what is out either
        // way is all that is sure.
        let me = &s.state().players[self.search.player as usize];
        let in_deck = |id: &Id| {
            !s.state().cards.contains_key(id) || me.deck.top.contains(id) || me.deck.bottom.contains(id)
        };
        let went_in = hand.iter().any(in_deck);
        let made = self.allowed.get() - plays.values().sum::<u32>();
        let maybe = !went_in && me.hand.is_empty() && hand.len() <= made as usize;
        let out_of = |world: &World| match (went_in, maybe) {
            (true, _) => (*world.out[1]).clone(),
            (_, false) => (*world.out[0]).clone(),
            (_, true) => fewest(&world.out[0], &world.out[1]),
        };
        let all_prizes = matches!(chance.kind, ChanceKind::Prizes { .. });
        for world in worlds {
            let gone = out_of(&world);
            let any = |c: &Chance| c.pool.iter().any(|(p, _)| gone.contains_key(p));
            // As the engine says: which cards are prizes says nothing that it doesn't.
            if world.prizes.is_none() && (all_prizes || !any(chance)) {
                for (outcome, p) in self.search.chance_outcomes(s, chance)? {
                    let prizes = match &outcome {
                        Outcome::Cards(cards) if all_prizes => Some(count(cards.iter().cloned())),
                        _ => None,
                    };
                    add(
                        outcome,
                        World {
                            prizes,
                            ..world.times(p)
                        },
                    );
                }
                continue;
            }
            let split = match (&world.prizes, &chance.unknown) {
                (None, Some(unknown)) => {
                    let all = self.splits(s, chance.pool.clone(), Some(unknown.clone()), unknown.prizes);
                    let Some(all) = all else { return Ok(None) };
                    let with = |(prizes, p)| World {
                        prizes: Some(prizes),
                        ..world.times(p)
                    };
                    all.into_iter().map(with).collect()
                }
                _ => vec![world],
            };
            for world in split {
                if all_prizes {
                    let prizes = world.prizes.as_ref().expect("else as the engine says");
                    add(Outcome::Cards(expanded(prizes)), world.clone());
                    continue;
                }
                for (outcome, p) in self.draws(s, chance, &world, &gone)? {
                    add(outcome, world.times(p));
                }
            }
        }
        Ok((out.len() <= self.steps.get() as usize).then_some(out))
    }

    /// A draw of the player's in a world, from the deck less the cards that are gone. Where too few are left, any
    /// of those gone come too, each as likely.
    fn draws(
        &self,
        s: &Session<'a>,
        chance: &Chance,
        world: &World,
        gone: &Count,
    ) -> Result<Vec<(Outcome, f64)>, SolveError> {
        let ChanceKind::Cards {
            player,
            count: wanted,
        } = chance.kind
        else {
            unreachable!("a draw of the player's")
        };
        let mut deck = chance.clone();
        if deck.unknown.take().is_some() {
            take(
                &mut deck,
                world.prizes.as_ref().expect("worked out for this draw"),
            );
        }
        let whole: Count = deck.pool.iter().cloned().collect();
        take(&mut deck, gone);
        let there: u32 = deck.pool.iter().map(|(_, n)| n).sum();
        let drawn = wanted.min(there);
        deck.kind = ChanceKind::Cards { player, count: drawn };
        let all = self.search.chance_outcomes(s, &deck)?;
        if drawn == wanted {
            return Ok(all);
        }
        let left: Count = deck.pool.iter().cloned().collect();
        let others = Chance {
            kind: ChanceKind::Cards {
                player,
                count: wanted - drawn,
            },
            pool: more(&whole, &left).into_iter().collect(),
            unknown: None,
        };
        let mut out = Vec::new();
        for (other, q) in self.search.chance_outcomes(s, &others)? {
            for (outcome, p) in &all {
                let (Outcome::Cards(one), Outcome::Cards(two)) = (outcome, &other) else {
                    unreachable!("a draw gives cards")
                };
                out.push((Outcome::Cards([&one[..], two].concat()), p * q));
            }
        }
        Ok(out)
    }
}

impl World {
    fn times(&self, p: f64) -> World {
        World {
            chance: self.chance * p,
            ..self.clone()
        }
    }
}

fn play(s: &Session, command: &Command) -> Play {
    let state = s.state();
    let print = |id: &Id| state.print_of(*id).map(Print::from);
    let pokemon = |id: &Id| {
        let mut all = state.players.iter().flat_map(|p| p.active.iter().chain(&p.bench));
        all.find(|p| p.stack.contains(id))
    };
    let basic = |id: &Id| pokemon(id).and_then(|p| print(&p.stack[0]));
    match command {
        Command::PlaceStart { active, .. } => (0, active.as_ref().and_then(print), None),
        Command::PlayBasic { card } => (1, print(card), None),
        Command::AttachEnergy { card, onto } => (2, print(card), basic(onto)),
        Command::PlayCard { card } => (3, print(card), None),
        Command::Evolve { card, onto } => (4, print(card), basic(onto)),
        Command::Retreat { to } => (5, basic(to), None),
        Command::UseAbility { pokemon: id } => match pokemon(id) {
            Some(p) => (6, p.stack.last().and_then(print), None),
            // From the hand.
            None => (10, print(id), None),
        },
        Command::UseStadium => (7, state.stadium.first().and_then(print), None),
        Command::Attack { .. } => (8, None, None),
        Command::EndTurn => (9, None, None),
    }
}

fn count(cards: impl Iterator<Item = Print>) -> Count {
    let mut out = Count::new();
    for print in cards {
        *out.entry(print).or_default() += 1;
    }
    out
}

/// How many more of each card there are than in the other.
fn more(than: &Count, other: &Count) -> Count {
    let over = |(print, n): (&Print, &u32)| {
        let n = n.saturating_sub(other.get(print).copied().unwrap_or(0));
        (n > 0).then(|| (print.clone(), n))
    };
    than.iter().filter_map(over).collect()
}

/// What both have.
fn fewest(one: &Count, two: &Count) -> Count {
    let both = |(print, n): (&Print, &u32)| Some((print.clone(), *n.min(two.get(print)?)));
    one.iter().filter_map(both).collect()
}

fn expanded(cards: &Count) -> Vec<Print> {
    let copies = |(print, n): (&Print, &u32)| std::iter::repeat_n(print.clone(), *n as usize);
    cards.iter().flat_map(copies).collect()
}

/// Takes these cards out of the chance's pool, as many as it has.
fn take(chance: &mut Chance, cards: &Count) {
    for (print, n) in &mut chance.pool {
        *n = n.saturating_sub(cards.get(print).copied().unwrap_or(0));
    }
    chance.pool.retain(|(_, n)| *n > 0);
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
