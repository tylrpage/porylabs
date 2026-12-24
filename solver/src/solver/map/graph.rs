//! The map (ADR 0010, "A graph of unique nodes"): one node per piece and one per way (an
//! effect of the catalogue and the piece it serves), built for one goal at one position, and
//! the lookup from each card and Ability of the decklist to the pieces it meets and the ways it
//! is. Whether a piece holds is read from the position; whether a way is alive, unmet or dead
//! is worked out from its needs, never stored. A piece the engine works out from the whole
//! position (the Retreat Cost paid) is served by any card put into play, and such a way is
//! judged by the engine on a copy of the position with the card put there, by the card's
//! print, whatever zone it is in now (ADR 0009, "The same card by every route").

use std::collections::BTreeMap;

use crate::card_data::Cards;
use crate::engine::{
    ChoiceKind, ContinuousEffect, ContinuousKind, Filter, Put, Restriction, Session, ValueKind,
};
use crate::game::action::Zone;
use crate::game::queries::{
    abilities_used_this_turn, ability_named_used_this_turn, bench_limit, energy_attached_this_turn,
    retreated_this_turn, stadium_played_this_turn, stadium_used_this_turn, supporter_played_this_turn,
    unseen,
};
use crate::game::record::Contents;
use crate::game::{Id, Player, Print};
use crate::solver::CardGroup;
use crate::solver::facts::Spot;

use super::catalogue::{Catalogue, Moved, Source};
use super::failures::Failure;

/// Cards a piece counts: those in the goal's group (any card when the group is empty), each
/// passing every filter a way narrowed it by.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Group {
    pub(crate) group: CardGroup,
    pub(crate) filters: Vec<Filter>,
}

impl Group {
    pub(crate) fn print(print: &str) -> Group {
        Group {
            group: CardGroup {
                names: Vec::new(),
                prints: vec![print.into()],
            },
            filters: Vec::new(),
        }
    }

    pub(crate) fn of(group: &CardGroup) -> Group {
        Group {
            group: group.clone(),
            filters: Vec::new(),
        }
    }

    /// The group narrowed by a filter (a filter that passes every card narrows nothing).
    pub(crate) fn and(&self, filter: &Filter) -> Group {
        let mut out = self.clone();
        if !filter.is_any() && !out.filters.contains(filter) {
            out.filters.push(filter.clone());
        }
        out
    }

    pub(crate) fn passes(&self, cards: &Cards, print: &str) -> bool {
        let Some(card) = cards.of_print(print) else {
            return false;
        };
        let g = &self.group;
        let in_group = (g.names.is_empty() && g.prints.is_empty())
            || g.prints.iter().any(|p| p == print)
            || g.names.contains(&card.name);
        in_group && self.filters.iter().all(|f| f.passes(card))
    }

    /// The Pokémon named as what this group's cards evolve from (the card data's "Evolves
    /// from"), of the decklist's prints in the group; none when no card of it evolves.
    fn evolves_from(&self, cards: &Cards, prints: &[Print]) -> Option<Group> {
        let mut names: Vec<String> = Vec::new();
        for print in prints {
            if !self.passes(cards, print) {
                continue;
            }
            if let Some(from) = cards.of_print(print).and_then(|c| c.evolves_from.clone())
                && !names.contains(&from)
            {
                names.push(from);
            }
        }
        (!names.is_empty()).then(|| Group {
            group: CardGroup {
                names,
                prints: Vec::new(),
            },
            filters: Vec::new(),
        })
    }

    fn describe(&self, cards: &Cards, noun: &str) -> String {
        let mut names: Vec<String> = self.group.names.clone();
        for print in &self.group.prints {
            let name = cards.of_print(print).map_or(print.clone(), |c| c.name.clone());
            if !names.contains(&name) {
                names.push(name);
            }
        }
        let mut out = if names.is_empty() {
            noun.to_string()
        } else {
            names.join(" or ")
        };
        for f in &self.filters {
            out.push_str(&format!(" passing {}", filter_text(f)));
        }
        out
    }
}

/// A filter's properties, for the dump ("[Energy]", "[Pokemon, OfType(Darkness), …]").
pub(crate) fn filter_text(f: &Filter) -> String {
    let mut out = format!("{:?}", f.all);
    if let Some(or) = &f.or {
        out.push_str(&format!(" or {}", filter_text(or)));
    }
    out
}

/// Where a Pokémon piece counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum At {
    Active,
    Bench,
    /// The Active Spot or the Bench.
    InPlay,
}

/// A piece: a fact about the position (ADR 0010). A goal's pieces and a way's needs are the
/// same thing.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Piece {
    /// One of the player's Pokémon whose top card is in the group, at a place.
    Pokemon { cards: Group, at: At },
    /// A card of the group in the player's hand.
    InHand(Group),
    /// A card of the group in the player's deck as they know it: among their unseen cards
    /// (their deck, and their prizes while they haven't looked at their deck). A search finds
    /// one, or for an unknown prize the engine's `Prizes` chance says whether it is there.
    InDeck(Group),
    /// A card of the group in the player's discard pile (public).
    InDiscard(Group),
    /// A card of the group attached to one of the player's Pokémon at a place (the Active
    /// Spot, or the Bench).
    Attached { cards: Group, to: At },
    /// The turn's retreat not used yet: once false, false for the rest of the turn.
    RetreatNotUsed,
    /// The turn's Energy attachment from the hand not used yet: once false, false for the
    /// rest of the turn.
    AttachmentNotUsed,
    /// One of the player's Pokémon at a place whose top card is in the group and that hasn't
    /// used its Ability this turn, read with the engine's `abilities_used_this_turn`. A
    /// once-a-turn Ability is limited per Pokémon, so another one put there makes it hold
    /// again: it is grown like `Pokemon`, never a limit of the turn.
    AbilityUnused { cards: Group, at: At },
    /// A spot free on the player's Bench.
    BenchSpotFree,
    /// The turn's Stadium play not used yet: once false, false for the rest of the turn.
    StadiumNotPlayed,
    /// The turn's Supporter not played yet (the query the engine's one-Supporter check uses):
    /// once false, false for the rest of the turn.
    SupporterNotPlayed,
    /// No Ability with this in its name used by the player this turn (`only_one_per_turn_named`,
    /// read with the engine's `ability_named_used_this_turn`): once false, false for the rest
    /// of the turn, whatever Pokémon is put into play after (owner, 2026-12-02).
    NamedAbilityNotUsed(&'static str),
    /// A card of the group is the Stadium in play (either player's).
    InStadium(Group),
    /// The player hasn't used the Stadium in play this turn ("Once during each player's
    /// turn"), or none is in play. A Stadium played after it is another card, so it can hold
    /// again.
    StadiumNotUsed,
    /// The Active's attached Energy pays its Retreat Cost, as the engine works the cost out
    /// from the whole position. Judged by the engine: any card put into play serves it when,
    /// on a copy of the position with the card put there, the engine finds the Active fewer
    /// Energy short of its Retreat Cost (`Map::nearer`).
    RetreatCostPaid,
}

