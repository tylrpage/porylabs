//! The map of ways (M6c, ADR 0010; `docs/solver.md`, "The map of ways"), built beside the
//! solver the site runs, which it doesn't change. Step 1 so far: the goal "X is Active" this
//! turn, with cards searched for, taken back from the discard pile or drawn, answered with its
//! odds (a chance step valued over the outcomes the map tells apart, `chance.rs`) and its
//! line.
//!
//! - The catalogue (`catalogue.rs`): what each effect of the decklist needs and moves, read by
//!   DSL word, with the retreat entered as an effect of the same shape.
//! - The map (`graph.rs`): a node per piece and per way, the lookup from each card and
//!   Ability, and each way alive, unmet or dead, worked out from the position.
//! - The lines (`lines.rs`): each way's needs made, then its play proposed to the engine,
//!   which decides; the line with the best odds that makes the goal is kept. The answer is a
//!   range (ADR 0011): chance steps' groups valued in the ranking's order, the floor counting
//!   those not valued for nothing, the ceiling for the most they could give.
//! - The dump (`dump`): the map and every line tried, as text, for debugging.

mod catalogue;
pub(crate) mod chance;
mod failures;
mod graph;
pub(crate) mod holes;
mod lines;
#[cfg(test)]
mod listing_tests;

use std::fmt::Write;
use std::time::{Duration, Instant};

use serde::Serialize;
use ts_rs::TS;

use crate::card_data::Cards;
use crate::engine::Session;
use crate::game::{Player, Print};

use super::facts::Spot;
use super::{Goal, Horizon, Opened, Place, Question, SolveError, open};
use catalogue::{Action, Source};
pub(crate) use graph::Piece;
pub use graph::check_the_word_filter;
#[cfg(test)]
pub(crate) use graph::take_copied;
#[cfg(test)]
pub(crate) use graph::{Candidate, Case, Word, WordFilter, take_out};
use graph::{Group, Map, Status};
#[cfg(test)]
pub(crate) use lines::settled;
pub use lines::{FloorAt, LeftOut, MapPlay, ReadCounts, Stop, count_reads, report_progress};
use lines::{Lines, Range};

/// The map's answer to a question: a range (ADR 0011).
#[derive(Serialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MapAnswer {
    /// 0 to 1: the best odds over what was explored, each group not valued counting for
    /// nothing; the kept line's odds. Never above the truth.
    pub floor: f64,
    /// 0 to 1: the same with each group not valued counting for the most it could give.
    /// Equal to the floor when everything that could move the answer was valued.
    pub ceiling: f64,
    /// Why it stopped: everything valued, the width, or the position budget.
    pub stop: Stop,
    /// The groups not valued that could still move the answer, by the line they are on.
    pub left_out: Vec<LeftOut>,
    /// The positions made (each play proposed, each group's own ceiling, each group valued):
    /// what the budget counts.
    #[ts(type = "number")]
    pub positions: u64,
    /// Of `positions`, those made for the groups' own ceilings (each group's outcome called).
    #[ts(type = "number")]
    pub ceiling_positions: u64,
    /// Of `positions`, the groups listed (#187): one each.
    #[ts(type = "number")]
    pub listing_positions: u64,
    /// The goal holds at the node: no play.
    pub already_true: bool,
    /// The line kept (the best floor, then the fewest plays to its likeliest end), to its
    /// likeliest end where the goal holds (a chance step's outcome among its moves).
    pub line: Vec<MapPlay>,
    /// For a 0% because a piece has no way left, that piece, named ("Riolu in the Active
    /// Spot").
    pub no_way: Option<String>,
    /// Each case the map doesn't judge yet (ADR 0009, "No silent dead ends"): a way met on a
    /// line, with the piece and the case ("Run Away Draw → p2: an Ability that fires on its own,
    /// for the Retreat Cost paid"), or a card of the decklist with an effect the catalogue can't read. A way
    /// not judged is never played; its read counts it toward the ceiling. A card the catalogue
    /// can't read (a hole) may be any line: the ceiling is the goal's at the node (#180).
    pub not_judged: Vec<String>,
    /// The map and every line tried, as text.
    pub dump: String,
}

