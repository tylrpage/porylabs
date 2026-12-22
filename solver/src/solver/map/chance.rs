//! A chance step on a line (ADR 0010, "The engine is asked"; `docs/solver.md`, "The map of
//! ways", "Draw groups"): the player's own draw, the `Prizes` chance of their first deck
//! search, or a coin flip, valued exactly over the outcomes the map tells apart. The **draw
//! groups are keyed by the lookup**: a print's key is the pieces it meets and the ways it is,
//! leaving out the ways dead for the turn (and the pieces only they need); prints with one key
//! are counted together, and prints with an empty key together as "other cards". A print the map
//! may put into play or onto a Pokémon is kept apart by print: the engine judges a card in
//! play by its own text. An outcome per count of each class, its chance the closed form
//! (hypergeometric), or summed from the engine's outcomes when the deck's split is weighed.
//!
//! A draw and a `Prizes` chance start **coarse** and split on demand (ADR 0012, `Coarse`): kept
//! apart at first are only the classes the goal's ceiling reads, the rest counted together; the
//! lines (`lines.rs`) split a group by the lookup class a read or a later chance step needs.

use crate::engine::{Chance, ChanceKind, Outcome, Session};
use crate::game::{Player, Print};
use crate::solver::facts::Spot;

use super::graph::{Map, Piece};

/// What the lookup says of a print at a position, for the draw groups: the pieces it meets
/// and the ways it is, of the ways not dead for the turn (and the pieces they need, and the
/// goal); and the print itself when the map may put it into play.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Key {
    pub(crate) meets: Vec<usize>,
    pub(crate) is: Vec<usize>,
    pub(crate) apart: Option<Print>,
}

/// Per way of the map, whether it is live at the position: it serves the goal, or a piece a
/// live way needs, and isn't dead for the turn (ADR 0010: only a way dead for the turn stops
/// its cards being kept apart).
pub(crate) fn live_ways(map: &Map, s: &Session, player: Player) -> Vec<bool> {
    let mut live = vec![false; map.ways.len()];
    let mut seen = vec![false; map.pieces.len()];
    let mut stack = vec![map.root];
    seen[map.root] = true;
    while let Some(piece) = stack.pop() {
        for &w in &map.ways_to[piece] {
            if live[w] || map.dead_for_the_turn(w, s, player) {
                continue;
            }
            live[w] = true;
            for &n in &map.ways[w].needs {
                if !seen[n] {
                    seen[n] = true;
                    stack.push(n);
                }
            }
        }
    }
    live
}

/// A print's lookup key, with `live` the ways not dead for the turn (`live_ways`); `None`: the
/// map doesn't know it, or only by ways dead for the turn.
pub(crate) fn key(map: &Map, live: &[bool], print: &str) -> Option<Key> {
    // A print not in the decklist's lookup meets no piece and is no way: one of the other
    // cards, which no line tells apart.
    let looked = map.lookup.get(print)?;
    let live_piece = |p: usize| {
        p == map.root
            || map
                .ways
                .iter()
                .enumerate()
                .any(|(w, way)| live[w] && way.needs.contains(&p))
    };
    let meets: Vec<usize> = looked.meets.iter().copied().filter(|&p| live_piece(p)).collect();
    let is: Vec<usize> = looked.is.iter().copied().filter(|&w| live[w]).collect();
    if meets.is_empty() && is.is_empty() {
        return None;
    }
    let into_play = |to: Spot| !matches!(to, Spot::Hand | Spot::Discard | Spot::Deck);
    let put_into_play = meets.iter().any(|&p| {
        matches!(
            map.pieces[p],
            Piece::Pokemon { .. } | Piece::AbilityUnused { .. } | Piece::Attached { .. }
        ) || map
            .ways
            .iter()
            .enumerate()
            .any(|(w, way)| live[w] && way.moved == Some(p) && into_play(way.to))
    });
    Some(Key {
        meets,
        is,
        apart: put_into_play.then(|| print.to_string()),
    })
}

/// A chance step's groups, listed likeliest first, one at a time (#187, #189): the groups not
/// listed yet are its **unlisted draw groups**, their chance together `unlisted`. Each group's
/// chance is worked out from the pool and the deck as the player knows it, per count of each
/// class, without listing every hand.
pub(crate) struct Groups {
    /// Listed, not yet handed out: likeliest first, each with its count of each class.
    ready: std::collections::VecDeque<(Outcome, f64, Vec<u32>)>,
    /// The chance of the groups handed out so far.
    listed: f64,
    draw: Option<Box<Draw>>,
    /// A draw's or a `Prizes` chance's key (ADR 0012): its classes are the key's, in
    /// `Coarse::classes` order. `None`: the lookup's classes (`groups`) or a coin flip.
    pub(crate) coarse: Option<Coarse>,
}

