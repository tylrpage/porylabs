//! Inert cards (M6 19, `docs/solver.md`, "Search"): for a goal that reads only the hand, in
//! the horizon's turn, once nothing the player may still use can shuffle their hand into the
//! deck, the cards that can't change the goal except as "some card" are one class (per what
//! searches can tell apart), as alike cards are (`key.rs`).
//!
//! **Which cards.** A card of the player's the goal doesn't name, and that is
//! - an Energy card with no attach trigger (Enriching Energy's draw),
//! - an Item or Pokémon Tool with no card file,
//! - a Supporter, once the player's Supporter for the turn is played (or is being played),
//! - a Pokémon with no Ability in a card file, unless an effect in the decklist puts a
//!   Pokémon into play or evolves one from the hand (Rare Candy), or reads its name in play
//!   (Lunar Cycle's "if you have Solrock in play").
//!
//! Never a Pokémon with an Ability (activated, or triggered like Meowth ex's), or a card the
//! goal names; a Stadium or an Item with a card file only as below ("Harmless Items and
//! Stadiums"). Inert cards are split by what the decklist's searches and discards can tell
//! apart: each card's class holds which of the decklist's search and discard filters
//! (`Filter`) it passes, so a Pokémon and an Energy stay apart while a Night Stretcher or an
//! Ultra Ball could take one and not the other, and a Basic Fighting Energy apart from other
//! Energy while Lunar Cycle could discard it.
//!
//! **Why it's exact.** In this state, every command that uses an inert card from the hand
//! (attaching it, benching or evolving with it, playing it as a blank Item or Tool) only moves
//! that card out of the hand, with no effect of its own: by the dominance argument
//! (`reach.rs`, "Dominance pruning"), some best line never plays one, so a position is worth
//! what it's worth with those commands left out. Without them, an inert card in the hand, the
//! deck, the discard pile or the prizes is only ever moved by other cards' effects, and the
//! engine reads it there only through:
//! - draws, and discards from the hand of any card (counts only),
//! - discards of one kind of card ("a Basic Fighting Energy card"), which read it only
//!   through their `Filter`, the same for every card of a class,
//! - searches, which read it only through their `Filter` (kinds and Pokémon properties, never
//!   a name), the same for every card of a class,
//! - nothing else: Rare Candy (which reads names and stages) and searches into play keep
//!   Pokémon out, and the goal reads only the hand, where it doesn't name them.
//!
//! So two positions that differ only by which inert cards of a class are where are worth the
//! same: the same commands up to those cards, the same chances once counted by class, the
//! same goal checks. The state only stays in it for the rest of the turn (a Supporter played
//! stays played), so a position's key says whether it holds. A command that puts an inert card
//! into play (`Keys::command`) still names its print: where it goes, the class doesn't hold.
//!
//! **Live filters** (M6 23, `SpeedUps::out_classes`): only the filters a card the player may
//! still use this turn carries split classes. A filter no such card carries is never read
//! again this turn, so it tells nothing apart. A card may still be used while a copy is
//! being played (its effect may still run), or, for an Item, a Supporter while the turn's
//! Supporter isn't played, and a Pokémon's Ability, while a copy may still reach the hand
//! (in the hand, the deck or the prizes, or the discard pile when a decklist effect can take
//! it back from there); an activated Ability also from play while that Pokémon hasn't used it
//! this turn, and a triggered one from play when the decklist can put a Pokémon back into the
//! deck (`usable.rs`, "May still be used"). Attacks never: the search doesn't attack before
//! the goal is checked. All of these only end during the turn, so the classes only merge
//! further.
//!
//! **Live shufflers** (#138, `usable::Shufflers`): "nothing the player may still use can
//! shuffle their hand into the deck" is judged the same way, card by card: a card whose
//! effect shuffles the hand in (or reads its size) counts only while a copy may still be used,
//! or while one being played has such a step ahead. So an Item counts per copy left, and a
//! Supporter only until the turn's Supporter is played.
//!
//! **Blocked for the turn** (#138): a card whose every script the player could use is blocked
//! for the turn (`usable.rs`: a condition fixed for the turn that doesn't hold) can't be
//! played at any position of the turn: it is no shuffler, and an inert card of its kind as if
//! it had no card file (`InertAs::Blocked`). Positions of one turn agree on it (the key holds
//! the facts it reads), so the class is exact for the same reason as a blank card's.
//!
//! **Harmless Items and Stadiums** (M6 23, with live filters; by effect since M6 33): an Item
//! whose effects are all harmless (`harmless_effect`: none can move a card between zones, so
//! switching an Active, a Special Condition, more damage this turn, a deck shuffle alone),
//! while nothing in the decklist takes cards back from the discard pile, and, with nothing
//! taking cards back either, a Stadium (a Stadium's card file holds only modifiers, M6b 02,
//! which change costs: read by attacks, and by retreating, whose discards nothing takes back
//! here; a Stadium effect of another kind must say what it can touch here). Leave such a play out of a line, and any
//! Retreat after it: Retreat only changes the Active and discards Energy, and nothing takes it
//! back. Every other later command stays legal (benching, Abilities and searches don't read
//! which Pokémon is Active or what damage is to come; a Stadium played this turn only stops
//! another), and what the play changed is read only by attacks, which the search doesn't make
//! before the goal is checked, or, for a deck shuffle, by draws, where leaving it out keeps
//! whatever the player knew of the deck's order (knowing more never lowers a value). So the
//! dominance argument above holds for them too.