/// The map's answer as the map page reads it (`wasm::map_answer`): the answer, or the
/// errors the page shows as results; any other error is thrown.
#[derive(Serialize, TS, Clone, Debug, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum MapResult {
    Answer(MapAnswer),
    NotAnsweredYet,
    TooBig,
}

impl MapResult {
    /// The result for `answer`, or the error to throw.
    pub fn from_answer(answer: Result<MapAnswer, SolveError>) -> Result<MapResult, SolveError> {
        match answer {
            Ok(a) => Ok(MapResult::Answer(a)),
            Err(SolveError::NotAnsweredYet) => Ok(MapResult::NotAnsweredYet),
            Err(SolveError::TooBig) => Ok(MapResult::TooBig),
            Err(e) => Err(e),
        }
    }
}

/// The width the range stops at by default: 1 percentage point (ADR 0011, a number to tune).
pub const WIDTH: f64 = 0.01;

/// When the range stops narrowing: narrower than `width`, or past `max_positions` positions.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    pub width: f64,
    pub max_positions: u64,
    /// An open group counts its own ceiling (#178); off, 1 (the rule before, for comparing).
    pub group_ceilings: bool,
}

impl Limits {
    /// Every group that could move the answer valued: the floor and the ceiling meet.
    pub const TO_THE_END: Limits = Limits {
        width: 0.0,
        max_positions: u64::MAX,
        group_ceilings: true,
    };
}

/// The map's answer to the question (`Question`: a record, a node, a goal and the settings, as
/// the site's solver takes), run to the end. So far the goal "X is Active" this turn; any
/// other is `NotAnsweredYet`. The thinning level doesn't change the map (ADR 0010, "A setting
/// filters plays"); no play it filters is proposed yet.
pub fn map_answer(q: &Question) -> Result<MapAnswer, SolveError> {
    map_answer_with(q, Limits::TO_THE_END)
}

/// As `map_answer`, stopping at `limits`' width or position budget.
pub fn map_answer_with(q: &Question, limits: Limits) -> Result<MapAnswer, SolveError> {
    answer(q, limits, None, &mut MapCost::default())
}

/// What one answer cost: the map's size, the time to build it apart from the time to value
/// the lines, whether the build hit its cap, and the reads when counted (`count_reads`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MapCost {
    pub pieces: usize,
    pub ways: usize,
    pub build: Duration,
    pub valuing: Duration,
    /// The build passed its cap and stopped: the answer is `TooBig`, with the pieces and ways
    /// grown by then.
    pub build_capped: bool,
    /// The map's reads by position, when counted (`count_reads`, or progress on).
    pub reads: Option<ReadCounts>,
    /// With progress on (`report_progress`), the range each time the positions passed a
    /// multiple of 5,000, then when it stopped.
    pub floors: Vec<FloorAt>,
}

/// As `map_answer_with`, timed: the build stops past `build_cap` (the answer is then `TooBig`
/// with `build_capped` set); `limits` stop the valuing only.
pub fn map_answer_timed(
    q: &Question,
    limits: Limits,
    build_cap: Duration,
) -> (Result<MapAnswer, SolveError>, MapCost) {
    let mut cost = MapCost::default();
    let answer = answer(q, limits, Some(build_cap), &mut cost);
    (answer, cost)
}