/// A draw's or a `Prizes` chance's key (ADR 0012, "Draw groups split on demand"): the parts of
/// the pool kept apart, every other print counted together as the rest. It starts with the
/// classes the goal's ceiling reads and splits by the lookup's classes (`lookup`, the pool's
/// classes before ADR 0012), so it never ends finer than them, save where a ceiling class cuts
/// one.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Coarse {
    /// The lookup's classes of the pool, the other cards last: where splitting stops.
    pub(crate) lookup: Vec<Vec<Print>>,
    /// The parts kept apart, each a set of prints of the pool.
    pub(crate) apart: Vec<Vec<Print>>,
    /// The pool's prints, in pool order.
    pool: Vec<Print>,
}

impl Coarse {
    /// The first key: the ceiling's classes kept apart (`ceiling`, each print in at most
    /// one), every other print of the pool the rest.
    pub(crate) fn first(pool: &[(Print, u32)], lookup: Vec<Vec<Print>>, ceiling: &[Vec<Print>]) -> Coarse {
        let pool: Vec<Print> = pool.iter().map(|(p, _)| p.clone()).collect();
        let apart = ceiling
            .iter()
            .map(|c| c.iter().filter(|p| pool.contains(p)).cloned().collect::<Vec<_>>())
            .filter(|c| !c.is_empty())
            .collect();
        Coarse { lookup, apart, pool }
    }

    /// The prints counted together.
    pub(crate) fn rest(&self) -> Vec<Print> {
        self.pool
            .iter()
            .filter(|p| !self.apart.iter().any(|a| a.contains(p)))
            .cloned()
            .collect()
    }

    /// The key's classes: the parts kept apart, then the rest (possibly empty), each with its
    /// copies in `pool`.
    pub(crate) fn classes(&self, pool: &[(Print, u32)]) -> Vec<Vec<(Print, u32)>> {
        let with = |part: &[Print]| -> Vec<(Print, u32)> {
            pool.iter().filter(|(p, _)| part.contains(p)).cloned().collect()
        };
        let mut out: Vec<Vec<(Print, u32)>> = self.apart.iter().map(|a| with(a)).collect();
        // A group's outcome takes the rest's cards the map knows nothing of (the lookup's other
        // cards, last) first (`Draw::class_order`), one rule for every chance step: a `Prizes`
        // chance leaves the cards the lines may need in the deck, so they find them where any
        // member could and say what they read; a draw draws the member with the fewest cards
        // the map knows, so lines that need none of the drawn cards close the group at once,
        // and a line that needs one closes it below its own ceiling, which splits it.
        let other = self.lookup.last().cloned().unwrap_or_default();
        let rest = self.rest();
        let (unknown, known): (Vec<Print>, Vec<Print>) = rest.into_iter().partition(|p| other.contains(p));
        out.push(
            unknown
                .iter()
                .chain(&known)
                .flat_map(|p| pool.iter().find(|(q, _)| q == p).cloned())
                .collect(),
        );
        out
    }

    /// The part `print` is in (`None`: not in the pool, so no group decides it).
    fn part(&self, print: &str) -> Option<Vec<Print>> {
        if !self.pool.iter().any(|p| p == print) {
            return None;
        }
        Some(
            self.apart
                .iter()
                .find(|a| a.iter().any(|p| p == print))
                .cloned()
                .unwrap_or_else(|| self.rest()),
        )
    }

    fn lookup_of(&self, print: &str) -> Option<&Vec<Print>> {
        self.lookup.iter().find(|c| c.iter().any(|p| p == print))
    }

    /// The class a read of a card of `print` needs kept apart, when the key counts it with
    /// cards of another lookup class (`None`: its part lies in its lookup class, or the print
    /// isn't the chance step's to decide). A part inside one lookup class holds prints the
    /// map tells apart by nothing, as the lookup's groups always have.
    pub(crate) fn read_needs(&self, print: &str) -> Option<Vec<Print>> {
        let part = self.part(print)?;
        let class = self.lookup_of(print)?;
        (!part.iter().all(|p| class.contains(p))).then(|| class.clone())
    }

