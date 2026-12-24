//! The forward search (`docs/solver.md`, "The forward search"): the odds of a goal by the end
//! of this turn, by trying the plays that can matter (`relevance.rs`) on the real engine and
//! averaging over every draw. No rule proposes a line: a line is whatever order of relevant
//! plays the engine allows.
//!
//! **Never over-claims.** Each decision is worth its best tried play and each draw the average
//! of its groups, every one played on the engine from a position the player could be in. A
//! draw's group is one count of each relevant card and of each kind of ignored cards; hands in
//! a group differ only by cards that are alike for the rest of the turn, so one stands for all.
//!
//! **The likeliest hands first.** A line goes through another draw only while it is likely
//! enough to get there; past that it is valued by the plays that need no draw. Each pass lets
//! less likely lines through (`reach`), so every pass's odds are a floor, and the pass where no
//! draw was cut off is the answer.
//!
//! **Groups split on demand** (ADR 0012). Two kinds of passes take turns. A **coarse** pass starts a draw
//! in few groups, by the goal's cards, and splits a group class by class while it is likely enough. A
//! line counts for a whole group only when no play on it read a card the group counts together (the
//! engine's report, `Session::reads`) and no later draw on it goes by one (`Unseen`). The other
//! passes tell every class apart at once, and finish the search. What one kind finished, the other
//! uses. Both leave out the cards taken only to pay for something (`Relevant::more_to_pay`); once that is
//! all they leave out, the last passes take them (`Passes::ToPay`).
//!
//! **Bounds.** A position is only worked out as far as it can matter: `least` is what it has to
//! beat, and once it can't, any value at most `least` will do. The bound (`bound.rs`) is the most
//! a position can be worth, by where the goal's cards may be: a position it says can't beat
//! `least` isn't searched, and one where a play reaches it is done.
//!
//! This turn's goals only so far; other horizons are the line rules'.

use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;

use serde::Serialize;
use ts_rs::TS;

use super::bound::Bound;
use super::describe::{At, Reader};
use super::key::{Key, Keys, own_deck};
use super::line_path::LinePath;
use super::map::chance::{Groups, groups_of};
pub use super::relevance::NotSupported;
use super::relevance::{Dealt, Relevance, Relevant, Used, searches_to_hand};
use super::{Horizon, Opened, Question, Search, SolveError, SpeedUps, choose, open};
use crate::engine::{Chance, ChanceKind, Choice, ChoiceKind, Command, Outcome, Pause, Pick, Session};
use crate::game::knowledge::{OwnDeck, PrizeWeights};
use crate::game::record::Contents;
use crate::game::{Id, Print, State};
use crate::profile::profile;

/// What the forward search answers.
#[derive(Clone, Debug)]
pub enum Found {
    /// The goal holds at the node.
    AlreadyTrue,
    Odds(Odds),
}

#[derive(Clone, Debug, Default)]
pub struct Odds {
    /// The best odds found: the answer when `whole`, else a floor ("at least").
    pub odds: f64,
    /// The search finished: no line of relevant plays does better.
    pub whole: bool,
    /// Each pass finished, in order.
    pub floors: Vec<Floor>,
    /// The parts of the player's cards and of the cards in play that aren't supported: left out
    /// of the search.
    pub not_supported: Vec<NotSupported>,
    /// The plays after which the search tried no other, short of the goal, since the player took a
    /// Prize card for a Knock Out (`Search::took_a_prize`): the odds may be low by what follows.
    pub ended_by_prizes: Vec<String>,
    pub work: Work,
}

/// The forward search's answer as `wasm::forward_search` gives it.
#[derive(Serialize, TS, Clone, Debug, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
#[ts(export)]
pub enum ForwardResult {
    AlreadyTrue,
    Odds {
        /// The answer when `whole`, else a floor ("at least").
        odds: f64,
        whole: bool,
        #[ts(type = "number")]
        positions: u64,
        /// `Work::told_apart`: none is right.
        told_apart: Vec<String>,
    },
}

impl From<Found> for ForwardResult {
    fn from(found: Found) -> ForwardResult {
        match found {
            Found::AlreadyTrue => ForwardResult::AlreadyTrue,
            Found::Odds(odds) => ForwardResult::Odds {
                odds: odds.odds,
                whole: odds.whole,
                positions: odds.work.positions,
                told_apart: odds.work.told_apart,
            },
        }
    }
}

/// The best odds found once every line at least this likely went through its draws, and the
/// positions searched by then.
#[derive(Clone, Copy, Debug)]
pub struct Floor {
    pub least_likely: f64,
    pub odds: f64,
    pub positions: u64,
}

/// What the search spent its positions on.
#[derive(Clone, Debug, Default)]
pub struct Work {
    pub positions: u64,
    /// Positions met before, by another order of the same plays.
    pub repeats: u64,
    /// Positions dropped by a bound before any play was tried.
    pub bounded: u64,
    /// Cards that a draw took as alike and a later position of the line told apart, by print:
    /// where the odds could be off. None is right.
    pub told_apart: Vec<String>,
    /// Positions by the play that led to them (the positions of its own choices and draws,
    /// and the one after it).
    pub plays: BTreeMap<String, u64>,
    /// Draws by the play that made them.
    pub draws: BTreeMap<String, Draws>,
}

/// One play's draws.
#[derive(Clone, Copy, Debug, Default)]
pub struct Draws {
    pub times: u64,
    /// Groups played, over all of them.
    pub groups: u64,
    /// The most kinds of cards one was split by, and the most groups it had.
    pub kinds: usize,
    pub widest: u64,
}

/// A position's value as kept in the table.
#[derive(Clone, Copy)]
struct Kept {
    odds: f64,
    /// `odds` is the value; if not, the value is at most `odds`.
    exact: bool,
    /// The reach left when it was worked out.
    reach: f64,
    /// What was cut off below it.
    cut: Cut,
    /// The best odds any pass found: the position is worth at least this.
    floor: f64,
}

/// What a part of the search left out, so that its odds are only a floor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Cut {
    /// A draw past the reach left.
    draws: bool,
    /// A card taken just to pay with (`Relevant::more_to_pay`).
    to_pay: bool,
}

impl Cut {
    const DRAWS: Cut = Cut {
        draws: true,
        to_pay: false,
    };
    const TO_PAY: Cut = Cut {
        draws: false,
        to_pay: true,
    };

    /// What these cards and plays leave out.
    fn of(relevant: &Relevant) -> Cut {
        Cut {
            draws: relevant.more_with_draws,
            to_pay: relevant.more_to_pay,
        }
    }

    fn and(self, other: Cut) -> Cut {
        Cut {
            draws: self.draws || other.draws,
            to_pay: self.to_pay || other.to_pay,
        }
    }

    fn nothing(self) -> bool {
        self == Cut::default()
    }
}

/// A kind of pass, each with its own values in the table.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Passes {
    /// Draws start in few groups, and no card is taken just to pay with.
    Coarse,
    /// No card is taken just to pay with.
    Plain,
    /// Everything: once the others leave out nothing else.
    ToPay,
}

impl Kept {
    fn at_least(self, floor: f64) -> Kept {
        Kept {
            floor: self.floor.max(floor),
            ..self
        }
    }

    /// Whether it holds with this reach left, on passes of its kind: more reach only finds better lines,
    /// and their odds are a floor here too.
    fn holds_at(&self, reach: f64) -> bool {
        !self.cut.draws || self.reach >= reach
    }

    /// Whether it says all that is asked, with this reach left, of a position that has to beat
    /// `least`.
    fn answers(&self, reach: f64, least: f64) -> bool {
        self.holds_at(reach) && (self.exact || self.odds <= least)
    }
}

/// A set of the player's prints, by their number in `Forward::prints`.
type Prints = u64;

