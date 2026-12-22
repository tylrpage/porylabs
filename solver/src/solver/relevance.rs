//! Relevance (`docs/solver.md`, "The forward search"): which of the player's cards and plays
//! can matter to the goal on this board, for the rest of this turn.
//!
//! The graph is walked back from the goal. The goal's own cards are wanted; a play **helps**
//! when its effect can bring something wanted (a draw, a search that finds it, a switch when
//! who is Active matters); what a play that helps needs (the Pokémon with the Ability, "if you
//! have Solrock in play", the Energy its cost discards) is wanted in turn, until nothing more
//! joins. Everything else is **ignored**: the search never plays it for itself, and a draw
//! counts all ignored cards as one kind.
//!
//! **Errs towards relevant.** A card wrongly called relevant costs time; one wrongly ignored
//! loses a line, so odds are too low, never too high. What a card's effects do is read from their
//! descriptions alone (`describe.rs`): no effect word is named here, only the kinds of fact a
//! description is made of (a move, a change, a need). Whether a play is allowed, and what it
//! does, is the engine's alone (ADR 0009, pillar 3).
//!
//! A part of a card with something not known in its description is **not supported**: it is left
//! out and named (`Relevance::not_supported`), and the rest of the card counts. Also left out,
//! which can only lower the odds: a play whose only gain is a thinner deck.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

use super::describe::{At, Change, Does, How, Move, Needs, NotKnown, Reader};
use super::{Goal, Place};
use crate::card_data::{Card, Cards, Kind};
use crate::cards::{self, Ability, CardDef, CardEffect, Script};
use crate::engine::{
    Condition, ContinuousEffect, Filter, InPlay, Role, Session, Trigger, continuous::Source, skips_stage_1,
};
use crate::game::queries::{
    abilities_used_this_turn, ability_uses_this_turn, energy_attached_this_turn, knocked_out_last_turn,
    supporter_played_this_turn,
};
use crate::game::{Player, Print};
use crate::profile::profile;

/// What of the position relevance reads: two positions alike in these have the same answer.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
struct Turn<'a> {
    /// The search may still go through a draw: if not, a card that only draws doesn't matter.
    draws: bool,
    /// The turn's Supporter is played (or being played).
    supporter: bool,
    /// The turn's attachment is made.
    energy: bool,
    /// The cards being played now, and the Pokémon whose Ability is being used, by the
    /// decklist's print.
    pending: BTreeSet<&'a str>,
    /// The steps left of the play being resolved draw, and the player's prints that a deck
    /// search among them finds.
    drawing: bool,
    finding: BTreeSet<&'a str>,
    /// `Condition::KnockedOutLastTurn`.
    knocked_out: bool,
    /// The names of the player's Pokémon that used their Ability this turn.
    uses: BTreeSet<&'a str>,
    /// The names of the player's Pokémon in play that may evolve now.
    evolvable: BTreeSet<&'a str>,
    /// The names of the player's Pokémon in play.
    in_play: BTreeSet<&'a str>,
    /// The names of every card of their stacks: what a devolved or returned Pokémon gives.
    stacked: BTreeSet<&'a str>,
    /// Cards are in a known place in the player's deck (its top or bottom).
    placed: bool,
    /// The Active is Asleep, Confused or Paralyzed.
    stuck: bool,
    /// One of the opponent's Pokémon has damage counters.
    damaged: bool,
    /// The names in `in_play` on the Bench.
    benched: BTreeSet<&'a str>,
    /// The ones in play whose Ability hasn't been used.
    ready: BTreeSet<&'a str>,
    /// The player's Active, by the decklist's print.
    active: Option<&'a str>,
    /// The Stadium, the Tools in play (either player's) and the opponent's Pokémon in play, by
    /// the card data's print: what may be in the way (`hampers`).
    stadium: BTreeSet<&'a str>,
    tools: BTreeSet<&'a str>,
    theirs: BTreeSet<&'a str>,
}

/// What matters, for the positions with one `Turn`.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Relevant {
    /// Worked out for a line with no draw left, and more would matter with one.
    pub(super) more_with_draws: bool,
    /// Prints whose being in play matters.
    pub(super) in_play: BTreeSet<Print>,
    /// Prints a play of which helps by its own effect.
    pub(super) plays: BTreeSet<Print>,
    /// The prints that don't matter outside play (in the hand, the deck, the discard pile), by
    /// kind: the cards of a kind are alike for the rest
    /// of the turn (`Relevance::kinds`).
    pub(super) ignored: Vec<Vec<Print>>,
    /// With no draw left that can help, the prints alike in the deck and the prizes, by kind: a
    /// card there matters only if a search still finds it, whatever it would do in the hand.
    /// `None`: as `ignored`.
    deck: Option<Vec<Vec<Print>>>,
    /// The searches the kinds are split by. Only these may take ignored cards: which cards of a
    /// kind another search finds depends on the card.
    pub(super) roomy: Vec<&'static Filter>,
    /// Who is Active matters.
    pub(super) active: bool,
    /// Which Pokémon Energy is attached to matters.
    pub(super) energy: bool,
    /// The hand's size matters (a draw "until you have"): every play that empties it does.
    pub(super) hand_size: bool,
}

/// Where the cards a chance step dealt went.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(super) enum Dealt {
    /// Into the hand.
    Drawn,
    /// Into the prizes, or left in the deck.
    Prized,
}

impl Relevant {
    /// The prints alike where they were dealt, by kind.
    pub(super) fn alike(&self, dealt: Dealt) -> &[Vec<Print>] {
        match (dealt, &self.deck) {
            (Dealt::Prized, Some(deck)) => deck,
            _ => &self.ignored,
        }
    }

    /// The cards alike at `earlier` that are told apart here, if any: a chance step at `earlier`
    /// dealt one of them for all, so the odds from here on would be of that one.
    pub(super) fn tells_apart<'r>(&self, earlier: &'r Relevant, dealt: Dealt) -> Option<&'r [Print]> {
        let alike = |kind: &&Vec<Print>| {
            let now = self.alike(dealt);
            kind.len() < 2 || now.iter().any(|now| kind.iter().all(|p| now.contains(p)))
        };
        let kinds = earlier.alike(dealt);
        kinds.iter().find(|kind| !alike(kind)).map(Vec::as_slice)
    }
}

