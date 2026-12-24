//! How many cards a step takes.

/// How many cards a step takes: between `min` and `max` (fewer when there aren't that many).
/// `up_to` marks a printed "up to": `min` is then 1, what a Trainer or an Ability takes, and
/// `least` gives the minimum where it is used. The raw minimum is private: always read it
/// through `least()`, which knows an attack's "up to" may take 0.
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
    /// https://compendium.pokegym.net/ruling/2301/; owner 2026-12-07). A deck search with it
    /// may still find none (the deck is hidden): that is the search's own rule, not this.
    pub fn least(self, in_attack: bool) -> u32 {
        if self.up_to && in_attack { 0 } else { self.min }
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
