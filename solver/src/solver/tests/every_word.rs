//! Every card word on small boards, against a search that reads no description (#269): each
//! card file's card starts in every zone it can be in, and one board for every kind of move
//! that can bring it from there. The seam is the forward search's odds, against the **plain
//! reference**: the exhaustive search with only the speed-ups that read the engine's position
//! and nothing of what a card does. Lower odds pass only when they are lower by thinning, or by a text
//! the forward search named as not supported: `by_thinning.rs` decides it on the engine, playing
//! neither.
//!
//! The boards are made from the card files' own fields, read here apart from `describe.rs`, so
//! a wrong description can't choose a board that hides it. A new card joins by itself. A new
//! word does too; that some board's odds fall without each part of it is `every_part.rs`'s to say.
//! Where a card can't be, or no card file moves it from, `left_out` works out with the reason.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{LazyLock, Mutex};

use super::board_filter::{again, by_hand};
use super::can_attack::can_attack;
use super::described::in_play;
use super::every_pair::{STEPS, Tried, some_line, uses};
use super::inert::{SOLROCK, SWITCH, contents};
use super::*;
use crate::card_data::{Card, Kind};
use crate::cards::dsl::UsedFrom;
use crate::cards::testing::{with_action, with_action_and_changes};
use crate::cards::{self, BenchTrigger, CardDef, CardEffect, Script};
use crate::engine::continuous::{DURING_NEXT_TURN, Role};
use crate::engine::{
    AttachAmong, AttachFrom, BenchedPokemon, Command, Condition, ContinuousEffect, ContinuousKind, Effect,
    Filter, Leaving, LeavingFrom, LookTo, ModifierKind, Outcome, Pause, Rest, Share, Trigger, Whose,
    skips_stage_1,
};
use crate::game::action::{ActionKind, ChangeKind, ConditionKind, DeckPos, Loc, NewCard, Zone};
use crate::game::{Id, Player, Print};
use crate::solver::by_thinning::without_thinning_or;
use crate::solver::forward::{Found, NotSupported, With, forward_with};
use crate::solver::{Expand, Place, Question, SolveError, Thinning, odds_with_known_cards};

const ABRA: &str = "MEG-54";
const MIST: &str = "TEF-161"; // Special Energy: nothing of it matters on the player's turn
const PSYCHIC: &str = "MEE-5";
const YVELTAL: &str = "MEG-88"; // its first attack: the Defending Pokémon can't retreat
const BOSS_S_ORDERS: &str = "ASC-183";
/// A Stage 2 that evolves from nothing, and has no text: it fills the deck, the prizes and the hand.
const FILLER: &str = crate::cards::testing::FILLER_STAGE_2;

const BENCH_TO_DRAW: &str = "the Bench to draw";

/// Tried first, in order, for a card that passes a filter.
const USUAL: [&str; 7] = [SOLROCK, MAKUHITA, FIGHTING, PSYCHIC, ABRA, HARIYAMA, POKE_PAD];

/// The most positions of the plain reference's search of one question.
///
/// Until Secret Box had a card file, 60,000 did for every board. Its boards take more: it discards any
/// 3 cards and then searches 4 times, and the plain reference tries every way. 4 questions of the
/// boards of one card and 58 of the boards of two went past 60,000, all with Secret Box (2026-12-22).
pub(super) const MOST: u64 = 600_000;

/// The most boards a test of the suite asks questions of, evenly spread: a number, not a share, so that the
/// suite takes no longer as card files are added. Which boards that picks moves with their number. When the
/// ones picked have too many questions too big to ask (`assert_right`), another number close by does: 65 did
/// until #323 added boards, where 75 of 687 questions were too big and 68 may be; 64, 66 and 68 all passed.
pub(super) const BOARDS_IN_SUITE: usize = 66;

/// The same for the boards whose prizes the player doesn't know, whose questions take longer.
const UNKNOWN_IN_SUITE: usize = 12;

/// The most positions of a question's search with every speed-up off.
const MOST_ALL_OFF: u64 = 2_000;

/// The most positions in the suite, which leaves the bigger questions to the full run.
pub(super) const MOST_IN_SUITE: u64 = 2_000;

/// The plain reference: a position met before is looked up, copies of a card are tried once
/// and plays that don't touch each other in one order. All three are read off the engine's
/// position; no speed-up that says what a card does is on.
pub(super) const PLAIN: SpeedUps = SpeedUps {
    transpositions: true,
    copies_collapse: true,
    order_pruning: true,
    ..SpeedUps::NONE
};

// ---- what the card files say ----------------------------------------------------------------

pub(super) fn card_of(print: &str) -> &'static Card {
    cards().of_print(print).unwrap_or_else(|| panic!("{print}"))
}

/// Kept: the boards ask for them many times each.
pub(super) fn every_card() -> impl Iterator<Item = &'static Card> {
    static ALL: LazyLock<Vec<&'static Card>> = LazyLock::new(|| {
        let all = cards().iter();
        all.filter(|c| cards().of_print(&c.id).is_some()).collect()
    });
    ALL.iter().copied()
}

/// Every card file. `cards::defs` makes them anew each time.
pub(super) fn defs() -> impl Iterator<Item = &'static CardDef> {
    static ALL: LazyLock<Vec<&'static CardDef>> = LazyLock::new(|| {
        let all = cards::defs().into_iter();
        all.map(|d| cards::of(d.print).unwrap()).collect()
    });
    ALL.iter().copied()
}

/// Each script the player may run this turn, with what sets it off.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Used {
    FromHand,
    /// An Ability used from play.
    InPlay,
    /// Played from the hand to the Bench, or to evolve.
    Played,
    Attached,
    Stadium,
}

pub(super) fn scripts(def: &CardDef) -> Vec<(Used, &Script)> {
    let mut out = Vec::new();
    match &def.effect {
        CardEffect::Item(s) | CardEffect::Supporter(s) => out.push((Used::FromHand, s)),
        CardEffect::Pokemon(p) => out.extend(p.ability.iter().map(|a| {
            let used = match (&a.trigger, a.used_from) {
                (None, UsedFrom::InPlay) => Used::InPlay,
                (None, UsedFrom::Hand) => Used::FromHand,
                (Some(Trigger::PutOntoBench(_) | Trigger::PlayedFromHandToEvolve), _) => Used::Played,
            };
            (used, &a.script)
        })),
        CardEffect::Energy(e) => out.extend(e.on_attach.iter().map(|t| (Used::Attached, &t.script))),
        CardEffect::Tool | CardEffect::Stadium => {}
    }
    out.extend(def.stadium_use.iter().map(|s| (Used::Stadium, s)));
    out
}

/// Whether it is a Pokémon whose Ability is used from the hand.
fn used_from_hand(print: &str) -> bool {
    let effect = cards::of(print).map(|def| &def.effect);
    matches!(effect, Some(CardEffect::Pokemon(p)) if p.ability.as_ref().is_some_and(|a| a.used_from == UsedFrom::Hand))
}

/// A script's effects, those inside others too.
pub(super) fn effects(script: &Script) -> Vec<&Effect> {
    fn walk<'a>(e: &'a Effect, out: &mut Vec<&'a Effect>) {
        out.push(e);
        // Those of a choice the player may leave too, which `inner` leaves out for the line rules.
        let offered = match e {
            Effect::Modes { modes, may: Some(_) } => modes.iter().flatten().collect(),
            _ => e.inner(),
        };
        for inner in offered {
            walk(inner, out);
        }
    }
    let mut out = Vec::new();
    script
        .costs
        .iter()
        .chain(&script.steps)
        .for_each(|e| walk(e, &mut out));
    out
}

/// A place a card moves from or to.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) enum Spot {
    Hand,
    Deck,
    DeckTop,
    DeckBottom,
    Discard,
    Active,
    Bench,
    /// On top of a Pokémon it evolved.
    Stack,
    Attached,
    Stadium,
    Prizes,
    /// The opponent's Active, for an effect on the other side (`every_pair.rs`).
    Opponents,
}

const SPOTS: [Spot; 11] = [
    Spot::Hand,
    Spot::Deck,
    Spot::DeckTop,
    Spot::DeckBottom,
    Spot::Discard,
    Spot::Active,
    Spot::Bench,
    Spot::Stack,
    Spot::Attached,
    Spot::Stadium,
    Spot::Prizes,
];

fn attached_from(from: AttachFrom) -> Spot {
    match from {
        AttachFrom::Zone(zone) => spot(zone),
        AttachFrom::AnotherPokemon => Spot::Attached,
    }
}

/// Where the boards have the zone's cards. A place they have none fails: no card is left out unseen.
fn spot(zone: Zone) -> Spot {
    match zone {
        Zone::Hand => Spot::Hand,
        Zone::Deck => Spot::Deck,
        Zone::DeckTop => Spot::DeckTop,
        Zone::DeckBottom => Spot::DeckBottom,
        Zone::Discard => Spot::Discard,
        Zone::Active => Spot::Active,
        Zone::Bench => Spot::Bench,
        Zone::Prizes => Spot::Prizes,
        Zone::Stadium => Spot::Stadium,
        Zone::Attached { .. } => Spot::Attached,
        Zone::Stack { .. } => Spot::Stack,
        Zone::LostZone | Zone::Pending => panic!("no board has a card in {zone:?}: put some there"),
    }
}

/// How the cards moved are settled.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) enum By {
    Choice,
    /// Whichever come off the deck, or a hand that is shuffled into it.
    Chance,
    /// A look at the top cards: those it takes, and the others.
    Look,
}

impl By {
    fn said(self) -> &'static str {
        match self {
            By::Choice => "",
            By::Chance => " (by chance)",
            By::Look => " (a look)",
        }
    }
}

/// A kind of move of an effect: from where, to where, and how the cards are settled.
pub(super) type Kinds = (Spot, Spot, By);

