//! The words card files write their effects in. Each builds plain engine data
//! (`engine::Effect`), so a half-run effect can be cloned and held.
//!
//! A script is a list of steps run in order. `only_if(…)` marks a cost the card's text makes
//! a condition of playing it ("You can use this card only if you discard 2 other cards"):
//! when it can't be paid, the card can't be played (`ConditionNotMet`).
//!
//! This file is where a word is documented (and in one row of the card-file skill's table).
//! A word's doc comment says the card text it means, its choices (kind, options, min to max;
//! "none" when there is one option), the changes it writes, and when it would do nothing
//! (`WouldHaveNoEffect`) or can't be played (`ConditionNotMet`). A card or Ability whose
//! steps would all do nothing can't be played; an attack has no such check. The check reads
//! only what both players can see, never the deck's contents or the prizes. The general
//! rules are in `docs/engine.md`, "Card files".

pub use crate::engine::AttachFrom::AnotherPokemon;
pub use crate::engine::Rest::{Discarded, OnTheBottom, ShuffledIn};
pub use crate::engine::Stage::{Stage1, Stage2};
pub use crate::engine::Type::{
    Colorless, Darkness, Dragon, Fighting, Fire, Grass, Lightning, Metal, Psychic, Water,
};
pub use crate::engine::Whose::{Opponents, Yours};
pub use crate::engine::{
    AttachAmong, AttachFrom, AttachTo, BenchOf, BenchedFrom, BenchedPokemon, BenchedWhen, Condition, Count,
    CountersOn, DamageCount, Each, Effect, Filter, Flips, Leaving, LeavingFrom, Lockout, LookTo, Pokemons,
    Property, PutOntoBench, Rest, Share, Stage, Trigger, Type, WhichPokemon, Whose,
};
pub use crate::game::action::ConditionKind::{Asleep, Burned, Confused, Paralyzed, Poisoned};
pub use crate::game::action::Zone::{Bench, Deck, DeckTop, Discard, Hand};

use crate::game::action::{ConditionKind, Zone};

/// A Pokémon's Ability: its script, and the rules for using it. Without a trigger it's
/// activated (a command); with one it fires when the trigger's event happens.
#[derive(Clone, Debug, PartialEq)]
pub struct Ability {
    /// Each Pokémon can use it only once during your turn (`AbilityAlreadyUsed` after).
    pub once_per_turn: bool,
    /// What makes it fire, for a triggered Ability.
    pub trigger: Option<Trigger>,
    /// "You may use this Ability": when it fires, the player chooses whether to use it.
    pub may: bool,
    /// "You can't use more than 1 Ability that has "…" in its name each turn": the player's
    /// limit, by this part of the name (`NamedAbilityUsed` after).
    pub one_per_turn_named: Option<&'static str>,
    /// It requires the Pokémon using it to Knock Out itself: what Damp takes away.
    pub knocks_out_itself: bool,
    /// Where the Pokémon is when its Ability is used. From the hand, the Pokémon in play has no
    /// use of it, and nothing on the table takes it away.
    pub used_from: UsedFrom,
    /// Its conditions, costs and steps. The card rule applies as for a card: it can't be used
    /// when its conditions or costs fail (`ConditionNotMet`) or every step would do nothing
    /// (`WouldHaveNoEffect`).
    pub script: Script,
}

/// Where a Pokémon is when its Ability is used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UsedFrom {
    InPlay,
    Hand,
}

impl From<Script> for Ability {
    fn from(script: Script) -> Ability {
        Ability {
            once_per_turn: false,
            trigger: None,
            may: false,
            one_per_turn_named: None,
            knocks_out_itself: false,
            used_from: UsedFrom::InPlay,
            script,
        }
    }
}

/// "Once during your turn": each Pokémon with the Ability can use it once a turn (an evolved
/// or newly played Pokémon is a new Pokémon). A second use is `AbilityAlreadyUsed`. No choice,
/// no change written. A bare script converts to an Ability with no limit.
pub fn once_per_turn(script: impl Into<Script>) -> Ability {
    Ability {
        once_per_turn: true,
        ..Ability::from(script.into())
    }
}

impl Ability {
    /// "When you play this Pokémon from your hand onto your Bench": the "put onto a Bench"
    /// trigger (`PutOntoBench`) for this Pokémon, onto your Bench, played from the hand, any
    /// time. It fires on a `playBasic` of this Pokémon, never when an effect puts it onto the
    /// Bench (Precious Trolley) or in the setup. Not offered when its script would do nothing
    /// (Meowth ex's search with an empty deck).
    pub fn when_played_from_hand_to_bench(mut self) -> Ability {
        self.trigger = Some(Trigger::PutOntoBench(PutOntoBench {
            whose: BenchOf::Yours,
            which: BenchedPokemon::This,
            from: BenchedFrom::PlayedFromHand,
            when: BenchedWhen::AnyTime,
        }));
        self
    }

    /// "When you play this Pokémon from your hand to evolve 1 of your Pokémon": it fires on an
    /// `evolve` of this Pokémon, or when a card effect puts it from the hand onto a Pokémon
    /// (Rare Candy, owner 2026-12-04). Not offered when its script would do nothing.
    pub fn when_played_from_hand_to_evolve(mut self) -> Ability {
        self.trigger = Some(Trigger::PlayedFromHandToEvolve);
        self
    }

    /// "You may use this Ability": a `May` choice when it fires (yes or no). Only for a
    /// triggered Ability: an activated "you may" is just the command, with no word.
    pub fn may(mut self) -> Ability {
        self.may = true;
        self
    }

    /// "You can't use more than 1 Ability that has "`part`" in its name each turn", or "more
    /// than 1 Lunar Cycle Ability each turn" (the whole name). It counts the Abilities the
    /// player used this turn by the names of the cards that used them (the
    /// `ability_uses_this_turn` query), so two Lunatone in play still give one Lunar Cycle a
    /// turn (owner 2026-12-02). Using another is `NamedAbilityUsed`.
    pub fn only_one_per_turn_named(mut self, part: &'static str) -> Ability {
        self.one_per_turn_named = Some(part);
        self
    }

    /// The Ability requires the Pokémon using it to Knock Out itself: a mark that Damp
    /// (`no_knock_out_itself_abilities()`) reads, nothing more. No choice, no change; the
    /// Knock Out itself isn't a step yet (no card file in play needs it).
    pub fn knocks_out_itself(mut self) -> Ability {
        self.knocks_out_itself = true;
        self
    }

    /// "Once during your turn, if this Pokémon is in your hand, …, you may use this Ability.": it is
    /// used from the hand, by the same `UseAbility` command with the card's own id. In play it can't be
    /// used (`NotInHand`). An effect that removes the Abilities of Pokémon in play doesn't reach a card
    /// in the hand (TPCi Rules Team 2025-05-29, https://compendium.pokegym.net/ruling/2147/). Each copy
    /// in the hand has its own use. No choice, no change of its own.
    /// Added by Talonflame ex DLR-88.
    pub fn used_from_your_hand(mut self) -> Ability {
        assert!(
            self.trigger.is_none(),
            "an Ability used from the hand is used by a command"
        );
        self.used_from = UsedFrom::Hand;
        self
    }
}

/// A card's steps: the costs its text makes a condition of playing it, then the effect.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Script {
    /// What must hold to play the card or use the Ability ("if you have Solrock in play").
    pub conditions: Vec<Condition>,
    /// Costs, paid before the steps (`only_if`).
    pub costs: Vec<Effect>,
    /// The effect, run in order.
    pub steps: Vec<Effect>,
    /// An attack's own damage rules (`does_nothing_unless`,
    /// `not_affected_by_weakness_or_resistance`, `not_affected_by_effects_on_opponents_active`):
    /// none for any other script.
    pub rules: AttackRules,
    /// "If you go first, you may use this card during your first turn"
    /// (`usable_on_your_first_turn_going_first`): a Supporter's exception to the rule that
    /// the player going first plays none on their first turn.
    pub first_turn_going_first: bool,
}

/// An attack's own damage rules (`docs/engine.md`, "Knock Outs, prizes and attacks"): what its
/// text changes about whether it does anything and about the damage order.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct AttackRules {
    /// "If …, this attack does nothing": checked before any damage or text.
    pub unless: Option<Condition>,
    /// "This attack's damage isn't affected by Weakness or Resistance": skips steps 3–4.
    pub no_weakness_or_resistance: bool,
    /// "This attack's damage isn't affected by any effects on your opponent's Active
    /// Pokémon": skips step 5.
    pub no_effects_on_defending: bool,
}

impl AttackRules {
    /// Both rules together (a script's `then`): a flag set on either, the one condition.
    fn and(self, other: AttackRules) -> AttackRules {
        assert!(
            self.unless.is_none() || other.unless.is_none(),
            "one \"this attack does nothing\" condition per attack"
        );
        AttackRules {
            unless: self.unless.or(other.unless),
            no_weakness_or_resistance: self.no_weakness_or_resistance || other.no_weakness_or_resistance,
            no_effects_on_defending: self.no_effects_on_defending || other.no_effects_on_defending,
        }
    }
}

impl Script {
    /// This script, then `next`'s steps ("…. Then, …"). It writes nothing itself. `next` must
    /// have no conditions or costs: they come first.
    pub fn then(mut self, next: impl Into<Script>) -> Script {
        let next = next.into();
        assert!(
            next.conditions.is_empty() && next.costs.is_empty(),
            "conditions and costs come first: provided(…).only_if(…).then(…)"
        );
        self.steps.extend(next.steps);
        self.rules = self.rules.and(next.rules);
        let moves_energy = |step: &Effect| matches!(step, Effect::Attach { from, .. } if *from == AttachFrom::AnotherPokemon);
        let asks_attached = |step: &Effect| matches!(step, Effect::When { condition, .. } if *condition == Condition::AttachedToActive);
        assert!(
            !(self.steps.iter().any(moves_energy) && self.steps.iter().any(asks_attached)),
            "moving Energy isn't attaching it (https://compendium.pokegym.net/ruling/1653/)"
        );
        self
    }

    /// Its "During this turn, …" effects (`during_this_turn`), wherever they sit: a step, or
    /// inside a mode, a coin flip's heads or a condition, in script order. A `duringThisTurn`
    /// mark names one by its place in this list.
    pub fn during_this_turn(&self) -> Vec<&crate::engine::ContinuousEffect> {
        let mut out = Vec::new();
        walk(&self.steps, &mut |step| {
            if let Effect::ThisTurn(effect) = step {
                out.push(&**effect);
            }
        });
        out
    }

    /// Every condition its text asks, in script order: what must hold to use it, what an attack does
    /// nothing without, and those of its costs and steps, wherever they sit.
    pub(crate) fn conditions_asked(&self) -> Vec<&Condition> {
        let mut out: Vec<&Condition> = self.conditions.iter().chain(&self.rules.unless).collect();
        for effects in [&self.costs, &self.steps] {
            walk(effects, &mut |step| match step {
                Effect::When { condition, .. } => out.push(condition),
                Effect::Draw { instead, .. } => out.extend(instead.iter().map(|(condition, _)| condition)),
                Effect::ThisTurn(effect) => out.extend(&effect.when),
                Effect::Lasting(lasting) => out.extend(&lasting.effect.when),
                _ => {}
            });
        }
        out
    }

    /// Its lasting effects ("During your opponent's next turn, …", `during_opponents_next_turn`),
    /// wherever they sit, as `during_this_turn` lists. A `duringNextTurn` mark names one by its
    /// place in this list.
    pub(crate) fn lasting(&self) -> Vec<&crate::engine::continuous::Lasting> {
        let mut out = Vec::new();
        walk(&self.steps, &mut |step| {
            if let Effect::Lasting(lasting) = step {
                out.push(&**lasting);
            }
        });
        out
    }
}

/// Each step, and the steps inside a condition, a coin flip's heads and each mode, in script
/// order.
fn walk<'e>(steps: &'e [Effect], visit: &mut impl FnMut(&'e Effect)) {
    for step in steps {
        visit(step);
        match step {
            Effect::When { then, .. } => walk(std::slice::from_ref(then), visit),
            Effect::FlipCoin { heads: Some(heads) } => walk(std::slice::from_ref(heads), visit),
            Effect::Modes { modes, .. } => modes.iter().for_each(|mode| walk(mode, visit)),
            _ => {}
        }
    }
}

impl From<Effect> for Script {
    fn from(step: Effect) -> Script {
        Script {
            conditions: Vec::new(),
            costs: Vec::new(),
            steps: vec![step],
            ..Script::default()
        }
    }
}

impl Effect {
    /// This step, then `next`: starts a script.
    pub fn then(self, next: impl Into<Script>) -> Script {
        Script::from(self).then(next)
    }

    /// "Reveal it": the cards a search of the deck finds are seen by both players (`fromDeck`
    /// with `seen: all`), and so are those a look at the top cards takes (a `reveal` to all before the
    /// `move`). A search of a public zone needs none. It adds no choice and doesn't
    /// change when the step would do nothing. Only a `search`, a `look_at_top` or an `attach` from the
    /// deck takes it.
    pub fn reveal(self) -> Effect {
        match self {
            Effect::Search {
                from,
                filter,
                count,
                to,
                ..
            } => Effect::Search {
                from,
                filter,
                count,
                to,
                reveal: true,
            },
            Effect::Look {
                count,
                filter,
                take,
                to,
                rest,
                ..
            } => Effect::Look {
                count,
                filter,
                take,
                to,
                reveal: true,
                rest,
            },
            Effect::Attach {
                from: from @ AttachFrom::Zone(Deck),
                filter,
                count,
                to,
                different_types,
                to_hand,
                ..
            } => Effect::Attach {
                from,
                filter,
                count,
                to,
                different_types,
                to_hand,
                reveal: true,
            },
            step => panic!("only a search reveals what it finds, not {step:?}"),
        }
    }