use crate::card_data::{Card, Cards, Kind};
use crate::cards::{self, CardEffect, Script};
use crate::engine::{Effect, Filter, Session};
use crate::game::queries::supporter_played_this_turn;
use crate::game::record::Contents;
use crate::game::{Player, Print, State};

use super::facts::EffectFacts;
use super::pieces::Needs;
use super::reach::names_read_in_play;
use super::usable::{Shufflers, Use, blockable, blocked_for_the_turn, uses};

/// More distinct search filters than this in a decklist: no inert cards.
const MAX_FILTERS: usize = 16;

/// What can make the player's cards inert, from their decklist.
pub(super) struct Inert {
    shufflers: Shufflers,
    /// Every search and discard filter in the decklist's card files.
    filters: Vec<Filter>,
    /// With live filters (`SpeedUps::out_classes`): for each filter, the cards that carry
    /// it; without, none.
    carriers: Option<Vec<Vec<Carrier>>>,
    /// The decklist's prints that can be blocked for a turn (`InertAs::Blocked`), at most
    /// 32: a bit each in `blocked`.
    blockable: Vec<(Print, Vec<&'static Script>)>,
    /// An effect in the decklist takes cards back from the discard pile.
    recovers: bool,
    /// `names_read_in_play` of the decklist.
    read_in_play: Vec<String>,
    /// Whether a Pokémon can be inert: no effect in the decklist puts one into play or
    /// evolves one from the hand.
    pokemon: bool,
}

/// A card carrying a filter, and how the player would use it.
#[derive(Clone, Debug)]
struct Carrier {
    print: Print,
    by: Use,
}

/// What a print can be inert as.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum InertAs {
    Never,
    /// Inert, with this signature (the filters it passes).
    Always(u32),
    /// A Supporter: inert once the turn's Supporter is played.
    OnceSupporterPlayed(u32),
    /// A card whose every script the player could use may be blocked for the turn (`usable.rs`,
    /// "Blocked for the turn"), and inert as a card of its kind with no card file: inert while
    /// bit `bit` of `Inert::blocked` is set, or for a Supporter also once the turn's Supporter
    /// is played.
    Blocked {
        signature: u32,
        bit: u32,
        supporter: bool,
    },
}

