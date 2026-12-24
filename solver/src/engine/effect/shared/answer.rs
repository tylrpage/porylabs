//! What a player answered a choice with.

use crate::engine::{Input, Pick};
use crate::game::Id;

/// The picks a choice was answered with.
pub(in crate::engine) fn picks_of(input: Input) -> Vec<Pick> {
    match input {
        Input::Picks(picks) => picks,
        input => unreachable!("a choice got {input:?}"),
    }
}

/// The cards a choice among cards was answered with.
pub(in crate::engine) fn cards_of(input: Input) -> Vec<Id> {
    picks_of(input).into_iter().map(card_pick).collect()
}

/// The card a choice of exactly 1 card was answered with.
pub(in crate::engine) fn one_card(input: Input) -> Id {
    card_pick(picks_of(input).into_iter().next().expect("min 1"))
}

pub(in crate::engine) fn card_pick(pick: Pick) -> Id {
    match pick {
        Pick::Card(id) => id,
        p => unreachable!("{p:?} isn't a card"),
    }
}