    /// "… Basic Energy cards of different types", "a Basic Psychic Energy card, a Basic Metal Energy
    /// card, or 1 of each": no two of the cards an `attach` from the deck finds are of one type. The
    /// answers its `Search` choice allows are then listed (`Choice::only`), finding none among them.
    pub fn of_different_types(self) -> Effect {
        match self {
            Effect::Attach {
                from: from @ AttachFrom::Zone(Deck),
                filter,
                count,
                to,
                to_hand,
                reveal,
                ..
            } => Effect::Attach {
                from,
                filter,
                count,
                to,
                different_types: true,
                to_hand,
                reveal,
            },
            step => panic!("only an attach from the deck finds cards of different types, not {step:?}"),
        }
    }

    /// "Put 1 of them into your hand. Attach the other …": of the cards an `attach` from the deck finds,
    /// the first `n` go into the hand and the others are attached. With no more than `n` found, all
    /// go into the hand (Crispin: TPCi Rules Team, 2024-09-12,
    /// https://compendium.pokegym.net/ruling/2027/). With more, a `Search` choice among the cards found
    /// (by card, exactly 1) for each, then the Pokémon for the others. It would then do nothing only
    /// with an empty deck: with no Pokémon to attach to, a card may still go into the hand. Not with
    /// `one_on_each`, whose Pokémon are chosen before the search.
    pub fn first_into_your_hand(self, n: u32) -> Effect {
        match self {
            Effect::Attach {
                from: from @ AttachFrom::Zone(Deck),
                filter,
                count,
                to,
                different_types,
                reveal,
                ..
            } if n < count.max && to.share != Share::OneEach => Effect::Attach {
                from,
                filter,
                count,
                to,
                different_types,
                to_hand: n,
                reveal,
            },
            step => {
                panic!(
                    "only an attach from the deck of more than {n}, not one each, puts {n} into the hand, not {step:?}"
                )
            }
        }
    }
}

/// A cost: "You can use this card only if you discard 2 other cards from your hand". The
/// card can be played only if the cost can be paid (`ConditionNotMet` otherwise), and paying
/// it is part of playing the card. Only a `discard` from the hand can be a cost so far. Its
/// choices and changes are the step's own.
pub fn only_if(cost: Effect) -> Script {
    Script::default().only_if(cost)
}

/// "If you have Solrock in play, …": the card can be played (or the Ability used) only while
/// `condition` holds (`ConditionNotMet` otherwise). It goes before the costs:
/// `provided(…).only_if(cost).then(…)`. No choice, no change. Not a step: `when` is the
/// condition inside a step.
pub fn provided(condition: Condition) -> Script {
    Script {
        conditions: vec![condition],
        ..Script::default()
    }
}

impl Script {
    /// "If you go first, you may use this card during your first turn" (Carmine): the
    /// Supporter can be played on the first player's first turn, where no other Supporter
    /// can (`FirstTurnGoingFirst`). No choice, no change.
    pub fn usable_on_your_first_turn_going_first(mut self) -> Script {
        self.first_turn_going_first = true;
        self
    }

    /// A cost after the conditions: `provided(…).only_if(cost)`. It goes before the steps. A `discard`
    /// from the hand, or cards attached to this Pokémon that leave play (`leaves_play(attached(…,
    /// this_pokemon()), …)`); another panics until the engine can say when it can be paid.
    pub fn only_if(mut self, cost: Effect) -> Script {
        assert!(self.steps.is_empty(), "costs come before the steps");
        assert!(
            crate::engine::is_a_cost(&cost),
            "the engine can't tell whether this cost can be paid: {cost:?}"
        );
        self.costs.push(cost);
        self
    }
}

/// "if you have Solrock in play": a Pokémon of yours (Active or Benched) whose top card has
/// this name. For `provided` or `when`. A `when` never counts it as unable to hold, since an
/// earlier step may change the table.
pub fn in_play_named(name: &'static str) -> Condition {
    let mut filter = pokemon();
    filter.all.push(Property::Named(name));
    in_play(filter)
}

/// "if you have any Tera Pokémon in play": a Pokémon of yours (Active or Benched) whose top card
/// passes `filter`. For `provided` or `when`, as `in_play_named`, which is this with a name. Added
/// by Glass Trumpet ASC-189.
pub fn in_play(filter: Filter) -> Condition {
    Condition::InPlay { filter, bench: false }
}

/// "If Festival Grounds is in play": a Stadium with this name is in play, either player's.
/// For `provided`, `when`, or a continuous effect's `.when(…)`.
pub fn stadium_in_play(name: &'static str) -> Condition {
    Condition::StadiumInPlay(name)
}

/// "If your opponent's Active Pokémon is a Pokémon ex": their Active's top card passes `filter`.
/// For `provided`, `when`, or a continuous effect's `.when(…)`. Added by Luxio POR-27.
pub fn opponents_active_is(filter: Filter) -> Condition {
    Condition::OpponentsActive(filter)
}

impl Condition {
    /// "if you have Lunatone on your Bench", on `in_play_named` or `in_play`: only a Benched
    /// Pokémon counts, not the Active. Added by Solrock ASC-106. Only those two take it.
    pub fn on_bench(self) -> Condition {
        match self {
            Condition::InPlay { filter, .. } => Condition::InPlay { filter, bench: true },
            c => panic!("only a Pokémon in play is on the Bench, not {c:?}"),
        }
    }
}

/// "Discard 2 other cards from your hand", "Discard up to 2 …": `count` cards of the player's
/// choice from `from` (the played card is already pending, so these are "other" cards). A
/// number is exactly that many, `up_to(n)` is "up to n". Only from the hand so far.
///
/// Choice: `Discard`, the cards of the hand that pass the filter, min to max from the count
/// (at most as many as pass; `up_to` is at least 1 in a Trainer or an Ability, 0 in an attack:
/// `up_to`). None when exactly the minimum pass: they are all discarded (Gwynn with one
/// Pokémon without a Rule Box discards it). In an attack, no card chosen writes nothing.
/// Writes one `move` to the discard pile.
///
/// It would do nothing when fewer cards pass the filter than the count's minimum, or none do.
/// As a cost (`only_if`) it can't be paid then (`ConditionNotMet`). An attack's discard takes
/// what it can.
pub fn discard(from: Zone, count: impl Into<Count>) -> Effect {
    Effect::Discard {
        from,
        count: count.into(),
        filter: Filter::any(),
    }
}

/// "Discard your hand" (Carmine): every card in the player's hand but the played card (which
/// is pending). Its choice is asked with one allowed answer, the whole hand (a `Discard`
/// choice of n to n of the n cards); none with an empty hand. Writes one `move` to the
/// discard pile. It would do nothing with no other card in hand.
pub fn discard_your_hand() -> Effect {
    discard(Zone::Hand, Count::all())
}

/// A bare number is `exactly(n)`.
impl From<u32> for Count {
    fn from(n: u32) -> Count {
        exactly(n)
    }
}

impl Effect {
    /// "discard a Basic Fighting Energy card from your hand": only cards that pass `filter`
    /// are options. A `discard` or a `switch_active` takes it. The discard's choice, changes
    /// and when it does nothing are as `discard`'s, with the filter; the switch's as
    /// `switch_active`'s.
    pub fn of(self, filter: Filter) -> Effect {
        match self {
            Effect::Discard { from, count, .. } => Effect::Discard { from, count, filter },
            Effect::SwitchActive { whose, active, .. } => Effect::SwitchActive {
                whose,
                filter,
                active,
            },
            step => panic!("only a discard or a switch is of a kind of card, not {step:?}"),
        }
    }

    /// "switch their Active Water Pokémon with …": a `switch_active` only while the Active's
    /// top card passes `filter`. Its choice and changes are `switch_active`'s; it would do
    /// nothing while the Active doesn't pass (Surfing Beach).
    pub fn of_active(self, filter: Filter) -> Effect {
        match self {
            Effect::SwitchActive {
                whose, filter: bench, ..
            } => Effect::SwitchActive {
                whose,
                filter: bench,
                active: filter,
            },
            step => panic!("only a switch has an Active of a kind, not {step:?}"),
        }
    }
}

/// "Search your deck for a Pokémon, … and put it into your hand", or "Put a Pokémon … from
/// your discard pile into your hand": cards that pass `filter` from `from` (the deck or the
/// discard pile) into `to` (from the deck: `Hand` or `Bench`; from the discard pile: `Hand` or
/// `Deck`). Add `.reveal()` for "reveal it", and `shuffle_deck()` after a deck search or a
/// put into the deck ("Then, shuffle your deck"). One search per kind of card for "a Basic
/// Pokémon, a Stage 1 Pokémon, and a Stage 2 Pokémon" (Dawn, Hilda).
///
/// Of the deck: writes `lookAtDeck` (the player sees their deck), then asks a `Search` choice
/// among what it found, one option per copy by print, at most the count (and the
/// free Bench spaces for `Bench`: Buddy-Buddy Poffin with 4 Benched Pokémon offers 1). Its min
/// (`Count::fewest`) is 0 for cards of a kind, whatever the count: the deck is hidden, so the search can
/// fail (2008-05-08, https://compendium.pokegym.net/ruling/903/). For `any_card()` it is the count's:
/// `exactly(2)` 2, `up_to(2)` 1, in an attack too (`up_to`), or all there are when they are fewer. With nothing found there is no choice. Writes one `fromDeck`. When the
/// session doesn't know the deck's pool, it first asks the `Prizes` chance (`docs/engine.md`,
/// "Unknown prizes"). It would do nothing when the deck has no card or `to` has no room, never
/// from what the deck holds (Poké Pad plays with no Pokémon left in it). A deck the session
/// doesn't know (the opponent's in a player-view record) is `EngineError::Unsupported`.
///
/// Of the discard pile (public): a `Search` choice among the cards themselves, in pile order,
/// min to max from the count (`up_to`: at least 1 in a Trainer or an Ability, so Sacred Ash
/// with one Pokémon there takes it, its one allowed answer; in an attack 0, but 1 for `any_card()`). When exactly the
/// minimum pass, taking them all is the one allowed answer (`exactly(n)`), still asked. No card chosen (an attack's) writes nothing. Writes one `move` into the hand or one
/// `toDeck` into the deck's pool, and no `lookAtDeck`. It would do nothing when no card in the
/// pile passes the filter, or `to` has no room. Night Stretcher (owner 2026-11-29): any
/// Pokémon counts, it takes a card when one passes, so it can't be played without one.
///
/// Onto the top of the deck (`DeckTop`), in an order the player picks: "Search your deck for 2 cards,
/// shuffle your deck, then put those cards on top of it in any order" is `search(Deck, any_card(),
/// exactly(2), DeckTop)` (Ciphermaniac's Codebreaking), which shuffles the rest itself, whether or not it
/// found a card: add no `shuffle_deck()`. "Put a card from your hand on top of your deck" is
/// `search(Hand, any_card(), exactly(1), DeckTop)` (Academy at Night): a `Search` choice among the cards
/// of the hand, no shuffle; it would do nothing when no card in the hand passes, and an empty deck is no
/// obstacle. With more than one card taken, a `DeckOrder` choice (1 of those left) asks which goes next,
/// from the top down, until one is left. The deck's cards are a `fromDeck` to pending and a `shuffle`; then
/// one `toDeck` puts them on `top`. From the hand it goes nowhere else so far.
pub fn search(from: Zone, filter: Filter, count: Count, to: Zone) -> Effect {
    Effect::Search {
        from,
        filter,
        count,
        to,
        reveal: false,
    }
}

/// "Look at the top 7 cards of your deck. You may reveal a Supporter card you find there and put it
/// into your hand. Shuffle the other cards back into your deck": `look_at_top(7, supporter(),
/// up_to(1), Hand, ShuffledIn).reveal()`. The player sees the top `count` cards, all of them when the
/// deck has fewer, puts `take` of those that pass `filter` where `to` says, and the
/// others go where `rest` says: `ShuffledIn` ("Shuffle the other cards back into your deck"; add no
/// `shuffle_deck()`), `OnTheBottom` ("Put the other card on the bottom of your deck", "Shuffle the other
/// cards and put them on the bottom": one group in no known order) or `Discarded` ("Discard the other
/// cards").
///
/// `to` is `Hand`, or the Pokémon that get them, as `attach` says it: "attach any number of Basic Metal
/// Energy cards you find there to your Pokémon in any way you like" is `look_at_top(4,
/// basic_energy().of_type(Metal), any_number(), in_any_way(pokemon_in_play(Yours)), OnTheBottom)`
/// (Metang), "attach a Basic Energy card you find there to this Pokémon" `up_to(1)` and `this_pokemon()`
/// (Mega Rayquaza ex).
///
/// The top cards are the known top ones, then the pool's (a chance, as a draw's), then the known bottom
/// ones. Then a `Search` choice among the cards seen that pass, by card. For cards of a kind its min is
/// 0: only the player sees whether there is one. For `any_card()` it is the count's (`exactly(1)`: 1;
/// `up_to(3)`: at least 1, in an attack too; `any_number()`: 0), or all there are when they are fewer. With none that
/// pass there is no choice. For cards to attach, `attach`'s choices of the Pokémon follow (none for
/// `this_pokemon()`), before the others go; it fires no attach trigger. Writes a `fromDeck` into pending, a `move`
/// to the hand or one onto each Pokémon chosen, then a `toDeck` or a
/// `move` of the others, and a `shuffle` for `ShuffledIn` (also when every card was taken). It would do
/// nothing with an empty deck or with no Pokémon that may get a card, never for what the cards are.
pub fn look_at_top(count: u32, filter: Filter, take: Count, to: impl Into<LookTo>, rest: Rest) -> Effect {
    Effect::Look {
        count,
        filter,
        take,
        to: to.into(),
        reveal: false,
        rest,
    }
}

/// "Switch your Active Pokémon with 1 of your Benched Pokémon": the player chooses which.
///
/// Choice: `Benched`, the Benched Pokémon (by bottom card), exactly 1; none when there is
/// only one. Writes one `switch`; the fold clears the old Active's Special Conditions. It is
/// not the turn's retreat. It would do nothing with an empty Bench or no Active Pokémon (an
/// attack's switch with an empty Bench does nothing, with no check). `.of(filter)` limits it
/// to Benched Pokémon whose top card passes ("1 of your Benched Darkness Pokémon, except any
/// Pecharunt ex"): only those are options, and it would do nothing with none.
pub fn switch_active() -> Effect {
    Effect::SwitchActive {
        whose: Whose::Yours,
        filter: any_card(),
        active: any_card(),
    }
}

