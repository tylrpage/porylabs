//! Position keys for the search's speed-ups (`docs/solver.md`, "Search"): what a position of
//! the turn player's turn is, up to which instance is which. Cards of the same print in the
//! same place are interchangeable, so a key names cards by print, never by instance, and
//! lists unordered places (the hand, the discard pile, the prizes, the Bench) sorted.
//!
//! A key covers everything that can change what follows: the whole table (each deck's known
//! top and bottom, its pool's count and contents), the facts the rules read from the history
//! (what each player did this turn, when each Pokémon in play came into play, last
//! evolved and whether it devolved this turn, which used its Ability, the lockouts and the
//! lasting effects of attacks in force,
//! who has looked at their deck, whose Pokémon were Knocked Out in their opponent's last
//! turn), and, before the player's
//! first deck search, what they knew of their deck (draws and searches are chances from it).
//! The history before the node the search starts from is the same for every position of the
//! search, so its other facts are left out.
//!
//! **Alike cards** (M6 11, `Keys::classes`): some of the turn player's Trainers can't be told
//! apart for the rest of the turn, so they share one class wherever they are (hand, discard
//! pile, deck, prizes): Items with no card file (blank: playing one only moves it to the
//! discard pile), Supporters with no card file, and, once the player has played their
//! Supporter in the horizon's turn, every Supporter (none can be played any more). Never a card the
//! goal may name. Why that's exact: the engine reads a Trainer that isn't a Tool or Stadium
//! only through whether it can be played and what its script does, its kind (Item,
//! Supporter), and search filters, which read only kinds and Pokémon properties (`Filter`);
//! never its name (but for a text that asks which Supporter was played, `Keys::names_supporter`: then blank
//! Supporters are themselves until one is played, and the key says which was). So two positions that differ only by which cards of a class are where
//! play out alike: the same commands up to those cards, the same chances once copies are
//! counted by class (a draw takes each copy alike), and the same goal checks. The classes
//! only merge further during the turn (a Supporter played stays played).
//!
//! **Inert cards** (M6 19, `inert.rs`): for a goal that reads only the hand, once the hand
//! can't be shuffled into the deck any more this turn, more of the player's cards share a class
//! per search signature, wherever they are. Commands that put a card into play (benching,
//! evolving, attaching, playing a Tool or Stadium) still name its print.
//!
//! **In the setup** (M6 15, `Keys::in_the_setup`): before the first deck search alike cards
//! are off, since a card seen going into the deck is known to be there until a card of its
//! print leaves it, so drawing one alike card or another would change what the player knows
//! differently. A setup search where nothing can ever go into the deck has no such cards:
//! nothing is known in the deck at its node (no mulligan before it), mulligans are averaged
//! out (the search never takes one), and no card in the decklist shuffles cards into the
//! deck. Draws then take each unseen card alike, so alike cards are exact there for the same
//! reason as after a search.
//!
//! **Irrelevant cards** (M6 15, also from the setup): when moreover the goal reads only the
//! hand and no card in the decklist has a card file, every card of the player's that the
//! goal doesn't name is alike with the others of its kind: Basic Pokémon, or anything else.
//! Why that's exact: with no card file, playing a card only moves it out of the hand, nothing
//! puts a card into the hand but the draw for turn, which takes each unseen card alike, and
//! nothing damages or conditions a Pokémon (the opponent is passive from the start). So, from
//! any position, some best line keeps in hand every card it can (the dominance argument in
//! `reach.rs`, in every turn of a setup search), and the only card that must leave is the
//! setup's Active, a Basic Pokémon. The odds then depend only on how many cards of each goal
//! group and of these two kinds are in the hand and unseen.

use std::cell::RefCell;
use std::collections::HashMap;