impl Piece {
    /// The place the piece is about, as an effect's moves name places.
    fn spot(&self) -> Option<Spot> {
        match self {
            Piece::Pokemon { at: At::Active, .. } | Piece::AbilityUnused { at: At::Active, .. } => {
                Some(Spot::Active)
            }
            Piece::Pokemon { at: At::Bench, .. } | Piece::AbilityUnused { at: At::Bench, .. } => {
                Some(Spot::Bench)
            }
            Piece::InHand(_) => Some(Spot::Hand),
            Piece::InDeck(_) => Some(Spot::Deck),
            Piece::InDiscard(_) => Some(Spot::Discard),
            Piece::Attached { to: At::Active, .. } => Some(Spot::OnActive),
            Piece::Attached { .. } => Some(Spot::OnBench),
            Piece::InStadium(_) => Some(Spot::Stadium),
            Piece::Pokemon { at: At::InPlay, .. }
            | Piece::AbilityUnused { at: At::InPlay, .. }
            | Piece::StadiumNotUsed
            | Piece::RetreatCostPaid
            | Piece::StadiumNotPlayed
            | Piece::SupporterNotPlayed
            | Piece::NamedAbilityNotUsed(_)
            | Piece::RetreatNotUsed
            | Piece::AttachmentNotUsed
            | Piece::BenchSpotFree => None,
        }
    }

    /// The piece's cards, for one that counts cards.
    pub(crate) fn group(&self) -> Option<Group> {
        match self {
            Piece::Pokemon { cards, .. }
            | Piece::InHand(cards)
            | Piece::InDeck(cards)
            | Piece::InDiscard(cards)
            | Piece::InStadium(cards)
            | Piece::AbilityUnused { cards, .. }
            | Piece::Attached { cards, .. } => Some(cards.clone()),
            Piece::StadiumNotUsed
            | Piece::RetreatCostPaid
            | Piece::StadiumNotPlayed
            | Piece::SupporterNotPlayed
            | Piece::NamedAbilityNotUsed(_)
            | Piece::RetreatNotUsed
            | Piece::AttachmentNotUsed
            | Piece::BenchSpotFree => None,
        }
    }

    /// The same cards at another place: the map has a kind of piece for every place.
    fn at(cards: Group, spot: Spot) -> Piece {
        match spot {
            Spot::Active => Piece::Pokemon {
                cards,
                at: At::Active,
            },
            Spot::Bench => Piece::Pokemon { cards, at: At::Bench },
            Spot::Hand => Piece::InHand(cards),
            Spot::Deck => Piece::InDeck(cards),
            Spot::Discard => Piece::InDiscard(cards),
            Spot::OnActive => Piece::Attached {
                cards,
                to: At::Active,
            },
            Spot::OnBench => Piece::Attached { cards, to: At::Bench },
            Spot::Stadium => Piece::InStadium(cards),
        }
    }

    /// Whether the engine works the piece out from the whole position, so that a card put
    /// into play may serve it: the pieces of the table `Piece::changed_by`.
    pub(crate) fn judged_by_engine(&self) -> bool {
        self.changed_by().is_some()
    }

    /// The table of what can change a piece the engine judges (ticket M6c 14; ADR 0010, "The
    /// engine is asked"), one row per kind of piece: the DSL words of a card file whose
    /// continuous effects can change it, and the Pokémon the piece reads on the board. The map
    /// reads only that a word touches the piece, never which way it changes it nor what it
    /// applies to: the engine decides that on a copy (`Map::nearer`).
    fn changed_by(&self) -> Option<ChangedBy> {
        match self {
            // `retreat_cost(…)`; the Active Pokémon's own Retreat Cost and the Energy attached
            // to it.
            Piece::RetreatCostPaid => Some(ChangedBy {
                words: &[Word::Modifier(ValueKind::RetreatCost), Word::AbilityRemoval],
                reads: At::Active,
            }),
            _ => None,
        }
    }

    /// For a piece judged by the engine, how far it is from holding at the position (0: it
    /// holds): for the Retreat Cost paid, the Energy the Active is short of it.
    fn short(&self, s: &Session, player: Player) -> Option<u32> {
        match self {
            Piece::RetreatCostPaid => s.retreat_short(player),
            _ => None,
        }
    }

    /// When the move serves this piece (it moves the piece's cards to its place: for "in play",
    /// into play from outside it), the pieces the way then needs: the same cards, narrowed by
    /// the move's filter, where the move takes them from; and for a card put onto a Pokémon
    /// (evolving), a Pokémon at the place that those cards evolve from, by the decklist's card
    /// data.
    /// A piece judged by the engine is served by any move that puts a card into play (onto a
    /// Pokémon, onto the Bench, evolving, the Stadium) or onto another Pokémon, of any card the
    /// move passes, and by any move of a Benched Pokémon to the Active Spot (a switch, or the
    /// promotion when the Active leaves play), since the piece reads whatever Pokémon is
    /// Active; and by any move that takes a card out of play (`Moved::takes_out_of_play`). The
    /// engine judges each on a copy with the way's moves made (`Map::nearer`).
    /// A piece of a kind the map grows no way to (`not_grown`) is served by no move.
    fn served_by(&self, moved: &Moved, cards: &Cards, prints: &[Print]) -> Option<Vec<Piece>> {
        let in_play = |spot| matches!(spot, Spot::Active | Spot::Bench);
        let serves = match self {
            Piece::Pokemon { at: At::InPlay, .. } | Piece::AbilityUnused { at: At::InPlay, .. } => {
                in_play(moved.to) && !in_play(moved.from)
            }
            _ if self.judged_by_engine() => {
                let put =
                    !matches!(moved.to, Spot::Hand | Spot::Discard | Spot::Deck) && !in_play(moved.from);
                let switched = moved.from == Spot::Bench && moved.to == Spot::Active;
                put || switched || moved.takes_out_of_play()
            }
            _ => self.spot() == Some(moved.to),
        };
        if !serves || moved.from == moved.to {
            return None;
        }
        // The Pokémon whose Ability it is, for a move of it ("this Pokémon").
        let mut group = match (&moved.this, self.judged_by_engine()) {
            (Some(print), true) => Group::print(print),
            (None, true) => Group::of(&CardGroup::default()),
            (_, false) => self.group()?,
        }
        .and(&moved.cards);
        // Only a Pokémon is in the Active Spot or on the Bench (rulebook).
        if self.judged_by_engine() && in_play(moved.from) && moved.this.is_none() {
            group = group.and(&crate::cards::dsl::pokemon());
        }
        let mut needs = vec![Piece::at(group.clone(), moved.from)];
        if moved.onto {
            // An Evolution card goes onto a Pokémon in play (rulebook): the catalogue's moves
            // `onto` end only there.
            let at = match moved.to {
                Spot::Active => At::Active,
                Spot::Bench => At::Bench,
                _ => return None,
            };
            // A fact of the card data: no card of the group evolves from anything, so none
            // evolves onto a Pokémon.
            needs.push(Piece::Pokemon {
                cards: group.evolves_from(cards, prints)?,
                at,
            });
        }
        Some(needs)
    }

