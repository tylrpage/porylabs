//! Choosing Pokémon: whose, which of those in play, and "this Pokémon".

use crate::engine::Session;
use crate::game::action::Zone;
use crate::game::{Id, Player};

use super::filter::{Filter, passes};

/// Whose Pokémon a step acts on, from the side of the player whose card it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whose {
    Yours,
    Opponents,
}

impl Whose {
    pub(in crate::engine) fn of(self, player: Player) -> Player {
        match self {
            Whose::Yours => player,
            Whose::Opponents => 1 - player,
        }
    }
}

/// Some of the Pokémon in play: `whose` side's (`None`: both players'), in the Active Spot or on
/// the Bench (`only`), or both (`None`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pokemons {
    pub whose: Option<Whose>,
    pub only: Option<Zone>,
}

impl Pokemons {
    /// Each of these Pokémon (by bottom card) with its damage counters: the player's first, each
    /// side's Active first.
    pub(in crate::engine) fn list(self, s: &Session, player: Player) -> Vec<(Id, u32)> {
        let sides = match self.whose {
            Some(whose) => vec![whose.of(player)],
            None => vec![player, 1 - player],
        };
        let mut out = Vec::new();
        for owner in sides {
            let side = &s.state.players[owner as usize];
            let active = side.active.iter().filter(|_| self.only != Some(Zone::Bench));
            let bench = side.bench.iter().filter(|_| self.only != Some(Zone::Active));
            out.extend(active.chain(bench).map(|pk| (pk.stack[0], pk.counters)));
        }
        out
    }
}

/// The Pokémon a step does something to (`Damage`, `Leave`): those of `among` whose top card
/// passes `filter`, with damage counters on them if `with_counters`; all of them, or as many as
/// `choose` of the player's choice.
#[derive(Clone, Debug, PartialEq)]
pub struct WhichPokemon {
    pub among: Pokemons,
    pub filter: Filter,
    pub with_counters: bool,
    /// How many the player chooses, each once (all there are when fewer); none: every one.
    pub choose: Option<u32>,
}

impl WhichPokemon {
    /// The Pokémon (by bottom card, the Active first) it may be done to now.
    pub(in crate::engine) fn list(&self, s: &Session, player: Player) -> Vec<Id> {
        self.among
            .list(s, player)
            .into_iter()
            .filter(|&(_, counters)| !self.with_counters || counters > 0)
            .map(|(id, _)| id)
            .filter(|&id| {
                self.filter.is_any()
                    || crate::engine::turn::top_id(s, owner_in_play(s, id), id)
                        .is_some_and(|top| passes(s, top, &self.filter))
            })
            .collect()
    }
}

/// The player whose Pokémon in play has this bottom card.
pub(in crate::engine) fn owner_in_play(s: &Session, bottom: Id) -> Player {
    (0..2)
        .find(|&p| crate::engine::turn::in_play(s, p).contains(&bottom))
        .expect("a Pokémon in play")
}

/// The Pokémon whose Ability or attack it is (by bottom card; none when it isn't the player's in play).
/// `source`: any card of it.
pub(in crate::engine) fn this_pokemon(s: &Session, player: Player, source: Id) -> Vec<Id> {
    let bottom = crate::engine::turn::bottom(s, player, source);
    let mut mine = crate::engine::turn::in_play(s, player);
    mine.retain(|&id| id == bottom);
    mine
}

pub(in crate::engine) const THIS_POKEMON: &str = "\"this Pokémon\" outside an Ability or an attack";
