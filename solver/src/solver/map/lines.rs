//! The lines (ADR 0010, "The engine is asked") and the range (ADR 0011): from the goal piece
//! down its ways, each way's needs made first, then the way's play proposed to the engine,
//! which decides. A refused play drops the line (ADR 0007). A way whose play leaves its piece
//! short (one Energy of a Retreat Cost of two) is followed by the piece's other ways from
//! there, each way once. A way to a piece the engine works out (the Retreat Cost paid) is
//! played with the card and place the engine found bring it nearer on a copy of the position
//! (`Map::nearer`), and dropped when none does.
//!
//! **The answer is a range** (ADR 0011). A chance step on a play (a draw, the first deck
//! search's `Prizes` chance, a coin flip) ends the line's plays: its outcomes are the draw
//! groups (`chance.rs`), and at each the map is read again from the goal, so no play before a
//! chance step depends on its outcome. The answer is a tree: a **read** of the map at a
//! position is the best of its lines (a line that makes the goal with no chance step, worth 1,
//! or a line ending in a chance step, worth its groups' chances times what each is worth); a
//! group is **open** until valued. The **floor** counts each open group for nothing, the
//! **ceiling** for the most it could give: its own ceiling, the goal's ceiling at the
//! group's position (`ceiling.rs`, the position after its outcome), and a read never more than
//! the goal's ceiling there. A group whose own ceiling is 0 is closed, never valued. **One
//! ranking**: the open groups by the chance of reaching them times the gap there (the group's
//! own ceiling, as nothing else is known of an open group), the top one valued next (a read
//! of the map there). **A read joins the ranking** (#186): each way to the goal is an **open
//! way** until the ranking reaches it, worth nothing to the floor and the read's ceiling to
//! the ceiling, ranked with the groups; on a tie the quickest to check first (`Tie`). A way
//! followed plays its needs and itself as before; a chance step on it has its own ceiling,
//! at the position before the draw. A group or way under a line that can no longer be the
//! best, or under a read whose line is at the read's ceiling, is never taken. It stops when
//! the range is narrower than the width, at the position budget, or with nothing open.

use std::cmp::Ordering;
use std::collections::BinaryHeap;
use std::rc::Rc;

use serde::Serialize;
use ts_rs::TS;

use crate::engine::{ChanceKind, Choice, ChoiceKind, Command, Outcome, Pause, Pick, Put, Session};
use crate::game::queries::abilities_used_this_turn;
use crate::game::state::Pokemon;
use crate::game::{Id, Player, Print};
use crate::solver::Move;

use super::super::key::{Key, Keys};
use super::catalogue::{Action, Source};
use super::chance;
use super::failures::{Failure, Sort};
use super::graph::{At, Candidate, Map, Piece, Unjudged};
use crate::solver::facts::Spot;

/// How many reads of the map lie above a group at most: each read follows a chance step that
/// spends a card or a limit of the turn, so a real line stays far below it. A group deeper is
/// left open.
const MAX_READS: usize = 64;

/// One play of a line: what it is, and the commands and answers that play it.
#[derive(Serialize, TS, Clone, Debug, PartialEq)]
#[ts(export)]
pub struct MapPlay {
    /// The way played, for the dump and the tests ("retreat", "Switch", "Kieran, mode 1").
    pub way: String,
    pub moves: Vec<Move>,
}

/// A line the search tried: its plays, and how it ended.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Tried {
    /// The way the line ends with (`None`: the draw for the turn).
    pub(crate) way: Option<usize>,
    pub(crate) plays: Vec<MapPlay>,
    pub(crate) end: End,
}

/// How a line tried ended.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum End {
    /// The piece it serves holds after it.
    Makes,
    /// Played, the piece still short: the piece's other ways follow.
    Short,
    /// A chance step was on it: its groups are listed as the ranking reaches them, and at
    /// each the map is read again from the goal.
    Chance,
    /// Why the line was dropped.
    Dropped(String),
    /// The way is a case the map doesn't judge yet (ADR 0009, "No silent dead ends"): not
    /// played, and its read counts it toward the ceiling.
    NotJudged(String),
    /// Under a coarse group, the play read a card of these prints, which the group's key counts
    /// together with others (ADR 0012): the group splits by them when the ranking reaches it.
    Split(String),
}

/// A point of a line with no chance step before it: the session there and the plays to it.
#[derive(Clone)]
pub(crate) struct Branch<'c> {
    pub(crate) s: Session<'c>,
    pub(crate) plays: Vec<MapPlay>,
}

/// A line ending in a chance step: its node in the tree (its groups) and the plays before the
/// chanced play.
struct Alt {
    node: usize,
    plays: Vec<MapPlay>,
}

/// What `make` finds for a piece: the line that makes it with no chance step (the fewest
/// plays), to go on from; and every line that ends in a chance step on the way, each an
/// option of its own (its groups' worth is read from the goal).
#[derive(Default)]
struct Made<'c> {
    det: Option<Branch<'c>>,
    alts: Vec<Alt>,
}

impl<'c> Made<'c> {
    /// Keeps `b` as the line to go on from when it has fewer plays (the first on a tie).
    fn offer(&mut self, b: Branch<'c>) {
        if self.det.as_ref().is_none_or(|d| b.plays.len() < d.plays.len()) {
            self.det = Some(b);
        }
    }
}

/// A play proposed and driven: at the player's next command, or at a chance step; or, under
/// a coarse group, stopped where it needs a class the group's key counts together (ADR 0012).
enum Driven<'c> {
    Commands(Box<Session<'c>>, MapPlay),
    Chance(Step<'c>),
    /// The group (its node) and the class it needs kept apart.
    Needs(usize, Vec<Print>, MapPlay),
}

/// A coarse group of a draw or a `Prizes` chance being valued (ADR 0012): what a line under it
/// may read, and what splitting it takes.
struct GroupCtx<'c> {
    /// The group's node, and its id among the coarse groups made (a split group's node gets
    /// new sub-groups, not a new key in place).
    node: usize,
    id: usize,
    /// The coarse group above it on the line, if any: its key keeps apart every class this
    /// one's does (ADR 0012, bottom up).
    above: Option<Rc<GroupCtx<'c>>>,
    key: chance::Coarse,
    /// The group's count of each of the key's classes, and its chance.
    counts: Vec<u32>,
    p: f64,
    /// The cards the chance step decided: every card made by its outcome or after it (an id
    /// at least this: a card drawn, a card made from the deck), and for a `Prizes` chance the
    /// prizes.
    first_new: Id,
    prizes: Vec<Id>,
    /// The chance step, and how the play goes on from each of its groups.
    at: Rc<Session<'c>>,
    way: Option<usize>,
    mode: usize,
    aim: Aim,
    play: MapPlay,
}

impl<'c> GroupCtx<'c> {
    fn decided(&self, id: Id) -> bool {
        id >= self.first_new || self.prizes.contains(&id)
    }

    /// This group and the coarse groups above it, nearest first.
    fn chain(self: &Rc<Self>) -> Vec<Rc<GroupCtx<'c>>> {
        let mut out = vec![Rc::clone(self)];
        while let Some(up) = out.last().and_then(|c| c.above.clone()) {
            out.push(up);
        }
        out
    }
}

/// Something met while the lines were made: a case not judged yet, or the line of `tried` at
/// this index that ended not judged.
enum Met {
    Case(String),
    Tried(usize),
}

/// A line under a coarse group that needs a class the key counts together (ADR 0012): an open
/// item, nothing to the floor and its ceiling to the ceiling. Reached, the group splits by
/// `class`; `None`: by every lookup class (the group's lines closed below its own ceiling,
/// and its members differ in more than the map tells apart by nothing).
struct SplitNeed {
    group: usize,
    class: Option<Vec<Print>>,
}

/// What a play's choices aim at: the Pokémon the engine found (`target`), and the prints
/// wanted for the ways above it (`prints`): a search picks a card of one of them first.
#[derive(Clone, Debug, Default)]
struct Aim {
    target: Option<Id>,
    prints: Vec<Print>,
}

/// A chance step on a play: the session paused at it, its groups (listed as the ranking
/// reaches them), and how the play goes on.
struct Step<'c> {
    at: Rc<Session<'c>>,
    groups: chance::Groups,
    /// The way being played (`None`: the draw for the turn).
    way: Option<usize>,
    mode: usize,
    aim: Aim,
    play: MapPlay,
}

/// A group not valued yet: its outcome and how the play goes on from it.
struct Open<'c> {
    at: Rc<Session<'c>>,
    outcome: Outcome,
    way: Option<usize>,
    mode: usize,
    aim: Aim,
    play: MapPlay,
    /// A group of a `Prizes` chance: its key and its count of each of the key's classes.
    coarse: Option<(chance::Coarse, Vec<u32>)>,
    /// Its own ceiling when already known (a sub-group keeps its group's, ADR 0012).
    cap: Option<f64>,
    /// Its chance among all the chance step's outcomes (its weight is under its group's, for
    /// a sub-group).
    abs: f64,
}

/// A chance step's groups not listed yet (its **unlisted draw groups**, #187): their chance
/// together is the node's weight; nothing to the floor, the goal's ceiling at the chance
/// step's position to the ceiling.
struct Unlisted<'c> {
    groups: chance::Groups,
    at: Rc<Session<'c>>,
    way: Option<usize>,
    mode: usize,
    aim: Aim,
    play: MapPlay,
    /// Whether its ceiling is worked out yet (the step's own, or one position of its own).
    capped: bool,
    /// The sub-groups of a split group keep its own ceiling (ADR 0012): their own, at no cost.
    own_cap: Option<f64>,
    /// The chance of the group they split (1 for a chance step's own groups).
    base: f64,
}

/// A way to the goal not followed yet at a read (an **open way**, #186): the read's position
/// and its place in the goal's ways (`Map::ways_to`).
struct OpenWay<'c> {
    at: Rc<Session<'c>>,
    index: usize,
}

enum Kind<'c> {
    /// The goal holds: worth 1.
    Holds,
    /// A group not valued yet.
    Open(Box<Open<'c>>),
    /// A way not followed yet: nothing to the floor, the read's ceiling to the ceiling.
    OpenWay(OpenWay<'c>),
    /// A chance step's groups not listed yet.
    Unlisted(Box<Unlisted<'c>>),
    /// The chance-weighted sum of its children (a chance step's groups, a group valued).
    Sum(Vec<usize>),
    /// The ways not judged yet at a read: worth nothing to the floor, the most they could
    /// give to the ceiling, and never valued.
    NotJudged,
    /// The best of its children: a read of the map, each child a line.
    Best(Vec<usize>),
    /// A line needing a class its coarse group counts together (ADR 0012).
    Split(Box<SplitNeed>),
}

/// A node of the answer's tree, with its floor and ceiling.
struct Node<'c> {
    parent: Option<usize>,
    /// Its chance under a `Sum` parent (1 under `Best`).
    weight: f64,
    /// The chance of reaching it from the start.
    reach: f64,
    /// The most it can be worth.
    cap: f64,
    lo: f64,
    hi: f64,
    /// The ceiling with the cases not judged yet counted for nothing: what valuing its open
    /// groups could still bring the floor to.
    hv: f64,
    /// The plays from the parent's position to this node's.
    plays: Vec<MapPlay>,
    /// How many reads of the map lie above it.
    depth: usize,
    kind: Kind<'c>,
    /// A coarse group valued (ADR 0012): what the lines under it may read.
    coarse: Option<Rc<GroupCtx<'c>>>,
    /// A coarse group whose members differ in more than the map tells apart by nothing
    /// (`Coarse::fine`): its ceiling is its own, not its lines', until they reach it.
    untrusted: bool,
    /// Its split by every lookup class, once its lines closed below its own ceiling.
    rest: Option<usize>,
}

/// Why the range stopped narrowing. `MapStop` in TS, beside the import's `Stop`.
#[derive(Serialize, TS, Clone, Copy, Debug, PartialEq, Eq)]
#[ts(export, rename = "MapStop")]
pub enum Stop {
    /// Every group that could move the answer was valued: the floor and the ceiling meet.
    Explored,
    /// Every group that could move the answer was valued, and ways the map doesn't judge yet
    /// keep the ceiling above the floor.
    NotJudged,
    /// The range is narrower than the width asked.
    Width,
    /// The position budget is spent.
    Budget,
}

/// Groups left out of the answer, by the line they are on.
#[derive(Serialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LeftOut {
    /// The plays to the chance step, by name ("Gwynn"; "Switch, Draw 4 Supporter").
    pub line: String,
    /// How many of its groups weren't valued.
    pub groups: usize,
    /// How many open ways end it (#186): the line is the plays to the read it is at, then the
    /// way not followed yet.
    pub ways: usize,
    /// The chance of reaching its groups not listed yet (#187), part of `chance`.
    pub unlisted: f64,
    /// The chance of reaching them, summed.
    pub chance: f64,
}