    /// Whether the piece holds at the position, for the player.
    pub(crate) fn holds(&self, s: &Session, player: Player) -> bool {
        let state = s.state();
        let me = &state.players[player as usize];
        let cards = s.card_data();
        let passes = |group: &Group, id| state.print_of(id).is_some_and(|p| group.passes(cards, p));
        match self {
            Piece::Pokemon { cards: group, at } | Piece::AbilityUnused { cards: group, at } => {
                let active = me.active.iter();
                let bench = me.bench.iter();
                let pokemon: Vec<_> = match at {
                    At::Active => active.collect(),
                    At::Bench => bench.collect(),
                    At::InPlay => active.chain(bench).collect(),
                };
                let used = match self {
                    Piece::AbilityUnused { .. } => abilities_used_this_turn(state),
                    _ => Vec::new(),
                };
                pokemon.iter().any(|pk| {
                    pk.stack.last().is_some_and(|&id| passes(group, id)) && !used.contains(&pk.stack[0])
                })
            }
            Piece::InHand(group) => me.hand.iter().any(|&id| passes(group, id)),
            Piece::InDiscard(group) => me.discard.iter().any(|&id| passes(group, id)),
            Piece::InDeck(group) => in_deck(s, player)
                .iter()
                .any(|(print, _)| group.passes(cards, print)),
            Piece::Attached { cards: group, to } => {
                let active = me.active.iter();
                let bench = me.bench.iter();
                let mut pokemon: Box<dyn Iterator<Item = _>> = match to {
                    At::Active => Box::new(active),
                    At::Bench => Box::new(bench),
                    At::InPlay => Box::new(active.chain(bench)),
                };
                pokemon.any(|pk| pk.attached.iter().any(|&id| passes(group, id)))
            }
            Piece::RetreatNotUsed => !retreated_this_turn(state, player),
            Piece::AttachmentNotUsed => !energy_attached_this_turn(state, player),
            Piece::BenchSpotFree => me.bench.len() < bench_limit(state, player),
            Piece::StadiumNotPlayed => !stadium_played_this_turn(state, cards, player),
            Piece::SupporterNotPlayed => !supporter_played_this_turn(state, cards, player),
            Piece::NamedAbilityNotUsed(part) => !ability_named_used_this_turn(state, cards, player, part),
            Piece::InStadium(group) => state.stadium.iter().any(|&id| passes(group, id)),
            Piece::StadiumNotUsed => state
                .stadium
                .last()
                .is_none_or(|&card| !stadium_used_this_turn(state, player, card)),
            Piece::RetreatCostPaid => s.retreat_cost_paid(player),
        }
    }

    /// Whether the piece is `other` narrowed: the same kind at the same place, the same group,
    /// and every filter of `other`'s among its own, so it holds only when `other` does.
    fn narrows(&self, other: &Piece) -> bool {
        let same_place =
            std::mem::discriminant(self) == std::mem::discriminant(other) && self.spot() == other.spot();
        match (self.group(), other.group()) {
            (Some(mine), Some(theirs)) => {
                same_place
                    && mine.group == theirs.group
                    && theirs.filters.iter().all(|f| mine.filters.contains(f))
            }
            _ => false,
        }
    }

    /// For a piece of a kind the map grows no way to yet, what would make it hold again
    /// (ADR 0009, "No silent dead ends"): false at a position, it is not judged yet, never
    /// dead. A limit of the turn spent is a fact of the turn (`never_again_this_turn`); every
    /// other kind is grown from the moves that reach it.
    pub(crate) fn not_grown(&self) -> Option<&'static str> {
        match self {
            Piece::StadiumNotUsed => Some("another Stadium played"),
            Piece::BenchSpotFree => Some("a Benched Pokémon leaving play, or a bigger Bench"),
            Piece::Pokemon { .. }
            | Piece::InHand(_)
            | Piece::InDeck(_)
            | Piece::InDiscard(_)
            | Piece::Attached { .. }
            | Piece::InStadium(_)
            | Piece::AbilityUnused { .. }
            | Piece::RetreatCostPaid
            | Piece::RetreatNotUsed
            | Piece::AttachmentNotUsed
            | Piece::StadiumNotPlayed
            | Piece::SupporterNotPlayed
            | Piece::NamedAbilityNotUsed(_) => None,
        }
    }

    /// Whether, once false, the piece can't hold again this turn (a limit of the turn spent).
    pub(crate) fn never_again_this_turn(&self) -> bool {
        matches!(
            self,
            Piece::RetreatNotUsed
                | Piece::AttachmentNotUsed
                | Piece::StadiumNotPlayed
                | Piece::SupporterNotPlayed
                | Piece::NamedAbilityNotUsed(_)
        )
    }

    pub(crate) fn describe(&self, cards: &Cards) -> String {
        match self {
            Piece::Pokemon { cards: g, at } => format!(
                "{} {}",
                g.describe(cards, "a Pokémon"),
                match at {
                    At::Active => "in the Active Spot",
                    At::Bench => "on the Bench",
                    At::InPlay => "in play",
                }
            ),
            Piece::InHand(g) => format!("{} in the hand", g.describe(cards, "a card")),
            Piece::InDeck(g) => format!("{} in the deck", g.describe(cards, "a card")),
            Piece::InDiscard(g) => format!("{} in the discard pile", g.describe(cards, "a card")),
            Piece::Attached { cards: g, to } => format!(
                "{} attached to {}",
                g.describe(cards, "a card"),
                match to {
                    At::Active => "the Active",
                    At::Bench => "a Benched Pokémon",
                    At::InPlay => "a Pokémon in play",
                }
            ),
            Piece::RetreatNotUsed => "the retreat not used this turn".into(),
            Piece::AttachmentNotUsed => "the Energy attachment not used this turn".into(),
            Piece::AbilityUnused { cards: g, at } => format!(
                "{} {} that hasn't used its Ability this turn",
                g.describe(cards, "a Pokémon"),
                match at {
                    At::Active => "in the Active Spot",
                    At::Bench => "on the Bench",
                    At::InPlay => "in play",
                }
            ),
            Piece::BenchSpotFree => "a Bench spot free".into(),
            Piece::StadiumNotPlayed => "the Stadium play not used this turn".into(),
            Piece::SupporterNotPlayed => "the Supporter not played this turn".into(),
            Piece::NamedAbilityNotUsed(part) => {
                format!("no Ability with \"{part}\" in its name used this turn")
            }
            Piece::InStadium(g) => format!("{} the Stadium in play", g.describe(cards, "a Stadium")),
            Piece::StadiumNotUsed => "the Stadium in play not used this turn".into(),
            Piece::RetreatCostPaid => "the Retreat Cost paid".into(),
        }
    }
}

/// A case the map doesn't judge yet (ADR 0009, "No silent dead ends"): a way or a piece that is
/// neither alive nor dead. It isn't played, and the answer says so (its read counts it toward
/// the ceiling, never the floor).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Unjudged {
    /// A way by an Ability that fires on its own (on being benched, on evolving): the map
    /// doesn't propose the play that fires it yet.
    Triggered,
    /// A piece of a kind the map grows no way to yet (`Piece::not_grown`), not holding.
    NotGrown,
    /// A choice on the way's play with more than one allowed answer that the way's own pieces
    /// don't settle (`Lines::settled`), among cards in play or with an option that is no card
    /// (a choice among cards not in play is a node of answers, ADR 0014): the map plays its
    /// fixed answer, so the line is played, but another answer may do more.
    Unsettled(ChoiceKind),
    /// With every need of the way holding, its play can't be made for a need of the play
    /// itself that the map doesn't read yet (`Failure::sort`, #198): the line may pass through
    /// a play the map doesn't propose.
    Refused(Failure),
}

impl Unjudged {
    /// The case, with the piece it is about ("a card in the deck, for the Retreat Cost paid").
    pub(crate) fn describe(&self, piece: &Piece, cards: &Cards) -> String {
        let what = piece.describe(cards);
        match self {
            Unjudged::Triggered => format!("an Ability that fires on its own, for {what}"),
            Unjudged::NotGrown => format!(
                "{what}: no way to it is grown yet ({} would make it hold)",
                piece.not_grown().unwrap_or("a play")
            ),
            Unjudged::Unsettled(kind) => {
                format!(
                    "a choice the way doesn't settle ({}), for {what}",
                    choice_name(*kind)
                )
            }
            Unjudged::Refused(failure) => format!(
                "its play can't be made ({}), a need of the play the map doesn't read, for {what}",
                failure.describe()
            ),
        }
    }
}