/// The player's cards an effect moves, by kind, each with which cards it may take.
pub(super) fn moves(e: &Effect) -> Vec<(Kinds, Filter)> {
    let any = Filter::any;
    match e {
        Effect::Discard { from, filter, .. } => {
            vec![((spot(*from), Spot::Discard, By::Choice), filter.clone())]
        }
        Effect::Search { from, filter, to, .. } => {
            vec![((spot(*from), spot(*to), By::Choice), filter.clone())]
        }
        // The cards seen are the deck's by chance; the ones not taken go to the bottom or the discard pile.
        Effect::Look { filter, to, rest, .. } => {
            let to = match to {
                LookTo::Zone(to) => spot(*to),
                LookTo::Pokemon(_) => Spot::Attached,
            };
            let others = match rest {
                Rest::ShuffledIn => None,
                Rest::OnTheBottom => Some(Spot::DeckBottom),
                Rest::Discarded => Some(Spot::Discard),
            };
            std::iter::once(((Spot::Deck, to, By::Look), filter.clone()))
                .chain(others.map(|to| ((Spot::Deck, to, By::Look), any())))
                .collect()
        }
        Effect::Draw { .. } | Effect::DrawUntil { .. } | Effect::DrawFor { .. } => {
            vec![((Spot::Deck, Spot::Hand, By::Chance), any())]
        }
        Effect::ShuffleHandIntoDeck { .. } => vec![((Spot::Hand, Spot::Deck, By::Chance), any())],
        Effect::SwitchActive {
            whose: Whose::Yours,
            filter,
            active,
        } => vec![
            ((Spot::Bench, Spot::Active, By::Choice), filter.clone()),
            ((Spot::Active, Spot::Bench, By::Choice), active.clone()),
        ],
        Effect::EvolveSkippingStage1 => vec![(
            (Spot::Hand, Spot::Stack, By::Choice),
            crate::cards::dsl::pokemon().of_stage(crate::engine::Stage::Stage2),
        )],
        Effect::EvolveFromDeck { filter } => {
            let mut evolved = filter.clone();
            evolved.all.extend(crate::cards::dsl::evolution_pokemon().all);
            vec![((Spot::Deck, Spot::Stack, By::Choice), evolved)]
        }
        Effect::Attach {
            from,
            filter,
            to_hand,
            ..
        } => {
            let kept = (*to_hand > 0).then_some(Spot::Hand);
            let from = attached_from(*from);
            let to = std::iter::once(Spot::Attached).chain(kept);
            to.map(|to| ((from, to, By::Choice), filter.clone())).collect()
        }
        Effect::Devolve { filter } => vec![((Spot::Stack, Spot::Hand, By::Choice), filter.clone())],
        Effect::Leave { what, to } => {
            let to = spot(*to);
            // The Pokémon chosen itself, from either place; "this Pokémon" is the card's own.
            let on = |from: &LeavingFrom| match from {
                LeavingFrom::ThisPokemon => Some(Vec::new()),
                LeavingFrom::Of(w) if w.among.whose == Some(Whose::Opponents) => None,
                LeavingFrom::Of(w) => Some(
                    [(Zone::Active, Spot::Active), (Zone::Bench, Spot::Bench)]
                        .into_iter()
                        .filter(|(zone, _)| w.among.only.is_none_or(|only| only == *zone))
                        .map(|(_, from)| ((from, to, By::Choice), w.filter.clone()))
                        .collect(),
                ),
            };
            match what {
                Leaving::Attached { filter, from, .. } => on(from)
                    .map(|_| ((Spot::Attached, to, By::Choice), filter.clone()))
                    .into_iter()
                    .collect(),
                // With every card on it.
                Leaving::Pokemon(from) => match on(from) {
                    Some(pokemon) => [pokemon, vec![((Spot::Attached, to, By::Choice), any())]].concat(),
                    None => Vec::new(),
                },
                Leaving::Stadium => vec![((Spot::Stadium, to, By::Choice), any())],
            }
        }
        Effect::HandToDeckBottom { whose: Whose::Yours } => {
            vec![((Spot::Hand, Spot::Deck, By::Choice), any())]
        }
        // Only the card whose text it is: it brings no other card of a board.
        Effect::BenchThis => Vec::new(),
        // No card of the player's moves. No catch-all: a new effect says which it is.
        Effect::HandToDeckBottom { .. }
        | Effect::SwitchActive { .. }
        | Effect::OpponentDraws { .. }
        | Effect::ShuffleDeck
        | Effect::SpecialCondition { .. }
        | Effect::Lockout(_)
        | Effect::ThisTurn(_)
        | Effect::Lasting(_)
        | Effect::SelfDamage { .. }
        | Effect::AttackDamage { .. }
        | Effect::Damage { .. }
        | Effect::Counters { .. }
        | Effect::MoveCounters { .. }
        | Effect::Unclassified => Vec::new(),
        // The effects inside are asked on their own (`effects`).
        Effect::When { .. } | Effect::FlipCoin { .. } | Effect::Modes { .. } => Vec::new(),
    }
}

/// What a card's own text asks for on a board, to do something.
#[derive(Default)]
pub(super) struct Wants {
    /// Cards that pass, in these places.
    at: Vec<(Spot, Filter)>,
    /// A Pokémon that passes in play.
    in_play: Vec<Filter>,
    /// Pokémon it gives one card each, more than one of them.
    each_gets: Vec<Filter>,
    /// The most Energy it attaches.
    attaches: u32,
    /// Two cards one search of the deck finds together; whether they must be of different types.
    found_together: Vec<(Filter, bool)>,
    pub(super) stadium: Option<&'static str>,
    /// The Supporter that has to be played first.
    pub(super) supporter: Option<Filter>,
    energy: Option<crate::engine::Type>,
    their_prizes: Option<u32>,
    /// One of the player's Pokémon that passes, Knocked Out last turn.
    knocked_out: Option<Filter>,
    skips_stage_1: bool,
    /// Something to take off or put right: a Tool that raises a Retreat Cost.
    tool: bool,
    /// What it may discard from the opponent's Pokémon: a card of each kind that passes.
    theirs: Vec<&'static str>,
    /// A Stadium in play to take away.
    takes_stadium: bool,
    /// Damage counters on one of the player's Pokémon.
    counters: bool,
    /// A Pokémon that may evolve early: the one whose text it is, or one that passes the first, into
    /// a card that passes the second.
    evolves_early: Vec<(Option<Filter>, Filter)>,
    /// While it is the Active: a card to make it so.
    early_while_active: bool,
    /// A card to find in the deck that evolves a Pokémon in play.
    evolves_from_deck: Vec<Filter>,
    /// What the opponent's Active has to be.
    their_active: Option<Filter>,
}

impl Wants {
    /// A Basic, and a card it evolves into that this card makes free to retreat, or cheaper, and not the
    /// Basic: neither is cheaper as printed.
    fn cheaper_once_evolved(def: &CardDef) -> Option<(&'static str, &'static str)> {
        let less =
            |e: &&ContinuousEffect| matches!(e.kind, ContinuousKind::Modifier(ModifierKind::RetreatCost(_)));
        def.continuous.iter().filter(less).find_map(|e| {
            let filter = e.condition.as_ref().or(e.target.filter.as_ref())?;
            every_card().find_map(|c| {
                let basic = card_of(named(c.evolves_from.as_ref().filter(|_| filter.passes(c))?));
                let so = basic.stage.as_deref() == Some("Basic")
                    && !filter.passes(basic)
                    && c.abilities.is_empty()
                    && basic.retreat.unwrap_or(0) > 1
                    && c.retreat >= basic.retreat;
                so.then_some((basic.id.as_str(), c.id.as_str()))
            })
        })
    }

    pub(super) fn takes_from_theirs(&self) -> bool {
        !self.theirs.is_empty()
    }

    fn condition(&mut self, c: &Condition) {
        match *c {
            Condition::InPlay { ref filter, .. } => self.in_play.push(filter.clone()),
            Condition::MorePrizes => self.their_prizes = Some(5),
            Condition::StadiumInPlay(name) => self.stadium = Some(name),
            Condition::OpponentsActive(ref filter) => self.their_active = Some(filter.clone()),
            Condition::ThisPokemonHasEnergy(t) => self.energy = Some(t),
            Condition::PrizesAtMost {
                whose: Whose::Opponents,
                n,
            }
            | Condition::PrizesRemaining {
                whose: Whose::Opponents,
                n,
            } => self.their_prizes = Some(n),
            Condition::KnockedOutLastTurn(ref filter) => self.knocked_out = Some(filter.clone()),
            Condition::SupporterPlayed(ref filter) => {
                self.at.push((Spot::Hand, filter.clone()));
                self.supporter = Some(filter.clone());
            }
            // What an earlier step or the start of the turn already settles, or the board has.
            Condition::PrizesAtMost { .. }
            | Condition::PrizesRemaining { .. }
            | Condition::DrewCards
            | Condition::PutAnyInDeck
            | Condition::ThisPokemonActive
            // `every_pair.rs` has boards where the Active may get one.
            | Condition::AttachedToActive
            | Condition::Switched => {}
        }
    }

    fn lasting(&mut self, e: &ContinuousEffect) {
        e.when.iter().for_each(|c| self.condition(c));
        if let ContinuousKind::Modifier(ModifierKind::EvolveEarly(early)) = &e.kind {
            let any = crate::cards::dsl::pokemon;
            let which = (e.target.role != Role::Holder).then(|| e.target.filter.clone().unwrap_or_else(any));
            self.evolves_early
                .push((which, early.into.clone().unwrap_or_else(any)));
            self.early_while_active = e.holder_is == Some(crate::engine::InPlay::Active);
            return;
        }
        self.at
            .extend(e.condition.iter().map(|f| (Spot::Active, f.clone())));
        if e.target.role == Role::YourBenched {
            let which = e.target.filter.clone().unwrap_or_else(crate::cards::dsl::pokemon);
            self.at.push((Spot::Bench, which));
        }
        if matches!(e.target.role, Role::YourPokemon | Role::EachPokemonInPlay) {
            self.at
                .extend(e.target.filter.iter().map(|f| (Spot::Active, f.clone())));
        }
    }

    pub(super) fn of(def: &CardDef) -> Wants {
        let mut out = Wants::default();
        def.continuous.iter().for_each(|e| out.lasting(e));
        if let CardEffect::Energy(e) = &def.effect {
            let onto = e.on_attach.iter().filter_map(|t| t.onto.clone());
            out.at.extend(onto.map(|f| (Spot::Bench, f)));
        }
        // A Pokémon to put onto the Bench it watches.
        if let Some(BenchTrigger { on, .. }) = &def.when_benched {
            let BenchedPokemon::Passing(filter) = &on.which else {
                unreachable!("a card in play watches for others")
            };
            out.at.push((Spot::Hand, filter.clone()));
        }
        for (_, script) in scripts(def) {
            script.conditions.iter().for_each(|c| out.condition(c));
            for e in effects(script) {
                if let Effect::EvolveFromDeck { filter } = e {
                    out.evolves_from_deck.push(filter.clone());
                    continue;
                }
                let from = moves(e).into_iter().map(|((from, ..), filter)| (from, filter));
                out.at.extend(from.filter(|(_, f)| !f.is_any()));
                match e {
                    Effect::When { condition, .. } => out.condition(condition),
                    Effect::ThisTurn(e) => out.lasting(e),
                    Effect::Attach {
                        from,
                        filter,
                        count,
                        to,
                        different_types,
                        to_hand: _,
                        reveal: _,
                    } => {
                        out.at.push((Spot::Bench, to.filter.clone()));
                        if *from == AttachFrom::Zone(Zone::Deck) && count.max > 1 {
                            out.found_together.push((filter.clone(), *different_types));
                        }
                        // With more than one to take, there are two.
                        let another = (count.max > 1).then(|| attached_from(*from));
                        out.at.extend(another.map(|from| (from, filter.clone())));
                        out.attaches = out.attaches.max(count.max);
                        if to.share == Share::OneEach {
                            out.each_gets.push(to.filter.clone());
                        }
                    }
                    Effect::Look {
                        filter,
                        take,
                        to: LookTo::Pokemon(to),
                        ..
                    } => {
                        // "To this Pokémon": the card's own.
                        if to.among != AttachAmong::ThisPokemon {
                            out.at.push((Spot::Bench, to.filter.clone()));
                        }
                        if take.max > 1 {
                            out.found_together.push((filter.clone(), false));
                        }
                        if to.share == Share::OneEach {
                            out.each_gets.push(to.filter.clone());
                        }
                    }
                    Effect::EvolveSkippingStage1 => out.skips_stage_1 = true,
                    Effect::Leave { what, .. } => match what {
                        Leaving::Attached {
                            filter,
                            from: LeavingFrom::ThisPokemon,
                            ..
                        } => out.at.push((Spot::Hand, filter.clone())),
                        Leaving::Attached {
                            filter,
                            from: LeavingFrom::Of(which),
                            ..
                        } => {
                            if which.among.whose == Some(Whose::Opponents) {
                                let there = [GUARD_TOOL, MIST].into_iter();
                                out.theirs.extend(there.filter(|p| filter.passes(card_of(p))));
                            } else {
                                out.tool = filter.passes(card_of(HEAVY_TOOL));
                            }
                        }
                        Leaving::Stadium => out.takes_stadium = true,
                        Leaving::Pokemon(_) => {}
                    },
                    Effect::MoveCounters { .. } => out.counters = true,
                    _ => {}
                }
            }
        }
        out
    }
}