/// A rounding error's room when comparing odds.
const NEAR: f64 = 1e-9;
/// How often `stop` is asked, in positions.
const ASK_EVERY: u64 = 256;
/// How much further each pass reaches, in halvings. After a pass that took less than `GROWING`
/// times the one before it, the step doubles.
const REACH_STEP: f64 = 1.5;
const GROWING: f64 = 1.5;
/// A coarse pass splits a group while the reach it leaves is over `SPLIT_LEAST`, less up to
/// `SPLIT_WINS` for a class whose cards often win: groups below keep what every hand of them can do.
const SPLIT_LEAST: f64 = 4.0;
const SPLIT_WINS: f64 = 8.0;
/// The coarse passes' positions: as many as the others' up to `COARSE_FIRST`, then one for each
/// `COARSE_SHARE` of theirs.
const COARSE_FIRST: u64 = 25_000;
const COARSE_SHARE: u64 = 10;
/// The reach left is rounded down to this, so that positions met again share their value.
const REACH_GRID: f64 = 0.5;
/// The first number of a draw's key, which no position's key starts with.
const DRAW: u32 = u32::MAX;

struct Forward<'a, 'f> {
    search: Search<'a>,
    keys: Keys<'a>,
    relevance: Relevance<'a>,
    /// `None`: a position may be worth anything.
    bound: Option<Bound<'a>>,
    /// The values of each kind of pass.
    table: RefCell<HashMap<Key, [Option<Kept>; 3]>>,
    path: LinePath,
    /// This pass's kind.
    passes: Cell<Passes>,
    /// `With::always_to_pay`.
    always_to_pay: bool,
    /// The positions after which a coarse pass gives way.
    until: Cell<u64>,
    gave_way: Cell<bool>,
    /// The best play found from a position, tried first on the next pass.
    first: RefCell<HashMap<Key, Key>>,
    /// How much less likely the line may still get here and go through another draw, in
    /// halvings: 0 is no draw left.
    reach: Cell<f64>,
    /// What was cut off in the part being worked out.
    cut: Cell<Cut>,
    positions: Cell<u64>,
    repeats: Cell<u64>,
    bounded: Cell<u64>,
    /// What mattered at the line's last draw and its last look at the prizes, and every pair of
    /// such a step and a later position checked (`Relevant::tells_apart`).
    dealt: RefCell<Vec<(Dealt, Rc<Relevant>)>>,
    checked: RefCell<HashSet<(Dealt, *const Relevant, *const Relevant)>>,
    told_apart: RefCell<BTreeSet<String>>,
    /// The play being resolved, and each play's positions and draws, by number.
    playing: Cell<usize>,
    plays: RefCell<Vec<(String, u64, Draws)>>,
    /// The plays after which the player had taken a Prize card, short of the goal, by number.
    ended_by_prizes: RefCell<BTreeSet<usize>>,
    /// The cards the groups of the line's draws count together, if any (ADR 0012).
    unseen: RefCell<Option<Rc<Unseen>>>,
    /// The player's prints, numbered.
    prints: HashMap<Print, u32>,
    /// How often a group with a card of this print known was won for certain, of how often it was tried.
    wins: RefCell<HashMap<Print, (u32, u32)>>,
    stop: &'f dyn Fn(u64) -> bool,
    /// `stop` said so: what is left is worth the floors found so far.
    stopped: Cell<bool>,
}

/// The odds of the question's goal by the end of this turn. `stop` is asked every so many
/// positions, with how many were searched: true ends the search with the floor found so far.
/// `on_floor` hears each pass as it is finished.
pub fn forward(
    question: &Question,
    stop: &dyn Fn(u64) -> bool,
    on_floor: &mut dyn FnMut(&Floor),
) -> Result<Found, SolveError> {
    forward_with(question, With::default(), stop, on_floor)
}

/// What a test changes of the search.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct With {
    /// Reads the words' descriptions.
    pub(crate) reader: Reader,
    /// Without the bound: the finished odds are the same.
    pub(crate) no_bound: bool,
    /// Every draw starts in all its groups: the finished odds are the same.
    pub(crate) fine_groups: bool,
    /// Every pass takes cards just to pay with, not only the last ones: the finished odds are the same.
    pub(crate) always_to_pay: bool,
}

pub(crate) fn forward_with(
    question: &Question,
    With {
        reader,
        no_bound,
        fine_groups,
        always_to_pay,
    }: With,
    stop: &dyn Fn(u64) -> bool,
    on_floor: &mut dyn FnMut(&Floor),
) -> Result<Found, SolveError> {
    assert!(
        question.horizon == Horizon::ThisTurn,
        "the forward search answers this turn's goals only"
    );
    let speed_ups = SpeedUps {
        alike_cards: false,
        inert_cards: false,
        out_classes: false,
        ..SpeedUps::ALL
    };
    let (search, s) = match open(
        question.cards,
        question.record,
        question.node,
        question.goal,
        question.horizon,
        question.going,
        speed_ups,
        u64::MAX,
    )? {
        Opened::AlreadyTrue => return Ok(Found::AlreadyTrue),
        Opened::Search(search, s) => (search.within_what_is_read(&s, Vec::new()), s),
    };
    let keys = Keys::classes(
        question.cards,
        search.needs.clone(),
        search.player,
        search.last_turn,
        false,
        None,
    );
    let prints = own_cards(&search, &s);
    let named = prints
        .iter()
        .filter_map(|(print, n)| question.cards.print_kept(print).map(|print| (print, *n)));
    let relevance = Relevance::new(question.cards, question.goal, search.player, named, reader);
    let decklist = search.reacher.decklist.as_ref().filter(|_| !no_bound);
    let bound = decklist.and_then(|list| Bound::new(question.cards, question.goal, search.player, list));
    let forward = Forward {
        keys,
        relevance,
        bound,
        search,
        table: RefCell::default(),
        path: LinePath::default(),
        passes: Cell::new(Passes::Plain),
        always_to_pay,
        until: Cell::new(u64::MAX),
        gave_way: Cell::new(false),
        first: RefCell::default(),
        reach: Cell::new(0.0),
        cut: Cell::default(),
        positions: Cell::new(0),
        repeats: Cell::new(0),
        bounded: Cell::new(0),
        dealt: RefCell::default(),
        checked: RefCell::default(),
        told_apart: RefCell::default(),
        playing: Cell::new(0),
        plays: RefCell::new(vec![("the start".into(), 0, Draws::default())]),
        ended_by_prizes: RefCell::default(),
        unseen: RefCell::default(),
        prints: prints.iter().map(|(print, _)| print.clone()).zip(0..).collect(),
        wins: RefCell::default(),
        stop,
        stopped: Cell::new(false),
    };
    // A decklist has 60 cards; a record without one may show more prints than a set holds.
    let fine_groups = fine_groups || forward.prints.len() > Prints::BITS as usize;
    let mut out = Odds {
        not_supported: forward.relevance.not_supported(&s),
        ..Odds::default()
    };
    // The passes whose draws start in few groups, and those that tell every card apart at once.
    let (mut coarse, mut fine) = (Pass::default(), Pass::default());
    // What is left to find is only what cards taken just to pay with bring.
    let mut to_pay = false;
    loop {
        let room = fine
            .positions
            .min(COARSE_FIRST)
            .max(fine.positions / COARSE_SHARE);
        let is_coarse = !to_pay && !fine_groups && coarse.positions < room;
        let pass = if is_coarse { &mut coarse } else { &mut fine };
        let before = forward.positions.get();
        forward.passes.set(match (to_pay, is_coarse) {
            (true, _) => Passes::ToPay,
            (_, true) => Passes::Coarse,
            _ => Passes::Plain,
        });
        forward.until.set(if is_coarse {
            before + room - pass.positions
        } else {
            u64::MAX
        });
        forward.gave_way.set(false);
        forward.reach.set(pass.reach);
        forward.cut.set(Cut::default());
        forward.playing.set(0);
        out.odds = out.odds.max(forward.value(&s, -1.0)?);
        let took = forward.positions.get() - before;
        pass.positions += took;
        let floor = Floor {
            least_likely: (-pass.reach).exp2(),
            odds: out.odds,
            positions: forward.positions.get(),
        };
        out.floors.push(floor);
        on_floor(&floor);
        out.whole = forward.cut.get().nothing() && !forward.stopped.get();
        if out.whole || forward.stopped.get() && !forward.gave_way.get() {
            // More passes change nothing, but going round again may.
            out.whole &= !forward.path.back_by_chance() || out.odds >= 1.0 - NEAR;
            break;
        }
        if forward.gave_way.get() {
            forward.stopped.set(false);
            continue;
        }
        if forward.cut.get() == Cut::TO_PAY {
            to_pay = true;
            continue;
        }
        pass.further(took);
    }
    out.work = forward.work();
    let plays = forward.plays.borrow();
    let ended = forward.ended_by_prizes.borrow();
    out.ended_by_prizes = ended.iter().map(|play| plays[*play].0.clone()).collect();
    drop((plays, ended));
    Ok(Found::Odds(out))
}