/// A choice's kind, for the dump.
fn choice_name(kind: ChoiceKind) -> &'static str {
    match kind {
        ChoiceKind::CallCoin => "heads or tails",
        ChoiceKind::GoFirst => "who goes first",
        ChoiceKind::MulliganDraws => "the mulligan draws",
        ChoiceKind::RetreatCost => "which Energy pays the Retreat Cost",
        ChoiceKind::Discard => "which cards and how many to discard",
        ChoiceKind::Search => "which cards and how many the search takes",
        ChoiceKind::DeckOrder => "the order of the cards put on top of the deck",
        ChoiceKind::Benched => "which Benched Pokémon",
        ChoiceKind::InPlay => "which Pokémon in play",
        ChoiceKind::Attached => "which attached card",
        ChoiceKind::Evolution => "which Evolution card",
        ChoiceKind::OpponentsBenched => "which of the opponent's Benched Pokémon",
        ChoiceKind::Promote => "which Pokémon is promoted",
        ChoiceKind::May => "whether to use the Ability",
        ChoiceKind::TriggerOrder => "which Ability resolves first",
        ChoiceKind::Devolve => "how far to devolve",
        ChoiceKind::Mode => "which mode",
    }
}

/// A card a way to a piece judged by the engine may move (`Map::candidates`): one of the
/// player's cards, or a print among their unseen cards (the deck as they know it), which the
/// copy check puts as a new card (`Session::with_print_put`).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Candidate {
    Card(Id),
    Print(Print),
}

impl Candidate {
    /// The candidate's print, at the position.
    pub(crate) fn print<'a>(&'a self, s: &'a Session) -> Option<&'a str> {
        match self {
            Candidate::Card(id) => s.state().print_of(*id),
            Candidate::Print(p) => Some(p),
        }
    }
}

/// A way: an entry of the catalogue and the piece it serves.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Way {
    pub(crate) entry: usize,
    pub(crate) serves: usize,
    /// The pieces it needs: the entry's own, then the one its move takes the cards from, then
    /// for evolving the Pokémon evolved.
    pub(crate) needs: Vec<usize>,
    /// The need its move takes the served cards from (what its choice picks).
    pub(crate) moved: Option<usize>,
    /// For evolving, the need that is the Pokémon evolved.
    pub(crate) onto: Option<usize>,
    /// Where its move puts the cards.
    pub(crate) to: Spot,
    /// A draw (ADR 0010): whichever cards come off the deck, so nothing is under it in the
    /// map. Its need of a card of the piece's group in the deck (as the player knows it) is a
    /// condition read from the position, never grown.
    pub(crate) drawn: bool,
    /// The case the map doesn't judge yet, for a way it can't play or check whatever the
    /// position.
    pub(crate) unjudged: Option<Unjudged>,
}

/// Whether a way can be played now (ADR 0010): alive (every need holds), unmet (one doesn't,
/// but has a way), dead (one has no way left), dead for the turn when that one can never hold
/// again this turn; and for a way to a piece judged by the engine, no nearer when on a copy of
/// the position with its card put into play the piece is no nearer holding, for every card
/// of its print from any zone its need could come to hold from (`Map::nearer`). Not judged when the way is a case the map doesn't judge
/// yet, or a need not holding is (and none is dead): `piece` is the piece the case is about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Status {
    Alive,
    Unmet,
    Dead { piece: usize, for_the_turn: bool },
    NoNearer,
    NotJudged { piece: usize, case: Unjudged },
}

/// Whether a piece not holding has a way left: one alive or unmet, else one not judged yet (or
/// the piece is a kind with no way grown), else none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Left {
    Yes,
    NotJudged { piece: usize, case: Unjudged },
    No,
}

/// What a card or Ability of the decklist is on the map.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Looked {
    pub(crate) meets: Vec<usize>,
    pub(crate) is: Vec<usize>,
}

/// Growing the map: the pieces above on this path, each (piece, pieces above) grown so far,
/// and the build's deadline (`past` once it has passed).
struct Grow {
    above: Vec<usize>,
    grown: Vec<(usize, Vec<usize>)>,
    deadline: Option<std::time::Instant>,
    past: bool,
}

/// The map for one goal piece at one position.
#[derive(Clone, Debug)]
pub(crate) struct Map {
    pub(crate) catalogue: Catalogue,
    pub(crate) pieces: Vec<Piece>,
    pub(crate) ways: Vec<Way>,
    /// Per piece, the ways that serve it.
    pub(crate) ways_to: Vec<Vec<usize>>,
    pub(crate) root: usize,
    pub(crate) lookup: BTreeMap<Print, Looked>,
}

impl Map {
    /// As `build_by`, with no deadline.
    #[cfg(test)]
    pub(crate) fn build(cards: &Cards, prints: &[Print], goal: Piece) -> Map {
        Map::build_by(cards, prints, None, goal, None).expect("no deadline")
    }

    /// The map of `goal` over the catalogue of `prints`. A way is followed from a piece unless
    /// it needs a piece above it on the path down from the goal (ADR 0010). A piece reached by
    /// several paths is grown on each (once per set of pieces above it), so a way skipped on
    /// one path is still followed on another; each way is one node however often it's found.
    /// Gives up once `deadline` has passed while the map grows, with the pieces and ways it
    /// had then.
    pub(crate) fn build_by(
        cards: &Cards,
        prints: &[Print],
        turn: Option<(&crate::game::State, crate::game::Player)>,
        goal: Piece,
        deadline: Option<std::time::Instant>,
    ) -> Result<Map, (usize, usize)> {
        let mut map = Map {
            catalogue: Catalogue::of(cards, prints, turn),
            pieces: Vec::new(),
            ways: Vec::new(),
            ways_to: Vec::new(),
            root: 0,
            lookup: BTreeMap::new(),
        };
        map.root = map.node(goal);
        let mut grow = Grow {
            above: Vec::new(),
            grown: Vec::new(),
            deadline,
            past: false,
        };
        map.grow(cards, prints, map.root, &mut grow);
        if grow.past {
            return Err((map.pieces.len(), map.ways.len()));
        }
        for print in prints {
            let meets = (0..map.pieces.len())
                .filter(|&p| map.pieces[p].group().is_some_and(|g| g.passes(cards, print)))
                .collect();
            let is = (0..map.ways.len())
                .filter(|&w| source_print(&map.catalogue.entries[map.ways[w].entry].source) == Some(print))
                .collect();
            map.lookup.insert(print.clone(), Looked { meets, is });
        }
        Ok(map)
    }

    fn node(&mut self, piece: Piece) -> usize {
        if let Some(i) = self.pieces.iter().position(|p| *p == piece) {
            return i;
        }
        self.pieces.push(piece);
        self.ways_to.push(Vec::new());
        self.pieces.len() - 1
    }