    /// The class a later chance step's class `class` needs kept apart (ADR 0012: every later
    /// chance step's classes kept apart here too): its count left in the deck is the same in
    /// every member of a group only when each of its prints' parts lies inside it. `None`
    /// when it holds.
    pub(crate) fn later_needs(&self, class: &[Print]) -> Option<Vec<Print>> {
        let broken = class.iter().any(|p| {
            self.part(p)
                .is_some_and(|part| !part.iter().all(|q| class.contains(q)))
        });
        broken.then(|| class.iter().filter(|p| self.pool.contains(p)).cloned().collect())
    }

    /// The key split by `class`: each part cut by it, and its prints in the rest a part of
    /// their own. A refinement: every new part lies in one part of this key.
    pub(crate) fn split(&self, class: &[Print]) -> Coarse {
        let mut apart = Vec::new();
        for a in &self.apart {
            let (inside, outside): (Vec<Print>, Vec<Print>) =
                a.iter().cloned().partition(|p| class.contains(p));
            apart.extend([inside, outside].into_iter().filter(|c| !c.is_empty()));
        }
        let joined: Vec<Print> = self.rest().into_iter().filter(|p| class.contains(p)).collect();
        if !joined.is_empty() {
            apart.push(joined);
        }
        Coarse {
            lookup: self.lookup.clone(),
            apart,
            pool: self.pool.clone(),
        }
    }

    /// The key split by every lookup class: the lookup's groups (each part cut by the
    /// ceiling's classes too, where one cuts a lookup class).
    pub(crate) fn split_all(&self) -> Coarse {
        let mut key = self.clone();
        for class in &self.lookup {
            key = key.split(class);
        }
        key
    }

    /// Whether every part, the rest too, lies in one lookup class: then the members of a group
    /// differ only in prints the map tells apart by nothing, and a group's valuing holds for
    /// all of them, its ceiling too.
    pub(crate) fn fine(&self) -> bool {
        let rest = self.rest();
        self.apart
            .iter()
            .chain((!rest.is_empty()).then_some(&rest))
            .all(|part| {
                self.lookup_of(&part[0])
                    .is_some_and(|class| part.iter().all(|p| class.contains(p)))
            })
    }

    /// For each class of `finer` (a split of this key), the class of this key it lies in.
    fn parents_of(&self, finer: &Coarse) -> Vec<usize> {
        let rest = self.apart.len();
        let rest_part = finer.rest();
        let parts = finer.apart.iter().chain(std::iter::once(&rest_part));
        parts
            .map(|part| {
                part.first()
                    .and_then(|p| self.apart.iter().position(|a| a.contains(p)))
                    .unwrap_or(rest)
            })
            .collect()
    }
}

/// The counts of a draw's classes, and the passes that list them by chance.
struct Draw {
    chance: Chance,
    classes: Vec<Vec<(Print, u32)>>,
    count: u32,
    /// Whether the player doesn't know the deck's contents (`Chance::unknown`): a group's
    /// outcome is then the engine's first set with its counts (as before #187).
    unknown: bool,
    /// The prizes the weights spread over (0: every set equally likely).
    top: usize,
    /// Per class, per count of it drawn: the weights of its prints' splits summed, a
    /// polynomial in the prizes (cut at `top`).
    terms: Vec<Vec<Vec<f64>>>,
    /// The most the classes from `j` on can give to `r` cards drawn (`bound[j][r]`), each
    /// class's polynomial summed: never below what any split of theirs gives.
    bound: Vec<Vec<f64>>,
    scale: f64,
    /// The pass listed groups of chance at least `low` and below `high` last; `None`: all.
    low: f64,
    high: f64,
    done: bool,
    /// Listing the sub-groups of one group (`split_groups`): per class, the class of the
    /// group's key it lies in, and the group's count of each of those.
    within: Option<(Vec<usize>, Vec<u32>)>,
    /// A group's outcome takes its prints class by class in the classes' order (a coarse
    /// key's, whose rest puts the cards the map knows nothing of first), not the engine's.
    class_order: bool,
}

/// The chance step's groups as a lister; `None` for a chance the map doesn't value (another
/// player's cards, prizes taken).
pub(crate) fn groups(map: &Map, s: &Session, chance: &Chance, player: Player) -> Option<Groups> {
    let count = match chance.kind {
        ChanceKind::CoinFlip => {
            return Some(Groups {
                ready: chance
                    .outcomes()
                    .into_iter()
                    .filter(|(_, p)| *p > 0.0)
                    .map(|(o, p)| (o, p, Vec::new()))
                    .collect(),
                listed: 0.0,
                draw: None,
                coarse: None,
            });
        }
        ChanceKind::Cards { player: p, count } | ChanceKind::Prizes { player: p, count } if p == player => {
            count
        }
        // Not valued: the line says "a chance step the map doesn't value", which the tests
        // refuse.
        _ => return None,
    };
    Some(groups_of(chance, classes(map, s, chance, player), count))
}

