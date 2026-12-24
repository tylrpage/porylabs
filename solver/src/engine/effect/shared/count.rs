//! How many cards a step takes.

use crate::game::action::Zone;

/// How many cards a step takes: between `min` and `max` (fewer when there aren't that many).
/// `up_to` marks a printed "up to": `min` is then 1, what a Trainer or an Ability takes, and
/// the raw minimum is private: `fewest` gives the minimum for cards from the deck or the discard
/// pile, `least` for the others (the hand, cards in play).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Count {
    min: u32,
    pub max: u32,
    pub up_to: bool,
}

impl Count {
    pub fn new(min: u32, max: u32, up_to: bool) -> Count {
        Count { min, max, up_to }
    }

    /// The least the player takes when they can. "Up to" in an attack may take 0; in a Trainer
    /// or an Ability it takes at least 1 (TPCi Rules Team 2026-02-19,
    /// https://compendium.pokegym.net/ruling/2301/; owner 2026-12-07). For cards from the deck or the
    /// discard pile read `fewest`, which has the ruling's exception.
    pub fn least(self, in_attack: bool) -> u32 {
        if self.up_to && in_attack { 0 } else { self.min }
    }

    /// The fewest cards an effect lets the player take from `from`: the deck (searched, or its top
    /// cards looked at) or the discard pile. `any_card` when it asks for no kind, by its filter or by
    /// what it does with the card (one that evolves a Pokémon is a kind). `most` is the most they can
    /// take there, and it is never more than that.
    /// - **Any card**: the number the text says, at least 1 for "up to", in an attack too: that there are
    ///   cards both players know (the exception in the ruling `least` cites).
    /// - **A kind, from the deck**: 0. Only the player sees the cards, so they may find none
    ///   (2008-05-08, https://compendium.pokegym.net/ruling/903/).
    /// - **A kind, from the discard pile**, which both players see: `least`.
    ///
    /// "Any number" is 0 in each. The ruling's exception names the deck and the discard pile, so any card
    /// from anywhere else (the hand) is `least` too.
    pub fn fewest(self, from: Zone, any_card: bool, in_attack: bool, most: u32) -> u32 {
        let fewest = match (from, any_card) {
            (Zone::Deck | Zone::Discard, true) => self.min,
            (Zone::Deck, false) => 0,
            _ => self.least(in_attack),
        };
        fewest.min(most)
    }

    /// Every card that passes (`discard_your_hand`): at least and at most all of them.
    pub fn all() -> Count {
        Count::new(u32::MAX, u32::MAX, false)
    }

    /// Takes every card that passes, however many.
    pub fn is_all(self) -> bool {
        self.min == u32::MAX
    }
}
