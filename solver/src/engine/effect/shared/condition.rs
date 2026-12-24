//! What a step's text depends on.

use crate::card_data::Cards;
use crate::cards;
use crate::engine::{Session, UnstatedFact};
use crate::game::action::{ChangeKind, Zone};
use crate::game::queries::{
    KnockedOutHow, knocked_out_last_turn, knocked_out_last_turn_that, prizes_remaining,
    supporter_played_that, supporter_played_this_turn,
};
use crate::game::{Id, Player, State};

use super::filter::{Filter, Property, Type};
use super::pokemon::Whose;

/// Something about the table a step's text depends on, checked as the step runs.
#[derive(Clone, Debug, PartialEq)]
pub enum Condition {
    /// `whose` side has exactly this many Prize cards remaining.
    PrizesRemaining { whose: Whose, n: u32 },
    /// Any of the player's Pokémon whose top card passed the filter were Knocked Out during their
    /// opponent's last turn (`queries::knocked_out_last_turn`, `knocked_out_last_turn_that`).
    KnockedOutLastTurn(Filter),
    /// The player has played a Supporter that passes the filter this turn ("if you played Janine's Secret
    /// Art from your hand this turn"; `queries::supporter_played_that`).
    SupporterPlayed(Filter),
    /// An earlier step of this effect drew a card ("If you drew any cards in this way").
    DrewCards,
    /// The player has a Pokémon in play whose top card passes `filter` ("if you have Solrock in
    /// play", "if you have any Tera Pokémon in play"), or on the Bench only ("if you have Lunatone
    /// on your Bench").
    InPlay { filter: Filter, bench: bool },
    /// The player has more Prize cards remaining than their opponent.
    MorePrizes,
    /// `whose` side has `n` or fewer Prize cards remaining ("if your opponent has 3 or fewer
    /// Prize cards remaining").
    PrizesAtMost { whose: Whose, n: u32 },
    /// An earlier step of this effect put a card into a deck ("If they put any cards on the
    /// bottom of their deck in this way").
    PutAnyInDeck,
    /// The Pokémon using the Ability is the player's Active ("if this Pokémon is in the Active
    /// Spot").
    ThisPokemonActive,
    /// An earlier step of this effect switched the player's Active ("If you do", after a
    /// switch).
    Switched,
    /// An earlier step of this effect attached a card to the player's Active ("If you attached
    /// Energy to your Active Pokémon in this way").
    AttachedToActive,
    /// A Stadium with this name is in play, either player's ("If Festival Grounds is in
    /// play").
    StadiumInPlay(&'static str),
    /// The opponent's Active Pokémon's top card passes the filter ("If your opponent's Active
    /// Pokémon is a Pokémon ex").
    OpponentsActive(Filter),
    /// The Pokémon whose Ability or attack it is has an Energy attached that provides this
    /// type, as provided on that Pokémon now (`cards::energy_provided`): "if this Pokémon has
    /// any Darkness Energy attached".
    ThisPokemonHasEnergy(Type),
}

impl Condition {
    /// `source` is the card played or the Pokémon using its Ability (any card of it).
    pub(in crate::engine) fn holds(&self, s: &Session, player: Player, source: Id) -> bool {
        match *self {
            Condition::ThisPokemonActive => s.state.players[player as usize]
                .active
                .as_ref()
                .is_some_and(|pk| pk.stack.contains(&source)),
            Condition::PrizesRemaining { whose, n } => prizes_remaining(&s.state, whose.of(player)) == n,
            // Not known counts on nothing; what asks it is refused first (`not_stated`).
            Condition::KnockedOutLastTurn(ref filter) => {
                knocked_out(&s.state, s.cards, player, filter) == Some(true)
            }
            Condition::SupporterPlayed(ref filter) => {
                supporter_played(&s.state, s.cards, player, filter) == Some(true)
            }
            Condition::PrizesAtMost { whose, n } => prizes_remaining(&s.state, whose.of(player)) <= n,
            Condition::DrewCards => s.building.as_ref().is_some_and(|b| {
                b.action.changes.iter().any(
                    |c| matches!(&c.kind, ChangeKind::Draw { player: p, cards } if *p == player && !cards.is_empty()),
                )
            }),
            Condition::Switched => s.building.as_ref().is_some_and(|b| {
                b.action
                    .changes
                    .iter()
                    .any(|c| matches!(c.kind, ChangeKind::Switch { player: p, .. } if p == player))
            }),
            Condition::AttachedToActive => {
                let active = s.state.players[player as usize].active.as_ref();
                let onto_it = |zone: Zone| matches!(zone, Zone::Attached { on } if active.is_some_and(|pk| pk.stack[0] == on));
                s.building.as_ref().is_some_and(|b| {
                    b.action
                        .changes
                        .iter()
                        .any(|c| matches!(&c.kind, ChangeKind::Move { to, .. } if onto_it(to.zone)))
                })
            }
            Condition::PutAnyInDeck => s.building.as_ref().is_some_and(|b| {
                b.action
                    .changes
                    .iter()
                    .any(|c| matches!(&c.kind, ChangeKind::ToDeck { cards, .. } if !cards.is_empty()))
            }),
            Condition::StadiumInPlay(name) => s
                .state
                .stadium
                .iter()
                .any(|&id| s.card(id).is_some_and(|c| c.name == name)),
            Condition::OpponentsActive(ref filter) => s.state.players[1 - player as usize]
                .active
                .as_ref()
                .and_then(|pk| s.card(*pk.stack.last()?))
                .is_some_and(|c| filter.passes(c)),
            Condition::ThisPokemonHasEnergy(t) => {
                let me = &s.state.players[player as usize];
                let Some(pk) = me.active.iter().chain(&me.bench).find(|pk| pk.stack.contains(&source)) else {
                    return false;
                };
                let Some(holder) = pk.stack.last().and_then(|&id| s.card(id)) else {
                    return false;
                };
                pk.attached.iter().any(|&id| {
                    s.card(id).is_some_and(|c| {
                        cards::energy_provided(c, holder)
                            .iter()
                            .any(|u| u.counts_for(t.name()))
                    })
                })
            }
            Condition::InPlay { ref filter, bench } => {
                let me = &s.state.players[player as usize];
                me.active
                    .iter()
                    .filter(|_| !bench)
                    .chain(&me.bench)
                    .any(|pk| pk.stack.last().and_then(|&id| s.card(id)).is_some_and(|c| filter.passes(c)))
            }
            Condition::MorePrizes => {
                prizes_remaining(&s.state, player) > prizes_remaining(&s.state, 1 - player)
            }
        }
    }