/// A chance step's groups as the map values them (ADR 0012): a draw or a `Prizes` chance of
/// the player's by its first key (`Coarse::first`, the classes the goal's ceiling reads, given
/// by `ceiling` for the pool's prints), anything else as `groups`.
pub(crate) fn coarse_groups(
    map: &Map,
    s: &Session,
    chance: &Chance,
    player: Player,
    ceiling: &dyn Fn(&[Print]) -> Vec<Vec<Print>>,
) -> Option<Groups> {
    let (p, count) = match chance.kind {
        ChanceKind::Cards { player: p, count } | ChanceKind::Prizes { player: p, count } => (p, count),
        _ => return groups(map, s, chance, player),
    };
    if p != player {
        return None;
    }
    let lookup: Vec<Vec<Print>> = classes(map, s, chance, player)
        .into_iter()
        .map(|c| c.into_iter().map(|(p, _)| p).collect::<Vec<_>>())
        .filter(|c| !c.is_empty())
        .collect();
    let prints: Vec<Print> = chance.pool.iter().map(|(p, _)| p.clone()).collect();
    let key = Coarse::first(&chance.pool, lookup, &ceiling(&prints));
    let mut groups = groups_of(chance, key.classes(&chance.pool), count);
    if let Some(draw) = groups.draw.as_mut() {
        draw.class_order = true;
    }
    groups.coarse = Some(key);
    Some(groups)
}

/// The sub-groups of one group of a draw or a `Prizes` chance (`counts` of `key`'s classes,
/// its chance `p`), by `finer`, a split of `key`: each sub-group's chance given the group's, so
/// they sum to 1.
pub(crate) fn split_groups(chance: &Chance, key: &Coarse, counts: &[u32], p: f64, finer: Coarse) -> Groups {
    let count = match chance.kind {
        ChanceKind::Cards { count, .. } | ChanceKind::Prizes { count, .. } => count,
        _ => unreachable!("only a draw's or a `Prizes` chance's groups are coarse"),
    };
    let mut draw = Draw::new(chance, finer.classes(&chance.pool), count);
    draw.scale /= p;
    draw.within = Some((key.parents_of(&finer), counts.to_vec()));
    draw.class_order = true;
    Groups {
        ready: std::collections::VecDeque::new(),
        listed: 0.0,
        draw: Some(Box::new(draw)),
        coarse: Some(finer),
    }
}

/// A draw's groups by these classes of its pool (each print in one).
pub(crate) fn groups_of(chance: &Chance, classes: Vec<Vec<(Print, u32)>>, count: u32) -> Groups {
    Groups {
        ready: std::collections::VecDeque::new(),
        listed: 0.0,
        draw: Some(Box::new(Draw::new(chance, classes, count))),
        coarse: None,
    }
}

/// The pool's classes: one per lookup key, in pool order, then the other cards together
/// (last).
fn classes(map: &Map, s: &Session, chance: &Chance, player: Player) -> Vec<Vec<(Print, u32)>> {
    let mut keys: Vec<Key> = Vec::new();
    let mut classes: Vec<Vec<(Print, u32)>> = Vec::new();
    let mut other: Vec<(Print, u32)> = Vec::new();
    let live = live_ways(map, s, player);
    for (print, n) in &chance.pool {
        match key(map, &live, print) {
            Some(k) => match keys.iter().position(|x| *x == k) {
                Some(i) => classes[i].push((print.clone(), *n)),
                None => {
                    keys.push(k);
                    classes.push(vec![(print.clone(), *n)]);
                }
            },
            None => other.push((print.clone(), *n)),
        }
    }
    classes.push(other);
    classes
}

impl Groups {
    /// The likeliest group not listed yet (`None` when all are listed). Once the groups found
    /// so far are all handed out, the next passes run until another is found or none is left,
    /// so `exhausted` is known after the last group: the rest's chance is then 0, not what
    /// rounding leaves of 1 minus the chances listed.
    #[cfg(test)]
    pub(crate) fn next(&mut self) -> Option<(Outcome, f64)> {
        self.next_counted().map(|(o, p, _)| (o, p))
    }

    /// As `next`, with the group's count of each class.
    pub(crate) fn next_counted(&mut self) -> Option<(Outcome, f64, Vec<u32>)> {
        self.fill();
        let out = self.ready.pop_front()?;
        self.listed += out.1;
        self.fill();
        Some(out)
    }

    /// One hand with these counts of each class.
    pub(crate) fn outcome(&self, counts: &[u32]) -> Option<Outcome> {
        self.draw.as_ref()?.outcome(counts)
    }

