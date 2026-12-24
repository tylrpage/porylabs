//! `Effect::Search`: the player looks through their deck or discard pile for cards.

use crate::engine::setup::at;
use crate::engine::{Choice, ChoiceKind, EngineError, Input, Pause, Pick, Session};
use crate::game::action::{ChangeKind, Seen, Zone};
use crate::game::record::Contents;
use crate::game::{Id, Player};

use super::shared::answer::cards_of;
use super::shared::deck_search::{SearchDeck, new_cards};
use super::shared::moving_cards::{discard_found, put_found, room};
use super::shared::running::in_attack;
use super::{Effect, Handler, another};

/// The engine's side of `Effect::Search`.
pub(super) struct Search;

impl Handler for Search {
    fn does_nothing(
        &self,
        s: &Session,
        player: Player,
        _card: Id,
        _before: &[Effect],
        effect: &Effect,
    ) -> bool {
        let &Effect::Search {
            from, ref filter, to, ..
        } = effect
        else {
            another(effect)
        };
        match from {
            Zone::Discard => discard_found(s, player, filter).is_empty() || room(s, player, to) == 0,
            _ => s.state.players[player as usize].deck.size() == 0 || room(s, player, to) == 0,
        }
    }

    fn run(&self, s: &mut Session, player: Player, effect: &Effect) -> Result<Option<Pause>, EngineError> {
        match *effect {
            Effect::Search { from: Zone::Deck, .. } => {
                s.queue.push_front(SearchDeck::step(player, effect, Vec::new()));
                Ok(None)
            }
            Effect::Search {
                from: Zone::Discard,
                ref filter,
                count,
                to: to @ (Zone::Hand | Zone::Deck),
                ..
            } => {
                // The discard pile is public: its cards have ids, so the options are cards.
                let found = s.listed(|| discard_found(s, player, filter));
                let max = count.max.min(found.len() as u32).min(room(s, player, to));
                let min = count.least(in_attack(s)).min(max);
                if max == 0 {
                    return Ok(None);
                }
                let choice = Choice {
                    player,
                    kind: ChoiceKind::Search,
                    options: found.into_iter().map(Pick::Card).collect(),
                    min,
                    max,
                    only: Vec::new(),
                    alike: Vec::new(),
                };
                Ok(Some(Pause::Choice(choice)))
            }
            _ => Err(EngineError::Unsupported(
                "a search of anything but the deck, or of the discard pile into anywhere but the hand or the deck",
            )),
        }
    }

    /// Of a search of the discard pile.
    fn resume(
        &self,
        s: &mut Session,
        _player: Player,
        effect: &Effect,
        input: Input,
    ) -> Result<(), EngineError> {
        let &Effect::Search { to, .. } = effect else {
            another(effect)
        };
        let cards = cards_of(input);
        // "Up to": none chosen.
        if cards.is_empty() {
            return Ok(());
        }
        put_found(s, cards, to)
    }

    fn choose_found(
        &self,
        s: &mut Session,
        player: Player,
        effect: &Effect,
        pool: &Contents,
        _left_out: &[Id],
    ) -> Result<Option<Pause>, EngineError> {
        let &Effect::Search {
            ref filter,
            count,
            to,
            ..
        } = effect
        else {
            another(effect)
        };
        let found: Vec<Pick> = pool
            .iter()
            .filter(|(print, _)| s.cards.of_print(print).is_some_and(|c| filter.passes(c)))
            .flat_map(|(print, n)| std::iter::repeat_n(Pick::Print(print.clone()), *n as usize))
            .collect();
        // The pool can hold the unknown cards outside the deck too (owner, 2026-11-29):
        // a part finds at most the cards left in the deck, none once it is empty.
        let left = s.state.players[player as usize].deck.count;
        let max = count
            .max
            .min(found.len() as u32)
            .min(room(s, player, to))
            .min(left);
        if max == 0 {
            return Ok(None);
        }
        let choice = Choice {
            player,
            kind: ChoiceKind::Search,
            // The deck is hidden: an "up to" search may find none.
            min: if count.up_to {
                0
            } else {
                count.least(false).min(max)
            },
            max,
            options: found,
            only: Vec::new(),
            alike: Vec::new(),
        };
        Ok(Some(Pause::Choice(choice)))
    }

    fn take_found(
        &self,
        s: &mut Session,
        player: Player,
        effect: &Effect,
        _left_out: &[Id],
        picks: Vec<Pick>,
    ) -> Result<(), EngineError> {
        let &Effect::Search { to, reveal, .. } = effect else {
            another(effect)
        };
        if picks.is_empty() {
            return Ok(());
        }
        let cards = new_cards(s, picks);
        s.change(ChangeKind::FromDeck {
            player,
            cards,
            to: at(to),
            seen: reveal.then_some(Seen::All),
        })
    }
}