    /// Follows the ways to `piece` with `above` the pieces above it on this path, each (piece,
    /// pieces above) grown once (`grown`): an entry serves it by a move that ends at the
    /// piece's place, or by making it outright.
    fn grow(&mut self, cards: &Cards, prints: &[Print], piece: usize, g: &mut Grow) {
        if g.past || g.deadline.is_some_and(|d| std::time::Instant::now() > d) {
            g.past = true;
            return;
        }
        let mut key = g.above.clone();
        key.sort_unstable();
        if g.grown.contains(&(piece, key.clone())) {
            return;
        }
        g.grown.push((piece, key));
        g.above.push(piece);
        for entry in 0..self.catalogue.entries.len() {
            let e = &self.catalogue.entries[entry];
            // A move that doesn't reach the piece serves it by nothing: no way from it.
            let served: Vec<(Vec<Piece>, Spot, bool)> = e
                .moves
                .iter()
                .filter_map(|m| {
                    let by_move = self.pieces[piece].served_by(m, cards, prints)?;
                    Some((by_move, m.to, m.drawn))
                })
                .collect();
            for (by_move, to, drawn) in served {
                let own = self.catalogue.entries[entry].needs.clone();
                let mut needs: Vec<usize> = own.into_iter().map(|p| self.node(p)).collect();
                let by_move: Vec<usize> = by_move.into_iter().map(|p| self.node(p)).collect();
                for &n in &by_move {
                    if !needs.contains(&n) {
                        needs.push(n);
                    }
                }
                if needs.iter().any(|&n| self.above(n, &g.above)) {
                    continue;
                }
                let moved = by_move.first().copied();
                let unjudged = self.unjudged(entry);
                let way = Way {
                    entry,
                    serves: piece,
                    needs: needs.clone(),
                    moved,
                    onto: by_move.get(1).copied(),
                    to,
                    drawn,
                    unjudged,
                };
                let deck = way.moved.filter(|_| drawn);
                if !self.ways.contains(&way) {
                    self.ways.push(way);
                    self.ways_to[piece].push(self.ways.len() - 1);
                }
                for need in needs {
                    if Some(need) != deck {
                        self.grow(cards, prints, need, g);
                    }
                }
            }
        }
        g.above.pop();
    }

    /// The way's status at the position.
    pub(crate) fn status(&self, way: usize, s: &Session, player: Player) -> Status {
        self.status_below(way, s, player, &mut Vec::new())
    }

    fn status_below(&self, way: usize, s: &Session, player: Player, above: &mut Vec<usize>) -> Status {
        let mut status = Status::Alive;
        let mut unjudged = None;
        for &need in &self.ways[way].needs {
            if self.pieces[need].holds(s, player) {
                continue;
            }
            match self.way_left(need, s, player, above) {
                Left::Yes => status = Status::Unmet,
                Left::NotJudged { piece, case } => {
                    unjudged.get_or_insert(Status::NotJudged { piece, case });
                }
                Left::No => {
                    return Status::Dead {
                        piece: need,
                        for_the_turn: self.pieces[need].never_again_this_turn(),
                    };
                }
            }
        }
        let w = &self.ways[way];
        if let Some(case) = &w.unjudged {
            return Status::NotJudged {
                piece: w.serves,
                case: case.clone(),
            };
        }
        if let Some(unjudged) = unjudged {
            return unjudged;
        }
        // Judged by the card's print from any zone (ADR 0009, "The same card by every
        // route"): with every need holding, a card where its need is; with one unmet, a card of
        // any zone its need could come to hold from.
        if self.pieces[w.serves].judged_by_engine() {
            match self.nearer(way, s, player, status == Status::Unmet) {
                Ok(Some(_)) => {}
                Ok(None) => return Status::NoNearer,
                Err(case) => {
                    return Status::NotJudged {
                        piece: w.serves,
                        case,
                    };
                }
            }
        }
        status
    }

    /// The case a way is not judged by whatever the position (`Way::unjudged`): an Ability
    /// that fires on its own.
    fn unjudged(&self, entry: usize) -> Option<Unjudged> {
        match self.catalogue.entries[entry].source {
            Source::Ability { triggered: true, .. } => Some(Unjudged::Triggered),
            _ => None,
        }
    }

    /// The cards a way to a piece judged by the engine may move, of the need it takes them from
    /// (`moved`): first those where that need is (the hand, the discard pile, attached at its
    /// place, a Pokémon at its place, the Stadium in play, or by print the player's unseen
    /// cards for the deck); then with `anywhere` every print among the player's cards,
    /// wherever it is (ADR 0009, "The same card by every route"): the hand, the discard pile,
    /// the deck as they know it, their Pokémon in play and the cards attached to them, the
    /// Stadium in play if it is theirs, their prizes and Lost Zone. No zone is left out: the
    /// copy check asks only what the print does where the way's move takes it, and whether a
    /// card can be brought there is the map's, by the ways it grows to the way's needs. A card
    /// is judged by its print (a Pokémon in play by its top card), so a print is tried once; a
    /// card in play or attached is tried by its print as a new card (`Candidate::Print`).
    fn candidates(moved: &Piece, s: &Session, player: Player, anywhere: bool) -> Vec<Candidate> {
        let state = s.state();
        let me = &state.players[player as usize];
        let ids = |at: At| -> Vec<Id> {
            match at {
                At::Active => me.active.iter().map(|pk| pk.stack[0]).collect(),
                At::Bench => me.bench.iter().map(|pk| pk.stack[0]).collect(),
                At::InPlay => me.active.iter().chain(&me.bench).map(|pk| pk.stack[0]).collect(),
            }
        };
        let attached = |to: At| -> Vec<Id> {
            me.active
                .iter()
                .filter(|_| to != At::Bench)
                .chain(me.bench.iter().filter(|_| to != At::Active))
                .flat_map(|pk| pk.attached.iter().copied())
                .collect()
        };
        let deck = || -> Vec<Candidate> {
            in_deck(s, player)
                .into_iter()
                .filter(|(_, n)| *n > 0)
                .map(|(print, _)| Candidate::Print(print))
                .collect()
        };
        let cards = |ids: Vec<Id>| ids.into_iter().map(Candidate::Card).collect::<Vec<_>>();
        let mut out = match moved {
            Piece::Pokemon { at, .. } | Piece::AbilityUnused { at, .. } => cards(ids(*at)),
            Piece::InHand(_) => cards(me.hand.clone()),
            Piece::InDiscard(_) => cards(me.discard.clone()),
            Piece::Attached { to, .. } => cards(attached(*to)),
            Piece::InStadium(_) => cards(state.stadium.clone()),
            Piece::InDeck(_) => deck(),
            // Counts no card: such a need is never the one a way's move takes its card from.
            Piece::RetreatNotUsed
            | Piece::AttachmentNotUsed
            | Piece::BenchSpotFree
            | Piece::StadiumNotPlayed
            | Piece::SupporterNotPlayed
            | Piece::NamedAbilityNotUsed(_)
            | Piece::StadiumNotUsed
            | Piece::RetreatCostPaid => Vec::new(),
        };
        if anywhere {
            out.extend(cards(me.hand.clone()));
            out.extend(cards(me.discard.clone()));
            out.extend(deck());
            let stadium = state
                .stadium
                .iter()
                .filter(|&&id| state.cards.get(&id).is_some_and(|c| c.owner == player));
            let elsewhere = me
                .active
                .iter()
                .chain(&me.bench)
                .flat_map(|pk| pk.stack.iter().chain(&pk.attached))
                .chain(stadium)
                .chain(&me.prizes)
                .chain(&me.lost_zone);
            out.extend(
                elsewhere
                    .filter_map(|&id| state.print_of(id))
                    .map(|p| Candidate::Print(p.into())),
            );
        }
        out
    }