/// An open group's or open way's place in the ranking: the chance of reaching it times its
/// gap, then on a tie what is quickest to check (`Tie`), then the first made.
#[derive(PartialEq)]
struct Ranked(f64, Tie, usize);

/// What is quickest to check, first (#186): an open way before a group; of ways, one that is
/// not a draw (`Way::drawn`), then the fewest needs not holding at the read (none: all hold),
/// then the map's order.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Tie {
    group: bool,
    drawn: bool,
    unmet: usize,
    order: usize,
}

impl Eq for Ranked {}

impl PartialOrd for Ranked {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Ranked {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0
            .total_cmp(&other.0)
            .then(other.1.cmp(&self.1))
            .then(other.2.cmp(&self.2))
    }
}

/// An end where the goal holds: its chance and the plays to it.
type Reached = (f64, Vec<MapPlay>);

/// The classes of a pool's prints the goal's ceiling reads at a position.
pub(crate) type CeilingClasses<'c> = dyn Fn(&Session<'c>, &[Print]) -> Vec<Vec<Print>> + 'c;

/// The answer's range when the search stopped.
pub(crate) struct Range {
    pub(crate) floor: f64,
    pub(crate) ceiling: f64,
    pub(crate) stop: Stop,
    /// The line kept, to its likeliest end where the goal holds.
    pub(crate) line: Vec<MapPlay>,
    pub(crate) left_out: Vec<LeftOut>,
    /// Every way not followed when it stopped, as text for the dump: the plays to its read,
    /// then the way.
    pub(crate) open_ways: Vec<String>,
    /// Each coarse group split (ADR 0012), in order, as text for the dump.
    pub(crate) splits: Vec<String>,
}

thread_local! {
    static PROGRESS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Prints the map's progress to stderr: every 1,000 positions, each ceiling or chance step's
/// outcomes taking over 200 ms, and the read's time and range
/// when it ends. For a by-hand run; the site never turns it on (`Instant` isn't there in the
/// browser).
#[doc(hidden)]
pub fn report_progress(on: bool) {
    PROGRESS.with(|c| c.set(on));
    static WATCHING: std::sync::Once = std::sync::Once::new();
    if on {
        WATCHING.call_once(|| {
            std::thread::spawn(|| {
                loop {
                    std::thread::sleep(std::time::Duration::from_secs(5));
                    let at = WHERE.lock().map(|w| w.clone()).unwrap_or_default();
                    eprintln!(
                        "map watchdog: {} steps; last at: {at}",
                        STEPS.load(std::sync::atomic::Ordering::Relaxed)
                    );
                }
            });
        });
    }
}

/// The last place the read passed (with progress on), for the watchdog.
static WHERE: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
static STEPS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Marks the place the read is at, for the watchdog (with progress on).
pub(crate) fn mark(what: impl FnOnce() -> String) {
    if progressing() {
        STEPS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if let Ok(mut w) = WHERE.lock() {
            *w = what();
        }
    }
}

/// With progress on, the floor and the time are printed each time the positions pass a multiple
/// of this.
const FLOOR_EVERY: u64 = 5_000;

pub(crate) fn progressing() -> bool {
    PROGRESS.with(|c| c.get())
}

thread_local! {
    static COUNT_READS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Counts the map's reads by position (`ReadCounts`), for a by-hand run and the tests; progress
/// on counts them too. Off, nothing is keyed or kept.
#[doc(hidden)]
pub fn count_reads(on: bool) {
    COUNT_READS.with(|c| c.set(on));
}

fn counting_reads() -> bool {
    COUNT_READS.with(|c| c.get()) || progressing()
}

/// How many times the map was read (`Lines::read`, the hole's case once), and at how many
/// distinct positions by the solver's position key (`Keys::position`, cards equal by print).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReadCounts {
    pub reads: u64,
    pub distinct: u64,
    /// Reads at a position with no key, not in `distinct`.
    pub unkeyed: u64,
    /// The reads of the most read positions, the most first (up to 5).
    pub most: Vec<u64>,
}

impl std::fmt::Display for ReadCounts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let most: Vec<String> = self.most.iter().map(u64::to_string).collect();
        write!(
            f,
            "{} reads at {} distinct positions ({} not keyed); the most read: {} times",
            self.reads,
            self.distinct,
            self.unkeyed,
            most.join(", ")
        )
    }
}

/// The range when the positions passed a multiple of `FLOOR_EVERY` (with progress on), and
/// when it stopped.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FloorAt {
    pub positions: u64,
    pub floor: f64,
    pub ceiling: f64,
    /// Since the valuing started (the map's first read).
    pub time: std::time::Duration,
}

/// The reads counted so far, by position key.
struct ReadTally<'c> {
    keys: Keys<'c>,
    by_key: std::collections::HashMap<Key, u64>,
    reads: u64,
    unkeyed: u64,
}

impl<'c> ReadTally<'c> {
    fn counts(&self) -> ReadCounts {
        let mut most: Vec<u64> = self.by_key.values().copied().collect();
        most.sort_unstable_by(|a, b| b.cmp(a));
        most.truncate(5);
        ReadCounts {
            reads: self.reads,
            distinct: self.by_key.len() as u64,
            unkeyed: self.unkeyed,
            most,
        }
    }
}

thread_local! {
    /// The heartbeat's counts: ways played through, copies judged (`Map::nearer`), and when it
    /// last printed.
    static BEAT: std::cell::RefCell<(u64, u64, Option<std::time::Instant>)> =
        const { std::cell::RefCell::new((0, 0, None)) };
}

/// Runs `f`, and when progress is on and it took over 200 ms, prints `what` with the time.
fn timed<T>(what: impl FnOnce(&T) -> String, f: impl FnOnce() -> T) -> T {
    if !progressing() {
        return f();
    }
    let at = std::time::Instant::now();
    let out = f();
    let took = at.elapsed();
    if took.as_millis() > 200 {
        eprintln!("map progress: {} took {} ms", what(&out), took.as_millis());
    }
    out
}

pub(crate) struct Lines<'m, 'c> {
    pub(crate) map: &'m Map,
    pub(crate) player: Player,
    /// Every line tried, in the order tried, for the dump.
    pub(crate) tried: Vec<Tried>,
    /// Positions made so far (each play proposed, each group's own ceiling, each group valued).
    pub(crate) positions: std::cell::Cell<u64>,
    /// The goal's ceiling at a position (`ceiling.rs`); `true`: only where the goal's cards
    /// may be, as anywhere in the turn (`Reacher::ceiling`'s `only_prizes`).
    pub(crate) ceiling: &'m dyn Fn(&Session<'c>, bool) -> f64,
    /// Whether an open group gets its own ceiling (#178); off, it counts 1, as before.
    pub(crate) group_ceilings: bool,
    /// Of `positions`, those made for the groups' own ceilings (each group's outcome called).
    pub(crate) ceiling_positions: std::cell::Cell<u64>,
    /// Of `positions`, the groups listed (#187).
    pub(crate) listing_positions: u64,
    /// How many groups were closed by an own ceiling of 0.
    pub(crate) closed: usize,
    /// Each case met that the map doesn't judge yet, once, in the order met (after `range`:
    /// only those met in a valuing still in the answer).
    pub(crate) not_judged: Vec<String>,
    /// For each of `not_judged` and each line of `tried` that ends not judged, the coarse group
    /// it was met under (its node and its `GroupCtx::id`): a group's split drops the valuing.
    met_under: Vec<(Met, Option<(usize, usize)>)>,
    /// How many coarse groups were made, for their ids.
    groups_made: usize,
    /// How many times a case not judged yet was met.
    hits: usize,
    /// The decklist has a card with an effect the catalogue can't read (a hole, ADR 0009
    /// pillar 8), not yet counted: the first read (the root) counts it toward its ceiling.
    hole: bool,
    /// The choices met by `drive` that the way doesn't settle (`settled`), by way, until the
    /// caller records them (`record_unsettled`).
    unsettled: std::cell::RefCell<Vec<(usize, ChoiceKind)>>,
    /// The prints the ways being made are judged by (`Map::nearer`), innermost last: a search
    /// for one of their needs picks one of them first.
    wanted: Vec<Print>,
    nodes: Vec<Node<'c>>,
    ranking: BinaryHeap<Ranked>,
    /// At each read, the chance steps of the lines kept so far, by their moves: the same step
    /// reached through another way is one line, kept once.
    seen: std::collections::HashMap<usize, Vec<Vec<Vec<Move>>>>,
    /// The classes of a pool's prints the goal's ceiling reads at a position (ADR 0012, a
    /// `Prizes` chance's first key).
    ceiling_classes: &'m CeilingClasses<'c>,
    /// The coarse group the lines being made are under, if any.
    ctx: Option<Rc<GroupCtx<'c>>>,
    /// Each coarse group split (ADR 0012), as text for the dump.
    splits: Vec<String>,
    /// The reads by position, when counted (`count_reads`).
    reads: Option<ReadTally<'c>>,
    /// The range over the positions, with progress on.
    pub(crate) floors: Vec<FloorAt>,
}

