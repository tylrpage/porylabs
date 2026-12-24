//! What the player may still use this turn (`docs/solver.md`, "Inert cards" and "Dominance
//! pruning"): which cards can't be played at all this turn, whether a copy of a card may still
//! be used, and whether anything that may still be used can shuffle the hand into the deck.
//! Read by inert cards' live filters and `settled` (`inert.rs`) and by dominance pruning
//! (`reach.rs`). Everything here only ends during a turn, so a position that has it keeps it.
//!
//! **Blocked for the turn.** A script one of whose conditions reads only facts fixed for the
//! turn (`Condition::is_fixed_for_the_turn`, the registry's Fixed for the turn column) and
//! doesn't hold can't be used for the rest of the turn: the engine refuses it
//! (`ConditionNotMet`) at every position of the turn. A card all of whose scripts the player
//! could use are blocked is a blank card of its kind for the turn.
//!
//! **May still be used.** A copy of a card may still be used while one may still reach the hand
//! (`Usable::may_reach_hand`), for an Item, an Energy's attach trigger, or a Supporter while
//! the turn's Supporter isn't played; a Pokémon's Ability also from play: an activated one
//! while that Pokémon hasn't used it this turn, one triggered by being benched from the hand
//! when the decklist can put a Pokémon back into the deck. Attacks never: the search doesn't
//! attack before the goal is checked.

use crate::card_data::Cards;
use crate::cards::{self, CardEffect, Script};
use crate::engine::{Filter, Session};
use crate::game::queries::{abilities_used_this_turn, supporter_played_this_turn};
use crate::game::record::Contents;
use crate::game::{Id, Player, Print, State};

use super::facts;
use super::inert::playing_a_supporter;
use super::reach::{scripts_of, shuffles_hand, shuffles_hand_effect};

/// How the player would use a card's script.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Use {
    Item,
    Supporter,
    /// A Special Energy's attach trigger (attached from the hand).
    Attach,
    /// A Pokémon's Ability: triggered (by benching it from the hand), or activated, and
    /// whether once per turn.
    Ability {
        triggered: bool,
        once_per_turn: bool,
    },
    Attack,
}

/// A card file's scripts with how the player would use each.
pub(super) fn uses(effect: &'static CardEffect) -> Vec<(&'static Script, Use)> {
    match effect {
        CardEffect::Item(script) => vec![(script, Use::Item)],
        CardEffect::Supporter(script) => vec![(script, Use::Supporter)],
        CardEffect::Energy(e) => e.on_attach.iter().map(|t| (&t.script, Use::Attach)).collect(),
        CardEffect::Tool | CardEffect::Stadium => Vec::new(),
        CardEffect::Pokemon(p) => p
            .ability
            .iter()
            .map(|a| {
                let by = Use::Ability {
                    triggered: a.trigger.is_some(),
                    once_per_turn: a.once_per_turn,
                };
                (facts::ability_script(a), by)
            })
            .chain(p.attacks.iter().map(|(_, script)| (script, Use::Attack)))
            .collect(),
    }
}

/// Whether the script has a condition that reads only facts fixed for the turn: it may be
/// blocked for a whole turn.
pub(super) fn blockable(script: &Script) -> bool {
    script.conditions.iter().any(|c| c.is_fixed_for_the_turn())
}

/// Whether the player can't use the script for the rest of the turn: a condition fixed for
/// the turn doesn't hold.
pub(super) fn blocked_for_the_turn(script: &Script, state: &State, cards: &Cards, player: Player) -> bool {
    script
        .conditions
        .iter()
        .any(|c| c.fixed_for_the_turn(state, cards, player) == Some(false))
}

/// Whether the player can use none of the card file's scripts this turn (attacks aside): it
/// has one, and each is blocked for the turn. The card is then a blank one of its kind.
pub(super) fn card_blocked_for_the_turn(
    effect: &'static CardEffect,
    state: &State,
    cards: &Cards,
    player: Player,
) -> bool {
    let mut scripts = uses(effect)
        .into_iter()
        .filter(|(_, by)| *by != Use::Attack)
        .peekable();
    scripts.peek().is_some() && scripts.all(|(script, _)| blocked_for_the_turn(script, state, cards, player))
}

/// What decides whether a copy of a decklist's card may still be used.
#[derive(Clone)]
pub(super) struct Usable {
    /// The decklist's prints and copies.
    list: Contents,
    /// The prints an effect in the decklist can take back from the discard pile (one of its
    /// filters passes the card).
    recoverable: Vec<Print>,
    /// An effect in the decklist takes a Pokémon in play out of play.
    returns_pokemon: bool,
}

impl Usable {
    pub(super) fn of(cards: &Cards, list: &Contents) -> Usable {
        let mut from_discard: Vec<&Filter> = Vec::new();
        let mut returns_pokemon = false;
        for (print, _) in list {
            let Some(def) = cards.of_print(print).and_then(|card| cards::of(&card.id)) else {
                continue;
            };
            for script in scripts_of(&def.effect) {
                for f in facts::of_script(script) {
                    from_discard.extend(f.from_discard);
                    returns_pokemon |= f.takes_from_play;
                }
            }
        }
        let recoverable = list
            .iter()
            .filter(|(print, _)| {
                cards
                    .of_print(print)
                    .is_some_and(|card| from_discard.iter().any(|f| f.passes(card)))
            })
            .map(|(print, _)| print.clone())
            .collect();
        Usable {
            list: list.clone(),
            recoverable,
            returns_pokemon,
        }
    }

