//! `Effect::Attach`: the player attaches cards to their Pokémon.

use crate::card_data::{Card, Cards, Kind};
use crate::engine::setup::at;
use crate::engine::{Choice, ChoiceKind, EngineError, Input, Pause, Pick, Session, Step};
use crate::game::action::{ChangeKind, Seen, Zone};
use crate::game::record::Contents;
use crate::game::{Id, Player};

use super::shared::answer::{cards_of, one_card};
use super::shared::attaching::{AttachOnto, Share};
use super::shared::deck_search::{SearchDeck, new_cards};
use super::shared::filter::{Filter, passes};
use super::shared::moving_cards::{discard_found, put_found};
use super::shared::running::{in_attack, user};
use super::{Effect, Handler, NextStep, another};

/// Where an `Attach` takes its cards from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttachFrom {
    Zone(Zone),
    /// Attached to one of the player's Pokémon: "move … from 1 of your Pokémon to another of your
    /// Pokémon". It adds no Energy to those in play, and isn't attaching to an effect that asks for
    /// that (TPCi Rules Team, 2022-02-24, https://compendium.pokegym.net/ruling/1653/).
    AnotherPokemon,
}

impl From<Zone> for AttachFrom {
    fn from(zone: Zone) -> AttachFrom {
        AttachFrom::Zone(zone)
    }
}

/// The engine's side of `Effect::Attach`.
pub(super) struct Attach;

impl Handler for Attach {
    fn does_nothing(
        &self,
        s: &Session,
        player: Player,
        card: Id,
        _before: &[Effect],
        effect: &Effect,
    ) -> bool {
        let &Effect::Attach {
            from,
            ref filter,
            ref to,
            to_hand,
            ..
        } = effect
        else {
            another(effect)
        };
        // A search: what it might find is hidden.
        if from == AttachFrom::Zone(Zone::Deck) {
            return s.state.players[player as usize].deck.size() == 0
                || (to_hand == 0 && to.list(s, player, card).is_empty());
        }
        let onto = to.list(s, player, card);
        attachable(s, player, from, filter, &onto).is_some_and(|cards| cards.is_empty()) || onto.is_empty()
    }

    fn run(&self, s: &mut Session, player: Player, effect: &Effect) -> Result<Option<Pause>, EngineError> {
        match *effect {
            // "For each of those Pokémon, search your deck": the player says which before they see it.
            Effect::Attach {
                from: AttachFrom::Zone(Zone::Deck),
                count,
                ref to,
                ..
            } if to.share == Share::OneEach => {
                let targets = s.listed(|| to.list(s, player, user(s)));
                let max = count.max.min(targets.len() as u32);
                if max == 0 {
                    return Ok(None);
                }
                let choice = Choice {
                    player,
                    kind: to.asks(),
                    options: targets.into_iter().map(Pick::Card).collect(),
                    min: count.least(in_attack(s)).min(max),
                    max,
                    only: Vec::new(),
                    alike: Vec::new(),
                };
                Ok(Some(Pause::Choice(choice)))
            }
            Effect::Attach {
                from: AttachFrom::Zone(Zone::Deck),
                ..
            } => {
                s.queue.push_front(SearchDeck::step(player, effect, Vec::new()));
                Ok(None)
            }
            // Several cards already in play may be on several Pokémon: not built.
            Effect::Attach {
                from,
                ref filter,
                count,
                ref to,
                ..
            } if from == AttachFrom::Zone(Zone::Discard)
                || (from == AttachFrom::AnotherPokemon && count.max == 1) =>
            {
                let onto = to.list(s, player, user(s));
                let found =
                    s.listed(|| attachable(s, player, from, filter, &onto).expect("a place it takes from"));
                // A card's attach is checked before (`does_nothing`); an attack's does nothing
                // without a card or a Pokémon for it.
                let room = to.room(onto.len());
                let max = count.max.min(found.len() as u32).min(room);
                if max == 0 {
                    return Ok(None);
                }
                let choice = Choice {
                    player,
                    kind: match from {
                        AttachFrom::AnotherPokemon => ChoiceKind::Attached,
                        AttachFrom::Zone(_) => ChoiceKind::Search,
                    },
                    options: found.into_iter().map(Pick::Card).collect(),
                    min: match from {
                        AttachFrom::AnotherPokemon => count.least(in_attack(s)).min(max),
                        AttachFrom::Zone(zone) => count.fewest(zone, filter.is_any(), in_attack(s), max),
                    },
                    max,
                    only: Vec::new(),
                    alike: Vec::new(),
                };
                Ok(Some(Pause::Choice(choice)))
            }
            _ => Err(EngineError::Unsupported(
                "an attach from anywhere but the discard pile or the deck, or of several cards already in play",
            )),
        }
    }