/// "Choose 1: • … • …": the card's modes, each a script of steps only (no conditions or
/// costs: they come before the `choose_one`), in printed order.
///
/// Choice: `Mode`, one option per mode offered (`Pick::Count`, its index here), exactly 1;
/// none when only one is offered, which then just runs. A mode is offered when its steps'
/// conditions hold and not every one of them would do nothing, from what both players can see
/// (the card rule on effects that would do nothing). Writes only what the chosen mode's steps
/// write. It would do nothing (`WouldHaveNoEffect`) when every mode would; it can't be played
/// (`ConditionNotMet`) when no mode's conditions hold. The solver's facts read every mode, each
/// as its own effects. Added by Kieran PRE-113.
pub fn choose_one<M: Into<Script>>(modes: impl IntoIterator<Item = M>) -> Effect {
    let modes: Vec<Vec<Effect>> = modes
        .into_iter()
        .map(|mode| {
            let mode = mode.into();
            assert!(
                mode.conditions.is_empty() && mode.costs.is_empty(),
                "a mode is steps only: conditions and costs come before choose_one"
            );
            mode.steps
        })
        .collect();
    assert!(modes.len() >= 2, "choose_one needs at least 2 modes");
    Effect::Modes { modes, may: None }
}

/// "You may shuffle 3 Energy attached to this Pokémon into your deck.": a step the text makes
/// optional, in a Trainer, an Ability or an attack. `.if_you_do(…)` adds what runs only with it. (An
/// Ability that is optional as a whole needs no word, or `.may()` when it is triggered.)
///
/// Choice: `Mode`, its one option (`Pick::Count(0)`) or none (min 0, max 1). Asked as the step is
/// reached, and only when `step` would do something then, from what both players can see; else nothing
/// of it runs. Taken, it does as much as it can: 2 Energy where the text says 3 is enough (TPCi Rules
/// Team 2024-09-12, https://compendium.pokegym.net/ruling/2031/). Writes only what its steps write. A
/// Trainer or an Ability that is nothing else would do nothing (`WouldHaveNoEffect`) when `step` would.
///
/// "You may search your deck for up to 2 cards and put them into your hand. Then, shuffle your deck."
/// takes the search with what goes with it: `you_may(search(…).then(shuffle_deck()))`. The first step is
/// the one that must do something; left, the deck isn't shuffled either. Added by Talonflame ex DLR-88.
/// Added by Wellspring Mask Ogerpon ex PRE-27.
pub fn you_may(steps: impl Into<Script>) -> Effect {
    let steps = steps.into();
    assert!(
        steps.conditions.is_empty() && steps.costs.is_empty() && !steps.steps.is_empty(),
        "what the player may do is steps only"
    );
    Effect::Modes {
        modes: vec![steps.steps],
        may: Some(0),
    }
}

/// "Put this Pokémon onto your Bench.": the card whose Ability is used from the hand
/// (`.used_from_your_hand()`) goes onto its player's Bench, whatever its stage. It isn't played from
/// the hand, so "when you play this Pokémon …" doesn't fire. No choice; one `move` to the Bench. With a
/// full Bench it would do nothing. Added by Talonflame ex DLR-88.
pub fn put_this_pokemon_onto_your_bench() -> Effect {
    Effect::BenchThis
}

impl Effect {
    /// "If you do, …", on `you_may`: steps that run only when the optional step was taken, after it, in
    /// order. An attack's damage to other Pokémon (`damage_to`) comes before cards leave play, whatever
    /// the order of the text (TPCi Rules Team 2024-07-11, https://compendium.pokegym.net/ruling/2002/;
    /// 2024-09-12, https://compendium.pokegym.net/ruling/2031/).
    ///
    /// The optional step has to be one that, once offered and taken, was done: a `discard` from the hand,
    /// or cards attached to this Pokémon that leave play, of a count that isn't "up to". Another panics:
    /// the engine doesn't say yet whether it was done. So does an attack's lockout, or its damage from a
    /// printed "+", which are read from the script's own steps only. Added by Wellspring Mask Ogerpon ex
    /// PRE-27.
    pub fn if_you_do(self, next: impl Into<Script>) -> Effect {
        let Effect::Modes {
            mut modes,
            may: Some(0),
        } = self
        else {
            panic!("if_you_do goes once, right after you_may(…), not on {self:?}")
        };
        let mut before = modes.remove(0);
        let step = before.remove(0);
        let count = match &step {
            Effect::Discard { count, .. } => Some(count),
            Effect::Leave {
                what: Leaving::Attached { count, .. },
                ..
            } => Some(count),
            _ => None,
        };
        assert!(
            before.is_empty()
                && crate::engine::is_a_cost(&step)
                && count.is_some_and(|count| count.least(true) > 0),
            "the engine can't tell whether this was done: {step:?}"
        );
        let next = next.into();
        assert!(
            next.conditions.is_empty() && next.costs.is_empty(),
            "what follows \"If you do\" is steps only"
        );
        let own = |e: &Effect| matches!(e, Effect::Lockout(_) | Effect::AttackDamage { .. });
        assert!(
            !next.steps.iter().any(own),
            "an attack's lockout or own damage isn't read after \"If you do\" yet"
        );
        let leaves = matches!(step, Effect::Leave { .. });
        let first = |e: &Effect| leaves && matches!(e, Effect::Damage { .. });
        let (mut steps, after): (Vec<Effect>, Vec<Effect>) = next.steps.into_iter().partition(first);
        let may = steps.len();
        steps.push(step);
        steps.extend(after);
        Effect::Modes {
            modes: vec![steps],
            may: Some(may),
        }
    }
}

/// "During this turn, …" followed by a continuous effect (a modifier or a restriction):
/// `during_this_turn(damage_done(30).to(opponents_active().that(pokemon().ex())))` is "During
/// this turn, attacks used by your Pokémon do 30 more damage to your opponent's Active Pokémon
/// ex"; without `.that(...)` it is every "During this turn, your Pokémon's attacks do N more
/// damage to your opponent's Active Pokémon" (the one way to say it). In force for the player for the rest of the turn (`Source::ThisTurn`,
/// `continuous::this_turn`), read by its kind's queries like any continuous effect, when it is
/// a step a played Trainer always runs. Inside a mode, a condition or a coin flip it isn't
/// applied yet (`cards::support`): an offered goal that reads its value leaves the card
/// unsupported. No choice; it writes nothing and never does nothing. Added by Kieran PRE-113;
/// applied from Briar PRE-100.
pub fn during_this_turn(effect: ContinuousEffect) -> Effect {
    Effect::ThisTurn(Box::new(ContinuousEffect {
        source: Source::ThisTurn,
        ..effect
    }))
}

/// "During your opponent's next turn, …" in an attack, followed by a continuous effect held by
/// this Pokémon (the attacker): `during_opponents_next_turn(prevent_all_damage_from_attacks())`
/// is "During your opponent's next turn, prevent all damage done to this Pokémon by attacks".
/// `.on_the_defending_pokemon()` makes the Defending Pokémon its holder ("…, the Defending
/// Pokémon's Retreat Cost is {C} more"). Its target is relative to the holder and its owner, as
/// a Tool attached to it (`holder()` by default). In force during that turn once its step runs,
/// wherever the step sits (always, a coin flip's heads, a mode, a condition as checked), while
/// the holder stays in the Active Spot: it ends when the Pokémon leaves play, moves to the
/// Bench, evolves or devolves (`continuous::left_by_attacks`). On the Defending Pokémon it
/// doesn't start when the effects of attacks done to it are prevented then (Mist Energy). No
/// choice; it writes a `duringNextTurn` mark. Added for M8 14 (test-only Lasting Test Pokémon).
pub fn during_opponents_next_turn(effect: ContinuousEffect) -> Effect {
    lasting(effect, crate::engine::continuous::NextTurn::Opponents)
}

/// "During your next turn, …" in an attack: as `during_opponents_next_turn`, in force during
/// the attacking player's next turn ("During your next turn, the Defending Pokémon takes 30
/// more damage from attacks": `during_your_next_turn(damage_taken(30)).on_the_defending_pokemon()`).
pub fn during_your_next_turn(effect: ContinuousEffect) -> Effect {
    lasting(effect, crate::engine::continuous::NextTurn::Yours)
}

fn lasting(effect: ContinuousEffect, during: crate::engine::continuous::NextTurn) -> Effect {
    Effect::Lasting(Box::new(crate::engine::continuous::Lasting {
        effect: ContinuousEffect {
            source: Source::LeftByAttack,
            ..effect
        },
        held_by: crate::engine::continuous::HeldBy::ThisPokemon,
        during,
    }))
}

impl Effect {
    /// A lasting effect (`during_opponents_next_turn`, `during_your_next_turn`) held by the
    /// Defending Pokémon, not this Pokémon.
    pub fn on_the_defending_pokemon(self) -> Effect {
        match self {
            Effect::Lasting(mut lasting) => {
                lasting.held_by = crate::engine::continuous::HeldBy::DefendingPokemon;
                Effect::Lasting(lasting)
            }
            other => panic!("only a lasting effect has a holder, not {other:?}"),
        }
    }
}

/// "Switch in 1 of your opponent's Benched Pokémon to the Active Spot": the player chooses
/// which; the opponent's old Active goes to the Bench.
///
/// Choice: `OpponentsBenched`, the opponent's Benched Pokémon, exactly 1; none when there is
/// only one. Writes one `switch` on the opponent's side. It would do nothing when the
/// opponent has no Benched Pokémon, so it is never legal against the passive opponent; it is
/// still listed in `legal_commands` with that verdict (owner, 2026-11-29).
pub fn switch_in_opponents_benched() -> Effect {
    Effect::SwitchActive {
        whose: Whose::Opponents,
        filter: any_card(),
        active: any_card(),
    }
}

/// "Search your deck for a card that … evolves from 1 of your Pokémon, and put it onto that
/// Pokémon to evolve it" (Salvatore), of the cards that pass `filter`. Add `.then(shuffle_deck())`.
///
/// Choices: a `Search` of the deck for up to 1 such card (it may find none), then an `InPlay`
/// choice of which of your Pokémon it evolves from it goes onto (none asked with none found).
/// Writes one `fromDeck` onto its stack, seen by both players: the card isn't played from the
/// hand, so an Ability that needs that doesn't trigger. The timing rule for evolving doesn't
/// bind it: your first turn, a Pokémon played, evolved or devolved this turn. The Pokémon counts
/// as evolved this turn. It can't be played with an empty deck, or while no card there is evolves
/// from one of your Pokémon and passes the filter (`WouldHaveNoEffect`). Added by Salvatore
/// TEF-160.
pub fn evolve_from_deck(filter: Filter) -> Effect {
    Effect::EvolveFromDeck { filter }
}

/// "Choose 1 of your Basic Pokémon in play. If you have a Stage 2 card in your hand that
/// evolves from that Pokémon, put that card onto the Basic Pokémon to evolve it, skipping
/// the Stage 1" (Rare Candy), with the usual evolving limits.
///
/// Choices: an `InPlay` choice of 1 Basic Pokémon (by bottom card; none with one option),
/// then an `Evolution` choice of 1 Stage 2 card from the hand that evolves from it through a
/// Stage 1 of that name in `cards.json` (one option per print; none with one). The options
/// are only Basics that pass the evolving timing rules (`FirstTurn`, `PutIntoPlayThisTurn`,
/// `EvolvedThisTurn`, shared with `Evolve`) and have such a Stage 2 in hand. Writes one `move`
/// onto its stack. The Pokémon counts as evolved this turn (`last_evolved_turn`), keeps its
/// Energy, Tools and damage, and recovers from Special Conditions. With no such Basic and
/// Stage 2 the card can't be played (`ConditionNotMet`, read from the player's own view, hand
/// included); it never gives `WouldHaveNoEffect`.
pub fn evolve_skipping_stage_1() -> Effect {
    Effect::EvolveSkippingStage1
}

/// Cards in play leave it: `what` into `to`, the `Hand`, the `Discard` pile, or the `Deck` ("shuffle
/// … into the deck": it is then shuffled), each card its owner's.
///
/// - `whole(this_pokemon())`: "Put this Pokémon and all attached cards into your hand";
///   `whole(choose(1, benched_pokemon(Yours)))`: "1 of your Benched Pokémon and all attached cards".
/// - `attached(energy(), 2, this_pokemon())`: "2 Energy from this Pokémon";
///   `attached(pokemon_tool(), all(), every(pokemon_in_play(Opponents)))`: "all Pokémon Tools from
///   all of your opponent's Pokémon"; `attached(energy(), 1, choose(1, …))`: "an Energy from 1 of
///   your opponent's Pokémon".
/// - `the_stadium()`: "a Stadium in play".
///
/// Choices: with `choose(n, …)` first an `InPlay` choice of the Pokémon (by bottom card, of those
/// with a card that may leave; min = max = `n`, or all of them when there are fewer). Then of
/// `attached` cards, unless `all()`, which (`Discard` into the discard pile, else `Attached`): the
/// count, or as many as there are (compendium 2031, 2024-09-12: do as much as you can). An Energy
/// card counts for as many Energy as it provides there, never more cards than
/// the number asked for (`Choice::only`). Each choice is asked with one allowed answer too.
///
/// Writes one `move`, or for the deck one `toDeck` (into the pool) and a `shuffle`; nothing when no
/// card leaves. In an attack nothing of an opponent's Pokémon protected from its effects leaves
/// (Mist Energy). It comes where the card file puts it: after an attack's damage, also one whose
/// text says it first (compendium 2002, 2024-07-11: "do the damage …, and THEN discard the
/// energy"). A player whose Active leaves promotes a Benched Pokémon once the action is over, and
/// with none loses (owner, 2026-11-29).
///
/// Would do nothing with no such card in play. As a cost (`only_if`), only `attached` cards of
/// `this_pokemon()`: "You must discard … from this Pokémon in order to use this Ability".
/// Added by Dudunsparce PRE-80, Tool Scrapper ASC-212, Meowth ex POR-62.
pub fn leaves_play(what: Leaving, to: Zone) -> Effect {
    assert!(
        matches!(to, Zone::Hand | Zone::Discard | Zone::Deck),
        "cards leave play for the hand, the discard pile or the deck"
    );
    Effect::Leave { what, to }
}