/// How far one kind of pass has got.
struct Pass {
    reach: f64,
    step: f64,
    /// What the last one took, and all of them.
    last: u64,
    positions: u64,
}

impl Default for Pass {
    fn default() -> Pass {
        Pass {
            reach: 0.0,
            step: REACH_STEP,
            last: 0,
            positions: 0,
        }
    }
}

impl Pass {
    /// The next one's reach, after one that took this many positions.
    fn further(&mut self, took: u64) {
        // Hardly more than the pass before: what is left are lines too unlikely to be many.
        self.step = match took as f64 > GROWING * self.last as f64 {
            true => REACH_STEP,
            false => 2.0 * self.step,
        };
        self.reach = match self.reach {
            0.0 => REACH_GRID,
            _ => self.reach + self.step,
        };
        self.last = took;
    }
}

/// The player's cards by print: their decklist, or what the record shows of them without one.
fn own_cards(search: &Search, s: &Session) -> Contents {
    if let Some(list) = &search.reacher.decklist {
        return list.clone();
    }
    let state = s.state();
    let mut out: Contents = Vec::new();
    let mine = state.cards.values().filter(|c| c.owner == search.player);
    for print in mine.filter_map(|c| c.card.as_ref()) {
        match out.iter_mut().find(|(p, _)| p == print) {
            Some(entry) => entry.1 += 1,
            None => out.push((print.clone(), 1)),
        }
    }
    out
}