    /// Whether a copy of the print may still reach the player's hand this turn: one isn't in
    /// play, the Lost Zone, a prize they know, or the discard pile (unless an effect in the
    /// decklist can take it back from there).
    pub(super) fn may_reach_hand(&self, state: &State, player: Player, print: &str) -> bool {
        let me = &state.players[player as usize];
        let copies = self.list.iter().find(|(p, _)| p == print).map_or(0, |(_, n)| *n) as usize;
        let count = |ids: &[Id]| {
            ids.iter()
                .filter(|&&id| state.print_of(id) == Some(print))
                .count()
        };
        let mut gone = count(&me.lost_zone) + count(&me.prizes);
        if !self.recoverable.iter().any(|p| p == print) {
            gone += count(&me.discard);
        }
        for pk in me.active.iter().chain(&me.bench) {
            gone += count(&pk.stack) + count(&pk.attached);
        }
        copies > gone
    }

    /// Whether the player may still use a copy of the print this turn by `by` ("May still be
    /// used"), not counting a copy being played. `supporter_spent`: the turn's Supporter is
    /// played or being played; `used`: this turn's Ability uses, read once.
    pub(super) fn may_use(
        &self,
        state: &State,
        player: Player,
        print: &str,
        by: Use,
        supporter_spent: bool,
        used: &mut Option<Vec<Id>>,
    ) -> bool {
        match by {
            Use::Attack => false,
            Use::Supporter if supporter_spent => false,
            Use::Item | Use::Supporter | Use::Attach => self.may_reach_hand(state, player, print),
            Use::Ability {
                triggered,
                once_per_turn,
            } => {
                if self.may_reach_hand(state, player, print) {
                    return true;
                }
                let me = &state.players[player as usize];
                let mut in_play = me
                    .active
                    .iter()
                    .chain(&me.bench)
                    .filter(|pk| pk.stack.last().and_then(|&id| state.print_of(id)) == Some(print));
                if triggered {
                    return self.returns_pokemon && in_play.next().is_some();
                }
                let used = used.get_or_insert_with(|| abilities_used_this_turn(state));
                in_play.any(|pk| !once_per_turn || !used.contains(&pk.stack[0]))
            }
        }
    }
}

/// The decklist's cards that can shuffle the player's hand into the deck
/// (`shuffles_hand_effect`: or read the hand's size), each with how it's used.
pub(super) struct Shufflers {
    usable: Usable,
    cards: Vec<Shuffler>,
}

struct Shuffler {
    print: Print,
    by: Use,
    script: &'static Script,
    /// A Pokémon whose Ability has a trigger other than being benched from the hand: it
    /// might fire on a card moving from the hand, so it always counts.
    always: bool,
}

impl Shufflers {
    pub(super) fn of(cards: &Cards, list: &Contents) -> Shufflers {
        let mut found = Vec::new();
        for (print, _) in list {
            let Some(def) = cards.of_print(print).and_then(|card| cards::of(&card.id)) else {
                continue;
            };
            let other_trigger = match &def.effect {
                CardEffect::Pokemon(p) => p
                    .ability
                    .as_ref()
                    .and_then(|a| a.trigger.as_ref())
                    .is_some_and(|t| !t.only_benched_from_hand()),
                _ => false,
            };
            for (script, by) in uses(&def.effect) {
                let ability = matches!(by, Use::Ability { .. });
                let always = ability && other_trigger;
                if by != Use::Attack && (always || shuffles_hand(script)) {
                    found.push(Shuffler {
                        print: print.clone(),
                        by,
                        script,
                        always,
                    });
                }
            }
        }
        Shufflers {
            usable: Usable::of(cards, list),
            cards: found,
        }
    }

    /// What decides whether a copy of the decklist's cards may still be used.
    pub(super) fn usable(&self) -> &Usable {
        &self.usable
    }

    /// Whether something the player may still use this turn can shuffle their hand into the
    /// deck: an effect being played with such a step still ahead, or a shuffler not blocked
    /// for the turn ("Blocked for the turn") a copy of which may still be used.
    pub(super) fn live(&self, s: &Session, cards: &Cards, player: Player) -> bool {
        if self.cards.is_empty() {
            return false;
        }
        let state = s.state();
        if s.effects_ahead().any(shuffles_hand_effect) {
            return true;
        }
        let supporter_spent =
            supporter_played_this_turn(state, cards, player) || playing_a_supporter(s, player);
        let mut used = None;
        self.cards.iter().any(|c| {
            c.always
                || (!blocked_for_the_turn(c.script, state, cards, player)
                    && self
                        .usable
                        .may_use(state, player, &c.print, c.by, supporter_spent, &mut used))
        })
    }
}