    /// For a way to a piece judged by the engine: the first card (passing the need its move
    /// takes it from, from `Map::candidates`, so with `anywhere` from any zone) and place it can
    /// be put at (each Pokémon at the move's place; for evolving, one whose top card the card's
    /// "Evolves from" names) for which, on a copy of the position with the card put there
    /// (`Session::with_card_put`, or for a print of the deck `Session::with_print_put`), the
    /// engine finds the piece nearer holding. None when no card and place does: the card does
    /// nothing for it on this board, whatever route brings it. Not judged yet (the case) for a
    /// way with no card moved.
    /// A way whose move takes a card out of play is judged on a copy with that card taken out
    /// (`Put::Out`: a Pokémon with its stack and attached cards, an attached card, the
    /// Stadium); one that moves a Benched Pokémon up is judged with the Active leaving where
    /// the same entry's move out of the Active Spot takes it (benched: a switch; out of play:
    /// the Active taken out, the Benched Pokémon promoted), since the Active Spot holds one
    /// Pokémon. When the copy leaves the Active Spot empty, each Benched Pokémon is tried
    /// promoted (rulebook). Only a card in play can be taken out of play: a print elsewhere is
    /// never nearer by leaving it.
    /// A card and place are tried only when the put can change the piece by the table
    /// `Piece::changed_by` (M6c 14, `WordFilter`); any other put leaves every card the piece
    /// reads as it was, so it is no nearer. While the filter is checked (#183, tests only),
    /// a put it skips is tried too, and panics when the engine finds it nearer.
    pub(crate) fn nearer(
        &self,
        way: usize,
        s: &Session,
        player: Player,
        anywhere: bool,
    ) -> Result<Option<(Candidate, Put)>, Unjudged> {
        super::lines::mark(|| format!("Map::nearer for w{way}"));
        let w = &self.ways[way];
        if let Some(case) = &w.unjudged {
            return Err(case.clone());
        }
        let piece = &self.pieces[w.serves];
        let Some(now) = piece.short(s, player) else {
            return Err(Unjudged::NotGrown);
        };
        let moved = &self.pieces[w.moved.ok_or(Unjudged::NotGrown)?];
        let group = moved.group().ok_or(Unjudged::NotGrown)?;
        let state = s.state();
        let cards = s.card_data();
        let me = &state.players[player as usize];
        let bottoms = |at: At| -> Vec<Id> {
            match at {
                At::Active => me.active.iter().map(|pk| pk.stack[0]).collect(),
                At::Bench => me.bench.iter().map(|pk| pk.stack[0]).collect(),
                At::InPlay => me.active.iter().chain(&me.bench).map(|pk| pk.stack[0]).collect(),
            }
        };
        // A Pokémon in play is judged by its top card and put by its bottom card.
        let top_of = |id: Id| {
            me.active
                .iter()
                .chain(&me.bench)
                .find(|pk| pk.stack[0] == id)
                .and_then(|pk| pk.stack.last().copied())
                .unwrap_or(id)
        };
        let top_name = |bottom: Id| {
            me.active
                .iter()
                .chain(&me.bench)
                .find(|pk| pk.stack[0] == bottom)
                .and_then(|pk| pk.stack.last())
                .and_then(|&id| state.print_of(id))
                .and_then(|p| cards.of_print(p))
                .map(|c| c.name.clone())
        };
        let filter = WordFilter::new(piece, s, player).ok_or(Unjudged::NotGrown)?;
        let in_play = |id: Id| filter.holder(id).is_some() || state.stadium.contains(&id);
        let out_zone = |to: Spot| match to {
            Spot::Hand => Zone::Hand,
            Spot::Discard => Zone::Discard,
            _ => Zone::Deck,
        };
        // The entry's move of the Active out of play, if any: where the Active goes when a
        // Benched Pokémon is moved up by the same play (none: benched, a switch).
        let active_out = self.catalogue.entries[w.entry]
            .moves
            .iter()
            .find(|m| m.from == Spot::Active && matches!(m.to, Spot::Hand | Spot::Discard | Spot::Deck))
            .map(|m| out_zone(m.to));
        let mut tried: Vec<Print> = Vec::new();
        for candidate in Map::candidates(moved, s, player, anywhere) {
            let print: Print = match &candidate {
                Candidate::Card(id) => match state.print_of(top_of(*id)) {
                    Some(p) => p.into(),
                    // A card the player doesn't know is no card of the group.
                    None => continue,
                },
                Candidate::Print(p) => p.clone(),
            };
            if !group.passes(cards, &print) || tried.contains(&print) {
                continue;
            }
            tried.push(print.clone());
            let puts: Vec<Put> = match (w.to, w.onto.is_some()) {
                (Spot::OnActive, _) => bottoms(At::Active).into_iter().map(Put::Onto).collect(),
                (Spot::OnBench, _) => bottoms(At::Bench).into_iter().map(Put::Onto).collect(),
                (Spot::Active | Spot::Bench, true) => {
                    let at = if w.to == Spot::Active {
                        At::Active
                    } else {
                        At::Bench
                    };
                    let evolves_from = cards.of_print(&print).and_then(|c| c.evolves_from.clone());
                    bottoms(at)
                        .into_iter()
                        .filter(|&b| evolves_from.is_some() && top_name(b) == evolves_from)
                        .map(Put::Evolved)
                        .collect()
                }
                (Spot::Bench, false) => vec![Put::Benched],
                (Spot::Active, false) => vec![Put::Active],
                (Spot::Stadium, _) => vec![Put::Stadium],
                (Spot::Hand | Spot::Discard | Spot::Deck, _) => match &candidate {
                    Candidate::Card(id) if in_play(*id) => vec![Put::Out(out_zone(w.to))],
                    // Not in play: nothing to take out, so the copy is the position.
                    _ => Vec::new(),
                },
            };
            for put in puts {
                // A put the table skips is tried too while the filter is checked (#183, tests
                // only): the engine finding it nearer is a word or case missing from the table.
                let tries = filter.tries(&print, &candidate, put);
                if !tries && !checking() {
                    continue;
                }
                #[cfg(test)]
                if tries {
                    COPIED.with(|c| c.borrow_mut().push(print.to_string()));
                }
                let copy = match (&candidate, put, active_out) {
                    // The Active leaves play for the Benched Pokémon moved up.
                    (Candidate::Card(id), Put::Active, Some(zone)) => match me.active.as_ref() {
                        Some(active) => s
                            .with_card_put(active.stack[0], Put::Out(zone))
                            .with_card_put(*id, Put::Active),
                        None => s.with_card_put(*id, Put::Active),
                    },
                    (Candidate::Card(id), put, _) => s.with_card_put(*id, put),
                    (Candidate::Print(p), put, _) => s.with_print_put(player, p, put),
                };
                let nearer = promoted(copy, player)
                    .iter()
                    .any(|c| piece.short(c, player).is_some_and(|after| after < now));
                if !tries {
                    assert!(!nearer, "{}", filter.missed(&print, put, piece));
                    continue;
                }
                if nearer {
                    return Ok(Some((candidate, put)));
                }
            }
        }
        Ok(None)
    }

    /// Whether the piece is one above it on the path, or holds only when one above does (the
    /// same cards at the same place, narrowed further: "a Basic Fighting Energy passing
    /// Night Stretcher's filter in the hand" under "a Basic Fighting Energy in the hand").
    pub(crate) fn above(&self, piece: usize, above: &[usize]) -> bool {
        above
            .iter()
            .any(|&a| a == piece || self.pieces[piece].narrows(&self.pieces[a]))
    }