fn answer(
    q: &Question,
    limits: Limits,
    build_cap: Option<Duration>,
    cost: &mut MapCost,
) -> Result<MapAnswer, SolveError> {
    let Goal::InPlay {
        cards: group,
        at_least: 1,
        place: Place::Active,
    } = q.goal
    else {
        return Err(SolveError::NotAnsweredYet);
    };
    if q.horizon != Horizon::ThisTurn {
        return Err(SolveError::NotAnsweredYet);
    }
    let goal = Piece::Pokemon {
        cards: Group::of(group),
        at: graph::At::Active,
    };
    let (search, s) = match open(
        q.cards,
        q.record,
        q.node,
        q.goal,
        q.horizon,
        q.going,
        q.speed_ups,
        u64::MAX,
    )? {
        Opened::AlreadyTrue => {
            return Ok(MapAnswer {
                floor: 1.0,
                ceiling: 1.0,
                stop: Stop::Explored,
                left_out: Vec::new(),
                positions: 0,
                ceiling_positions: 0,
                listing_positions: 0,
                already_true: true,
                line: Vec::new(),
                no_way: None,
                not_judged: Vec::new(),
                dump: format!("GOAL  {}: holds at the node, no play\n", goal.describe(q.cards)),
            });
        }
        Opened::Search(search, s) => (search, s),
    };
    let player = s.state().turn_player().ok_or(SolveError::NotATurn)?;
    // Timed only when asked: `Instant` isn't there in the browser.
    let started = build_cap.map(|cap| (Instant::now(), cap));
    let map = match Map::build_by(
        q.cards,
        &decklist(&s, player),
        Some((s.state(), player)),
        goal,
        started.map(|(at, cap)| at + cap),
    ) {
        Ok(map) => map,
        Err((pieces, ways)) => {
            *cost = MapCost {
                pieces,
                ways,
                build: started.map_or(Duration::ZERO, |(at, _)| at.elapsed()),
                valuing: Duration::ZERO,
                build_capped: true,
                reads: None,
                floors: Vec::new(),
            };
            return Err(SolveError::TooBig);
        }
    };
    cost.pieces = map.pieces.len();
    cost.ways = map.ways.len();
    if lines::progressing()
        && let Some((at, _)) = started
    {
        eprintln!(
            "map progress: built in {} ms, {} pieces, {} ways",
            at.elapsed().as_millis(),
            cost.pieces,
            cost.ways
        );
        let empty = Range {
            floor: 0.0,
            ceiling: 1.0,
            stop: Stop::Explored,
            line: Vec::new(),
            left_out: Vec::new(),
            open_ways: Vec::new(),
            splits: Vec::new(),
        };
        eprintln!("{}", dump(&map, &s, player, &[], &empty, None, &[]));
    }
    let valuing = started.map(|(at, _)| {
        let now = Instant::now();
        cost.build = now - at;
        now
    });
    let ceiling = |at: &Session, only_prizes: bool| search.ceiling_of(at, only_prizes).unwrap_or(1.0);
    let ceiling_classes = |at: &Session, prints: &[String]| search.ceiling_classes_of(at, prints);
    let mut lines = Lines::new(&map, player, &ceiling, &ceiling_classes, limits.group_ceilings);
    let range = lines.range(&s, limits.width, limits.max_positions);
    if let Some(at) = valuing {
        cost.valuing = at.elapsed();
    }
    cost.reads = lines.read_counts();
    cost.floors = std::mem::take(&mut lines.floors);
    let tried = std::mem::take(&mut lines.tried);
    let positions = lines.positions.get();
    let ceiling_positions = lines.ceiling_positions.get();
    let listing_positions = lines.listing_positions;
    // A hole of the decklist, or a case not judged yet met on a line (a play refused for a
    // need the map doesn't read, #198), may be a way the map can't see: no piece is named then.
    let no_way = (range.floor == 0.0
        && map.catalogue.unread.is_empty()
        && lines.not_judged.is_empty()
        && map.way_left(map.root, &s, player, &mut Vec::new()) == graph::Left::No)
        .then(|| map.pieces[map.root].describe(q.cards));
    let mut not_judged = std::mem::take(&mut lines.not_judged);
    for u in &map.catalogue.unread {
        let name = q
            .cards
            .of_print(&u.print)
            .map_or(u.print.clone(), |c| c.name.clone());
        not_judged.push(format!("{name} ({}): {}", u.print, u.what));
    }
    let mut dump = dump(&map, &s, player, &tried, &range, no_way.as_deref(), &not_judged);
    writeln!(
        dump,
        "POSITIONS  {positions}, {ceiling_positions} of them for the groups' own ceilings, {listing_positions} for the groups listed; {} groups closed by a ceiling of 0",
        lines.closed
    )
    .unwrap();
    Ok(MapAnswer {
        floor: range.floor,
        ceiling: range.ceiling,
        stop: range.stop,
        left_out: range.left_out,
        positions,
        ceiling_positions,
        listing_positions,
        already_true: false,
        line: range.line,
        no_way,
        not_judged,
        dump,
    })
}