use super::inert::{Inert, InertAs};
use crate::card_data::{Cards, Kind};
use crate::engine::{Command, Locked, Pick, Session};
use crate::game::action::ConditionKind;
use crate::game::knowledge::{OwnDeck, PrizeWeights, own_deck_with_weights};
use crate::game::queries::{
    abilities_used_this_turn, ability_uses_this_turn, devolved_this_turn, energy_attached_this_turn,
    has_seen_deck, knocked_out_last_turn, paralysis_ends, play_turns, print_named, retreated_this_turn,
    stadium_played_this_turn, stadium_used_this_turn, supporter_played_this_turn, supporter_this_turn,
    used_from_the_hand_this_turn,
};
use crate::game::state::{Phase, Pokemon};
use crate::game::{Id, Player, State};
use crate::profile::profile;

use super::pieces::Needs;

/// A position's key, or a card's or command's class: plain numbers, prints interned.
pub(super) type Key = Vec<u32>;

const NONE: u32 = u32::MAX;
const UNKNOWN: u32 = u32::MAX - 1;
const END: u32 = u32::MAX - 2;
/// Alike cards' classes.
const BLANK_ITEMS: u32 = u32::MAX - 3;
const BLANK_SUPPORTERS: u32 = u32::MAX - 4;
const SUPPORTERS: u32 = u32::MAX - 5;
/// Inert cards' classes: this less their signature (`inert.rs`, at most 16 bits).
const INERT: u32 = u32::MAX - 6;
/// Irrelevant cards' classes.
const IRRELEVANT_BASICS: u32 = INERT - 0x10000;
const IRRELEVANT_OTHERS: u32 = INERT - 0x10001;
/// The prints a draw of the line rules counts together as harmless (`Keys::merging`), and the
/// forward search's kinds of ignored cards (`Keys::merging_kinds`), one class each from here
/// down.
const MERGED: u32 = IRRELEVANT_OTHERS - 1;
/// The most kinds of merged prints.
pub(super) const MOST_KINDS: usize = 64;
/// The lowest class number: prints are interned below it.
const CLASSES: u32 = MERGED - MOST_KINDS as u32;

/// Which of the turn player's cards are alike now.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode {
    Off,
    /// Blank Items and blank Supporters; with `supporters`, every Supporter.
    On {
        supporters: bool,
        /// Inert cards are one class per signature.
        inert: bool,
        /// The signature bits that still split inert cards (`Inert::live`).
        live: u32,
        /// The cards blocked for the turn (`Inert::blocked`).
        blocked: u32,
    },
}

/// What a print can be alike with.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Alike {
    /// Only its own copies.
    Itself,
    BlankItem,
    BlankSupporter,
    /// A Supporter with a card file: alike with every Supporter once one has been played.
    Supporter,
    /// Irrelevant cards: a Basic Pokémon, or any other card.
    IrrelevantBasic,
    IrrelevantOther,
}

/// Where a card is, for its class.
#[derive(Clone, Copy)]
enum Place {
    Hand = 1,
    Discard,
    Active,
    Bench,
    /// Anywhere else: the card is its own class.
    Other,
}

pub(super) struct Keys<'a> {
    cards: &'a Cards,
    prints: RefCell<HashMap<String, u32>>,
    /// Alike cards: the goal and the turn player, when their classes merge.
    alike: Option<(Needs<'a>, Player)>,
    /// Whether alike cards (M6 11) are on: with only inert cards, they're their own class.
    alike_on: bool,
    /// Inert cards, when they can be.
    inert: Option<Inert>,
    /// What each interned print can be alike with, and inert as.
    kinds: RefCell<HashMap<u32, (Alike, InertAs)>>,
    /// The horizon's turn: only in it are all Supporters alike once one is played (in a
    /// turn before it, the next turn plays them again).
    last_turn: u32,
    /// Alike cards hold before the player's first deck search too (a setup search where
    /// nothing goes into the deck).
    before_search: bool,
    /// Irrelevant cards are alike too.
    irrelevant: bool,
    /// Whether a text in the game asks which Supporter was played this turn.
    names_supporter: bool,
    /// Prints that share a class for now, with that class (`merging_kinds`).
    merged: RefCell<Vec<(u32, u32)>>,
}

