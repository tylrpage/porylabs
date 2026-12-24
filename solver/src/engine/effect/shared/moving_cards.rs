//! Cards found in the discard pile or the hand, and where found cards go.

use crate::engine::setup::at;
use crate::engine::{EngineError, Session};
use crate::game::action::{ChangeKind, DeckPos, Zone};
use crate::game::queries::bench_limit;
use crate::game::{Id, Player};

use super::filter::{Filter, passes};

/// The cards in the player's discard pile that pass `filter`, in pile order.
pub(in crate::engine) fn discard_found(s: &Session, player: Player, filter: &Filter) -> Vec<Id> {
    s.state.players[player as usize]
        .discard
        .iter()
        .copied()
        .filter(|&id| passes(s, id, filter))
        .collect()
}

/// The player's cards in hand that pass `filter`, in hand order, but for `card` (the one played).
pub(in crate::engine) fn hand_found(s: &Session, player: Player, card: Id, filter: &Filter) -> Vec<Id> {
    s.state.players[player as usize]
        .hand
        .iter()
        .copied()
        .filter(|&id| id != card && passes(s, id, filter))
        .collect()
}

/// How many cards `to` can take: the free Bench spaces, or any number.
pub(in crate::engine) fn room(s: &Session, player: Player, to: Zone) -> u32 {
    match to {
        Zone::Bench => {
            let bench = s.state.players[player as usize].bench.len();
            bench_limit(&s.state, player).saturating_sub(bench) as u32
        }
        _ => u32::MAX,
    }
}

/// Cards found in the discard pile into `to`: a `move` into the hand, or a `toDeck` into the
/// deck's pool.
pub(in crate::engine) fn put_found(s: &mut Session, cards: Vec<Id>, to: Zone) -> Result<(), EngineError> {
    match to {
        Zone::Deck => s.change(ChangeKind::ToDeck {
            cards,
            pos: DeckPos::Pool,
        }),
        to => s.change(ChangeKind::Move { cards, to: at(to) }),
    }
}
