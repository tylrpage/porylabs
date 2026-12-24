//! `Effect::Leave`: cards in play leave it.

use crate::cards;
use crate::engine::setup::at;
use crate::engine::{Choice, ChoiceKind, EngineError, Input, Pause, Pick, Session, Step};
use crate::game::action::{ChangeKind, DeckPos, Zone};
use crate::game::{Id, Player};

use super::shared::answer::cards_of;
use super::shared::count::Count;
use super::shared::filter::{Filter, passes};
use super::shared::pokemon::{THIS_POKEMON, WhichPokemon, owner_in_play, this_pokemon};
use super::shared::running::{in_attack, protected_from_attack, user};
use super::{Effect, Handler, NextStep, another};

/// The cards that leave play in a `Leave` step.
#[derive(Clone, Debug, PartialEq)]
pub enum Leaving {
    /// `count` cards attached to the Pokémon `from` says that pass `filter`, of the player's
    /// choice (all of them for `Count::all`). An Energy card counts for as many Energy as it
    /// provides there ("discard 2 Energy").
    Attached {
        filter: Filter,
        count: Count,
        from: LeavingFrom,
    },
    /// The Pokémon `LeavingFrom` says, each with its whole stack and every card attached.
    Pokemon(LeavingFrom),
    /// The Stadium in play, whoever's it is.
    Stadium,
}

/// The Pokémon that leave play, or that cards leave.
#[derive(Clone, Debug, PartialEq)]
pub enum LeavingFrom {
    /// The Pokémon whose Ability or attack it is.
    ThisPokemon,
    /// Those of a side, or of both: every one (the cards are then counted over all of them), or
    /// some the player chooses first (then for each of them).
    Of(WhichPokemon),
}

/// The engine's side of `Effect::Leave`.
pub(super) struct Leave;

impl Handler for Leave {
    fn does_nothing(
        &self,
        s: &Session,
        player: Player,
        card: Id,
        _before: &[Effect],
        effect: &Effect,
    ) -> bool {
        let Effect::Leave { what, .. } = effect else {
            another(effect)
        };
        match what {
            Leaving::Stadium => s.state.stadium.is_empty(),
            Leaving::Pokemon(from) => leaving_from(s, player, card, from).is_empty(),
            Leaving::Attached {
                filter,
                count: _,
                from,
            } => leaving_from(s, player, card, from)
                .iter()
                .all(|&id| leaving_cards(s, id, filter).is_empty()),
        }
    }

    fn is_a_cost(&self, cost: &Effect) -> bool {
        matches!(
            cost,
                        | Effect::Leave {
                what: Leaving::Attached {
                    from: LeavingFrom::ThisPokemon,
                    ..
                },
                ..
            }
        )
    }

    fn can_pay(&self, s: &Session, player: Player, card: Id, cost: &Effect) -> bool {
        match cost {
            Effect::Leave {
                what:
                    Leaving::Attached {
                        filter,
                        count,
                        from: from @ LeavingFrom::ThisPokemon,
                    },
                ..
            } => {
                let on = leaving_from(s, player, card, from);
                let there = on.iter().flat_map(|&id| leaving_cards(s, id, filter));
                there.map(|(_, n)| n).sum::<u32>() >= count.least(in_attack(s))
            }
            _ => false,
        }
    }