    /// Whether the condition reads only facts that can't change for the rest of the turn
    /// (`docs/game-format.md`, "State and query registry", the Fixed for the turn column).
    /// Nothing during a turn writes an earlier turn's history, so a query of only that is fixed.
    pub fn is_fixed_for_the_turn(&self) -> bool {
        match self {
            Condition::KnockedOutLastTurn(_) => true,
            // Prizes are taken during a turn (a Knock Out by an Ability or an attack); the
            // others read the table, or what an earlier step of the effect did.
            Condition::PrizesRemaining { .. }
            | Condition::PrizesAtMost { .. }
            | Condition::MorePrizes
            | Condition::DrewCards
            | Condition::InPlay { .. }
            | Condition::StadiumInPlay(_)
            | Condition::OpponentsActive(_)
            | Condition::PutAnyInDeck
            | Condition::ThisPokemonActive
            | Condition::ThisPokemonHasEnergy(_)
            | Condition::Switched
            | Condition::AttachedToActive
            | Condition::SupporterPlayed(_) => false,
        }
    }

    /// The fact of this turn or an earlier one the condition asks for, when the record doesn't say it: not
    /// whether it happened (`queries::knows_turn`), or not with which card.
    pub fn not_stated(&self, state: &State, cards: &Cards, player: Player) -> Option<UnstatedFact> {
        match self {
            Condition::KnockedOutLastTurn(filter) => {
                let fact = match knocked_out_last_turn(state, player) {
                    Some(_) => UnstatedFact::WhichKnockedOut,
                    None => UnstatedFact::KnockedOutLastTurn,
                };
                let unknown = knocked_out(state, cards, player, filter).is_none();
                unknown.then_some(fact)
            }
            Condition::SupporterPlayed(filter) => {
                let unknown = supporter_played(state, cards, player, filter).is_none();
                unknown.then_some(UnstatedFact::WhichSupporterPlayed)
            }
            // These read the table, or what an earlier step of the effect did.
            Condition::PrizesRemaining { .. }
            | Condition::PrizesAtMost { .. }
            | Condition::MorePrizes
            | Condition::DrewCards
            | Condition::InPlay { .. }
            | Condition::StadiumInPlay(_)
            | Condition::OpponentsActive(_)
            | Condition::PutAnyInDeck
            | Condition::ThisPokemonActive
            | Condition::ThisPokemonHasEnergy(_)
            | Condition::Switched
            | Condition::AttachedToActive => None,
        }
    }

