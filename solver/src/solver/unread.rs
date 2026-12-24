//! Cards whose text nobody has read (`docs/forward-search.md`, "Not known"): a Trainer or a Special
//! Energy with no card file. The engine plays one as blank, with no cost and no condition of its own, so a
//! line that plays one, or puts one on a Pokémon, may be a line the player can't make. The forward
//! search and the exhaustive search the tests compare it with never make one. A Pokémon's text is its
//! Ability and its attacks, parts it is Benched and evolved without. A card with no text (a Basic Energy, a blank
//! card) has nothing to read.
//!
//! Only whether there is a card file is read here, no description.

use std::collections::BTreeSet;

use crate::card_data::{Card, Kind};
use crate::cards;
use crate::engine::{Command, Session};
use crate::game::{Id, Print};

pub(super) fn is_unread(card: &Card) -> bool {
    card.kind != Kind::Pokemon && !card.all_text().is_empty() && cards::of(&card.id).is_none()
}

/// The unread cards in play where a search starts, each with the bottom card of the Pokémon it is on
/// (`None`: the Stadium). A line that has another put one there.
pub(super) struct Unread {
    in_play: BTreeSet<(Id, Option<Id>)>,
    /// Cards with a card file whose text is left out too, for a test (`without_thinning_or`).
    texts: Vec<Print>,
}

impl Unread {
    pub(super) fn at(s: &Session, texts: Vec<Print>) -> Unread {
        Unread {
            in_play: in_play(s).collect(),
            texts,
        }
    }

    /// Whether the command plays or attaches one from the hand, or uses a text left out.
    pub(super) fn is_played(&self, s: &Session, command: &Command) -> bool {
        let state = s.state();
        let from_hand = match command {
            Command::PlayCard { card } | Command::AttachEnergy { card, .. } => Some(*card),
            _ => None,
        };
        let used = match command {
            Command::PlayCard { card } => Some(*card),
            Command::UseStadium => state.stadium.first().copied(),
            Command::UseAbility { pokemon } => {
                let all = state.players.iter();
                let mut all = all.flat_map(|p| p.active.iter().chain(&p.bench));
                let of = all.find(|pk| pk.stack.contains(pokemon));
                // Used from the hand, the card itself.
                Some(of.map_or(*pokemon, |pk| *pk.stack.last().expect("a Pokémon has cards")))
            }
            _ => None,
        };
        let left_out = |card: &Card| self.texts.contains(&card.id);
        from_hand.and_then(|id| s.card(id)).is_some_and(is_unread)
            || used.and_then(|id| s.card(id)).is_some_and(left_out)
    }

    /// Whether an effect on the way here put one into play, or onto another Pokémon.
    pub(super) fn was_put(&self, s: &Session) -> bool {
        in_play(s).any(|there| !self.in_play.contains(&there))
    }
}

fn in_play(s: &Session) -> impl Iterator<Item = (Id, Option<Id>)> {
    let state = s.state();
    let pokemon = state.players.iter().flat_map(|p| p.active.iter().chain(&p.bench));
    let attached = pokemon.flat_map(|pk| pk.attached.iter().map(|&id| (id, Some(pk.stack[0]))));
    let all = attached.chain(state.stadium.iter().map(|&id| (id, None)));
    all.filter(|(id, _)| s.card(*id).is_some_and(is_unread))
}
