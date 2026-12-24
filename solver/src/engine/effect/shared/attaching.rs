//! Attaching cards an effect took to Pokémon: which may get them, how they are shared, and the choice.

use crate::engine::setup::at;
use crate::engine::{Choice, ChoiceKind, EngineError, Input, Pause, Pick, Session, Step};
use crate::game::action::{ChangeKind, Zone};
use crate::game::{Id, Player};

use super::super::{Effect, NextStep};
use super::answer::one_card;
use super::filter::{Filter, passes};
use super::pokemon::{Pokemons, THIS_POKEMON, owner_in_play, this_pokemon};
use super::running::user;

/// The Pokémon an `Attach` or a `Look` may give cards to: those of `among` whose top card
/// passes `filter`, and how the cards are shared among them.
#[derive(Clone, Debug, PartialEq)]
pub struct AttachTo {
    pub among: AttachAmong,
    pub filter: Filter,
    pub share: Share,
}

/// Which Pokémon an effect that attaches cards says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttachAmong {
    /// The Pokémon whose Ability or attack it is.
    ThisPokemon,
    /// Some of the player's own, of their choice.
    Of(Pokemons),
}

/// How the cards an `Attach` takes are shared.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Share {
    /// All on one Pokémon: "to 1 of your … Pokémon".
    AllOnOne,
    /// At most one card on each: "to each of your … Pokémon".
    OneEach,
    /// "in any way you like".
    AnyWay,
}

impl AttachTo {
    /// The Pokémon (by bottom card, the Active first) that may get one now. `source`: the Pokémon
    /// whose Ability or attack it is (any card of it).
    pub(in crate::engine) fn list(&self, s: &Session, player: Player, source: Id) -> Vec<Id> {
        let all = match self.among {
            AttachAmong::ThisPokemon => this_pokemon(s, player, source),
            AttachAmong::Of(among) => among.list(s, player).into_iter().map(|(id, _)| id).collect(),
        };
        all.into_iter()
            .filter(|&id| {
                self.filter.is_any()
                    || crate::engine::turn::top_id(s, owner_in_play(s, id), id)
                        .is_some_and(|top| passes(s, top, &self.filter))
            })
            .collect()
    }

    /// The kind of the choice among them.
    pub(in crate::engine) fn asks(&self) -> ChoiceKind {
        match self.among {
            AttachAmong::Of(Pokemons {
                only: Some(Zone::Bench),
                ..
            }) => ChoiceKind::Benched,
            _ => ChoiceKind::InPlay,
        }
    }

    /// The most cards `pokemon` of them can take.
    pub(in crate::engine) fn room(&self, pokemon: usize) -> u32 {
        match self.share {
            Share::OneEach => pokemon as u32,
            Share::AllOnOne | Share::AnyWay if pokemon > 0 => u32::MAX,
            Share::AllOnOne | Share::AnyWay => 0,
        }
    }
}

/// The cards an effect took, once chosen: which Pokémon they go onto, or the first of them when they
/// may be shared (`effect` is the effect that took them, `to` whom it gives them to).
#[derive(Debug)]
pub(in crate::engine) struct AttachOnto {
    pub(in crate::engine) player: Player,
    pub(in crate::engine) cards: Vec<Id>,
    pub(in crate::engine) effect: Effect,
    pub(in crate::engine) to: AttachTo,
    /// The Pokémon (by bottom card) that may get no more: this step gave them a card already, or
    /// the player left them out before the search.
    pub(in crate::engine) given: Vec<Id>,
}

impl NextStep for AttachOnto {
    fn effect(&self) -> Option<&Effect> {
        Some(&self.effect)
    }

    fn names(&self, id: Id) -> bool {
        self.cards.contains(&id) || self.given.contains(&id)
    }

    fn exec(&self, s: &mut Session) -> Result<Option<Pause>, EngineError> {
        let &AttachOnto {
            player,
            ref cards,
            ref to,
            ref given,
            ..
        } = self;
        let mut targets = s.listed(|| to.list(s, player, user(s)));
        // "To this Pokémon": nothing to choose.
        if to.among == AttachAmong::ThisPokemon {
            let &this = targets.first().ok_or(EngineError::Unsupported(THIS_POKEMON))?;
            return attach(s, cards.clone(), this).map(|()| None);
        }
        if to.share == Share::OneEach {
            targets.retain(|id| !given.contains(id));
        }
        // Another Pokémon than the one it is on.
        targets.retain(|&id| !is_on(s, player, cards[0], id));
        let choice = Choice {
            player,
            kind: to.asks(),
            options: targets.into_iter().map(Pick::Card).collect(),
            min: 1,
            max: 1,
            only: Vec::new(),
            alike: Vec::new(),
        };
        Ok(Some(Pause::Choice(choice)))
    }

    fn resume(&self, s: &mut Session, input: Input) -> Result<(), EngineError> {
        let onto = one_card(input);
        let mut cards = self.cards.clone();
        // All of them, or the first: the others are asked next.
        let now = match self.to.share {
            Share::OneEach | Share::AnyWay => 1,
            Share::AllOnOne => cards.len(),
        };
        let left = cards.split_off(now);
        attach(s, cards, onto)?;
        if !left.is_empty() {
            let mut given = self.given.clone();
            given.push(onto);
            s.queue.push_front(Step::next(AttachOnto {
                player: self.player,
                cards: left,
                effect: self.effect.clone(),
                to: self.to.clone(),
                given,
            }));
        }
        Ok(())
    }
}

/// Whether `card` is attached to the player's Pokémon whose bottom card is `pokemon`.
pub(in crate::engine) fn is_on(s: &Session, player: Player, card: Id, pokemon: Id) -> bool {
    let me = &s.state.players[player as usize];
    let mut mine = me.active.iter().chain(&me.bench);
    mine.any(|pk| pk.stack[0] == pokemon && pk.attached.contains(&card))
}

/// `cards` attached to the Pokémon whose bottom card is `onto`.
pub(in crate::engine) fn attach(s: &mut Session, cards: Vec<Id>, onto: Id) -> Result<(), EngineError> {
    s.change(ChangeKind::Move {
        cards,
        to: at(Zone::Attached { on: onto }),
    })
}