/// "all attached cards" with the Pokémon: whole Pokémon, for `leaves_play`.
pub fn whole(from: impl Into<LeavingFrom>) -> Leaving {
    Leaving::Pokemon(from.into())
}

/// "2 Energy from this Pokémon", "up to 2 Pokémon Tools attached to Pokémon": `count` cards that
/// pass `filter` attached to the Pokémon `from` says, for `leaves_play`. An Energy of a type is one
/// that provides it there. With `every(…)` the count is over all of them, with `choose(…)` for each
/// one chosen.
pub fn attached(filter: Filter, count: impl Into<Count>, from: impl Into<LeavingFrom>) -> Leaving {
    Leaving::Attached {
        filter,
        count: count.into(),
        from: from.into(),
    }
}

/// "a Stadium in play", whoever's: for `leaves_play`.
pub fn the_stadium() -> Leaving {
    Leaving::Stadium
}

/// "this Pokémon": the one whose Ability or attack it is, for `whole` and `attached`, and for the cards a
/// `look_at_top` attaches (every one it takes; no choice of a Pokémon).
pub fn this_pokemon() -> ThisPokemon {
    ThisPokemon
}

/// `this_pokemon()`.
#[derive(Clone, Copy, Debug)]
pub struct ThisPokemon;

impl From<ThisPokemon> for LeavingFrom {
    fn from(_: ThisPokemon) -> LeavingFrom {
        LeavingFrom::ThisPokemon
    }
}

impl From<ThisPokemon> for LookTo {
    fn from(_: ThisPokemon) -> LookTo {
        LookTo::Pokemon(AttachTo {
            among: AttachAmong::ThisPokemon,
            filter: any_card(),
            share: Share::AllOnOne,
        })
    }
}

impl From<AttachTo> for LookTo {
    fn from(to: AttachTo) -> LookTo {
        LookTo::Pokemon(to)
    }
}

impl From<WhichPokemon> for LeavingFrom {
    fn from(which: WhichPokemon) -> LeavingFrom {
        LeavingFrom::Of(which)
    }
}

/// "all": every card that passes, for `attached` (no choice); for `attach`, as many as there are
/// Pokémon for.
pub fn all() -> Count {
    Count::all()
}

/// "Then, shuffle your deck." Writes one `shuffle`. No choice. On its own it isn't an effect:
/// it never makes a card playable, so the shuffle after a search adds nothing to when the
/// card would do nothing.
pub fn shuffle_deck() -> Effect {
    Effect::ShuffleDeck
}

/// "Shuffle your hand into your deck": the player's hand (without the played card, which is
/// pending) into their deck, then a shuffle. `.each_player()` for "Each player shuffles their
/// hand into their deck" (Judge).
///
/// No choice. Writes one `toDeck` of the hand (into the deck's pool), then `shuffle`; with an
/// empty hand just the `shuffle`. It would do nothing with no other card in hand (with
/// `.each_player()`, and no card in the opponent's hand either).
pub fn shuffle_hand_into_deck() -> Effect {
    Effect::ShuffleHandIntoDeck { each_player: false }
}

/// "Draw `n` cards" (as many as the deck has, if fewer). Add `.instead(m, condition)` for
/// "draw m cards instead", `.for_each(…)` for "draw n cards for each …", `.each_player()` for
/// "each player draws".
///
/// A chance (`Cards`), rolled or called; no chance when the deck is empty. From the player's
/// own deck with the contents unknown, the odds are over only the cards drawn
/// (`docs/engine.md`, "Draws from an unknown deck"). It would do nothing with an empty deck
/// (public): Lillie's Determination does nothing only with no other card in hand and an empty
/// deck (owner, 2026-11-28).
pub fn draw(n: u32) -> Effect {
    Effect::Draw {
        count: n,
        instead: None,
        each_player: false,
    }
}

impl Effect {
    /// "draw `n` cards for each …", after `draw(n)`: `opponents_benched_pokemon()`,
    /// `card_discarded()`. Draws n times the count, as many as the deck has. A chance as
    /// `draw`'s. It would do nothing with an empty deck, or with nothing to count: an empty
    /// Bench for `opponents_benched_pokemon()`, no earlier discard that can take a card for
    /// `card_discarded()`. Only a plain `draw` takes it.
    pub fn for_each(self, each: Each) -> Effect {
        match self {
            Effect::Draw {
                count,
                instead: None,
                each_player: false,
            } => Effect::DrawFor { count, each },
            step => panic!("only a plain draw is for each of something, not {step:?}"),
        }
    }
}

/// "for each of your opponent's Benched Pokémon" (Morty's Conviction), counted as the draw
/// happens. For `for_each`.
pub fn opponents_benched_pokemon() -> Each {
    Each::Benched(Whose::Opponents)
}

/// "for each card you discarded in this way" (Gwynn): the cards this card's earlier steps
/// moved to the player's discard pile (the played card moves there only at the end). For
/// `for_each`.
pub fn card_discarded() -> Each {
    Each::Discarded
}

/// "Your opponent draws `n` cards" (as many as their deck has, if fewer). No choice; the
/// draw is the opponent's, as in `.each_player()` on a draw. It would do nothing when the
/// opponent's deck is empty.
pub fn opponent_draws(n: u32) -> Effect {
    Effect::OpponentDraws { count: n }
}

/// "Your opponent shuffles their hand and puts it on the bottom of their deck" (`Opponents`),
/// or your own hand (`Yours`). No choice. Writes one `toDeck` to the bottom, listing the
/// cards in hand order (they are shuffled, so no one knows it). It would do nothing when that
/// hand is empty. It is not a `shuffle` of the deck.
pub fn hand_to_bottom_of_deck(whose: Whose) -> Effect {
    Effect::HandToDeckBottom { whose }
}

/// "If they put any cards on the bottom of their deck in this way" (Special Red Card): holds
/// when an earlier step of this effect wrote a `toDeck` with a card in it. For `when`, which
/// would do nothing when every earlier step does nothing.
pub fn put_any_in_deck() -> Condition {
    Condition::PutAnyInDeck
}

/// "If your opponent has `n` or fewer Prize cards remaining" (Special Red Card, with
/// `provided`: the card can't be played otherwise, `ConditionNotMet`). The prize count is
/// public. No choice, no change.
pub fn opponent_has_prizes_at_most(n: u32) -> Condition {
    Condition::PrizesAtMost {
        whose: Whose::Opponents,
        n,
    }
}

/// "you have more Prize cards remaining than your opponent" (Rosa's Encouragement, with `provided`:
/// the card can't be played otherwise, `ConditionNotMet`). Both counts are public. No choice, no
/// change.
pub fn more_prizes_than_opponent() -> Condition {
    Condition::MorePrizes
}

/// The one word for attaching by an effect: `count` cards that pass `filter`, from `from`, to the
/// Pokémon `to` says, shared as it says.
/// - "Attach a Basic Psychic Energy card from your discard pile to 1 of your Benched Psychic
///   Pokémon": `attach(Discard, basic_energy().of_type(Psychic), exactly(1),
///   all_on_1(benched_pokemon(Yours)).that(pokemon().of_type(Psychic)))`.
/// - "Attach up to 2 Basic Energy cards … to 1 of your Stage 2 Pokémon": `up_to(2)` and `all_on_1(…)`.
/// - "Choose up to 2 of your Benched Colorless Pokémon and attach a Basic Energy card … to each of
///   them": `up_to(2)` and `one_on_each(…)`.
/// - "Attach a Basic Energy card … to each of your Future Pokémon": `all()` and `one_on_each(…)`: as
///   many as there are cards and Pokémon for.
/// - "Attach up to 3 … to your Benched Pokémon in any way you like": `up_to(3)` and `in_any_way(…)`.
/// - "Move a Basic Energy from 1 of your Pokémon to another of your Pokémon": `attach(AnotherPokemon,
///   basic_energy(), exactly(1), all_on_1(pokemon_in_play(Yours)))` (Energy Switch).
/// - "Search your deck for up to 5 Basic Darkness Energy cards and attach them to your Marnie's Pokémon
///   in any way you like": from `Deck` (Marnie's Grimmsnarl ex). Add `shuffle_deck()` for "Then,
///   shuffle your deck", and `.reveal()`, `.of_different_types()` or `.first_into_your_hand(1)` when
///   the text says so (Crispin).
///
/// Choices: a `Search` choice of the cards (by card, in pile order; `count` of them, fewer when
/// there aren't that many, or with `one_on_each` not that many Pokémon), or from `AnotherPokemon` an
/// `Attached` choice of a card attached to one of the player's Pokémon (by card, the Active's
/// first) that another may get; then of the Pokémon whose
/// top card passes (by bottom card, exactly 1; `Benched` when only the Bench may get them, `InPlay`
/// otherwise): one for all the cards with `all_on_1`; else one for each card in turn, with
/// `one_on_each` never one that got a card already, and never the one the card is on. An attack that takes no card asks no Pokémon.
///
/// From `Deck` it is a search (`search`): the player looks at the deck first (with the `Prizes` chance
/// when the session doesn't know it), then a `Search` choice by print, min 0 for cards of a kind, since the deck is
/// hidden. With `one_on_each` ("Choose up to 2 of your Darkness Pokémon. For each of those Pokémon,
/// search your deck …") the Pokémon are chosen before the look (one `InPlay` or `Benched` choice,
/// `count` of them), and only those may get a card. The cards found wait as pending ones: one
/// `fromDeck` there, then a `move` for each place they go.
///
/// Writes one `move` onto the Pokémon for each such answer. It is not the turn's Energy attachment.
/// It fires no attach trigger. It would do nothing (`WouldHaveNoEffect`) when no card there passes
/// `filter` or no Pokémon (from `AnotherPokemon`, no other) may get one; from the deck, when it is
/// empty or no Pokémon may get one, never for what the deck holds.
/// Only from the discard pile or the deck so far, or `AnotherPokemon` with a count of 1.
pub fn attach(from: impl Into<AttachFrom>, filter: Filter, count: Count, to: AttachTo) -> Effect {
    Effect::Attach {
        from: from.into(),
        filter,
        count,
        to,
        different_types: false,
        to_hand: 0,
        reveal: false,
    }
}

fn attach_to(among: Pokemons, share: Share) -> AttachTo {
    assert!(
        among.whose == Some(Yours),
        "an attach is to the player's own Pokémon"
    );
    AttachTo {
        among: AttachAmong::Of(among),
        filter: pokemon(),
        share,
    }
}

/// "to 1 of your Benched Pokémon", for `attach` and `look_at_top`: every card on the one Pokémon chosen.
pub fn all_on_1(among: Pokemons) -> AttachTo {
    attach_to(among, Share::AllOnOne)
}

/// "to each of your … Pokémon", for `attach` and `look_at_top`: at most one card on each.
pub fn one_on_each(among: Pokemons) -> AttachTo {
    attach_to(among, Share::OneEach)
}

/// "to your Benched Pokémon in any way you like", for `attach` and `look_at_top`.
pub fn in_any_way(among: Pokemons) -> AttachTo {
    attach_to(among, Share::AnyWay)
}

impl AttachTo {
    /// "1 of your Benched Psychic Pokémon": only those whose top card passes.
    pub fn that(self, filter: Filter) -> AttachTo {
        AttachTo { filter, ..self }
    }
}

/// "Devolve 1 of your evolved Psychic Pokémon by putting any number of Evolution cards on it
/// into your hand. (That Pokémon can't evolve this turn.)": `devolve(pokemon().of_type(Psychic))`.
///
/// Choices: an `InPlay` choice of an evolved Pokémon (2 or more cards) whose top card passes
/// `filter` (by bottom card, the Active first; exactly 1; none with one), then a `Devolve`
/// choice of the card of its stack left on top (every card below the top, top first; exactly
/// 1; none with one), so at least 1 Evolution card goes. Writes one `move` of the cards above
/// it into the hand. The fold clears its Special Conditions (devolving, owner 2026-12-04), and
/// it can't evolve again this turn (`DevolvedThisTurn`, the `devolved_this_turn` query). It
/// would do nothing when no Pokémon passes.
pub fn devolve(filter: Filter) -> Effect {
    Effect::Devolve { filter }
}

/// "Draw cards until you have `n` cards in your hand": `n` less the hand (the card being
/// played isn't in it), as many as the deck has. A chance as `draw`'s. It would do nothing
/// with an empty deck or `n` other cards already in hand. Added for the test-only kit
/// (M6 35, owner 2026-12-03). The solver counts it as a draw for outs and as reading the
/// hand's size.
pub fn draw_until(n: u32) -> Effect {
    Effect::DrawUntil { hand_size: n }
}

/// "This Pokémon also does `n` damage to itself." Self-damage (`docs/engine.md`, "Knock Outs,
/// prizes and attacks"): a step of the attack's text, so after its damage to the opponent. The
/// damage order without Weakness or Resistance: effects on this Pokémon that change the damage it
/// does (all of it, not only to the opponent's Active) or takes from attacks count, and a
/// prevention that covers its own attacks (`prevent_all_damage_from_attacks`) stops it. No choice; writes one
/// `damage` change on the attacker (none when it comes to 0); the check ladder after the attack
/// Knocks it Out with the Defending Pokémon. Added by Hariyama MEG-73.
pub fn self_damage(n: u32) -> Effect {
    Effect::SelfDamage { amount: n }
}

