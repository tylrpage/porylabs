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
//! loses a line, so odds are too low, never too high. So every effect word, condition and
//! continuous effect is sorted here by name with no catch-all, a new one doesn't compile until
//! it is, and one whose use can't be told is relevant. Whether a play is allowed, and what it
//! does, is the engine's alone (ADR 0009, "the map proposes, the engine decides").
//!
//! Left out, all of which can only lower the odds: cards a Knock Out by an Ability would take
//! from the prizes, and a play whose only gain is a thinner deck.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

use super::{Goal, Place};
use crate::card_data::{Card, Cards, Kind};
use crate::cards::{self, Ability, CardDef, CardEffect, Script};
use crate::engine::{
    Condition, ContinuousEffect, ContinuousKind, Each, Effect, Filter, InPlay, ModifierKind, Restriction,
    Role, Session, Trigger, Whose,
};
use crate::game::action::Zone;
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
    /// Of those, the ones on the Bench.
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
    /// Cards wanted in the discard pile: what an attachment from it takes.
    discarded: Vec<&'static Filter>,
}

impl Wants<'_> {
    fn size(&self) -> [usize; 8] {
        [
            self.loose.len(),
            self.in_play.len(),
            self.plays.len(),
            self.active as usize,
            self.energy as usize,
            self.hand_size as usize,
            self.bench_count as usize,
            self.discarded.len(),
        ]
    }
}

pub(super) struct Relevance<'a> {
    cards: &'a Cards,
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

/// An effect and every effect inside it.
fn with_inner<'e>(effect: &'e Effect, out: &mut Vec<&'e Effect>) {
    out.push(effect);
    match effect {
        Effect::When { then, .. } => with_inner(then, out),
        Effect::FlipCoin { heads: Some(heads) } => with_inner(heads, out),
        Effect::Modes(modes) => modes.iter().flatten().for_each(|e| with_inner(e, out)),
        _ => {}
    }
}

/// Whether the player draws by it.
fn draws_cards(effect: &Effect) -> bool {
    matches!(
        effect,
        Effect::Draw { .. } | Effect::DrawUntil { .. } | Effect::DrawFor { .. }
    )
}

/// Every effect of a script, its costs first.
fn effects(script: &Script) -> Vec<&Effect> {
    let mut out = Vec::new();
    for effect in script.costs.iter().chain(&script.steps) {
        with_inner(effect, &mut out);
    }
    out
}

/// The ways a card's effect runs in the player's turn.
struct Run {
    script: &'static Script,
    ability: Option<&'static Ability>,
}