impl Inert {
    /// For this goal and decklist; `None` when no card can be inert (the goal reads more than
    /// the hand, or the decklist isn't known).
    /// With `live_filters`, only filters a usable card carries split classes ("Live filters").
    pub(super) fn new(
        cards: &Cards,
        needs: &Needs,
        decklist: Option<&Contents>,
        live_filters: bool,
    ) -> Option<Inert> {
        if !needs.only_the_hand() {
            return None;
        }
        let list = decklist?;
        let mut filters: Vec<Filter> = Vec::new();
        let mut carriers: Vec<Vec<Carrier>> = Vec::new();
        let mut pokemon = true;
        let mut recovers = false;
        let mut blockable_prints: Vec<(Print, Vec<&'static Script>)> = Vec::new();
        for (print, _) in list {
            let Some(card) = cards.of_print(print) else {
                continue;
            };
            let Some(def) = cards::of(&card.id) else {
                continue;
            };
            let usable: Vec<&'static Script> = uses(&def.effect)
                .into_iter()
                .filter(|(_, by)| *by != Use::Attack)
                .map(|(script, _)| script)
                .collect();
            if !usable.is_empty() && usable.iter().all(|script| blockable(script)) {
                blockable_prints.push((print.clone(), usable));
            }
            for (script, by) in uses(&def.effect) {
                for effect in script.costs.iter().chain(&script.steps) {
                    let mut read_here = Vec::new();
                    for f in effect.walk() {
                        // A kind no reader knows may tell any card apart: none is inert.
                        if !f.known {
                            return None;
                        }
                        read(&f, &mut filters, &mut read_here, &mut pokemon);
                        recovers |= f.from_discard.is_some();
                    }
                    carriers.resize_with(filters.len(), Vec::new);
                    for i in read_here {
                        if !carriers[i].iter().any(|c| c.print == *print && c.by == by) {
                            carriers[i].push(Carrier {
                                print: print.clone(),
                                by,
                            });
                        }
                    }
                }
            }
        }
        if filters.len() > MAX_FILTERS {
            return None;
        }
        blockable_prints.truncate(32);
        Some(Inert {
            shufflers: Shufflers::of(cards, list),
            filters,
            carriers: live_filters.then_some(carriers),
            blockable: blockable_prints,
            recovers,
            pokemon,
            read_in_play: names_read_in_play(cards, list),
        })
    }

    /// The filters that still split classes, as a mask over the signatures' bits: every one
    /// without live filters, else those a card the player may still use carries.
    pub(super) fn live(&self, s: &Session, cards: &Cards, player: Player) -> u32 {
        let Some(carriers) = &self.carriers else {
            return u32::MAX;
        };
        let state = s.state();
        let supporter_spent =
            supporter_played_this_turn(state, cards, player) || playing_a_supporter(s, player);
        let usable = self.shufflers.usable();
        let mut used = None;
        let mut mask = 0u32;
        for (i, of) in carriers.iter().enumerate() {
            let live = of.iter().any(|c| {
                s.card_being_played(player)
                    .is_some_and(|id| state.print_of(id) == Some(c.print.as_str()))
                    || usable.may_use(state, player, &c.print, c.by, supporter_spent, &mut used)
            });
            if live {
                mask |= 1 << i;
            }
        }
        mask
    }

    /// The blockable prints (`InertAs::Blocked`) blocked for the turn now, a bit each.
    pub(super) fn blocked(&self, state: &State, cards: &Cards, player: Player) -> u32 {
        self.blockable
            .iter()
            .enumerate()
            .filter(|(_, (_, scripts))| {
                scripts
                    .iter()
                    .all(|script| blocked_for_the_turn(script, state, cards, player))
            })
            .fold(0, |mask, (i, _)| mask | (1 << i))
    }

    /// Whether an Item's effects can't touch a goal in the hand ("Harmless Items"): every one
    /// is harmless, while nothing in the decklist takes cards back from the discard pile.
    fn harmless(&self, script: &crate::cards::Script) -> bool {
        !self.recovers && harmless_script(script)
    }

    /// Whether nothing the player may still use this turn can shuffle their hand into the
    /// deck (`Shufflers::live`).
    pub(super) fn settled(&self, s: &Session, cards: &Cards, player: Player) -> bool {
        !self.shufflers.live(s, cards, player)
    }

    /// What a card of the player's can be inert as, for the goal.
    pub(super) fn of(&self, needs: &Needs, print: &str, card: &Card) -> InertAs {
        if needs.names(print, card) {
            return InertAs::Never;
        }
        let signature = self
            .filters
            .iter()
            .enumerate()
            .filter(|(_, f)| f.passes(card))
            .fold(0u32, |sig, (i, _)| sig | (1 << i));
        // A card blocked for the turn is read as one of its kind with no card file.
        let blockable = self
            .blockable
            .iter()
            .position(|(p, _)| p == print)
            .map(|bit| bit as u32);
        let effect = match blockable {
            Some(_) => None,
            None => cards::of(&card.id).map(|def| &def.effect),
        };
        let inert = match card.kind {
            // Attaching one with an attach trigger runs its effect.
            Kind::Energy => blockable.is_some() || cards::attach_script(card).is_none(),
            // It has no effect and no play.
            Kind::Blank => true,
            Kind::Trainer if card.is_supporter() => {
                return match blockable {
                    Some(bit) => InertAs::Blocked {
                        signature,
                        bit,
                        supporter: true,
                    },
                    None => InertAs::OnceSupporterPlayed(signature),
                };
            }
            Kind::Trainer if card.is_stadium() => self.carriers.is_some() && !self.recovers,
            Kind::Trainer => {
                (card.trainer.as_deref() == Some("Item") || card.is_tool())
                    && match effect {
                        None => true,
                        Some(CardEffect::Item(script)) => self.carriers.is_some() && self.harmless(script),
                        Some(_) => false,
                    }
            }
            Kind::Pokemon => {
                self.pokemon
                    && !self.read_in_play.contains(&card.name)
                    && match effect {
                        None => true,
                        Some(CardEffect::Pokemon(p)) => p.ability.is_none(),
                        Some(_) => false,
                    }
            }
        };
        match (inert, blockable) {
            (false, _) => InertAs::Never,
            (true, None) => InertAs::Always(signature),
            (true, Some(bit)) => InertAs::Blocked {
                signature,
                bit,
                supporter: false,
            },
        }
    }
}

/// Whether every effect of the script is harmless (`harmless_effect`).
pub(super) fn harmless_script(script: &crate::cards::Script) -> bool {
    script.costs.iter().chain(&script.steps).all(harmless_effect)
}

/// Whether an effect is harmless for a goal in the hand (`EffectFacts::harmless`), and every
/// effect inside it.
pub(super) fn harmless_effect(e: &Effect) -> bool {
    e.walk().all(|f| f.harmless)
}

/// The player is playing a Supporter now.
pub(super) fn playing_a_supporter(s: &Session, player: Player) -> bool {
    let playing = s.card_being_played(player);
    playing.is_some_and(|id| s.card(id).is_some_and(Card::is_supporter))
}

/// The player's Supporter for the turn is played, or is being played. The line rules' only: it takes
/// every pending card for one being played, and no line of theirs goes through a look at the deck,
/// whose cards are pending too (`playing_a_supporter`).
pub(super) fn supporter_spent_or_playing(state: &State, cards: &Cards, player: Player) -> bool {
    supporter_played_this_turn(state, cards, player)
        || state.players[player as usize].pending.iter().any(|&id| {
            state
                .print_of(id)
                .and_then(|print| cards.of_print(print))
                .is_some_and(|card| card.is_supporter())
        })
}

/// Notes what an effect means for inert cards: its search, attach and discard filters (each
/// one's index in `read_here`), and whether it puts Pokémon into play or evolves one from the
/// hand.
fn read(f: &EffectFacts, filters: &mut Vec<Filter>, read_here: &mut Vec<usize>, pokemon: &mut bool) {
    let mut note = |filter: &Filter| {
        let i = match filters.iter().position(|g| g == filter) {
            Some(i) => i,
            None => {
                filters.push(filter.clone());
                filters.len() - 1
            }
        };
        read_here.push(i);
    };
    if f.changes_pokemon_in_play {
        *pokemon = false;
    }
    if let Some(search) = f.search {
        note(search.filter);
    }
    if let Some(filter) = f.attach {
        note(filter);
    }
    // A discard of any card: counts only.
    if let Some(discard) = f.discard
        && !discard.filter.is_any()
    {
        note(discard.filter);
    }
}