impl<'a> Forward<'a, '_> {
    fn work(&self) -> Work {
        let plays = self.plays.borrow();
        Work {
            positions: self.positions.get(),
            repeats: self.repeats.get(),
            bounded: self.bounded.get(),
            told_apart: self.told_apart.borrow().iter().cloned().collect(),
            plays: plays.iter().map(|(name, n, _)| (name.clone(), *n)).collect(),
            draws: plays
                .iter()
                .filter(|(_, _, d)| d.times > 0)
                .map(|(name, _, d)| (name.clone(), *d))
                .collect(),
        }
    }

    fn count(&self) {
        let n = self.positions.get() + 1;
        self.positions.set(n);
        self.plays.borrow_mut()[self.playing.get()].1 += 1;
        if n.is_multiple_of(ASK_EVERY) && (self.stop)(n) {
            self.stopped.set(true);
            self.gave_way.set(false);
        } else if n >= self.until.get() && !self.stopped.get() {
            self.stopped.set(true);
            self.gave_way.set(true);
        }
    }

    /// The best odds any pass found from here, for a search that is out of time: with draws left
    /// or without.
    fn found_before(&self, s: &Session<'a>) -> f64 {
        if self.search.holds(s) {
            return 1.0;
        }
        let of = |draws: bool, to_pay: bool| {
            let relevant = self.relevance.at(s, draws, to_pay);
            let own = own_deck(s, self.search.player);
            let key = own.and_then(|own| self.position_key(s, &relevant, own.as_ref()));
            let kept = self.kept(key.as_ref());
            kept.map_or(0.0, |kept| kept.floor)
        };
        let any_reach = |to_pay| of(true, to_pay).max(of(false, to_pay));
        match self.to_pay() {
            true => any_reach(true).max(any_reach(false)),
            false => any_reach(false),
        }
    }

    /// The position's odds, playing the best line: exact when above `least`, else a number
    /// that is at most `least` and at least the odds.
    fn value(&self, s: &Session<'a>, least: f64) -> Result<f64, SolveError> {
        self.count();
        // The play that led here is over: is it a line of every hand of the group?
        let over = matches!(s.pause(), Pause::Commands(_) | Pause::Ended);
        if over && self.read_unseen(s) {
            return Ok(0.0);
        }
        if self.search.left_out(s) {
            return Ok(0.0);
        }
        if s.state().turn > self.search.last_turn {
            return Ok(self.search.checked(s));
        }
        let me = self.search.player;
        match s.pause() {
            Pause::Commands(p) if *p == me && self.search.took_a_prize(s) => {
                let odds = self.search.checked(s);
                if odds == 0.0 {
                    self.ended_by_prizes.borrow_mut().insert(self.playing.get());
                }
                Ok(odds)
            }
            Pause::Commands(p) if *p == me && self.stopped.get() => Ok(self.found_before(s)),
            Pause::Commands(p) if *p == me => self.commands(s, least),
            Pause::Commands(_) => Ok(self.search.checked(s)),
            Pause::Ended => {
                // The player's last Prize card: the game is won before the goal is checked.
                if self.search.took_a_prize(s) {
                    self.ended_by_prizes.borrow_mut().insert(self.playing.get());
                }
                Ok(0.0)
            }
            Pause::Stopped(e) => Err(SolveError::Engine(e.clone())),
            Pause::Choice(choice) if choice.player == me => self.picks(s, choice, least),
            Pause::Choice(choice) => {
                let mut sum = 0.0;
                let playing = self.playing.get();
                for (picks, p) in super::their_answers(choice)? {
                    self.playing.set(playing);
                    let next = after(s, |n| n.answer(&picks).is_ok());
                    sum += p * self.path.by_chance(|| self.value(&next, -1.0))?;
                }
                Ok(sum)
            }
            Pause::Chance(chance) => match chance.kind {
                ChanceKind::Cards { player, count } | ChanceKind::Prizes { player, count }
                    if player == me =>
                {
                    self.path.by_chance(|| self.draw(s, chance, count, least))
                }
                _ => {
                    let mut sum = 0.0;
                    let playing = self.playing.get();
                    for (outcome, p) in self.search.all_outcomes(s, chance) {
                        self.playing.set(playing);
                        let next = after(s, |n| n.call(outcome).is_ok());
                        sum += p * self.path.by_chance(|| self.value(&next, -1.0))?;
                    }
                    Ok(sum)
                }
            },
        }
    }

    /// The set of this print alone. One that isn't among the player's is in every set.
    fn number(&self, print: &str) -> Prints {
        self.prints.get(print).map_or(Prints::MAX, |n| 1 << n)
    }

    /// What matters here, checked against what the line's last draw took as alike.
    fn relevant(&self, s: &Session<'a>) -> Rc<Relevant> {
        let relevant = self.relevance.at(s, self.reach.get() > 0.0, self.to_pay());
        for (dealt, then) in &*self.dealt.borrow() {
            let pair = (*dealt, Rc::as_ptr(then), Rc::as_ptr(&relevant));
            if !Rc::ptr_eq(then, &relevant)
                && self.checked.borrow_mut().insert(pair)
                && let Some(cards) = relevant.tells_apart(then, *dealt)
            {
                self.told_apart.borrow_mut().extend(cards.iter().cloned());
            }
        }
        relevant
    }

    /// The player's own turn to play.
    fn commands(&self, s: &Session<'a>, least: f64) -> Result<f64, SolveError> {
        if self.search.holds(s) {
            return Ok(1.0);
        }
        let relevant = self.relevant(s);
        let own = own_deck(s, self.search.player);
        let key = own
            .as_ref()
            .and_then(|own| self.position_key(s, &relevant, own.as_ref()));
        // The most it can be worth with this reach left.
        let mut most = 1.0f64;
        let mut most_leaves_out = Cut::default();
        let reach = self.reach.get();
        if let Some(kept) = self.kept(key.as_ref()) {
            if kept.answers(reach, least) {
                return Ok(self.met_before(kept));
            }
            if kept.holds_at(reach) {
                most = kept.odds;
                most_leaves_out = kept.cut;
            }
        }
        if self.path.comes_back(key.as_ref()) {
            return Ok(0.0);
        }
        // The most it can be worth at any reach.
        let bound = match (&self.bound, own) {
            (Some(bound), Some(own)) => {
                profile!("forward: the bound");
                bound.at(s.state(), &relevant.out_of_prizes, own.as_ref())
            }
            _ => 1.0,
        };
        if bound <= least.max(0.0) {
            self.bounded.set(self.bounded.get() + 1);
            self.keep(key, bound, bound <= 0.0, Cut::default(), reach);
            return Ok(bound);
        }
        // The plays that only draw aren't tried without a draw left, nor a card taken just to pay with before
        // the last passes: cut off.
        let outer = self.cut.replace(Cut::of(&relevant));
        let enough = |odds: f64| odds >= most.min(bound) - NEAR;
        let entered = self.path.enter(key.as_ref());
        let (odds, all_tried) = self.best_play(s, &relevant, &enough, least, key.as_ref())?;
        self.path.leave(key.as_ref(), &entered);
        // `most` was only so with this left out: with it, a play not tried may be worth more.
        if !all_tried {
            self.cut_off(most_leaves_out);
        }
        // Nothing deeper beats the bound.
        let cut = match odds > 0.0 && odds >= bound - NEAR {
            true => Cut::default(),
            false => self.cut.get(),
        };
        // Out of time partway: the best of what this pass and the ones before it found.
        if self.stopped.get() {
            self.cut_off(Cut::DRAWS);
            let floor = self.kept(key.as_ref()).map_or(0.0, |kept| kept.floor);
            self.path.resume(entered);
            return Ok(odds.max(floor));
        }
        self.cut.set(outer.and(cut));
        self.keep(key, odds, odds > least || odds <= 0.0, cut, reach);
        self.path.resume(entered);
        Ok(odds)
    }

    /// The position's key, ignored cards by kind. The kinds go by what is in the key and by
    /// whether a draw is left.
    fn position_key(
        &self,
        s: &Session,
        relevant: &Relevant,
        own: Option<&(OwnDeck, PrizeWeights)>,
    ) -> Option<Key> {
        let kinds = evenly_prized(&relevant.ignored, own.map(|(_, weights)| weights));
        let mut key = self.keys.merging_kinds(s, self.search.player, &kinds, own)?;
        key.push(relevant.more_with_draws as u32 | (relevant.more_to_pay as u32) << 1);
        if let Some(unseen) = &*self.unseen.borrow() {
            key.extend(self.unseen_key(s, unseen));
        }
        Some(key)
    }

    /// Whether this pass takes cards just to pay with.
    fn to_pay(&self) -> bool {
        self.always_to_pay || self.passes.get() == Passes::ToPay
    }

    /// Notes what is left out here.
    fn cut_off(&self, more: Cut) {
        self.cut.set(self.cut.get().and(more));
    }

    fn kept(&self, key: Option<&Key>) -> Option<Kept> {
        let of = *self.table.borrow().get(key?)?;
        let floor = of
            .iter()
            .flatten()
            .fold(0.0f64, |most, kept| most.max(kept.floor));
        let mine = of[self.passes.get() as usize];
        // A value of another kind of pass holds here when nothing was cut off below it.
        let whole = || of.into_iter().flatten().find(|kept| kept.cut.nothing());
        let kept = match mine {
            Some(mine) if mine.cut.nothing() => mine,
            mine => whole().or(mine).unwrap_or(Kept {
                odds: 1.0,
                exact: false,
                reach: -1.0,
                cut: Cut::DRAWS.and(Cut::TO_PAY),
                floor,
            }),
        };
        Some(kept.at_least(floor))
    }

    /// A value from the table, what was cut off below it counted as cut off here.
    fn met_before(&self, kept: Kept) -> f64 {
        self.repeats.set(self.repeats.get() + 1);
        self.cut_off(kept.cut);
        kept.odds
    }

    fn keep(&self, key: Option<Key>, odds: f64, exact: bool, cut: Cut, reach: f64) {
        if let Some(key) = key.filter(|_| self.path.may_store()) {
            let mut table = self.table.borrow_mut();
            let of = &mut table.entry(key).or_default()[self.passes.get() as usize];
            let before = of.map_or(0.0, |kept| kept.floor);
            let kept = Kept {
                odds,
                exact,
                reach,
                cut,
                floor: if exact { odds.max(before) } else { before },
            };
            *of = Some(kept);
        }
    }

    /// The best play's odds, and whether every play was tried.
    fn best_play(
        &self,
        s: &Session<'a>,
        relevant: &Relevant,
        enough: &dyn Fn(f64) -> bool,
        least: f64,
        key: Option<&Key>,
    ) -> Result<(f64, bool), SolveError> {
        let state = s.state();
        let table = self.keys.table(s);
        let mut plays: Vec<(Key, Command)> = {
            profile!("forward: the plays");
            let mut seen: HashSet<Key> = HashSet::new();
            s.legal_commands()
                .into_iter()
                .filter(|(command, legal)| {
                    legal.is_ok() && !self.names_unseen(s, command) && self.worth_trying(s, relevant, command)
                })
                .map(|(command, _)| (self.play_class(s, relevant, &table, &command), command))
                .filter(|(class, _)| seen.insert(class.clone()))
                .collect()
        };
        let first = key.and_then(|k| self.first.borrow().get(k).cloned());
        plays.sort_by_key(|(class, command)| {
            let hint = self.search.reacher.hint(self.search.goal, state, command);
            (first.as_ref() != Some(class), std::cmp::Reverse(hint))
        });
        let mut best = 0.0f64;
        let mut left = plays.len();
        for (class, command) in plays {
            left -= 1;
            self.playing.set(self.play_number(s, &command));
            let odds = self.value(&after(s, |n| n.submit(command).is_ok()), best.max(least))?;
            if odds > best {
                best = odds;
                if let Some(key) = key {
                    self.first.borrow_mut().insert(key.clone(), class);
                }
            }
            if best > 0.0 && enough(best) {
                break;
            }
        }
        Ok((best, left == 0))
    }

    /// The number the play's work is counted under, by the card played.
    fn play_number(&self, s: &Session, command: &Command) -> usize {
        let name = |id: Id| s.card(id).map_or("?", |c| c.name.as_str());
        let words = match command {
            Command::PlayCard { card } => format!("play {}", name(*card)),
            Command::PlayBasic { card } => format!("bench {}", name(*card)),
            Command::AttachEnergy { card, .. } => format!("attach {}", name(*card)),
            Command::Evolve { card, .. } => format!("evolve into {}", name(*card)),
            Command::UseAbility { pokemon } => {
                let state = s.state();
                let me = &state.players[self.search.player as usize];
                let top = me
                    .active
                    .iter()
                    .chain(&me.bench)
                    .find(|pk| pk.stack.contains(pokemon))
                    .and_then(|pk| pk.stack.last());
                format!("Ability of {}", name(*top.unwrap_or(pokemon)))
            }
            Command::Retreat { .. } => "retreat".into(),
            Command::UseStadium => "use the Stadium".into(),
            Command::PlaceStart { .. } | Command::Attack { .. } | Command::EndTurn => format!("{command:?}"),
        };
        let mut plays = self.plays.borrow_mut();
        plays.iter().position(|(w, ..)| *w == words).unwrap_or_else(|| {
            plays.push((words, 0, Draws::default()));
            plays.len() - 1
        })
    }

    /// Whether what the play does is read, asked before any reason to make it: an Ability's or a
    /// Stadium's text, or the card's from the hand (`Relevance::is_read`).
    fn is_read(&self, s: &Session, command: &Command) -> bool {
        let state = s.state();
        let me = &state.players[self.search.player as usize];
        let (card, from) = match command {
            Command::PlayCard { card } => (Some(*card), Some(At::Hand)),
            Command::PlayBasic { card }
            | Command::Evolve { card, .. }
            | Command::AttachEnergy { card, .. } => (Some(*card), None),
            Command::UseAbility { pokemon } => {
                let mut mine = me.active.iter().chain(&me.bench);
                match mine.find(|pk| pk.stack.contains(pokemon)) {
                    Some(pk) => (pk.stack.last().copied(), Some(At::InPlay)),
                    None => (Some(*pokemon), Some(At::Hand)),
                }
            }
            Command::UseStadium => (state.stadium.first().copied(), Some(At::Stadium)),
            // The game's own.
            Command::Retreat { .. }
            | Command::PlaceStart { .. }
            | Command::Attack { .. }
            | Command::EndTurn => return true,
        };
        let card = card.and_then(|id| s.card(id));
        card.is_some_and(|card| self.relevance.is_read(card, from))
    }

    /// Whether the play can matter (`relevance.rs`). Ending the turn and attacking come after
    /// the goal is checked.
    fn worth_trying(&self, s: &Session, relevant: &Relevant, command: &Command) -> bool {
        if !self.is_read(s, command) {
            return false;
        }
        let state = s.state();
        if relevant.hand_size && !matches!(command, Command::EndTurn | Command::Attack { .. }) {
            return true;
        }
        let is = |id: Id, set: &BTreeSet<Print>| state.print_of(id).is_some_and(|p| set.contains(p));
        // Of a card, used so, with what is attached there mattering or not.
        let tried = |used: Used, id: Id, attached: bool| {
            used.is_tried(is(id, &relevant.plays), is(id, &relevant.in_play), attached)
        };
        match command {
            Command::PlayBasic { card } | Command::Evolve { card, .. } => tried(Used::InPlay, *card, false),
            Command::PlayCard { card } => tried(Used::Played, *card, false),
            Command::AttachEnergy { card, onto } => {
                let me = &state.players[self.search.player as usize];
                let active = me.active.as_ref().is_some_and(|pk| pk.stack.contains(onto));
                let on = me.bench.iter().find(|pk| pk.stack.contains(onto));
                // Its top card, or what it may be devolved to.
                let named = |id: &Id| s.card(*id).is_some_and(|c| relevant.brought_in.contains(&c.name));
                let comes_in = on.is_some_and(|pk| pk.stack.iter().any(named));
                let attached = relevant.energy || (relevant.active && (active || comes_in));
                tried(Used::Attached, *card, attached)
            }
            Command::UseAbility { pokemon } => {
                let me = &state.players[self.search.player as usize];
                let mut mine = me.active.iter().chain(&me.bench);
                match mine.find(|pk| pk.stack.contains(pokemon)) {
                    Some(pk) => tried(Used::InPlay, pk.stack[pk.stack.len() - 1], false),
                    // Used from the hand.
                    None => tried(Used::Played, *pokemon, false),
                }
            }
            Command::Retreat { .. } => relevant.active,
            Command::UseStadium | Command::PlaceStart { .. } => true,
            Command::EndTurn | Command::Attack { .. } => false,
        }
    }

    /// The play's class: of plays in one class, one is tried. Attaching an Energy only for
    /// what attaching it does, every Pokémon that doesn't matter in play is alike.
    fn play_class(
        &self,
        s: &Session,
        relevant: &Relevant,
        table: &super::key::Table,
        command: &Command,
    ) -> Key {
        let state = s.state();
        if let Command::AttachEnergy { card, onto } = command
            && !relevant.energy
            && !relevant.active
        {
            let me = &state.players[self.search.player as usize];
            let matters = me
                .active
                .iter()
                .chain(&me.bench)
                .find(|pk| pk.stack.contains(onto))
                .and_then(|pk| state.print_of(*pk.stack.last()?))
                .is_some_and(|p| relevant.in_play.contains(p));
            // What it sets off depends on the Pokémon too.
            let fires = s.attach_trigger_fires(self.search.player, *card, *onto);
            if !matters {
                let mut class = self.keys.card(state, table, *card);
                class.extend([DRAW, fires as u32]);
                return class;
            }
        }
        self.keys.command(state, table, command)
    }

    /// The player's own choice within a play.
    fn picks(&self, s: &Session<'a>, choice: &Choice, least: f64) -> Result<f64, SolveError> {
        let sets = match choice.only_answer() {
            Some(one) => vec![one],
            None => self.pick_sets(s, choice),
        };
        let mut best = 0.0f64;
        let playing = self.playing.get();
        for picks in sets {
            self.playing.set(playing);
            best = best.max(self.value(&after(s, |n| n.answer(&picks).is_ok()), best.max(least))?);
            if best >= 1.0 {
                break;
            }
        }
        Ok(best)
    }

    /// The answers worth trying: one per set of classes. A search the ignored kinds are split by
    /// (`Relevant::roomy`), and any that takes cards into the hand while they may pay for something
    /// (`Relevant::pays`), takes as many ignored cards as it has room for beside the wanted ones, any other
    /// as few as it can. A discard takes ignored cards first, for each choice of
    /// the cards that may be worth more in the discard pile (`Relevant::worth_discarding`).
    fn pick_sets(&self, s: &Session<'a>, choice: &Choice) -> Vec<Vec<Pick>> {
        let relevant = self.relevant(s);
        if relevant.more_to_pay {
            self.cut_off(Cut::TO_PAY);
        }
        let state = s.state();
        let table = self.keys.table(s);
        let me = &state.players[self.search.player as usize];
        // The kind of a card that is ignored where it is.
        let ignored = |pick: &Pick| -> Option<usize> {
            let print = match pick {
                Pick::Print(print) => print.as_str(),
                Pick::Card(id)
                    if me.hand.contains(id) || me.discard.contains(id) || s.looked_at().contains(id) =>
                {
                    state.print_of(*id)?
                }
                _ => return None,
            };
            relevant
                .ignored
                .iter()
                .position(|kind| kind.iter().any(|p| p == print))
        };
        // A pick of a card the group doesn't know isn't one every hand of it has.
        let unseen = self.unseen.borrow().clone();
        let known = |pick: &Pick| match (&unseen, pick) {
            (None, _) => true,
            (Some(unseen), Pick::Print(print)) => unseen.prints & self.number(print) == 0,
            (Some(unseen), Pick::Card(id)) => !unseen.has(self, state, *id),
            _ => true,
        };
        let options: Vec<Pick> = choice
            .options
            .iter()
            .filter(|pick| known(pick))
            .cloned()
            .collect();
        let classes: Vec<Key> = options
            .iter()
            .map(|pick| match ignored(pick) {
                Some(kind) => vec![DRAW, kind as u32],
                None => self.keys.pick(state, &table, pick),
            })
            .collect();
        let mut sets = match choice.only.is_empty() {
            true => super::pick_sets_by_class(&options, &classes, choice.min, choice.max),
            false => {
                let only = choice.only.iter().filter(|set| set.iter().all(known));
                super::only_by_class(only, &options, &classes)
            }
        };
        let count = |set: &[Pick]| set.iter().filter(|pick| ignored(pick).is_some()).count();
        let class_of = |pick: &Pick| options.iter().position(|o| o == pick).map(|i| &classes[i]);
        // The classes of a choice's cards that pass.
        let those = |set: &[Pick], passes: &dyn Fn(&Pick) -> bool| -> Vec<Option<&Key>> {
            let mut those: Vec<_> = set.iter().filter(|p| passes(p)).map(class_of).collect();
            those.sort();
            those
        };
        match choice.kind {
            ChoiceKind::Search => {
                let roomy = s.effects_ahead().next().is_some_and(|effect| {
                    let moves = self.relevance.reader.moves(effect);
                    let mut found = moves.iter().filter(|m| searches_to_hand(m));
                    found.any(|m| relevant.pays || relevant.roomy.contains(&m.cards))
                });
                let wanted = |set: &[Pick]| those(set, &|pick| ignored(pick).is_none());
                // How many ignored cards go with each choice of wanted ones.
                let mut taken: HashMap<Vec<Option<&Key>>, usize> = HashMap::new();
                for set in &sets {
                    let n = count(set);
                    let taken = taken.entry(wanted(set)).or_insert(n);
                    *taken = if roomy { n.max(*taken) } else { n.min(*taken) };
                }
                sets.retain(|set| count(set) == taken[&wanted(set)]);
                sets.sort_by_key(|set| std::cmp::Reverse(set.len()));
            }
            ChoiceKind::Discard => {
                let worth = |pick: &Pick| match pick {
                    Pick::Card(id) => state
                        .print_of(*id)
                        .is_some_and(|p| relevant.worth_discarding.contains(p)),
                    _ => false,
                };
                let mut most: HashMap<Vec<Option<&Key>>, usize> = HashMap::new();
                for set in &sets {
                    let most = most.entry(those(set, &worth)).or_default();
                    *most = count(set).max(*most);
                }
                sets.retain(|set| count(set) == most[&those(set, &worth)]);
            }
            _ => {}
        }
        sets
    }

    /// A draw of the player's, or which of their cards are prizes: the average over its groups,
    /// the likeliest first.
    fn draw(&self, s: &Session<'a>, chance: &Chance, count: u32, least: f64) -> Result<f64, SolveError> {
        let reach = self.reach.get();
        if reach <= 0.0 || self.stopped.get() {
            self.cut_off(Cut::DRAWS);
            return Ok(0.0);
        }
        // The table doesn't say what the play read before its draw.
        if self.read_unseen(s) {
            return Ok(0.0);
        }
        let dealt = match chance.kind {
            ChanceKind::Prizes { .. } => Dealt::Prized,
            _ => Dealt::Drawn,
        };
        // Its groups go by what matters after it.
        let mut relevant = self.relevant(s);
        let mut key = self.draw_key(s, chance, &relevant, dealt);
        if let Some(kept) = self.kept(key.as_ref()).filter(|k| k.answers(reach, least)) {
            return Ok(self.met_before(kept));
        }
        let Some(mut groups) = self.groups(s, chance, count, relevant.alike(dealt)) else {
            return Ok(0.0);
        };
        let mut next = groups.listed.next_counted();
        // The likeliest group comes first: if none leaves a draw, they go by what matters without
        // one, and so for any reach that leaves none.
        let likeliest = next.as_ref().map_or(1.0, |(_, p, _)| *p);
        let last = reach_after(reach, likeliest) <= 0.0;
        let mut holds = reach;
        if last {
            holds = reach.max(REACH_GRID - likeliest.log2() - NEAR);
            self.reach.set(0.0);
            relevant = self.relevant(s);
            self.reach.set(reach);
            if relevant.more_with_draws {
                key = self.draw_key(s, chance, &relevant, dealt);
                if let Some(kept) = self.kept(key.as_ref()).filter(|k| k.answers(reach, least)) {
                    return Ok(self.met_before(kept));
                }
                groups = self
                    .groups(s, chance, count, relevant.alike(dealt))
                    .expect("the same deck");
                next = groups.listed.next_counted();
            }
        }
        let playing = self.playing.get();
        let outer = self.cut.replace(Cut::default());
        let before = self.dealt.borrow().clone();
        self.dealt.borrow_mut().retain(|(d, _)| *d != dealt);
        self.dealt.borrow_mut().push((dealt, relevant.clone()));
        let (mut sum, mut left, mut played, mut exact) = (0.0, 1.0f64, 0, true);
        while let Some((_, p, counts)) = next {
            left = (left - p).max(0.0);
            // What this group has to beat for the draw to beat `least` with every later one won.
            let needed = (least - sum - left) / p;
            let group = groups.first(&counts, p);
            let most = self.most(s, &groups, &group, &relevant);
            let odds = self.group(
                s,
                &groups,
                &group,
                (reach, last),
                needed,
                most,
                playing,
                &mut played,
            )?;
            sum += p * odds;
            if odds <= needed {
                // At most `least`, whatever the rounding: more would read as the draw's own odds.
                sum = (sum + left).min(least);
                exact = false;
                break;
            }
            // Out of time on a last pass: the look at the prizes may have half a million groups left, and the
            // passes before have odds for all of them already.
            if self.stopped.get() && self.passes.get() == Passes::ToPay {
                break;
            }
            profile!("forward: list groups");
            next = groups.listed.next_counted();
        }
        self.reach.set(reach);
        self.unseen.replace(groups.outer.clone());
        self.dealt.replace(before);
        // Its groups counted together cards that a draw later would tell apart: what a group is
        // worth, even by a bound, is only so without one.
        if last && relevant.more_with_draws {
            self.cut_off(Cut::DRAWS);
        }
        {
            let mut plays = self.plays.borrow_mut();
            let draws = &mut plays[playing].2;
            draws.times += 1;
            draws.groups += played;
            draws.kinds = draws.kinds.max(groups.classes.len());
            draws.widest = draws.widest.max(played);
        }
        let cut = self.cut.get();
        self.cut.set(outer.and(cut));
        let sum = super::at_most_1(sum);
        if self.stopped.get() {
            self.cut_off(Cut::DRAWS);
            return Ok(sum);
        }
        self.keep(key, sum, exact, cut, holds);
        Ok(sum)
    }

    /// The draw's groups; `None` when the group the line is in doesn't say how likely they are.
    fn groups(
        &self,
        s: &Session<'a>,
        chance: &Chance,
        count: u32,
        alike: &[Vec<Print>],
    ) -> Option<DrawGroups> {
        profile!("forward: list groups");
        let (classes, apart) = classes(alike, chance);
        let outer = self.unseen.borrow().clone();
        let weights = weights_of(chance);
        let uneven = |print: &Print| weights.is_some_and(|w| w.lists(print));
        let hidden = |print: &Print| outer.as_ref().is_some_and(|o| o.prints & self.number(print) != 0);
        if weights.is_some_and(|w| w.0.iter().any(|(p, _)| hidden(p))) {
            return None;
        }
        let goal = |print: &Print| {
            self.search
                .cards
                .of_print(print)
                .is_none_or(|card| self.search.goal.may_tell_apart(print, card))
        };
        let coarse_groups = self.passes.get() == Passes::Coarse;
        let any = |i: usize, is: &dyn Fn(&Print) -> bool| classes[i].iter().any(|(p, _)| is(p));
        let all = 0..classes.len();
        let stuck: Vec<usize> = all.clone().filter(|i| any(*i, &hidden)).collect();
        let first: Vec<usize> = all
            .clone()
            .filter(|i| !stuck.contains(i))
            .filter(|i| !coarse_groups || any(*i, &goal) || any(*i, &uneven))
            .collect();
        let mut rest: Vec<usize> = all.filter(|i| !stuck.contains(i) && !first.contains(i)).collect();
        // Those that win most often are told apart first, ignored cards last.
        let score = |i: usize| match i < apart {
            true => self.win_rate(&classes[i]).unwrap_or(0.5),
            false => -1.0,
        };
        rest.sort_by(|a, b| score(*b).total_cmp(&score(*a)));
        if rest.len() < 2 && stuck.is_empty() || !coarse_groups {
            rest.clear();
        }
        let first = if rest.is_empty() && stuck.is_empty() {
            (0..classes.len()).collect()
        } else {
            first
        };
        let split = !(rest.is_empty() && stuck.is_empty());
        let mut coarse: Vec<Vec<(Print, u32)>> = first.iter().map(|i| classes[*i].clone()).collect();
        let together: Vec<(Print, u32)> = rest
            .iter()
            .chain(&stuck)
            .flat_map(|i| classes[*i].clone())
            .collect();
        if !together.is_empty() {
            coarse.push(together);
        }
        let me = &s.state().players[self.search.player as usize];
        let out_of_deck = [
            &me.hand,
            &me.discard,
            &me.lost_zone,
            &me.pending,
            &me.deck.top,
            &me.deck.bottom,
        ];
        let on = me
            .active
            .iter()
            .chain(&me.bench)
            .flat_map(|pk| pk.stack.iter().chain(&pk.attached));
        let mine = out_of_deck
            .into_iter()
            .flatten()
            .chain(on)
            .chain(&s.state().stadium)
            .copied();
        let seen = mine
            .filter(|_| split)
            .filter(|id| outer.as_ref().is_none_or(|o| !o.has(self, s.state(), *id)))
            .collect();
        Some(DrawGroups {
            listed: groups_of(chance, coarse, count),
            fine: split.then(|| groups_of(chance, classes.clone(), count)),
            numbers: classes
                .iter()
                .map(|class| class.iter().fold(0, |all, (p, _)| all | self.number(p)))
                .collect(),
            classes,
            first,
            rest,
            stuck,
            outer,
            seen: Rc::new(seen),
        })
    }

    /// The most any hand of one of the draw's first groups can be worth (`bound.rs`): what the bound reads
    /// is the same in all of them.
    fn most(&self, s: &Session<'a>, groups: &DrawGroups, group: &Group, relevant: &Relevant) -> f64 {
        let Some(bound) = self.bound.as_ref().filter(|_| group.together > 0) else {
            return 1.0;
        };
        let outcome = groups.hand(group);
        let hand = after(s, |n| n.call(outcome).is_ok());
        own_deck(&hand, self.search.player).map_or(1.0, |own| {
            bound.at(hand.state(), &relevant.out_of_prizes, own.as_ref())
        })
    }

    /// A group's odds, as `value` gives them (`draw`): split, class by class, while it is likely enough,
    /// and else the lines every hand of it has.
    #[allow(clippy::too_many_arguments)]
    fn group(
        &self,
        s: &Session<'a>,
        groups: &DrawGroups,
        group: &Group,
        (reach, last): (f64, bool),
        needed: f64,
        most: f64,
        playing: usize,
        played: &mut u64,
    ) -> Result<f64, SolveError> {
        let left = if last { 0.0 } else { reach_after(reach, group.p) };
        let hand = |unseen: Option<Rc<Unseen>>, left: f64, least: f64| {
            self.playing.set(playing);
            self.reach.set(left);
            self.unseen.replace(unseen);
            let outcome = groups.hand(group);
            self.value(&after(s, |n| n.call(outcome).is_ok()), least)
        };
        let unseen = groups.unseen(group);
        if group.together == 0 || group.rest.is_empty() {
            *played += 1;
            return hand(unseen, left, needed);
        }
        // Won for certain, without another draw, by a line every hand of it has?
        let sure = |unseen: Option<Rc<Unseen>>| -> Result<Option<f64>, SolveError> {
            let cut = self.cut.get();
            let odds = hand(unseen, 0.0, most - 2.0 * NEAR)?;
            self.cut.set(cut);
            Ok((odds >= most - NEAR).then_some(odds))
        };
        let won = sure(unseen.clone())?;
        if let Some(class) = group.new {
            let mut wins = self.wins.borrow_mut();
            let of = wins.entry(groups.classes[class][0].0.clone()).or_default();
            of.0 += won.is_some() as u32;
            of.1 += 1;
        }
        if let Some(odds) = won {
            *played += 1;
            return Ok(odds);
        }
        let rate = self.win_rate(&groups.classes[group.rest[0]]).unwrap_or(0.0);
        if reach + group.p.log2() <= SPLIT_LEAST - SPLIT_WINS * rate {
            *played += 1;
            let odds = hand(unseen, left, needed)?;
            self.cut_off(Cut::DRAWS);
            return Ok(odds);
        }
        // What the groups so far fall short of 1 by: certain ones add nothing.
        let mut short = 0.0;
        for (sub, q) in groups.split(group) {
            let sub_needed = 1.0 - (1.0 - needed - short) / q;
            let odds = self.group(s, groups, &sub, (reach, last), sub_needed, most, playing, played)?;
            short += q * (1.0 - odds);
            if odds <= sub_needed {
                // As in `draw`: at most `needed`, whatever the rounding.
                return Ok((1.0 - short).min(needed));
            }
        }
        Ok(1.0 - short)
    }

    /// How often a group was won for certain once a card of this class was known to be in it.
    fn win_rate(&self, class: &[(Print, u32)]) -> Option<f64> {
        let wins = self.wins.borrow();
        let (won, tried) = wins.get(&class[0].0)?;
        Some(*won as f64 / (*tried as f64 + 1.0))
    }

    /// Whether the play just made read a card the group doesn't know.
    fn read_unseen(&self, s: &Session) -> bool {
        let unseen = self.unseen.borrow();
        let has = |unseen: &Rc<Unseen>| s.reads().iter().any(|id| unseen.has(self, s.state(), *id));
        unseen.as_ref().is_some_and(has)
    }

    fn names_unseen(&self, s: &Session, command: &Command) -> bool {
        let unseen = self.unseen.borrow();
        let Some(unseen) = &*unseen else { return false };
        match command {
            Command::PlayBasic { card }
            | Command::PlayCard { card }
            | Command::AttachEnergy { card, .. }
            | Command::Evolve { card, .. } => unseen.has(self, s.state(), *card),
            _ => false,
        }
    }

    /// What a position's key says of the cards its group doesn't know: which prints, and which
    /// of the player's cards are ones of them.
    fn unseen_key(&self, s: &Session, unseen: &Unseen) -> Key {
        let state = s.state();
        let me = &state.players[self.search.player as usize];
        let mut key: Key = vec![DRAW, unseen.prints as u32, (unseen.prints >> 32) as u32];
        let deck = &me.deck;
        for pile in [
            &me.hand,
            &me.discard,
            &me.lost_zone,
            &me.pending,
            &deck.top,
            &deck.bottom,
        ] {
            key.push(DRAW);
            let of = pile.iter().filter(|id| unseen.has(self, state, **id));
            let mut of: Key = of
                .map(|id| {
                    state
                        .print_of(*id)
                        .and_then(|p| self.prints.get(p))
                        .copied()
                        .unwrap_or(DRAW)
                })
                .collect();
            of.sort_unstable();
            key.extend(of);
        }
        key
    }

    /// The draw's key: the position, the draw with its pool by class, and the steps left of the
    /// play.
    fn draw_key(&self, s: &Session, chance: &Chance, relevant: &Relevant, dealt: Dealt) -> Option<Key> {
        profile!("forward: draw key");
        let mut key: Key = vec![DRAW];
        let own = own_deck(s, self.search.player)?;
        key.extend(self.position_key(s, relevant, own.as_ref())?);
        let mut chance = chance.clone();
        let kinds = evenly_prized(relevant.alike(dealt), weights_of(&chance));
        for (i, kind) in kinds.iter().enumerate() {
            let of_kind = |print: &str| kind.iter().any(|p| p == print);
            let n: u32 = chance
                .pool
                .iter()
                .filter(|(p, _)| of_kind(p))
                .map(|(_, n)| n)
                .sum();
            chance.pool.retain(|(p, _)| !of_kind(p));
            chance.pool.push((i.to_string(), n));
        }
        key.extend(format!("{chance:?}|{}", s.work_left()).bytes().map(u32::from));
        Some(key)
    }
}