    /// Whether the way is dead for the turn at the position (ADR 0010): a need that is a limit
    /// of the turn, spent (`Piece::never_again_this_turn`, not holding), so no play this turn
    /// makes it again.
    pub(crate) fn dead_for_the_turn(&self, way: usize, s: &Session, player: Player) -> bool {
        self.ways[way]
            .needs
            .iter()
            .any(|&n| self.pieces[n].never_again_this_turn() && !self.pieces[n].holds(s, player))
    }

    /// Whether the piece has a way left (`Left`). A piece above it on the path has none there:
    /// a way that needs a piece above it is never followed (ADR 0010).
    pub(crate) fn way_left(&self, piece: usize, s: &Session, player: Player, above: &mut Vec<usize>) -> Left {
        if self.above(piece, above) {
            return Left::No;
        }
        if self.pieces[piece].not_grown().is_some() {
            return Left::NotJudged {
                piece,
                case: Unjudged::NotGrown,
            };
        }
        above.push(piece);
        let mut left = Left::No;
        for &w in &self.ways_to[piece] {
            match self.status_below(w, s, player, above) {
                Status::Alive | Status::Unmet => {
                    left = Left::Yes;
                    break;
                }
                Status::NotJudged { piece, case } => {
                    if left == Left::No {
                        left = Left::NotJudged { piece, case };
                    }
                }
                Status::Dead { .. } | Status::NoNearer => {}
            }
        }
        above.pop();
        left
    }
}

/// The copy, or with its Active Spot empty, a copy per Benched Pokémon of the player's
/// promoted (rulebook: a Pokémon leaving the Active Spot is replaced from the Bench).
fn promoted<'c>(copy: Session<'c>, player: Player) -> Vec<Session<'c>> {
    let me = &copy.state().players[player as usize];
    if me.active.is_some() || me.bench.is_empty() {
        return vec![copy];
    }
    let bench: Vec<Id> = me.bench.iter().map(|pk| pk.stack[0]).collect();
    bench
        .into_iter()
        .map(|b| copy.with_card_put(b, Put::Active))
        .collect()
}