/// "This attack does `n` damage to …", "This attack also does `n` damage to …": an attack's
/// damage to the Pokémon `to` says: `choose(1, pokemon_in_play(Opponents))` ("1 of your opponent's
/// Pokémon"), `every(benched_pokemon(Yours))` ("each of your Benched Pokémon"), with
/// `.that(filter)` and `.with_damage_counters()`. "each Benched Pokémon (both yours and your
/// opponent's)" is two steps, one a side. It is the attack's whole damage when the card prints
/// none, and on top of the printed damage otherwise, which comes first: the word is the same.
///
/// The damage order (`docs/engine.md`, "Damage to other Pokémon"): Weakness and Resistance only on
/// the opponent's Active; effects that change the damage this Pokémon's attacks do, unless they
/// name whom it is done to ("to your opponent's Active Pokémon"); effects on the Pokémon damaged,
/// and preventions, which stop only the opponent's attacks when they say so. All of it is worked
/// out before any lands, and a Knock Out waits for the end of the attack (compendium 2160,
/// 2025-05-29: Flower Curtain still protects while its own Pokémon takes enough to be Knocked Out).
///
/// Choices: with `choose(n, …)` one `InPlay` choice of the Pokémon that pass (by bottom card, the
/// Active first; min = max = `n`, or all of them when there are fewer; asked with one allowed
/// answer too), one whose damage is prevented among them. `every(…)`: none. Writes one `damage`
/// change per Pokémon (none for one it comes to 0 on). Does nothing with no Pokémon that passes;
/// the attack is legal all the same. Only in an attack. Added by Fezandipiti ex ASC-142.
pub fn damage_to(n: u32, to: WhichPokemon) -> Effect {
    Effect::Damage {
        per: n,
        count: None,
        to: not_the_active_alone(to),
    }
}

/// "This attack also does `per` damage to … for each …": `damage_to`, `per` × the count read as
/// the step runs. The count is one of `damage_for_each`'s that needs no coin flip; coin heads
/// panics. Added by Kyurem ex BLK-28.
pub fn damage_to_for_each(per: u32, count: DamageCount, to: WhichPokemon) -> Effect {
    assert!(
        !matches!(count, DamageCount::Heads(_)),
        "damage to other Pokémon for coin heads: not a word yet"
    );
    Effect::Damage {
        per,
        count: Some(count),
        to: not_the_active_alone(to),
    }
}

/// "`n` of your opponent's Benched Pokémon", for `damage_to`: `choose(1,
/// benched_pokemon(Opponents))`. The player chooses `n` different ones, or all when there are fewer.
pub fn choose(n: u32, among: Pokemons) -> WhichPokemon {
    WhichPokemon {
        choose: Some(n),
        ..every(among)
    }
}

fn not_the_active_alone(to: WhichPokemon) -> WhichPokemon {
    assert!(
        to.among.only != Some(Zone::Active),
        "damage to only the Active Pokémon: not a word yet"
    );
    to
}

/// "each of your opponent's Pokémon", for `damage_to`: `every(pokemon_in_play(Opponents))`. The
/// Active alone (`active_pokemon`) panics there: an attack's damage to it is the printed damage, and
/// damage to "the new Active Pokémon" after a switch in the same attack isn't a word yet. For
/// `leaves_play` too, "your opponent's Active Pokémon" included.
pub fn every(among: Pokemons) -> WhichPokemon {
    WhichPokemon {
        among,
        filter: Filter::any(),
        with_counters: false,
        choose: None,
    }
}

impl WhichPokemon {
    /// "1 of your opponent's Benched Pokémon ex": only those whose top card passes.
    pub fn that(self, filter: Filter) -> WhichPokemon {
        WhichPokemon { filter, ..self }
    }

    /// "that has any damage counters on it", as the step runs.
    pub fn with_damage_counters(self) -> WhichPokemon {
        WhichPokemon {
            with_counters: true,
            ..self
        }
    }
}

/// "Put `n` damage counters on …": damage counters placed by an effect (`docs/engine.md`,
/// "Knock Outs, prizes and attacks"), on `on`: `on_opponents_active()`, or
/// `on_opponents_benched_in_any_way()` ("on your opponent's Benched Pokémon in any way you
/// like"). They skip the whole damage order (no Weakness, Resistance, damage modifiers or
/// "prevent all damage"); in an attack, "prevent all effects of attacks" (Mist Energy) on a
/// Pokémon stops the counters on it. A Pokémon they bring to its HP is Knocked Out once the
/// action has resolved, and in a Trainer or an Ability the turn goes on.
///
/// The opponent's Active: no choice. Their Bench in any way you like: one `InPlay` choice,
/// each Benched Pokémon listed once per counter, min = max = `n` (an answer is how many go on
/// each; their order doesn't matter); with one Benched Pokémon, all on it is the one allowed answer, still asked; nothing with none.
/// Writes one `counters` change per Pokémon that gets any. Would do nothing with no Pokémon
/// there. Added by Flutter Mane PRE-43 (Hex Hurl).
pub fn damage_counters(n: u32, on: CountersOn) -> Effect {
    Effect::Counters {
        per: n,
        count: None,
        on,
    }
}

/// "Place `per` damage counters on … for each …": `damage_counters`, `per` × the count read as
/// the step runs. The count is one of `damage_for_each`'s that needs no coin flip
/// (`cards_in_your_hand()`, `prize_cards_your_opponent_took()`); coin heads panics. Added by
/// Alakazam MEG-56 (Powerful Hand).
pub fn damage_counters_for_each(per: u32, count: DamageCount, on: CountersOn) -> Effect {
    assert!(
        !matches!(count, DamageCount::Heads(_)),
        "damage counters for coin heads: not a word yet"
    );
    Effect::Counters {
        per,
        count: Some(count),
        on,
    }
}

/// "on your opponent's Active Pokémon", for `damage_counters`.
pub fn on_opponents_active() -> CountersOn {
    CountersOn::OpponentsActive
}

/// "on the Attacking Pokémon", for `damage_counters` in a `when_damaged_by_an_attack`
/// trigger: the Pokémon (by bottom card) that used the latest attack, wherever it is now; no
/// change when it's no longer in play. Added by Spiky Energy JTG-159.
pub fn on_attacking_pokemon() -> CountersOn {
    CountersOn::AttackingPokemon
}

/// "on that Pokémon", for `damage_counters` in a `whenever_put_onto_bench` trigger: the
/// Pokémon put onto the Bench that fired it, whoever's it is; no change when it's no longer in
/// play. Added by Risky Ruins MEG-127.
pub fn on_that_pokemon() -> CountersOn {
    CountersOn::ThatPokemon
}

/// "on your opponent's Benched Pokémon in any way you like", for `damage_counters`.
pub fn on_opponents_benched_in_any_way() -> CountersOn {
    CountersOn::OpponentsBenched
}

/// "move up to 3 damage counters from 1 of your Pokémon to 1 of your opponent's Pokémon",
/// "move any number of damage counters from your opponent's Benched Pokémon to their Active
/// Pokémon": up to `count` damage counters from Pokémon in `from` (each with any) to 1 Pokémon
/// in `to` other than them. `.from_1_pokemon()` takes them all from 1 Pokémon ("from 1 of
/// your Pokémon"); without it, from any number of them. `up_to(n)` is at least 1 in an
/// Ability or a Trainer, 0 in an attack (`up_to`); `any_number()` 0.
///
/// Choices, all `InPlay`: with `.from_1_pokemon()`, the source (min = max = 1); then how many
/// from each source (each listed once per counter on it, at most the count; an answer is how
/// many come from each; min the count's least, max the count or the counters there, whichever
/// is fewer); then the Pokémon they go to (min = max = 1). Each choice is asked even with one
/// allowed answer; 0 counters chosen ends it. Writes, for each source, a `heal` of 10 per
/// counter moved and a `counters` change on the target, as the importer writes "moved n damage
/// counters from … to …". The counters skip the damage order; a Knock Out waits for the end of
/// the action. In an attack, an opponent's Pokémon protected from its effects ("prevent all
/// effects of attacks") isn't a source, and counters moved onto it vanish (TPCi Rules Team,
/// 2017-05-04, https://compendium.pokegym.net/ruling/79/).
///
/// Would do nothing when no Pokémon in `from` has a damage counter and a Pokémon in `to`
/// other than it. Added by Munkidori ASC-99 (Adrena-Brain) and Sableye TEF-107 (Damage
/// Collection).
pub fn move_damage_counters(count: Count, from: Pokemons, to: Pokemons) -> Effect {
    Effect::MoveCounters {
        count,
        from,
        one_source: false,
        to,
    }
}

impl Effect {
    /// "from 1 of your Pokémon", on `move_damage_counters`: every counter moved comes from the
    /// same Pokémon, chosen first.
    pub fn from_1_pokemon(self) -> Effect {
        match self {
            Effect::MoveCounters { count, from, to, .. } => Effect::MoveCounters {
                count,
                from,
                one_source: true,
                to,
            },
            e => panic!("only move_damage_counters moves from 1 Pokémon, not {e:?}"),
        }
    }
}

/// "your Pokémon", "your opponent's Pokémon": `whose` side's Pokémon in play (Active and
/// Benched). For `move_damage_counters`.
pub fn pokemon_in_play(whose: Whose) -> Pokemons {
    Pokemons {
        whose: Some(whose),
        only: None,
    }
}

/// "Pokémon (yours or your opponent's)": every Pokémon in play, yours first.
pub fn any_pokemon_in_play() -> Pokemons {
    Pokemons {
        whose: None,
        only: None,
    }
}

/// "your opponent's Benched Pokémon": `whose` side's Benched Pokémon. For
/// `move_damage_counters`.
pub fn benched_pokemon(whose: Whose) -> Pokemons {
    Pokemons {
        whose: Some(whose),
        only: Some(Zone::Bench),
    }
}

/// "their Active Pokémon": `whose` side's Active Pokémon. For `move_damage_counters`.
pub fn active_pokemon(whose: Whose) -> Pokemons {
    Pokemons {
        whose: Some(whose),
        only: Some(Zone::Active),
    }
}

/// "if this Pokémon has any Darkness Energy attached": the Pokémon whose Ability it is has an
/// attached Energy that provides that type on it now (a Basic Energy of the type, or a
/// Special Energy whose card file provides it there; `cards::energy_provided`). For
/// `provided` (`ConditionNotMet` otherwise) or `when`. No choice, no change. Added by
/// Munkidori ASC-99.
pub fn this_pokemon_has_energy(t: Type) -> Condition {
    Condition::ThisPokemonHasEnergy(t)
}

/// "During your next turn, this Pokémon can't use `attack`." A lockout (`docs/engine.md`,
/// "Lockouts"): nothing happens as the attack runs and it writes no change; on its user's next
/// turn the Lockouts query reads it from the attack in the history, and using that attack is
/// `AttackLockedOut` while the Pokémon has stayed in the Active Spot, neither evolving nor
/// devolving. Only as a step the attack always runs (not under a condition or a coin flip).
/// Added by Riolu ASC-112 and Mega Lucario ex ASC-113.
pub fn this_pokemon_cant_use_next_turn(attack: &'static str) -> Effect {
    Effect::Lockout(Lockout::ThisPokemonCantUse(attack))
}

/// "During your next turn, this Pokémon can't attack." A lockout, read as
/// `this_pokemon_cant_use_next_turn` is, for every attack of the Pokémon: `AttackLockedOut`
/// on its user's next turn while it has stayed in the Active Spot, neither evolving nor
/// devolving. Only as a step the attack always runs. Added by Latias ex SSP-76.
pub fn this_pokemon_cant_attack_next_turn() -> Effect {
    Effect::Lockout(Lockout::ThisPokemonCantAttack)
}

/// "During your opponent's next turn, the Defending Pokémon can't attack." A lockout, read as
/// `this_pokemon_cant_use_next_turn` is: on the opponent's next turn, their Active that was the
/// Defending Pokémon and has stayed in the Active Spot, neither evolving nor devolving, can't
/// attack (`AttackLockedOut`). Added for M6b 05 (no real card file yet).
pub fn defending_cant_attack_next_turn() -> Effect {
    Effect::Lockout(Lockout::DefendingCantAttack)
}

/// "During your opponent's next turn, the Defending Pokémon can't retreat." As
/// `defending_cant_attack_next_turn`; retreating is `RetreatLockedOut` (switching by an effect
/// is still legal). Added by the test-only Clinging Test Pokémon.
pub fn defending_cant_retreat_next_turn() -> Effect {
    Effect::Lockout(Lockout::DefendingCantRetreat)
}

/// "During your opponent's next turn, they can't play any Item cards from their hand." A
/// lockout on the player: on the opponent's next turn, playing an Item card (a Trainer whose
/// kind is Item; Pokémon Tools aren't Items) is `ItemsLockedOut`. Added by the test-only
/// Clinging Test Pokémon.
pub fn opponent_cant_play_items_next_turn() -> Effect {
    Effect::Lockout(Lockout::OpponentCantPlayItems)
}

/// Test-only (M6 35): an effect no speed-up rule has classified. It does nothing, and no
/// speed-up rule lists it as safe. No real card file may use it.
pub fn unclassified() -> Effect {
    Effect::Unclassified
}

/// "If …, `step`": the step runs only if `condition` holds when its turn comes. No choice or
/// change of its own. It would do nothing when the public table shows the condition can't
/// hold (`drew_any` with an empty deck; `put_any_in_deck` when every earlier step does
/// nothing), or the step would do nothing.
pub fn when(condition: Condition, then: Effect) -> Effect {
    Effect::When {
        condition,
        then: Box::new(then),
    }
}

/// "If you drew any cards in this way": holds when an earlier step of this effect wrote a
/// draw of at least 1 card. Never with an empty deck. For `when`.
pub fn drew_any() -> Condition {
    Condition::DrewCards
}

/// "Your opponent's Active Pokémon is now Poisoned" (or Burned, Asleep, Confused, Paralyzed).
/// No choice. Writes one `condition` change with `add`; the fold makes Asleep, Confused and
/// Paralyzed replace each other, and Poisoned and Burned stack with them. It does nothing with
/// no Active Pokémon.
pub fn opponents_active_is_now(condition: ConditionKind) -> Effect {
    Effect::SpecialCondition {
        whose: Whose::Opponents,
        condition,
    }
}

/// "Your Active Pokémon is now Poisoned" ("the new Active Pokémon is now Poisoned", after a
/// switch), or another Special Condition: as `opponents_active_is_now`, on the player's own
/// Active. Added by Pecharunt ex SFA-39.
pub fn your_active_is_now(condition: ConditionKind) -> Effect {
    Effect::SpecialCondition {
        whose: Whose::Yours,
        condition,
    }
}