/// What is wanted so far, as the graph grows.
#[derive(Default)]
struct Wants<'a> {
    /// Prints that matter anywhere but in play: in the hand, the deck, the discard pile.
    loose: BTreeSet<&'a str>,
    in_play: BTreeSet<&'a str>,
    plays: BTreeSet<&'a str>,
    active: bool,
    energy: bool,
    hand_size: bool,
    /// How many of the player's Pokémon are on the Bench matters (a draw "for each").
    bench_count: bool,
    /// So does how many the opponent has.
    their_bench: bool,
    /// The moves out of the deck and the discard pile that bring something wanted: what makes a
    /// card worth putting there.
    takes: Vec<Move<'static>>,
}

impl Wants<'_> {
    fn size(&self) -> [usize; 9] {
        [
            self.loose.len(),
            self.in_play.len(),
            self.plays.len(),
            self.active as usize,
            self.energy as usize,
            self.hand_size as usize,
            self.bench_count as usize,
            self.their_bench as usize,
            self.takes.len(),
        ]
    }
}

/// A part of a card the search leaves out, since something its text does isn't known.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotSupported {
    pub card: Print,
    /// The Ability's or attack's name; `None` for a Trainer's or Energy's text.
    pub part: Option<String>,
    /// What isn't known.
    pub what: &'static str,
    /// It could run before this turn's goal is checked. An attack, or a trigger of the
    /// opponent's turn, couldn't.
    pub this_turn: bool,
}

/// A script as described: every effect in it, and its conditions.
struct Read {
    script: &'static Script,
    does: Does<'static>,
}

/// A continuous effect as described.
struct Lasting {
    effect: &'static ContinuousEffect,
    changes: Vec<Change>,
}

/// What a card file's text does this turn: a Trainer's or Energy's, or a Pokémon's Ability.
struct Text {
    scripts: Vec<Read>,
    lasting: Vec<Lasting>,
    /// What isn't known of it. It isn't supported when nothing is known of one of its effects;
    /// one that is known but for a Knock Out it may bring still counts.
    not_known: Vec<NotKnown>,
    /// A script of it that runs by itself may Knock Out a Pokémon.
    fires_knock_out: bool,
    /// While it is in force, or as it ends, a damaged Pokémon may be Knocked Out.
    changes_hp: bool,
    /// A script of it runs by itself on another play (an attachment, a Pokémon put into play),
    /// so it runs even when it isn't supported, and may take cards nothing here knows of.
    runs_unread: bool,
}

/// The descriptions of a script's effects as one.
fn read_script(reader: Reader, script: &'static Script) -> Read {
    let mut all = Vec::new();
    for effect in script.costs.iter().chain(&script.steps) {
        reader.effect(effect, &mut all);
    }
    let mut does = Does::default();
    does.needs
        .extend(script.conditions.iter().map(|c| Needs::Holds(*c)));
    for one in all {
        does.moves.extend(one.moves);
        does.changes.extend(one.changes);
        does.needs.extend(one.needs);
        does.not_known = match (does.not_known, one.not_known) {
            (Some(known), Some(new)) if new.wholly && !known.wholly => Some(new),
            (known, new) => known.or(new),
        };
    }
    Read { script, does }
}

