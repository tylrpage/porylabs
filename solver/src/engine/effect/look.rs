//! `Effect::Look`: the player looks at the top cards of their deck and takes some of them.

use crate::engine::setup::{at, cards as cards_step};
use crate::engine::{Choice, ChoiceKind, EngineError, Input, Pause, Pick, Session, Step};
use crate::game::action::{ChangeKind, DeckPos, Zone};
use crate::game::record::Viewer;
use crate::game::{Id, Player};

use super::shared::answer::cards_of;
use super::shared::attaching::{AttachOnto, AttachTo};
use super::shared::filter::passes;
use super::shared::moving_cards::room;
use super::shared::running::{in_attack, user};
use super::{Effect, Handler, NextStep, another};

/// Where a `Look` puts the cards it takes.
#[derive(Clone, Debug, PartialEq)]
pub enum LookTo {
    Zone(Zone),
    /// Attached to these Pokémon.
    Pokemon(AttachTo),
}

impl From<Zone> for LookTo {
    fn from(zone: Zone) -> LookTo {
        LookTo::Zone(zone)
    }
}

/// What becomes of the cards a `Look` saw and didn't take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rest {
    /// "Shuffle the other cards back into your deck": the whole deck is shuffled.
    ShuffledIn,
    /// "Shuffle the other cards and put them on the bottom of your deck", or "Put the other card on
    /// the bottom": one group in no known order, so a lone card is in a known place.
    OnTheBottom,
    /// "Discard the other cards."
    Discarded,
}

/// The engine's side of `Effect::Look`.
pub(super) struct Look;

impl Handler for Look {
    fn does_nothing(
        &self,
        s: &Session,
        player: Player,
        card: Id,
        _before: &[Effect],
        effect: &Effect,
    ) -> bool {
        let Effect::Look { to, .. } = effect else {
            another(effect)
        };
        s.state.players[player as usize].deck.size() == 0
            || match to {
                LookTo::Zone(to) => room(s, player, *to) == 0,
                LookTo::Pokemon(to) => to.list(s, player, card).is_empty(),
            }
    }

    fn run(&self, s: &mut Session, player: Player, effect: &Effect) -> Result<Option<Pause>, EngineError> {
        let &Effect::Look { count, ref to, .. } = effect else {
            another(effect)
        };
        if !matches!(to, LookTo::Zone(Zone::Hand) | LookTo::Pokemon(_)) {
            return Err(EngineError::Unsupported(
                "a look at the top of the deck for cards that go anywhere but the hand or the player's Pokémon",
            ));
        }
        let count = count.min(s.state.players[player as usize].deck.size());
        if count > 0 {
            s.queue.push_front(Step::next(LookFound {
                player,
                effect: effect.clone(),
                count,
            }));
            s.queue.push_front(cards_step(player, count, Zone::Pending));
        }
        Ok(None)
    }
}

/// A look at the top of the deck, once its `count` cards are among the player's pending ones: the
/// choice of which to take (`effect` is the `Look`), and where the others go.
#[derive(Debug)]
struct LookFound {
    player: Player,
    effect: Effect,
    count: u32,
}

impl NextStep for LookFound {
    fn effect(&self) -> Option<&Effect> {
        Some(&self.effect)
    }

    fn names(&self, _id: Id) -> bool {
        false
    }

    fn looks_at(&self) -> Option<(Player, u32)> {
        Some((self.player, self.count))
    }

    fn exec(&self, s: &mut Session) -> Result<Option<Pause>, EngineError> {
        let &LookFound {
            player,
            ref effect,
            count,
        } = self;
        let &Effect::Look {
            ref filter,
            take,
            ref to,
            rest,
            ..
        } = effect
        else {
            another(effect)
        };
        let found: Vec<Id> = s.listed(|| {
            let seen = looked_at(s, player, count);
            seen.iter().copied().filter(|&id| passes(s, id, filter)).collect()
        });
        let room = match to {
            LookTo::Zone(to) => room(s, player, *to),
            LookTo::Pokemon(to) => to.room(s.listed(|| to.list(s, player, user(s))).len()),
        };
        let max = take.max.min(found.len() as u32).min(room);
        if max == 0 {
            put_rest(s, player, count, rest)?;
            return Ok(None);
        }
        let choice = Choice {
            player,
            kind: ChoiceKind::Search,
            options: found.into_iter().map(Pick::Card).collect(),
            // Only the player sees them, so of a kind they may find none; that there are cards at all
            // both players know.
            min: match filter.is_any() {
                true => take.least(in_attack(s)).min(max),
                false => 0,
            },
            max,
            only: Vec::new(),
            alike: Vec::new(),
        };
        Ok(Some(Pause::Choice(choice)))
    }

    fn resume(&self, s: &mut Session, input: Input) -> Result<(), EngineError> {
        let &LookFound {
            player,
            ref effect,
            count,
        } = self;
        let &Effect::Look {
            ref to, reveal, rest, ..
        } = effect
        else {
            another(effect)
        };
        let taken = cards_of(input);
        if !taken.is_empty() {
            if reveal {
                let known = |&id: &Id| Some((id, s.state.print_of(id)?.to_string()));
                let cards = taken.iter().filter_map(known).collect();
                s.change(ChangeKind::Reveal {
                    cards,
                    to: Viewer::All,
                })?;
            }
            match to {
                LookTo::Zone(to) => s.change(ChangeKind::Move {
                    cards: taken.clone(),
                    to: at(*to),
                })?,
                // The others go once these are attached.
                LookTo::Pokemon(to) => {
                    s.queue.push_front(Step::next(LookRest {
                        player,
                        count: count - taken.len() as u32,
                        rest,
                    }));
                    s.queue.push_front(Step::next(AttachOnto {
                        player,
                        cards: taken,
                        effect: effect.clone(),
                        to: to.clone(),
                        given: Vec::new(),
                    }));
                    return Ok(());
                }
            }
        }
        put_rest(s, player, count - taken.len() as u32, rest)
    }
}

/// Then, when the cards taken are attached, once they are: the others (the last `count` of the
/// player's pending cards) go where the text says.
#[derive(Debug)]
struct LookRest {
    player: Player,
    count: u32,
    rest: Rest,
}

impl NextStep for LookRest {
    fn names(&self, _id: Id) -> bool {
        false
    }

    fn exec(&self, s: &mut Session) -> Result<Option<Pause>, EngineError> {
        put_rest(s, self.player, self.count, self.rest).map(|()| None)
    }
}

/// The `count` cards a look put among the player's pending cards, in the order they came.
pub(in crate::engine) fn looked_at<'a>(s: &'a Session, player: Player, count: u32) -> &'a [Id] {
    let pending = &s.state.players[player as usize].pending;
    &pending[pending.len() - count as usize..]
}

/// The `count` cards a look saw and didn't take go where its text says.
fn put_rest(s: &mut Session, player: Player, count: u32, rest: Rest) -> Result<(), EngineError> {
    let cards = looked_at(s, player, count).to_vec();
    if !cards.is_empty() {
        s.change(match rest {
            Rest::ShuffledIn => ChangeKind::ToDeck {
                cards,
                pos: DeckPos::Pool,
            },
            Rest::OnTheBottom => ChangeKind::ToDeck {
                cards,
                pos: DeckPos::BottomGroup,
            },
            Rest::Discarded => ChangeKind::Move {
                cards,
                to: at(Zone::Discard),
            },
        })?;
    }
    match rest {
        Rest::ShuffledIn => s.change(ChangeKind::Shuffle { player }),
        Rest::OnTheBottom | Rest::Discarded => Ok(()),
    }
}