    fn resume(
        &self,
        s: &mut Session,
        player: Player,
        effect: &Effect,
        input: Input,
    ) -> Result<(), EngineError> {
        let &Effect::Attach { from, ref to, .. } = effect else {
            another(effect)
        };
        let chosen = cards_of(input);
        // The Pokémon chosen before the search: the others get none.
        if from == AttachFrom::Zone(Zone::Deck) {
            let mut left_out = to.list(s, player, user(s));
            left_out.retain(|id| !chosen.contains(id));
            if !chosen.is_empty() {
                s.queue.push_front(SearchDeck::step(player, effect, left_out));
            }
            return Ok(());
        }
        // "Up to": none chosen.
        if chosen.is_empty() {
            return Ok(());
        }
        s.queue.push_front(Step::next(AttachOnto {
            player,
            cards: chosen,
            effect: effect.clone(),
            to: to.clone(),
            given: Vec::new(),
        }));
        Ok(())
    }

    fn choose_found(
        &self,
        s: &mut Session,
        player: Player,
        effect: &Effect,
        pool: &Contents,
        left_out: &[Id],
    ) -> Result<Option<Pause>, EngineError> {
        let &Effect::Attach {
            ref filter,
            count,
            ref to,
            different_types,
            to_hand,
            ..
        } = effect
        else {
            another(effect)
        };
        let found: Vec<(&str, u32)> = pool
            .iter()
            .filter(|(print, _)| s.cards.of_print(print).is_some_and(|c| filter.passes(c)))
            .map(|(print, n)| (print.as_str(), *n))
            .collect();
        let there = s.listed(|| to.list(s, player, user(s)));
        let there = there.iter().filter(|id| !left_out.contains(id)).count();
        let most = count
            .max
            .min(s.state.players[player as usize].deck.count)
            .min(to.room(there).saturating_add(to_hand));
        // Sets of cards no two of which are of one type.
        let only = match different_types {
            true => sets_of_different_types(s.cards, &found, most),
            false => Vec::new(),
        };
        let options: Vec<Pick> = found
            .iter()
            .flat_map(|(print, n)| std::iter::repeat_n(Pick::Print(print.to_string()), *n as usize))
            .collect();
        let max = match different_types {
            true => only.iter().map(|set| set.len() as u32).max().unwrap_or(0),
            false => most.min(options.len() as u32),
        };
        if max == 0 {
            return Ok(None);
        }
        let choice = Choice {
            player,
            kind: ChoiceKind::Search,
            options,
            min: count.fewest(Zone::Deck, filter.is_any(), in_attack(s), max),
            max,
            only,
            alike: Vec::new(),
        };
        Ok(Some(Pause::Choice(choice)))
    }

    /// The cards found in the deck come out of it, and go where its text says.
    fn take_found(
        &self,
        s: &mut Session,
        player: Player,
        effect: &Effect,
        left_out: &[Id],
        picks: Vec<Pick>,
    ) -> Result<(), EngineError> {
        let &Effect::Attach { reveal, .. } = effect else {
            another(effect)
        };
        if picks.is_empty() {
            return Ok(());
        }
        let new = new_cards(s, picks);
        let cards: Vec<Id> = new.iter().map(|card| card.id).collect();
        s.change(ChangeKind::FromDeck {
            player,
            cards: new,
            to: at(Zone::Pending),
            seen: reveal.then_some(Seen::All),
        })?;
        share_found(s, player, effect, cards, left_out, 0)
    }
}

/// An `Attach` that puts some of the `cards` it found into the hand and attaches the others: which
/// is the next for the hand, where `in_hand` are already.
#[derive(Debug)]
struct AttachFound {
    player: Player,
    cards: Vec<Id>,
    effect: Effect,
    left_out: Vec<Id>,
    in_hand: u32,
}

impl NextStep for AttachFound {
    fn effect(&self) -> Option<&Effect> {
        Some(&self.effect)
    }

    fn names(&self, id: Id) -> bool {
        self.cards.contains(&id) || self.left_out.contains(&id)
    }