impl Text {
    fn of(reader: Reader, def: &'static CardDef) -> Text {
        // The scripts a play of the card runs, and those that run by themselves on another play.
        let mut played: Vec<&'static Script> = def.stadium_use.iter().collect();
        let mut fired: Vec<&'static Script> = Vec::new();
        match &def.effect {
            CardEffect::Item(script) | CardEffect::Supporter(script) => played.push(script),
            CardEffect::Pokemon(pokemon) => {
                if let Some(ability) = &pokemon.ability {
                    match ability.trigger {
                        Some(_) => fired.push(&ability.script),
                        None => played.push(&ability.script),
                    }
                }
            }
            CardEffect::Energy(energy) => fired.extend(energy.on_attach.iter().map(|t| &t.script)),
            CardEffect::Tool | CardEffect::Stadium => {}
        }
        let read = |script| read_script(reader, script);
        let played: Vec<Read> = played.into_iter().map(read).collect();
        let fired: Vec<Read> = fired.into_iter().map(read).collect();
        let watching: Vec<Read> = def.when_benched.iter().map(|t| read(&t.script)).collect();
        let lasting: Vec<(&'static ContinuousEffect, Does)> = def
            .continuous
            .iter()
            .filter(|e| !matches!(e.source, Source::Attack(_)))
            .map(|e| (e, reader.continuous(e)))
            .collect();
        let mut not_known: Vec<NotKnown> = played
            .iter()
            .chain(&fired)
            .chain(&watching)
            .map(|read| &read.does)
            .chain(lasting.iter().map(|(_, does)| does))
            .filter_map(|does| does.not_known)
            .collect();
        let acts = |read: &Read| !read.does.moves.is_empty() || !read.does.changes.is_empty();
        if watching.iter().any(acts) {
            not_known.push(NotKnown {
                what: "what it does each time a Pokémon is put onto a Bench",
                wholly: false,
            });
        }
        let unread = |read: &Read| read.does.not_known.is_some_and(|n| n.wholly);
        let left_out = not_known.iter().any(|n| n.wholly);
        let runs_unread = fired.iter().any(|read| unread(read) || (left_out && acts(read)))
            || watching.iter().any(|read| unread(read) || acts(read));
        let fires_knock_out = fired.iter().any(|read| read.does.not_known.is_some());
        let changes_hp = lasting.iter().any(|(_, does)| does.not_known.is_some());
        Text {
            scripts: played.into_iter().chain(fired).collect(),
            lasting: lasting
                .into_iter()
                .map(|(effect, does)| Lasting {
                    effect,
                    changes: does.changes,
                })
                .collect(),
            not_known,
            fires_knock_out,
            changes_hp,
            runs_unread,
        }
    }

    fn supported(&self) -> bool {
        !self.not_known.iter().any(|n| n.wholly)
    }
}

/// What isn't known of the parts of a card that never run before this turn's goal is checked: each
/// attack, with its own continuous effects, and a trigger on the opponent's damage.
fn not_this_turn(reader: Reader, def: &'static CardDef) -> Vec<(Option<String>, NotKnown)> {
    let not_known = |script| read_script(reader, script).does.not_known;
    let mut out = Vec::new();
    if let CardEffect::Pokemon(pokemon) = &def.effect {
        for (name, script) in &pokemon.attacks {
            out.extend(not_known(script).map(|n| (Some(name.to_string()), n)));
        }
    }
    for effect in &def.continuous {
        if let Source::Attack(name) = effect.source {
            let not_known = reader.continuous(effect).not_known;
            out.extend(not_known.map(|n| (Some(name.to_string()), n)));
        }
    }
    out.extend(
        def.when_damaged
            .iter()
            .filter_map(|t| Some((None, not_known(&t.script)?))),
    );
    out
}

pub(super) struct Relevance<'a> {
    cards: &'a Cards,
    reader: Reader,
    /// Each card file's text, as asked for.
    texts: RefCell<HashMap<&'static str, Rc<Text>>>,
    /// One of the player's cards may put cards in a known place in their deck.
    places: bool,
    /// Something not supported runs by itself on a play of the player's cards, so no two cards
    /// can be called alike.
    runs_unread: bool,
    /// Something that runs by itself on such a play may Knock Out a Pokémon.
    fires_knock_out: bool,
    goal: &'a Goal,
    player: Player,
    /// The player's prints: how many of each, the card and its card file.
    prints: Vec<(&'a str, u32, &'a Card, Option<&'static CardDef>)>,
    known: RefCell<HashMap<Turn<'a>, Rc<Relevant>>>,
}

/// What a goal reads besides which cards are in the hand.
#[derive(Clone, Copy, Default)]
struct GoalReads {
    active: bool,
    energy: bool,
}

fn goal_reads(goal: &Goal) -> GoalReads {
    match goal {
        Goal::InHand { .. } => GoalReads::default(),
        Goal::InPlay { place, .. } => GoalReads {
            active: *place == Place::Active,
            energy: false,
        },
        Goal::CanAttack { .. } => GoalReads {
            active: true,
            energy: true,
        },
        Goal::EnergyAttached { .. } => GoalReads {
            active: false,
            energy: true,
        },
        Goal::And { parts } | Goal::Or { parts } => {
            parts
                .iter()
                .map(goal_reads)
                .fold(GoalReads::default(), |a, b| GoalReads {
                    active: a.active || b.active,
                    energy: a.energy || b.energy,
                })
        }
    }
}

/// Whether the goal wants this card in the hand, or anywhere it can be used from, for itself. A
/// Pokémon wanted in play is wanted elsewhere only to get there (`Relevance::card`).
fn wants_outside_play(goal: &Goal, print: &str, card: &Card) -> bool {
    match goal {
        Goal::InHand { .. } => goal.may_tell_apart(print, card),
        Goal::And { parts } | Goal::Or { parts } => parts.iter().any(|g| wants_outside_play(g, print, card)),
        Goal::InPlay { .. } | Goal::CanAttack { .. } | Goal::EnergyAttached { .. } => {
            card.kind != Kind::Pokemon && goal.may_tell_apart(print, card)
        }
    }
}

/// Whether the goal wants this card in play.
fn wants_in_play(goal: &Goal, print: &str, card: &Card) -> bool {
    match goal {
        Goal::InHand { .. } => false,
        Goal::And { parts } | Goal::Or { parts } => parts.iter().any(|g| wants_in_play(g, print, card)),
        Goal::InPlay { .. } | Goal::CanAttack { .. } | Goal::EnergyAttached { .. } => {
            card.kind == Kind::Pokemon && goal.may_tell_apart(print, card)
        }
    }
}

/// The ways a card's effect runs in the player's turn.
struct Run {
    text: Rc<Text>,
    /// Which of the text's scripts.
    script: usize,
    ability: Option<&'static Ability>,
}

impl Run {
    fn does(&self) -> &Does<'static> {
        &self.text.scripts[self.script].does
    }

    fn script(&self) -> &'static Script {
        self.text.scripts[self.script].script
    }
}

/// Whether a place is in play.
fn in_play(at: At) -> bool {
    match at {
        At::Active | At::Bench | At::InPlay | At::Stack | At::Evolving | At::Attached(_) => true,
        At::Hand | At::Deck | At::PlaceInDeck | At::Discard => false,
    }
}

/// Whether the move is a choice of the player's own cards from their deck.
fn searches_deck(m: &Move) -> bool {
    m.whose.yours() && m.from == At::Deck && m.how != How::Drawn
}

fn draws(m: &Move) -> bool {
    m.whose.yours() && m.how == How::Drawn
}

/// Whether the move is a search of the player's into their hand.
pub(super) fn searches_to_hand(m: &Move) -> bool {
    m.whose.yours() && m.to == At::Hand && !in_play(m.from) && m.how != How::Drawn
}

impl<'a> Relevance<'a> {
    /// `prints`: the player's cards, by print, with how many of each.
    pub(super) fn new(
        cards: &'a Cards,
        goal: &'a Goal,
        player: Player,
        prints: impl IntoIterator<Item = (&'a str, u32)>,
        reader: Reader,
    ) -> Relevance<'a> {
        let prints: Vec<_> = prints
            .into_iter()
            .filter_map(|(p, n)| cards.of_print(p).map(|c| (p, n, c, cards::of(&c.id))))
            .collect();
        let mut out = Relevance {
            cards,
            reader,
            texts: RefCell::default(),
            places: false,
            runs_unread: false,
            fires_knock_out: false,
            goal,
            player,
            prints,
            known: RefCell::default(),
        };
        let texts: Vec<Rc<Text>> = out.prints.iter().filter_map(|p| Some(out.text(p.3?))).collect();
        let places = |m: &Move| m.whose.yours() && m.to == At::PlaceInDeck;
        let mut scripts = texts.iter().flat_map(|text| &text.scripts);
        out.places = scripts.any(|read| read.does.moves.iter().any(places));
        out.runs_unread = texts.iter().any(|text| text.runs_unread);
        out.fires_knock_out = texts.iter().any(|text| text.fires_knock_out);
        out
    }