/// Cards that the groups of the line's draws count together: every hand of a group has other ones,
/// so no play that read one is a line of the group.
struct Unseen {
    prints: Prints,
    /// The player's cards known in every hand of the group, though of these prints.
    seen: Rc<HashSet<Id>>,
}

impl Unseen {
    fn has(&self, forward: &Forward, state: &State, id: Id) -> bool {
        // One not in play or known any more, back in the deck, may have been any.
        !self.seen.contains(&id)
            && state.cards.get(&id).is_none_or(|card| {
                let of = |print: &Print| self.prints & forward.number(print) != 0;
                card.owner == forward.search.player && card.card.as_ref().is_none_or(of)
            })
    }
}

/// A draw's groups, split on demand.
struct DrawGroups {
    /// Every class of the pool that is kept apart at the finest.
    classes: Vec<Vec<(Print, u32)>>,
    /// The prints of each.
    numbers: Vec<Prints>,
    /// Those kept apart from the start, those that may be split off, in order, and those a draw
    /// before this one counts together.
    first: Vec<usize>,
    rest: Vec<usize>,
    stuck: Vec<usize>,
    listed: Groups,
    /// By every class, when `listed` isn't.
    fine: Option<Groups>,
    outer: Option<Rc<Unseen>>,
    seen: Rc<HashSet<Id>>,
}