/// "If you do", after a switch: holds when an earlier step of this effect switched the
/// player's Active. For `when`; such a `when` would do nothing when every earlier step would.
/// No choice, no change. Added by Pecharunt ex SFA-39.
pub fn you_switched() -> Condition {
    Condition::Switched
}

/// "If you attached Energy to your Active Pokémon in this way": holds when an earlier step of this effect
/// attached a card to the Pokémon that is the player's Active now. For `when`; such a `when` would do
/// nothing when every earlier step would. No choice, no change. Not after a step that moves Energy
/// between Pokémon, which isn't attaching (`then` refuses it), nor in an attach trigger, whose action has the
/// turn's own attachment. Added by Janine's Secret Art PRE-112.
pub fn attached_to_your_active() -> Condition {
    Condition::AttachedToActive
}

/// "if this Pokémon is in the Active Spot": the Pokémon using the Ability is the player's
/// Active. For `provided` (`ConditionNotMet` otherwise). No choice, no change. Added by Mega
/// Kangaskhan ex MEG-104.
pub fn this_pokemon_is_active() -> Condition {
    Condition::ThisPokemonActive
}

/// An attack's damage other than a flat number (`docs/engine.md`, "Non-flat damage"): `per`
/// damage for each of `count`, read against the printed damage's sign. "60×" ("This attack
/// does 60 damage for each …") is `per` × the count; "10+" ("… does 20 more damage for each
/// …", "If heads, … 20 more damage") the printed damage + `per` × the count; "150-" ("… 20
/// less damage for each …") the printed damage − `per` × the count, not below 0. That is
/// step 1 of the damage order; the rest (effects on the attacker, Weakness, Resistance,
/// effects on the Defending Pokémon, prevention) applies to it. It places the attack's damage
/// itself, so it is the attack's first step (side effects after it); an attack with printed
/// flat damage can't take it, and an attack with any other printed damage is supported only
/// with it (`AttackUnsupported` otherwise). The count is an argument: `coin_heads(n)`,
/// `heads_until_tails()`, `prize_cards_your_opponent_took()`, `cards_in_your_hand()`; another count is a new
/// `DamageCount` arm.
///
/// No choice. A count of heads flips its coins first (a `CoinFlip` chance each, rolled or
/// called; one `coinFlip` change each), then writes one `damage` change on the opponent's
/// Active (none when it comes to 0). Added by Riolu PRE-50, Pecharunt ex SFA-39 and Mega
/// Kangaskhan ex MEG-104.
pub fn damage_for_each(per: u32, count: DamageCount) -> Effect {
    Effect::AttackDamage { per, count }
}

/// "If you don't have Lunatone on your Bench, this attack does nothing.": an attack whose
/// `condition` doesn't hold when it is used (after Confusion's flip, before any damage or
/// text) does nothing: no damage, its text doesn't run, and the turn still ends (the check
/// ladder, then the end of the turn). The attack stays legal either way. It starts the
/// attack's script: `does_nothing_unless(c).then(…)`. No choice; the attack writes no change
/// when it does nothing. Added by Solrock ASC-106.
pub fn does_nothing_unless(condition: Condition) -> Script {
    Script {
        rules: AttackRules {
            unless: Some(condition),
            ..AttackRules::default()
        },
        ..Script::default()
    }
}

/// "This attack's damage isn't affected by Weakness or Resistance.": the damage order skips
/// steps 3 and 4 for this attack's damage (the rest applies). On an attack's script, or alone
/// for an attack with no other text. No choice, no change of its own. Added by Solrock
/// ASC-106.
pub fn not_affected_by_weakness_or_resistance() -> Script {
    Script::default().not_affected_by_weakness_or_resistance()
}

/// "This attack's damage isn't affected by any effects on your opponent's Active Pokémon.":
/// steps 5 and 6 of the damage order leave out every effect on the Defending Pokémon itself
/// (its Ability, its attached cards), prevention included; effects from elsewhere (the
/// Stadium, another Pokémon's Ability), Weakness and Resistance still apply (`docs/engine.md`,
/// "Modifiers"; compendium 2095). On an attack's script, or alone. No choice, no change of its
/// own. Added by the test-only Piercing Test Pokémon.
pub fn not_affected_by_effects_on_opponents_active() -> Script {
    Script::default().not_affected_by_effects_on_opponents_active()
}

impl Script {
    /// `not_affected_by_weakness_or_resistance()` on an attack's script.
    pub fn not_affected_by_weakness_or_resistance(mut self) -> Script {
        self.rules.no_weakness_or_resistance = true;
        self
    }

    /// `not_affected_by_effects_on_opponents_active()` on an attack's script.
    pub fn not_affected_by_effects_on_opponents_active(mut self) -> Script {
        self.rules.no_effects_on_defending = true;
        self
    }
}

/// "Flip `n` coins. … for each heads" ("Flip a coin. If heads, …": 1), for `damage_for_each`.
pub fn coin_heads(n: u32) -> DamageCount {
    DamageCount::Heads(Flips::Coins(n))
}

/// "Flip a coin until you get tails. … for each heads", for `damage_for_each`.
pub fn heads_until_tails() -> DamageCount {
    DamageCount::Heads(Flips::UntilTails)
}

/// "for each Prize card your opponent has taken" (6 less their Prize cards remaining, public),
/// for `damage_for_each`.
pub fn prize_cards_your_opponent_took() -> DamageCount {
    DamageCount::PrizesTaken(Whose::Opponents)
}

/// "for each card in your hand" (as the step runs; public), for `damage_for_each` and
/// `damage_counters_for_each`.
pub fn cards_in_your_hand() -> DamageCount {
    DamageCount::CardsInHand(Whose::Yours)
}

/// "for each Fire Energy and each Lightning Energy attached to all of your Pokémon":
/// `energy_attached(&[Fire, Lightning], pokemon_in_play(Yours))`, for `damage_for_each`,
/// `damage_to_for_each` and `damage_counters_for_each`. Each Energy as its card provides it on the
/// Pokémon it is on, counted as a goal's Energy in total is (`cards::energy_counted`): a Double Energy
/// of a type is 2, and one that provides every type is 1. Any Energy ("for each Energy attached") isn't a
/// value of it yet.
pub fn energy_attached(types: &'static [Type], among: Pokemons) -> DamageCount {
    assert!(
        !types.is_empty(),
        "any Energy, whatever its type, isn't counted for damage yet"
    );
    DamageCount::EnergyOn { types, among }
}

/// "Flip a coin.": a chance (`CoinFlip`), rolled or called. `.if_heads(step)` says what heads
/// does. Writes one `coinFlip` change, then the step on heads. It never does nothing. In an
/// attack, a flip that changes the damage comes before the damage and a flip for a side
/// effect after it (`docs/engine.md`, "Card files").
pub fn flip_a_coin() -> Effect {
    Effect::FlipCoin { heads: None }
}

impl Effect {
    /// "If heads, `step`", after `flip_a_coin()`: the step runs on heads. Only a coin flip
    /// takes it.
    pub fn if_heads(self, step: Effect) -> Effect {
        match self {
            Effect::FlipCoin { heads: None } => Effect::FlipCoin {
                heads: Some(Box::new(step)),
            },
            step => panic!("only a coin flip has heads, not {step:?}"),
        }
    }
}

/// "If you have exactly `n` Prize cards remaining": your prize count is public. For `instead`
/// or `when`. Never counted as unable to hold.
pub fn prizes_remaining(n: u32) -> Condition {
    Condition::PrizesRemaining {
        whose: Whose::Yours,
        n,
    }
}

/// "if your opponent has exactly `n` Prize cards remaining" (Briar, with `provided`: the card
/// can't be played otherwise, `ConditionNotMet`). The prize count is public. No choice, no
/// change.
pub fn opponent_has_prizes(n: u32) -> Condition {
    Condition::PrizesRemaining {
        whose: Whose::Opponents,
        n,
    }
}

/// "if any of your Pokémon were Knocked Out during your opponent's last turn" (Unfair Stamp,
/// with `provided`: `ConditionNotMet` otherwise), in any way, but not in Pokémon Checkup
/// between turns (`queries::knocked_out_last_turn`). The history is public. No choice, no
/// change.
pub fn knocked_out_during_opponents_last_turn() -> Condition {
    Condition::KnockedOutLastTurn(Filter::any())
}

/// "if any of your Team Rocket's Pokémon were Knocked Out during your opponent's last turn"
/// (`pokemon().of_trainer("Team Rocket's")`): as `knocked_out_during_opponents_last_turn`, of the Pokémon whose
/// top card passed `filter` as it was Knocked Out (`queries::knocked_out_last_turn_that`). On a set-up
/// board that says one was and not which, what asks it is refused (`NotStated`). Added by Team
/// Rocket's Archer ASC-201.
pub fn knocked_out_during_opponents_last_turn_of(filter: Filter) -> Condition {
    Condition::KnockedOutLastTurn(filter)
}

/// "if you played Janine's Secret Art from your hand this turn" (`supporter().named("Janine's Secret Art")`):
/// the Supporter the player has played this turn passes `filter` (`queries::supporter_played_that`), wherever
/// the card is now. For `provided` (`ConditionNotMet` otherwise). The one being played doesn't count until it
/// has resolved. On a set-up board that says one was played and not which, what asks it is refused
/// (`NotStated`), but for a filter that asks no more than that (`supporter()`). No choice, no change. Not known to the solver.
/// Added by Crobat SFA-29.
pub fn you_played_this_turn(filter: Filter) -> Condition {
    Condition::SupporterPlayed(filter)
}

impl Effect {
    /// "draw `n` cards instead" when `condition` holds as the draw happens
    /// (`prizes_remaining(6)`, Lillie's Determination). Only a draw takes it. Choices, changes
    /// and when it does nothing are as `draw`'s.
    pub fn instead(self, n: u32, condition: Condition) -> Effect {
        match self {
            Effect::Draw {
                count, each_player, ..
            } => Effect::Draw {
                count,
                instead: Some((condition, n)),
                each_player,
            },
            step => panic!("only a draw has an instead count, not {step:?}"),
        }
    }

    /// "Each player …": the shuffle of the hand into the deck, or the draw, for both players,
    /// yours first (Judge). Your hand then the opponent's go into their decks, each with its
    /// `shuffle`; then your draw (a chance), then theirs (unknown cards from the passive
    /// opponent's deck, a chance from one with a known deck). It does nothing only when neither
    /// player has a card to shuffle in, or neither deck has a card to draw. Only a shuffle of
    /// the hand or a draw takes it.
    pub fn each_player(self) -> Effect {
        match self {
            Effect::ShuffleHandIntoDeck { .. } => Effect::ShuffleHandIntoDeck { each_player: true },
            Effect::Draw { count, instead, .. } => Effect::Draw {
                count,
                instead,
                each_player: true,
            },
            step => panic!("only a shuffle of the hand or a draw is for each player, not {step:?}"),
        }
    }
}

/// "A" or "up to n": at most `n`. In a Trainer or an Ability it takes at least 1 when there is
/// one, wherever the cards come from (the discard pile, in play, the hand); in an attack it may
/// take 0 (TPCi Rules Team 2026-02-19, https://compendium.pokegym.net/ruling/2301/; owner
/// 2026-12-07: Tool Scrapper discards at least 1 Tool, Aura Jab may attach none). From the deck
/// (searched, or its top cards looked at) and the discard pile the engine asks `Count::fewest`: for
/// `any_card()` it is at least 1 in an attack too (the same ruling's exception; Salazzle ex's Nasty
/// Plot), and for cards of a kind from the deck 0 anywhere, since only the player sees them
/// (2008-05-08, https://compendium.pokegym.net/ruling/903/).
pub fn up_to(n: u32) -> Count {
    Count::new(1, n, true)
}

/// Exactly `n` (fewer when there aren't that many): for a search of a public zone, such as
/// the discard pile ("Put a Pokémon … from your discard pile into your hand"). Also what a
/// bare number means. The player must take that many when they can, in an attack too.
pub fn exactly(n: u32) -> Count {
    Count::new(n, n, false)
}

/// "Any number": min 0, max as many as the player likes (and the destination has room for:
/// Precious Trolley puts up to the free Bench spaces). It may take 0 anywhere (the 2026-02-19
/// ruling above).
pub fn any_number() -> Count {
    Count::new(0, u32::MAX, false)
}

/// "a Pokémon": a Pokémon card. Every property of a filter must hold.
pub fn pokemon() -> Filter {
    Filter {
        all: vec![Property::Pokemon],
        or: None,
    }
}

/// "a Trainer card": an Item, a Pokémon Tool, a Supporter or a Stadium. Added by Team Rocket's
/// Petrel ASC-207.
pub fn trainer_card() -> Filter {
    Filter {
        all: vec![Property::Trainer],
        or: None,
    }
}

/// "a Supporter": a Supporter card.
pub fn supporter() -> Filter {
    Filter {
        all: vec![Property::Supporter],
        or: None,
    }
}

/// "a card": any card. A search for any card must take one when the deck has cards (owner,
/// 2026-12-07, `docs/rulings.md` "Playing a card"): `exactly(1)` for "a card", and `up_to(2)` for "up to 2
/// cards", which takes at least 1.
pub fn any_card() -> Filter {
    Filter {
        all: Vec::new(),
        or: None,
    }
}

/// "an Item card".
pub fn item() -> Filter {
    Filter {
        all: vec![Property::Item],
        or: None,
    }
}

/// "a Pokémon Tool card".
pub fn pokemon_tool() -> Filter {
    Filter {
        all: vec![Property::Tool],
        or: None,
    }
}

/// "a Stadium card".
pub fn stadium_card() -> Filter {
    Filter {
        all: vec![Property::Stadium],
        or: None,
    }
}

/// "a Basic Pokémon": a Pokémon card of the Basic stage.
pub fn basic_pokemon() -> Filter {
    Filter {
        all: vec![Property::Pokemon, Property::Stage(Stage::Basic)],
        or: None,
    }
}