    fn text(&self, def: &'static CardDef) -> Rc<Text> {
        let mut texts = self.texts.borrow_mut();
        let text = texts
            .entry(def.print)
            .or_insert_with(|| Rc::new(Text::of(self.reader, def)));
        text.clone()
    }

    /// Whether the text of the card with this print is supported (a card with no card file has
    /// none to run).
    pub(super) fn supports(&self, print: &str) -> bool {
        cards::of(print).is_none_or(|def| self.text(def).supported())
    }

    /// The parts left out of the player's cards and of the cards in play, each once.
    pub(super) fn not_supported(&self, s: &Session) -> Vec<NotSupported> {
        let state = s.state();
        let in_play = state.players.iter().flat_map(|p| p.active.iter().chain(&p.bench));
        let on_table = in_play
            .flat_map(|pk| pk.stack.last().into_iter().chain(&pk.attached))
            .chain(&state.stadium)
            .filter_map(|&id| self.cards.of_print(state.print_of(id)?));
        let mut out: Vec<NotSupported> = Vec::new();
        for card in self.prints.iter().map(|(_, _, card, _)| *card).chain(on_table) {
            let Some(def) = cards::of(&card.id) else { continue };
            let ability = card.abilities.first().map(|a| a.name.clone());
            let text = self.text(def);
            let of_text = text.not_known.iter().map(|n| (ability.clone(), *n, true));
            let later = not_this_turn(self.reader, def);
            for (part, not_known, this_turn) in of_text.chain(later.into_iter().map(|(p, n)| (p, n, false))) {
                let one = NotSupported {
                    card: card.id.clone(),
                    part,
                    what: not_known.what,
                    this_turn,
                };
                if !out.contains(&one) {
                    out.push(one);
                }
            }
        }
        out
    }

    /// What matters at the session's position.
    /// `draws`: a line from here may still go through a draw.
    pub(super) fn at(&self, s: &Session<'a>, draws: bool) -> Rc<Relevant> {
        profile!("forward: relevance");
        let turn = self.turn(s, draws);
        if let Some(known) = self.known.borrow().get(&turn) {
            return known.clone();
        }
        let mut relevant = self.walk(&turn);
        if !draws {
            let with_draws = Turn {
                draws: true,
                ..turn.clone()
            };
            relevant.more_with_draws = relevant != self.walk(&with_draws);
        }
        let relevant = Rc::new(relevant);
        self.known.borrow_mut().insert(turn, relevant.clone());
        relevant
    }