impl<'m, 'c> Lines<'m, 'c> {
    pub(crate) fn new(
        map: &'m Map,
        player: Player,
        ceiling: &'m dyn Fn(&Session<'c>, bool) -> f64,
        ceiling_classes: &'m CeilingClasses<'c>,
        group_ceilings: bool,
    ) -> Self {
        Lines {
            map,
            player,
            tried: Vec::new(),
            positions: std::cell::Cell::new(0),
            ceiling,
            group_ceilings,
            ceiling_positions: std::cell::Cell::new(0),
            listing_positions: 0,
            closed: 0,
            not_judged: Vec::new(),
            met_under: Vec::new(),
            groups_made: 0,
            hits: 0,
            hole: !map.catalogue.unread.is_empty(),
            unsettled: std::cell::RefCell::new(Vec::new()),
            wanted: Vec::new(),
            nodes: Vec::new(),
            ranking: BinaryHeap::new(),
            seen: std::collections::HashMap::new(),
            ceiling_classes,
            ctx: None,
            splits: Vec::new(),
            reads: None,
            floors: Vec::new(),
        }
    }

    /// The reads counted (`count_reads`), if they were.
    pub(crate) fn read_counts(&self) -> Option<ReadCounts> {
        self.reads.as_ref().map(ReadTally::counts)
    }

    /// Counts a read at `s`, when reads are counted.
    fn note_read(&mut self, s: &Session<'c>) {
        if !counting_reads() {
            return;
        }
        let tally = self.reads.get_or_insert_with(|| ReadTally {
            keys: Keys::new(s.card_data()),
            by_key: std::collections::HashMap::new(),
            reads: 0,
            unkeyed: 0,
        });
        tally.reads += 1;
        match tally.keys.position(s, self.player) {
            Some(key) => *tally.by_key.entry(key).or_insert(0) += 1,
            None => tally.unkeyed += 1,
        }
    }

    /// Counts a way played through (or a copy judged), and every 2 s prints the counts, the
    /// positions, the pieces being made (outermost first) and the way being played with the
    /// plays before it.
    fn beat(&self, way: usize, start: &Branch<'c>, above: &[usize], copy: bool) {
        BEAT.with(|b| {
            let mut b = b.borrow_mut();
            if copy {
                b.1 += 1;
            } else {
                b.0 += 1;
            }
            let cards = start.s.card_data();
            mark(|| {
                let pieces: Vec<String> = above.iter().map(|p| format!("p{p}")).collect();
                let plays: Vec<&str> = start.plays.iter().map(|p| p.way.as_str()).collect();
                format!(
                    "{} w{way} {} after [{}], making [{}]",
                    if copy { "judging on a copy" } else { "playing through" },
                    self.map.way_name(way, cards),
                    plays.join(", "),
                    pieces.join(" > ")
                )
            });
            let now = std::time::Instant::now();
            let last = *b.2.get_or_insert(now);
            if now.duration_since(last).as_secs() < 2 {
                return;
            }
            b.2 = Some(now);
            let pieces: Vec<String> = above.iter().map(|p| format!("p{p}")).collect();
            let plays: Vec<&str> = start.plays.iter().map(|p| p.way.as_str()).collect();
            eprintln!(
                "map beat: {} ways played through, {} copies judged, {} positions, {} lines tried; making [{}], playing w{way} {} after [{}]",
                b.0,
                b.1,
                self.positions.get(),
                self.tried.len(),
                pieces.join(" > "),
                self.map.way_name(way, cards),
                plays.join(", ")
            );
        });
    }

    fn count(&self, n: usize) {
        let before = self.positions.get();
        let after = before.saturating_add(n as u64);
        self.positions.set(after);
        if progressing() && before / 1_000 != after / 1_000 {
            eprintln!(
                "map progress: {after} positions, {} lines tried, {} nodes, {} open groups ranked",
                self.tried.len(),
                self.nodes.len(),
                self.ranking.len()
            );
        }
    }

    /// The range from `s`: the map read there, then the open groups valued in the ranking's
    /// order until the range is narrower than `width`, the positions pass `max_positions`, or
    /// nothing that could move the answer is left open.
    pub(crate) fn range(&mut self, s: &Session<'c>, width: f64, max_positions: u64) -> Range {
        let started = progressing().then(std::time::Instant::now);
        let root = self.read(s);
        self.settle(0, None);
        if let Some(at) = started {
            let r = &self.nodes[root];
            eprintln!(
                "map progress: read done in {} ms, {} positions, {} lines tried, range {:.4}% to {:.4}% (open groups up to {:.4}%)",
                at.elapsed().as_millis(),
                self.positions.get(),
                self.tried.len(),
                r.lo * 100.0,
                r.hi * 100.0,
                r.hv * 100.0
            );
        }
        let mut printed = self.positions.get() / FLOOR_EVERY;
        let stop = loop {
            let r = &self.nodes[root];
            if let Some(at) = started
                && self.positions.get() / FLOOR_EVERY != printed
            {
                printed = self.positions.get() / FLOOR_EVERY;
                let f = FloorAt {
                    positions: self.positions.get(),
                    floor: r.lo,
                    ceiling: r.hi,
                    time: at.elapsed(),
                };
                eprintln!(
                    "map floor: {} positions, floor {:.4}%, ceiling {:.4}%, {} ms",
                    f.positions,
                    f.floor * 100.0,
                    f.ceiling * 100.0,
                    f.time.as_millis()
                );
                self.floors.push(f);
            }
            if r.hi <= r.lo {
                break Stop::Explored;
            }
            // Valuing narrows only the part of the range open groups give: a case not judged
            // yet keeps the rest open whatever is valued.
            if r.hv <= r.lo {
                break Stop::NotJudged;
            }
            if r.hv - r.lo < width {
                break Stop::Width;
            }
            if self.positions.get() >= max_positions {
                break Stop::Budget;
            }
            let Some(next) = self.next_open() else {
                break Stop::NotJudged;
            };
            match self.nodes[next].kind {
                Kind::OpenWay(_) => self.follow(next),
                Kind::Unlisted(_) => self.list(next),
                Kind::Split(_) => self.split(next),
                _ => self.value_group(next),
            }
        };
        self.forget_dropped();
        let (floor, ceiling) = self.exact(root);
        if let Some(at) = started {
            let f = FloorAt {
                positions: self.positions.get(),
                floor,
                ceiling,
                time: at.elapsed(),
            };
            eprintln!(
                "map floor: {} positions, floor {:.4}%, ceiling {:.4}%, {} ms, stopped ({stop:?})",
                f.positions,
                f.floor * 100.0,
                f.ceiling * 100.0,
                f.time.as_millis()
            );
            self.floors.push(f);
            if let Some(reads) = self.read_counts() {
                eprintln!("map reads: {reads}");
            }
        }
        let line = {
            let ends = self.ends(root);
            let mut best: Option<&(f64, Vec<MapPlay>)> = None;
            for e in &ends {
                if best.is_none_or(|b| e.0 > b.0 + 1e-12) {
                    best = Some(e);
                }
            }
            best.map(|b| b.1.clone()).unwrap_or_default()
        };
        Range {
            floor,
            ceiling,
            stop,
            line,
            left_out: if matches!(stop, Stop::Explored | Stop::NotJudged) {
                Vec::new()
            } else {
                self.left_out()
            },
            open_ways: self.open_ways(s),
            splits: std::mem::take(&mut self.splits),
        }
    }

    fn add(&mut self, plays: Vec<MapPlay>, weight: f64, kind: Kind<'c>) -> usize {
        self.nodes.push(Node {
            parent: None,
            weight,
            reach: 0.0,
            cap: 1.0,
            lo: 0.0,
            hi: 1.0,
            hv: 1.0,
            plays,
            depth: 0,
            kind,
            coarse: None,
            untrusted: false,
            rest: None,
        });
        self.nodes.len() - 1
    }

    /// A node over `children`, each made its child.
    fn over(&mut self, kind: Kind<'c>, cap: f64) -> usize {
        let n = self.add(Vec::new(), 1.0, kind);
        self.nodes[n].cap = cap;
        let children = match &self.nodes[n].kind {
            Kind::Sum(c) | Kind::Best(c) => c.clone(),
            _ => Vec::new(),
        };
        for c in children {
            self.nodes[c].parent = Some(n);
        }
        n
    }

    /// A chance step, under one `Sum`: its groups all unlisted until the ranking reaches them
    /// (#187; the ceiling of the unlisted is worked out by `settle`, once the read has kept
    /// the line, or is the step's own).
    fn chance_node(&mut self, step: Step<'c>) -> usize {
        let unlisted = Unlisted {
            groups: step.groups,
            at: step.at,
            way: step.way,
            mode: step.mode,
            aim: step.aim,
            play: step.play,
            capped: false,
            own_cap: None,
            base: 1.0,
        };
        let child = self.add(Vec::new(), 1.0, Kind::Unlisted(Box::new(unlisted)));
        self.over(Kind::Sum(vec![child]), 1.0)
    }

    /// Lists the likeliest group of unlisted node `n` not listed yet (one position): an open
    /// group beside the rest, still unlisted, under the chance step's `Sum`. Both go back into
    /// the ranking, so how many groups get listed is however many the ranking reaches (#189).
    fn list(&mut self, n: usize) {
        let Kind::Unlisted(mut u) = std::mem::replace(&mut self.nodes[n].kind, Kind::Sum(Vec::new())) else {
            return;
        };
        let step = self.nodes[n]
            .parent
            .expect("unlisted groups are under their chance step");
        let cap = self.nodes[n].cap;
        if let Kind::Sum(c) = &mut self.nodes[step].kind {
            c.retain(|&c| c != n);
        }
        self.nodes[n].parent = None;
        let from = self.nodes.len();
        let group = timed(
            |_: &Option<_>| "listing a group of a chance step".to_string(),
            || u.groups.next_counted(),
        );
        let mut children = Vec::new();
        if let Some((outcome, p, counts)) = group {
            self.count(1);
            self.listing_positions += 1;
            let open = Open {
                at: Rc::clone(&u.at),
                outcome,
                way: u.way,
                mode: u.mode,
                aim: u.aim.clone(),
                play: u.play.clone(),
                coarse: u.groups.coarse.clone().map(|k| (k, counts)),
                cap: u.own_cap,
                abs: p * u.base,
            };
            children.push(self.add(Vec::new(), p, Kind::Open(Box::new(open))));
        }
        if !u.groups.exhausted() {
            let weight = u.groups.unlisted();
            let rest = self.add(Vec::new(), weight, Kind::Unlisted(u));
            self.nodes[rest].cap = cap;
            children.push(rest);
        }
        for &c in &children {
            self.nodes[c].parent = Some(step);
        }
        if let Kind::Sum(c) = &mut self.nodes[step].kind {
            c.extend(children);
        }
        self.settle(from, Some(step));
    }

    /// A group's own ceiling: the goal's ceiling at the position after its outcome (one
    /// position), the whole ceiling at the player's commands, else only where the goal's cards
    /// may be (mid-effect, the card being played is in no zone the rest reads). 1 when the
    /// rule is off or the outcome is refused (valuing drops it).
    fn group_ceiling(&self, at: &Session<'c>, outcome: &Outcome) -> f64 {
        if !self.group_ceilings {
            return 1.0;
        }
        self.count(1);
        self.ceiling_positions.set(self.ceiling_positions.get() + 1);
        let mut s = at.clone();
        if s.call(outcome.clone()).is_err() {
            return 1.0;
        }
        let mine = matches!(s.pause(), Pause::Commands(p) if *p == self.player);
        timed(|c| format!("a ceiling ({c})"), || (self.ceiling)(&s, !mine))
    }

    /// Reads the map at `s` from the goal: a `Best` of its lines (made now, their chance steps'
    /// groups open), or at a chance step of the player's own (the draw for the turn when the
    /// analysis starts before it), a `Sum` of its groups.
    ///
    /// The first read, the root, counts a hole of the decklist as a case not judged yet: any
    /// line may pass through the card the map can't read, so its ceiling is the goal's ceiling
    /// there (#180). Every read below the root is within it, so the root alone counts it.
    fn read(&mut self, s: &Session<'c>) -> usize {
        if std::mem::take(&mut self.hole) {
            let read = self.read(s);
            if matches!(self.nodes[read].kind, Kind::Best(_)) {
                // Beside the read's lines, under the read's own ceiling.
                let case = self.add(Vec::new(), 1.0, Kind::NotJudged);
                self.nodes[case].parent = Some(read);
                if let Kind::Best(c) = &mut self.nodes[read].kind {
                    c.push(case);
                }
                self.nodes[read].cap = timed(|c| format!("a ceiling ({c})"), || (self.ceiling)(s, false));
                return read;
            }
            // A chance step at the root (the draw for the turn): the case beside its groups.
            let case = self.add(Vec::new(), 1.0, Kind::NotJudged);
            let mine = matches!(s.pause(), Pause::Commands(p) if *p == self.player);
            let cap = timed(|c| format!("a ceiling ({c})"), || (self.ceiling)(s, !mine));
            return self.over(Kind::Best(vec![read, case]), cap);
        }
        self.note_read(s);
        if let Pause::Chance(chance) = s.pause().clone() {
            let Some(groups) = self.groups(s, &chance) else {
                self.tried.push(Tried {
                    way: None,
                    plays: Vec::new(),
                    end: End::Dropped("a chance step the map doesn't value".into()),
                });
                return self.over(Kind::Best(Vec::new()), 0.0);
            };
            return self.chance_node(Step {
                at: Rc::new(s.clone()),
                groups,
                way: None,
                mode: 0,
                aim: Aim::default(),
                play: MapPlay {
                    way: "the draw".into(),
                    moves: Vec::new(),
                },
            });
        }
        if self.map.pieces[self.map.root].holds(s, self.player) {
            let holds = self.add(Vec::new(), 1.0, Kind::Holds);
            return self.over(Kind::Best(vec![holds]), 1.0);
        }
        // Each way to the goal is open until the ranking reaches it (#186), but one dead for
        // the turn here (a need that is a limit of the turn, spent: no play this turn makes it
        // again) is never opened: following it could only drop it.
        let ways: Vec<usize> = (0..self.map.ways_to[self.map.root].len())
            .filter(|&index| {
                let way = self.map.ways_to[self.map.root][index];
                !self.map.dead_for_the_turn(way, s, self.player)
            })
            .collect();
        if ways.is_empty() {
            return self.over(Kind::Best(Vec::new()), 0.0);
        }
        let cap = timed(|c| format!("a ceiling ({c})"), || (self.ceiling)(s, false));
        let at = Rc::new(s.clone());
        let children = ways
            .into_iter()
            .map(|index| {
                let open = OpenWay {
                    at: Rc::clone(&at),
                    index,
                };
                let n = self.add(Vec::new(), 1.0, Kind::OpenWay(open));
                self.nodes[n].cap = cap;
                n
            })
            .collect();
        self.over(Kind::Best(children), cap)
    }

    /// Follows open way `n` from its read's position: the way played, its needs made first,
    /// and where it leaves the goal short, the goal's ways after it in the map's order (as
    /// `ways_after`). Its lines join the read's: a line that makes the goal, the lines ending in
    /// a chance step (one already kept at the read through another way is dropped), each with
    /// its own ceiling at the position before the draw (one position), and a case not judged
    /// yet met on the way.
    fn follow(&mut self, n: usize) {
        let Kind::OpenWay(open) = std::mem::replace(&mut self.nodes[n].kind, Kind::Sum(Vec::new())) else {
            return;
        };
        let read = self.nodes[n].parent.expect("an open way is under its read");
        if let Kind::Best(c) = &mut self.nodes[read].kind {
            c.retain(|&c| c != n);
        }
        self.nodes[n].parent = None;
        let root = self.map.root;
        let way = self.map.ways_to[root][open.index];
        let from = self.nodes.len();
        let hits = self.hits;
        self.ctx = self.coarse_above(read);
        let start = Branch {
            s: (*open.at).clone(),
            plays: Vec::new(),
        };
        let mut above = vec![root];
        let made = timed(
            |m: &Made| format!("following w{way} ({} alternatives)", m.alts.len()),
            || {
                let mut made = Made::default();
                let (end, alts) = self.through(way, &start, &mut above);
                made.alts.extend(alts);
                match end {
                    Some((b, true)) => made.offer(b),
                    Some((b, false)) => {
                        let more = self.ways_after(root, &b, open.index + 1, &mut above);
                        made.alts.extend(more.alts);
                        if let Some(d) = more.det {
                            made.offer(d);
                        }
                    }
                    None => {}
                }
                made
            },
        );
        self.ctx = None;
        let mut children = Vec::new();
        if let Some(end) = made.det {
            children.push(self.add(end.plays, 1.0, Kind::Holds));
        }
        let has_case = match &self.nodes[read].kind {
            Kind::Best(c) => c.iter().any(|&c| matches!(self.nodes[c].kind, Kind::NotJudged)),
            _ => false,
        };
        if self.hits > hits && !has_case {
            children.push(self.add(Vec::new(), 1.0, Kind::NotJudged));
        }
        // The same chance step reached through several pieces is one line: kept once.
        // Compared by their moves: two ways may name one play ("attach an Energy" of Enriching
        // Energy and its attach trigger).
        for alt in made.alts {
            let step = match &self.nodes[alt.node].kind {
                Kind::Sum(c) => c.first().and_then(|&c| match &self.nodes[c].kind {
                    Kind::Open(open) => Some((open.play.moves.clone(), Rc::clone(&open.at))),
                    Kind::Unlisted(u) => Some((u.play.moves.clone(), Rc::clone(&u.at))),
                    _ => None,
                }),
                _ => None,
            };
            let mut key: Vec<Vec<Move>> = alt.plays.iter().map(|p| p.moves.clone()).collect();
            key.extend(step.as_ref().map(|(m, _)| m.clone()));
            let seen = self.seen.entry(read).or_default();
            if seen.contains(&key) {
                // Never valued: its groups leave the tree.
                if let Kind::Sum(c) = std::mem::replace(&mut self.nodes[alt.node].kind, Kind::Sum(Vec::new()))
                {
                    for c in c {
                        self.nodes[c].kind = Kind::Sum(Vec::new());
                    }
                }
                continue;
            }
            seen.push(key);
            self.nodes[alt.node].plays = alt.plays;
            if let Some((_, at)) = step {
                self.step_ceiling(alt.node, &at);
            }
            // A line needing a split: the ceiling at its read.
            if matches!(self.nodes[alt.node].kind, Kind::Split(_)) {
                self.nodes[alt.node].cap = self.nodes[read].cap;
            }
            children.push(alt.node);
        }
        for &c in &children {
            self.nodes[c].parent = Some(read);
        }
        if let Kind::Best(c) = &mut self.nodes[read].kind {
            c.extend(children);
        }
        self.settle(from, Some(read));
    }

    /// The ceiling of a chance step's unlisted groups (#187): the goal's ceiling at the chance
    /// step's position (one position), by the rule of a group's own ceiling; 1 when the rule
    /// is off.
    fn unlisted_ceiling(&self, at: &Session<'c>) -> f64 {
        if !self.group_ceilings {
            return 1.0;
        }
        self.count(1);
        self.ceiling_positions.set(self.ceiling_positions.get() + 1);
        let mine = matches!(at.pause(), Pause::Commands(p) if *p == self.player);
        timed(|c| format!("a ceiling ({c})"), || (self.ceiling)(at, !mine))
    }

    /// A chance step's own ceiling (#186): the goal's ceiling at the position before the draw
    /// (one position), by the rule of a group's own ceiling. At 0 its groups are closed.
    fn step_ceiling(&mut self, step: usize, at: &Session<'c>) {
        if !self.group_ceilings {
            return;
        }
        self.count(1);
        self.ceiling_positions.set(self.ceiling_positions.get() + 1);
        let mine = matches!(at.pause(), Pause::Commands(p) if *p == self.player);
        let cap = timed(|c| format!("a ceiling ({c})"), || (self.ceiling)(at, !mine));
        self.nodes[step].cap = cap.max(0.0);
        let Kind::Sum(c) = &self.nodes[step].kind else {
            return;
        };
        for c in c.clone() {
            // Its unlisted groups count the step's ceiling: the same position.
            if let Kind::Unlisted(u) = &mut self.nodes[c].kind {
                u.capped = true;
                self.nodes[c].cap = cap.max(0.0);
            }
            if cap <= 0.0 && matches!(self.nodes[c].kind, Kind::Open(_) | Kind::Unlisted(_)) {
                self.closed += 1;
                self.nodes[c].kind = Kind::Sum(Vec::new());
            }
        }
    }

    /// Works out the floor and ceiling of the nodes made from index `from` on (children before
    /// parents), their reach and depth from their parents, puts their open groups in the
    /// ranking, then carries the change up from `changed` (an older node whose children they
    /// are).
    fn settle(&mut self, from: usize, changed: Option<usize>) {
        // Each new open group's own ceiling; a group whose ceiling is 0 is closed (worth 0, never
        // valued). Groups of a line the read didn't keep are no longer open here.
        for n in from..self.nodes.len() {
            let cap = match &self.nodes[n].kind {
                Kind::Open(open) => match open.cap {
                    Some(cap) => cap,
                    None => self.group_ceiling(&open.at, &open.outcome),
                },
                Kind::Unlisted(u) if !u.capped => match u.own_cap {
                    Some(cap) => cap,
                    None => self.unlisted_ceiling(&u.at),
                },
                _ => continue,
            };
            if let Kind::Unlisted(u) = &mut self.nodes[n].kind {
                u.capped = true;
            }
            if cap <= 0.0 {
                self.closed += 1;
                self.nodes[n].kind = Kind::Sum(Vec::new());
            }
            self.nodes[n].cap = cap.max(0.0);
        }
        for n in from..self.nodes.len() {
            let (lo, hi, hv) = self.worth(n);
            self.nodes[n].lo = lo;
            self.nodes[n].hi = hi;
            self.nodes[n].hv = hv;
        }
        for n in (from..self.nodes.len()).rev() {
            let Some(p) = self.nodes[n].parent else {
                self.nodes[n].reach = 1.0;
                continue;
            };
            let (reach, depth) = (self.nodes[p].reach, self.nodes[p].depth);
            let under_sum = matches!(self.nodes[p].kind, Kind::Sum(_));
            let read = matches!(self.nodes[n].kind, Kind::Best(_));
            let node = &mut self.nodes[n];
            node.reach = if under_sum { reach * node.weight } else { reach };
            node.depth = depth + usize::from(read);
        }
        for n in from..self.nodes.len() {
            let node = &self.nodes[n];
            if node.depth >= MAX_READS {
                continue;
            }
            let tie = match &node.kind {
                Kind::Open(_) | Kind::Unlisted(_) | Kind::Split(_) => Tie {
                    group: true,
                    drawn: false,
                    unmet: 0,
                    order: 0,
                },
                Kind::OpenWay(open) => {
                    let way = &self.map.ways[self.map.ways_to[self.map.root][open.index]];
                    Tie {
                        group: false,
                        drawn: way.drawn,
                        unmet: way
                            .needs
                            .iter()
                            .filter(|&&need| !self.map.pieces[need].holds(&open.at, self.player))
                            .count(),
                        order: open.index,
                    }
                }
                _ => continue,
            };
            // Unlisted groups rank by the most one listing can bring: their likeliest group's
            // chance times their ceiling (all of them together would always come before any
            // group listed from them).
            let reach = match &node.kind {
                Kind::Unlisted(u) => {
                    let step = node.parent.map_or(1.0, |p| self.nodes[p].reach);
                    step * u.groups.likeliest_unlisted()
                }
                _ => node.reach,
            };
            self.ranking.push(Ranked(reach * (node.hi - node.lo), tie, n));
        }
        let mut at = changed;
        while let Some(n) = at {
            let (lo, hi, hv) = self.worth(n);
            self.untrusted_closed(n, lo);
            let node = &mut self.nodes[n];
            if lo == node.lo && hi == node.hi && hv == node.hv {
                break;
            }
            node.lo = lo;
            node.hi = hi;
            node.hv = hv;
            at = node.parent;
        }
    }

    /// A node's floor, ceiling, and ceiling with the cases not judged counted for nothing,
    /// from its children's.
    fn worth(&self, n: usize) -> (f64, f64, f64) {
        let node = &self.nodes[n];
        let (lo, hi, hv) = match &node.kind {
            Kind::Holds => (1.0, 1.0, 1.0),
            Kind::Open(_) | Kind::OpenWay(_) | Kind::Unlisted(_) | Kind::Split(_) => (0.0, 1.0, 1.0),
            Kind::NotJudged => (0.0, 1.0, 0.0),
            Kind::Sum(c) => c.iter().fold((0.0, 0.0, 0.0), |(lo, hi, hv), &c| {
                let c = &self.nodes[c];
                (lo + c.weight * c.lo, hi + c.weight * c.hi, hv + c.weight * c.hv)
            }),
            Kind::Best(c) => c.iter().fold((0.0, 0.0, 0.0), |(lo, hi, hv), &c| {
                let c = &self.nodes[c];
                (f64::max(lo, c.lo), f64::max(hi, c.hi), f64::max(hv, c.hv))
            }),
        };
        // A coarse group's lines hold for every member only as a floor: its ceiling is its own
        // until they reach it (ADR 0012).
        let (hi, hv) = if node.untrusted { (1.0, 1.0) } else { (hi, hv) };
        (lo, hi.min(node.cap).max(lo), hv.min(node.cap).max(lo))
    }

    /// The ceiling of `n`'s children alone with the cases not judged yet counted for nothing
    /// (an untrusted group's lines: what valuing them could still bring).
    fn children_hv(&self, n: usize) -> f64 {
        match &self.nodes[n].kind {
            Kind::Sum(c) => c.iter().map(|&c| self.nodes[c].weight * self.nodes[c].hv).sum(),
            Kind::Best(c) => c.iter().map(|&c| self.nodes[c].hv).fold(0.0, f64::max),
            _ => 1.0,
        }
    }

    /// An untrusted coarse group whose lines closed below its own ceiling (`lo`, its floor):
    /// a line its representative hand couldn't make may still be made in another member, so
    /// the group's split by every lookup class becomes an open item (ADR 0012, "in the worst
    /// case it ends with exactly them").
    fn untrusted_closed(&mut self, n: usize, lo: f64) {
        let node = &self.nodes[n];
        if !node.untrusted || node.rest.is_some() || node.coarse.is_none() {
            return;
        }
        if self.children_hv(n) > lo + 1e-12 || lo >= node.cap - 1e-12 {
            return;
        }
        let item = self.add(
            Vec::new(),
            1.0,
            Kind::Split(Box::new(SplitNeed {
                group: n,
                class: None,
            })),
        );
        // Under the group for `matters`, but not one of its children: no part of its sum.
        let (cap, reach, depth) = (self.nodes[n].cap, self.nodes[n].reach, self.nodes[n].depth);
        let item_node = &mut self.nodes[item];
        item_node.parent = Some(n);
        item_node.cap = cap;
        item_node.hi = cap;
        item_node.hv = cap;
        item_node.reach = reach;
        item_node.depth = depth;
        self.nodes[n].rest = Some(item);
        let tie = Tie {
            group: true,
            drawn: false,
            unmet: 0,
            order: 0,
        };
        self.ranking.push(Ranked(reach * (cap - lo), tie, item));
    }

    /// The floor and ceiling of `n` worked out again from its leaves, in order, so the answer
    /// doesn't carry the rounding of the updates.
    fn exact(&self, n: usize) -> (f64, f64) {
        let node = &self.nodes[n];
        let (lo, hi) = match &node.kind {
            Kind::Holds => (1.0, 1.0),
            Kind::Open(_) | Kind::OpenWay(_) | Kind::Unlisted(_) | Kind::NotJudged | Kind::Split(_) => {
                (0.0, 1.0)
            }
            Kind::Sum(c) => c.iter().fold((0.0, 0.0), |(lo, hi), &c| {
                let (l, h) = self.exact(c);
                let w = self.nodes[c].weight;
                (lo + w * l, hi + w * h)
            }),
            Kind::Best(c) => c.iter().fold((0.0, 0.0), |(lo, hi), &c| {
                let (l, h) = self.exact(c);
                (f64::max(lo, l), f64::max(hi, h))
            }),
        };
        let hi = if node.untrusted { 1.0 } else { hi };
        (lo, hi.min(node.cap).max(lo))
    }

    /// Whether valuing open group `n` could still move the answer: not when the groups of a
    /// line above it can't bring it past the best line of its read (a case not judged yet
    /// above it counts for nothing here: valuing doesn't change it).
    fn matters(&self, n: usize) -> bool {
        let mut at = n;
        while let Some(p) = self.nodes[at].parent {
            if matches!(self.nodes[p].kind, Kind::Best(_)) && self.nodes[at].hv <= self.nodes[p].lo + 1e-15 {
                return false;
            }
            at = p;
        }
        true
    }

    /// The top of the ranking that could still move the answer.
    fn next_open(&mut self) -> Option<usize> {
        while let Some(Ranked(_, _, n)) = self.ranking.pop() {
            if matches!(
                self.nodes[n].kind,
                Kind::Open(_) | Kind::OpenWay(_) | Kind::Unlisted(_) | Kind::Split(_)
            ) && self.matters(n)
            {
                return Some(n);
            }
        }
        None
    }

    /// Values open group `n`: its outcome called, the rest of the play driven, and the map read
    /// again from the goal where the player's next command is (a further chance step on the
    /// play is a `Sum` of open groups).
    fn value_group(&mut self, n: usize) {
        let Kind::Open(open) = std::mem::replace(&mut self.nodes[n].kind, Kind::Sum(Vec::new())) else {
            return;
        };
        let Open {
            at,
            outcome,
            way,
            mode,
            aim,
            mut play,
            coarse,
            cap: _,
            abs,
        } = *open;
        self.count(1);
        let from = self.nodes.len();
        let mut s = (*at).clone();
        let mut unsettled = false;
        let first_new = s.next_card_id();
        let called = s.call(outcome.clone());
        // A coarse group of a draw or a `Prizes` chance: the lines under it read against its
        // key (ADR 0012).
        self.ctx = match coarse {
            Some((key, counts)) if called.is_ok() => {
                self.nodes[n].untrusted = !key.fine();
                let prizes = match at.pause() {
                    Pause::Chance(c) if matches!(c.kind, ChanceKind::Prizes { .. }) => {
                        s.state().players[self.player as usize].prizes.clone()
                    }
                    _ => Vec::new(),
                };
                self.groups_made += 1;
                let ctx = Rc::new(GroupCtx {
                    node: n,
                    id: self.groups_made,
                    above: self.coarse_above(n),
                    key,
                    counts,
                    p: abs,
                    first_new,
                    prizes,
                    at: Rc::clone(&at),
                    way,
                    mode,
                    aim: aim.clone(),
                    play: play.clone(),
                });
                self.nodes[n].coarse = Some(Rc::clone(&ctx));
                Some(ctx)
            }
            _ => self.coarse_above(n),
        };
        let children = match called {
            Err(reason) => {
                let failure = Failure::Outcome(reason);
                if self.refused(&s, way, vec![play.clone()], &failure) {
                    unsettled = true;
                } else {
                    self.tried.push(Tried {
                        way,
                        plays: vec![play],
                        end: End::Dropped(failure.describe()),
                    });
                }
                Vec::new()
            }
            Ok(()) => {
                play.moves.push(Move::Chance { outcome });
                let driven = match way {
                    Some(way) => self.drive(way, s, play, mode, aim),
                    None => Ok(Driven::Commands(Box::new(s), play)),
                };
                unsettled = self.record_unsettled(&at);
                match driven {
                    Ok(Driven::Commands(at, play)) => {
                        let r = self.read(&at);
                        self.nodes[r].plays = vec![play];
                        vec![r]
                    }
                    Ok(Driven::Chance(step)) => {
                        let sum = self.chance_node(step);
                        let Kind::Sum(c) =
                            std::mem::replace(&mut self.nodes[sum].kind, Kind::Sum(Vec::new()))
                        else {
                            unreachable!()
                        };
                        c
                    }
                    Ok(Driven::Needs(group, class, play)) => {
                        let split = self.split_need(group, class, &play, way);
                        self.nodes[split].cap = self.nodes[n].cap;
                        vec![split]
                    }
                    Err((play, failure)) => {
                        let plays: Vec<MapPlay> = play.into_iter().collect();
                        if self.refused(&at, way, plays.clone(), &failure) {
                            unsettled = true;
                        } else {
                            self.tried.push(Tried {
                                way,
                                plays,
                                end: End::Dropped(failure.describe()),
                            });
                        }
                        Vec::new()
                    }
                }
            }
        };
        self.ctx = None;
        // A choice the way doesn't settle on the rest of the play: the play goes on with the
        // map's answer, and the case sits beside it, as at a read.
        let children = if unsettled {
            let played = self.over(Kind::Sum(children), 1.0);
            let case = self.add(Vec::new(), 1.0, Kind::NotJudged);
            self.nodes[n].kind = Kind::Best(vec![played, case]);
            vec![played, case]
        } else {
            self.nodes[n].kind = Kind::Sum(children.clone());
            children
        };
        for &c in &children {
            self.nodes[c].parent = Some(n);
        }
        self.settle(from, Some(n));
    }

    /// The ends of `n` where the goal holds, each with its chance and the plays to it: at a
    /// read, those of its best line (the highest floor, then the fewest plays to its likeliest
    /// end, then the first).
    fn ends(&self, n: usize) -> Vec<(f64, Vec<MapPlay>)> {
        let under = |c: usize, ends: Vec<(f64, Vec<MapPlay>)>, w: f64| {
            ends.into_iter()
                .map(|(p, plays)| {
                    let mut all = self.nodes[c].plays.clone();
                    all.extend(plays);
                    (w * p, all)
                })
                .collect::<Vec<_>>()
        };
        match &self.nodes[n].kind {
            Kind::Holds => vec![(1.0, Vec::new())],
            Kind::Open(_) | Kind::OpenWay(_) | Kind::Unlisted(_) | Kind::NotJudged | Kind::Split(_) => {
                Vec::new()
            }
            Kind::Sum(c) => c
                .iter()
                .flat_map(|&c| under(c, self.ends(c), self.nodes[c].weight))
                .collect(),
            Kind::Best(c) => {
                let mut best: Option<(f64, Vec<Reached>)> = None;
                for &c in c {
                    let ends = under(c, self.ends(c), 1.0);
                    let lo = self.nodes[c].lo;
                    let plays = |ends: &[(f64, Vec<MapPlay>)]| {
                        let mut top: Option<&(f64, Vec<MapPlay>)> = None;
                        for e in ends {
                            if top.is_none_or(|t| e.0 > t.0 + 1e-12) {
                                top = Some(e);
                            }
                        }
                        top.map_or(usize::MAX, |t| t.1.len())
                    };
                    let better = match &best {
                        None => !ends.is_empty(),
                        Some((b, be)) => {
                            lo > b + 1e-12 || (lo > b - 1e-12 && !ends.is_empty() && plays(&ends) < plays(be))
                        }
                    };
                    if better {
                        best = Some((lo, ends));
                    }
                }
                best.map(|(_, e)| e).unwrap_or_default()
            }
        }
    }

    /// The plays from the start to node `n`'s position, by name.
    fn names_to(&self, n: usize) -> Vec<String> {
        let mut names = Vec::new();
        let mut at = n;
        loop {
            for p in self.nodes[at].plays.iter().rev() {
                names.push(p.way.clone());
            }
            match self.nodes[at].parent {
                Some(p) => at = p,
                None => break,
            }
        }
        names.reverse();
        names
    }

    /// The open groups and open ways that could still move the answer, by the line they are
    /// on, the likeliest first.
    fn left_out(&self) -> Vec<LeftOut> {
        let mut out: Vec<LeftOut> = Vec::new();
        for (n, node) in self.nodes.iter().enumerate() {
            let (last, way) = match &node.kind {
                Kind::Open(open) => (open.play.way.clone(), false),
                Kind::Unlisted(u) => (u.play.way.clone(), false),
                Kind::Split(_) => ("its group split".to_string(), false),
                Kind::OpenWay(open) => {
                    let way = self.map.ways_to[self.map.root][open.index];
                    (self.map.way_name(way, open.at.card_data()), true)
                }
                _ => continue,
            };
            if !self.matters(n) {
                continue;
            }
            let mut names = self.names_to(n);
            names.push(last);
            let line = names.join(", ");
            let unlisted = matches!(node.kind, Kind::Unlisted(_));
            let (groups, ways) = match (way, unlisted) {
                (true, _) => (0, 1),
                (false, true) => (0, 0),
                (false, false) => (1, 0),
            };
            let unlisted = if unlisted { node.reach } else { 0.0 };
            match out.iter_mut().find(|l| l.line == line) {
                Some(l) => {
                    l.groups += groups;
                    l.ways += ways;
                    l.unlisted += unlisted;
                    l.chance += node.reach;
                }
                None => out.push(LeftOut {
                    line,
                    groups,
                    ways,
                    unlisted,
                    chance: node.reach,
                }),
            }
        }
        out.sort_by(|a, b| b.chance.total_cmp(&a.chance));
        out
    }

    /// Every way not followed yet, as text: the plays to its read, then the way.
    fn open_ways(&self, s: &Session<'c>) -> Vec<String> {
        let cards = s.card_data();
        let mut out = Vec::new();
        for (n, node) in self.nodes.iter().enumerate() {
            let Kind::OpenWay(open) = &node.kind else {
                continue;
            };
            let way = self.map.ways_to[self.map.root][open.index];
            let plays = self.names_to(n);
            let after = if plays.is_empty() {
                "at the node".to_string()
            } else {
                format!("after {}", plays.join(", "))
            };
            out.push(format!("w{way} {} {after}", self.map.way_name(way, cards)));
        }
        out
    }

    /// What makes `piece` from `s`: the line with no chance step and the fewest plays, and
    /// every line ending in a chance step. A piece that holds is made with no play.
    fn make(&mut self, piece: usize, s: &Session<'c>, above: &mut Vec<usize>) -> Made<'c> {
        let start = Branch {
            s: s.clone(),
            plays: Vec::new(),
        };
        if self.map.pieces[piece].holds(s, self.player) {
            return Made {
                det: Some(start),
                alts: Vec::new(),
            };
        }
        if self.map.above(piece, above) {
            return Made::default();
        }
        above.push(piece);
        let made = self.ways_after(piece, &start, 0, above);
        above.pop();
        made
    }

    /// Each way to `piece` from the `from`th on, played from `start`: where it makes the piece
    /// the line is made; where it leaves it short, the ways after it in the map's order follow
    /// (each set of ways tried once, in that order).
    fn ways_after(
        &mut self,
        piece: usize,
        start: &Branch<'c>,
        from: usize,
        above: &mut Vec<usize>,
    ) -> Made<'c> {
        let mut out = Made::default();
        let ways = self.map.ways_to[piece].clone();
        for (i, &way) in ways.iter().enumerate().skip(from) {
            let (end, alts) = self.through(way, start, above);
            out.alts.extend(alts);
            match end {
                Some((b, true)) => out.offer(b),
                Some((b, false)) => {
                    let more = self.ways_after(piece, &b, i + 1, above);
                    out.alts.extend(more.alts);
                    if let Some(d) = more.det {
                        out.offer(d);
                    }
                }
                None => {}
            }
        }
        out
    }

    /// The way played from `start` (`through_needs`). A way to a piece judged by the engine
    /// whose moved need doesn't hold yet is judged first by the card's print from any zone
    /// (`Map::nearer`, ADR 0009, "The same card by every route"): dropped when no card brings
    /// the piece nearer, else the print found is wanted while its needs are made, so a search
    /// for them picks it first.
    fn through(
        &mut self,
        way: usize,
        start: &Branch<'c>,
        above: &mut Vec<usize>,
    ) -> (Option<(Branch<'c>, bool)>, Vec<Alt>) {
        if progressing() {
            self.beat(way, start, above, false);
        }
        let w = &self.map.ways[way];
        let serves = w.serves;
        let unmet = w
            .moved
            .is_some_and(|m| !self.map.pieces[m].holds(&start.s, self.player));
        if w.unjudged.is_some() || !unmet || !self.map.pieces[serves].judged_by_engine() {
            return self.through_needs(way, start, above);
        }
        if progressing() {
            self.beat(way, start, above, true);
        }
        match self.map.nearer(way, &start.s, self.player, true) {
            Ok(Some((candidate, _))) => {
                let print = candidate.print(&start.s).map(Print::from);
                let pushed = print.is_some();
                self.wanted.extend(print);
                let out = self.through_needs(way, start, above);
                if pushed {
                    self.wanted.pop();
                }
                out
            }
            Ok(None) => {
                self.tried.push(Tried {
                    way: Some(way),
                    plays: Vec::new(),
                    end: End::Dropped(format!(
                        "on a copy with any print of the player's moved by the way, p{serves} is no nearer"
                    )),
                });
                (None, Vec::new())
            }
            Err(case) => {
                self.not_judged(&start.s, way, Vec::new(), serves, &case);
                (None, Vec::new())
            }
        }
    }

    /// The way played from `start`, its needs made first (each by its line with no chance
    /// step): the end, with whether the piece it serves holds there; and the lines that end in
    /// a chance step on the way (a need's, or the play's own).
    fn through_needs(
        &mut self,
        way: usize,
        start: &Branch<'c>,
        above: &mut Vec<usize>,
    ) -> (Option<(Branch<'c>, bool)>, Vec<Alt>) {
        let w = &self.map.ways[way];
        let needs = w.needs.clone();
        let serves = w.serves;
        let base = start.plays.len();
        let mut alts = Vec::new();
        if let Some(case) = w.unjudged.clone() {
            self.not_judged(&start.s, way, Vec::new(), serves, &case);
            return (None, alts);
        }
        let mut b = start.clone();
        for &need in &needs {
            if self.map.pieces[need].not_grown().is_some() && !self.map.pieces[need].holds(&b.s, self.player)
            {
                self.not_judged(&b.s, way, b.plays[base..].to_vec(), need, &Unjudged::NotGrown);
                return (None, alts);
            }
            let made = self.make(need, &b.s, above);
            let none = made.alts.is_empty();
            for alt in made.alts {
                let mut plays = b.plays.clone();
                plays.extend(alt.plays);
                alts.push(Alt {
                    node: alt.node,
                    plays,
                });
            }
            match made.det {
                Some(end) => {
                    b.plays.extend(end.plays);
                    b.s = end.s;
                }
                None => {
                    if none {
                        self.tried.push(Tried {
                            way: Some(way),
                            plays: b.plays[base..].to_vec(),
                            end: End::Dropped(format!("no line makes p{need}")),
                        });
                    }
                    return (None, alts);
                }
            }
        }
        let drop = |lines: &mut Self, plays: &[MapPlay], why: String| {
            lines.tried.push(Tried {
                way: Some(way),
                plays: plays[base..].to_vec(),
                end: End::Dropped(why),
            });
        };
        // A later need's line may have undone an earlier one: that end is dropped.
        if let Some(&lost) = needs
            .iter()
            .find(|&&n| !self.map.pieces[n].holds(&b.s, self.player))
        {
            drop(self, &b.plays, format!("p{lost} no longer holds"));
            return (None, alts);
        }
        let chosen = if self.map.pieces[serves].judged_by_engine() {
            match self.map.nearer(way, &b.s, self.player, false) {
                Ok(Some(chosen)) => Some(chosen),
                Ok(None) => {
                    let why = format!("on a copy with the way's moves made, p{serves} is no nearer");
                    drop(self, &b.plays, why);
                    return (None, alts);
                }
                Err(case) => {
                    self.not_judged(&b.s, way, b.plays[base..].to_vec(), serves, &case);
                    return (None, alts);
                }
            }
        } else {
            None
        };
        let played = self.play(way, chosen, &b.s);
        self.record_unsettled(&b.s);
        match played {
            Ok(Driven::Commands(at, play)) => {
                let at = *at;
                let mut plays = b.plays.clone();
                plays.push(play);
                let holds = self.map.pieces[serves].holds(&at, self.player);
                self.tried.push(Tried {
                    way: Some(way),
                    plays: plays[base..].to_vec(),
                    end: if holds { End::Makes } else { End::Short },
                });
                (Some((Branch { s: at, plays }, holds)), alts)
            }
            Ok(Driven::Chance(step)) => {
                let mut plays = b.plays[base..].to_vec();
                plays.push(step.play.clone());
                self.tried.push(Tried {
                    way: Some(way),
                    plays,
                    end: End::Chance,
                });
                let node = self.chance_node(step);
                alts.push(Alt { node, plays: b.plays });
                (None, alts)
            }
            Ok(Driven::Needs(group, class, play)) => {
                let node = self.split_need(group, class, &play, Some(way));
                alts.push(Alt { node, plays: b.plays });
                (None, alts)
            }
            Err((play, failure)) => {
                let mut plays = b.plays.clone();
                plays.extend(play);
                if !self.refused(&b.s, Some(way), plays[base..].to_vec(), &failure) {
                    drop(self, &plays, failure.describe());
                }
                (None, alts)
            }
        }
    }

    /// A line under coarse group `group` that needs `class` kept apart: an open item
    /// (`Kind::Split`) whose plays end with `play`, the play that needs it.
    fn split_need(&mut self, group: usize, class: Vec<Print>, play: &MapPlay, way: Option<usize>) -> usize {
        self.tried.push(Tried {
            way,
            plays: vec![play.clone()],
            end: End::Split(class.join(", ")),
        });
        let need = self.add(
            vec![play.clone()],
            1.0,
            Kind::Split(Box::new(SplitNeed {
                group,
                class: Some(class),
            })),
        );
        self.nodes[need].cap = self.nodes[group].cap;
        need
    }

    /// The coarse group at or above node `n`, if any.
    fn coarse_above(&self, n: usize) -> Option<Rc<GroupCtx<'c>>> {
        let mut at = Some(n);
        while let Some(i) = at {
            if let Some(ctx) = &self.nodes[i].coarse {
                return Some(Rc::clone(ctx));
            }
            at = self.nodes[i].parent;
        }
        None
    }

    /// Splits the coarse group a `Split` item names (ADR 0012): by the class its line needs,
    /// or by every lookup class. A coarse group above it on the line that counts one of the
    /// new key's parts together with other cards splits first, by those parts (a group's key
    /// holds every class a chance step below it keeps apart, bottom up): the step below is
    /// made again under its sub-groups, and splits when its lines reach the need again. The
    /// group's valuing so far is dropped (its positions stay counted); its sub-groups are
    /// listed one at a time as the ranking reaches them, each keeping the group's own ceiling
    /// at no cost.
    fn split(&mut self, item: usize) {
        let Kind::Split(need) = std::mem::replace(&mut self.nodes[item].kind, Kind::Sum(Vec::new())) else {
            return;
        };
        let g = need.group;
        let Some(ctx) = self.nodes[g].coarse.clone() else {
            return;
        };
        let finer = match &need.class {
            Some(class) => ctx.key.split(class),
            None => ctx.key.split_all(),
        };
        if finer == ctx.key {
            // Nothing left to split by: never reached, a split always cuts a part.
            return;
        }
        // The farthest group above that needs a part of the new key kept apart splits first.
        // One part's count is what the deck's size leaves (the rest, else the last part kept
        // apart: the other cards when split by every lookup class), so it isn't a need.
        let counted = if finer.rest().is_empty() {
            finer.apart.len().saturating_sub(1)
        } else {
            finer.apart.len()
        };
        for up in ctx.chain().iter().skip(1).rev() {
            let needs: Vec<Vec<Print>> = finer.apart[..counted]
                .iter()
                .filter_map(|part| up.key.later_needs(part))
                .collect();
            if !needs.is_empty() {
                let key = needs.iter().fold(up.key.clone(), |key, class| key.split(class));
                let names: Vec<String> = needs.iter().map(|c| c.join(", ")).collect();
                let why = format!(
                    "by {}, which the chance step of {} below it keeps apart",
                    names.join("; "),
                    ctx.play.way
                );
                self.split_group(up.node, key, why);
                return;
            }
        }
        let why = match &need.class {
            Some(class) => format!("by {}", class.join(", ")),
            None => "by every lookup class: its lines closed below its own ceiling".to_string(),
        };
        self.split_group(g, finer, why);
    }

    /// Splits coarse group `g` into its sub-groups by `finer`, a split of its key (`why`, for
    /// the dump).
    fn split_group(&mut self, g: usize, finer: chance::Coarse, why: String) {
        let Some(ctx) = self.nodes[g].coarse.take() else {
            return;
        };
        self.splits
            .push(format!("a group of {}'s chance step, {why}", ctx.play.way));
        let old = std::mem::replace(&mut self.nodes[g].kind, Kind::Sum(Vec::new()));
        self.drop_kind(old);
        if let Some(rest) = self.nodes[g].rest.take() {
            self.nodes[rest].kind = Kind::Sum(Vec::new());
        }
        self.nodes[g].untrusted = false;
        let Pause::Chance(chance) = ctx.at.pause().clone() else {
            unreachable!("a coarse group's step is a chance step");
        };
        let groups = chance::split_groups(&chance, &ctx.key, &ctx.counts, ctx.p, finer);
        let cap = self.nodes[g].cap;
        let from = self.nodes.len();
        let unlisted = Unlisted {
            groups,
            at: Rc::clone(&ctx.at),
            way: ctx.way,
            mode: ctx.mode,
            aim: ctx.aim.clone(),
            play: ctx.play.clone(),
            capped: true,
            own_cap: Some(cap),
            base: ctx.p,
        };
        let u = self.add(Vec::new(), 1.0, Kind::Unlisted(Box::new(unlisted)));
        self.nodes[u].cap = cap;
        self.nodes[u].parent = Some(g);
        self.nodes[g].kind = Kind::Sum(vec![u]);
        self.settle(from, Some(g));
    }

    /// Drops a subtree: every node under it leaves the ranking and the answer.
    fn drop_kind(&mut self, kind: Kind<'c>) {
        let children = match kind {
            Kind::Sum(c) | Kind::Best(c) => c,
            _ => Vec::new(),
        };
        for c in children {
            let kind = std::mem::replace(&mut self.nodes[c].kind, Kind::Sum(Vec::new()));
            self.nodes[c].coarse = None;
            if let Some(rest) = self.nodes[c].rest.take() {
                self.nodes[rest].kind = Kind::Sum(Vec::new());
            }
            self.drop_kind(kind);
        }
    }

    /// Notes a case the map doesn't judge yet, met on the way `way` (about piece `piece`): the
    /// line is not played, and the read it is met in counts it toward the ceiling.
    fn not_judged(&mut self, s: &Session, way: usize, plays: Vec<MapPlay>, piece: usize, case: &Unjudged) {
        let cards = s.card_data();
        let text = format!(
            "{} → p{}: {}",
            self.map.way_name(way, cards),
            self.map.ways[way].serves,
            case.describe(&self.map.pieces[piece], cards)
        );
        self.hits += 1;
        self.met(Met::Case(text.clone()));
        self.met(Met::Tried(self.tried.len()));
        self.tried.push(Tried {
            way: Some(way),
            plays,
            end: End::NotJudged(text),
        });
    }

    /// A play of way `way` (`None`: the draw for the turn) that can't be made, with every need
    /// of the way holding, sorted by its reason (`Failure::sort`): for a need of the play the
    /// map doesn't read, a case not judged yet, noted as `not_judged` does (#198); whether it
    /// is one. Another card's effect, or a reason no play the map proposes can meet, drops the
    /// line (the caller's).
    fn refused(&mut self, s: &Session, way: Option<usize>, plays: Vec<MapPlay>, failure: &Failure) -> bool {
        if failure.sort() != Sort::NeedOfPlay {
            return false;
        }
        let case = Unjudged::Refused(failure.clone());
        match way {
            Some(way) => self.not_judged(s, way, plays, self.map.ways[way].serves, &case),
            None => {
                let text = format!(
                    "the draw → p{root}: {}",
                    case.describe(&self.map.pieces[self.map.root], s.card_data()),
                    root = self.map.root
                );
                self.hits += 1;
                self.met(Met::Case(text.clone()));
                self.met(Met::Tried(self.tried.len()));
                self.tried.push(Tried {
                    way: None,
                    plays,
                    end: End::NotJudged(text),
                });
            }
        }
        true
    }

    /// Notes what was met under the current coarse group, if any.
    fn met(&mut self, what: Met) {
        let under = self.ctx.as_ref().map(|c| (c.node, c.id));
        self.met_under.push((what, under));
    }

    /// After the search: the cases not judged met only in a valuing a split dropped are not
    /// the answer's (its group was valued again by its sub-groups); their lines say so.
    fn forget_dropped(&mut self) {
        let live = |under: &Option<(usize, usize)>| {
            under.is_none_or(|(node, id)| self.nodes[node].coarse.as_ref().is_some_and(|c| c.id == id))
        };
        let mut cases = Vec::new();
        let mut dead = Vec::new();
        for (what, under) in &self.met_under {
            match what {
                Met::Case(text) if live(under) && !cases.contains(text) => cases.push(text.clone()),
                Met::Tried(i) if !live(under) => dead.push(*i),
                _ => {}
            }
        }
        for i in dead {
            if let End::NotJudged(text) = &self.tried[i].end {
                self.tried[i].end = End::Dropped(format!("its group split, a case met before: {text}"));
            }
        }
        self.not_judged = cases;
    }

    /// Records the choices `drive` met that the way doesn't settle: each a case not judged yet,
    /// counted toward the ceiling of the read it is met in, the line still played with the
    /// map's answer. Whether there was one.
    fn record_unsettled(&mut self, s: &Session) -> bool {
        let met = std::mem::take(&mut *self.unsettled.borrow_mut());
        for &(way, kind) in &met {
            let cards = s.card_data();
            let serves = self.map.ways[way].serves;
            let text = format!(
                "{} → p{serves}: {}",
                self.map.way_name(way, cards),
                Unjudged::Unsettled(kind).describe(&self.map.pieces[serves], cards)
            );
            self.hits += 1;
            self.met(Met::Case(text));
        }
        !met.is_empty()
    }

    /// Proposes the way's play to the engine from `s` and answers its choices (`drive`); with
    /// `chosen` (a way to a piece judged by the engine), the card or print and the place the
    /// engine found. A refused command drops the line.
    fn play(
        &self,
        way: usize,
        chosen: Option<(Candidate, Put)>,
        s: &Session<'c>,
    ) -> Result<Driven<'c>, (Option<MapPlay>, Failure)> {
        let w = &self.map.ways[way];
        let entry = &self.map.catalogue.entries[w.entry];
        let cards = s.card_data();
        let mut label = self.map.way_name(way, cards);
        let piece = |i: Option<usize>| i.map(|i| &self.map.pieces[i]);
        let moved = piece(w.moved);
        let served = &self.map.pieces[w.serves];
        let state = s.state();
        let me = &state.players[self.player as usize];
        let passes = |p: Option<&Piece>, id: Id| {
            p.and_then(Piece::group)
                .is_some_and(|g| state.print_of(id).is_some_and(|print| g.passes(cards, print)))
        };
        let top_passes = |p: Option<&Piece>, pk: &&Pokemon| pk.stack.last().is_some_and(|&id| passes(p, id));
        let in_hand = |p: Option<&Piece>| match &chosen {
            Some((Candidate::Card(card), _)) => Ok(*card),
            Some((Candidate::Print(print), _)) => me
                .hand
                .iter()
                .copied()
                .find(|&id| state.print_of(id) == Some(print.as_str()))
                .ok_or((None, Failure::NotInHand)),
            None => me
                .hand
                .iter()
                .copied()
                .find(|&id| passes(p, id))
                .ok_or((None, Failure::NotInHand)),
        };
        let target = match &chosen {
            Some((_, Put::Onto(b) | Put::Evolved(b))) => Some(*b),
            Some((Candidate::Card(b), Put::Active | Put::Out(_))) => Some(*b),
            _ => None,
        };
        let mut prints = self.wanted.clone();
        if let Some((Candidate::Print(print), _)) = &chosen {
            prints.push(print.clone());
        }
        let aim = Aim { target, prints };
        let refused = |why: Failure| (None, why);
        let command = match &entry.source {
            Source::Action(Action::Retreat) => {
                // Into the Benched Pokémon the way takes from, or any when it serves another
                // piece (Energy discarded for the cost).
                let to = me
                    .bench
                    .iter()
                    .find(|pk| !matches!(moved, Some(Piece::Pokemon { .. })) || top_passes(moved, pk))
                    .map(|pk| pk.stack[0])
                    .ok_or_else(|| refused(Failure::NoBenchedPokemon))?;
                Command::Retreat { to }
            }
            Source::Action(Action::Attach) => {
                let card = in_hand(moved)?;
                let onto = match (target, served) {
                    (Some(b), _) => Some(b),
                    (None, Piece::Attached { to: At::Bench, .. }) => me.bench.first().map(|pk| pk.stack[0]),
                    (None, _) => me.active.as_ref().map(|pk| pk.stack[0]),
                }
                .ok_or_else(|| refused(Failure::NoPokemonToAttachTo))?;
                Command::AttachEnergy { card, onto }
            }
            Source::Action(Action::Bench) => Command::PlayBasic {
                card: in_hand(moved)?,
            },
            Source::Action(Action::Evolve) => {
                let card = in_hand(moved)?;
                let onto_piece = piece(w.onto);
                let at = if w.to == Spot::Active {
                    At::Active
                } else {
                    At::Bench
                };
                let onto = target
                    .or_else(|| {
                        me.active
                            .iter()
                            .filter(|_| at == At::Active)
                            .chain(me.bench.iter().filter(|_| at == At::Bench))
                            .find(|pk| top_passes(onto_piece, pk))
                            .map(|pk| pk.stack[0])
                    })
                    .ok_or_else(|| refused(Failure::NoPokemonToEvolve))?;
                Command::Evolve { card, onto }
            }
            Source::Action(Action::Tool | Action::Stadium) => {
                let card = in_hand(moved)?;
                if let Some(name) = state.print_of(card).and_then(|p| cards.of_print(p)) {
                    label = name.name.clone();
                }
                Command::PlayCard { card }
            }
            Source::Trainer(print) => {
                let card = me
                    .hand
                    .iter()
                    .copied()
                    .find(|&id| state.print_of(id) == Some(print.as_str()))
                    .ok_or_else(|| refused(Failure::NotInHand))?;
                Command::PlayCard { card }
            }
            Source::Ability {
                print,
                triggered: false,
            } => {
                // One of the print that hasn't used its Ability this turn, else the first.
                let used = abilities_used_this_turn(state);
                let of_print: Vec<Id> = me
                    .active
                    .iter()
                    .chain(&me.bench)
                    .filter(|pk| {
                        pk.stack
                            .last()
                            .is_some_and(|&id| state.print_of(id) == Some(print.as_str()))
                    })
                    .map(|pk| pk.stack[0])
                    .collect();
                let pokemon = of_print
                    .iter()
                    .find(|id| !used.contains(id))
                    .or(of_print.first())
                    .copied()
                    .ok_or_else(|| refused(Failure::NotInPlay))?;
                Command::UseAbility { pokemon }
            }
            // Fired by the turn's attachment of the card from the hand, onto the Active.
            // The Stadium in play, used.
            Source::Stadium(print) => {
                if !state
                    .stadium
                    .iter()
                    .any(|&id| state.print_of(id) == Some(print.as_str()))
                {
                    return Err(refused(Failure::NotTheStadium));
                }
                Command::UseStadium
            }
            Source::AttachTrigger(print) => {
                let card = me
                    .hand
                    .iter()
                    .copied()
                    .find(|&id| state.print_of(id) == Some(print.as_str()))
                    .ok_or_else(|| refused(Failure::NotInHand))?;
                let onto = target
                    .or_else(|| me.active.as_ref().map(|pk| pk.stack[0]))
                    .ok_or_else(|| refused(Failure::NoPokemonToAttachTo))?;
                // The engine makes the attachment whether or not the trigger fires: a trigger
                // it would skip there is the play not made.
                if !s.attach_trigger_fires(self.player, card, onto) {
                    return Err(refused(Failure::TriggerSkipped));
                }
                Command::AttachEnergy { card, onto }
            }
            // Never reached: such a way is not judged yet (`Unjudged::Triggered`).
            Source::Ability { triggered: true, .. } => {
                return Err(refused(Failure::FiresOnItsOwn));
            }
        };
        let play = MapPlay {
            way: label,
            moves: vec![Move::Command {
                command: command.clone(),
            }],
        };
        self.count(1);
        let mut at = s.clone();
        if let Err(reason) = at.submit(command) {
            return Err((None, Failure::Command(reason)));
        }
        self.drive(way, at, play, 0, aim)
    }

    /// Answers the play's choices until the player's next command: a mode by the entry's
    /// (`mode` of them used so far); a Pokémon or an attached card by the pieces the way takes
    /// from and serves (`fits`); a search's card by the piece it takes from; a discard by the
    /// piece it serves when that is the discard pile, else the cards the lookup knows least;
    /// any other by its first allowed answer. That answer is only right where the way settles
    /// the choice (`settled`, M6c 22): a choice with more than one allowed answer that the
    /// way's pieces don't settle is still answered so, but noted (`unsettled`) as a case not
    /// judged yet, never a fact. A chance step of the player's (a draw, the first search's
    /// `Prizes` chance) or a coin flip stops it: its groups (`chance::outcomes`) are valued in
    /// the ranking's order, the play going on from each. A refused answer drops the line. A
    /// search picks a card of `aim`'s prints first.
    fn drive(
        &self,
        way: usize,
        mut s: Session<'c>,
        mut play: MapPlay,
        mut mode: usize,
        aim: Aim,
    ) -> Result<Driven<'c>, (Option<MapPlay>, Failure)> {
        let target = aim.target;
        let w = &self.map.ways[way];
        let entry = &self.map.catalogue.entries[w.entry];
        let piece = |i: Option<usize>| i.map(|i| &self.map.pieces[i]);
        let moved = piece(w.moved);
        let served = &self.map.pieces[w.serves];
        loop {
            mark(|| {
                let mut p = format!("{:?}", s.pause());
                p.truncate(400);
                format!("driving w{way} ({} plays so far): {p}", play.moves.len())
            });
            let choice = match s.pause().clone() {
                Pause::Commands(p) if p == self.player => {
                    if let Some((group, class)) = self.read_needs(&s) {
                        return Ok(Driven::Needs(group, class, play));
                    }
                    return Ok(Driven::Commands(Box::new(s), play));
                }
                Pause::Choice(choice) if choice.player == self.player => choice,
                Pause::Chance(chance) => {
                    let Some(groups) = self.groups(&s, &chance) else {
                        return Err((Some(play), Failure::ChanceNotValued));
                    };
                    if let Some((group, class)) = self.later_needs(&groups) {
                        return Ok(Driven::Needs(group, class, play));
                    }
                    return Ok(Driven::Chance(Step {
                        at: Rc::new(s),
                        groups,
                        way: Some(way),
                        mode,
                        aim,
                        play,
                    }));
                }
                other => return Err((Some(play), Failure::Stopped(format!("{other:?}")))),
            };
            // One allowed answer: nothing for the way to decide.
            if let Some(picks) = choice.only_answer() {
                if let Err(reason) = s.answer(&picks) {
                    return Err((Some(play), Failure::Answer(reason)));
                }
                play.moves.push(Move::Choice { picks });
                continue;
            }
            let passes = |p: Option<&Piece>, pick: &Pick| self.passes(&s, p, pick);
            // The answer, and of its picks those the way's own pieces ask for (none: the
            // answer is the map's fixed one).
            let (picks, asked): (Vec<Pick>, Vec<Pick>) = match choice.kind {
                ChoiceKind::Mode => match entry.modes.get(mode) {
                    Some(&m) if choice.offers(&Pick::Count(m)) => {
                        mode += 1;
                        (vec![Pick::Count(m)], vec![Pick::Count(m)])
                    }
                    _ => return Err((Some(play), Failure::ModeNotOffered)),
                },
                ChoiceKind::Benched | ChoiceKind::Promote | ChoiceKind::InPlay | ChoiceKind::Attached => {
                    let wanted = choice
                        .options
                        .iter()
                        .find(|pick| self.fits(&s, choice.kind, pick, moved, served, w.to, target));
                    match wanted {
                        Some(pick) => (vec![pick.clone()], vec![pick.clone()]),
                        None => (vec![choice.options[0].clone()], Vec::new()),
                    }
                }
                ChoiceKind::Search if matches!(moved, Some(Piece::InDeck(_) | Piece::InDiscard(_))) => {
                    let picks =
                        self.picked(&s, &choice, moved, choice.min.max(1).min(choice.max), &aim.prints);
                    let asked = picks.iter().filter(|p| passes(moved, p)).cloned().collect();
                    (picks, asked)
                }
                ChoiceKind::Discard | ChoiceKind::RetreatCost if choice.only.is_empty() => {
                    // The way's own card when its move ends in the discard pile.
                    let wanted = if matches!(served, Piece::InDiscard(_)) || w.to == Spot::Discard {
                        moved
                    } else {
                        None
                    };
                    let mut picks = self.picked(&s, &choice, wanted, choice.min, &[]);
                    // The card the engine found on the copy, first.
                    if let Some(t) = target
                        && choice.offers(&Pick::Card(t))
                        && !picks.contains(&Pick::Card(t))
                        && !picks.is_empty()
                    {
                        picks[0] = Pick::Card(t);
                    }
                    let asked = picks.iter().filter(|p| passes(wanted, p)).cloned().collect();
                    (picks, asked)
                }
                ChoiceKind::RetreatCost if matches!(served, Piece::InDiscard(_)) => {
                    let set = choice
                        .only
                        .iter()
                        .find(|set| set.iter().any(|p| passes(moved, p)))
                        .unwrap_or(&choice.only[0])
                        .clone();
                    let asked = set.iter().filter(|p| passes(moved, p)).cloned().collect();
                    (set, asked)
                }
                _ => match choice.only.first() {
                    Some(set) => (set.clone(), Vec::new()),
                    None => (
                        choice.options.iter().take(choice.min as usize).cloned().collect(),
                        Vec::new(),
                    ),
                },
            };
            if !settled(&s, &choice, &asked) {
                self.unsettled.borrow_mut().push((way, choice.kind));
            }
            if let Err(reason) = s.answer(&picks) {
                return Err((Some(play), Failure::Answer(reason)));
            }
            play.moves.push(Move::Choice { picks });
        }
    }

    /// A chance step's groups as the map values them (`chance::coarse_groups`).
    fn groups(&self, s: &Session<'c>, chance: &crate::engine::Chance) -> Option<chance::Groups> {
        chance::coarse_groups(self.map, s, chance, self.player, &|prints: &[Print]| {
            (self.ceiling_classes)(s, prints)
        })
    }

    /// Under coarse groups, the group (nearest first) and the class a command just played
    /// needs kept apart (ADR 0012): a card it read (`Session::reads`, the engine's report)
    /// that the group's chance step decided and whose print its key counts with another
    /// lookup class.
    fn read_needs(&self, s: &Session<'c>) -> Option<(usize, Vec<Print>)> {
        let state = s.state();
        let reads = s.reads();
        self.ctx.as_ref()?.chain().iter().find_map(|ctx| {
            reads
                .iter()
                .filter(|&&id| ctx.decided(id))
                .filter_map(|&id| state.print_of(id))
                .find_map(|print| ctx.key.read_needs(print))
                .map(|class| (ctx.node, class))
        })
    }

    /// Under coarse groups, the group (nearest first) and the class a later chance step needs
    /// kept apart (ADR 0012): one of the step's classes, the rest aside (its count is what
    /// the deck's size leaves).
    fn later_needs(&self, groups: &chance::Groups) -> Option<(usize, Vec<Print>)> {
        let classes = groups.classes();
        let counted = classes.len().saturating_sub(1);
        self.ctx.as_ref()?.chain().iter().find_map(|ctx| {
            classes[..counted].iter().find_map(|class| {
                let prints: Vec<Print> = class.iter().map(|(p, _)| p.clone()).collect();
                ctx.key.later_needs(&prints).map(|c| (ctx.node, c))
            })
        })
    }

    /// `count` of the choice's options (at least its minimum, at most its maximum): first
    /// those passing `wanted`'s cards, of those first a card of one of `prints` (the prints the
    /// ways above are judged by), then those the lookup knows least (the fewest ways it is,
    /// then the fewest pieces met).
    fn picked(
        &self,
        s: &Session,
        choice: &Choice,
        wanted: Option<&Piece>,
        count: u32,
        prints: &[Print],
    ) -> Vec<Pick> {
        let state = s.state();
        let cards = s.card_data();
        let print = |pick: &Pick| match pick {
            Pick::Card(id) => state.print_of(*id).map(str::to_string),
            Pick::Print(p) => Some(p.clone()),
            _ => None,
        };
        let group = wanted.and_then(Piece::group);
        let rank = |pick: &Pick| {
            let p = print(pick);
            let passes = match (&group, &p) {
                (Some(g), Some(p)) => g.passes(cards, p),
                _ => false,
            };
            // The ways it is first, then the pieces it meets: a card that is a way is kept.
            let aimed = p.as_ref().is_some_and(|p| prints.contains(p));
            let known = p
                .and_then(|p| self.map.lookup.get(&p))
                .map_or((0, 0), |l| (l.is.len(), l.meets.len()));
            (!passes, !aimed, known)
        };
        let mut options: Vec<(usize, &Pick)> = choice.options.iter().enumerate().collect();
        options.sort_by_key(|(i, pick)| (rank(pick), *i));
        let count = count.max(choice.min).min(choice.max) as usize;
        if group.is_some() && options.first().is_none_or(|(_, pick)| rank(pick).0) {
            // Nothing passes: only the minimum.
            return options
                .into_iter()
                .take(choice.min as usize)
                .map(|(_, p)| p.clone())
                .collect();
        }
        options.into_iter().take(count).map(|(_, p)| p.clone()).collect()
    }

    /// Whether a pick is a card of `piece`'s group.
    fn passes(&self, s: &Session, piece: Option<&Piece>, pick: &Pick) -> bool {
        let state = s.state();
        let print = match pick {
            Pick::Card(id) => state.print_of(*id),
            Pick::Print(p) => Some(p.as_str()),
            _ => None,
        };
        match (piece.and_then(Piece::group), print) {
            (Some(g), Some(p)) => g.passes(s.card_data(), p),
            _ => false,
        }
    }

    /// Whether a pick of a Pokémon or an attached card is the one the way means: a Benched
    /// Pokémon passing the piece it takes from; for a card moved between Pokémon, a card
    /// passing that piece attached at its place, then a Pokémon at the place of the piece it
    /// serves, or where the way's move puts the card; with a `target` the engine found, that
    /// Pokémon.
    #[allow(clippy::too_many_arguments)]
    fn fits(
        &self,
        s: &Session,
        kind: ChoiceKind,
        pick: &Pick,
        moved: Option<&Piece>,
        served: &Piece,
        to: Spot,
        target: Option<Id>,
    ) -> bool {
        let Pick::Card(id) = pick else {
            return false;
        };
        if let (ChoiceKind::InPlay | ChoiceKind::Benched | ChoiceKind::Promote, Some(t)) = (kind, target) {
            return *id == t;
        }
        let state = s.state();
        let cards = s.card_data();
        let me = &state.players[self.player as usize];
        let passes = |p: Option<&Piece>, id: Id| {
            p.and_then(Piece::group)
                .is_some_and(|g| state.print_of(id).is_some_and(|print| g.passes(cards, print)))
        };
        let at = |place: At| -> Vec<&Pokemon> {
            match place {
                At::Active => me.active.iter().collect(),
                At::Bench => me.bench.iter().collect(),
                At::InPlay => me.active.iter().chain(&me.bench).collect(),
            }
        };
        match kind {
            ChoiceKind::Benched | ChoiceKind::Promote => me
                .bench
                .iter()
                .find(|pk| pk.stack.contains(id))
                .and_then(|pk| pk.stack.last())
                .is_some_and(|&top| passes(moved, top)),
            ChoiceKind::Attached => match moved {
                Some(Piece::Attached { to, .. }) => {
                    at(*to).iter().any(|pk| pk.attached.contains(id)) && passes(moved, *id)
                }
                _ => false,
            },
            ChoiceKind::InPlay => {
                let place = match (served, to) {
                    (Piece::Attached { to, .. } | Piece::Pokemon { at: to, .. }, _) => *to,
                    (Piece::AbilityUnused { at: to, .. }, _) => *to,
                    (_, Spot::OnBench) => At::Bench,
                    _ => At::Active,
                };
                at(place).iter().any(|pk| pk.stack.contains(id))
            }
            _ => false,
        }
    }
}