/// Before the player's first deck search, what they know of their deck, with the prizes'
/// weights; nothing after it, or when the record doesn't know their decklist. `None` when the
/// record can't be walked.
pub(super) fn own_deck(s: &Session, player: Player) -> Option<Option<(OwnDeck, PrizeWeights)>> {
    let state = s.state();
    if has_seen_deck(state, player, state.turn) {
        return Some(None);
    }
    profile!("key: own deck before the first search");
    let node = state.history.last().map(|step| step.node);
    own_deck_with_weights(s.record(), node, player).ok()
}

/// One Pokémon in play, described by print and by what the rules read about it.
struct Described {
    stack: Vec<Id>,
    attached: Vec<Id>,
    key: Key,
}

/// A position's table, read once for its key and its classes.
pub(super) struct Table {
    /// Per player: Active, then the Bench (sorted by description).
    pokemon: [Vec<(Place, Described)>; 2],
    /// The turn player's alike cards now (`Keys::mode`).
    mode: Mode,
    /// Per player: whether a lockout stops them playing Items (`Lockouts::items`).
    items_locked: [bool; 2],
    /// The cards in either hand that used their Ability from there this turn.
    used_from_hand: Vec<Id>,
}

impl<'a> Keys<'a> {
    pub(super) fn new(cards: &'a Cards) -> Keys<'a> {
        Keys {
            cards,
            prints: RefCell::new(HashMap::new()),
            alike: None,
            alike_on: false,
            inert: None,
            kinds: RefCell::new(HashMap::new()),
            last_turn: 0,
            before_search: false,
            irrelevant: false,
            names_supporter: false,
            merged: RefCell::new(Vec::new()),
        }
    }

    /// For a setup search where nothing can go into the deck: alike cards from the start, and
    /// with `irrelevant`, irrelevant cards too (see "In the setup").
    pub(super) fn in_the_setup(self, irrelevant: bool) -> Keys<'a> {
        Keys {
            before_search: true,
            irrelevant,
            ..self
        }
    }