/// One of them: how many of each class told apart, and how many other cards.
struct Group {
    p: f64,
    counts: Vec<u32>,
    /// The classes it may be split by, in order.
    rest: Vec<usize>,
    together: u32,
    /// It has a card of this class, that the group it is split from doesn't know.
    new: Option<usize>,
}

impl DrawGroups {
    fn size(&self, class: usize) -> u32 {
        self.classes[class].iter().map(|(_, n)| n).sum()
    }

    /// A group as `listed` gives it.
    fn first(&self, counts: &[u32], p: f64) -> Group {
        let mut all = vec![0; self.classes.len()];
        for (class, n) in self.first.iter().zip(counts) {
            all[*class] = *n;
        }
        Group {
            p,
            new: None,
            counts: all,
            rest: self.rest.clone(),
            together: counts.get(self.first.len()).copied().unwrap_or(0),
        }
    }

    /// The cards the group counts together.
    fn unseen(&self, group: &Group) -> Option<Rc<Unseen>> {
        let left = match group.together {
            0 => &[],
            _ => &group.rest[..],
        };
        let outer = self.outer.as_ref().map_or(0, |outer| outer.prints);
        let prints = left
            .iter()
            .chain(&self.stuck)
            .fold(outer, |all, i| all | self.numbers[*i]);
        (prints != 0).then(|| {
            Rc::new(Unseen {
                prints,
                seen: self.seen.clone(),
            })
        })
    }