/// "an Evolution Pokémon": Stage 1 or Stage 2.
pub fn evolution_pokemon() -> Filter {
    Filter {
        all: vec![Property::Pokemon, Property::Evolution],
        or: None,
    }
}

/// "a Basic Energy card".
pub fn basic_energy() -> Filter {
    Filter {
        all: vec![Property::BasicEnergy],
        or: None,
    }
}

/// "a Special Energy card".
pub fn special_energy() -> Filter {
    Filter {
        all: vec![Property::SpecialEnergy],
        or: None,
    }
}

/// "an Energy card", Basic or Special.
pub fn energy() -> Filter {
    Filter {
        all: vec![Property::Energy],
        or: None,
    }
}

impl Filter {
    /// "a Pokémon or a Basic Energy card": passes when this filter or `other` does. One `.or`
    /// per filter, and a property added after it panics as ambiguous.
    pub fn or(mut self, other: Filter) -> Filter {
        assert!(self.or.is_none(), "one .or(…) per filter");
        self.or = Some(Box::new(other));
        self
    }

    /// "with 70 HP or less": the printed HP.
    pub fn hp_at_most(mut self, hp: u32) -> Filter {
        assert!(self.or.is_none(), "a property after .or(…) is ambiguous");
        self.all.push(Property::HpAtMost(hp));
        self
    }

    /// "Fighting" in "a Basic Fighting Energy card" or "a Basic Fighting Pokémon": a Pokémon
    /// of that type, or an Energy that provides it.
    pub fn of_type(mut self, t: Type) -> Filter {
        assert!(self.or.is_none(), "a property after .or(…) is ambiguous");
        self.all.push(Property::OfType(t));
        self
    }

    /// "a Stage 1 Pokémon": `pokemon().of_stage(Stage1)` (or `Stage2`; `basic_pokemon()` is
    /// the Basic stage).
    pub fn of_stage(mut self, stage: Stage) -> Filter {
        assert!(self.or.is_none(), "a property after .or(…) is ambiguous");
        self.all.push(Property::Stage(stage));
        self
    }

    /// "that doesn't have a Rule Box" (Pokémon ex, Mega Evolution Pokémon ex, …).
    pub fn without_rule_box(mut self) -> Filter {
        assert!(self.or.is_none(), "a property after .or(…) is ambiguous");
        self.all.push(Property::NoRuleBox);
        self
    }

    /// "that has no Abilities": no Ability printed on the card. Added by Salvatore TEF-160.
    pub fn without_abilities(mut self) -> Filter {
        assert!(self.or.is_none(), "a property after .or(…) is ambiguous");
        self.all.push(Property::NoAbilities);
        self
    }

    /// "that has "Team Rocket" in its name": a card of any kind whose name has these words in it,
    /// whole words anywhere ("Team Rocket's Petrel"). Added by Team Rocket's Transceiver ASC-209.
    pub fn with_in_name(mut self, words: &'static str) -> Filter {
        assert!(self.or.is_none(), "a property after .or(…) is ambiguous");
        self.all.push(Property::InName(words));
        self
    }

    /// "Lillie's Pokémon" (`pokemon().of_trainer("Lillie's")`): a Pokémon with that trainer's
    /// name in its own, read as `with_in_name` reads it ("Lillie's Clefairy ex").
    pub fn of_trainer(mut self, trainer: &'static str) -> Filter {
        if !self.all.contains(&Property::Pokemon) {
            self.all.push(Property::Pokemon);
        }
        self.with_in_name(trainer)
    }

    /// "Janine's Secret Art": a card with this name. Added by Crobat SFA-29.
    pub fn named(mut self, name: &'static str) -> Filter {
        assert!(self.or.is_none(), "a property after .or(…) is ambiguous");
        self.all.push(Property::Named(name));
        self
    }

    /// "non-Darkness" in "a Basic non-Darkness Pokémon": not a Pokémon of that type, nor an
    /// Energy that provides it. Added by Risky Ruins MEG-127.
    pub fn not_of_type(mut self, t: Type) -> Filter {
        assert!(self.or.is_none(), "a property after .or(…) is ambiguous");
        self.all.push(Property::NotOfType(t));
        self
    }

    /// "except any Pecharunt ex": not a card with this name.
    pub fn except_named(mut self, name: &'static str) -> Filter {
        assert!(self.or.is_none(), "a property after .or(…) is ambiguous");
        self.all.push(Property::NotNamed(name));
        self
    }

    /// "Tera Pokémon": a Pokémon card with the Tera tag.
    pub fn tera(mut self) -> Filter {
        assert!(self.or.is_none(), "a property after .or(…) is ambiguous");
        self.all.push(Property::Tera);
        self
    }

    /// "Ancient Pokémon": a Pokémon card with the Ancient tag (an Ancient Trainer card, such as
    /// Ancient Booster Energy Capsule, isn't one).
    pub fn ancient(mut self) -> Filter {
        assert!(self.or.is_none(), "a property after .or(…) is ambiguous");
        self.all.push(Property::Ancient);
        self
    }

    /// "Future Pokémon": a Pokémon card with the Future tag. Added by Reboot Pod TEF-158.
    pub fn future(mut self) -> Filter {
        assert!(self.or.is_none(), "a property after .or(…) is ambiguous");
        self.all.push(Property::Future);
        self
    }

    /// "Pokémon ex": a Pokémon card with the ex tag (a Mega Evolution Pokémon ex is one too).
    pub fn ex(mut self) -> Filter {
        assert!(self.or.is_none(), "a property after .or(…) is ambiguous");
        self.all.push(Property::Ex);
        self
    }

    /// "Mega Evolution Pokémon ex": a Pokémon ex with the Mega Evolution tag, of any stage (a Basic
    /// one is one too). Added by Talonflame ex DLR-88.
    pub fn mega_evolution_ex(mut self) -> Filter {
        assert!(self.or.is_none(), "a property after .or(…) is ambiguous");
        self.all.push(Property::MegaEvolutionEx);
        self
    }
}

// ---- continuous effects -------------------------------------------------------------------
//
// A Tool's (`tool: …`), Stadium's (`stadium: …`), Special Energy's (`energy: …, continuous:
// …`) or Ability's (a Pokémon's `continuous: …`) continuous effects are modifiers and
// restrictions (`docs/engine.md`, "Continuous effects"): one, or a `vec![…]`. Each word below
// makes one for "the Pokémon this card is attached to" / "this Pokémon" (the holder); `.to(…)`
// names other targets, `.when_holder(…)` and `.while_holder(…)` a condition. They have no
// choices and write no changes: the queries of their kind read them each time. Attack cost,
// Retreat Cost and the restrictions are applied from M6b, HP from M8 01, the damage order's
// kinds from M8 02, Prize cards from M8 03.

pub use crate::engine::continuous::Source;
pub use crate::engine::{
    Amount, ContinuousEffect, ContinuousKind, CostChange, EarlyEvolution, InPlay, KnockedOutBy, Lifts,
    ModifierKind, Prevented, Prizes, Restriction, Role, Target,
};

fn continuous(kind: ContinuousKind) -> ContinuousEffect {
    ContinuousEffect {
        // The `card!` macro sets it from where the card file declares the effect.
        source: Source::Attached,
        target: holder(),
        condition: None,
        holder_is: None,
        when: None,
        kind,
    }
}

fn modifier(kind: ModifierKind) -> ContinuousEffect {
    continuous(ContinuousKind::Modifier(kind))
}

fn restriction(kind: Restriction) -> ContinuousEffect {
    continuous(ContinuousKind::Restriction(kind))
}

/// "Attacks used by … cost {C} more" (`more(&[Colorless])`), "cost {C} less" (`less(…)`), or
/// a set (`set(&[…])`): the target's attack costs. A set wins over additions and reductions;
/// additions come before reductions; a reduction takes {C} unless it names a type, and with
/// nothing left of its type it does nothing.
pub fn attack_cost(change: CostChange) -> ContinuousEffect {
    modifier(ModifierKind::AttackCost(change))
}

/// "The Retreat Cost of … is {C}{C} less" (`less(&[Colorless, Colorless])`), "{C} more", or
/// "has no Retreat Cost" (`set(&[])`): the target's Retreat Cost, combined as attack costs.
pub fn retreat_cost(change: CostChange) -> ContinuousEffect {
    modifier(ModifierKind::RetreatCost(change))
}

/// Symbols added to a cost.
pub fn more(symbols: &[Type]) -> CostChange {
    CostChange::More(symbols.to_vec())
}

/// Symbols taken off a cost.
pub fn less(symbols: &[Type]) -> CostChange {
    CostChange::Less(symbols.to_vec())
}

/// What a cost now is ("has no Retreat Cost": `set(&[])`).
pub fn set(symbols: &[Type]) -> CostChange {
    CostChange::Set(symbols.to_vec())
}

/// "Attacks used by this Pokémon do 30 more damage" (`damage_done(30)`, −30 for less): damage
/// step 2. With `.to(opponents_active()…)`, the holder's attacks to that Pokémon (Brave
/// Bangle).
pub fn damage_done(by: i32) -> ContinuousEffect {
    modifier(ModifierKind::DamageDone(Amount::By(by)))
}

/// "This Pokémon takes 30 less damage from attacks" (`damage_taken(-30)`): damage step 5. From
/// attacks of either player: a Pokémon's damage to itself or to its own Bench too. "… from attacks
/// from your opponent's Pokémon" (or from some of them) isn't a word yet (`docs/card-gaps.md`).
pub fn damage_taken(by: i32) -> ContinuousEffect {
    modifier(ModifierKind::DamageTaken(Amount::By(by)))
}

/// "Prevent all damage done to this Pokémon by attacks from your opponent's Pokémon": damage
/// step 6. Not the Pokémon's own self-damage.
pub fn prevent_damage_from_attacks() -> ContinuousEffect {
    modifier(ModifierKind::Prevent(Prevented::AttackDamage))
}

/// "Prevent all damage done to this Pokémon by attacks": damage step 6, from any attack, its
/// own self-damage too. Added by the test-only Guard Test Tool.
pub fn prevent_all_damage_from_attacks() -> ContinuousEffect {
    modifier(ModifierKind::Prevent(Prevented::AllAttackDamage))
}

/// "Prevent all effects of attacks used by your opponent's Pokémon done to the Pokémon this
/// card is attached to. (Existing effects are not removed. Damage is not an effect.)": an
/// attack's Special Condition on the target does nothing, and a lockout on the Defending
/// Pokémon doesn't start when the target was protected as the attack was used.
pub fn prevent_effects_of_attacks() -> ContinuousEffect {
    modifier(ModifierKind::Prevent(Prevented::AttackEffects))
}

/// "this Pokémon may use an attack it has twice" (Festival Lead): after its first attack and
/// the check ladder (the opponent promotes after a Knock Out), the turn goes on and it may
/// attack again, any of its attacks, while it's still the Active; a won game ends it. No
/// choice, no change.
pub fn attack_twice() -> ContinuousEffect {
    modifier(ModifierKind::SecondAttack)
}

/// "can evolve into {G} Pokémon during the turn they play those Pokémon, except during their
/// first turn" (`can_evolve_the_turn_played(pokemon().of_type(Grass))`): the target may evolve
/// into a card that passes `into` though it came into play or evolved this turn. Not on its
/// owner's first turn, nor the turn it devolved. A Pokémon an effect put into play counts too,
/// and Rare Candy's own limits stand (`turn::can_evolve_now`). No choice, no change. Added by
/// Forest of Vitality ASC-188.
pub fn can_evolve_the_turn_played(into: Filter) -> ContinuousEffect {
    modifier(ModifierKind::EvolveEarly(EarlyEvolution {
        into: Some(into),
        lifts: Lifts::TurnPlayed,
    }))
}

/// "can evolve during your first turn or the turn you play it": the target may evolve whenever
/// it's your turn, whatever the rulebook's timing rule says, the turn it devolved too (TPCi Rules
/// Team, 2026-04-09). Say when with `.while_holder(…)` or `.when(…)`. Rare Candy's own limits
/// stand. No choice, no change. Added by Eevee PRE-74.
pub fn can_evolve_on_your_first_turn_or_the_turn_played() -> ContinuousEffect {
    modifier(ModifierKind::EvolveEarly(EarlyEvolution {
        into: None,
        lifts: Lifts::FirstTurnToo,
    }))
}

/// "gets +20 HP" (`hp(20)`): what Knock Outs read (M8 01).
pub fn hp(by: i32) -> ContinuousEffect {
    modifier(ModifierKind::Hp(Amount::By(by)))
}

/// "The Weakness of … is now {P}" (`weakness(Some(Psychic))`), or "has no Weakness"
/// (`weakness(None)`): damage step 3 reads it (the first in force, if several).
pub fn weakness(now: Option<Type>) -> ContinuousEffect {
    modifier(ModifierKind::Weakness(now))
}

/// "has no Resistance" (`resistance(None)`), or a Resistance it now has: damage step 4.
pub fn resistance(now: Option<Type>) -> ContinuousEffect {
    modifier(ModifierKind::Resistance(now))
}

/// "your opponent takes 1 more Prize card" (`prize_cards(1)`, −1 for "1 fewer") for Knocking
/// Out the target, in any way unless `.if_knocked_out_by(…)` says how. Read at the Knock Out
/// from the Pokémon as it was (`continuous::prizes_owed`): the changes add up, not below 0.
/// With `during_this_turn`, "take 1 more Prize card" (Briar). No choice, no change.
pub fn prize_cards(by: i32) -> ContinuousEffect {
    modifier(ModifierKind::PrizeCards(Prizes {
        amount: Amount::By(by),
        when: KnockedOutBy::Any,
    }))
}

/// "Knocked Out by damage from an attack from your opponent's Pokémon": the Knock Out comes
/// right after an attack of the opponent's whose damage hit the Pokémon (not damage counters
/// its text placed, not Checkup, not an Ability; `queries::knocked_out_by_attack_damage`).
/// For `.if_knocked_out_by(…)`; `.used_by(filter)` for "an attack used by your Tera Pokémon".
pub fn attack_damage() -> KnockedOutBy {
    KnockedOutBy::AttackDamage { attacker: None }
}

