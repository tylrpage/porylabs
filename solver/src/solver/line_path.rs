//! The positions of the player's commands on the line being searched, so that a loop of plays ends
//! (Scoop Up Cyclone takes back a Pokémon whose Ability takes back Scoop Up Cyclone).
//!
//! A position met again on its own line brings nothing new: whatever can be done from it the first
//! time round can be tried there. So its odds count as 0 that time: exact when the plays between are
//! sure to lead back, and never too high when a coin or a draw is among them. The odds of the
//! positions in between leave out going round once more, so they aren't stored.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use super::key::Key;

#[derive(Default)]
pub(super) struct LinePath {
    /// Each position on the line, with how many come before it.
    on: RefCell<HashMap<Key, usize>>,
    /// The first position of the line that what is being worked out came back to.
    back_to: Cell<Option<usize>>,
}

/// A position entered: what the ones before it had come back to.
pub(super) struct Entered {
    at: usize,
    before: Option<usize>,
}

impl LinePath {
    /// Whether the position is on the line already.
    pub(super) fn comes_back(&self, key: Option<&Key>) -> bool {
        let Some(at) = key.and_then(|key| self.on.borrow().get(key).copied()) else {
            return false;
        };
        self.came_back_to(Some(at));
        true
    }

    pub(super) fn enter(&self, key: Option<&Key>) -> Entered {
        let mut on = self.on.borrow_mut();
        let at = on.len();
        if let Some(key) = key {
            on.insert(key.clone(), at);
        }
        Entered {
            at,
            before: self.back_to.take(),
        }
    }

    /// The position is worked out. Whether it may be stored is `may_store`'s to say, before
    /// `resume`.
    pub(super) fn leave(&self, key: Option<&Key>, entered: &Entered) {
        if let Some(key) = key {
            self.on.borrow_mut().remove(key);
        }
        // Back to this one or a later one: all of it was tried from here.
        self.back_to.set(self.back_to.get().filter(|&to| to < entered.at));
    }

    /// Whether the odds just worked out hold for any line that gets here.
    pub(super) fn may_store(&self) -> bool {
        self.back_to.get().is_none()
    }

    pub(super) fn resume(&self, entered: Entered) {
        self.came_back_to(entered.before);
    }

    fn came_back_to(&self, at: Option<usize>) {
        let first = self.back_to.get().into_iter().chain(at).min();
        self.back_to.set(first);
    }
}