    /// One hand of the group.
    fn hand(&self, group: &Group) -> Outcome {
        let groups = self.fine.as_ref().unwrap_or(&self.listed);
        groups.outcome(&self.counts(group)).expect("a group has a hand")
    }

    /// How many of each class it has: the cards it counts together are the ones that matter least.
    fn counts(&self, group: &Group) -> Vec<u32> {
        let mut counts = group.counts.clone();
        let mut left = group.together;
        for class in self.stuck.iter().chain(group.rest.iter().rev()) {
            let n = left.min(self.size(*class));
            counts[*class] = n;
            left -= n;
        }
        counts
    }

    /// The group by how many it has of the next class, each with its chance in the group, the likeliest first.
    fn split(&self, group: &Group) -> Vec<(Group, f64)> {
        let (class, rest) = (group.rest[0], &group.rest[1..]);
        let of = self.size(class);
        let later = rest.iter().chain(&self.stuck);
        let others: u32 = later.map(|i| self.size(*i)).sum();
        let all = choose(of + others, group.together);
        let mut out: Vec<(Group, f64)> = (0..=of.min(group.together))
            .filter(|n| group.together - n <= others)
            .map(|n| {
                let q = choose(of, n) * choose(others, group.together - n) / all;
                let mut counts = group.counts.clone();
                counts[class] = n;
                let (mut rest, mut together) = (rest, group.together - n);
                // The others are all of one class: it's known how many.
                if let ([one], []) = (rest, &self.stuck[..]) {
                    counts[*one] = together;
                    (rest, together) = (&[], 0);
                }
                let group = Group {
                    p: group.p * q,
                    counts,
                    rest: rest.to_vec(),
                    together,
                    new: (n > 0).then_some(class),
                };
                (group, q)
            })
            .collect();
        out.sort_by(|a, b| b.1.total_cmp(&a.1));
        out
    }
}