/// A card that passes: a usual one, else one with a card file, else any, of none of the names in `but`.
pub(super) fn passing(filter: &Filter, but: &[&str]) -> Option<&'static str> {
    let usual = USUAL.iter().copied();
    // One whose own text can't be what helps.
    let plain = every_card().filter(|c| {
        c.kind == Kind::Pokemon && c.abilities.is_empty() && c.attacks.iter().all(|a| a.text.is_empty())
    });
    let plain = plain.map(|c| c.id.as_str()).filter(|p| *p != FILLER);
    let filed = defs().map(|d| d.print);
    let all = every_card().map(|c| c.id.as_str());
    let mut found = usual.chain(plain).chain(filed).chain(all);
    found.find(|p| !but.contains(&card_of(p).name.as_str()) && filter.passes(card_of(p)))
}

/// A card with no Ability that passes and evolves from one of this name, or from a Basic that passes.
fn evolution(into: &Filter, name: Option<&str>, from: &Filter, but: &[&str]) -> Option<&'static str> {
    let filed = defs().map(|d| d.print);
    let all = every_card().map(|c| c.id.as_str());
    let mut found = filed.chain(all);
    found.find(|p| {
        let card = card_of(p);
        let below = card.evolves_from.as_deref();
        !but.contains(&card.name.as_str())
            && card.abilities.is_empty()
            && into.passes(card)
            && below.is_some_and(|below| match name {
                Some(name) => below == name,
                None => {
                    let basic = every_card().find(|c| c.name == below);
                    basic.is_some_and(|c| {
                        c.stage.as_deref() == Some("Basic") && from.passes(card_of(named(&c.name)))
                    })
                }
            })
    })
}

/// A card of the name, one with a card file first.
fn named(name: &str) -> &'static str {
    let filed = defs().map(|d| d.print);
    let all = every_card().map(|c| c.id.as_str());
    let mut found = filed.chain(all);
    found.find(|p| card_of(p).name == name).unwrap()
}

/// What a Pokémon evolved from, its Basic first, and the card itself.
pub(super) fn stack(print: &'static str) -> Vec<&'static str> {
    let mut out = vec![print];
    while let Some(from) = &card_of(out[0]).evolves_from {
        out.insert(0, named(from));
    }
    out
}

/// The cards that move one of the player's cards this way, the simplest first.
fn carriers(kind: Kinds) -> Vec<(&'static CardDef, Used, Filter)> {
    let mut out: Vec<_> = defs()
        .flat_map(|def| {
            let used = scripts(def).into_iter().flat_map(move |(used, script)| {
                let moved = effects(script).into_iter().flat_map(moves);
                moved.map(move |(k, filter)| (k, used, filter, script))
            });
            let of_kind = used.filter(|(k, ..)| *k == kind);
            of_kind
                .map(|(_, used, filter, script)| {
                    let asks = script.conditions.len() + script.costs.len();
                    let one_a_turn = matches!(def.effect, CardEffect::Supporter(_));
                    let order = match used {
                        Used::FromHand if !one_a_turn => 0,
                        Used::InPlay => 1,
                        Used::Stadium => 2,
                        Used::Played | Used::Attached => 3,
                        Used::FromHand => 4,
                    };
                    let shuffles_hand = effects(script)
                        .iter()
                        .any(|e| matches!(e, Effect::ShuffleHandIntoDeck { .. }));
                    let rank = (asks, order, shuffles_hand, script.steps.len(), def.print);
                    (rank, (def, used, filter))
                })
                .collect::<Vec<_>>()
        })
        .collect();
    out.sort_by_key(|(rank, _)| *rank);
    out.into_iter().map(|(_, c)| c).collect()
}

/// The simplest card that moves `print` this way.
fn carrier(kind: Kinds, print: &str) -> Option<(&'static str, Used)> {
    let takes =
        |(def, _, filter): &(&CardDef, Used, Filter)| def.print != print && filter.passes(card_of(print));
    carriers(kind)
        .into_iter()
        .find(takes)
        .map(|(def, used, _)| (def.print, used))
}

// ---- a board ----------------------------------------------------------------------------------

/// A Pokémon in play since last turn: its stack from the Basic up, and what is attached.
#[derive(Clone, Debug, Default)]
pub(super) struct InPlayNow {
    pub(super) stack: Vec<&'static str>,
    pub(super) attached: Vec<&'static str>,
}

/// Your turn 2 going second, the prizes known (6 fillers) but with `prizes_unknown`, the opponent with 2 Benched.
#[derive(Clone, Debug, Default)]
pub(super) struct Board {
    /// The Active first.
    pub(super) pokemon: Vec<InPlayNow>,
    pub(super) stadium: Option<&'static str>,
    pub(super) hand: Vec<&'static str>,
    pub(super) discard: Vec<&'static str>,
    pub(super) deck: Vec<&'static str>,
    pub(super) top: Vec<&'static str>,
    pub(super) bottom: Vec<&'static str>,
    pub(super) asleep: bool,
    /// An attack the player's Active used on their last turn, and one of the opponent's on theirs, by a
    /// Pokémon that is on their Bench now: the attack's place on the card. Only what it leaves for this
    /// turn is on the board, none of its damage.
    pub(super) attacked: Option<usize>,
    pub(super) attacked_by: Option<(&'static str, usize)>,
    /// The damage counters on the Active.
    pub(super) counters: u32,
    pub(super) their_prizes: Option<u32>,
    pub(super) knocked_out: bool,
    /// Which it was. `None`: a filler.
    pub(super) knocked_out_card: Option<&'static str>,
    /// The opponent's Active, a Basic, with a Tool. `None`: Makuhita.
    pub(super) theirs: Option<&'static str>,
    /// Attached to the opponent's Active, its Tool apart.
    pub(super) on_theirs: Vec<&'static str>,
    /// One of the opponent's 2 Benched, a Basic. `None`: Makuhita.
    pub(super) their_bench: Option<&'static str>,
    /// The player hasn't looked at their deck: the 6 prizes are any of the deck's cards and 6 fillers.
    pub(super) prizes_unknown: bool,
}

impl Board {
    fn bench(&mut self, stack: Vec<&'static str>) {
        self.bench_up_to(1, stack);
    }

    /// On the Bench, unless this many like it are in play already.
    fn bench_up_to(&mut self, most: usize, stack: Vec<&'static str>) {
        if self.pokemon.len() < 6 && self.pokemon.iter().filter(|p| p.stack == stack).count() < most {
            self.pokemon.push(InPlayNow {
                stack,
                attached: Vec::new(),
            });
        }
    }

    /// This board once for each of its cards but `but`, with that one in the deck, and once with each
    /// card of the deck that isn't a filler known to be on the top or the bottom; each with a Pokémon
    /// that draws 2.
    fn with_one_to_draw(&self, but: &str) -> Vec<(String, Board)> {
        let mut out: Vec<(String, Board)> = Vec::new();
        let mut add = |what: String, mut board: Board| {
            let stack = vec![DRAW_2_POKEMON];
            // In the Active Spot where nothing asks who is there: then it is no Pokémon on the Bench.
            if !self.asleep && self.attacked_by.is_none() && board.pokemon[0].stack == [RIOLU] {
                board.pokemon[0].stack = stack;
                if !out.iter().any(|(w, _)| *w == what) {
                    out.push((what, board));
                }
                return;
            }
            if board.pokemon.len() == 6 {
                board.pokemon.pop();
            }
            if !board.pokemon.iter().any(|p| p.stack == stack) {
                board.pokemon.push(InPlayNow {
                    stack,
                    attached: Vec::new(),
                });
            }
            if !out.iter().any(|(w, _)| *w == what) {
                out.push((what, board));
            }
        };
        let moves = |print: &&str| *print != but && *print != FILLER;
        let name = |print: &str| card_of(print).name.clone();
        for (i, p) in self.pokemon.iter().enumerate() {
            let top = *p.stack.last().unwrap();
            if moves(&top) && (i > 0 || p.stack.len() > 1) {
                let mut board = self.clone();
                board.deck.push(top);
                board.pokemon[i].stack.pop();
                if board.pokemon[i].stack.is_empty() {
                    board.deck.extend(board.pokemon.remove(i).attached);
                }
                add(format!("{} {i} to draw", name(top)), board);
            }
            for (j, print) in p.attached.iter().enumerate().filter(|(_, p)| moves(p)) {
                let mut board = self.clone();
                board.deck.push(print);
                board.pokemon[i].attached.remove(j);
                add(format!("{} on {} to draw", name(print), name(top)), board);
            }
        }
        // No other on the Bench.
        let mut board = self.clone();
        for p in board.pokemon.split_off(1) {
            match p.stack.contains(&but) {
                true => board.pokemon.push(p),
                false => board.deck.extend(p.stack.iter().chain(&p.attached)),
            }
        }
        add(BENCH_TO_DRAW.into(), board);
        // What a Pokémon takes with it as it goes, or a play takes from it.
        for (i, p) in self.pokemon.iter().enumerate() {
            let mut board = self.clone();
            board.pokemon[i].attached.push(PSYCHIC);
            add(
                format!("{} on {} {i}", name(PSYCHIC), name(p.stack.last().unwrap())),
                board,
            );
        }
        for (j, print) in self.hand.iter().enumerate().filter(|(_, p)| moves(p)) {
            let mut board = self.clone();
            board.deck.push(print);
            board.hand.remove(j);
            add(format!("{} of the hand to draw", name(print)), board);
        }
        for (j, print) in self.discard.iter().enumerate().filter(|(_, p)| moves(p)) {
            let mut board = self.clone();
            board.deck.push(print);
            board.discard.remove(j);
            add(format!("{} of the discard pile to draw", name(print)), board);
        }
        if let Some(print) = self.stadium.filter(|p| moves(p)) {
            let mut board = self.clone();
            board.deck.push(print);
            board.stadium = None;
            add(format!("{} to draw", name(print)), board);
        }
        for (j, print) in self.deck.iter().enumerate().filter(|(_, p)| **p != FILLER) {
            for top in [true, false] {
                let mut board = self.clone();
                board.deck.remove(j);
                match top {
                    true => board.top.push(print),
                    false => board.bottom.push(print),
                }
                let place = if top { "top" } else { "bottom" };
                add(format!("{} on the {place} of the deck", name(print)), board);
            }
        }
        // Nor the Pokémon that draws: a Supporter does, so that no Pokémon is on the Bench until then.
        if let Some((_, alone)) = out.iter().find(|(what, _)| what == BENCH_TO_DRAW)
            && !matches!(cards::of(but).map(|d| &d.effect), Some(CardEffect::Supporter(_)))
        {
            let mut board = alone.clone();
            let other = |p: &InPlayNow| p.stack != [DRAW_2_POKEMON];
            if board.pokemon.iter().any(other) {
                board.pokemon.retain(other);
                board.hand.push(DRAW_4_SUPPORTER);
                out.push((format!("{BENCH_TO_DRAW} by a Supporter"), board));
            }
        }
        out
    }

    /// The top cards and all under and on them, wherever they are, those of the opponent too: what `build`
    /// puts on the table and in the decks.
    pub(super) fn cards(&self) -> Vec<&'static str> {
        let own = [&self.hand, &self.discard, &self.deck, &self.top, &self.bottom];
        let pokemon = self
            .pokemon
            .iter()
            .flat_map(|p| p.stack.iter().chain(&p.attached));
        let theirs = self.theirs.iter().chain(&self.their_bench).chain(&self.on_theirs);
        let theirs = theirs.chain(self.attacked_by.iter().map(|(print, _)| print));
        let mut out = vec![FILLER, MAKUHITA];
        out.extend(
            own.into_iter()
                .flatten()
                .chain(pokemon)
                .chain(&self.stadium)
                .chain(theirs),
        );
        out.extend(self.theirs.map(|_| GUARD_TOOL));
        out
    }

    pub(super) fn build(&self) -> Session<'static> {
        let gone = self.knocked_out_card.unwrap_or(FILLER);
        let mut list: Vec<&'static str> = vec![FILLER; 6 + 5 + 2];
        list.push(gone);
        for p in &self.pokemon {
            list.extend(p.stack.iter().chain(&p.attached));
        }
        let zones = [&self.hand, &self.discard, &self.deck, &self.top, &self.bottom];
        list.extend(zones.into_iter().flatten().chain(&self.stadium));
        let mut counted: Vec<(&str, u32)> = Vec::new();
        for print in list {
            match counted.iter_mut().find(|(p, _)| *p == print) {
                Some((_, n)) => *n += 1,
                None => counted.push((print, 1)),
            }
        }
        let first = self.pokemon[0].stack[0];
        let hand = [first, gone, FILLER, FILLER, FILLER, FILLER, FILLER];
        // One print, so a draw of the opponent's has one outcome.
        let mut theirs = vec![(MAKUHITA, 40)];
        let mut their_hand = [MAKUHITA; 7];
        if let Some(active) = self.theirs {
            theirs.extend([(active, 1), (GUARD_TOOL, 1)]);
            their_hand[0] = active;
        }
        if let Some(benched) = self.their_bench {
            theirs.push((benched, 1));
            their_hand[1] = benched;
        }
        theirs.extend(self.on_theirs.iter().map(|p| (*p, 1)));
        theirs.extend(self.attacked_by.map(|(p, _)| (p, 1)));
        let mut s = against(
            1,
            Side {
                deck: contents(&counted),
                hand: &hand,
                bench: 0,
                prizes: &[FILLER; 6],
                draw: FILLER,
            },
            Side {
                deck: contents(&theirs),
                hand: &their_hand,
                bench: 2,
                prizes: &[MAKUHITA; 6],
                draw: MAKUHITA,
            },
        );
        // Turn 1: the Pokémon, the opening hand out of the way.
        let mut deal = Deal::new(&s);
        deal.moved(s.state().players[0].hand.clone(), Zone::LostZone);
        let mut bottoms = vec![s.state().players[0].active.as_ref().unwrap().stack[0]];
        for p in &self.pokemon[1..] {
            bottoms.push(deal.deal(p.stack[0], Zone::Bench));
        }
        for (p, &on) in self.pokemon.iter().zip(&bottoms) {
            for print in &p.stack[1..] {
                // From the hand, as in a game.
                let card = deal.deal(print, Zone::Hand);
                deal.moved(vec![card], Zone::Stack { on });
            }
            for print in &p.attached {
                deal.deal(print, Zone::Attached { on });
            }
        }
        if let Some(stadium) = self.stadium {
            deal.deal(stadium, Zone::Stadium);
        }
        let on = s.state().players[1].active.as_ref().unwrap().stack[0];
        for print in self.theirs.map(|_| GUARD_TOOL).iter().chain(&self.on_theirs) {
            deal.deal_to(1, print, Zone::Attached { on });
        }
        let attacker = self
            .attacked_by
            .map(|(p, at)| (deal.deal_to(1, p, Zone::Bench), p, at));
        s = with_changes(&s, deal.changes);
        if let Some(at) = self.attacked {
            s = with_attack(&s, 0, bottoms[0], self.pokemon[0].stack.last().unwrap(), at, None);
        } else {
            s.submit(Command::EndTurn).unwrap();
        }
        // The opponent's turn, then yours.
        while s.pause() != &Pause::Commands(0) {
            match s.pause().clone() {
                Pause::Commands(_) => {
                    if self.knocked_out {
                        let mut lost = s.state().players[0].lost_zone.iter().copied();
                        let gone = lost.find(|id| s.state().print_of(*id) == Some(gone)).unwrap();
                        s = with_action(&s, ActionKind::KnockOut { pokemon: gone });
                    }
                    let Some((attacker, print, at)) = attacker else {
                        s.submit(Command::EndTurn).unwrap();
                        continue;
                    };
                    let bench = attacker;
                    s = with_changes(&s, vec![ChangeKind::Switch { player: 1, bench }]);
                    s = with_attack(&s, 1, attacker, print, at, Some(on));
                }
                Pause::Chance(_) => {
                    let drawn = [FILLER, MAKUHITA].map(|p| Outcome::Cards(prints(&[p])));
                    assert!(drawn.into_iter().any(|o| s.call(o).is_ok()));
                }
                _ => {
                    answer_only(&mut s);
                }
            }
        }
        let mut deal = Deal::new(&s);
        // The deck looked at: which cards are prizes is known.
        if !self.prizes_unknown {
            deal.changes.push(ChangeKind::LookAtDeck {
                player: 0,
                contents: s.state().players[0].deck.contents.clone(),
            });
        }
        self.hand.iter().for_each(|p| {
            deal.deal(p, Zone::Hand);
        });
        self.discard.iter().for_each(|p| {
            deal.deal(p, Zone::Discard);
        });
        for (cards, pos) in [(&self.top, DeckPos::Top), (&self.bottom, DeckPos::Bottom)] {
            for print in cards {
                let card = deal.deal(print, Zone::Hand);
                deal.changes.push(ChangeKind::ToDeck {
                    cards: vec![card],
                    pos,
                });
            }
        }
        if let Some(left) = self.their_prizes {
            let taken = s.state().players[1].prizes[..6 - left as usize].to_vec();
            deal.moved(taken, Zone::Hand);
        }
        if self.counters > 0 {
            deal.changes.push(ChangeKind::Counters {
                pokemon: bottoms[0],
                count: self.counters,
            });
        }
        if self.asleep {
            deal.changes.push(ChangeKind::Condition {
                pokemon: bottoms[0],
                add: Some(ConditionKind::Asleep),
                remove: None,
            });
        }
        with_changes(&s, deal.changes)
    }
}

