//! The holes list (ADR 0009, pillar 8, "The holes list"; ADR 0013): every type the card DSL
//! builds, every zone the engine has for a card, and every rule of the game that moves cards
//! without a play, sorted once, by exhaustive matches with no catch-all: a new variant or field
//! doesn't compile until it is sorted here. Each value is one of:
//!
//! - **read**, and as what: a move, a need, a limit, a change to a piece the engine judges, an
//!   amount, a filter, steps (the shape of a script), or a place;
//! - **not read yet** (a hole): what is missing, for the values of its fields it says, and where
//!   the answer names it: for the decklist (the map can't see the line anywhere, so a decklist
//!   holding the word counts a case not judged yet at the root and the ceiling is the goal's,
//!   #180), where a line meets it (the way is on the map, and a line that reaches it is a case
//!   not judged yet: #198, `Unjudged`), or by the word it sits in (a condition, a rule of the
//!   game);
//! - **nothing the map needs**, with the reason: it changes nothing a piece or a way is about.
//!
//! A word read for only some of the values its fields hold is a hole for the others. A word is
//! sorted for what it does wherever it is written; where it is played from is its source's
//! (`source_played_this_turn`): an attack ends the turn, a damaged trigger fires during the
//! opponent's turn, so the catalogue doesn't walk them.
//!
//! The catalogue's holes for a decklist (`holes_of`) are read from here. The list, by DSL word
//! as card files write it, is `holes.md` beside this file, written by this module's test.

use crate::cards::dsl::AttackRules;
use crate::cards::{
    Ability, AttachTrigger, BenchTrigger, CardDef, CardEffect, DamagedTrigger, Provides, Script,
};
use crate::engine::continuous::Source as From;
use crate::engine::{
    Amount, Condition, ContinuousEffect, ContinuousKind, CostChange, Count, CountersOn, DamageCount, Each,
    Effect, Filter, Flips, InPlay, KnockedOutBy, Lockout, ModifierKind, Prevented, Prizes, Property,
    Restriction, Role, Stage, Target, Trigger, Type, Whose,
};
use crate::game::action::{ConditionKind, Zone};
use crate::solver::facts::Spot;

/// What a word is read as.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum As {
    /// Cards moved from one place to another.
    Move,
    /// Something a way needs.
    Need,
    /// A limit of the turn or of a Pokémon.
    Limit,
    /// A change to a piece the engine judges (the Retreat Cost paid), applied on a copy.
    Judged,
    /// How many.
    Amount,
    /// The cards a piece counts, narrowed.
    Filter,
    /// The shape of a script: its steps, each read on its own.
    Steps,
    /// A place a piece is about.
    Place,
}

/// Where the answer names a hole.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Named {
    /// For the decklist: the map can't see the line anywhere, so a decklist holding the word
    /// has a case not judged yet at the root (#180).
    Decklist,
    /// Where a line meets it: the way is on the map and is not judged yet there (#198).
    WhereMet,
    /// By the word it is written in or brought by.
    ByWord,
}

