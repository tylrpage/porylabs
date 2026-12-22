//! The most a position can still be worth to the forward search (`docs/forward-search.md`, "The
//! bound"): the chance that enough of the goal's cards are where the rest of the turn can use
//! them.
//!
//! **What it reads.** A goal names how many of which cards it counts, and the player has so many
//! copies of them. A copy in the prizes counts only when a play that can still be made may take
//! it from there, which relevance reads from the descriptions (`Relevant::out_of_prizes`).
//! Nothing here reads a card file, or says what no card does. Everywhere else a copy counts,
//! wherever it is, so the bound is at least every line's odds.
//!
//! **Which cards are prized** is weighed as the engine's own chance is: the cards the player
//! hasn't seen, each split by its weight (`PrizeWeights`), or for certain once they have looked
//! at their deck. Parts of an And or an Or are checked on the same split.
//!
//! It only says when to stop (`Forward::commands`), so the finished odds are the same without it.

use super::ceiling::{product, splits};
use super::{Goal, choose};
use crate::card_data::{Card, Cards};
use crate::game::knowledge::{OwnDeck, PrizeWeights};
use crate::game::record::Contents;
use crate::game::{Player, Print, State};

/// What the goal counts: `at_least` cards of the set with this number, on the same split.
enum Counted {
    Cards { set: usize, at_least: u32 },
    All(Vec<Counted>),
    Any(Vec<Counted>),
}

impl Counted {
    /// Whether the goal may be met with this many cards of each set.
    fn met(&self, there: &[u32]) -> bool {
        match self {
            Counted::Cards { set, at_least } => there[*set] >= *at_least,
            Counted::All(parts) => parts.iter().all(|part| part.met(there)),
            Counted::Any(parts) => parts.iter().any(|part| part.met(there)),
        }
    }
}

/// One of the player's prints that the goal counts.
struct Named<'a> {
    print: &'a str,
    copies: u32,
    /// The sets it is in, by bit.
    sets: u32,
}

pub(super) struct Bound<'a> {
    cards: &'a Cards,
    player: Player,
    counted: Counted,
    /// The parts of the goal the sets are of.
    parts: Vec<&'a Goal>,
    named: Vec<Named<'a>>,
    /// How many cards the player's decklist has.
    size: u32,
}

/// What the goal's part counts among cards of its own: a Pokémon that carries Energy is one card.
fn at_least(part: &Goal) -> u32 {
    match part {
        Goal::InHand { at_least, .. } | Goal::InPlay { at_least, .. } => *at_least,
        Goal::CanAttack { .. } | Goal::EnergyAttached { .. } => 1,
        Goal::And { .. } | Goal::Or { .. } => 0,
    }
}

fn counts(part: &Goal, print: &str, card: &Card) -> bool {
    match part {
        Goal::InHand { .. } | Goal::InPlay { .. } | Goal::CanAttack { .. } => {
            part.may_tell_apart(print, card)
        }
        // The Energy it asks for isn't counted, which only makes the bound looser.
        Goal::EnergyAttached { pokemon, .. } => card.name == *pokemon,
        Goal::And { .. } | Goal::Or { .. } => false,
    }
}

fn counted<'a>(goal: &'a Goal, parts: &mut Vec<&'a Goal>) -> Counted {
    match goal {
        Goal::And { parts: of } => Counted::All(of.iter().map(|g| counted(g, parts)).collect()),
        Goal::Or { parts: of } => Counted::Any(of.iter().map(|g| counted(g, parts)).collect()),
        part => {
            parts.push(part);
            Counted::Cards {
                set: parts.len() - 1,
                at_least: at_least(part),
            }
        }
    }
}

/// The player's unknown prizes at a position: how many copies of each named print may be among
/// them, of how many cards, and how many are.
struct Unknown {
    named: Vec<u32>,
    all: u32,
    prizes: u32,
}