    fn exec(&self, _s: &mut Session) -> Result<Option<Pause>, EngineError> {
        let &AttachFound {
            player, ref cards, ..
        } = self;
        let choice = Choice {
            player,
            kind: ChoiceKind::Search,
            options: cards.iter().copied().map(Pick::Card).collect(),
            min: 1,
            max: 1,
            only: Vec::new(),
            alike: Vec::new(),
        };
        Ok(Some(Pause::Choice(choice)))
    }

    fn resume(&self, s: &mut Session, input: Input) -> Result<(), EngineError> {
        let card = one_card(input);
        let mut cards = self.cards.clone();
        cards.retain(|&id| id != card);
        put_found(s, vec![card], Zone::Hand)?;
        share_found(
            s,
            self.player,
            &self.effect,
            cards,
            &self.left_out,
            self.in_hand + 1,
        )
    }
}

/// Each of the `cards` an `Attach` found, waiting among the player's pending ones, goes to one place:
/// first into the hand, as many as its text says (`in_hand` are there already), then onto the Pokémon.
fn share_found(
    s: &mut Session,
    player: Player,
    effect: &Effect,
    cards: Vec<Id>,
    left_out: &[Id],
    in_hand: u32,
) -> Result<(), EngineError> {
    let &Effect::Attach { to_hand, ref to, .. } = effect else {
        another(effect)
    };
    let more = to_hand - in_hand;
    if cards.is_empty() {
        return Ok(());
    }
    if cards.len() as u32 <= more {
        return put_found(s, cards, Zone::Hand);
    }
    s.queue.push_front(match more {
        0 => Step::next(AttachOnto {
            player,
            cards,
            effect: effect.clone(),
            to: to.clone(),
            given: left_out.to_vec(),
        }),
        _ => Step::next(AttachFound {
            player,
            cards,
            effect: effect.clone(),
            left_out: left_out.to_vec(),
            in_hand,
        }),
    });
    Ok(())
}

/// The cards that pass `filter` an `Attach` may take: those of the discard pile, in pile order, or
/// those attached to the player's Pokémon (the Active's first) that another of `onto` may get. None:
/// not from there.
fn attachable(
    s: &Session,
    player: Player,
    from: AttachFrom,
    filter: &Filter,
    onto: &[Id],
) -> Option<Vec<Id>> {
    match from {
        AttachFrom::Zone(Zone::Discard) => Some(discard_found(s, player, filter)),
        AttachFrom::Zone(_) => None,
        AttachFrom::AnotherPokemon => {
            let me = &s.state.players[player as usize];
            let holders = me.active.iter().chain(&me.bench);
            Some(
                holders
                    .filter(|pk| onto.iter().any(|&id| id != pk.stack[0]))
                    .flat_map(|pk| pk.attached.iter().copied())
                    .filter(|&id| passes(s, id, filter))
                    .collect(),
            )
        }
    }
}

/// Every set of up to `most` of these cards no two of which are of one type, none among them (the
/// deck is hidden, so a search may find none). A card of no type is like no other.
fn sets_of_different_types(cards: &Cards, found: &[(&str, u32)], most: u32) -> Vec<Vec<Pick>> {
    let alike = |a: &str, b: &str| {
        let (card, other) = (cards.of_print(a), cards.of_print(b));
        a == b
            || card
                .zip(other)
                .is_some_and(|(card, other)| share_a_type(card, other))
    };
    let mut sets: Vec<Vec<&str>> = vec![Vec::new()];
    for (print, _) in found {
        let with: Vec<Vec<&str>> = sets
            .iter()
            .filter(|set| (set.len() as u32) < most && !set.iter().any(|other| alike(print, other)))
            .map(|set| set.iter().copied().chain([*print]).collect())
            .collect();
        sets.extend(with);
    }
    let picks = |set: Vec<&str>| set.into_iter().map(|p| Pick::Print(p.into())).collect();
    sets.into_iter().map(picks).collect()
}

/// Whether the two cards have a type in common, as `Filter::passes` reads it.
fn share_a_type(a: &Card, b: &Card) -> bool {
    let types = |card: &Card| match card.kind {
        Kind::Pokemon => card.types.clone(),
        Kind::Energy => card.provides.iter().cloned().collect(),
        Kind::Trainer | Kind::Blank => Vec::new(),
    };
    types(a).iter().any(|t| types(b).contains(t))
}