/// The weights a draw's prizes have; `None` when they are known.
fn weights_of(chance: &Chance) -> Option<&PrizeWeights> {
    chance.unknown.as_ref().map(|unknown| &unknown.weights)
}

/// The ignored kinds as a key may count them together: without the prints whose chance to be a prize is their
/// own (`classes`). Two positions, or two draws, with one of these in place of another card of its kind leave
/// decks that aren't alike.
fn evenly_prized<'k>(kinds: &'k [Vec<Print>], weights: Option<&PrizeWeights>) -> Cow<'k, [Vec<Print>]> {
    match weights {
        Some(weights) if !weights.0.is_empty() => kinds
            .iter()
            .map(|kind| kind.iter().filter(|p| !weights.lists(p)).cloned().collect())
            .collect(),
        _ => kinds.into(),
    }
}

/// The draw's pool by class: each print that matters, then each kind of ignored cards; and how
/// many there are of the first. A print whose chance to be a prize is its own (the player saw a card of it go into a
/// deck they don't know, `PrizeWeights`) is a class of its own, though ignored: drawn, it says something else of
/// what is left in the deck.
fn classes(alike: &[Vec<Print>], chance: &Chance) -> (Vec<Vec<(Print, u32)>>, usize) {
    let uneven_print = |print: &Print| weights_of(chance).is_some_and(|w| w.lists(print));
    let mut apart = Vec::new();
    let mut kinds: Vec<Vec<(Print, u32)>> = vec![Vec::new(); alike.len()];
    let mut uneven = Vec::new();
    for (print, n) in &chance.pool {
        match alike.iter().position(|kind| kind.contains(print)) {
            Some(_) if uneven_print(print) => uneven.push(vec![(print.clone(), *n)]),
            Some(i) => kinds[i].push((print.clone(), *n)),
            None => apart.push(vec![(print.clone(), *n)]),
        }
    }
    let matter = apart.len();
    apart.extend(kinds.into_iter().filter(|kind| !kind.is_empty()));
    apart.extend(uneven);
    (apart, matter)
}

/// The reach left after a chance step's outcome of these odds.
fn reach_after(reach: f64, p: f64) -> f64 {
    (((reach + p.log2()) / REACH_GRID).floor() * REACH_GRID).max(0.0)
}

/// The session after a command, answer or outcome the engine offered.
fn after<'a>(s: &Session<'a>, play: impl FnOnce(&mut Session<'a>) -> bool) -> Session<'a> {
    let mut next = s.clone();
    assert!(play(&mut next), "the engine offered it");
    next
}