    /// The classes the groups count (empty for a coin flip).
    pub(crate) fn classes(&self) -> &[Vec<(Print, u32)>] {
        self.draw.as_ref().map_or(&[], |d| &d.classes)
    }

    /// Runs passes until a group is ready or every group is listed.
    fn fill(&mut self) {
        while self.ready.is_empty()
            && let Some(draw) = self.draw.as_mut().filter(|d| !d.done)
        {
            let mut more = draw.pass();
            more.sort_by(|a, b| b.1.total_cmp(&a.1));
            for (counts, p) in more {
                if let Some(outcome) = draw.outcome(&counts) {
                    self.ready.push_back((outcome, p, counts));
                }
            }
        }
    }

    /// The most the next group listed can have: its chance once listed, else the least the
    /// last pass listed (every group not listed yet is below it), else every unlisted one's.
    pub(crate) fn likeliest_unlisted(&self) -> f64 {
        if let Some((_, p, _)) = self.ready.front() {
            return *p;
        }
        match &self.draw {
            Some(d) if !d.done => d.low.min(self.unlisted()),
            _ => 0.0,
        }
    }

    /// Whether every group is listed.
    pub(crate) fn exhausted(&self) -> bool {
        self.ready.is_empty() && self.draw.as_ref().is_none_or(|d| d.done)
    }

    /// The chance of the groups not listed yet, together.
    pub(crate) fn unlisted(&self) -> f64 {
        if self.exhausted() {
            0.0
        } else {
            (1.0 - self.listed).max(0.0)
        }
    }
}

impl Draw {
    fn new(chance: &Chance, classes: Vec<Vec<(Print, u32)>>, count: u32) -> Draw {
        let prizes_kind = matches!(chance.kind, ChanceKind::Prizes { .. });
        let weights = chance.prize_weights();
        let weighed = weights.is_some();
        let (prizes, weights) = weights.unwrap_or_default();
        let top = if weighed { prizes as usize } else { 0 };
        let weight = |print: &str, k: usize| -> f64 {
            if !weighed {
                return if k == 0 { 1.0 } else { 0.0 };
            }
            let i = chance
                .pool
                .iter()
                .position(|(p, _)| p == print)
                .expect("a class print is in the pool");
            weights[i].get(k).copied().unwrap_or(0.0)
        };
        // Per print, per count drawn, the polynomial in its copies prized: the weight of k
        // prized times the ways to draw that many from the copies left (a weighed `Prizes`
        // chance: the count prized is the count "drawn").
        let print_terms = |print: &str, n: u32| -> Vec<Vec<f64>> {
            (0..=n.min(count))
                .map(|c| {
                    (0..=top)
                        .map(|k| {
                            if weighed && prizes_kind {
                                if k as u32 == c { weight(print, k) } else { 0.0 }
                            } else {
                                weight(print, k) * choose(n.saturating_sub(k as u32), c)
                            }
                        })
                        .collect()
                })
                .collect()
        };
        let terms: Vec<Vec<Vec<f64>>> = classes
            .iter()
            .map(|class| {
                let mut sum: Vec<Vec<f64>> = vec![unit(top)];
                for (print, n) in class {
                    let f = print_terms(print, *n);
                    let mut next =
                        vec![vec![0.0; top + 1]; (sum.len() + f.len() - 1).min(count as usize + 1)];
                    for (m, g) in sum.iter().enumerate() {
                        for (c, h) in f.iter().enumerate() {
                            if m + c < next.len() {
                                add_product(&mut next[m + c], g, h);
                            }
                        }
                    }
                    sum = next;
                }
                sum
            })
            .collect();
        let size = count as usize;
        let mut bound = vec![vec![0.0; size + 1]; terms.len() + 1];
        bound[terms.len()][0] = 1.0;
        for j in (0..terms.len()).rev() {
            for r in 0..=size {
                bound[j][r] = (0..=r.min(terms[j].len() - 1))
                    .map(|m| terms[j][m].iter().sum::<f64>() * bound[j + 1][r - m])
                    .fold(0.0, f64::max);
            }
        }
        let scale = if weighed {
            // Every split's weight summed: the polynomial of the pool's weights, at `top`.
            let mut all = unit(top);
            for (print, n) in &chance.pool {
                let w: Vec<f64> = (0..=top)
                    .map(|k| if k as u32 <= *n { weight(print, k) } else { 0.0 })
                    .collect();
                let mut next = vec![0.0; top + 1];
                add_product(&mut next, &all, &w);
                all = next;
            }
            let all = all[top];
            if prizes_kind {
                1.0 / all
            } else {
                let deck = chance
                    .pool
                    .iter()
                    .map(|(_, n)| n)
                    .sum::<u32>()
                    .saturating_sub(prizes);
                1.0 / choose(deck, count) / all
            }
        } else {
            1.0 / choose(chance.pool.iter().map(|(_, n)| n).sum(), count)
        };
        Draw {
            chance: chance.clone(),
            classes,
            count,
            unknown: chance.unknown.is_some(),
            top,
            terms,
            bound,
            scale,
            low: f64::INFINITY,
            high: f64::INFINITY,
            done: false,
            within: None,
            class_order: false,
        }
    }

