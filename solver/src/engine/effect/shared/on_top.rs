//! Cards put on top of the deck in the order the player picks.

use crate::engine::{Choice, ChoiceKind, EngineError, Input, Pause, Pick, Session, Step};
use crate::game::action::{ChangeKind, DeckPos};
use crate::game::{Id, Player};

use super::super::NextStep;
use super::answer::one_card;

/// The player puts `cards` on top of the deck from wherever they are (their hand, or their pending
/// cards), in any order: a choice of which goes next, from the top down, until one is left. Then
/// they go there together (one `toDeck`), and their places are known to a player who knows the cards.
#[derive(Debug)]
pub(in crate::engine) struct PutOnTop {
    player: Player,
    /// Those not placed yet.
    cards: Vec<Id>,
    /// Those placed, top first.
    placed: Vec<Id>,
}

impl PutOnTop {
    pub(in crate::engine) fn step(player: Player, cards: Vec<Id>) -> Step {
        Step::next(PutOnTop {
            player,
            cards,
            placed: Vec::new(),
        })
    }
}

impl NextStep for PutOnTop {
    fn names(&self, id: Id) -> bool {
        self.cards.contains(&id) || self.placed.contains(&id)
    }

    fn exec(&self, s: &mut Session) -> Result<Option<Pause>, EngineError> {
        if self.cards.len() > 1 {
            return Ok(Some(Pause::Choice(Choice {
                player: self.player,
                kind: ChoiceKind::DeckOrder,
                options: self.cards.iter().copied().map(Pick::Card).collect(),
                min: 1,
                max: 1,
                only: Vec::new(),
                alike: Vec::new(),
            })));
        }
        let cards: Vec<Id> = self.placed.iter().chain(&self.cards).copied().collect();
        if !cards.is_empty() {
            s.change(ChangeKind::ToDeck {
                cards,
                pos: DeckPos::Top,
            })?;
        }
        Ok(None)
    }

    fn resume(&self, s: &mut Session, input: Input) -> Result<(), EngineError> {
        let next = one_card(input);
        let mut cards = self.cards.clone();
        cards.retain(|&id| id != next);
        let mut placed = self.placed.clone();
        placed.push(next);
        s.queue.push_front(Step::next(PutOnTop {
            player: self.player,
            cards,
            placed,
        }));
        Ok(())
    }
}