    fn turn(&self, s: &Session<'a>, draws: bool) -> Turn<'a> {
        let state = s.state();
        let me = &state.players[self.player as usize];
        let card = |id: u32| state.print_of(id).and_then(|p| self.cards.of_print(p));
        let used = abilities_used_this_turn(state);
        let mine = || {
            me.active
                .iter()
                .chain(&me.bench)
                .filter_map(|pk| Some((pk, card(*pk.stack.last()?)?)))
        };
        let print = |id: u32| card(id).map(|c| c.id.as_str());
        let listed = |id: u32| state.print_of(id).and_then(|p| self.cards.print_kept(p));
        let theirs = &state.players[1 - self.player as usize];
        let in_play = |p: &crate::game::state::PlayerState| {
            p.active.iter().chain(&p.bench).cloned().collect::<Vec<_>>()
        };
        let mut ahead = Vec::new();
        s.effects_ahead().for_each(|e| self.reader.effect(e, &mut ahead));
        let ahead: Vec<&Move> = ahead.iter().flat_map(|does| &does.moves).collect();
        Turn {
            draws,
            drawing: ahead.iter().any(|m| self::draws(m)),
            finding: self
                .prints
                .iter()
                .filter(|(_, _, c, _)| ahead.iter().any(|m| searches_deck(m) && m.cards.passes(c)))
                .map(|(p, ..)| *p)
                .collect(),
            supporter: supporter_played_this_turn(state, self.cards, self.player)
                || me
                    .pending
                    .iter()
                    .any(|&id| card(id).is_some_and(|c| c.is_supporter())),
            energy: energy_attached_this_turn(state, self.player),
            pending: me
                .pending
                .iter()
                .copied()
                .chain(s.ability_in_use())
                .filter_map(listed)
                .collect(),
            knocked_out: knocked_out_last_turn(state, self.player),
            uses: ability_uses_this_turn(state)
                .into_iter()
                .filter(|(p, _)| *p == self.player)
                .filter_map(|(_, id)| card(id).map(|c| c.name.as_str()))
                .collect(),
            evolvable: mine()
                .filter(|(pk, _)| s.can_evolve_now(pk.stack[0]))
                .map(|(_, c)| c.name.as_str())
                .collect(),
            in_play: mine().map(|(_, c)| c.name.as_str()).collect(),
            stacked: mine()
                .flat_map(|(pk, _)| &pk.stack)
                .filter_map(|&id| card(id).map(|c| c.name.as_str()))
                .collect(),
            placed: !me.deck.top.is_empty() || !me.deck.bottom.is_empty(),
            stuck: me
                .active
                .as_ref()
                .is_some_and(|pk| pk.conditions.rotation.is_some()),
            damaged: in_play(theirs).iter().any(|pk| pk.counters > 0),
            benched: me
                .bench
                .iter()
                .filter_map(|pk| Some(card(*pk.stack.last()?)?.name.as_str()))
                .collect(),
            ready: mine()
                .filter(|(pk, _)| !used.contains(&pk.stack[0]))
                .map(|(_, c)| c.name.as_str())
                .collect(),
            active: me.active.as_ref().and_then(|pk| listed(*pk.stack.last()?)),
            stadium: state.stadium.iter().filter_map(|&id| print(id)).collect(),
            tools: in_play(me)
                .iter()
                .chain(&in_play(theirs))
                .flat_map(|pk| &pk.attached)
                .filter_map(|&id| card(id))
                .filter(|c| c.is_tool())
                .map(|c| c.id.as_str())
                .collect(),
            theirs: in_play(theirs)
                .iter()
                .filter_map(|pk| print(*pk.stack.last()?))
                .collect(),
        }
    }

    /// The graph, from the goal back, until nothing more joins.
    fn walk(&self, turn: &Turn<'a>) -> Relevant {
        let mut w = Wants::default();
        for (print, _, card, _) in &self.prints {
            if wants_outside_play(self.goal, print, card) {
                w.loose.insert(print);
            }
            if wants_in_play(self.goal, print, card) && self.in_play_this_turn(turn, card) {
                w.in_play.insert(print);
            }
        }
        // Who is Active and where Energy is matter only for a Pokémon that can be in play.
        if !w.in_play.is_empty() {
            let reads = goal_reads(self.goal);
            (w.active, w.energy) = (reads.active, reads.energy);
        }
        loop {
            let before = w.size();
            // Its Ability is off only while it is Active, so who is Active matters.
            if turn.active.is_some_and(|p| w.in_play.contains(p)) && self.abilities_off(turn) {
                w.active = true;
            }
            for (print, _, card, def) in &self.prints {
                self.card(turn, print, card, *def, &mut w);
            }
            if w.size() == before {
                break;
            }
        }
        let own = |set: &BTreeSet<&str>| set.iter().map(|p| p.to_string()).collect::<BTreeSet<Print>>();
        let roomy = self.roomy_searches(turn, &w);
        let ignored = self.kinds(turn, &roomy, &w);
        Relevant {
            more_with_draws: false,
            deck: self.deck_kinds(turn, &w, &ignored, &roomy),
            ignored,
            roomy,
            in_play: own(&w.in_play),
            plays: own(&w.plays),
            active: w.active,
            energy: w.energy,
            hand_size: w.hand_size,
        }
    }

    /// Adds what this card gives and needs, by what is wanted so far.
    fn card(
        &self,
        turn: &Turn<'a>,
        print: &'a str,
        card: &'a Card,
        def: Option<&'static CardDef>,
        w: &mut Wants<'a>,
    ) {
        let covered = self.covered(turn, card, def);
        // To be put into play it has to come from somewhere.
        if w.in_play.contains(print) && !(covered && !self.goal.may_tell_apart(print, card)) {
            w.loose.insert(print);
        }
        // Any Energy pays a Retreat Cost or an attack's.
        if (w.energy || w.active) && card.kind == Kind::Energy && !turn.energy {
            w.loose.insert(print);
        }
        if w.bench_count && card.is_basic_pokemon() {
            w.loose.insert(print);
            w.in_play.insert(print);
        }
        if w.active && self.frees_the_active(turn, card) {
            w.loose.insert(print);
            w.in_play.insert(print);
        }
        let Some(def) = def else { return };
        for run in self.runs(turn, card, def) {
            if !self.helps(&run, turn, w) {
                continue;
            }
            self.needs(&run, turn, w);
            w.plays.insert(print);
            if run.ability.is_some() {
                w.in_play.insert(print);
            }
            if !covered {
                w.loose.insert(print);
            }
        }
        // A Stadium replaces the one in play, whose effect may be what is in the way.
        let clears = card.is_stadium() && self.hampers(&turn.stadium, w);
        let mut gives = false;
        let text = self.text(def);
        for lasting in text.lasting.iter().filter(|_| text.supported()) {
            if lasting.changes.iter().any(|c| self.gives(*c, turn, w)) {
                self.lasting_needs(lasting.effect, turn, w);
                gives = true;
            }
        }
        if clears || gives {
            w.plays.insert(print);
            w.loose.insert(print);
            if card.kind == Kind::Pokemon {
                w.in_play.insert(print);
            }
        }
    }

    /// The scripts of this card that can still run this turn: none of a text not supported.
    fn runs(&self, turn: &Turn<'a>, card: &Card, def: &'static CardDef) -> Vec<Run> {
        let text = self.text(def);
        if !text.supported() {
            return Vec::new();
        }
        let mut ability = None;
        let over = match &def.effect {
            CardEffect::Supporter(_) => turn.supporter,
            CardEffect::Energy(_) => turn.energy,
            CardEffect::Pokemon(pokemon) => {
                ability = pokemon.ability.as_ref();
                ability.is_none_or(|ability| !self.ability_left(turn, card, ability))
            }
            CardEffect::Item(_) | CardEffect::Tool | CardEffect::Stadium => false,
        };
        if over {
            return Vec::new();
        }
        let run = |script| Run {
            text: text.clone(),
            script,
            ability,
        };
        (0..text.scripts.len()).map(run).collect()
    }

    /// Whether the Ability can still run this turn: from play, or once the Pokémon gets there,
    /// and not past its limit by name.
    fn ability_left(&self, turn: &Turn<'a>, card: &Card, ability: &Ability) -> bool {
        if ability
            .one_per_turn_named
            .is_some_and(|name| self.used_by_name(turn, name))
        {
            return false;
        }
        let from_play = match &ability.trigger {
            None if ability.once_per_turn => turn.ready.contains(card.name.as_str()),
            None => turn.in_play.contains(card.name.as_str()),
            // These run as a Pokémon comes into play, never from one already there.
            Some(Trigger::PutOntoBench(_) | Trigger::PlayedFromHandToEvolve) => false,
        };
        from_play || self.may_come_into_play(turn, card)
    }

    fn used_by_name(&self, turn: &Turn<'a>, ability: &str) -> bool {
        turn.uses.iter().any(|user| {
            self.cards
                .named(user)
                .iter()
                .any(|c| c.abilities.iter().any(|a| a.name.contains(ability)))
        })
    }

    /// Whether this Pokémon is in play or may be before the turn ends: by the rules, or put there
    /// by an effect of one of the player's cards (a search to the Bench).
    fn in_play_this_turn(&self, turn: &Turn<'a>, card: &Card) -> bool {
        let puts = |m: &Move| {
            let there = match (m.from, m.to) {
                (_, At::Evolving) => !turn.evolvable.is_empty(),
                (At::Stack, to) => in_play(to) && turn.stacked.contains(card.name.as_str()),
                // One already in play moves.
                (from, to) => in_play(to) && !in_play(from),
            };
            there && m.whose.yours() && m.cards.passes(card)
        };
        turn.in_play.contains(card.name.as_str())
            || self.may_come_into_play(turn, card)
            || self.prints.iter().any(|(_, _, card, def)| {
                let runs = def.iter().flat_map(|def| self.runs(turn, card, def));
                runs.into_iter().any(|run| run.does().moves.iter().any(puts))
            })
    }

    /// Whether this Pokémon may come into play this turn: a Basic, or one that evolves from a
    /// Pokémon that may evolve now (by Rare Candy, a Stage 2 from any of them).
    fn may_come_into_play(&self, turn: &Turn<'a>, card: &Card) -> bool {
        card.is_basic_pokemon()
            || card
                .evolves_from
                .as_deref()
                .is_some_and(|from| turn.evolvable.contains(from))
            || (card.stage.as_deref() == Some("Stage 2") && !turn.evolvable.is_empty())
    }

    /// Whether evolving into this card may let the Active retreat: the Pokémon loses its Special
    /// Conditions and takes the card's Retreat Cost. Any Pokémon that may evolve now counts, since
    /// a switch may make it Active first.
    fn frees_the_active(&self, turn: &Turn<'a>, card: &Card) -> bool {
        turn.evolvable.iter().any(|name| {
            let evolves =
                card.evolves_from.as_deref() == Some(*name) || skips_stage_1(self.cards, card, name);
            let cheaper = |from: &Card| card.retreat.unwrap_or(0) < from.retreat.unwrap_or(0);
            evolves && (turn.stuck || self.cards.named(name).iter().any(|from| cheaper(from)))
        })
    }

    /// Whether a copy in play already gives all this Pokémon could: its Ability is limited to
    /// one a turn by name, and one that hasn't used it is in play.
    fn covered(&self, turn: &Turn<'a>, card: &Card, def: Option<&'static CardDef>) -> bool {
        turn.ready.contains(card.name.as_str())
            && def.is_some_and(|d| match &d.effect {
                CardEffect::Pokemon(p) => p
                    .ability
                    .as_ref()
                    .is_some_and(|a| a.one_per_turn_named.is_some() && a.trigger.is_none()),
                _ => false,
            })
    }

    /// Whether running this script can bring something wanted.
    fn helps(&self, run: &Run, turn: &Turn<'a>, w: &Wants<'a>) -> bool {
        let dead = |c: &Condition| matches!(c, Condition::KnockedOutLastTurn) && !turn.knocked_out;
        if run.script().conditions.iter().any(dead) {
            return false;
        }
        let does = run.does();
        does.moves.iter().any(|m| self.move_helps(m, turn, w))
            || does.changes.iter().any(|c| self.gives(*c, turn, w))
    }

    /// Whether a move brings something wanted: a card to where it is wanted, or one out of the way.
    fn move_helps(&self, m: &Move<'static>, turn: &Turn<'a>, w: &Wants<'a>) -> bool {
        let brings = |set: &BTreeSet<&str>| {
            self.prints
                .iter()
                .any(|(p, _, c, _)| set.contains(p) && m.cards.passes(c) && self.may_be_at(m.from, turn, c))
        };
        let arrives = match m.to {
            At::Hand if m.how == How::Drawn => turn.draws && !w.loose.is_empty(),
            At::Hand => brings(&w.loose),
            At::Active | At::Bench | At::InPlay | At::Evolving => match m.from {
                // Who is Active changes.
                At::Active | At::Bench | At::InPlay => w.active,
                At::Hand
                | At::Deck
                | At::PlaceInDeck
                | At::Discard
                | At::Stack
                | At::Evolving
                | At::Attached(_) => brings(&w.in_play) || (w.bench_count && m.to == At::Bench),
            },
            At::Attached(_) => w.energy || w.active || brings(&w.plays),
            At::Deck | At::PlaceInDeck | At::Discard => self.taken_on(m, turn, w),
            At::Stack => false,
        };
        // A Pokémon out of play leaves a spot on the Bench, or the Active Spot to another.
        let makes_room = m.from == At::InPlay && !in_play(m.to) && !w.in_play.is_empty();
        // A Tool in the way, or one that turns an opponent's effect on.
        let clears = matches!(m.from, At::Attached(_)) && {
            let taken = |p: &&&str| self.cards.of_print(p).is_some_and(|c| m.cards.passes(c));
            self.hampers(&turn.tools.iter().filter(taken).copied().collect(), w)
        };
        let theirs = match in_play(m.from) {
            true => self.hampers(&turn.theirs, w),
            false => w.their_bench && m.to == At::Bench,
        };
        (m.whose.yours() && (arrives || makes_room)) || clears || (m.whose.opponents() && theirs)
    }

    /// Whether a card may be there before the turn ends.
    fn may_be_at(&self, at: At, turn: &Turn<'a>, card: &Card) -> bool {
        match at {
            At::InPlay | At::Stack | At::Evolving | At::Active | At::Bench => {
                turn.stacked.contains(card.name.as_str()) || self.in_play_this_turn(turn, card)
            }
            At::Hand | At::Deck | At::PlaceInDeck | At::Discard | At::Attached(_) => true,
        }
    }

    /// Whether a card put into the deck or the discard pile is worth it: moves that help take a
    /// wanted one on from there, to somewhere it couldn't go from where it was.
    fn taken_on(&self, m: &Move<'static>, turn: &Turn<'a>, w: &Wants<'a>) -> bool {
        if m.from == At::PlaceInDeck && !turn.placed && !self.places {
            return false;
        }
        self.prints.iter().any(|(p, _, c, _)| {
            (w.loose.contains(p) || w.in_play.contains(p))
                && m.cards.passes(c)
                && self.may_be_at(m.from, turn, c)
                && self.goes_on(m.to, m.from, c, turn, w, &mut Vec::new())
        })
    }

    /// Whether moves that help take the card from `at`, through any places it is stored at, to
    /// the hand or into play, when it couldn't get there from `from`.
    fn goes_on(
        &self,
        at: At,
        from: At,
        card: &Card,
        turn: &Turn<'a>,
        w: &Wants<'a>,
        through: &mut Vec<At>,
    ) -> bool {
        let into_deck = |at: At| matches!(at, At::Deck | At::PlaceInDeck);
        through.push(at);
        w.takes.iter().any(|on| {
            let there = on.from == at || (into_deck(on.from) && into_deck(at));
            // Out of a known place the cards only join the others: a draw may then find another
            // card, a search finds the same ones.
            if !there || !on.cards.passes(card) || (from == At::PlaceInDeck && on.how != How::Drawn) {
                return false;
            }
            match on.to {
                At::Hand => from != At::Hand,
                to if in_play(to) => from != At::Hand || !self.may_come_into_play(turn, card),
                to => to != from && !through.contains(&to) && self.goes_on(to, from, card, turn, w, through),
            }
        })
    }

    /// Whether a change made by the player's own card can bring something wanted: to a Retreat
    /// Cost or an attack's (either way), to the Active's Special Conditions, or an Ability gone
    /// that is in the way.
    fn gives(&self, change: Change, turn: &Turn<'a>, w: &Wants<'a>) -> bool {
        match change {
            Change::RetreatCost | Change::SpecialConditions => w.active,
            Change::AttackCost => w.energy,
            Change::NoAbilities => self.hampers(&turn.theirs, w),
            // It only stops plays.
            Change::NoAceSpec => false,
        }
    }

    /// Whether an effect of one of these cards in play may be in the way of something wanted:
    /// it changes a cost, takes Abilities away or stops cards being played.
    fn hampers(&self, prints: &BTreeSet<&'a str>, w: &Wants<'a>) -> bool {
        let in_the_way = |change: &Change| match change {
            Change::RetreatCost => w.active,
            Change::AttackCost => w.energy,
            Change::NoAbilities => !w.in_play.is_empty(),
            Change::NoAceSpec => true,
            // One already there is a fact of the Pokémon, whatever put it.
            Change::SpecialConditions => false,
        };
        self.texts_of(prints)
            .any(|text| text.lasting.iter().any(|l| l.changes.iter().any(in_the_way)))
    }

    /// Whether an opponent's Pokémon in play takes the player's Active's Abilities away
    /// (Midnight Fluttering).
    fn abilities_off(&self, turn: &Turn<'a>) -> bool {
        self.texts_of(&turn.theirs).any(|text| {
            text.lasting.iter().any(|l| {
                l.effect.target.role == Role::OpponentsActive && l.changes.contains(&Change::NoAbilities)
            })
        })
    }

    /// The supported texts of these cards.
    fn texts_of(&self, prints: &BTreeSet<&'a str>) -> impl Iterator<Item = Rc<Text>> {
        prints
            .iter()
            .filter_map(|p| cards::of(p))
            .map(|def| self.text(def))
            .filter(|text| text.supported())
    }

    /// Adds what a script that helps needs: the Pokémon and Stadiums its conditions name, the
    /// cards its costs take, what its draws count, and where the cards it moves come from.
    fn needs(&self, run: &Run, turn: &Turn<'a>, w: &mut Wants<'a>) {
        let does = run.does();
        for needs in &does.needs {
            match needs {
                Needs::Holds(condition) => self.condition_needs(*condition, turn, w),
                Needs::HandSize => w.hand_size = true,
                Needs::Bench(side) => {
                    w.bench_count |= side.yours();
                    w.their_bench |= side.opponents();
                }
            }
        }
        for m in does.moves.iter().filter(|m| m.whose.yours()) {
            // Any card pays an open cost; a cost that asks for a kind wants cards of it.
            let pays = m.from == At::Hand && !in_play(m.to) && !m.cards.is_any();
            let attaches = matches!(m.to, At::Attached(_)) && !in_play(m.from) && (w.energy || w.active);
            if pays || attaches {
                self.want_passing(m.cards, w);
            }
            let stored = matches!(m.from, At::Deck | At::Discard);
            if stored && !w.takes.contains(m) && self.move_helps(m, turn, w) {
                w.takes.push(*m);
            }
        }
    }

    /// Adds what a lasting effect that gives something needs to be in force.
    fn lasting_needs(&self, effect: &ContinuousEffect, turn: &Turn<'a>, w: &mut Wants<'a>) {
        if let Some(condition) = effect.when {
            self.condition_needs(condition, turn, w);
        }
        match effect.holder_is {
            Some(InPlay::Active) => w.active = true,
            Some(InPlay::EnergyAttached) => w.energy = true,
            Some(InPlay::ToolAttached) => {
                for (print, _, card, _) in &self.prints {
                    if card.is_tool() {
                        w.loose.insert(print);
                        w.plays.insert(print);
                    }
                }
            }
            None => {}
        }
    }

    fn want_passing(&self, filter: &Filter, w: &mut Wants<'a>) {
        for (print, _, card, _) in &self.prints {
            if filter.passes(card) {
                w.loose.insert(print);
            }
        }
    }

    /// Adds the cards that make the condition true, none if it is true already: only the
    /// player's own play could undo it.
    fn condition_needs(&self, condition: Condition, turn: &Turn<'a>, w: &mut Wants<'a>) {
        let named = |name: &str| {
            let name = name.to_string();
            self.prints
                .iter()
                .filter(move |(_, _, c, _)| c.name == name)
                .map(|(p, ..)| *p)
        };
        match condition {
            Condition::InPlayNamed { name, bench } => {
                let there = if bench { &turn.benched } else { &turn.in_play };
                if there.contains(name) {
                    return;
                }
                w.loose.extend(named(name));
                w.in_play.extend(named(name));
            }
            Condition::StadiumInPlay(name) => {
                let is = |p: &&str| self.cards.of_print(p).is_some_and(|c| c.name == name);
                if turn.stadium.iter().any(is) {
                    return;
                }
                w.loose.extend(named(name));
                w.plays.extend(named(name));
            }
            Condition::ThisPokemonActive => w.active = true,
            Condition::ThisPokemonHasEnergy(_) => w.energy = true,
            // Nothing the player's cards change before the goal is checked, or what an earlier
            // step of the same effect did.
            Condition::PrizesRemaining { .. }
            | Condition::PrizesAtMost { .. }
            | Condition::KnockedOutLastTurn
            | Condition::DrewCards
            | Condition::PutAnyInDeck
            | Condition::Switched => {}
        }
    }

    /// Whether no card is alike with another: any play may empty the hand, or something not
    /// supported may take any card.
    fn all_apart(&self, turn: &Turn<'a>, w: &Wants<'a>) -> bool {
        w.hand_size || self.runs_unread || self.table_text(&turn.stadium, |text| text.runs_unread)
    }

    /// Whether the text of any of these cards is so.
    fn table_text(&self, prints: &BTreeSet<&'a str>, is: impl Fn(&Text) -> bool) -> bool {
        prints
            .iter()
            .filter_map(|p| cards::of(p))
            .any(|def| is(&self.text(def)))
    }

    /// Whether one of the opponent's Pokémon may be Knocked Out: the Prize cards taken then go
    /// into the hand, whatever they are.
    fn may_take_prizes(&self, turn: &Turn<'a>, runs: &[Run]) -> bool {
        let hp = |prints| self.table_text(prints, |text| text.changes_hp);
        self.fires_knock_out
            || runs.iter().any(|run| run.does().not_known.is_some())
            || (turn.damaged && [&turn.stadium, &turn.tools, &turn.theirs].into_iter().any(hp))
    }

    /// The ignored prints by kind. A play that makes more than one search may take a wanted card
    /// and have room for ignored ones too, which thins the deck for nothing (Hilda finds an
    /// Evolution Pokémon and an Energy), so ignored cards are alike only when the same such
    /// searches find them.
    fn kinds(&self, turn: &Turn<'a>, filters: &[&'static Filter], w: &Wants<'a>) -> Vec<Vec<Print>> {
        if self.all_apart(turn, w) {
            return Vec::new();
        }
        let mut kinds: Vec<(Vec<bool>, Vec<Print>)> = Vec::new();
        for (print, _, card, _) in self.prints.iter().filter(|(p, ..)| !w.loose.contains(p)) {
            let found: Vec<bool> = filters.iter().map(|f| f.passes(card)).collect();
            match kinds.iter_mut().find(|(k, _)| *k == found) {
                Some((_, prints)) => prints.push(print.to_string()),
                None => kinds.push((found, vec![print.to_string()])),
            }
        }
        // One kind's cards are merged; a deck of more kinds than there are classes keeps the
        // rest apart, which only costs time.
        kinds.truncate(super::key::MOST_KINDS);
        kinds.into_iter().map(|(_, prints)| prints).collect()
    }