    /// Whether the condition, for `player`'s card, holds now, when it is fixed for the turn
    /// (`is_fixed_for_the_turn`); `None` when it may change during the turn.
    pub fn fixed_for_the_turn(&self, state: &State, cards: &Cards, player: Player) -> Option<bool> {
        match self {
            Condition::KnockedOutLastTurn(filter) => {
                Some(knocked_out(state, cards, player, filter) == Some(true))
            }
            _ => {
                debug_assert!(!self.is_fixed_for_the_turn(), "{self:?}");
                None
            }
        }
    }

    /// Whether what both players can see shows the condition can't hold when its step runs.
    pub(in crate::engine) fn cannot_hold(&self, s: &Session, player: Player) -> bool {
        match self {
            Condition::PrizesRemaining { .. } | Condition::PrizesAtMost { .. } | Condition::MorePrizes => {
                false
            }
            // The history is public and no step changes it.
            Condition::KnockedOutLastTurn(filter) => {
                knocked_out(&s.state, s.cards, player, filter) != Some(true)
            }
            // Neither does a step play a Supporter; the one being played isn't in the history yet.
            Condition::SupporterPlayed(_) => false,
            Condition::DrewCards => s.state.players[player as usize].deck.size() == 0,
            // The table is public, but a step before this one may change it.
            Condition::InPlay { .. }
            | Condition::StadiumInPlay(_)
            | Condition::OpponentsActive(_)
            | Condition::PutAnyInDeck
            | Condition::ThisPokemonActive
            | Condition::ThisPokemonHasEnergy(_)
            | Condition::Switched
            | Condition::AttachedToActive => false,
        }
    }

    /// Whether it asks which Supporter was played this turn, and not only that one was.
    pub(crate) fn asks_which_supporter(&self) -> bool {
        matches!(self, Condition::SupporterPlayed(filter) if !filter.asks_only(Property::Supporter))
    }
}

/// `Condition::KnockedOutLastTurn`: `None` when the record doesn't say.
fn knocked_out(state: &State, cards: &Cards, player: Player, filter: &Filter) -> Option<bool> {
    // It was a Pokémon: a filter that asks no more doesn't ask which, so it needn't be known.
    if filter.asks_only(Property::Pokemon) {
        return knocked_out_last_turn(state, player);
    }
    let passes = |card: &_| filter.passes(card);
    knocked_out_last_turn_that(state, cards, player, KnockedOutHow::InAnyWay, Some(&passes))
}

/// `Condition::SupporterPlayed`: `None` when the record doesn't say which was played.
fn supporter_played(state: &State, cards: &Cards, player: Player, filter: &Filter) -> Option<bool> {
    // It was a Supporter: the same.
    if filter.asks_only(Property::Supporter) {
        return Some(supporter_played_this_turn(state, cards, player));
    }
    supporter_played_that(state, cards, player, |card| filter.passes(card))
}

#[cfg(test)]
mod tests {
    use crate::cards::dsl::*;

    #[test]
    pub(in crate::engine) fn on_the_bench_counts_only_benched_pokemon_with_the_name() {
        use crate::cards::testing::facing;
        const LUNATONE: &str = "MEG-74";
        const SOLROCK: &str = "MEG-75";
        // Lunatone Active, Solrock Benched.
        let s = facing(&[LUNATONE, SOLROCK], 1, &[], 0);
        let source = s.state().players[0].active.as_ref().unwrap().stack[0];
        let holds = |c: Condition| c.holds(&s, 0, source);
        assert!(holds(in_play_named("Lunatone")));
        assert!(!holds(in_play_named("Lunatone").on_bench()));
        assert!(holds(in_play_named("Solrock").on_bench()));
    }
}