/// The attack at this place on the card, written by hand with the lasting effects it leaves and none of
/// its damage; then `back` comes into its player's Active Spot. It ends the turn.
fn with_attack(
    s: &Session,
    player: Player,
    pokemon: Id,
    print: &str,
    at: usize,
    back: Option<Id>,
) -> Session<'static> {
    let script = cards::attack_script(card_of(print), at).expect("a script");
    let lasting = (0..script.lasting().len()).map(|i| ChangeKind::Choose {
        what: DURING_NEXT_TURN.into(),
        value: i.to_string(),
    });
    let back = back.map(|bench| ChangeKind::Switch { player, bench });
    let kind = ActionKind::Attack {
        player,
        pokemon,
        attack: at as u8,
        from: None,
    };
    with_action_and_changes(s, kind, lasting.chain(back).collect())
}

/// Changes written by hand, new cards numbered on.
struct Deal {
    changes: Vec<ChangeKind>,
    next: Id,
}

impl Deal {
    fn new(s: &Session) -> Deal {
        Deal {
            changes: Vec::new(),
            next: s.state().cards.keys().max().unwrap() + 1000,
        }
    }

    fn deal(&mut self, print: &str, zone: Zone) -> Id {
        self.deal_to(0, print, zone)
    }

    fn deal_to(&mut self, player: Player, print: &str, zone: Zone) -> Id {
        let id = self.next;
        self.next += 1;
        self.changes.push(ChangeKind::FromDeck {
            player,
            cards: vec![NewCard {
                id,
                card: Some(print.into()),
            }],
            to: Loc { zone, player: None },
            seen: None,
        });
        id
    }

    fn moved(&mut self, cards: Vec<Id>, zone: Zone) {
        self.changes.push(ChangeKind::Move {
            cards,
            to: Loc { zone, player: None },
        });
    }
}

// ---- the boards of a card ----------------------------------------------------------------------

/// Where a card starts, and the kinds of move that bring it from there.
pub(super) type Route = (Spot, Vec<Kinds>);

/// What stops the Active of a board from retreating until it evolves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Stuck {
    #[default]
    No,
    Asleep,
    /// The opponent's last attack says that it can't retreat.
    CantRetreat,
}

impl Stuck {
    pub(super) const EACH: [Stuck; 3] = [Stuck::No, Stuck::Asleep, Stuck::CantRetreat];

    pub(super) fn is(self) -> bool {
        self != Stuck::No
    }
}

/// A board, and the questions asked on it.
pub(super) struct Case {
    /// The cards it is for, each with where it starts.
    pub(super) cards: Vec<(&'static str, Route)>,
    pub(super) stuck: Stuck,
    /// What is elsewhere than on the cards' own board (`to_draw`).
    pub(super) moved: Option<String>,
    pub(super) board: Board,
    pub(super) goals: Vec<Goal>,
}

impl Case {
    pub(super) fn name(&self) -> String {
        let cards: Vec<String> = self.cards.iter().map(|(p, r)| Self::placed(p, r)).collect();
        let stuck = match self.stuck {
            Stuck::No => "",
            Stuck::Asleep => ", the Active Asleep",
            Stuck::CantRetreat => ", the Active can't retreat",
        };
        let moved = self
            .moved
            .as_ref()
            .map_or(String::new(), |what| format!(", {what}"));
        format!("{}{stuck}{moved}", cards.join(" with "))
    }

    fn placed(print: &str, (start, by): &Route) -> String {
        let by: Vec<String> = by
            .iter()
            .map(|(from, to, by)| format!("{from:?}→{to:?}{}", by.said()))
            .collect();
        let by = if by.is_empty() {
            String::new()
        } else {
            format!(" by {}", by.join(", "))
        };
        format!("{} ({print}) from {start:?}{by}", card_of(print).name)
    }
}

/// Whether a card of this kind can be there, and if not, why.
pub(super) fn can_start(card: &Card, start: Spot) -> Result<(), &'static str> {
    let pokemon = card.kind == Kind::Pokemon;
    match start {
        Spot::Hand | Spot::Deck | Spot::DeckTop | Spot::DeckBottom | Spot::Discard => Ok(()),
        Spot::Active | Spot::Bench if pokemon => Ok(()),
        Spot::Stack if pokemon && card.evolves_from.is_some() => Ok(()),
        Spot::Attached if card.kind == Kind::Energy || card.is_tool() => Ok(()),
        Spot::Stadium if card.is_stadium() => Ok(()),
        // A route only once an effect takes one (a Knock Out's Prize cards aren't read).
        Spot::Prizes => Ok(()),
        Spot::Opponents => Err("only the boards of two cards have the opponent's own"),
        _ => Err("the rules never put a card of its kind there"),
    }
}

/// Every kind of move the card files' effects make.
fn every_kind() -> BTreeSet<Kinds> {
    let all = defs().flat_map(|def| scripts(def).into_iter().flat_map(|(_, s)| effects(s)));
    all.flat_map(moves).map(|(kind, _)| kind).collect()
}

/// Every route of the card that can be on a board.
fn routes(print: &'static str) -> Vec<Route> {
    let all = every_kind();
    let card = card_of(print);
    let draw = (Spot::Deck, Spot::Hand, By::Chance);
    let mut out = Vec::new();
    for start in SPOTS {
        if can_start(card, start).is_err() {
            continue;
        }
        // Where its own text can be used, or an action of the game takes it: no card needed.
        if !matches!(
            start,
            Spot::Deck | Spot::DeckTop | Spot::DeckBottom | Spot::Discard | Spot::Stack | Spot::Prizes
        ) {
            out.push((start, Vec::new()));
        }
        let from = match start {
            Spot::DeckTop | Spot::DeckBottom => Spot::Deck,
            other => other,
        };
        for &kind in all
            .iter()
            .filter(|k| k.0 == from && carrier(**k, print).is_some())
        {
            let mut by = vec![kind];
            // Into the deck is on the way: then it is drawn.
            if matches!(kind.1, Spot::Deck | Spot::DeckTop) && kind.2 == By::Choice {
                by.push(draw);
            }
            out.push((start, by));
        }
    }
    out
}