/// The player's decklist, each print once: the record's when it holds it, else the prints of
/// the player's cards it has seen.
pub(crate) fn decklist(s: &Session, player: Player) -> Vec<Print> {
    let mut prints: Vec<Print> = Vec::new();
    let mut add = |p: &str| {
        if !prints.iter().any(|q| q == p) {
            prints.push(p.to_string());
        }
    };
    if let Some(list) = &s.record().start.players[player as usize].deck.contents {
        for (print, _) in list {
            add(print);
        }
    }
    let state = s.state();
    let me = &state.players[player as usize];
    let in_play = me
        .active
        .iter()
        .chain(&me.bench)
        .flat_map(|pk| pk.stack.iter().chain(&pk.attached));
    // The Stadium in play, either player's: the player may use it.
    for &id in me
        .hand
        .iter()
        .chain(&me.discard)
        .chain(in_play)
        .chain(&state.stadium)
    {
        if let Some(print) = state.print_of(id) {
            add(print);
        }
    }
    prints
}

impl Map {
    /// A way's name: its source, and the mode for a card with modes ("Kieran, mode 1").
    pub(crate) fn way_name(&self, way: usize, cards: &Cards) -> String {
        let entry = &self.catalogue.entries[self.ways[way].entry];
        let name = |print: &str| {
            cards
                .of_print(print)
                .map_or(print.to_string(), |c| c.name.clone())
        };
        let mut out = match &entry.source {
            Source::Action(Action::Retreat) => "retreat".to_string(),
            Source::Action(Action::Attach) => "attach an Energy".to_string(),
            Source::Action(Action::Bench) => "bench".to_string(),
            Source::Action(Action::Evolve) => "evolve".to_string(),
            Source::Action(Action::Tool) => "attach a Tool".to_string(),
            Source::Action(Action::Stadium) => "play a Stadium".to_string(),
            Source::Trainer(p) | Source::AttachTrigger(p) => name(p),
            Source::Stadium(p) => format!("use {}", name(p)),
            Source::Ability { print, .. } => {
                let card = cards.of_print(print);
                let ability = card.and_then(|c| c.abilities.first()).map(|a| a.name.clone());
                format!(
                    "{}'s {}",
                    name(print),
                    ability.unwrap_or_else(|| "Ability".into())
                )
            }
        };
        for m in &entry.modes {
            write!(out, ", mode {}", m + 1).unwrap();
        }
        out
    }
}

/// A chance as a percentage: whole at 0 and 100, else to 2 decimals.
fn percent(p: f64) -> String {
    if p <= 0.0 || p >= 1.0 {
        format!("{:.0}%", p * 100.0)
    } else {
        format!("{:.2}%", p * 100.0)
    }
}

fn place(spot: Spot) -> &'static str {
    match spot {
        Spot::Hand => "hand",
        Spot::Discard => "discard pile",
        Spot::Deck => "deck",
        Spot::Active => "Active Spot",
        Spot::Bench => "Bench",
        Spot::OnActive => "attached to the Active",
        Spot::OnBench => "attached to a Benched Pokémon",
        Spot::Stadium => "Stadium in play",
    }
}