    fn run(&self, s: &mut Session, player: Player, effect: &Effect) -> Result<Option<Pause>, EngineError> {
        let &Effect::Leave { ref what, to } = effect else {
            another(effect)
        };
        if !matches!(to, Zone::Hand | Zone::Discard | Zone::Deck) {
            return Err(EngineError::Unsupported(
                "cards leaving play for anywhere but the hand, the discard pile or the deck",
            ));
        }
        let (from, attached) = match what {
            Leaving::Stadium => {
                let cards = s.state.stadium.clone();
                return leave_play(s, cards, to).map(|()| None);
            }
            Leaving::Pokemon(from) => (from, None),
            Leaving::Attached { filter, from, .. } => (from, Some(filter)),
        };
        let source = user(s);
        if source == Id::MAX && *from == LeavingFrom::ThisPokemon {
            return Err(EngineError::Unsupported(THIS_POKEMON));
        }
        let pokemon: Vec<Id> = s.listing(|| {
            let mut all = leaving_from(s, player, source, from);
            all.retain(|&id| attached.is_none_or(|filter| !leaving_cards(s, id, filter).is_empty()));
            all
        });
        let choose = match from {
            LeavingFrom::Of(which) => which.choose,
            LeavingFrom::ThisPokemon => None,
        };
        if pokemon.is_empty() {
            return Ok(None);
        }
        let Some(n) = choose else {
            s.queue.push_front(Step::next(LeaveFrom {
                player,
                effect: effect.clone(),
                pokemon,
            }));
            return Ok(None);
        };
        let n = n.min(pokemon.len() as u32);
        let choice = Choice {
            player,
            kind: ChoiceKind::InPlay,
            options: pokemon.into_iter().map(Pick::Card).collect(),
            min: n,
            max: n,
            only: Vec::new(),
            alike: Vec::new(),
        };
        Ok(Some(Pause::Choice(choice)))
    }

    fn resume(
        &self,
        s: &mut Session,
        player: Player,
        effect: &Effect,
        input: Input,
    ) -> Result<(), EngineError> {
        let Effect::Leave { what, .. } = effect else {
            another(effect)
        };
        let chosen = cards_of(input);
        // Whole Pokémon leave together; of cards attached, some for each Pokémon.
        let together = match what {
            Leaving::Attached { .. } => 1,
            Leaving::Pokemon(_) | Leaving::Stadium => chosen.len(),
        };
        for pokemon in chosen.chunks(together).rev() {
            s.queue.push_front(Step::next(LeaveFrom {
                player,
                effect: effect.clone(),
                pokemon: pokemon.to_vec(),
            }));
        }
        Ok(())
    }
}

/// A `Leave` from these Pokémon (by bottom card), once they are known: their cards leave play,
/// or a choice of which.
#[derive(Debug)]
struct LeaveFrom {
    player: Player,
    effect: Effect,
    pokemon: Vec<Id>,
}

impl NextStep for LeaveFrom {
    fn names(&self, id: Id) -> bool {
        self.pokemon.contains(&id)
    }

    fn exec(&self, s: &mut Session) -> Result<Option<Pause>, EngineError> {
        let &LeaveFrom {
            player,
            ref effect,
            ref pokemon,
        } = self;
        let &Effect::Leave { ref what, to } = effect else {
            another(effect)
        };
        let mut on = pokemon.clone();
        on.retain(|&id| !protected_from_attack(s, player, id));
        let (filter, count) = match what {
            Leaving::Attached {
                filter,
                count,
                from: _,
            } => (filter, *count),
            Leaving::Pokemon(_) => {
                let players = s.state.players.iter();
                let all = players.flat_map(|p| p.active.iter().chain(&p.bench));
                let whole = all.filter(|pk| on.contains(&pk.stack[0]));
                let cards = whole.flat_map(|pk| pk.stack.iter().chain(&pk.attached));
                let cards = cards.copied().collect();
                return leave_play(s, cards, to).map(|()| None);
            }
            Leaving::Stadium => unreachable!("not a Pokémon"),
        };
        let cards: Vec<(Id, u32)> =
            s.listing(|| on.iter().flat_map(|&id| leaving_cards(s, id, filter)).collect());
        if cards.is_empty() {
            return Ok(None);
        }
        let there = cards.len() as u32;
        if count.is_all() {
            return leave_play(s, cards.into_iter().map(|(id, _)| id).collect(), to).map(|()| None);
        }
        let (min, max) = (count.least(in_attack(s)), count.max);
        // "Up to n": any n cards, each for at least 1.
        let only = match !count.up_to && max > 1 && min == max && cards.iter().any(|(_, n)| *n > 1) {
            true => leaving_sets(&cards, max),
            false => Vec::new(),
        };
        let sizes = only.first().zip(only.last());
        let sizes = sizes.map(|(least, most)| (least.len() as u32, most.len() as u32));
        let (min, max) = sizes.unwrap_or((min.min(there), max.min(there)));
        let choice = Choice {
            player,
            kind: match to {
                Zone::Discard => ChoiceKind::Discard,
                _ => ChoiceKind::Attached,
            },
            options: cards.into_iter().map(|(id, _)| Pick::Card(id)).collect(),
            min,
            max,
            only,
            alike: Vec::new(),
        };
        Ok(Some(Pause::Choice(choice)))
    }

