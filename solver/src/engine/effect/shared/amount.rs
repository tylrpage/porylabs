//! Amounts an attack's text works out: what is counted, and the coins flipped for it.

use crate::cards;
use crate::engine::Session;
use crate::game::queries::prizes_remaining;
use crate::game::{Id, Player};

use super::filter::Type;
use super::pokemon::{Pokemons, Whose, owner_in_play};

/// What an `AttackDamage` counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DamageCount {
    /// The heads of the attack's own coin flips.
    Heads(Flips),
    /// The Prize cards `whose` side has taken (6 less those remaining).
    PrizesTaken(Whose),
    /// The cards in `whose` side's hand.
    CardsInHand(Whose),
    /// The Energy of these types attached to these Pokémon, as each card provides it there
    /// (`energy_on`): a unit that is of two of the types counts once.
    EnergyOn { types: &'static [Type], among: Pokemons },
}

/// How many coins an attack flips for its damage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flips {
    /// "Flip n coins."
    Coins(u32),
    /// "Flip a coin until you get tails."
    UntilTails,
}

/// How much Energy of these types is attached to the Pokémon: an amount of damage and a goal count it
/// the same way (`cards::energy_counted`).
pub fn energy_on(types: &[impl AsRef<str>], pk: &crate::game::state::Pokemon, s: &Session) -> u32 {
    let Some(holder) = pk.stack.last().and_then(|&id| s.card(id)) else {
        return 0;
    };
    let attached = pk.attached.iter().filter_map(|&id| s.card(id));
    attached
        .map(|card| cards::energy_counted(types, card, holder))
        .sum()
}

/// A count that needs no coin flip, read now (`None` for coin heads).
pub(in crate::engine) fn count_now(s: &Session, player: Player, count: DamageCount) -> Option<u32> {
    match count {
        DamageCount::Heads(_) => None,
        DamageCount::PrizesTaken(whose) => {
            Some(6u32.saturating_sub(prizes_remaining(&s.state, whose.of(player))))
        }
        DamageCount::CardsInHand(whose) => Some(s.state.players[whose.of(player) as usize].hand.len() as u32),
        DamageCount::EnergyOn { types, among } => {
            let on = |(id, _): (Id, u32)| {
                let side = &s.state.players[owner_in_play(s, id) as usize];
                let mut all = side.active.iter().chain(&side.bench);
                let pk = all.find(|pk| pk.stack[0] == id).expect("listed in play");
                energy_on(types, pk, s)
            };
            Some(among.list(s, player).into_iter().map(on).sum())
        }
    }
}

/// `per`, or `per` for each of `count` now (`None` for coin heads).
pub(in crate::engine) fn amount_now(
    s: &Session,
    player: Player,
    per: u32,
    count: Option<DamageCount>,
) -> Option<u32> {
    match count {
        None => Some(per),
        Some(count) => count_now(s, player, count).map(|n| per * n),
    }
}