#[cfg(test)]
thread_local! {
    /// The prints `Map::nearer` tried on a copy of the position, on this thread.
    static COPIED: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The prints tried on a copy since the last call, on this thread (a test's count of copy
/// checks).
#[cfg(test)]
pub(crate) fn take_copied() -> Vec<String> {
    COPIED.with(|c| std::mem::take(&mut *c.borrow_mut()))
}

/// A DSL word of the table (`Piece::changed_by`): a continuous modifier of a kind, or a
/// removal of Abilities (`no_abilities`), which can turn such a modifier off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Word {
    Modifier(ValueKind),
    AbilityRemoval,
}

/// A row of the table of what can change a piece the engine judges (`Piece::changed_by`).
struct ChangedBy {
    /// The DSL words (`retreat_cost(…)`, `no_abilities`) that change it.
    words: &'static [Word],
    /// The Pokémon the piece reads.
    reads: At,
}

impl ChangedBy {
    /// The continuous effects of the print's card file (of its Ability, as a Tool, as a
    /// Stadium, …) that are words of the piece.
    fn words_in_file(&self, cards: &Cards, print: &str) -> Vec<&'static ContinuousEffect> {
        let word = |e: &ContinuousEffect| match &e.kind {
            ContinuousKind::Modifier(m) => Some(Word::Modifier(m.value())),
            ContinuousKind::Restriction(Restriction::NoAbilities { .. }) => Some(Word::AbilityRemoval),
            // Not a word of any row.
            ContinuousKind::Restriction(_) => None,
        };
        cards
            .of_print(print)
            .and_then(|card| crate::cards::of(&card.id))
            .map(|def| {
                def.continuous
                    .iter()
                    .filter(|e| {
                        word(e).is_some_and(|w: Word| self.words.contains(&w) && !taken_out(Case::Word(w)))
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Whether the print's card file has one of the piece's words.
    fn in_file(&self, cards: &Cards, print: &str) -> bool {
        !self.words_in_file(cards, print).is_empty()
    }
}

/// The filter of the table at a position (M6c 14): whether a card and place can change a piece
/// the engine judges, so that `Map::nearer` tries them on a copy. It tries a put when the
/// card's file has one of the piece's words, or the put reaches the Pokémon the piece reads
/// (onto it, evolving it, a switch), or it reaches a Pokémon holding a card with such a word
/// (onto it, evolving it: it covers that card or changes what the word's condition on its
/// holder reads), or it replaces such a card (the Stadium in play), or a word in play has a
/// condition on the board (`when`), which any put may make hold; a card taken out of play when
/// it leaves the Pokémon the piece reads or one holding a card with such a word. Any other put
/// leaves every card the piece reads as it was. A speed-up only: in tests every put it skips
/// is tried too and fails when the engine finds it nearer (#183, `checking`).
pub(crate) struct WordFilter<'a, 'c> {
    changed: ChangedBy,
    s: &'a Session<'c>,
    player: Player,
    on_the_board: bool,
}

impl<'a, 'c> WordFilter<'a, 'c> {
    /// The filter for the piece at the position; none for a piece not judged by the engine.
    pub(crate) fn new(piece: &Piece, s: &'a Session<'c>, player: Player) -> Option<Self> {
        let changed = piece.changed_by()?;
        let state = s.state();
        // A word in play (either player's Pokémon, attached cards, the Stadium) with a
        // condition on the board ("if X is in play").
        let on_the_board = !taken_out(Case::OnTheBoard)
            && state
                .players
                .iter()
                .flat_map(|p| p.active.iter().chain(&p.bench))
                .flat_map(|pk| pk.stack.iter().chain(&pk.attached))
                .chain(&state.stadium)
                .filter_map(|&id| state.print_of(id))
                .any(|p| {
                    changed
                        .words_in_file(s.card_data(), p)
                        .iter()
                        .any(|e| e.when.is_some())
                });
        Some(WordFilter {
            changed,
            s,
            player,
            on_the_board,
        })
    }

    fn pokemon(&self) -> impl Iterator<Item = &'a crate::game::state::Pokemon> {
        let me = &self.s.state().players[self.player as usize];
        me.active.iter().chain(&me.bench)
    }

    fn has_word(&self, id: Id) -> bool {
        self.s
            .state()
            .print_of(id)
            .is_some_and(|p| self.changed.in_file(self.s.card_data(), p))
    }

    /// Whether the Pokémon (by its bottom card) is one the piece reads.
    fn reads(&self, bottom: Id) -> bool {
        let me = &self.s.state().players[self.player as usize];
        match self.changed.reads {
            At::Active => me.active.iter().any(|pk| pk.stack[0] == bottom),
            At::Bench => me.bench.iter().any(|pk| pk.stack[0] == bottom),
            At::InPlay => self.pokemon().any(|pk| pk.stack[0] == bottom),
        }
    }

    /// Whether the Pokémon (by its bottom card) holds a card (in its stack or attached) whose
    /// file has one of the piece's words.
    fn holds_word(&self, bottom: Id) -> bool {
        !taken_out(Case::Covers)
            && self
                .pokemon()
                .find(|pk| pk.stack[0] == bottom)
                .is_some_and(|pk| pk.stack.iter().chain(&pk.attached).any(|&id| self.has_word(id)))
    }

    /// The Pokémon of the player's (by its bottom card) the card is in the stack of or
    /// attached to.
    pub(crate) fn holder(&self, id: Id) -> Option<Id> {
        self.pokemon()
            .find(|pk| pk.stack.contains(&id) || pk.attached.contains(&id))
            .map(|pk| pk.stack[0])
    }

    /// Whether the card of this print (the candidate) put at the place is tried on a copy.
    pub(crate) fn tries(&self, print: &str, candidate: &Candidate, put: Put) -> bool {
        if self.changed.in_file(self.s.card_data(), print) || self.on_the_board {
            return true;
        }
        match put {
            Put::Onto(bottom) | Put::Evolved(bottom) => self.reads(bottom) || self.holds_word(bottom),
            // A switch changes the Active Spot and the Bench both.
            Put::Active => true,
            Put::Benched => self.changed.reads != At::Active,
            Put::Stadium => {
                !taken_out(Case::Replaces) && self.s.state().stadium.iter().any(|&id| self.has_word(id))
            }
            Put::Out(_) => match candidate {
                Candidate::Card(id) => self
                    .holder(*id)
                    .is_some_and(|b| self.reads(b) || self.holds_word(b)),
                Candidate::Print(_) => false,
            },
        }
    }

    /// The failure of the check: a put the filter skips that the engine finds nearer, with
    /// its card, place and piece.
    fn missed(&self, print: &str, put: Put, piece: &Piece) -> String {
        let cards = self.s.card_data();
        let name = |id: Id| {
            self.s
                .state()
                .print_of(id)
                .and_then(|p| cards.of_print(p))
                .map_or("a card".to_string(), |c| c.name.clone())
        };
        let pokemon = |bottom: Id| {
            let me = &self.s.state().players[self.player as usize];
            let at = if me.active.iter().any(|pk| pk.stack[0] == bottom) {
                "Active"
            } else {
                "Benched"
            };
            let top = self
                .pokemon()
                .find(|pk| pk.stack[0] == bottom)
                .and_then(|pk| pk.stack.last().copied())
                .unwrap_or(bottom);
            format!("the {at} {}", name(top))
        };
        let place = match put {
            Put::Onto(b) => format!("attached to {}", pokemon(b)),
            Put::Evolved(b) => format!("evolving {}", pokemon(b)),
            Put::Benched => "onto the Bench".to_string(),
            Put::Active => "moved up to the Active Spot".to_string(),
            Put::Stadium => "as the Stadium".to_string(),
            Put::Out(zone) => format!("taken out of play to {zone:?}"),
        };
        let card = cards
            .of_print(print)
            .map_or(print.to_string(), |c| format!("{} ({print})", c.name));
        format!(
            "the DSL-word filter skips {card} {place}, but the engine finds \"{}\" nearer on the copy: \
             a word or case missing from the table (Piece::changed_by, #183)",
            piece.describe(cards)
        )
    }
}

thread_local! {
    /// Whether the filter is checked on this thread (#183): on in the crate's tests, turned on
    /// by the integration tests that run the map (`check_the_word_filter`), off on the site.
    static CHECK: std::cell::Cell<bool> = const { std::cell::Cell::new(cfg!(test)) };
}

/// Turns the check of the DSL-word filter on or off for this thread: every put the filter
/// skips is also tried on the copy, and one the engine finds nearer panics with its card,
/// place and piece (#183). For tests; the site never turns it on.
#[doc(hidden)]
pub fn check_the_word_filter(on: bool) {
    CHECK.with(|c| c.set(on));
}

fn checking() -> bool {
    CHECK.with(|c| c.get())
}

/// A word or case of the table, for a test to take out (#183: the check fails without it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Case {
    Word(Word),
    /// A put reaching a Pokémon holding a card with a word.
    Covers,
    /// A Stadium replacing one with a word.
    Replaces,
    /// A word in play with a condition on the board.
    OnTheBoard,
}

#[cfg(test)]
thread_local! {
    static TAKEN_OUT: std::cell::RefCell<Vec<Case>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Takes a word or case out of the table on this thread, for the rest of the test.
#[cfg(test)]
pub(crate) fn take_out(case: Case) {
    TAKEN_OUT.with(|t| t.borrow_mut().push(case));
}

#[cfg(test)]
fn taken_out(case: Case) -> bool {
    TAKEN_OUT.with(|t| t.borrow().contains(&case))
}

#[cfg(not(test))]
fn taken_out(_: Case) -> bool {
    false
}

/// The player's deck as they know it, by print: their unseen cards (`unseen`: their decklist
/// less every card of theirs known to be elsewhere), which hold their unknown prizes too until
/// they look at their deck. Empty when the record doesn't hold their decklist.
pub(crate) fn in_deck(s: &Session, player: Player) -> Contents {
    match &s.record().start.players[player as usize].deck.contents {
        Some(list) => unseen(s.state(), list, player),
        None => Contents::new(),
    }
}

/// The card a source is, for the lookup; none for an action of the game.
pub(crate) fn source_print(source: &Source) -> Option<&Print> {
    match source {
        Source::Action(_) => None,
        Source::Trainer(p)
        | Source::AttachTrigger(p)
        | Source::Stadium(p)
        | Source::Ability { print: p, .. } => Some(p),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::testing::cards;

    const NIGHT_STRETCHER: &str = "ASC-196";
    const ULTRA_BALL: &str = "MEG-131";
    const LILLIES_DETERMINATION: &str = "MEG-119";
    const FIGHTING: &str = "MEE-14";

    /// The ways to a piece, by name.
    fn ways_to(map: &Map, piece: usize) -> Vec<String> {
        map.ways_to[piece]
            .iter()
            .map(|&w| map.way_name(w, cards()))
            .collect()
    }

    #[test]
    fn the_owners_example_basic_fighting_energy_from_the_discard_pile_or_a_draw() {
        // `docs/solver.md`, "The owner's example": the goal a Basic Fighting Energy in the hand.
        let prints: Vec<Print> = [NIGHT_STRETCHER, ULTRA_BALL, LILLIES_DETERMINATION, FIGHTING]
            .map(String::from)
            .to_vec();
        let goal = Piece::InHand(Group::of(&CardGroup {
            names: vec!["Basic Fighting Energy".into()],
            prints: Vec::new(),
        }));
        let map = Map::build(cards(), &prints, goal);
        let ways = ways_to(&map, map.root);
        // Night Stretcher takes one back from the discard pile; Lillie's Determination draws;
        // Ultra Ball's search is a way only with a need no card of the decklist passes (a Basic
        // Fighting Energy that is a Pokémon), so it is never played for it.
        assert_eq!(ways, ["Night Stretcher", "Ultra Ball", "Lillie's Determination"]);
        let ball = map.ways_to[map.root][1];
        let need = &map.pieces[map.ways[ball].moved.unwrap()];
        assert!(matches!(need, Piece::InDeck(_)), "{need:?}");
        let group = need.group().unwrap();
        assert!(!prints.iter().any(|p| group.passes(cards(), p)), "{need:?}");
        // The discard pile piece Night Stretcher needs: the retreat discarding it from the
        // Active is a way; Ultra Ball's discard isn't, as it needs the Energy in the hand, the
        // piece at the root.
        let discard = map
            .pieces
            .iter()
            .position(|p| matches!(p, Piece::InDiscard(_)))
            .unwrap();
        assert_eq!(ways_to(&map, discard), ["retreat"]);
        // The draw needs a Basic Fighting Energy in the deck.
        let lillies = map.ways_to[map.root]
            .iter()
            .find(|&&w| map.way_name(w, cards()) == "Lillie's Determination")
            .unwrap();
        assert!(
            map.ways[*lillies]
                .needs
                .iter()
                .any(|&n| matches!(map.pieces[n], Piece::InDeck(_))),
            "{:?}",
            map.ways[*lillies]
        );
    }
}