    fn resume(&self, s: &mut Session, input: Input) -> Result<(), EngineError> {
        let effect = &self.effect;
        let &Effect::Leave { to, .. } = effect else {
            another(effect)
        };
        leave_play(s, cards_of(input), to)
    }
}

/// The Pokémon (by bottom card) that leave play or that cards leave. `source`: the Pokémon whose
/// Ability or attack it is (any card of it).
fn leaving_from(s: &Session, player: Player, source: Id, from: &LeavingFrom) -> Vec<Id> {
    match from {
        LeavingFrom::ThisPokemon => this_pokemon(s, player, source),
        LeavingFrom::Of(which) => which.list(s, player),
    }
}

/// The cards attached to the Pokémon (by bottom card) that pass `filter` there, each with how many
/// it counts for: an Energy card for the Energy it provides there.
fn leaving_cards(s: &Session, pokemon: Id, filter: &Filter) -> Vec<(Id, u32)> {
    let side = &s.state.players[owner_in_play(s, pokemon) as usize];
    let mut all = side.active.iter().chain(&side.bench);
    let Some(pk) = all.find(|pk| pk.stack[0] == pokemon) else {
        return Vec::new();
    };
    let holder = pk.stack.last().and_then(|&id| s.card(id));
    let passing = pk.attached.iter().copied().filter(|&id| match holder {
        Some(holder) if filter.reads_type() => s
            .card(id)
            .is_some_and(|card| filter.passes_attached(card, holder)),
        _ => passes(s, id, filter),
    });
    let counts_for = |id: Id| match (s.card(id), holder) {
        (Some(card), Some(holder)) => cards::energy_provided(card, holder).len().max(1) as u32,
        _ => 1,
    };
    // "All": how many each counts for isn't asked.
    passing.map(|id| (id, counts_for(id))).collect()
}

/// The answers for `count` of these cards when some count for more than 1: "until you've fulfilled
/// the Energy requirement", and never more cards than the number asked for (compendium 2127,
/// 2025-03-27, of the Retreat Cost, https://compendium.pokegym.net/ruling/2127/); as many as there
/// are when there are fewer (2031, 2024-09-12, https://compendium.pokegym.net/ruling/2031/).
fn leaving_sets(cards: &[(Id, u32)], count: u32) -> Vec<Vec<Pick>> {
    let total: u32 = cards.iter().map(|(_, n)| n).sum();
    let mut out: Vec<Vec<Pick>> = Vec::new();
    for mask in 1u64..(1 << cards.len()) {
        if mask.count_ones() > count {
            continue;
        }
        let set = || {
            (0..cards.len())
                .filter(|i| mask & (1 << i) != 0)
                .map(|i| cards[i])
        };
        if set().map(|(_, n)| n).sum::<u32>() >= count.min(total) {
            out.push(set().map(|(id, _)| Pick::Card(id)).collect());
        }
    }
    out.sort_by_key(Vec::len);
    out
}

/// Cards in play into the hand or the discard pile, or into the deck and a shuffle: each its
/// owner's.
fn leave_play(s: &mut Session, cards: Vec<Id>, to: Zone) -> Result<(), EngineError> {
    if cards.is_empty() {
        return Ok(());
    }
    if to != Zone::Deck {
        return s.change(ChangeKind::Move { cards, to: at(to) });
    }
    let owners: Vec<Player> = cards.iter().map(|id| s.state.cards[id].owner).collect();
    s.change(ChangeKind::ToDeck {
        cards,
        pos: DeckPos::Pool,
    })?;
    for player in (0..2).filter(|p| owners.contains(p)) {
        s.change(ChangeKind::Shuffle { player })?;
    }
    Ok(())
}