/// How one value of a DSL type is read by the map.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Sort {
    Read(As, &'static str),
    Hole(Named, &'static str),
    Nothing(&'static str),
}

use As::*;
use Named::*;
use Sort::{Hole, Nothing, Read};

const OPPONENTS: &str = "only the opponent's cards: no piece is about the opponent's side";
const DAMAGE: &str = "damage: no piece is about damage";
const ATTACKS: &str = "an attack's damage or use: no piece is about attacks";
const PILLAR_3: &str = "what it stops or lifts is another card's effect on a play: the engine's, and a refused \
                        play drops the line (pillar 3)";
const KNOCK_OUT: &str = "a Knock Out it brings: Prize cards taken into the hand and the Pokémon with its cards \
                         to a discard pile, rules of the game the map doesn't read yet";
const CONDITION: &str = "a condition the map doesn't read as a piece yet (ADR 0013): named as the word it is \
                         written in says (`provided`: where met; `when`, `instead`: for the decklist)";

// ---- places --------------------------------------------------------------------------------

/// How the map reads a zone the engine has for a card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Place {
    /// A place of the map.
    Of(Spot),
    /// Attached to a Pokémon: a place of the map, on the Active or on the Bench by where the
    /// Pokémon is.
    OnPokemon,
    /// Not a place of the map yet.
    NotYet(&'static str),
    /// No place a piece is about.
    Nowhere(&'static str),
}

/// Every zone of the engine, sorted.
pub(crate) fn place(zone: Zone) -> Place {
    match zone {
        Zone::Hand => Place::Of(Spot::Hand),
        Zone::Deck => Place::Of(Spot::Deck),
        Zone::Discard => Place::Of(Spot::Discard),
        Zone::Active => Place::Of(Spot::Active),
        Zone::Bench => Place::Of(Spot::Bench),
        Zone::Stadium => Place::Of(Spot::Stadium),
        Zone::Attached { .. } => Place::OnPokemon,
        Zone::DeckTop | Zone::DeckBottom => {
            Place::NotYet("a known top or bottom of the deck: the map reads the deck as one pool")
        }
        Zone::Prizes => Place::NotYet(
            "the Prize cards: an unknown one is read as in the deck until the player looks at it \
             (`Piece::InDeck`), a known one has no piece",
        ),
        Zone::LostZone => Place::NotYet("the Lost Zone"),
        Zone::Stack { .. } => Place::NotYet("under an evolved Pokémon: the cards it evolved from"),
        Zone::Pending => Place::Nowhere("a card being played or looked at: between places for one play"),
    }
}

/// The place of the map a zone an effect names is, if it is one by itself.
pub(crate) fn spot(zone: Zone) -> Option<Spot> {
    match place(zone) {
        Place::Of(spot) => Some(spot),
        Place::OnPokemon | Place::NotYet(_) | Place::Nowhere(_) => None,
    }
}

fn place_sort(place: Place) -> Sort {
    match place {
        Place::Of(Spot::Hand) => Read(As::Place, "the hand"),
        Place::Of(Spot::Deck) => Read(As::Place, "the deck, as the player knows it"),
        Place::Of(Spot::Discard) => Read(As::Place, "the discard pile"),
        Place::Of(Spot::Active) => Read(As::Place, "the Active Spot, a Pokémon by its top card"),
        Place::Of(Spot::Bench) => Read(As::Place, "the Bench, a Pokémon by its top card"),
        Place::Of(Spot::Stadium) => Read(As::Place, "the Stadium in play"),
        Place::Of(Spot::OnActive | Spot::OnBench) | Place::OnPokemon => {
            Read(As::Place, "attached to the Active, or to a Benched Pokémon")
        }
        Place::NotYet(what) => Hole(ByWord, what),
        Place::Nowhere(why) => Nothing(why),
    }
}

// ---- rules of the game that move cards without a play ---------------------------------------

/// A rule of the game that moves cards without being a play.
#[cfg_attr(not(test), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Rule {
    /// A Pokémon Knocked Out goes with its cards to its owner's discard pile.
    KnockOut,
    /// Prize cards into the hand of the player who Knocked Out a Pokémon.
    PrizesTaken,
    /// A Benched Pokémon to the Active Spot when the Active leaves play.
    Promotion,
    /// The draw at the start of a turn.
    TurnDraw,
    /// Setup: the opening hands, mulligans, the Active and Bench placed, the Prize cards set.
    Setup,
    /// Pokémon Checkup between turns (its Knock Outs are `KnockOut`).
    Checkup,
}

#[cfg(test)]
const RULES: [Rule; 6] = [
    Rule::KnockOut,
    Rule::PrizesTaken,
    Rule::Promotion,
    Rule::TurnDraw,
    Rule::Setup,
    Rule::Checkup,
];

#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn rule(rule: Rule) -> Sort {
    match rule {
        Rule::KnockOut => Hole(
            ByWord,
            "the Pokémon and its cards to its owner's discard pile: named by the word whose damage \
             brings it (`damage_counters`, `self_damage`, `damage_for_each`)",
        ),
        Rule::PrizesTaken => Hole(
            ByWord,
            "Prize cards into the hand, a place the map has no piece for yet: named by the word \
             whose damage brings the Knock Out",
        ),
        Rule::Promotion => Read(
            Move,
            "a Benched Pokémon to the Active Spot, with a move of the player's Active out of play \
             (an Ability's own Pokémon)",
        ),
        Rule::TurnDraw => Nothing("before any play of the turn: the position the map starts from holds it"),
        Rule::Setup => Nothing("before the first turn"),
        Rule::Checkup => Nothing("between turns, after the turn the map is about"),
    }
}

// ---- effects -------------------------------------------------------------------------------

/// The effect's own sort (not of the effects inside it: `inner`).
pub(crate) fn effect(effect: &Effect) -> Sort {
    match effect {
        Effect::Discard {
            from,
            count: _,
            filter: _,
        } => {
            if place(*from) == Place::Of(Spot::Hand) {
                Read(Move, "the chosen cards from the hand to the discard pile")
            } else {
                Hole(Decklist, "a discard from somewhere other than the hand")
            }
        }
        Effect::Search {
            from,
            filter: _,
            count: _,
            to,
            reveal: _,
        } => match (spot(*from), spot(*to)) {
            (Some(_), Some(_)) => Read(Move, "the chosen cards from where it looks to where it puts them"),
            (None, _) | (_, None) => Hole(Decklist, "a search from or to a place the map has no piece for"),
        },
        Effect::ShuffleDeck => Nothing("the deck's order: the map reads the deck as one pool"),
        Effect::SwitchActive {
            whose,
            filter: _,
            active: _,
        } => match whose {
            Whose::Yours => Read(
                Move,
                "a Benched Pokémon to the Active Spot and the Active to the Bench, each through its \
                 filter; an Active of a kind is a need",
            ),
            Whose::Opponents => Nothing(OPPONENTS),
        },
        Effect::ShuffleHandIntoDeck { each_player: _ } => Hole(Decklist, "the hand shuffled into the deck"),
        Effect::EvolveSkippingStage1 => Hole(
            Decklist,
            "a Stage 2 from the hand evolving a Basic, skipping the Stage 1",
        ),
        Effect::Draw {
            count: _,
            instead,
            each_player: _,
        } => match instead {
            None => Read(
                Move,
                "cards from the deck to the hand, whichever come off it (the opponent's draw, \
                 `each_player`, is their side's)",
            ),
            Some(_) => Hole(
                Decklist,
                "a draw with an amount under a condition (`instead`): no way makes the condition \
                 hold first",
            ),
        },
        Effect::When { condition: _, then } => match self::effect(then) {
            Nothing(_) => Nothing("its effect is nothing the map needs, so its condition isn't either"),
            Read(..) | Hole(..) => Hole(
                Decklist,
                "the condition of a `when` isn't a need of the effect inside it: no way makes it \
                 hold first",
            ),
        },
        Effect::ShuffleThisPokemonIntoDeck => Hole(
            Decklist,
            "the cards attached to the Pokémon, shuffled into the deck with it (the Pokémon is read)",
        ),
        Effect::SpecialCondition { whose, condition } => special_condition(*whose, *condition),
        Effect::FlipCoin { heads: _ } => Read(
            Steps,
            "a chance step on the way; heads' effect read as the play's",
        ),
        Effect::DrawUntil { hand_size: _ } => Hole(
            Decklist,
            "an amount that reads the hand's size (`draw_until`): a play that changes it for a \
             bigger draw serves no way (#160)",
        ),
        Effect::MoreDamageThisTurn { amount: _ } => Nothing(DAMAGE),
        Effect::Lockout(l) => lockout(*l),
        Effect::Lasting(_) => Nothing("in force during a later turn, not this one: an attack ends the turn"),
        Effect::DrawFor { count: _, each: e } => each(*e),
        Effect::Attach {
            from,
            filter: _,
            to,
            onto: _,
        } => {
            if (place(*from), place(*to)) == (Place::Of(Spot::Discard), Place::Of(Spot::Bench)) {
                Read(Move, "a card from the discard pile onto a Benched Pokémon")
            } else {
                Hole(
                    Decklist,
                    "an attachment from somewhere other than the discard pile, or to the Active",
                )
            }
        }
        Effect::MoveAttached { filter: _ } => Hole(
            Decklist,
            "a card moved between two Benched Pokémon (read from a Benched Pokémon to the Active \
             and back)",
        ),
        Effect::Devolve { filter: _ } => {
            Hole(Decklist, "Evolution cards from a Pokémon in play into the hand")
        }
        Effect::HandToDeckBottom { whose } => match whose {
            Whose::Yours => Hole(Decklist, "the hand put on the bottom of the deck"),
            Whose::Opponents => Nothing(OPPONENTS),
        },
        Effect::OpponentDraws { count: _ } => Nothing(OPPONENTS),
        Effect::DiscardTools { count: _ } => Read(
            Move,
            "the chosen Pokémon Tools of the player's, from their Pokémon in play to the discard \
             pile (the opponent's are their side's)",
        ),
        Effect::Modes(_) => Read(Steps, "each mode's steps read as their own entry"),
        Effect::ThisTurn(e) => continuous(e),
        Effect::SelfDamage { amount: _ } | Effect::AttackDamage { per: _, count: _ } => {
            Hole(Decklist, KNOCK_OUT)
        }
        Effect::Counters { per: _, count: _, on } => counters_on(*on),
        Effect::MoveCounters {
            count: _,
            from: _,
            one_source: _,
            to: _,
        } => Hole(Decklist, KNOCK_OUT),
        Effect::Unclassified => Hole(Decklist, "an effect of a kind not classified"),
    }
}

/// The effects that run inside this one: `When`'s `then`, `FlipCoin`'s `heads`, each step of
/// each mode.
fn inner(effect: &Effect) -> Vec<&Effect> {
    match effect {
        Effect::When { then, .. } => vec![then],
        Effect::FlipCoin { heads } => heads.as_deref().into_iter().collect(),
        Effect::Modes(modes) => modes.iter().flatten().collect(),
        Effect::Discard { .. }
        | Effect::Search { .. }
        | Effect::ShuffleDeck
        | Effect::SwitchActive { .. }
        | Effect::ShuffleHandIntoDeck { .. }
        | Effect::EvolveSkippingStage1
        | Effect::Draw { .. }
        | Effect::ShuffleThisPokemonIntoDeck
        | Effect::SpecialCondition { .. }
        | Effect::DrawUntil { .. }
        | Effect::MoreDamageThisTurn { .. }
        | Effect::Lockout(_)
        | Effect::Lasting(_)
        | Effect::DrawFor { .. }
        | Effect::Attach { .. }
        | Effect::MoveAttached { .. }
        | Effect::Devolve { .. }
        | Effect::HandToDeckBottom { .. }
        | Effect::OpponentDraws { .. }
        | Effect::DiscardTools { .. }
        | Effect::ThisTurn(_)
        | Effect::SelfDamage { .. }
        | Effect::AttackDamage { .. }
        | Effect::Counters { .. }
        | Effect::MoveCounters { .. }
        | Effect::Unclassified => Vec::new(),
    }
}

fn special_condition(whose: Whose, condition: ConditionKind) -> Sort {
    match (whose, condition) {
        (
            Whose::Opponents,
            ConditionKind::Asleep
            | ConditionKind::Paralyzed
            | ConditionKind::Poisoned
            | ConditionKind::Burned
            | ConditionKind::Confused,
        ) => Nothing(OPPONENTS),
        (Whose::Yours, ConditionKind::Asleep | ConditionKind::Paralyzed) => Nothing(PILLAR_3),
        (Whose::Yours, ConditionKind::Poisoned | ConditionKind::Burned | ConditionKind::Confused) => {
            Nothing("damage between turns, or a coin flip to attack: no piece is about either")
        }
    }
}

fn lockout(lockout: Lockout) -> Sort {
    match lockout {
        Lockout::ThisPokemonCantUse(_) | Lockout::ThisPokemonCantAttack => {
            Nothing("a \"can't\" in force during the player's next turn, not this one")
        }
        Lockout::DefendingCantAttack | Lockout::DefendingCantRetreat | Lockout::OpponentCantPlayItems => {
            Nothing(OPPONENTS)
        }
    }
}

fn each(each: Each) -> Sort {
    match each {
        Each::Benched(_) => Hole(
            Decklist,
            "a draw for each card at a place (a Bench): an amount that reads the size of a place, \
             so a play that changes it for a bigger draw serves no way (#160)",
        ),
        Each::Discarded => Hole(
            Decklist,
            "a draw for each card an earlier step discarded: an amount counted from an earlier \
             step's result, whose cards aren't a need of the draw",
        ),
    }
}

fn counters_on(on: CountersOn) -> Sort {
    match on {
        CountersOn::OpponentsActive
        | CountersOn::OpponentsBenched
        | CountersOn::AttackingPokemon
        | CountersOn::ThatPokemon => Hole(Decklist, KNOCK_OUT),
    }
}

fn damage_count(count: DamageCount) -> Sort {
    match count {
        DamageCount::Heads(f) => flips(f),
        DamageCount::PrizesTaken(_) | DamageCount::CardsInHand(_) => {
            Nothing("an amount of damage: no piece is about damage")
        }
    }
}

fn flips(flips: Flips) -> Sort {
    match flips {
        Flips::Coins(_) | Flips::UntilTails => {
            Nothing("coin flips for an amount of damage: no piece is about damage")
        }
    }
}

/// How many cards a step takes. Its minimum is private (`Count::least`), so it is read whole.
fn count(count: Count) -> Sort {
    let _ = (count.max, count.up_to, count.least(false));
    Read(
        Amount,
        "between a minimum and a maximum, asked by the engine as it runs the play; a way serves a \
         piece of one card",
    )
}

// ---- conditions ----------------------------------------------------------------------------

fn condition(condition: Condition) -> Sort {
    match condition {
        Condition::PrizesRemaining { whose: _, n: _ }
        | Condition::PrizesAtMost { whose: _, n: _ }
        | Condition::KnockedOutLastTurn
        | Condition::DrewCards
        | Condition::InPlayNamed { name: _, bench: _ }
        | Condition::PutAnyInDeck
        | Condition::ThisPokemonActive
        | Condition::Switched
        | Condition::StadiumInPlay(_)
        | Condition::ThisPokemonHasEnergy(_) => Hole(ByWord, CONDITION),
    }
}

// ---- filters -------------------------------------------------------------------------------

fn filter(filter: &Filter) -> Vec<Sort> {
    let Filter { all, or } = filter;
    let mut out: Vec<Sort> = all.iter().map(property).collect();
    if let Some(or) = or {
        out.push(Read(As::Filter, "either filter passes"));
        out.extend(self::filter(or));
    }
    if out.is_empty() {
        out.push(Read(As::Filter, "every card passes"));
    }
    out
}

fn property(property: &Property) -> Sort {
    const DATA: &str = "a property of the card data a piece's cards are narrowed by (`Group::and`)";
    match property {
        Property::Pokemon
        | Property::Evolution
        | Property::Energy
        | Property::HpAtMost(_)
        | Property::NoRuleBox
        | Property::Supporter
        | Property::Item
        | Property::Tool
        | Property::Stadium
        | Property::BasicEnergy
        | Property::Tera
        | Property::Ancient
        | Property::Ex
        | Property::Trainers(_)
        | Property::NotNamed(_)
        | Property::NotOfType(_) => Read(As::Filter, DATA),
        Property::Stage(s) => stage(*s),
        Property::OfType(t) => type_(*t),
    }
}

fn stage(stage: Stage) -> Sort {
    match stage {
        Stage::Basic | Stage::Stage1 | Stage::Stage2 => Read(As::Filter, "a Pokémon card's printed stage"),
    }
}

fn type_(t: Type) -> Sort {
    match t {
        Type::Grass
        | Type::Fire
        | Type::Water
        | Type::Lightning
        | Type::Psychic
        | Type::Fighting
        | Type::Darkness
        | Type::Metal
        | Type::Dragon
        | Type::Colorless => Read(
            As::Filter,
            "a type of the card data: a Pokémon's, or what an Energy provides",
        ),
    }
}

// ---- scripts, Abilities, triggers ----------------------------------------------------------

const PROVIDED: Sort = Hole(
    WhereMet,
    "a play's condition (`provided`) isn't a need of its ways: a play refused for it is not judged \
     yet where a line meets it (#198)",
);
const COST: Sort = Hole(
    WhereMet,
    "a cost (`only_if`) is read as a way of its own, not as what the play needs: a play refused \
     for it is not judged yet where a line meets it (#198)",
);
const STEPS: Sort = Read(Steps, "the steps, run in order, each read on its own");

/// The sorts of a script's parts and of every effect in it, inside ones included.
fn script(script: &Script, out: &mut Vec<Sort>) {
    let Script {
        conditions,
        costs,
        steps,
        rules,
        first_turn_going_first,
    } = script;
    out.extend(conditions.iter().map(|_| PROVIDED));
    out.extend(conditions.iter().map(|c| condition(*c)));
    out.extend(costs.iter().map(|_| COST));
    if !steps.is_empty() {
        out.push(STEPS);
    }
    for e in costs.iter().chain(steps) {
        walk(e, out);
    }
    out.extend(attack_rules(rules));
    if *first_turn_going_first {
        out.push(FIRST_TURN);
    }
}

const FIRST_TURN: Sort =
    Nothing("the first turn going first: a fact of the turn the engine checks, which no play changes");

/// The effect's sort, its fields', and those of the effects inside it, depth first.
fn walk(e: &Effect, out: &mut Vec<Sort>) {
    out.push(effect(e));
    fields(e, out);
    for e in inner(e) {
        walk(e, out);
    }
}

const REVEAL: Sort = Nothing("what the opponent sees: no piece is about it");
const ACTIVE_NEED: Sort = Read(
    Need,
    "an Active of a kind (`of_active`): the way needs one in the Active Spot",
);

/// The sorts of an effect's fields (its own sort is `effect`'s).
fn fields(e: &Effect, out: &mut Vec<Sort>) {
    match e {
        Effect::Discard {
            from,
            count: c,
            filter: f,
        } => {
            out.push(place_sort(place(*from)));
            out.push(count(*c));
            out.extend(filter(f));
        }
        Effect::Search {
            from,
            filter: f,
            count: c,
            to,
            reveal,
        } => {
            out.push(place_sort(place(*from)));
            out.push(place_sort(place(*to)));
            out.push(count(*c));
            out.extend(filter(f));
            if *reveal {
                out.push(REVEAL);
            }
        }
        Effect::SwitchActive {
            whose: _,
            filter: f,
            active,
        } => {
            out.extend(filter(f));
            if !active.is_any() {
                out.push(ACTIVE_NEED);
                out.extend(filter(active));
            }
        }
        Effect::Draw {
            count: _,
            instead,
            each_player: _,
        } => {
            if let Some((c, _)) = instead {
                out.push(condition(*c));
            }
        }
        Effect::When {
            condition: c,
            then: _,
        } => out.push(condition(*c)),
        Effect::Attach {
            from,
            filter: f,
            to,
            onto,
        } => {
            out.push(place_sort(place(*from)));
            out.push(place_sort(place(*to)));
            out.extend(filter(f));
            out.extend(filter(onto));
        }
        Effect::MoveAttached { filter: f } | Effect::Devolve { filter: f } => out.extend(filter(f)),
        Effect::DiscardTools { count: c } | Effect::MoveCounters { count: c, .. } => out.push(count(*c)),
        Effect::AttackDamage { per: _, count: c } => out.push(damage_count(*c)),
        Effect::Counters {
            per: _,
            count: c,
            on: _,
        } => out.extend(c.map(damage_count)),
        Effect::ThisTurn(c) => continuous_fields(c, out),
        Effect::Lasting(l) => continuous_fields(&l.effect, out),
        Effect::ShuffleDeck
        | Effect::ShuffleHandIntoDeck { .. }
        | Effect::EvolveSkippingStage1
        | Effect::ShuffleThisPokemonIntoDeck
        | Effect::SpecialCondition { .. }
        | Effect::FlipCoin { .. }
        | Effect::DrawUntil { .. }
        | Effect::MoreDamageThisTurn { .. }
        | Effect::Lockout(_)
        | Effect::DrawFor { .. }
        | Effect::HandToDeckBottom { .. }
        | Effect::OpponentDraws { .. }
        | Effect::Modes(_)
        | Effect::SelfDamage { .. }
        | Effect::Unclassified => {}
    }
}

fn attack_rules(rules: &AttackRules) -> Vec<Sort> {
    let AttackRules {
        unless,
        no_weakness_or_resistance,
        no_effects_on_defending,
    } = rules;
    let mut out = Vec::new();
    if unless.is_some() {
        out.push(Nothing(
            "whether an attack does anything: no piece is about attacks",
        ));
    }
    if *no_weakness_or_resistance || *no_effects_on_defending {
        out.push(Nothing(DAMAGE));
    }
    out
}

const ONCE: Sort = Read(
    Limit,
    "once a turn per Pokémon: the way needs one of the print that hasn't used it (`AbilityUnused`)",
);
const ACTIVATED: Sort = Read(
    Need,
    "used as a command: the way needs a Pokémon of the print in play",
);
const MAY: Sort = Hole(
    WhereMet,
    "\"you may\" on an Ability that fires on its own: part of that Ability's hole",
);
const NAMED_LIMIT: Sort = Read(
    Limit,
    "one Ability with this in its name a turn, for the player (`NamedAbilityNotUsed`)",
);
const KNOCKS_OUT_ITSELF: Sort = Nothing(
    "a mark another card's restriction reads (Damp): the engine's (pillar 3); the Knock Out isn't a step yet",
);

fn ability(ability: &Ability, out: &mut Vec<Sort>) {
    let Ability {
        once_per_turn,
        trigger: fires,
        may,
        one_per_turn_named,
        knocks_out_itself,
        script: steps,
    } = ability;
    out.push(if *once_per_turn { ONCE } else { ACTIVATED });
    if let Some(t) = fires {
        out.push(trigger(t));
    }
    if *may {
        out.push(MAY);
    }
    if one_per_turn_named.is_some() {
        out.push(NAMED_LIMIT);
    }
    if *knocks_out_itself {
        out.push(KNOCKS_OUT_ITSELF);
    }
    script(steps, out);
}

fn trigger(trigger: &Trigger) -> Sort {
    match trigger {
        Trigger::PutOntoBench(_) | Trigger::PlayedFromHandToEvolve => Hole(
            WhereMet,
            "an Ability that fires on its own: the play that fires it isn't proposed with it, so \
             its way is not judged yet where a line meets it (`Unjudged::Triggered`)",
        ),
    }
}

fn attach_trigger(trigger: &AttachTrigger, out: &mut Vec<Sort>) {
    let AttachTrigger { onto, script: steps } = trigger;
    out.push(match onto {
        None => Read(
            Need,
            "fired by the turn's attachment of the card from the hand: the way needs it in the \
             hand and the attachment not used",
        ),
        Some(_) => Hole(
            WhereMet,
            "its condition on the Pokémon it is attached to (`onto`) isn't a piece of the way: a \
             trigger that wouldn't fire there is not judged yet where a line meets it",
        ),
    });
    script(steps, out);
}

fn bench_trigger(trigger: &BenchTrigger) -> Sort {
    let BenchTrigger { on: _, script: _ } = trigger;
    Nothing(
        "fires by itself on a Pokémon put onto a Bench while the card is in play: never a way to \
         a piece; its script's words are sorted where they are written",
    )
}

fn damaged_trigger(trigger: &DamagedTrigger) -> Sort {
    let DamagedTrigger { holder: _, script: _ } = trigger;
    Nothing("fires when the holder is damaged by the opponent's attack: never during the player's turn")
}

// ---- continuous effects --------------------------------------------------------------------

/// A continuous effect, by its source and kind; one that applies only to the opponent's side
/// is theirs.
fn continuous(effect: &ContinuousEffect) -> Sort {
    let ContinuousEffect {
        source,
        target,
        condition: _,
        holder_is: _,
        when: _,
        kind,
    } = effect;
    let played = match source {
        From::ThisTurn => true,
        From::Attached | From::Ability | From::Stadium => false,
        From::Attack(_) => return Nothing("its attack's own cost: no piece is about attacks"),
        From::LeftByAttack => {
            return Nothing("in force during a later turn, not this one: an attack ends the turn");
        }
    };
    let opponents = match target.role {
        Role::OpponentsActive | Role::Opponent => true,
        Role::Holder | Role::YourPokemon | Role::EachPokemonInPlay => false,
    };
    if played && opponents {
        return Nothing(OPPONENTS);
    }
    match kind {
        ContinuousKind::Modifier(m) => match m {
            ModifierKind::RetreatCost(_) if played => {
                Hole(Decklist, "a Retreat Cost changed for the rest of the turn")
            }
            ModifierKind::RetreatCost(c) => cost_change(c),
            ModifierKind::AttackCost(_) => Nothing("an attack's cost: no piece is about attacks"),
            ModifierKind::DamageDone(a) | ModifierKind::DamageTaken(a) | ModifierKind::Hp(a) => amount(*a),
            ModifierKind::Prevent(p) => prevented(*p),
            ModifierKind::Weakness(_) | ModifierKind::Resistance(_) => Nothing(DAMAGE),
            ModifierKind::PrizeCards(p) => prizes(p),
            ModifierKind::SecondAttack => Nothing(ATTACKS),
        },
        ContinuousKind::Restriction(r) => match r {
            Restriction::NoAbilities { except: _ } if played => Hole(
                Decklist,
                "Abilities removed for the rest of the turn: a change to the Retreat Cost paid the \
                 map can't put on a copy yet",
            ),
            Restriction::NoAbilities { except: _ } => Read(
                Judged,
                "a word of the Retreat Cost paid row (it can turn off an Ability's change to the \
                 cost), judged by the engine on a copy; what else it stops is the engine's (pillar 3)",
            ),
            Restriction::NoKnockOutItselfAbilities
            | Restriction::NoAceSpec
            | Restriction::NoSpecialConditions => Nothing(PILLAR_3),
        },
    }
}

const BOARD: Sort = Read(
    Judged,
    "a condition on the board, applied by the engine on a copy: any card put into play may make \
     it hold (`WordFilter`)",
);

/// The sorts of a continuous effect's fields (its own sort is `continuous`'s).
fn continuous_fields(effect: &ContinuousEffect, out: &mut Vec<Sort>) {
    let ContinuousEffect {
        source: _,
        target: t,
        condition,
        holder_is,
        when,
        kind: _,
    } = effect;
    out.push(target(t));
    if condition.is_some() {
        out.push(Read(Judged, APPLIED));
    }
    out.extend(holder_is.map(in_play));
    if when.is_some() {
        out.push(BOARD);
    }
}

fn cost_change(change: &CostChange) -> Sort {
    match change {
        CostChange::Set(_) | CostChange::More(_) | CostChange::Less(_) => Read(
            Judged,
            "a word of the Retreat Cost paid row: the engine judges it on a copy with the card put \
             into play (`Piece::changed_by`)",
        ),
    }
}

fn amount(amount: Amount) -> Sort {
    match amount {
        Amount::Set(_) | Amount::By(_) => Nothing("damage or HP: no piece is about either"),
    }
}

fn prevented(prevented: Prevented) -> Sort {
    match prevented {
        Prevented::AttackDamage | Prevented::AllAttackDamage | Prevented::AttackEffects => Nothing(ATTACKS),
    }
}

fn prizes(prizes: &Prizes) -> Sort {
    let Prizes { amount: _, when } = prizes;
    match when {
        KnockedOutBy::Any | KnockedOutBy::AttackDamage { attacker: _ } => {
            Nothing("the Prize cards a Knock Out gives: no piece is about them")
        }
    }
}

const APPLIED: &str = "applied by the engine on a copy, for a word of a piece it judges";

fn target(target: &Target) -> Sort {
    let Target {
        role,
        filter: _,
        is: _,
    } = target;
    match role {
        Role::Holder
        | Role::YourPokemon
        | Role::OpponentsActive
        | Role::EachPokemonInPlay
        | Role::Opponent => Read(Judged, APPLIED),
    }
}

fn in_play(is: InPlay) -> Sort {
    match is {
        InPlay::Active | InPlay::ToolAttached | InPlay::EnergyAttached => Read(Judged, APPLIED),
    }
}

fn provides(provides: &Provides) -> Sort {
    let Provides { units, when: _ } = provides;
    for unit in units {
        unit.0.iter().for_each(|t| {
            type_(*t);
        });
    }
    Read(
        Judged,
        "what an attached Energy pays, counted by the engine toward the Retreat Cost paid",
    )
}

// ---- cards ---------------------------------------------------------------------------------

/// A card file's parts: what each is, and whether its source is played this turn (a Trainer, an
/// Ability, the Stadium used, an attach trigger, what a card in play does), so the catalogue
/// reads it.
fn card(def: &CardDef) -> Vec<(bool, Sort)> {
    let CardDef {
        name: _,
        print: _,
        review: _,
        effect,
        continuous: effects,
        when_damaged,
        stadium_use,
        when_benched,
    } = def;
    let mut out = Vec::new();
    let mut this_turn = |sorts: Vec<Sort>, played: bool| out.extend(sorts.into_iter().map(|s| (played, s)));
    let mut sorts = vec![card_effect(effect)];
    match effect {
        CardEffect::Item(s) | CardEffect::Supporter(s) => script(s, &mut sorts),
        CardEffect::Pokemon(p) => {
            let crate::cards::PokemonEffect { ability: a, attacks } = p;
            if let Some(a) = a {
                ability(a, &mut sorts);
            }
            let mut attack = Vec::new();
            for (_, s) in attacks {
                attack.push(ATTACK);
                script(s, &mut attack);
            }
            // An attack ends the turn: never a way this turn (its source's reason).
            this_turn(attack, false);
        }
        CardEffect::Energy(e) => {
            let crate::cards::EnergyEffect {
                provides: all,
                on_attach,
            } = e;
            sorts.extend(all.iter().map(provides));
            if let Some(t) = on_attach {
                attach_trigger(t, &mut sorts);
            }
        }
        CardEffect::Tool | CardEffect::Stadium => {}
    }
    if !effects.is_empty() {
        sorts.push(CONTINUOUS);
    }
    for e in effects {
        sorts.push(continuous(e));
        continuous_fields(e, &mut sorts);
    }
    if let Some(s) = stadium_use {
        sorts.push(STADIUM_USE);
        script(s, &mut sorts);
    }
    if let Some(t) = when_benched {
        sorts.push(bench_trigger(t));
        script(&t.script, &mut sorts);
    }
    this_turn(sorts, true);
    if let Some(t) = when_damaged {
        let mut fired = vec![damaged_trigger(t)];
        script(&t.script, &mut fired);
        this_turn(fired, false);
    }
    out
}

const ATTACK: Sort = Nothing(
    "an attack ends the turn: never a way this turn (the source's reason); its words are sorted \
     where they are written",
);
const CONTINUOUS: Sort = Read(
    Judged,
    "its continuous effects, each sorted by its word; the engine applies them on a copy",
);
const STADIUM_USE: Sort = Read(
    Need,
    "used while it is the Stadium in play: the way needs it there and the Stadium not used this turn",
);

fn card_effect(effect: &CardEffect) -> Sort {
    match effect {
        CardEffect::Item(_) => Read(
            Need,
            "a Trainer played from the hand: its ways need it in the hand",
        ),
        CardEffect::Supporter(_) => Read(
            Limit,
            "a Trainer played from the hand, one Supporter a turn: its ways need it in the hand and \
             no Supporter played (`SupporterNotPlayed`)",
        ),
        CardEffect::Pokemon(_) => Read(Steps, "a Pokémon's Ability and attacks, each sorted by its words"),
        CardEffect::Energy(_) => Read(Judged, "what it provides while attached, and its attach trigger"),
        CardEffect::Tool => Read(Move, "played onto a Pokémon by the game's Tool action"),
        CardEffect::Stadium => Read(Move, "played into play by the game's Stadium action"),
    }
}

/// The holes of a card file that the answer names for a decklist holding it (#180): each hole
/// of a part played this turn whose answer is named for the decklist, once.
pub(crate) fn holes_of(def: &CardDef) -> Vec<&'static str> {
    let mut out = Vec::new();
    for (played, sort) in card(def) {
        if let (true, Hole(Decklist, what)) = (played, sort)
            && !out.contains(&what)
        {
            out.push(what);
        }
    }
    out
}

#[cfg(test)]
mod list;
