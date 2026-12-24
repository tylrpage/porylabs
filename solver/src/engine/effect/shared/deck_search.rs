//! Looking through the deck: which cards are in it, then the effect's own choice among them
//! (`Handler::choose_found`, `Handler::take_found`).

use crate::engine::{
    Chance, ChanceKind, EngineError, Input, Outcome, Pause, Pick, Session, Step, UnknownDeck,
};
use crate::game::action::{ChangeKind, NewCard};
use crate::game::fold::with_known_cards;
use crate::game::queries::{has_seen_deck, unseen};
use crate::game::record::Contents;
use crate::game::{Id, Player};

use super::super::{Effect, NextStep, handler};
use super::answer::picks_of;

/// A deck search (`effect`'s), until the deck's pool is settled.
#[derive(Debug)]
pub(in crate::engine) struct SearchDeck {
    player: Player,
    effect: Effect,
    /// The Pokémon (by bottom card) the player didn't choose, when they did before an `Attach`'s
    /// search: they get none of its cards.
    left_out: Vec<Id>,
}

impl SearchDeck {
    pub(in crate::engine) fn step(player: Player, effect: &Effect, left_out: Vec<Id>) -> Step {
        let effect = effect.clone();
        Step::next(SearchDeck {
            player,
            effect,
            left_out,
        })
    }
}

impl NextStep for SearchDeck {
    fn effect(&self) -> Option<&Effect> {
        Some(&self.effect)
    }

    fn names(&self, id: Id) -> bool {
        self.left_out.contains(&id)
    }

    /// Up to its choice: the cards it may find, or the chance of which of the player's unseen
    /// cards are prizes when the session doesn't know.
    fn exec(&self, s: &mut Session) -> Result<Option<Pause>, EngineError> {
        let player = self.player;
        let deck = &s.state.players[player as usize].deck;
        if let Some(pool) = deck.contents.clone() {
            return self.look(s, Some(pool.clone()), pool);
        }
        let count = deck.count;
        let Some(unseen) = unseen_cards(s, player) else {
            return Err(EngineError::Unsupported(
                "a search of a deck the session doesn't know",
            ));
        };
        let outside = unseen.iter().map(|(_, n)| n).sum::<u32>() - count;
        if outside == 0 {
            return self.look(s, Some(unseen.clone()), unseen);
        }
        // Only known top and bottom cards left: every unseen card is outside the deck.
        if count == 0 {
            return self.look(s, Some(Vec::new()), Vec::new());
        }
        // The player has seen their deck, but the record doesn't hold it (a Live log
        // that didn't list a search): assume the unknown cards outside it aren't the
        // ones searched for (owner, 2026-11-29). Before the first search the chance stays: the solver needs it.
        if has_seen_deck(&s.state, player, s.state.turn) {
            return self.look(s, None, unseen);
        }
        // Cards seen going back into the deck can't be prizes: the prizes' weights
        // say how likely each split is. (Not seen yet also holds the prizes a Live
        // import fills in, which the record knows and `unseen` leaves out; the solver
        // deals them face down, `game::as_they_knew_it`.)
        let weights = match s.own_deck_now(player)? {
            Some((_, weights)) if !weights.0.is_empty() => Some(weights),
            _ => None,
        };
        let chance = Chance {
            kind: ChanceKind::Prizes {
                player,
                count: outside,
            },
            pool: unseen,
            unknown: weights.map(|weights| UnknownDeck {
                prizes: outside,
                weights,
            }),
        };
        Ok(Some(Pause::Chance(chance)))
    }

    /// Its Prizes chance: the deck is the unseen cards less those outside it.
    fn resume(&self, s: &mut Session, input: Input) -> Result<(), EngineError> {
        let Input::Outcome(Outcome::Cards(outside)) = input else {
            unreachable!("a search got {input:?}")
        };
        let mut deck = unseen_cards(s, self.player).expect("a Prizes chance has unseen cards");
        for print in &outside {
            let entry = deck
                .iter_mut()
                .find(|(p, n)| p == print && *n > 0)
                .expect("checked");
            entry.1 -= 1;
        }
        deck.retain(|(_, n)| *n > 0);
        self.look(s, Some(deck.clone()), deck).map(|_| ())
    }
}

impl SearchDeck {
    /// The player looks at their deck (`contents` when the session knows them), and the search
    /// finds among `pool`. Both are the pool without the deck's known top and bottom cards: they
    /// rejoin it as the player looks (the search ends with a shuffle), so both gain them here.
    fn look(
        &self,
        s: &mut Session,
        contents: Option<Contents>,
        pool: Contents,
    ) -> Result<Option<Pause>, EngineError> {
        let player = self.player;
        let contents = contents.and_then(|c| with_known_cards(&s.state, player, c));
        let pool = with_known_cards(&s.state, player, pool.clone()).unwrap_or(pool);
        s.change(ChangeKind::LookAtDeck { player, contents })?;
        s.queue.push_front(Step::next(SearchFound {
            player,
            effect: self.effect.clone(),
            pool,
            left_out: self.left_out.clone(),
        }));
        Ok(None)
    }
}

/// Then: the choice among what it found in `pool`.
#[derive(Debug)]
struct SearchFound {
    player: Player,
    effect: Effect,
    pool: Contents,
    left_out: Vec<Id>,
}

impl NextStep for SearchFound {
    fn effect(&self) -> Option<&Effect> {
        Some(&self.effect)
    }

    fn names(&self, id: Id) -> bool {
        self.left_out.contains(&id)
    }

    fn exec(&self, s: &mut Session) -> Result<Option<Pause>, EngineError> {
        let SearchFound {
            player,
            effect,
            pool,
            left_out,
        } = self;
        handler(effect).choose_found(s, *player, effect, pool, left_out)
    }

    fn resume(&self, s: &mut Session, input: Input) -> Result<(), EngineError> {
        let SearchFound {
            player,
            effect,
            left_out,
            ..
        } = self;
        handler(effect).take_found(s, *player, effect, left_out, picks_of(input))
    }
}

/// Cards picked by print from the deck, as they come out of it.
pub(in crate::engine) fn new_cards(s: &mut Session, picks: Vec<Pick>) -> Vec<NewCard> {
    picks
        .into_iter()
        .map(|p| match p {
            Pick::Print(print) => NewCard {
                id: s.new_id(),
                card: Some(print),
            },
            p => unreachable!("{p:?} isn't a card in the deck"),
        })
        .collect()
}

/// The player's unseen cards (`queries::unseen`), when the session knows their deck at the
/// start.
pub(in crate::engine) fn unseen_cards(s: &Session, player: Player) -> Option<Contents> {
    let deck = s.record.start.players[player as usize].deck.contents.as_ref()?;
    Some(unseen(&s.state, deck, player))
}