impl<'a> Relevance<'a> {
    /// `prints`: the player's cards, by print, with how many of each.
    pub(super) fn new(
        cards: &'a Cards,
        goal: &'a Goal,
        player: Player,
        prints: impl IntoIterator<Item = (&'a str, u32)>,
    ) -> Relevance<'a> {
        let prints = prints
            .into_iter()
            .filter_map(|(p, n)| cards.of_print(p).map(|c| (p, n, c, cards::of(&c.id))))
            .collect();
        Relevance {
            cards,
            goal,
            player,
            prints,
            known: RefCell::default(),
        }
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
        let deck_search = |e: &Effect, c: &Card| matches!(e, Effect::Search { from: Zone::Deck, filter, .. } if filter.passes(c));
        let mut ahead = Vec::new();
        s.effects_ahead().for_each(|e| with_inner(e, &mut ahead));
        Turn {
            draws,
            drawing: ahead.iter().any(|e| draws_cards(e)),
            finding: self
                .prints
                .iter()
                .filter(|(_, _, c, _)| ahead.iter().any(|e| deck_search(e, c)))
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
        let ignored = self.kinds(&roomy, &w);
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
        let Some(def) = def else { return };
        for run in self.runs(turn, card, def) {
            if !self.helps(run.script, turn, w) {
                continue;
            }
            self.needs(run.script, turn, w);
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
        for effect in &def.continuous {
            if self.gives(effect, w) {
                self.lasting_needs(effect, turn, w);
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

    /// The scripts of this card that can still run this turn.
    fn runs(&self, turn: &Turn<'a>, card: &Card, def: &'static CardDef) -> Vec<Run> {
        let plain = |script| Run {
            script,
            ability: None,
        };
        let mut out = Vec::new();
        match &def.effect {
            CardEffect::Item(script) => out.push(plain(script)),
            CardEffect::Supporter(script) if !turn.supporter => out.push(plain(script)),
            CardEffect::Energy(energy) if !turn.energy => {
                out.extend(energy.on_attach.iter().map(|t| plain(&t.script)));
            }
            CardEffect::Supporter(_) | CardEffect::Energy(_) | CardEffect::Tool | CardEffect::Stadium => {}
            CardEffect::Pokemon(pokemon) => {
                if let Some(ability) = &pokemon.ability
                    && self.ability_left(turn, card, ability)
                {
                    out.push(Run {
                        script: &ability.script,
                        ability: Some(ability),
                    });
                }
            }
        }
        out.extend(def.stadium_use.iter().map(plain));
        out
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
        let puts = |e: &Effect| matches!(e, Effect::Search { to: Zone::Bench | Zone::Active, filter, .. } if filter.passes(card));
        turn.in_play.contains(card.name.as_str())
            || self.may_come_into_play(turn, card)
            || self.prints.iter().any(|(_, _, card, def)| {
                let scripts = def.iter().flat_map(|def| self.runs(turn, card, def));
                scripts.flat_map(|run| effects(run.script)).any(puts)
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
    fn helps(&self, script: &'static Script, turn: &Turn<'a>, w: &Wants<'a>) -> bool {
        let dead = |c: &Condition| matches!(c, Condition::KnockedOutLastTurn) && !turn.knocked_out;
        if script.conditions.iter().any(dead) {
            return false;
        }
        effects(script).into_iter().any(|e| self.effect_helps(e, turn, w))
    }

    /// Whether any of the player's cards passes the filter and is in the set.
    fn finds(&self, filter: &Filter, set: &BTreeSet<&str>) -> bool {
        self.prints
            .iter()
            .any(|(p, _, c, _)| set.contains(p) && filter.passes(c))
    }

    fn effect_helps(&self, effect: &'static Effect, turn: &Turn<'a>, w: &Wants<'a>) -> bool {
        match effect {
            Effect::Draw { .. } | Effect::DrawUntil { .. } | Effect::DrawFor { .. } => {
                turn.draws && !w.loose.is_empty()
            }
            Effect::Search { filter, to, .. } => match to {
                Zone::Bench | Zone::Active => self.finds(filter, &w.in_play) || w.bench_count,
                // Into the hand, back into the deck, or anywhere else it can be used from.
                _ => self.finds(filter, &w.loose),
            },
            Effect::Discard { filter, .. } => {
                let both = |f: &&Filter| {
                    self.prints
                        .iter()
                        .any(|(_, _, c, _)| f.passes(c) && filter.passes(c))
                };
                w.discarded.iter().any(both)
            }
            Effect::SwitchActive { whose, .. } => match whose {
                Whose::Yours => w.active,
                Whose::Opponents => self.hampers(&turn.theirs, w),
            },
            Effect::EvolveSkippingStage1 => self
                .prints
                .iter()
                .any(|(p, _, c, _)| w.in_play.contains(p) && c.stage.as_deref() == Some("Stage 2")),
            Effect::Attach { .. } | Effect::MoveAttached { .. } => w.energy || w.active,
            // It leaves the Bench: a spot for a Pokémon wanted in play. Its cards go back to
            // the deck, where a draw may find one that is wanted.
            Effect::ShuffleThisPokemonIntoDeck => !w.in_play.is_empty(),
            // The Evolution cards it puts into the hand.
            Effect::Devolve { filter } => self.finds(filter, &w.loose),
            // A Tool in the way, or one that turns an opponent's effect on.
            Effect::DiscardTools { .. } => self.hampers(&turn.tools, w) || self.hampers(&turn.theirs, w),
            Effect::ThisTurn(effect) => self.gives(effect, w),
            Effect::Unclassified => true,
            // Read by what is inside them.
            Effect::When { .. } | Effect::FlipCoin { .. } | Effect::Modes(_) => false,
            // The hand goes into the deck: worth it only for the draw that follows.
            Effect::ShuffleHandIntoDeck { .. } | Effect::HandToDeckBottom { .. } | Effect::ShuffleDeck => {
                false
            }
            // Nothing of the player's moves (left out: a Knock Out's Prize cards).
            Effect::OpponentDraws { .. }
            | Effect::SpecialCondition { .. }
            | Effect::Counters { .. }
            | Effect::MoveCounters { .. } => false,
            // An attack's own: the goal is checked before the attack.
            Effect::Lockout(_)
            | Effect::Lasting(_)
            | Effect::SelfDamage { .. }
            | Effect::AttackDamage { .. } => false,
        }
    }

    /// Whether a continuous effect of the player's own card can bring something wanted: a
    /// change to a Retreat Cost or an attack's (either way), a condition off the Active.
    fn gives(&self, effect: &ContinuousEffect, w: &Wants<'a>) -> bool {
        match &effect.kind {
            ContinuousKind::Modifier(m) => self.changes_costs(m, w),
            ContinuousKind::Restriction(r) => match r {
                Restriction::NoSpecialConditions => w.active,
                // They only stop plays.
                Restriction::NoAbilities { .. }
                | Restriction::NoKnockOutItselfAbilities
                | Restriction::NoAceSpec => false,
            },
        }
    }

    fn changes_costs(&self, modifier: &ModifierKind, w: &Wants<'a>) -> bool {
        match modifier {
            ModifierKind::RetreatCost(_) => w.active,
            ModifierKind::AttackCost(_) => w.energy,
            ModifierKind::DamageDone(_)
            | ModifierKind::DamageTaken(_)
            | ModifierKind::Prevent(_)
            | ModifierKind::Hp(_)
            | ModifierKind::Weakness(_)
            | ModifierKind::Resistance(_)
            | ModifierKind::PrizeCards(_)
            | ModifierKind::SecondAttack => false,
        }
    }

    /// Whether an effect of one of these cards in play may be in the way of something wanted:
    /// it changes a cost, takes Abilities away or stops cards being played.
    fn hampers(&self, prints: &BTreeSet<&'a str>, w: &Wants<'a>) -> bool {
        self.effects_of(prints).any(|e| match &e.kind {
            ContinuousKind::Modifier(m) => self.changes_costs(m, w),
            ContinuousKind::Restriction(r) => match r {
                Restriction::NoAbilities { .. } | Restriction::NoKnockOutItselfAbilities => {
                    !w.in_play.is_empty()
                }
                Restriction::NoAceSpec => true,
                Restriction::NoSpecialConditions => false,
            },
        })
    }

    /// Whether an opponent's Pokémon in play takes the player's Active's Abilities away
    /// (Midnight Fluttering).
    fn abilities_off(&self, turn: &Turn<'a>) -> bool {
        self.effects_of(&turn.theirs).any(|e| {
            e.target.role == Role::OpponentsActive
                && matches!(
                    &e.kind,
                    ContinuousKind::Restriction(
                        Restriction::NoAbilities { .. } | Restriction::NoKnockOutItselfAbilities
                    )
                )
        })
    }

    fn effects_of(&self, prints: &BTreeSet<&'a str>) -> impl Iterator<Item = &'static ContinuousEffect> {
        prints
            .iter()
            .filter_map(|p| cards::of(p))
            .flat_map(|d| &d.continuous)
    }

    /// Adds what a script that helps needs: the Pokémon and Stadiums its conditions name, the
    /// cards its costs take, what its draws count.
    fn needs(&self, script: &'static Script, turn: &Turn<'a>, w: &mut Wants<'a>) {
        for condition in &script.conditions {
            self.condition_needs(*condition, turn, w);
        }
        for effect in effects(script) {
            match effect {
                Effect::When { condition, .. }
                | Effect::Draw {
                    instead: Some((condition, _)),
                    ..
                } => self.condition_needs(*condition, turn, w),
                // Any card pays an open cost; a cost that asks for a kind wants cards of it.
                Effect::Discard { filter, .. } if !filter.is_any() => self.want_passing(filter, w),
                Effect::DrawUntil { .. } => w.hand_size = true,
                Effect::DrawFor { each, .. } => match each {
                    Each::Benched(Whose::Yours) => w.bench_count = true,
                    Each::Benched(Whose::Opponents) | Each::Discarded => {}
                },
                Effect::Attach { from, filter, .. } if w.energy || w.active => {
                    self.want_passing(filter, w);
                    if *from == Zone::Discard && !w.discarded.contains(&filter) {
                        w.discarded.push(filter);
                    }
                }
                _ => {}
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

    /// The ignored prints by kind. A play that makes more than one search may take a wanted card
    /// and have room for ignored ones too, which thins the deck for nothing (Hilda finds an
    /// Evolution Pokémon and an Energy), so ignored cards are alike only when the same such
    /// searches find them.
    fn kinds(&self, filters: &[&'static Filter], w: &Wants<'a>) -> Vec<Vec<Print>> {
        // Any play may empty the hand: no card is alike with another.
        if w.hand_size {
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
        let scripts = self.scripts_left(turn, w);
        let steps = || scripts.iter().flat_map(|script| effects(script));
        if w.hand_size || (turn.draws && (turn.drawing || steps().any(draws_cards))) {
            return None;
        }
        let filters: Vec<&Filter> = steps()
            .filter_map(|e| match e {
                Effect::Search {
                    from: Zone::Deck,
                    filter,
                    ..
                } => Some(filter),
                _ => None,
            })
            .collect();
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
    fn scripts_left(&self, turn: &Turn<'a>, w: &Wants<'a>) -> Vec<&'static Script> {
        let mut out: Vec<&'static Script> = Vec::new();
        for (print, _, card, def) in &self.prints {
            let Some(def) = def else { continue };
            if w.plays.contains(print) {
                out.extend(self.runs(turn, card, def).iter().map(|run| run.script));
            }
            if turn.pending.contains(print) {
                out.extend(def.effect.script());
            }
        }
        out
    }

    /// The filters of the deck searches to the hand that one play makes for more than one card
    /// in all: those of the plays that help, and of the card being played now.
    fn roomy_searches(&self, turn: &Turn<'a>, w: &Wants<'a>) -> Vec<&'static Filter> {
        let mut out: Vec<&'static Filter> = Vec::new();
        for script in self.scripts_left(turn, w) {
            let searches: Vec<(&'static Filter, u32)> = effects(script)
                .into_iter()
                .filter_map(|e| match e {
                    Effect::Search {
                        from: Zone::Deck,
                        to: Zone::Hand,
                        filter,
                        count,
                        ..
                    } => Some((filter, count.max)),
                    _ => None,
                })
                .collect();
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