    /// The next pass: the splits with chance below the last pass's least and at least a
    /// sixteenth of it (all that are left once that falls under 1e-16).
    fn pass(&mut self) -> Vec<(Vec<u32>, f64)> {
        self.high = self.low;
        self.low = if self.high.is_infinite() {
            1.0 / 16.0
        } else {
            self.high / 16.0
        };
        if self.low < 1e-16 {
            self.low = 0.0;
            self.done = true;
        }
        let mut out = Vec::new();
        let mut counts = Vec::with_capacity(self.terms.len());
        let mut used = self.within.as_ref().map_or(Vec::new(), |(_, c)| vec![0; c.len()]);
        self.walk(
            0,
            self.count as usize,
            &unit(self.top),
            &mut counts,
            &mut used,
            &mut out,
        );
        out
    }

    fn walk(
        &self,
        j: usize,
        left: usize,
        q: &[f64],
        counts: &mut Vec<u32>,
        used: &mut [u32],
        out: &mut Vec<(Vec<u32>, f64)>,
    ) {
        if j == self.terms.len() {
            let p = self.scale * q[self.top];
            let within = self.within.as_ref().is_none_or(|(_, c)| c.as_slice() == used);
            if left == 0 && within && p > 0.0 && p >= self.low && p < self.high {
                out.push((counts.clone(), p));
            }
            return;
        }
        for m in 0..=left.min(self.terms[j].len() - 1) {
            // Within one group: no more of a class of its key than the group has.
            if let Some((of, c)) = &self.within
                && used[of[j]] + m as u32 > c[of[j]]
            {
                break;
            }
            let mut next = vec![0.0; self.top + 1];
            add_product(&mut next, q, &self.terms[j][m]);
            let most = self.scale * next.iter().sum::<f64>() * self.bound[j + 1][left - m];
            if most <= 0.0 || most * (1.0 + 1e-9) < self.low {
                continue;
            }
            counts.push(m as u32);
            if let Some((of, _)) = &self.within {
                used[of[j]] += m as u32;
            }
            self.walk(j + 1, left - m, &next, counts, used, out);
            if let Some((of, _)) = &self.within {
                used[of[j]] -= m as u32;
            }
            counts.pop();
        }
    }

    /// One outcome with these counts of each class. A deck the player knows: a class's prints
    /// in pool order, class by class; else the first set, in the engine's order (pool order,
    /// the most copies of each print first), the weights allow.
    fn outcome(&self, counts: &[u32]) -> Option<Outcome> {
        if !self.unknown {
            return Some(Outcome::Cards(representative(&self.classes, counts)));
        }
        let class_of = |print: &str| {
            self.classes
                .iter()
                .position(|c| c.iter().any(|(p, _)| p == print))
                .expect("a pool print has a class")
        };
        // The pool in the engine's order, or class by class in the classes' own order.
        let order: Vec<(Print, u32, usize)> = if self.class_order {
            self.classes
                .iter()
                .enumerate()
                .flat_map(|(c, class)| class.iter().map(move |(p, n)| (p.clone(), *n, c)))
                .collect()
        } else {
            self.chance
                .pool
                .iter()
                .map(|(p, n)| (p.clone(), *n, class_of(p)))
                .collect()
        };
        let mut left = counts.to_vec();
        let mut set = Vec::new();
        self.first_allowed(&order, &mut left, &mut set)
    }