/// The text dump: the pieces (holds or not), the ways (what each needs and moves, alive,
/// unmet or dead), the lookup, every line tried and the answer.
fn dump(
    map: &Map,
    s: &Session,
    player: Player,
    tried: &[lines::Tried],
    range: &Range,
    no_way: Option<&str>,
    not_judged: &[String],
) -> String {
    let cards = s.card_data();
    let mut out = String::new();
    let w = &mut out;
    writeln!(w, "GOAL  p{}  {}", map.root, map.pieces[map.root].describe(cards)).unwrap();
    writeln!(w, "PIECES").unwrap();
    for (i, piece) in map.pieces.iter().enumerate() {
        let holds = if piece.holds(s, player) {
            "holds".to_string()
        } else {
            match map.way_left(i, s, player, &mut Vec::new()) {
                graph::Left::Yes => "doesn't hold, has a way".to_string(),
                graph::Left::NotJudged { piece, case } => format!(
                    "doesn't hold, not judged yet ({})",
                    case.describe(&map.pieces[piece], cards)
                ),
                graph::Left::No if piece.never_again_this_turn() => {
                    "doesn't hold, never again this turn".to_string()
                }
                graph::Left::No => "doesn't hold, no way".to_string(),
            }
        };
        writeln!(w, "  p{i}  {}: {holds}", piece.describe(cards)).unwrap();
    }
    writeln!(w, "WAYS").unwrap();
    for (i, way) in map.ways.iter().enumerate() {
        let entry = &map.catalogue.entries[way.entry];
        let needs: Vec<String> = way.needs.iter().map(|n| format!("p{n}")).collect();
        let moves: Vec<String> = entry
            .moves
            .iter()
            .map(|m| {
                let what = if m.cards.is_any() {
                    String::new()
                } else {
                    format!("passing {} ", graph::filter_text(&m.cards))
                };
                let onto = if m.onto { " onto what it evolves from" } else { "" };
                format!("{what}{} → {}{onto}", place(m.from), place(m.to))
            })
            .collect();
        let status = match map.status(i, s, player) {
            Status::Alive => "alive".to_string(),
            Status::Unmet => "unmet".to_string(),
            Status::Dead {
                piece,
                for_the_turn: true,
            } => format!("dead for the turn (p{piece})"),
            Status::Dead { piece, .. } => format!("dead (p{piece} has no way)"),
            Status::NoNearer => format!(
                "dead (on a copy with the way's moves made, p{} is no nearer)",
                way.serves
            ),
            Status::NotJudged { piece, case } => {
                format!("not judged yet ({})", case.describe(&map.pieces[piece], cards))
            }
        };
        writeln!(
            w,
            "  w{i}  {}{} → p{} [puts a card {}]  needs {}  moves {}: {status}",
            map.way_name(i, cards),
            if way.drawn { " (a draw)" } else { "" },
            way.serves,
            match way.to {
                Spot::Hand => "into the hand",
                Spot::Discard => "into the discard pile",
                Spot::Deck => "into the deck",
                Spot::Active => "into the Active Spot",
                Spot::Bench => "onto the Bench",
                Spot::OnActive => "onto the Active",
                Spot::OnBench => "onto a Benched Pokémon",
                Spot::Stadium => "into play as the Stadium",
            },
            needs.join(", "),
            moves.join("; "),
        )
        .unwrap();
    }
    writeln!(w, "LOOKUP").unwrap();
    for (print, looked) in &map.lookup {
        if looked.meets.is_empty() && looked.is.is_empty() {
            continue;
        }
        let name = cards.of_print(print).map_or(print.clone(), |c| c.name.clone());
        let meets: Vec<String> = looked.meets.iter().map(|p| format!("p{p}")).collect();
        let is: Vec<String> = looked.is.iter().map(|x| format!("w{x}")).collect();
        writeln!(
            w,
            "  {name} ({print}): meets [{}], is [{}]",
            meets.join(", "),
            is.join(", ")
        )
        .unwrap();
    }
    writeln!(w, "LINES").unwrap();
    for t in tried {
        let plays: Vec<&str> = t.plays.iter().map(|p| p.way.as_str()).collect();
        let end = match &t.end {
            lines::End::Makes => "makes it".to_string(),
            lines::End::Short => "short, its piece's other ways follow".to_string(),
            lines::End::Chance => {
                "past a chance step, the map read again at each of its groups as the ranking lists them"
                    .to_string()
            }
            lines::End::Dropped(why) => format!("dropped: {why}"),
            lines::End::NotJudged(case) => format!("not judged yet: {case}"),
            lines::End::Split(class) => format!("needs {class} kept apart: its group splits"),
            lines::End::Undone(need) => {
                format!(
                    "p{need} undone by a later need's line: made again, and another order of the way's needs listed when reached"
                )
            }
            lines::End::Answer(picks) => format!("another answer of its choice listed: {picks}"),
            lines::End::Order(order) => {
                let order: Vec<String> = order.iter().map(|p| format!("p{p}")).collect();
                format!("another order of its needs: {}", order.join(", "))
            }
        };
        let plays = if plays.is_empty() {
            "no play".to_string()
        } else {
            plays.join(", ")
        };
        match t.way {
            Some(way) => writeln!(w, "  by w{way}: {plays}: {end}").unwrap(),
            None => writeln!(w, "  by the draw: {plays}: {end}").unwrap(),
        }
    }
    let plays: Vec<&str> = range.line.iter().map(|p| p.way.as_str()).collect();
    if range.ceiling > range.floor {
        write!(
            w,
            "ANSWER  {} to {}",
            percent(range.floor),
            percent(range.ceiling)
        )
        .unwrap();
    } else {
        write!(w, "ANSWER  {}", percent(range.floor)).unwrap();
    }
    if !plays.is_empty() {
        write!(w, ": {}", plays.join(", ")).unwrap();
    }
    if let Some(piece) = no_way {
        write!(w, "; no way to {piece}").unwrap();
    }
    writeln!(w).unwrap();
    match range.stop {
        Stop::Explored => {}
        Stop::Width => writeln!(w, "STOPPED  at the width").unwrap(),
        Stop::Budget => writeln!(w, "STOPPED  at the position budget").unwrap(),
        Stop::NotJudged => writeln!(w, "STOPPED  with cases the map doesn't judge yet").unwrap(),
    }
    if !not_judged.is_empty() {
        writeln!(w, "NOT JUDGED YET").unwrap();
    }
    for case in not_judged {
        writeln!(w, "  not judged yet: {case}").unwrap();
    }
    for l in &range.left_out {
        let mut ways = if l.ways > 0 {
            format!(", {} open ways", l.ways)
        } else {
            String::new()
        };
        if l.unlisted > 0.0 {
            ways.push_str(&format!(
                ", groups not listed yet (chance {})",
                percent(l.unlisted)
            ));
        }
        writeln!(
            w,
            "LEFT OUT  {}: {} groups{ways}, chance {}",
            l.line,
            l.groups,
            percent(l.chance)
        )
        .unwrap();
    }
    for way in &range.open_ways {
        writeln!(w, "OPEN WAY  {way}: not followed").unwrap();
    }
    for split in &range.splits {
        writeln!(w, "SPLIT  {split}").unwrap();
    }
    out
}

/// How many cards the player hasn't seen (their deck as they know it, with their unknown
/// prizes), for the tests' closed forms.
#[cfg(test)]
pub(crate) fn unseen_count(s: &Session, player: Player) -> u32 {
    graph::in_deck(s, player).iter().map(|(_, n)| n).sum()
}