impl KnockedOutBy {
    /// "… from an attack used by your Tera Pokémon": `attack_damage().used_by(pokemon().tera())`,
    /// the attacking Pokémon's top card as it attacked passes the filter.
    pub fn used_by(self, filter: Filter) -> KnockedOutBy {
        match self {
            KnockedOutBy::AttackDamage { .. } => KnockedOutBy::AttackDamage {
                attacker: Some(filter),
            },
            other => panic!("only attack_damage() has an attacker, not {other:?}"),
        }
    }
}

/// The holder: "the Pokémon this card is attached to", "this Pokémon" (the default).
pub fn holder() -> Target {
    Target {
        role: Role::Holder,
        filter: None,
        is: None,
    }
}

/// "your Pokémon": each of the source owner's Pokémon in play.
pub fn your_pokemon() -> Target {
    Target {
        role: Role::YourPokemon,
        filter: None,
        is: None,
    }
}

/// "your Benched Pokémon": each of the source's owner's Benched Pokémon. Added by Shaymin DRI-10.
pub fn your_benched_pokemon() -> Target {
    Target {
        role: Role::YourBenched,
        filter: None,
        is: None,
    }
}

/// "your opponent's Active Pokémon".
pub fn opponents_active() -> Target {
    Target {
        role: Role::OpponentsActive,
        filter: None,
        is: None,
    }
}

/// "each Pokémon in play (both yours and your opponent's)".
pub fn each_pokemon_in_play() -> Target {
    Target {
        role: Role::EachPokemonInPlay,
        filter: None,
        is: None,
    }
}

/// "your opponent": the player, for a restriction on what they can play.
pub fn your_opponent() -> Target {
    Target {
        role: Role::Opponent,
        filter: None,
        is: None,
    }
}

/// "is in the Active Spot".
pub fn in_the_active_spot() -> InPlay {
    InPlay::Active
}

/// "has a Pokémon Tool attached".
pub fn has_a_tool_attached() -> InPlay {
    InPlay::ToolAttached
}

/// "has any Energy attached".
pub fn has_energy_attached() -> InPlay {
    InPlay::EnergyAttached
}

/// "has no Abilities": the target's Abilities are removed (`AbilitiesRemoved` for its
/// `UseAbility`, and its Ability's continuous effects stop). Ability removal is worked out
/// first: a remover works unless a remover that works removes it; two that would remove each
/// other stop the session with `Unsupported`.
pub fn no_abilities() -> ContinuousEffect {
    restriction(Restriction::NoAbilities { except: None })
}

/// "has no Abilities, except for Midnight Fluttering": as `no_abilities()`, sparing the
/// Ability of that name.
pub fn no_abilities_except(name: &'static str) -> ContinuousEffect {
    restriction(Restriction::NoAbilities { except: Some(name) })
}

/// "lose any Ability that requires the Pokémon using it to Knock Out itself" (Damp): removes
/// only Abilities marked `.knocks_out_itself()` (`KnockOutAbilityLost`), worked out with the
/// other removers.
pub fn no_knock_out_itself_abilities() -> ContinuousEffect {
    restriction(Restriction::NoKnockOutItselfAbilities)
}

/// "can't play any ACE SPEC cards from their hand", with `.to(your_opponent())`: playing an ACE
/// SPEC card is `AceSpecRestricted`.
pub fn cant_play_ace_spec() -> ContinuousEffect {
    restriction(Restriction::NoAceSpec)
}

/// "recovers from all Special Conditions and can't be affected by any Special Conditions": the
/// target loses its Special Conditions as soon as the effect applies (in the action that made
/// it apply: the Stadium played, an Energy attached), and a Special Condition put on it does
/// nothing.
pub fn no_special_conditions() -> ContinuousEffect {
    restriction(Restriction::NoSpecialConditions)
}

/// "Confused Pokémon … don't recover from that Special Condition when they evolve or devolve":
/// `keeps_when_evolving(Confused)`. Every other Special Condition still ends then.
pub fn keeps_when_evolving(condition: ConditionKind) -> ContinuousEffect {
    restriction(Restriction::KeepsWhenEvolving(condition))
}

impl Target {
    /// Only the targets whose top card passes the filter ("each Tera Pokémon in play":
    /// `each_pokemon_in_play().that(pokemon().tera())`).
    pub fn that(mut self, filter: Filter) -> Target {
        self.filter = Some(filter);
        self
    }

    /// Only the targets that are so in play ("Each Pokémon that has any Energy attached":
    /// `each_pokemon_in_play().that_is(has_energy_attached())`).
    pub fn that_is(mut self, is: InPlay) -> Target {
        self.is = Some(is);
        self
    }
}

impl ContinuousEffect {
    /// Whom it applies to, when not the holder.
    pub fn to(mut self, target: Target) -> ContinuousEffect {
        self.target = target;
        self
    }

    /// Only while the Pokémon the source is on (its top card) passes the filter ("If the
    /// Pokémon this card is attached to has no Rule Box", "The {G} Pokémon this card is
    /// attached to"). A Stadium's never holds: it's on no Pokémon.
    pub fn when_holder(mut self, filter: Filter) -> ContinuousEffect {
        self.condition = Some(filter);
        self
    }

    /// Only while the Pokémon the source is on is so in play ("As long as this Pokémon is in
    /// the Active Spot": `.while_holder(in_the_active_spot())`; "If this Pokémon has a Pokémon
    /// Tool attached": `.while_holder(has_a_tool_attached())`). A Stadium's never holds.
    pub fn while_holder(mut self, is: InPlay) -> ContinuousEffect {
        self.holder_is = Some(is);
        self
    }

    /// Only while the condition holds for the source's owner and holder ("If Festival Grounds
    /// is in play": `.when(stadium_in_play("Festival Grounds"))`). A Stadium's never holds.
    pub fn when(mut self, condition: Condition) -> ContinuousEffect {
        self.when = Some(condition);
        self
    }

    /// On a Prize-card modifier: only when the target was Knocked Out so ("If the … Pokémon this
    /// card is attached to is Knocked Out by damage from an attack from your opponent's
    /// Pokémon": `.if_knocked_out_by(attack_damage())`). Panics on any other modifier.
    pub fn if_knocked_out_by(mut self, when: KnockedOutBy) -> ContinuousEffect {
        match &mut self.kind {
            ContinuousKind::Modifier(ModifierKind::PrizeCards(prizes)) => prizes.when = when,
            other => panic!("only prize_cards(…) has a Knock Out condition, not {other:?}"),
        }
        self
    }

    /// The attack's own cost text ("This attack costs {C} less …"), on a Pokémon's card file:
    /// its source is that attack, so it changes only that attack's cost, for the Pokémon
    /// using it.
    pub fn of_attack(mut self, attack: &'static str) -> ContinuousEffect {
        self.source = Source::Attack(attack);
        self
    }
}

impl From<ContinuousEffect> for Vec<ContinuousEffect> {
    fn from(e: ContinuousEffect) -> Vec<ContinuousEffect> {
        vec![e]
    }
}

/// A Special Energy's "As long as this card is attached to a Pokémon, it provides {G}
/// Energy": one unit of the type while attached (`docs/engine.md`, "Provides"). It pays
/// attack and Retreat Costs and counts for Energy attached of that type; Colorless counts
/// for no type. No choices, no changes: it's a value the engine reads, never stored.
pub fn provides(t: Type) -> crate::cards::Provides {
    crate::cards::Provides {
        units: vec![crate::cards::Unit(vec![t])],
        when: None,
    }
}

/// "it provides every type of Energy but provides only `n` Energy at a time" (Prism Energy with 1, Neo
/// Upper Energy with 2): `n` units, each of which counts as any one type. As `provides` otherwise.
pub fn provides_every_type(n: usize) -> crate::cards::Provides {
    let every = vec![
        Grass, Fire, Water, Lightning, Psychic, Fighting, Darkness, Metal, Dragon,
    ];
    crate::cards::Provides {
        units: vec![crate::cards::Unit(every); n],
        when: None,
    }
}

impl crate::cards::Provides {
    /// One more unit, of type `t` ("provides {C}{C}").
    pub fn and(mut self, t: Type) -> Self {
        self.units.push(crate::cards::Unit(vec![t]));
        self
    }

    /// Only while the Pokémon it's attached to (its top card) passes the filter ("If this
    /// card is attached to a Basic Pokémon, …"); otherwise an earlier `provides` of the card
    /// applies, or nothing.
    pub fn when(mut self, holder: Filter) -> Self {
        self.when = Some(holder);
        self
    }
}

/// A Special Energy's attach trigger, "When you attach this card from your hand to a Pokémon,
/// …" (`docs/engine.md`, "Attach trigger"): its script runs inside the `attachEnergy` action,
/// right after the move, and only there: an Energy attached by an effect (Wondrous Patch)
/// never fires it. Its choices pause inside the action. It isn't a card played, so there is no
/// "would do nothing" check: the attachment is legal whatever the script does, and a step that
/// can do nothing (a draw from an empty deck) does nothing. A card file writes it as
/// `when_attached_from_hand: script`, or `onto(filter, script)`.
#[derive(Clone, Debug, PartialEq)]
pub struct AttachTrigger {
    /// "to a Psychic Pokémon": it fires only when the Pokémon's top card passes; none, onto
    /// any Pokémon.
    pub onto: Option<Filter>,
    pub script: Script,
}

impl From<Script> for AttachTrigger {
    fn from(script: Script) -> AttachTrigger {
        AttachTrigger { onto: None, script }
    }
}

impl From<Effect> for AttachTrigger {
    fn from(step: Effect) -> AttachTrigger {
        Script::from(step).into()
    }
}

/// "When you attach this card from your hand to a Psychic Pokémon, …": the attach trigger
/// fires only when the Pokémon it's attached to (its top card) passes `filter`; attached to
/// another, nothing happens (no choice, no change beyond the attachment).
pub fn onto(filter: Filter, script: impl Into<Script>) -> AttachTrigger {
    AttachTrigger {
        onto: Some(filter),
        script: script.into(),
    }
}

/// "Whenever … puts a … Pokémon onto … Bench, …": a card's trigger on a Pokémon put onto a
/// Bench (`docs/engine.md`, "Triggers"), with the script it runs, which acts on that Pokémon
/// (`on_that_pokemon()`). It fires once per Pokémon put onto a Bench whose fields pass, during
/// a turn, and resolves as a `trigger` action of the card, controlled by the player whose Bench
/// it is; skipped, writing nothing, when its script would do nothing. A Stadium writes it as
/// `whenever_put_onto_bench: (put_onto_bench(filter)…, script)`. Added by Risky Ruins MEG-127.
#[derive(Clone, Debug, PartialEq)]
pub struct BenchTrigger {
    pub on: PutOntoBench,
    pub script: Script,
}

impl<S: Into<Script>> From<(PutOntoBench, S)> for BenchTrigger {
    fn from((on, script): (PutOntoBench, S)) -> BenchTrigger {
        BenchTrigger {
            on,
            script: script.into(),
        }
    }
}

/// "puts a Basic Pokémon onto your Bench": the "put onto a Bench" trigger (`PutOntoBench`) for
/// a Pokémon whose card passes `which`, onto the watching card's owner's Bench, by any route
/// (played from the hand or put there by an effect), any time. `.any_players()` and
/// `.during_their_turn()` narrow or widen it.
pub fn put_onto_bench(which: Filter) -> PutOntoBench {
    PutOntoBench {
        whose: BenchOf::Yours,
        which: BenchedPokemon::Passing(which),
        from: BenchedFrom::AnyZone,
        when: BenchedWhen::AnyTime,
    }
}

impl PutOntoBench {
    /// "any player puts … onto their Bench": either player's Bench.
    pub fn any_players(mut self) -> PutOntoBench {
        self.whose = BenchOf::Either;
        self
    }

    /// "during their turn": only during the turn of the player whose Bench it is; one put onto
    /// a player's Bench during the other player's turn doesn't fire it (owner, 2026-12-17).
    pub fn during_their_turn(mut self) -> PutOntoBench {
        self.when = BenchedWhen::TheirTurn;
        self
    }
}

/// A Tool's or Special Energy's "If the Pokémon this card is attached to is in the Active Spot
/// and is damaged by an attack from your opponent's Pokémon (even if this Pokémon is Knocked
/// Out), …" (`docs/engine.md`, "Triggers"): it fires after an `attack` action whose `damage`
/// change (more than 0) hit the Pokémon it's attached to while that Pokémon was its owner's
/// Active, before the check ladder (so a Knock Out by that damage still fires it). Its
/// controller is the card's owner; it resolves as triggers do, as one `trigger` action of the
/// card holding its script's changes, the turn player's triggers first, an order choice for
/// several at once. Damage prevented or reduced to 0, self-damage, damage counters and damage
/// to a Benched Pokémon fire nothing. Skipped, writing nothing, when what both players can see
/// shows its script would do nothing (as an attach trigger). A card file writes it as
/// `when_damaged_by_an_attack: script`, or `if_holder(filter, script)`. Added by Spiky Energy
/// JTG-159.
#[derive(Clone, Debug, PartialEq)]
pub struct DamagedTrigger {
    /// "If the Darkness Pokémon this card is attached to …": it fires only when the Pokémon's
    /// top card passes; none, on any Pokémon.
    pub holder: Option<Filter>,
    pub script: Script,
}

impl From<Script> for DamagedTrigger {
    fn from(script: Script) -> DamagedTrigger {
        DamagedTrigger { holder: None, script }
    }
}

impl From<Effect> for DamagedTrigger {
    fn from(step: Effect) -> DamagedTrigger {
        Script::from(step).into()
    }
}

/// "If the Darkness Pokémon this card is attached to …": a `when_damaged_by_an_attack`
/// trigger that fires only when the Pokémon's top card passes `filter`. Added by Punk Helmet
/// PFL-92.
pub fn if_holder(filter: Filter, script: impl Into<Script>) -> DamagedTrigger {
    DamagedTrigger {
        holder: Some(filter),
        script: script.into(),
    }
}