    fn first_allowed(
        &self,
        order: &[(Print, u32, usize)],
        left: &mut Vec<u32>,
        set: &mut Vec<Print>,
    ) -> Option<Outcome> {
        let Some(((print, n, c), after)) = order.split_first() else {
            let outcome = Outcome::Cards(set.clone());
            return (left.iter().all(|&l| l == 0) && self.chance.probability(&outcome) > 0.0)
                .then_some(outcome);
        };
        let c = *c;
        for k in (0..=left[c].min(*n)).rev() {
            // The classes' counts must still fit in the prints after this one.
            left[c] -= k;
            let fits = left[c]
                <= after
                    .iter()
                    .filter(|(_, _, cc)| *cc == c)
                    .map(|(_, n, _)| n)
                    .sum::<u32>();
            if fits {
                set.extend(std::iter::repeat_n(print.clone(), k as usize));
                if let Some(o) = self.first_allowed(after, left, set) {
                    return Some(o);
                }
                set.truncate(set.len() - k as usize);
            }
            left[c] += k;
        }
        None
    }
}

fn unit(top: usize) -> Vec<f64> {
    let mut u = vec![0.0; top + 1];
    u[0] = 1.0;
    u
}

/// Adds `a` times `b` to `into`, polynomials cut at `into`'s degree.
fn add_product(into: &mut [f64], a: &[f64], b: &[f64]) {
    for (i, x) in a.iter().enumerate().filter(|(_, x)| **x != 0.0) {
        for (j, y) in b.iter().enumerate().take(into.len().saturating_sub(i)) {
            into[i + j] += x * y;
        }
    }
}

/// The groups as listed before #187: every class count from the engine's every hand when the
/// deck is weighed. The tests check the lazy listing against it.
#[cfg(test)]
pub(crate) fn listed_whole(
    map: &Map,
    s: &Session,
    chance: &Chance,
    player: Player,
) -> Option<Vec<(Outcome, f64)>> {
    let count = match chance.kind {
        ChanceKind::CoinFlip => return Some(chance.outcomes()),
        ChanceKind::Cards { player: p, count } | ChanceKind::Prizes { player: p, count } if p == player => {
            count
        }
        _ => return None,
    };
    Some(listed_whole_of(chance, &classes(map, s, chance, player), count))
}

/// As `listed_whole`, by these classes of the pool.
#[cfg(test)]
pub(crate) fn listed_whole_of(
    chance: &Chance,
    classes: &[Vec<(Print, u32)>],
    count: u32,
) -> Vec<(Outcome, f64)> {
    let class_of = |print: &str| {
        classes
            .iter()
            .position(|c| c.iter().any(|(p, _)| p == print))
            .expect("a pool print has a class")
    };
    let mut out: Vec<(Vec<u32>, Outcome, f64)> = Vec::new();
    if chance.unknown.is_none() {
        let sizes: Vec<u32> = classes.iter().map(|c| c.iter().map(|(_, n)| n).sum()).collect();
        let all = choose(sizes.iter().sum(), count);
        for counts in splits(&sizes, count) {
            let ways: f64 = sizes.iter().zip(&counts).map(|(&n, &k)| choose(n, k)).product();
            let prints = representative(classes, &counts);
            out.push((counts, Outcome::Cards(prints), ways / all));
        }
    } else {
        let mut at: std::collections::HashMap<Vec<u32>, usize> = std::collections::HashMap::new();
        for (outcome, p) in chance.outcomes() {
            let Outcome::Cards(prints) = &outcome else {
                unreachable!("a draw's outcomes are cards");
            };
            let mut counts = vec![0; classes.len()];
            for print in prints {
                counts[class_of(print)] += 1;
            }
            match at.get(&counts) {
                Some(&i) => out[i].2 += p,
                None => {
                    at.insert(counts.clone(), out.len());
                    out.push((counts, outcome, p));
                }
            }
        }
    }
    out.into_iter()
        .filter(|(_, _, p)| *p > 0.0)
        .map(|(_, o, p)| (o, p))
        .collect()
}

/// Every way to split `count` cards over classes of these sizes.
#[cfg(test)]
fn splits(sizes: &[u32], count: u32) -> Vec<Vec<u32>> {
    let Some((&last, rest)) = sizes.split_last() else {
        return if count == 0 { vec![Vec::new()] } else { Vec::new() };
    };
    let mut out = Vec::new();
    for k in 0..=last.min(count) {
        for mut split in splits(rest, count - k) {
            split.push(k);
            out.push(split);
        }
    }
    out
}

/// One outcome with these counts of each class: a class's prints in pool order.
fn representative(classes: &[Vec<(Print, u32)>], counts: &[u32]) -> Vec<Print> {
    let mut prints = Vec::new();
    for (class, &k) in classes.iter().zip(counts) {
        let mut left = k;
        for (print, n) in class {
            let take = left.min(*n);
            prints.extend(std::iter::repeat_n(print.clone(), take as usize));
            left -= take;
        }
    }
    prints
}

