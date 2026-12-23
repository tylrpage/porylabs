//! The positions of the player's commands on the line being searched, so that a loop of plays ends
//! (Scoop Up Cyclone takes back a Pokémon whose Ability takes back Scoop Up Cyclone).
//!
//! A position met again on its own line brings nothing new: whatever can be done from it the first
//! time round can be tried there. So its odds count as 0 that time: exact when the plays between are
//! sure to lead back. When a coin, a draw or the opponent's choice is among them, going round again may
//! be worth more, so the odds are only "at least" (`back_by_chance`). The odds of the positions in
//! between leave out going round once more, so they aren't stored.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use super::key::Key;

#[derive(Default)]
pub(super) struct LinePath {
    /// Each position on the line, with how many positions, and how many chance steps, come before it.
    on: RefCell<HashMap<Key, (usize, usize)>>,
    /// How many chance steps the line has so far.
    chances: Cell<usize>,
    /// A position was met again with a chance step in between.
    back_by_chance: Cell<bool>,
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
        let Some((at, chances)) = key.and_then(|key| self.on.borrow().get(key).copied()) else {
            return false;
        };
        self.back_by_chance
            .set(self.back_by_chance.get() || self.chances.get() > chances);
        self.came_back_to(Some(at));
        true
    }

    /// Works out what follows a chance step.
    pub(super) fn by_chance<T>(&self, what: impl FnOnce() -> T) -> T {
        self.chances.set(self.chances.get() + 1);
        let out = what();
        self.chances.set(self.chances.get() - 1);
        out
    }

    /// Whether a line came back to a position of its own with a chance step in between: the odds are
    /// then a floor.
    pub(super) fn back_by_chance(&self) -> bool {
        self.back_by_chance.get()
    }

    pub(super) fn enter(&self, key: Option<&Key>) -> Entered {
        let mut on = self.on.borrow_mut();
        let at = on.len();
        if let Some(key) = key {
            on.insert(key.clone(), (at, self.chances.get()));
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A, B, A again: sure to come back, it brings nothing new. With a chance step in between, going
    /// round again may be worth more. What was worked out under it isn't stored, but for A itself.
    #[test]
    fn a_return_through_a_chance_step_is_told_from_a_sure_one() {
        for by_chance in [false, true] {
            let path = LinePath::default();
            let (a, b): (Key, Key) = (vec![1], vec![2]);
            let first = path.enter(Some(&a));
            let second = path.enter(Some(&b));
            assert!(match by_chance {
                true => path.by_chance(|| path.comes_back(Some(&a))),
                false => path.comes_back(Some(&a)),
            });
            path.leave(Some(&b), &second);
            assert!(!path.may_store());
            path.resume(second);
            path.leave(Some(&a), &first);
            assert!(path.may_store());
            path.resume(first);
            assert_eq!(path.back_by_chance(), by_chance);
            assert!(!path.comes_back(Some(&a)));
        }
    }
}