impl<'a> Bound<'a> {
    /// `None` for a goal of more parts than are told apart here.
    pub(super) fn new(
        cards: &'a Cards,
        goal: &'a Goal,
        player: Player,
        decklist: &Contents,
    ) -> Option<Bound<'a>> {
        let mut parts = Vec::new();
        let counted = counted(goal, &mut parts);
        if parts.len() > 32 {
            return None;
        }
        let named = decklist
            .iter()
            .filter_map(|(print, copies)| {
                let print = cards.print_kept(print)?;
                let sets = sets_of(&parts, print, cards.of_print(print)?);
                (sets != 0).then_some(Named {
                    print,
                    copies: *copies,
                    sets,
                })
            })
            .collect();
        Some(Bound {
            cards,
            player,
            counted,
            named,
            parts,
            size: decklist.iter().map(|(_, n)| n).sum(),
        })
    }

    /// The bound at a position of the player's turn. `out_of_prizes`: the prints a play may still
    /// take from the prizes. `own`: what the player knows of their deck, before their first deck
    /// search.
    pub(super) fn at(
        &self,
        state: &State,
        out_of_prizes: &[Print],
        own: Option<&(OwnDeck, PrizeWeights)>,
    ) -> f64 {
        let me = &state.players[self.player as usize];
        let mut there = vec![0; self.parts.len()];
        for named in &self.named {
            in_sets(&mut there, named.sets, |count| count + named.copies);
        }
        // A goal in play counts the opponent's Stadium too.
        for &id in &state.stadium {
            if state.cards.get(&id).is_some_and(|c| c.owner != self.player)
                && let Some(print) = state.print_of(id)
                && let Some(card) = self.cards.of_print(print)
            {
                in_sets(&mut there, sets_of(&self.parts, print, card), |count| count + 1);
            }
        }
        let stays = |named: &Named| !out_of_prizes.iter().any(|p| p == named.print);
        for id in &me.prizes {
            if let Some(print) = state.print_of(*id)
                && let Some(named) = self.named.iter().find(|n| n.print == print)
                && stays(named)
            {
                in_sets(&mut there, named.sets, |count| count.saturating_sub(1));
            }
        }
        let Some(unknown) = self.unknown(state, own) else {
            return 1.0;
        };
        if unknown.prizes == unknown.all {
            // All of them are prizes.
            for (named, n) in self.named.iter().zip(&unknown.named) {
                if stays(named) {
                    in_sets(&mut there, named.sets, |count| count.saturating_sub(*n));
                }
            }
            return if self.counted.met(&there) { 1.0 } else { 0.0 };
        }
        let mut fewest = there.clone();
        for (named, n) in self.named.iter().zip(&unknown.named) {
            if stays(named) {
                let most = (*n).min(unknown.prizes);
                in_sets(&mut fewest, named.sets, |count| count.saturating_sub(most));
            }
        }
        if self.counted.met(&fewest) {
            return 1.0;
        }
        if !self.counted.met(&there) {
            return 0.0;
        }
        let prized = self.classes(&unknown, own, &stays);
        let (mut met, mut all) = (0.0, 0.0);
        let mut taken = vec![0u32; prized.len()];
        let mut left = there.clone();
        splits(
            &prized,
            0,
            unknown.prizes,
            1.0,
            &mut taken,
            &mut |weight, taken| {
                all += weight;
                left.copy_from_slice(&there);
                for ((sets, ..), n) in prized.iter().zip(taken) {
                    in_sets(&mut left, *sets, |count| count.saturating_sub(*n));
                }
                if self.counted.met(&left) {
                    met += weight;
                }
            },
        );
        if all == 0.0 { 1.0 } else { met / all }
    }

    /// The cards that may be prizes by the sets they are in: how many, and the weight of each count
    /// of them prized.
    fn classes(
        &self,
        unknown: &Unknown,
        own: Option<&(OwnDeck, PrizeWeights)>,
        stays: &dyn Fn(&Named) -> bool,
    ) -> Vec<(u32, u32, Vec<f64>)> {
        let most = unknown.prizes;
        let even = |n: u32| -> Vec<f64> { (0..=most).map(|k| choose(n, k)).collect() };
        let mut classes: Vec<(u32, u32, Vec<f64>)> = Vec::new();
        let mut add =
            |sets: u32, n: u32, weights: Vec<f64>| match classes.iter_mut().find(|(s, ..)| *s == sets) {
                Some((_, size, w)) => {
                    *size += n;
                    *w = product(w, &weights);
                }
                None => classes.push((sets, n, weights)),
            };
        let listed = own.map_or(&[][..], |(_, weights)| &weights.0);
        let mut others = unknown.all;
        for (named, &n) in self.named.iter().zip(&unknown.named) {
            if n > 0 && !listed.iter().any(|(p, _)| p == named.print) {
                others -= n;
                add(if stays(named) { named.sets } else { 0 }, n, even(n));
            }
        }
        // Prints the player saw go back into their deck have weights of their own.
        for (print, weights) in listed {
            let own = own.map(|(own, _)| own).into_iter();
            let lists = own.flat_map(|own| own.known_in_deck.iter().chain(&own.not_seen_yet));
            let n: u32 = lists.filter(|(p, _)| p == print).map(|(_, n)| n).sum();
            let weigh = |k: u32| match k <= n {
                true => weights.get(k as usize).copied().unwrap_or(0.0),
                false => 0.0,
            };
            others -= n;
            let named = self
                .named
                .iter()
                .find(|named| named.print == print && stays(named));
            add(
                named.map_or(0, |named| named.sets),
                n,
                (0..=most).map(weigh).collect(),
            );
        }
        add(0, others, even(others));
        classes
    }

    /// `None` when the record doesn't say what the player knows of their deck.
    fn unknown(&self, state: &State, own: Option<&(OwnDeck, PrizeWeights)>) -> Option<Unknown> {
        let me = &state.players[self.player as usize];
        let of = |list: &Contents| -> Vec<u32> {
            let n = |named: &Named| list.iter().find(|(p, _)| p == named.print).map_or(0, |(_, n)| *n);
            self.named.iter().map(n).collect()
        };
        let size = |list: &Contents| list.iter().map(|(_, n)| n).sum::<u32>();
        let Some(pool) = &me.deck.contents else {
            let (own, _) = own?;
            let (known, unseen) = (of(&own.known_in_deck), of(&own.not_seen_yet));
            return Some(Unknown {
                named: known.iter().zip(&unseen).map(|(a, b)| a + b).collect(),
                all: size(&own.known_in_deck) + size(&own.not_seen_yet),
                prizes: if own.not_seen_yet.is_empty() {
                    0
                } else {
                    own.split_prizes
                },
            });
        };
        // The cards seen nowhere, less the deck's: every one is a prize.
        let mut named: Vec<u32> = self.named.iter().map(|n| n.copies).collect();
        let mut all = self.size;
        for info in state.cards.values().filter(|c| c.owner == self.player) {
            let Some(print) = &info.card else { continue };
            all = all.saturating_sub(1);
            if let Some(i) = self.named.iter().position(|n| n.print == print) {
                named[i] = named[i].saturating_sub(1);
            }
        }
        for (n, in_deck) in named.iter_mut().zip(of(pool)) {
            *n = n.saturating_sub(in_deck);
        }
        let prizes = all.saturating_sub(size(pool));
        Some(Unknown {
            named,
            all: prizes,
            prizes,
        })
    }
}

/// The sets this card is in, by bit.
fn sets_of(parts: &[&Goal], print: &str, card: &Card) -> u32 {
    let of = parts.iter().enumerate();
    of.filter(|(_, part)| counts(part, print, card))
        .fold(0, |sets, (i, _)| sets | 1 << i)
}

/// Changes the count of each of these sets.
fn in_sets(there: &mut [u32], sets: u32, to: impl Fn(u32) -> u32) {
    for (_, count) in there.iter_mut().enumerate().filter(|(i, _)| sets & 1 << i != 0) {
        *count = to(*count);
    }
}