fn choose(n: u32, k: u32) -> f64 {
    if k > n {
        return 0.0;
    }
    (0..k).fold(1.0, |acc, i| acc * (n - i) as f64 / (i + 1) as f64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::testing::{DRAW_4_SUPPORTER, cards, in_hand, your_turn_1_going_second};
    use crate::engine::Command;
    use crate::game::record::Contents;
    use crate::solver::CardGroup;
    use crate::solver::map::graph::{At, Group};

    const MAKUHITA: &str = "MEG-72";
    const RIOLU: &str = "MEG-76";
    const HARIYAMA: &str = "MEG-73";
    const FIGHTING: &str = "MEE-14";
    const SWITCH: &str = "MEG-130";

    /// Going second at your first turn: Makuhita Active (Retreat Cost 2, no Energy), Riolu
    /// Benched; Switch, Draw 4 Supporter and Fighting Energy in the hand, Hariyama besides.
    fn board() -> Session<'static> {
        let deck: Contents = vec![
            (MAKUHITA.into(), 1),
            (RIOLU.into(), 1),
            (SWITCH.into(), 1),
            (DRAW_4_SUPPORTER.into(), 1),
            (FIGHTING.into(), 4),
            (HARIYAMA.into(), 52),
        ];
        let hand = [
            MAKUHITA,
            RIOLU,
            SWITCH,
            DRAW_4_SUPPORTER,
            FIGHTING,
            HARIYAMA,
            HARIYAMA,
        ];
        your_turn_1_going_second(deck, &hand, 1, &[HARIYAMA; 6], HARIYAMA)
    }

    fn prints() -> Vec<Print> {
        [MAKUHITA, RIOLU, SWITCH, DRAW_4_SUPPORTER, FIGHTING, HARIYAMA]
            .map(String::from)
            .to_vec()
    }

    #[test]
    fn prints_that_meet_the_same_pieces_are_one_draw_group() {
        // The goal "Riolu or Makuhita in the hand": both meet only it (and the deck piece the
        // draw reads), are the source of no way, and no way puts them into play: one key.
        let goal = Piece::InHand(Group::of(&CardGroup {
            names: vec!["Riolu".into(), "Makuhita".into()],
            prints: Vec::new(),
        }));
        let map = Map::build(cards(), &prints(), goal);
        let s = board();
        let live = live_ways(&map, &s, 0);
        let riolu = key(&map, &live, RIOLU).unwrap();
        assert_eq!(key(&map, &live, MAKUHITA), Some(riolu.clone()));
        assert_eq!(riolu.apart, None);
        // Draw 4 Supporter is a way of its own: a class of its own. Switch meets nothing here.
        assert_ne!(key(&map, &live, DRAW_4_SUPPORTER), Some(riolu));
        assert_eq!(key(&map, &live, SWITCH), None);
    }

    #[test]
    fn a_way_dead_for_the_turn_stops_its_cards_being_kept_apart() {
        // "Riolu in the Active Spot": Fighting Energy is a way to the Retreat Cost paid by the
        // turn's attachment, so it is kept apart (by print: the engine judges it in play).
        let goal = Piece::Pokemon {
            cards: Group::of(&CardGroup {
                names: vec!["Riolu".into()],
                prints: Vec::new(),
            }),
            at: At::Active,
        };
        let map = Map::build(cards(), &prints(), goal);
        let mut s = board();
        let live = live_ways(&map, &s, 0);
        let energy = key(&map, &live, FIGHTING).unwrap();
        assert_eq!(energy.apart.as_deref(), Some(FIGHTING));
        assert!(key(&map, &live, SWITCH).is_some());
        // The attachment made: every way that needs it is dead for the turn, so a Fighting
        // Energy drawn is counted with the other cards.
        let card = in_hand(&s, FIGHTING)[0];
        let onto = s.state().players[0].active.as_ref().unwrap().stack[0];
        s.submit(Command::AttachEnergy { card, onto }).unwrap();
        let live = live_ways(&map, &s, 0);
        assert_eq!(key(&map, &live, FIGHTING), None);
        assert!(key(&map, &live, SWITCH).is_some());
    }

    #[test]
    fn splits_cover_every_count_within_each_class() {
        assert_eq!(
            splits(&[1, 3], 2),
            [vec![2, 0], vec![1, 1], vec![0, 2]]
                .into_iter()
                .filter(|s| s[0] <= 1)
                .collect::<Vec<_>>()
        );
        let total: f64 = splits(&[1, 2, 5], 3)
            .iter()
            .map(|s| choose(1, s[0]) * choose(2, s[1]) * choose(5, s[2]))
            .sum();
        assert_eq!(total, choose(8, 3));
    }
}
