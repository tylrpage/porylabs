//! `Effect::Search`: the player looks through their deck, discard pile or hand for cards.

use crate::engine::setup::at;
use crate::engine::{Choice, ChoiceKind, EngineError, Input, Pause, Pick, Session};
use crate::game::action::{ChangeKind, Seen, Zone};
use crate::game::record::Contents;
use crate::game::{Id, Player};

use super::shared::answer::cards_of;
use super::shared::deck_search::{SearchDeck, new_cards};
use super::shared::moving_cards::{discard_found, hand_found, put_found, room};
use super::shared::on_top::PutOnTop;
use super::shared::running::in_attack;
use super::{Effect, Handler, another};

/// The engine's side of `Effect::Search`.
pub(super) struct Search;

impl Handler for Search {
    fn does_nothing(
        &self,
        s: &Session,
        player: Player,
        card: Id,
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
            Zone::Hand => hand_found(s, player, card, filter).is_empty() || room(s, player, to) == 0,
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
                from: from @ (Zone::Discard | Zone::Hand),
                ref filter,
                count,
                to,
                ..
            } if matches!(
                (from, to),
                (Zone::Discard, Zone::Hand | Zone::Deck) | (Zone::Hand, Zone::DeckTop)
            ) =>
            {
                // The player sees these cards, and they have ids: the options are cards.
                let found = s.listed(|| match from {
                    Zone::Discard => discard_found(s, player, filter),
                    _ => hand_found(s, player, Id::MAX, filter),
                });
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
                "a search from or to a place it isn't built for",
            )),
        }
    }

    /// Of a search of the discard pile or the hand.
    fn resume(
        &self,
        s: &mut Session,
        player: Player,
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
        if to == Zone::DeckTop {
            s.queue.push_front(PutOnTop::step(player, cards));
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
            if to == Zone::DeckTop {
                s.change(ChangeKind::Shuffle { player })?;
            }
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
        // On top of the deck: the rest is shuffled first, whether or not a card was found.
        let on_top = to == Zone::DeckTop;
        if !picks.is_empty() {
            let cards = new_cards(s, picks);
            if on_top {
                let ids = cards.iter().map(|c| c.id).collect();
                s.queue.push_front(PutOnTop::step(player, ids));
            }
            s.change(ChangeKind::FromDeck {
                player,
                cards,
                to: at(if on_top { Zone::Pending } else { to }),
                seen: reveal.then_some(Seen::All),
            })?;
        }
        match on_top {
            true => s.change(ChangeKind::Shuffle { player }),
            false => Ok(()),
        }
    }
}