/// Why no board has the card start there and be brought by this kind of move, for each that none
/// has; no kind: none starts there.
fn left_out(print: &'static str) -> Vec<(Spot, Option<Kinds>, &'static str)> {
    let card = card_of(print);
    let has = routes(print);
    let mut out = Vec::new();
    for start in SPOTS {
        if let Err(why) = can_start(card, start) {
            out.push((start, None, why));
            continue;
        }
        let top_or_bottom = matches!(start, Spot::DeckTop | Spot::DeckBottom);
        let from = if top_or_bottom { Spot::Deck } else { start };
        for kind in every_kind().into_iter().filter(|k| k.0 == from) {
            if has
                .iter()
                .any(|(at, by)| *at == start && by.first() == Some(&kind))
            {
                continue;
            }
            let why = "no other card file's card moves one like it so";
            out.push((start, Some(kind), why));
        }
        if !has.iter().any(|(at, _)| *at == start) {
            out.push((start, None, "no card file's card takes it from there"));
        }
    }
    out
}

/// The board for a route: the card, and the cards that bring it.
fn case(print: &'static str, route: Route, stuck: Stuck) -> Case {
    let mut brought: Vec<(&'static str, Used)> = Vec::new();
    for kind in &route.1 {
        brought.extend(carrier(*kind, print));
    }
    // A known bottom card is only drawn or looked at once the deck is shuffled: a search that can't take it.
    let by_chance = route.1.first().is_some_and(|kind| kind.2 != By::Choice);
    if route.0 == Spot::DeckBottom && by_chance {
        let searches = carriers((Spot::Deck, Spot::Hand, By::Choice));
        let other = searches
            .into_iter()
            .find(|(d, _, f)| d.print != print && !f.passes(card_of(print)));
        brought.extend(other.map(|(d, used, _)| (d.print, used)));
    }
    board_for(vec![(print, route)], &brought, stuck)
}

/// The board that has these cards where they start, `brought` ready to be used, and what the
/// texts of all of them ask for; and the questions asked on it.
pub(super) fn board_for(
    placed: Vec<(&'static str, Route)>,
    brought: &[(&'static str, Used)],
    stuck: Stuck,
) -> Case {
    let names: Vec<&str> = placed.iter().map(|(p, _)| card_of(p).name.as_str()).collect();
    let mut b = Board {
        asleep: stuck == Stuck::Asleep,
        attacked_by: (stuck == Stuck::CantRetreat).then_some((YVELTAL, 0)),
        // More than any one draw takes, so that a card more or fewer drawn changes the odds.
        deck: [&[SOLROCK][..], &[FILLER; 7]].concat(),
        hand: vec![FIGHTING],
        ..Board::default()
    };
    // The opponent's asks nothing of the player's side.
    let mine = placed.iter().filter(|(_, route)| route.0 != Spot::Opponents);
    let texts: Vec<&'static str> = mine
        .map(|(p, _)| *p)
        .chain(brought.iter().map(|(p, _)| *p))
        .collect();
    let wants = texts
        .iter()
        .map(|p| cards::of(p).map_or_else(Wants::default, Wants::of));
    let wants: Vec<Wants> = wants.collect();
    // The Active: one the texts ask for, the dearest to retreat, else Riolu (2).
    let active = wants
        .iter()
        .flat_map(|w| &w.at)
        .find(|(at, _)| *at == Spot::Active);
    let riolu = (RIOLU, card_of(RIOLU));
    let first = match active {
        Some((_, f)) if !f.passes(riolu.1) => every_card()
            .filter(|c| {
                c.stage.as_deref() == Some("Basic") && !names.contains(&c.name.as_str()) && f.passes(c)
            })
            .max_by_key(|c| (c.retreat.unwrap_or(0), std::cmp::Reverse(&c.id)))
            .map_or(RIOLU, |c| c.id.as_str()),
        _ => riolu.0,
    };
    let mut goal_cards: Vec<&'static str> = vec![SOLROCK];
    let mut benched: Vec<&'static str> = vec![MAKUHITA];
    b.pokemon.push(InPlayNow {
        stack: vec![first],
        attached: Vec::new(),
    });
    b.bench(vec![MAKUHITA]);
    // The Active's own cards are put there for one text only; another's go onto the Bench.
    let on_active = |(_, route): &(&str, Route)| matches!(route.0, Spot::Active | Spot::Stack);
    let mut active_taken = placed.len() > 1 && placed.iter().any(on_active);
    let as_active =
        |b: &mut Board, taken: &mut bool, most: usize, stack: Vec<&'static str>| match std::mem::replace(
            taken, true,
        ) {
            false => b.pokemon[0].stack = stack,
            true => b.bench_up_to(most, stack),
        };
    let twice = placed.len() == 2 && placed[0].0 == placed[1].0;
    for (i, w) in wants.iter().enumerate() {
        let most = 1 + (twice && i == 1) as usize;
        for (at, filter) in &w.at {
            // Off a stack comes an Evolution card.
            let filter = match at {
                Spot::Stack => {
                    let mut evolved = filter.clone();
                    evolved.all.extend(crate::cards::dsl::evolution_pokemon().all);
                    evolved
                }
                _ => filter.clone(),
            };
            // One in the deck to find isn't one in play too: a question about it is about that alone.
            let there = b
                .pokemon
                .iter()
                .flat_map(|p| &p.stack)
                .map(|p| card_of(p).name.as_str());
            let other: Vec<&str> = names.iter().copied().chain(there).collect();
            let other = (*at == Spot::Deck).then(|| passing(&filter, &other)).flatten();
            let Some(found) = other.or_else(|| passing(&filter, &names)) else {
                continue;
            };
            match at {
                Spot::Hand => b.hand.push(found),
                // A second copy finds one of its own.
                Spot::Deck if !b.deck.contains(&found) || most > 1 => {
                    b.deck.push(found);
                    goal_cards.push(found);
                }
                Spot::Discard => {
                    b.discard.push(found);
                    goal_cards.push(found);
                }
                Spot::Bench if card_of(found).kind == Kind::Pokemon => {
                    b.bench(stack(found));
                    benched.push(found);
                }
                // A Tool in the way is put there below.
                Spot::Attached if !w.tool => b.pokemon[1].attached.push(found),
                // The Active devolves: it wakes up and has another Retreat Cost, which is paid with the
                // Energy in the hand.
                Spot::Stack => {
                    if !active_taken {
                        let under = card_of(stack(found)[0]).retreat.unwrap_or(0);
                        let paid = under.saturating_sub(1) as usize;
                        b.pokemon[0].attached.extend(std::iter::repeat_n(FIGHTING, paid));
                    }
                    as_active(&mut b, &mut active_taken, most, stack(found));
                }
                _ => {}
            }
        }
        // The second of two found together: the first is there by `at`.
        for (filter, different) in &w.found_together {
            let Some(first) = passing(filter, &names) else {
                continue;
            };
            let other =
                |p: &&str| filter.passes(card_of(p)) && card_of(p).provides != card_of(first).provides;
            let second = match different {
                true => every_card().map(|c| c.id.as_str()).find(other),
                false => Some(first),
            };
            b.deck.extend(second);
            goal_cards.extend(second);
        }
        // Played and evolved this turn, or evolved twice.
        for (which, into) in &w.evolves_early {
            let own = which.is_none().then(|| card_of(texts[i]).name.as_str());
            let from = which.clone().unwrap_or_else(crate::cards::dsl::pokemon);
            let Some(found) = evolution(into, own, &from, &names) else {
                continue;
            };
            b.hand.push(found);
            goal_cards.push(found);
            if own.is_none() {
                b.hand.push(stack(found)[0]);
            }
        }
        if w.early_while_active {
            b.hand.push(SWITCH);
        }
        for filter in &w.evolves_from_deck {
            let from = crate::cards::dsl::pokemon();
            if let Some(found) = evolution(filter, None, &from, &names) {
                b.deck.push(found);
                goal_cards.push(found);
                b.bench_up_to(most, vec![stack(found)[0]]);
            }
        }
        if let Some(filter) = &w.their_active {
            let mut basic = filter.clone();
            basic.all.extend(crate::cards::dsl::basic_pokemon().all);
            let found = passing(&basic, &names);
            // Another card is the opponent's Active: this one comes from their Bench.
            match placed.iter().any(|(_, route)| route.0 == Spot::Opponents) {
                true => {
                    b.their_bench = found;
                    b.hand.push(BOSS_S_ORDERS);
                }
                false => b.theirs = found,
            }
        }
        for filter in &w.in_play {
            b.bench(stack(passing(filter, &[]).unwrap()));
        }
        // One more to bench that may get one, of a name no question asks for.
        for filter in &w.each_gets {
            let mut basic = filter.clone();
            basic.all.extend(crate::cards::dsl::basic_pokemon().all);
            let here = b.pokemon.iter().map(|p| *p.stack.last().unwrap());
            let here: Vec<&str> = here.chain(placed.iter().map(|(p, _)| *p)).collect();
            let here: Vec<&str> = here.iter().map(|p| card_of(p).name.as_str()).collect();
            b.hand.extend(passing(&basic, &here));
        }
        if let Some(name) = w.stadium {
            b.hand.push(named(name));
        }
        if w.takes_stadium {
            b.stadium = b.stadium.or(Some(HEAVY_STADIUM));
            // Too dear until the Stadium is gone.
            if !std::mem::replace(&mut active_taken, true) {
                b.pokemon[0].stack = vec![ABRA];
            }
        }
        if let Some(t) = w.energy {
            let energy = crate::cards::dsl::basic_energy().of_type(t);
            b.hand.extend(passing(&energy, &names));
        }
        // "3 or fewer" holds with the exact number another text asks for.
        b.their_prizes = b.their_prizes.into_iter().chain(w.their_prizes).min();
        if let Some(filter) = &w.knocked_out {
            b.knocked_out = true;
            // Any Pokémon will do, or the text asks for one of a kind.
            if !filter.passes(card_of(FILLER)) {
                b.knocked_out_card = b.knocked_out_card.or(passing(filter, &names));
            }
        }
        // One to move for each text that moves them.
        b.counters += w.counters as u32;
        if w.skips_stage_1 {
            // The cheapest to retreat: an Asleep Active wakes up as it evolves, and can then retreat for
            // the one Energy in the hand. Not one whose own text is used from the hand: that takes the card.
            let two = defs()
                .map(|d| d.print)
                .filter(|p| card_of(p).stage.as_deref() == Some("Stage 2") && *p != FILLER)
                .filter(|p| !used_from_hand(p))
                .min_by_key(|p| card_of(p).retreat.unwrap_or(0));
            let mut own = placed.iter().map(|(p, _)| *p);
            let own = own.find(|p| card_of(p).stage.as_deref() == Some("Stage 2") && !used_from_hand(p));
            let two = own.or(two);
            if let Some(two) = two {
                let basic = stack(two)[0];
                assert!(skips_stage_1(cards(), card_of(two), &card_of(basic).name));
                // The Active evolves: it wakes up and has another Retreat Cost.
                as_active(&mut b, &mut active_taken, most, vec![basic]);
                b.hand.extend((own != Some(two)).then_some(two));
            }
        }
        for print in &w.theirs {
            // One Tool on a Pokémon; an Energy for each text that takes one.
            if !card_of(print).is_tool() || !b.on_theirs.contains(print) {
                b.on_theirs.push(print);
            }
        }
        if w.tool {
            // 1 more than 1: too dear until the Tool is gone.
            if !std::mem::replace(&mut active_taken, true) {
                b.pokemon[0].stack = vec![ABRA];
            }
            let free = |p: &&mut InPlayNow| !p.attached.contains(&HEAVY_TOOL);
            if let Some(p) = b.pokemon.iter_mut().find(free) {
                p.attached.push(HEAVY_TOOL);
            }
        }
    }
    for &(p, used) in brought {
        match used {
            Used::FromHand | Used::Attached => b.hand.push(p),
            Used::InPlay => b.bench(stack(p)),
            Used::Stadium => b.stadium = Some(p),
            Used::Played => {
                let mut from = stack(p);
                from.pop();
                if !from.is_empty() {
                    b.bench(from);
                }
                b.hand.push(p);
            }
        }
    }
    let spots = placed.iter().filter(|(print, route)| match route.0 {
        Spot::Bench => true,
        Spot::Active | Spot::Opponents => false,
        _ => card_of(print).evolves_from.is_some() && !stuck.is(),
    });
    b.pokemon.truncate(6 - spots.count());
    for (i, (print, route)) in placed.iter().enumerate() {
        // Two copies of a card are two Pokémon, or need two to evolve from.
        let copies = placed[..=i].iter().filter(|(p, _)| p == print).count();
        put(
            &mut b,
            print,
            route,
            brought,
            if i == 0 { stuck } else { Stuck::No },
            copies,
        );
    }
    if twice {
        // One attachment a turn, so the second has its Energy; each has its Tool.
        let print = placed[0].0;
        let def = cards::of(print).unwrap();
        let tool = def
            .continuous
            .iter()
            .any(|e| e.holder_is == Some(crate::engine::InPlay::ToolAttached));
        let energy = wants[0].energy.and_then(|t| {
            let of_type = crate::cards::dsl::basic_energy().of_type(t);
            passing(&of_type, &names)
        });
        // The one in play has to go before another can be played: the same name isn't played over it.
        if card_of(print).is_stadium() {
            b.hand.push(takes_the_stadium());
        }
        let own = stack(print);
        for (i, copy) in b.pokemon.iter_mut().filter(|p| p.stack == own).enumerate() {
            copy.attached.extend(tool.then_some(HEAVY_TOOL));
            copy.attached.extend(energy.filter(|_| i == 1));
        }
    }
    // The questions: the cards there are to get, who is Active, what is attached and which
    // attacks can be used.
    let mut goals = Vec::new();
    let elsewhere = placed
        .iter()
        .filter(|(_, route)| !matches!(route.0, Spot::Hand | Spot::Opponents));
    goal_cards.extend(elsewhere.map(|(print, _)| *print));
    goal_cards.dedup();
    for p in &goal_cards {
        goals.push(in_hand(p, 1));
        if card_of(p).kind == Kind::Pokemon || card_of(p).is_stadium() {
            goals.push(in_play(p, Place::InPlay));
        }
    }
    let mine = || {
        let of_mine = placed.iter().filter(|(_, route)| route.0 != Spot::Opponents);
        of_mine.map(|(print, _)| *print)
    };
    benched.extend(mine().filter(|p| card_of(p).kind == Kind::Pokemon));
    for p in &benched {
        goals.push(in_play(p, Place::Active));
        goals.push(Goal::EnergyAttached {
            pokemon: Some(name(p)),
            energy: Vec::new(),
            at_least: 2,
        });
    }
    // In total, on all of them: with the turn's own, all that a text attaches.
    let most = wants
        .iter()
        .map(|w| w.attaches)
        .filter(|n| (2..10).contains(n))
        .max();
    goals.extend(most.map(|most| Goal::EnergyAttached {
        pokemon: None,
        energy: Vec::new(),
        at_least: 1 + most,
    }));
    for types in [&[][..], &["Fighting", "Psychic"]] {
        goals.push(Goal::EnergyAttached {
            pokemon: None,
            energy: types.iter().map(|t| t.to_string()).collect(),
            at_least: 2,
        });
    }
    let actives: Vec<&str> = [first, MAKUHITA].into_iter().chain(mine()).collect();
    for p in actives.iter().filter(|p| card_of(p).kind == Kind::Pokemon) {
        for attack in &card_of(p).attacks {
            goals.push(can_attack(p, &attack.name));
        }
    }
    let mut seen = Vec::new();
    goals.retain(|g| {
        let new = !seen.contains(g);
        seen.push(g.clone());
        new
    });
    Case {
        cards: placed,
        stuck,
        moved: None,
        board: b,
        goals,
    }
}

/// An Item that takes the Stadium out of play for nothing.
fn takes_the_stadium() -> &'static str {
    let takes = |s: &Script| {
        let stadium = |e: &&Effect| {
            matches!(
                e,
                Effect::Leave {
                    what: Leaving::Stadium,
                    to: _
                }
            )
        };
        s.costs.is_empty() && s.conditions.is_empty() && s.steps.iter().any(|e| stadium(&e))
    };
    let mut items = defs().filter(|d| matches!(&d.effect, CardEffect::Item(s) if takes(s)));
    items.next().expect("a card file that does").print
}

/// Puts a card where it starts.
fn put(
    b: &mut Board,
    print: &'static str,
    route: &Route,
    brought: &[(&'static str, Used)],
    stuck: Stuck,
    copies: usize,
) {
    let card = card_of(print);
    // The card itself. One that evolves has what it evolves from in play.
    let below = {
        let mut below = if card.kind == Kind::Pokemon {
            stack(print)
        } else {
            vec![print]
        };
        below.pop();
        below
    };
    // One used from the hand gets into play by its own text, and needs none to evolve from. The board of an
    // Asleep Active has it evolve that, and a second copy use its text.
    let own_way = used_from_hand(print) && (copies > 1 || !stuck.is());
    let put_below = |b: &mut Board| {
        if !below.is_empty() && !own_way {
            match stuck.is() {
                true => b.pokemon[0].stack = below.clone(),
                false => b.bench_up_to(copies, below.clone()),
            }
        }
    };
    match route.0 {
        Spot::Hand => b.hand.push(print),
        Spot::Deck => b.deck.push(print),
        Spot::DeckTop => b.top.push(print),
        Spot::DeckBottom => b.bottom.push(print),
        Spot::Discard => b.discard.push(print),
        Spot::Active => {
            b.pokemon[0].stack = stack(print);
        }
        Spot::Bench => {
            b.pokemon.truncate(5);
            b.bench_up_to(copies, stack(print));
        }
        // Devolved, it goes back onto another.
        Spot::Stack => b.pokemon[0].stack = stack(print),
        // Onto the Pokémon in play that takes it out of play, else the Active.
        Spot::Attached => {
            let along = route.1.first().is_some_and(|(_, to, _)| *to != Spot::Attached);
            let on = brought.first().filter(|_| along).map(|(p, _)| stack(p));
            let on = b.pokemon.iter().position(|p| Some(&p.stack) == on.as_ref());
            let tool = |p: &InPlayNow| p.attached.iter().any(|a| card_of(a).is_tool());
            // One Tool on each Pokémon.
            let free = b.pokemon.iter().position(|p| !card.is_tool() || !tool(p));
            b.pokemon[on.or(free).unwrap_or(0)].attached.push(print);
        }
        Spot::Stadium => b.stadium = Some(print),
        Spot::Prizes => unimplemented!("an effect takes a Prize card: put {print} there"),
        Spot::Opponents => {
            // It comes with a Tool.
            b.theirs = Some(print);
            b.on_theirs.retain(|p| !card_of(p).is_tool());
        }
    }
    if !matches!(route.0, Spot::Active | Spot::Bench) {
        put_below(b);
    }
}

/// The boards of a card where it is used from, each with one of its cards in the deck instead, and
/// with one of its deck's cards in a known place there; and a Pokémon that draws 2. What the text
/// needs is on the first boards already: here it has to be drawn, so it counts only when it is read as wanted.
pub(super) fn to_draw() -> Vec<Case> {
    let mut out = Vec::new();
    for def in defs() {
        for (start, by) in routes(def.print).into_iter().filter(|(_, by)| by.is_empty()) {
            for stuck in Stuck::EACH {
                let case = || case(def.print, (start, by.clone()), stuck);
                let mut own = case().board;
                // Free to retreat once it is awake: nothing else is asked of it.
                if stuck.is() && own.pokemon[0].stack == [RIOLU] {
                    let free = |c: &&Card| {
                        c.stage.as_deref() == Some("Basic")
                            && c.abilities.is_empty()
                            && c.retreat.is_none_or(|n| n == 0)
                    };
                    own.pokemon[0].stack = vec![every_card().find(free).unwrap().id.as_str()];
                }
                let mut boards = own.with_one_to_draw(def.print);
                if let Some((basic, evolved)) = Wants::cheaper_once_evolved(def)
                    && !stuck.is()
                {
                    let mut board = own.clone();
                    board.pokemon[0] = InPlayNow {
                        stack: vec![basic],
                        attached: Vec::new(),
                    };
                    board.hand.push(evolved);
                    boards.push((format!("{} evolves", card_of(basic).name), board));
                }
                for (what, board) in boards {
                    let mut goals = case().goals;
                    let in_play = board.pokemon.iter();
                    let there = in_play.flat_map(|p| p.stack.iter().rev().skip(1).chain(&p.attached));
                    for print in there.chain(&board.top).chain(&board.bottom) {
                        let goal = in_hand(print, 1);
                        if !goals.contains(&goal) {
                            goals.push(goal);
                        }
                    }
                    out.push(Case {
                        moved: Some(what),
                        board,
                        goals,
                        ..case()
                    });
                }
            }
        }
    }
    out
}

/// The boards of one card: one for each route, and where no other card brings it, one more with the
/// Active Asleep and one with it unable to retreat.
pub(super) fn cases_of(print: &'static str) -> Vec<Case> {
    let mut out = Vec::new();
    for route in routes(print) {
        let alone = route.1.is_empty();
        out.push(case(print, route.clone(), Stuck::No));
        if alone {
            out.push(case(print, route.clone(), Stuck::Asleep));
            out.push(case(print, route, Stuck::CantRetreat));
        }
    }
    out
}

pub(super) fn cases() -> Vec<Case> {
    let mut out: Vec<Case> = defs().flat_map(|def| cases_of(def.print)).collect();
    // A move that takes no card with a card file (a Basic Energy has none) takes another.
    for kind in every_kind() {
        let places = match kind.0 {
            Spot::Deck => vec![Spot::Deck, Spot::DeckTop, Spot::DeckBottom],
            other => vec![other],
        };
        for start in places {
            let made = |c: &Case| c.cards[0].1.0 == start && c.cards[0].1.1.first() == Some(&kind);
            if !out.iter().any(made) {
                let mut found = carriers(kind)
                    .into_iter()
                    .filter_map(|(_, _, f)| passing(&f, &[]));
                let print = found.find(|p| carrier(kind, p).is_some());
                let print = print.unwrap_or_else(|| panic!("no card for {start:?}, {kind:?}"));
                out.push(case(print, (start, vec![kind]), Stuck::No));
            }
        }
    }
    // Last, so that the suite's evenly spaced boards are of each state.
    out.sort_by_key(|case| case.stuck == Stuck::CantRetreat);
    out
}

/// Whether some line of the turn has the board's one card brought from where it starts by the first
/// kind of move of its route: the engine came to an effect that moves cards so, and the card is there,
/// and wasn't before.
fn is_brought(case: &Case) -> bool {
    let (print, (_, by)) = &case.cards[0];
    let kind = by[0];
    let there = |s: &Session| {
        let state = s.state();
        let me = &state.players[0];
        let is = |id: &Id| state.print_of(*id) == Some(*print);
        let mut pokemon = me.active.iter().chain(&me.bench);
        match kind.1 {
            Spot::Hand => me.hand.iter().any(is),
            Spot::Discard => me.discard.iter().any(is),
            Spot::Bench => me.bench.iter().any(|pk| pk.stack.last().is_some_and(is)),
            Spot::Stack => pokemon.any(|pk| pk.stack.len() > 1 && pk.stack.last().is_some_and(is)),
            Spot::Attached => pokemon.any(|pk| pk.attached.iter().any(is)),
            // One there already is among the others while the player looks through the deck.
            Spot::DeckTop => me.deck.top.iter().any(is),
            Spot::DeckBottom => me.deck.bottom.iter().any(is),
            other => panic!("no effect takes a card of the deck to {other:?}: say how it is seen there"),
        }
    };
    let moved = |s: &Session, before: &mut bool| {
        let was = std::mem::replace(before, there(s));
        let so = |e: &Effect| {
            moves(e)
                .iter()
                .any(|(k, filter)| *k == kind && filter.passes(card_of(print)))
        };
        !was && *before && s.carried_out().came.iter().any(|(_, e)| so(e))
    };
    let first = |s: &Session, command: &Command, _: &bool| {
        let texts: Vec<&'static str> = carriers(kind).iter().map(|(d, ..)| d.print).collect();
        uses(s, command, &texts).contains(&true)
    };
    let s = case.board.build();
    let start = there(&s);
    some_line(
        &s,
        &[*print],
        start,
        &moved,
        &first,
        &mut Tried::up_to(20 * STEPS),
    )
}

/// The boards where a card is known to be on the top or the bottom of the deck and a move brings it.
fn known_places() -> Vec<Case> {
    let known = |case: &Case| matches!(case.cards[0].1.0, Spot::DeckTop | Spot::DeckBottom);
    cases().into_iter().filter(known).collect()
}

/// Every `every`th of those boards: the card is brought. Every kind of move from the deck has a board
/// for the top and one for the bottom.
fn assert_brought(every: usize) {
    let all = known_places();
    for start in [Spot::DeckTop, Spot::DeckBottom] {
        for kind in every_kind().into_iter().filter(|k| k.0 == Spot::Deck) {
            let of_kind = |c: &&Case| c.cards[0].1.0 == start && c.cards[0].1.1.first() == Some(&kind);
            let n = all.iter().filter(of_kind).count();
            println!("from {start:?} to {:?}{}: {n} boards", kind.1, kind.2.said());
            assert!(n > 0, "no board");
        }
    }
    let not: Mutex<Vec<String>> = Mutex::default();
    let some: Vec<Case> = match every {
        1 => by_hand(|| all, known_places),
        _ => all.into_iter().step_by(every).collect(),
    };
    on_threads(&some, &|case| {
        if !is_brought(case) {
            not.lock().unwrap().push(case.name());
        }
    });
    let not = not.into_inner().unwrap();
    let alone = again(KNOWN_PLACES, "BOARD", not.iter().map(String::as_str));
    assert!(
        not.is_empty(),
        "{} of {}: {not:#?}\n{alone}",
        not.len(),
        some.len()
    );
}

/// A card known to be on the top or the bottom of the deck is brought from there by every kind of move
/// from the deck a card file makes. One board in 23; the rest by hand, below.
#[test]
fn a_known_top_or_bottom_card_is_brought_by_a_move_from_the_deck() {
    assert_brought(23);
}

#[test]
#[ignore = "the full run, by hand (about 10 seconds)"]
fn a_known_top_or_bottom_card_is_brought_by_every_kind_of_move_from_the_deck() {
    assert_brought(1);
}

// ---- the check ---------------------------------------------------------------------------------

/// Something said of a question on a board.
struct Said {
    board: String,
    what: String,
}

#[derive(Default)]
pub(super) struct Checked {
    /// The by-hand run that has these boards, if one does: a failure prints how it asks them alone.
    by_hand: Option<&'static str>,
    boards: usize,
    questions: usize,
    /// Of them, neither 0% nor 100%.
    open: usize,
    thinned: Vec<String>,
    /// Lower than thinning explains, and only by a text the forward search left out: with its cards.
    left_out: Vec<Said>,
    too_big: Vec<Said>,
    wrong: Vec<Said>,
    /// Compared with every speed-up of the plain reference off too.
    all_off: usize,
    slow: Vec<(u128, String)>,
}

impl Checked {
    pub(super) fn in_run(self, by_hand: &'static str) -> Checked {
        Checked {
            by_hand: Some(by_hand),
            ..self
        }
    }

    /// The slowest questions, and the odds that are lower by thinning.
    pub(super) fn print(&self) {
        for (ms, what) in self.slow.iter().take(5) {
            println!("{ms} ms: {what}");
        }
        println!("lower by thinning: {:#?}", self.thinned);
        let left_out: Vec<&String> = self.left_out.iter().map(|said| &said.what).collect();
        println!("lower by a text not supported: {left_out:#?}");
    }
}

/// The forward search's finished odds, the cards whose text it left out, and what is wrong with how it
/// counted cards together.
fn forward_odds(question: &Question, with: With) -> (f64, Vec<Print>, Option<String>) {
    match forward_with(question, with, &|_| false, &mut |_| {}).unwrap() {
        Found::Odds(found) => {
            assert!(found.whole);
            let apart = &found.work.told_apart;
            let wrong = (!apart.is_empty()).then(|| format!("counted as alike, then told apart: {apart:?}"));
            // A card with no card file is named too, but the exhaustive search doesn't play it either.
            let filed = |n: &&NotSupported| n.wholly && n.this_turn && cards::of(&n.card).is_some();
            let left_out = found.not_supported.iter().filter(filed);
            (found.odds, left_out.map(|n| n.card.clone()).collect(), wrong)
        }
        Found::AlreadyTrue => unreachable!("the exhaustive search says it isn't"),
    }
}

/// `all_off`: the plain reference is itself compared with the search that has every speed-up off.
fn check(case: &Case, all_off: bool, cap: u64, out: &Mutex<Checked>) {
    let s = case.board.build();
    let record = s.record().clone();
    out.lock().unwrap().boards += 1;
    let said = |what: String| Said {
        board: case.name(),
        what,
    };
    for goal in &case.goals {
        let began = std::time::Instant::now();
        let what = format!("{}, {}", case.name(), serde_json::to_string(goal).unwrap());
        let question = Question {
            cards: cards(),
            record: &record,
            node: record.main_line_end(),
            goal,
            horizon: Horizon::ThisTurn,
            going: None,
            speed_ups: PLAIN,
            expand: Expand::SHOWN,
            thinning: Thinning::None,
        };
        let found = odds_with_known_cards(&question, PLAIN, cap);
        let most = match found {
            Ok((GoalOdds::Odds { odds }, _)) => odds,
            Ok((GoalOdds::AlreadyTrue, _)) => continue,
            Err(SolveError::TooBig) => {
                println!("TOO BIG: {what}");
                out.lock().unwrap().too_big.push(said(what));
                continue;
            }
            Err(e) => panic!("{what}: {e:?}"),
        };
        let (odds, left_out, apart) = forward_odds(&question, With::default());
        // The bound only says when to stop.
        let no_bound = With {
            no_bound: true,
            ..With::default()
        };
        let (without, ..) = forward_odds(&question, no_bound);
        // Nor does it matter whether a draw starts in few groups or in all of them.
        let fine_groups = With {
            fine_groups: true,
            ..With::default()
        };
        let (fine, ..) = forward_odds(&question, fine_groups);
        // Or whether cards to pay with are left to the last passes.
        let always_to_pay = With {
            always_to_pay: true,
            ..With::default()
        };
        let (paid, ..) = forward_odds(&question, always_to_pay);
        let lower = odds < most - 1e-9;
        // Worked out once, for the search and for the texts it left out.
        let least = |texts: &[Print]| without_thinning_or(&question, PLAIN, 20 * MOST, texts);
        let with_all = lower.then(|| least(&[]));
        let mut now = Checked::default();
        now.questions += 1;
        now.open += (most > 0.0 && most < 1.0) as usize;
        now.wrong
            .extend(apart.map(|apart| said(format!("{what}: {apart}"))));
        if (odds - without).abs() > 1e-9 {
            now.wrong
                .push(said(format!("{what}: {odds}, without the bound {without}")));
        }
        if (odds - fine).abs() > 1e-9 {
            now.wrong.push(said(format!(
                "{what}: {odds}, with every group from the start {fine}"
            )));
        }
        if (odds - paid).abs() > 1e-9 {
            now.wrong.push(said(format!(
                "{what}: {odds}, with cards to pay with in every pass {paid}"
            )));
        }
        match with_all {
            _ if odds > most + 1e-9 => now.wrong.push(said(format!("{what}: {odds} over {most}"))),
            None => {}
            Some(Ok((_, least))) if odds >= least - 1e-9 => {
                now.thinned
                    .push(format!("{what}: {odds}, {most}, {least} without thinning"));
            }
            Some(Ok(_))
                if !left_out.is_empty()
                    && least(&left_out).is_ok_and(|(_, without)| odds >= without - 1e-9) =>
            {
                now.left_out
                    .push(said(format!("{what}: {odds} under {most}, without {left_out:?}")));
            }
            Some(least) => now.wrong.push(said(format!(
                "{what}: {odds} under {most}, without thinning {least:?}"
            ))),
        }
        if all_off {
            match odds_with_known_cards(&question, SpeedUps::NONE, MOST_ALL_OFF) {
                Ok((GoalOdds::Odds { odds }, _)) => {
                    now.all_off += 1;
                    if (odds - most).abs() > 1e-9 {
                        now.wrong.push(said(format!(
                            "{what}: the plain reference {most}, with no speed-up {odds}"
                        )));
                    }
                }
                Err(SolveError::TooBig) => {}
                other => panic!("{what}: {other:?}"),
            }
        }
        let mut out = out.lock().unwrap();
        out.questions += now.questions;
        out.open += now.open;
        out.thinned.extend(now.thinned);
        out.left_out.extend(now.left_out);
        // As they are found, so that a run that is stopped has said them.
        for wrong in &now.wrong {
            println!("WRONG: {}", wrong.what);
        }
        out.wrong.extend(now.wrong);
        out.all_off += now.all_off;
        out.slow.push((began.elapsed().as_millis(), what));
    }
}

/// Does it for each of them, on half the computer's threads.
pub(super) fn on_threads<T: Sync>(all: &[T], each: &(dyn Fn(&T) + Sync)) {
    let next = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism()
        .map_or(4, |n| n.get() / 2)
        .max(1);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            let work = || {
                while let Some(one) = all.get(next.fetch_add(1, Ordering::SeqCst)) {
                    each(one);
                }
            };
            std::thread::Builder::new()
                .stack_size(256 << 20)
                .spawn_scoped(scope, work)
                .unwrap();
        }
    });
}

/// Every `every`th of the boards.
pub(super) fn run(cases: &[Case], every: usize, all_off: bool, cap: u64) -> Checked {
    let out = Mutex::new(Checked::default());
    let sample: Vec<&Case> = cases.iter().step_by(every).collect();
    on_threads(&sample, &|case| check(case, all_off, cap, &out));
    let mut out = out.into_inner().unwrap();
    out.slow.sort();
    out.slow.reverse();
    println!(
        "{} boards, {} questions ({} neither 0% nor 100%), {} lower by thinning, {} by a text not supported, {} too big, {} wrong",
        out.boards,
        out.questions,
        out.open,
        out.thinned.len(),
        out.left_out.len(),
        out.too_big.len(),
        out.wrong.len()
    );
    if all_off {
        println!(
            "{} of the questions asked with every speed-up off too, at most {MOST_ALL_OFF} positions each",
            out.all_off
        );
    }
    out
}

/// Lillie's Determination draws 8 of the 11 cards once the hand is shuffled in: Solrock 8/11. Of
/// the other 3/11, the Knock Out Stamp Item is among the 8 drawn from the 10 other cards 8/10 of
/// the time, and draws 5 of the 10 there are then. It only draws, so a pass of the search with
/// no draw left counts it with the cards that don't matter: that pass isn't the last.
#[test]
fn a_card_that_only_draws_found_by_a_draw_is_played() {
    let board = Board {
        pokemon: vec![InPlayNow {
            stack: vec![RIOLU],
            attached: Vec::new(),
        }],
        hand: vec![FIGHTING, LILLIES_DETERMINATION, KNOCK_OUT_STAMP_ITEM],
        deck: [&[SOLROCK][..], &[FILLER; 7]].concat(),
        knocked_out: true,
        ..Board::default()
    };
    let odds = super::described::searched(&board.build(), &in_hand(SOLROCK, 1), None).odds;
    let by_hand = 8.0 / 11.0 + 3.0 / 11.0 * 8.0 / 10.0 * 5.0 / 10.0;
    assert!(close(odds, by_hand), "{odds}, {by_hand}");
}

/// Secret Box, known to be on the bottom of the deck, costs 3 other cards. Poké Pad shuffles the deck, and
/// has to take a Pokémon too, though no goal asks for one: without it the hand is a card short. That leaves
/// 12 cards, and Drakloak looks at 2: Air Balloon, or Secret Box to search for it, is there in
/// 1 - (10 x 9) / (12 x 11) = 7/22.
#[test]
fn a_search_played_to_shuffle_the_deck_takes_a_card_to_pay_with() {
    const DREEPY: &str = "ASC-158";
    const DRAKLOAK: &str = "ASC-159";
    const SECRET_BOX: &str = "TWM-163";
    const AIR_BALLOON: &str = "ASC-181";
    let pokemon = |stack: &[&'static str]| InPlayNow {
        stack: stack.to_vec(),
        attached: Vec::new(),
    };
    let board = Board {
        pokemon: vec![pokemon(&[RIOLU]), pokemon(&[DREEPY, DRAKLOAK])],
        hand: vec![FIGHTING, POKE_PAD],
        deck: [&[SOLROCK, AIR_BALLOON][..], &[FILLER; 10]].concat(),
        bottom: vec![SECRET_BOX],
        ..Board::default()
    };
    let odds = super::described::searched(&board.build(), &in_hand(AIR_BALLOON, 1), None).odds;
    assert!(close(odds, 7.0 / 22.0), "{odds}");
}

/// The cards whose text isn't read: the Unclassified Item, and Crobat, which asks which Supporter was played this turn.
const NOT_READ: [&str; 2] = [CROBAT, UNCLASSIFIED_ITEM];

/// No odds are wrong, and few questions are too big to ask. The only card files with a text not
/// read are those of `NOT_READ`: a word that comes to be not known shows here.
pub(super) fn assert_right(out: &Checked) {
    report(problems(out, out.questions / 10));
}

/// The same for a full run, where no question may be too big.
pub(super) fn assert_right_and_all_asked(out: &Checked) {
    report(problems(out, 0));
}

fn report(problems: Vec<String>) {
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// Everything wrong with a run, each with its questions, wrong odds first: one kind never hides another.
/// Then the filter that asks those boards alone.
fn problems(out: &Checked, most_too_big: usize) -> Vec<String> {
    // A board can have more than one of them.
    let other = |said: &&Said| {
        let (_, without) = said.what.rsplit_once("without ").unwrap();
        let cards: Vec<String> = serde_json::from_str(without).unwrap();
        !cards.iter().all(|card| NOT_READ.contains(&card.as_str()))
    };
    let not_known: Vec<&Said> = out.left_out.iter().filter(other).collect();
    let too_big = if out.too_big.len() > most_too_big {
        &out.too_big[..]
    } else {
        &[]
    };
    let kinds: [(&str, Vec<&Said>); 3] = [
        ("wrong", out.wrong.iter().collect()),
        ("lower by a text that should be read", not_known),
        ("too big", too_big.iter().collect()),
    ];
    let boards: BTreeSet<&str> = kinds
        .iter()
        .flat_map(|(_, all)| all)
        .map(|s| s.board.as_str())
        .collect();
    let found = kinds.iter().filter(|(_, all)| !all.is_empty());
    let found = found.map(|(kind, all)| {
        let what: Vec<&String> = all.iter().map(|said| &said.what).collect();
        format!("{} {kind}: {what:#?}", what.len())
    });
    let alone = out.by_hand.filter(|_| !boards.is_empty());
    found
        .chain(alone.map(|run| again(run, "BOARD", boards.iter().copied())))
        .collect()
}

#[test]
fn a_run_with_several_problems_reports_them_all() {
    let said = |board: &str, what: &str| Said {
        board: board.into(),
        what: format!("{board}: {what}"),
    };
    let out = Checked {
        questions: 100,
        wrong: vec![said("board A", "0.5 over 0.25")],
        left_out: vec![
            said(
                "board B",
                &format!("0 under 0.5, without [\"{UNCLASSIFIED_ITEM}\"]"),
            ),
            said("board C", "0 under 0.5, without [\"SVI-1\"]"),
        ],
        too_big: vec![said("board D", "")],
        ..Checked::default()
    };
    let all = problems(&out, 0);
    assert_eq!(all.len(), 3, "{all:#?}");
    assert!(
        all[0].contains("1 wrong") && all[0].contains("board A"),
        "{all:#?}"
    );
    assert!(
        all[1].contains("board C") && !all[1].contains("board B"),
        "{all:#?}"
    );
    assert!(all[2].contains("board D"), "{all:#?}");
    assert_eq!(
        problems(&out, 10).len(),
        2,
        "a few too big are allowed in the suite"
    );
    // The boards that failed alone, in the by-hand run that has them.
    let all = problems(&out.in_run("every_pair_of"), 0);
    assert_eq!(
        all[3],
        "These alone:\nBOARD=\"board A;board C;board D\" cargo test --lib every_pair_of -- --ignored --nocapture"
    );
}

/// `BOARDS_IN_SUITE` of the boards; the rest by hand, below.
#[test]
fn a_card_by_a_route_has_the_plain_references_odds() {
    let cases = cases();
    let every = cases.len().div_ceil(BOARDS_IN_SUITE);
    assert_right(&run(&cases, every, false, MOST_IN_SUITE).in_run(EVERY_CARD));
}

/// The by-hand runs, as `cargo test --lib` finds each.
const EVERY_CARD: &str = "every_card_by";
const TO_DRAW: &str = "a_board_with_a_card_to_draw";
const UNKNOWN_PRIZES: &str = "every_board_with_unknown_prizes";
const KNOWN_PLACES: &str = "is_brought_by_every_kind_of_move";

/// The boards as the player sees them before they looked at their deck: the 6 prizes are any of the deck's cards
/// and 6 fillers. Each question that asks for several things at once is also asked for any one of them, where
/// which play comes next may depend on the prizes a play shows.
fn with_unknown_prizes(cases: impl Iterator<Item = Case>) -> Vec<Case> {
    let unknown = |mut case: Case| {
        case.board.prizes_unknown = true;
        let any = |goal: &Goal| match goal {
            Goal::And { parts } => Some(Goal::Or { parts: parts.clone() }),
            _ => None,
        };
        let any: Vec<Goal> = case.goals.iter().filter_map(any).collect();
        case.goals.extend(any);
        case
    };
    cases.map(unknown).collect()
}

/// The boards of one card but those of one in a known place that is put on top and then drawn: most of their
/// questions are too big with the prizes unknown. They are asked with them known (`EVERY_CARD`).
fn small_enough_with_unknown_prizes() -> Vec<Case> {
    let too_big = |case: &Case| {
        let (start, by) = &case.cards[0].1;
        let on_top = by.first().is_some_and(|kind| kind.1 == Spot::DeckTop);
        matches!(start, Spot::DeckTop | Spot::DeckBottom) && on_top && by.len() > 1
    };
    let mut out = cases();
    out.retain(|case| !too_big(case));
    out
}

/// `UNKNOWN_IN_SUITE` of the boards of one card and of two, half each; the rest by hand, below.
#[test]
fn a_board_whose_prizes_the_player_doesnt_know_has_the_plain_references_odds() {
    let of_one = small_enough_with_unknown_prizes();
    let every = of_one.len().div_ceil(UNKNOWN_IN_SUITE / 2);
    let of_two = super::every_pair::some_of_cards(|a, b| a != b, UNKNOWN_IN_SUITE / 2);
    let boards = with_unknown_prizes(of_one.into_iter().step_by(every).chain(of_two));
    let out = run(&boards, 1, false, MOST_IN_SUITE);
    assert_right(&out.in_run(UNKNOWN_PRIZES));
}

/// All of them, or with `EVERY` one in that many.
#[test]
#[ignore = "the full run, by hand"]
fn every_board_with_unknown_prizes_has_the_plain_references_odds() {
    let every = std::env::var("EVERY").map_or(1, |n| n.parse().unwrap());
    let all = || {
        with_unknown_prizes(
            small_enough_with_unknown_prizes()
                .into_iter()
                .chain(super::every_pair::all_cases()),
        )
    };
    let began = std::time::Instant::now();
    let out = run(&by_hand(all, all), every, true, 3_000).in_run(UNKNOWN_PRIZES);
    println!("{} s", began.elapsed().as_secs());
    out.print();
    assert_right(&out);
}

/// Every board. Prints where each card isn't and why, and the odds that are lower by thinning.
#[test]
#[ignore = "the full run, by hand (about six minutes)"]
fn every_card_by_every_route_has_the_plain_references_odds() {
    let mut why: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for def in defs() {
        for (start, kind, reason) in left_out(def.print) {
            let by = kind.map_or(String::new(), |(_, to, by)| format!(" to {to:?}{}", by.said()));
            let cards = why.entry(format!("from {start:?}{by}: {reason}")).or_default();
            cards.push(def.name);
        }
    }
    for (what, cards) in &why {
        let some = cards.iter().take(8).copied().collect::<Vec<_>>().join(", ");
        println!("{what}: {} cards ({some}…)", cards.len());
    }
    let began = std::time::Instant::now();
    let out = run(&by_hand(cases, cases), 1, true, MOST).in_run(EVERY_CARD);
    println!("{} s", began.elapsed().as_secs());
    out.print();
    assert_right_and_all_asked(&out);
}

/// The boards of one card with what it needs to draw, one in 8 but with a filter, and those of three cards.
#[test]
#[ignore = "by hand"]
fn a_board_with_a_card_to_draw_has_the_plain_references_odds() {
    let began = std::time::Instant::now();
    let and_three = |every| {
        let some = to_draw().into_iter().step_by(every);
        some.chain(super::every_pair::three_cards()).collect()
    };
    let boards = by_hand(|| and_three(8), || and_three(1));
    let out = run(&boards, 1, true, 3_000).in_run(TO_DRAW);
    println!("{} s", began.elapsed().as_secs());
    out.print();
    assert_right(&out);
}