    /// `Relevant::deck`: the ignored kinds, with the prints that matter but that no search left
    /// finds joining one of the cards no roomy search takes.
    fn deck_kinds(
        &self,
        turn: &Turn<'a>,
        w: &Wants<'a>,
        ignored: &[Vec<Print>],
        roomy: &[&'static Filter],
    ) -> Option<Vec<Vec<Print>>> {
        let runs = self.runs_left(turn, w);
        let moves = || runs.iter().flat_map(|run| &run.does().moves);
        let any_print = self.all_apart(turn, w) || self.may_take_prizes(turn, &runs);
        if any_print || (turn.draws && (turn.drawing || moves().any(draws))) {
            return None;
        }
        let filters: Vec<&Filter> = moves().filter(|m| searches_deck(m)).map(|m| m.cards).collect();
        let found =
            |print: &str, card: &Card| turn.finding.contains(print) || filters.iter().any(|f| f.passes(card));
        let mut lost: Vec<Print> = Vec::new();
        let mut kinds: Vec<Vec<Print>> = Vec::new();
        for kind in ignored {
            // A kind is what the same roomy searches take: one of its cards speaks for all.
            let card = kind.first().and_then(|p| self.cards.of_print(p));
            match card.is_some_and(|c| roomy.iter().any(|f| f.passes(c))) {
                true => kinds.push(kind.clone()),
                false => lost.extend(kind.iter().cloned()),
            }
        }
        let matter = self.prints.iter().filter(|(p, ..)| w.loose.contains(p));
        lost.extend(
            matter
                .filter(|(p, _, c, _)| !found(p, c))
                .map(|(p, ..)| p.to_string()),
        );
        kinds.push(lost);
        Some(kinds)
    }

    /// The scripts that may still run this turn: those of the plays that help, and of the card
    /// being played now.
    fn runs_left(&self, turn: &Turn<'a>, w: &Wants<'a>) -> Vec<Run> {
        let mut out: Vec<Run> = Vec::new();
        for (print, _, card, def) in &self.prints {
            let Some(def) = def else { continue };
            if w.plays.contains(print) {
                out.extend(self.runs(turn, card, def));
            }
            if turn.pending.contains(print)
                && let Some(script) = def.effect.script()
            {
                let text = self.text(def);
                let at = text
                    .scripts
                    .iter()
                    .position(|read| std::ptr::eq(read.script, script));
                out.extend(at.map(|script| Run {
                    text,
                    script,
                    ability: None,
                }));
            }
        }
        out
    }

    /// The filters of the deck searches to the hand that one play makes for more than one card
    /// in all: those of the plays that help, and of the card being played now.
    fn roomy_searches(&self, turn: &Turn<'a>, w: &Wants<'a>) -> Vec<&'static Filter> {
        let mut out: Vec<&'static Filter> = Vec::new();
        for run in self.runs_left(turn, w) {
            let of_deck = |m: &&Move| searches_deck(m) && m.to == At::Hand;
            let moves = run.does().moves.iter().filter(of_deck);
            let searches: Vec<(&'static Filter, u32)> = moves.map(|m| (m.cards, m.most)).collect();
            if searches.iter().fold(0u32, |sum, (_, n)| sum.saturating_add(*n)) < 2 {
                continue;
            }
            for (filter, _) in searches {
                if !out.contains(&filter) {
                    out.push(filter);
                }
            }
        }
        out
    }
}