/// Whether a choice is settled: at most one allowed answer holds every pick in `asked` (the
/// picks the way's own pieces ask for; none, and it is whether the choice has one allowed
/// answer). A count above the minimum is another answer. Cards of one print in the hand, the
/// deck, the discard pile or the Energy paying the Retreat Cost are one answer whichever copy
/// is picked (the copies are the same card there); a Pokémon in play or a card attached to
/// one is told apart by the card.
pub(crate) fn settled(s: &Session, choice: &Choice, asked: &[Pick]) -> bool {
    use std::collections::BTreeMap;
    let state = s.state();
    let by_print = matches!(
        choice.kind,
        ChoiceKind::Discard | ChoiceKind::Search | ChoiceKind::RetreatCost | ChoiceKind::Evolution
    );
    let class = |pick: &Pick| match pick {
        Pick::Card(id) if by_print => state
            .print_of(*id)
            .map_or_else(|| format!("{pick:?}"), |p| format!("print {p}")),
        Pick::Print(p) => format!("print {p}"),
        _ => format!("{pick:?}"),
    };
    let tally = |picks: &[Pick]| {
        let mut t: BTreeMap<String, usize> = BTreeMap::new();
        for p in picks {
            *t.entry(class(p)).or_default() += 1;
        }
        t
    };
    let held = tally(asked);
    if !choice.only.is_empty() {
        let mut answers: Vec<BTreeMap<String, usize>> = choice
            .only
            .iter()
            .map(|set| tally(set))
            .filter(|t| held.iter().all(|(k, n)| t.get(k).is_some_and(|m| m >= n)))
            .collect();
        answers.sort();
        answers.dedup();
        return answers.len() <= 1;
    }
    // The options left once the asked picks are taken, by class, and how many more an answer
    // takes of them.
    let rest: Vec<usize> = tally(&choice.options)
        .into_iter()
        .map(|(k, n)| n.saturating_sub(held.get(&k).copied().unwrap_or(0)))
        .filter(|&n| n > 0)
        .collect();
    let left: usize = rest.iter().sum();
    let lo = (choice.min as usize).saturating_sub(asked.len());
    let hi = (choice.max as usize).saturating_sub(asked.len()).min(left);
    match lo.cmp(&hi) {
        Ordering::Greater => true,
        Ordering::Less => false,
        // One count: one answer unless it takes some but not all of two classes or more.
        Ordering::Equal => !(lo > 0 && lo < left && rest.len() >= 2),
    }
}
