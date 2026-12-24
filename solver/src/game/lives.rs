//! Each Pokémon in play followed through the history, by every kind of change that moves a card
//! (`queries::moved_cards`). A Pokémon is its place in play, not its bottom card: a change by hand can
//! take a card from under it, which no play does. The queries (`queries.rs`) read a Pokémon by its
//! bottom card, which is quicker, and come here when that can't answer.

use super::action::{ActionKind, Zone};
use super::queries::moved_cards;
use super::record::{Id, Player};
use super::state::{State, Step};

/// One Pokémon, from when it came into play.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Life {
    /// Its number, in the order the Pokémon of the game came into play.
    pub(super) number: u32,
    /// Its cards, bottom first, each with the turn it was put onto the one under it (`None`: it came
    /// into play as the Pokémon).
    cards: Vec<(Id, Option<u32>)>,
    /// The turn it came into play.
    pub(super) entered: u32,
    /// The last turn its top card left it and the rest stayed.
    pub(super) devolved: Option<u32>,
    /// The last turn it used its Ability, since it came into play or evolved.
    pub(super) used: Option<u32>,
}

impl Life {
    pub(super) fn has(&self, card: Id) -> bool {
        self.cards.iter().any(|&(id, _)| id == card)
    }

    pub(super) fn stack(&self) -> Vec<Id> {
        self.cards.iter().map(|&(id, _)| id).collect()
    }

    fn top(&self) -> Option<Id> {
        self.cards.last().map(|&(id, _)| id)
    }

    /// The turn it last evolved, by the cards still on it.
    pub(super) fn evolved(&self) -> Option<u32> {
        self.cards.iter().filter_map(|&(_, turn)| turn).max()
    }
}

/// The Pokémon in play, and every Ability use followed over.
#[derive(Clone, Debug, Default)]
pub(super) struct Lives {
    lives: Vec<Life>,
    next: u32,
}

impl Lives {
    /// The Pokémon that `card` is part of the stack of.
    pub(super) fn of(&self, card: Id) -> Option<&Life> {
        self.lives.iter().find(|life| life.has(card))
    }

    /// The Pokémon of that number, if it's still in play.
    pub(super) fn numbered(&self, number: u32) -> Option<&Life> {
        self.lives.iter().find(|life| life.number == number)
    }

    /// The Pokémon in play after the first `len` actions of the history.
    pub(super) fn after(state: &State, len: usize) -> Lives {
        let mut lives = Lives::default();
        lives.follow(
            &state.history[..len.min(state.history.len())],
            state.turn,
            &mut Vec::new(),
        );
        lives
    }

    /// Follows these actions, adding the Ability uses of turn `turn`: the player, and the
    /// Pokémon's top card then (`ability_uses_this_turn`).
    pub(super) fn follow(&mut self, steps: &[Step], turn: u32, uses: &mut Vec<(Player, Id)>) {
        for step in steps {
            if let ActionKind::UseAbility { player, pokemon } = step.action.kind {
                let life = self.lives.iter_mut().find(|life| life.has(pokemon));
                if step.turn == turn {
                    uses.push((player, life.as_ref().and_then(|l| l.top()).unwrap_or(pokemon)));
                }
                if let Some(life) = life {
                    life.used = Some(step.turn);
                }
            }
            for change in &step.action.changes {
                let Some((zone, moved)) = moved_cards(&change.kind) else {
                    continue;
                };
                let tops: Vec<(u32, Option<Id>)> = self.lives.iter().map(|l| (l.number, l.top())).collect();
                for card in moved.ids() {
                    self.move_card(card, zone, step.turn);
                }
                for life in &mut self.lives {
                    let was = tops.iter().find(|(number, _)| *number == life.number);
                    if let Some(&(_, Some(top))) = was
                        && !life.has(top)
                    {
                        life.devolved = Some(step.turn);
                    }
                }
            }
        }
    }

    fn move_card(&mut self, card: Id, zone: Option<Zone>, turn: u32) {
        // A card of a Pokémon moved around play moves the whole Pokémon.
        if matches!(zone, Some(Zone::Active | Zone::Bench)) {
            if self.of(card).is_none() {
                self.lives.push(Life {
                    number: self.next,
                    cards: vec![(card, None)],
                    entered: turn,
                    devolved: None,
                    used: None,
                });
                self.next += 1;
            }
            return;
        }
        let onto = match zone {
            Some(Zone::Stack { on }) => self.of(on).map(|life| life.number),
            _ => None,
        };
        for life in &mut self.lives {
            life.cards.retain(|&(id, _)| id != card);
            if Some(life.number) == onto {
                life.cards.push((card, Some(turn)));
                life.used = None;
            }
        }
        self.lives.retain(|life| !life.cards.is_empty());
    }
}