    /// With `asked`, positions after two different Supporters aren't one, nor are two Supporters before one is
    /// played (`Session::asks_which_supporter`).
    pub(super) fn naming_the_supporter(self, asked: bool) -> Keys<'a> {
        Keys {
            names_supporter: asked,
            ..self
        }
    }

    /// As `new`, with `player`'s alike cards when `alike_on`, and their inert cards when
    /// `inert` is given.
    pub(super) fn classes(
        cards: &'a Cards,
        needs: Needs<'a>,
        player: Player,
        last_turn: u32,
        alike_on: bool,
        inert: Option<Inert>,
    ) -> Keys<'a> {
        Keys {
            alike: Some((needs, player)),
            alike_on,
            inert,
            last_turn,
            ..Keys::new(cards)
        }
    }

    /// Which of the turn player's cards are alike now. None before their first deck search:
    /// then what they knew of their deck is kept per print (a card seen going into the deck
    /// is known to be there until a card of that print leaves it), and drawing one alike card
    /// or another changes it differently.
    pub(super) fn mode(&self, s: &Session) -> Mode {
        let state = s.state();
        let Some((_, player)) = self.alike else {
            return Mode::Off;
        };
        if !self.before_search && !has_seen_deck(state, player, state.turn) {
            return Mode::Off;
        }
        let settled = self
            .inert
            .as_ref()
            .filter(|inert| state.turn == self.last_turn && inert.settled(s, self.cards, player));
        Mode::On {
            supporters: self.supporters_dead(s, player),
            inert: settled.is_some(),
            live: settled.map_or(0, |inert| inert.live(s, self.cards, player)),
            blocked: settled.map_or(0, |inert| inert.blocked(state, self.cards, player)),
        }
    }

    /// Whether the turn player's Supporters are all alike now: in the horizon's turn, they've
    /// played their Supporter, or are playing it (it's pending while its effect runs).
    fn supporters_dead(&self, s: &Session, player: Player) -> bool {
        let state = s.state();
        if state.turn != self.last_turn {
            return false;
        }
        super::inert::playing_a_supporter(s, player) || supporter_played_this_turn(state, self.cards, player)
    }

    /// The key of a position where `player` has a command to give (`position`), with the
    /// turn player's `merged` prints one class wherever they are: the prints a draw of the
    /// line rules counts together as harmless (M6a 11, `rules.rs`, `draw_key`).
    pub(super) fn merging(&self, s: &Session, player: Player, merged: &[String]) -> Option<Key> {
        self.merging_kinds(s, player, &[merged], own_deck(s, player)?.as_ref())
    }

    /// As `merging`, with each kind of prints a class of its own (at most `MOST_KINDS`). `own`:
    /// what the player knows of their deck (`own_deck`).
    pub(super) fn merging_kinds<K: AsRef<[String]>>(
        &self,
        s: &Session,
        player: Player,
        kinds: &[K],
        own: Option<&(OwnDeck, PrizeWeights)>,
    ) -> Option<Key> {
        assert!(kinds.len() <= MOST_KINDS);
        let interned: Vec<(u32, u32)> = kinds
            .iter()
            .zip(0..)
            .flat_map(|(kind, i)| kind.as_ref().iter().map(move |print| (print, MERGED - i)))
            .map(|(print, class)| (self.named(print), class))
            .collect();
        let before = self.merged.replace(interned);
        let key = self.position_knowing(s, player, own);
        self.merged.replace(before);
        key
    }

    /// The class of an interned print of the turn player's: its alike class, or itself.
    fn class(&self, print: u32, mode: Mode) -> u32 {
        if let Some((_, class)) = self.merged.borrow().iter().find(|(p, _)| *p == print) {
            return *class;
        }
        let Some((needs, _)) = &self.alike else {
            return print;
        };
        let Mode::On {
            supporters: dead,
            inert,
            live,
            blocked,
        } = mode
        else {
            return print;
        };
        if print >= CLASSES {
            return print;
        }
        let (kind, inert_as) = *self.kinds.borrow_mut().entry(print).or_insert_with(|| {
            let prints = self.prints.borrow();
            let Some((name, _)) = prints.iter().find(|(_, t)| **t == print) else {
                return (Alike::Itself, InertAs::Never);
            };
            let Some(card) = self.cards.of_print(name) else {
                return (Alike::Itself, InertAs::Never);
            };
            let inert_as = self
                .inert
                .as_ref()
                .map_or(InertAs::Never, |inert| inert.of(needs, name, card));
            if self.irrelevant && !needs.names(name, card) {
                let kind = match card.is_basic_pokemon() {
                    true => Alike::IrrelevantBasic,
                    false => Alike::IrrelevantOther,
                };
                return (kind, inert_as);
            }
            if !self.alike_on || card.kind != Kind::Trainer || needs.names(name, card) {
                return (Alike::Itself, inert_as);
            }
            let blank = crate::cards::of(&card.id).is_none();
            let kind = match (card.trainer.as_deref(), blank) {
                (Some("Item"), true) => Alike::BlankItem,
                (Some("Supporter"), true) => Alike::BlankSupporter,
                (Some("Supporter"), false) => Alike::Supporter,
                _ => Alike::Itself,
            };
            (kind, inert_as)
        });
        match kind {
            Alike::IrrelevantBasic => return IRRELEVANT_BASICS,
            Alike::IrrelevantOther => return IRRELEVANT_OTHERS,
            _ => {}
        }
        if inert {
            match inert_as {
                InertAs::Always(sig) => return INERT - (sig & live),
                InertAs::OnceSupporterPlayed(sig) if dead => return INERT - (sig & live),
                InertAs::Blocked {
                    signature,
                    bit,
                    supporter,
                } if blocked & (1 << bit) != 0 || (supporter && dead) => return INERT - (signature & live),
                _ => {}
            }
        }
        match (kind, dead) {
            (Alike::BlankItem, _) => BLANK_ITEMS,
            (Alike::BlankSupporter | Alike::Supporter, true) => SUPPORTERS,
            (Alike::BlankSupporter, false) if !self.names_supporter => BLANK_SUPPORTERS,
            _ => print,
        }
    }

    /// A print's class as one of the turn player's cards, in the `mode` from `Keys::mode`.
    pub(super) fn print_class(&self, print: &str, mode: Mode) -> u32 {
        self.class(self.named(print), mode)
    }

    /// A pile of the player's, by class, sorted: alike cards by class when `mine`.
    fn pile(&self, state: &State, ids: &[Id], mine: bool, mode: Mode) -> Key {
        let mut out: Key = ids
            .iter()
            .map(|&id| {
                let print = self.print(state, id);
                if mine { self.class(print, mode) } else { print }
            })
            .collect();
        out.sort_unstable();
        out
    }

    /// Deck contents (`[print, count]`) by class, sorted, counts of a class added up.
    fn contents(&self, list: &[(String, u32)], mine: bool, mode: Mode) -> Vec<(u32, u32)> {
        let mut pool: Vec<(u32, u32)> = Vec::new();
        for (print, n) in list.iter().filter(|(_, n)| *n > 0) {
            let mut c = self.named(print);
            if mine {
                c = self.class(c, mode);
            }
            match pool.iter_mut().find(|(p, _)| *p == c) {
                Some(entry) => entry.1 += n,
                None => pool.push((c, *n)),
            }
        }
        pool.sort_unstable();
        pool
    }

    fn print(&self, state: &State, id: Id) -> u32 {
        match state.print_of(id) {
            None => UNKNOWN,
            Some(print) => self.named(print),
        }
    }

    fn prints_sorted(&self, state: &State, ids: &[Id]) -> Key {
        let mut out: Key = ids.iter().map(|&id| self.print(state, id)).collect();
        out.sort_unstable();
        out
    }

    fn named(&self, print: &str) -> u32 {
        if let Some(&n) = self.prints.borrow().get(print) {
            return n;
        }
        let mut prints = self.prints.borrow_mut();
        let next = prints.len() as u32;
        *prints.entry(print.to_string()).or_insert(next)
    }

    /// The Pokémon in play, described.
    pub(super) fn table(&self, s: &Session) -> Table {
        let state = s.state();
        let used = abilities_used_this_turn(state);
        let locks = [s.lockouts(0), s.lockouts(1)];
        let held = crate::engine::continuous::lasting_held(s);
        let describe = |pk: &Pokemon| {
            let mut key: Key = pk.stack.iter().map(|&id| self.print(state, id)).collect();
            key.push(END);
            key.extend(self.prints_sorted(state, &pk.attached));
            key.push(END);
            let bottom = pk.stack[0];
            let conditions = pk.conditions;
            let (entered, evolved) = match play_turns(state, bottom) {
                Some((entered, evolved)) => (Some(entered), evolved),
                None => (None, None),
            };
            key.extend([
                pk.counters,
                conditions.rotation.map_or(NONE, |c| c as u32),
                conditions.poisoned as u32,
                conditions.burned as u32,
                pk.face_down as u32,
                entered.unwrap_or(NONE),
                evolved.unwrap_or(NONE),
                used.contains(&bottom) as u32,
                // Evolving reads it (Strange Timepiece: "can't evolve this turn").
                devolved_this_turn(state, bottom) as u32,
            ]);
            if conditions.rotation == Some(ConditionKind::Paralyzed) {
                key.push(paralysis_ends(state, bottom).unwrap_or(NONE));
            }
            // Attacking and retreating read the lockouts in force on it.
            let top = pk.stack.last().and_then(|&id| s.card(id));
            let locked: Vec<u32> = locks
                .iter()
                .flat_map(|l| &l.pokemon)
                .filter(|(id, _)| *id == bottom)
                .map(|(_, locked)| match locked {
                    Locked::Attack(name) => top
                        .and_then(|c| c.attacks.iter().position(|a| a.name == *name))
                        .map_or(NONE - 3, |i| i as u32),
                    Locked::AnyAttack => NONE - 2,
                    Locked::Retreat => NONE - 1,
                })
                .collect();
            key.push(locked.len() as u32);
            key.extend(locked);
            // The rules read the lasting effects of attacks it holds as any effect on it.
            let lasting: Vec<u32> = held
                .iter()
                .filter(|h| h.holder == bottom)
                .flat_map(|h| [h.attack as u32, h.place as u32])
                .collect();
            key.push(lasting.len() as u32);
            key.extend(lasting);
            Described {
                stack: pk.stack.clone(),
                attached: pk.attached.clone(),
                key,
            }
        };
        let side = |p: usize| {
            let me = &state.players[p];
            let mut out: Vec<(Place, Described)> =
                me.active.iter().map(|pk| (Place::Active, describe(pk))).collect();
            let mut bench: Vec<Described> = me.bench.iter().map(describe).collect();
            bench.sort_by(|a, b| a.key.cmp(&b.key));
            out.extend(bench.into_iter().map(|d| (Place::Bench, d)));
            out
        };
        Table {
            pokemon: [side(0), side(1)],
            mode: self.mode(s),
            items_locked: [locks[0].items, locks[1].items],
            used_from_hand: used_from_the_hand_this_turn(state),
        }
    }

    /// The key of a position where `player` has a command to give. `None` if it can't be keyed.
    pub(super) fn position(&self, s: &Session, player: Player) -> Option<Key> {
        self.position_knowing(s, player, own_deck(s, player)?.as_ref())
    }

    fn position_knowing(
        &self,
        s: &Session,
        player: Player,
        own: Option<&(OwnDeck, PrizeWeights)>,
    ) -> Option<Key> {
        profile!("key: position");
        let state = s.state();
        let table = {
            profile!("key: table");
            self.table(s)
        };
        let mut key: Key = vec![
            match state.phase {
                Phase::Setup => 0,
                Phase::Play => 1,
                Phase::Ended => 2,
            },
            state.first_player.map_or(NONE, u32::from),
            state.turn,
            state.result.is_some() as u32,
            player as u32,
        ];
        key.extend(self.prints_sorted(state, &state.stadium));
        key.push(END);
        let mut uses: Vec<(u32, u32)> = ability_uses_this_turn(state)
            .into_iter()
            .map(|(p, id)| {
                (
                    p as u32,
                    print_named(state, id).map_or(UNKNOWN, |p| self.named(p)),
                )
            })
            .collect();
        uses.sort_unstable();
        // Only whether one was used is read ("more than 1 … Ability each turn"), not how often.
        uses.dedup();
        key.extend(uses.into_iter().flat_map(|(p, c)| [p, c]));
        key.push(END);
        let mode = table.mode;
        for p in 0..2u8 {
            let me = &state.players[p as usize];
            let mine = self.alike.as_ref().is_some_and(|(_, player)| *player == p);
            let class = |id: Id| {
                let print = self.print(state, id);
                if mine { self.class(print, mode) } else { print }
            };
            key.extend(me.deck.top.iter().map(|&id| class(id)));
            key.push(END);
            // A group has no order inside.
            let mut bottom = me.deck.bottom.iter().map(|&id| class(id));
            for &n in &me.deck.bottom_groups {
                let mut group: Vec<u32> = bottom.by_ref().take(n as usize).collect();
                group.sort_unstable();
                key.extend(group);
            }
            key.push(END);
            key.extend(&me.deck.bottom_groups);
            key.push(END);
            key.push(me.deck.count);
            match &me.deck.contents {
                None => key.push(NONE),
                Some(contents) => {
                    let pool = self.contents(contents, mine, mode);
                    key.extend(pool.into_iter().flat_map(|(c, n)| [c, n]));
                }
            }
            key.push(END);
            for pile in [&me.hand, &me.discard, &me.prizes, &me.lost_zone] {
                key.extend(self.pile(state, pile, mine, mode));
                key.push(END);
            }
            // A copy in the hand that used its Ability from there can't again.
            let used = table.used_from_hand.iter().filter(|id| me.hand.contains(id));
            let mut used: Vec<u32> = used.map(|&id| self.print(state, id)).collect();
            used.sort_unstable();
            key.push(used.len() as u32);
            key.extend(used);
            key.extend(me.pending.iter().map(|&id| class(id)));
            key.push(END);
            profile!("key: this turn's facts");
            key.extend([
                me.mulligans,
                has_seen_deck(state, p, state.turn) as u32,
                energy_attached_this_turn(state, p) as u32,
                supporter_played_this_turn(state, self.cards, p) as u32,
                stadium_played_this_turn(state, self.cards, p) as u32,
                state
                    .stadium
                    .last()
                    .is_some_and(|&c| stadium_used_this_turn(state, p, c)) as u32,
                retreated_this_turn(state, p) as u32,
                knocked_out_last_turn(state, p).map_or(NONE, u32::from),
                table.items_locked[p as usize] as u32,
            ]);
            if self.names_supporter {
                let played = supporter_this_turn(state, self.cards, p).flatten();
                key.push(played.map_or(NONE, |print| self.named(print)));
            }
            for (place, d) in &table.pokemon[p as usize] {
                key.push(*place as u32);
                key.extend(&d.key);
            }
            key.push(END);
        }
        // Before their first deck search, what the player knew of their deck isn't all on the
        // table: which cards they saw go into it.
        if let Some((own, weights)) = own {
            let mine = self.alike.is_some();
            for list in [&own.known_in_deck, &own.not_seen_yet] {
                let pool = self.contents(list, mine, mode);
                key.extend(pool.into_iter().flat_map(|(c, n)| [c, n]));
                key.push(END);
            }
            key.extend([own.unnamed_prizes, own.split_deck, own.split_prizes]);
            // The prizes' weights, to about 11 significant digits: equal weights reached
            // in another order may differ in the last bits.
            let mut uneven: Vec<Vec<u32>> = weights
                .0
                .iter()
                .map(|(print, w)| {
                    let mut c = self.named(print);
                    if mine {
                        c = self.class(c, mode);
                    }
                    let mut entry = vec![c];
                    for bits in w.iter().map(|w| w.to_bits() >> 16) {
                        entry.extend([(bits >> 32) as u32, bits as u32]);
                    }
                    entry
                })
                .collect();
            uneven.sort_unstable();
            key.extend(uneven.into_iter().flatten());
            key.push(END);
        }
        Some(key)
    }

    /// A card's class: cards of the same class are interchangeable. Cards of the same print in
    /// the hand or the discard pile, attached to Pokémon described alike, or Pokémon in play
    /// described alike (by the same card of their stacks).
    pub(super) fn card(&self, state: &State, table: &Table, id: Id) -> Key {
        for (p, me) in state.players.iter().enumerate() {
            let place = if me.hand.contains(&id) {
                Place::Hand
            } else if me.discard.contains(&id) {
                Place::Discard
            } else {
                continue;
            };
            let print = self.print(state, id);
            let mine = self
                .alike
                .as_ref()
                .is_some_and(|(_, player)| *player as usize == p);
            let class = if mine {
                self.class(print, table.mode)
            } else {
                print
            };
            let mut key = vec![place as u32, p as u32, class];
            key.extend(table.used_from_hand.contains(&id).then_some(END));
            return key;
        }
        for (p, side) in table.pokemon.iter().enumerate() {
            for (place, d) in side {
                let mut key = vec![*place as u32, p as u32];
                key.extend(&d.key);
                if let Some(i) = d.stack.iter().position(|&c| c == id) {
                    key.extend([END, i as u32]);
                    return key;
                }
                if d.attached.contains(&id) {
                    key.extend([NONE, self.print(state, id)]);
                    return key;
                }
            }
        }
        vec![Place::Other as u32, id]
    }

    /// A command's class: commands of the same class lead to positions with the same key.
    pub(super) fn command(&self, state: &State, table: &Table, command: &Command) -> Key {
        let card = |id: Id| self.card(state, table, id);
        // A card going into play: its print, not its class (inert cards are alike only out of
        // play).
        let into_play = |id: Id| {
            let mut class = card(id);
            if class[0] == Place::Hand as u32 {
                class[2] = self.print(state, id);
            }
            class
        };
        let mut key: Key;
        match command {
            Command::PlaceStart { active, bench } => {
                key = vec![0];
                key.extend(active.map_or(vec![NONE], card));
                let mut classes: Vec<Key> = bench.iter().map(|&id| card(id)).collect();
                classes.sort();
                for c in classes {
                    key.push(END);
                    key.extend(c);
                }
            }
            Command::PlayBasic { card: c } => {
                key = vec![1];
                key.extend(into_play(*c));
            }
            Command::AttachEnergy { card: c, onto } => {
                key = vec![2];
                key.extend(into_play(*c));
                key.push(END);
                key.extend(card(*onto));
            }
            Command::PlayCard { card: c } => {
                key = vec![3];
                let stays_in_play = state
                    .print_of(*c)
                    .and_then(|print| self.cards.of_print(print))
                    .is_some_and(|data| data.is_tool() || data.is_stadium());
                key.extend(if stays_in_play { into_play(*c) } else { card(*c) });
            }
            Command::Evolve { card: c, onto } => {
                key = vec![4];
                key.extend(into_play(*c));
                key.push(END);
                key.extend(card(*onto));
            }
            Command::Retreat { to } => {
                key = vec![5];
                key.extend(card(*to));
            }
            Command::UseAbility { pokemon } => {
                key = vec![6];
                // One used from the hand goes into play.
                key.extend(into_play(*pokemon));
            }
            Command::Attack { attack } => key = vec![7, *attack as u32],
            Command::EndTurn => key = vec![8],
            Command::UseStadium => key = vec![9],
        }
        key
    }

    /// A command as its own class (copies not collapsed).
    pub(super) fn command_exactly(&self, command: &Command) -> Key {
        match command {
            Command::PlaceStart { active, bench } => {
                let mut key = vec![0, active.unwrap_or(NONE)];
                key.extend(bench);
                key
            }
            Command::PlayBasic { card } => vec![1, *card],
            Command::AttachEnergy { card, onto } => vec![2, *card, *onto],
            Command::PlayCard { card } => vec![3, *card],
            Command::Evolve { card, onto } => vec![4, *card, *onto],
            Command::Retreat { to } => vec![5, *to],
            Command::UseAbility { pokemon } => vec![6, *pokemon],
            Command::Attack { attack } => vec![7, *attack as u32],
            Command::EndTurn => vec![8],
            Command::UseStadium => vec![9],
        }
    }

    /// A pick's class, for collapsing copies in a choice: only cards in the hand or the
    /// discard pile, or attached Energy, which no step waiting in the effect names. Pokémon
    /// and anything else stay their own class.
    pub(super) fn pick(&self, state: &State, table: &Table, pick: &Pick) -> Key {
        match pick {
            Pick::Card(id) => {
                let class = self.card(state, table, *id);
                let in_pile = class[0] == Place::Hand as u32 || class[0] == Place::Discard as u32;
                let attached = table
                    .pokemon
                    .iter()
                    .flatten()
                    .any(|(_, d)| d.attached.contains(id));
                if in_pile || attached {
                    class
                } else {
                    vec![Place::Other as u32, *id]
                }
            }
            Pick::Print(print) => vec![1, self.class(self.named(print), table.mode)],
            Pick::Coin(coin) => vec![2, *coin as u32],
            Pick::Player(p) => vec![3, *p as u32],
            Pick::Count(n) => vec![4, *n],
        }
    }
}
