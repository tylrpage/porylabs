//! Card effects as engine steps (`docs/engine.md`, "Effect kinds", one-shot): what the
//! card files' DSL (`crate::cards::dsl`) builds.
//!
//! `Effect` is the list of effects. Everything the engine does for one is in its own file here in
//! `effect/`, named after it, as a `Handler`; `handler` is the one match that hands an effect to its file. An
//! effect's file never uses another effect's file: what two or more of them use is in `effect/shared/`.
//! Playing a card, an Ability or a Stadium, whose scripts these are the steps of, is `playing.rs`.

mod attach;
mod attack_damage;
mod bench_this;
mod counters;
mod damage;
mod devolve;
mod discard;
mod draw;
mod draw_for;
mod draw_until;
mod evolve_from_deck;
mod evolve_skipping_stage_1;
mod flip_coin;
mod hand_to_deck_bottom;
mod lasting;
mod leave;
mod lockout;
mod look;
mod modes;
mod move_counters;
mod opponent_draws;
mod search;
mod self_damage;
mod shared;
mod shuffle_deck;
mod shuffle_hand_into_deck;
mod special_condition;
mod switch_active;
mod this_turn;
mod unclassified;
mod when;

use std::fmt::Debug;
use std::sync::Arc;

use crate::game::action::{ConditionKind, Zone};
use crate::game::record::Contents;
use crate::game::{Id, Player};

use super::{EngineError, Input, Pause, Pick, Session, Step};

pub use attach::AttachFrom;
pub use counters::CountersOn;
pub use draw_for::Each;
pub use evolve_skipping_stage_1::skips_stage_1;
pub use leave::{Leaving, LeavingFrom};
pub(super) use look::looked_at;
pub use look::{LookTo, Rest};
pub use shared::amount::{DamageCount, Flips, energy_on};
pub(super) use shared::answer::one_card;
pub use shared::attaching::{AttachAmong, AttachTo, Share};
pub use shared::condition::Condition;
pub use shared::count::Count;
pub use shared::filter::{Filter, Property, Stage, Type};
pub use shared::pokemon::{Pokemons, WhichPokemon, Whose};
#[cfg(test)]
pub(super) use shared::running::running_card;

/// One step of a card's effect: plain data.
#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    /// The player discards `count` cards that pass `filter`, of their choice, from `from`
    /// (only the hand so far).
    Discard {
        from: Zone,
        count: Count,
        filter: Filter,
    },
    /// The player looks through `from` (the deck, the discard pile or the hand) for cards that pass
    /// `filter` and puts the ones they choose into `to` (from the deck: the hand, the Bench
    /// up to its limit, or the top of the deck; from the discard pile: the hand, or the deck's pool;
    /// from the hand: the top of the deck). On top of the deck they go in the order the player
    /// picks, after the rest of a deck searched is shuffled.
    Search {
        from: Zone,
        filter: Filter,
        count: Count,
        to: Zone,
        /// Both players see the cards found.
        reveal: bool,
    },
    ShuffleDeck,
    /// The card in the hand whose Ability is being used goes onto its player's Bench (Excited Dive).
    /// It isn't played from the hand.
    BenchThis,
    /// The player looks at the top `count` cards of their deck (all of them, with fewer): the known
    /// top cards, then the pool's, then the bottom ones, as a draw takes them. They put `take` of those
    /// that pass `filter` where `to` says (the hand, or their Pokémon, shared as an `Attach` shares
    /// them), and the others go where `rest` says.
    Look {
        count: u32,
        filter: Filter,
        take: Count,
        to: LookTo,
        /// Both players see the cards taken.
        reveal: bool,
        rest: Rest,
    },
    /// The Active of `whose` side switches with 1 of that side's Benched Pokémon whose top
    /// card passes `filter`, of the player's choice (Switch: yours; Boss's Orders: your
    /// opponent's; Subjugating Chains: a Benched Darkness Pokémon except any Pecharunt ex),
    /// while that side's Active's top card passes `active` (Surfing Beach: "their Active Water
    /// Pokémon").
    SwitchActive {
        whose: Whose,
        filter: Filter,
        active: Filter,
    },
    /// The player's hand into their deck, then a shuffle; each player's in turn when
    /// `each_player` (Judge).
    ShuffleHandIntoDeck {
        each_player: bool,
    },
    /// The player chooses 1 of their Basic Pokémon in play and evolves it with a Stage 2
    /// from their hand that evolves from it, skipping the Stage 1 (Rare Candy).
    EvolveSkippingStage1,
    /// The player searches their deck for a card that passes `filter` and evolves from 1 of
    /// their Pokémon in play, and puts it onto that Pokémon to evolve it (Salvatore). The timing
    /// rule for evolving doesn't bind it. The card isn't played from the hand.
    EvolveFromDeck {
        filter: Filter,
    },
    /// The player draws `count` cards, or the instead count while its condition holds (as
    /// many as the deck has, if fewer); then their opponent draws as many when `each_player`
    /// (Judge).
    Draw {
        count: u32,
        instead: Option<(Condition, u32)>,
        each_player: bool,
    },
    /// `then` runs only if `condition` holds when its turn comes.
    When {
        condition: Condition,
        then: Box<Effect>,
    },
    /// Cards in play leave it (`Leaving`): into the hand, the discard pile, or the deck, which is
    /// then shuffled, each card's owner's. In an attack, not those of an opponent's Pokémon
    /// protected from its effects.
    Leave {
        what: Leaving,
        to: Zone,
    },
    /// The Active Pokémon of `whose` side is now affected by a Special Condition (Asleep,
    /// Confused and Paralyzed replace each other; Poisoned and Burned stack with them).
    SpecialCondition {
        whose: Whose,
        condition: ConditionKind,
    },
    /// "Flip a coin. If heads, …": a chance, rolled or called; `heads` runs on heads.
    FlipCoin {
        heads: Option<Box<Effect>>,
    },
    /// The player draws until they have `hand_size` cards in their hand (as many as the deck
    /// has, if fewer). The card being played isn't in the hand.
    DrawUntil {
        hand_size: u32,
    },
    /// A lasting "can't" effect of an attack (`lockout::Lockout`): nothing happens as it
    /// runs; the Lockouts query reads it from the attack in the history.
    Lockout(super::Lockout),
    /// The player draws `count` cards for each of `each` (as many as the deck has, if fewer).
    DrawFor {
        count: u32,
        each: Each,
    },
    /// The player attaches `count` cards that pass `filter` from `from` (so far only the discard
    /// pile, the deck, or 1 card from another of their Pokémon) to the Pokémon of theirs `to` says,
    /// shared as it says: a choice of the cards, then of the Pokémon (one for all of them, or one for
    /// each card in turn), never one the card is on already. From the deck it is a search, which may
    /// find fewer; with one card each, the Pokémon are chosen before it.
    Attach {
        from: AttachFrom,
        filter: Filter,
        count: Count,
        to: AttachTo,
        /// No two of the cards are of one type. From the deck only.
        different_types: bool,
        /// How many of the cards found go into the hand; only the others are attached. With no more
        /// found than this, none is. From the deck only.
        to_hand: u32,
        /// Both players see the cards found.
        reveal: bool,
    },
    /// The player devolves 1 of their evolved Pokémon whose top card passes `filter`, putting
    /// the Evolution cards they choose from the top of it into their hand. It can't evolve
    /// again this turn (`devolved_this_turn`).
    Devolve {
        filter: Filter,
    },
    /// The hand of `whose` side goes on the bottom of that player's deck, shuffled first.
    HandToDeckBottom {
        whose: Whose,
    },
    /// The player's opponent draws `count` cards (as many as their deck has, if fewer).
    OpponentDraws {
        count: u32,
    },
    /// "Choose 1:": the player picks one of the modes, each a list of steps, and its steps run.
    /// A mode whose steps would all do nothing, from what both players can see, isn't offered
    /// (the card rule on effects that would do nothing); one mode left is still asked.
    ///
    /// With `may`, "You may …. If you do, …": one mode, which the player may leave. `may` is the place
    /// among its steps of the one the text makes optional; the others run only with it. It is offered
    /// only when that step would do something.
    Modes {
        modes: Vec<Vec<Effect>>,
        may: Option<usize>,
    },
    /// "During this turn, …": a continuous effect in force for the player for the rest of the
    /// turn (`Source::ThisTurn`, `continuous::this_turn`: a step a played Trainer always runs).
    /// Nothing happens as it runs.
    ThisTurn(Box<super::ContinuousEffect>),
    /// "During your opponent's next turn, …" / "During your next turn, …" in an attack: a
    /// continuous effect held by this Pokémon or the Defending Pokémon for that turn
    /// (`Source::LeftByAttack`, `continuous::left_by_attacks`). As it runs it marks itself in
    /// force (a `duringNextTurn` change); on the Defending Pokémon, not when the effects of
    /// attacks done to it are prevented then (Mist Energy).
    Lasting(Box<crate::engine::continuous::Lasting>),
    /// "This Pokémon also does `amount` damage to itself": an attack's self-damage, after its
    /// damage to the opponent, in the same damage order (`turn::attack_damages`).
    SelfDamage {
        amount: u32,
    },
    /// An attack's damage worked out from its printed sign (`docs/engine.md`, "Non-flat
    /// damage"): `per` for each of `count`, read against the printed damage ("20×", "20+",
    /// "150-"); then the damage order from step 2. It places the attack's damage itself, so
    /// the engine doesn't (`turn::resolve`). Coin flips it counts come first.
    AttackDamage {
        per: u32,
        count: DamageCount,
    },
    /// An attack's damage to the Pokémon `to` says (`docs/engine.md`, "Damage to other Pokémon"):
    /// `per`, or `per` for each of `count`, to each of them, in the damage order. It is the
    /// attack's whole damage when none is printed, or comes on top of the printed damage, which
    /// the engine places first.
    Damage {
        per: u32,
        count: Option<DamageCount>,
        to: WhichPokemon,
    },
    /// Damage counters placed by an effect (`docs/engine.md`, "Knock Outs, prizes and attacks"):
    /// `per` counters, or `per` for each of `count`, on `on`. They skip the whole damage order;
    /// only prevention of effects stops them (in an attack: "prevent all effects of attacks"
    /// on the opponent's Pokémon). A Pokémon they bring to its HP is Knocked Out once the
    /// action has resolved (the check ladder).
    Counters {
        per: u32,
        count: Option<DamageCount>,
        on: CountersOn,
    },
    /// Damage counters moved (`move_damage_counters`): up to `count` of them from Pokémon in
    /// `from` (only 1 of them when `one_source`) to 1 Pokémon in `to`, never one they come
    /// from. A choice of the source when `one_source` (`MoveCounters`), then of how many from
    /// each (`CountersFrom`), then of the Pokémon they go to (`CountersOnto`). Like placed
    /// counters they skip the damage order. In an attack, "prevent all effects of attacks" on
    /// an opponent's Pokémon keeps its counters where they are, and counters moved onto it
    /// vanish (TPCi Rules Team, 2017-05-04, https://compendium.pokegym.net/ruling/79/).
    MoveCounters {
        count: Count,
        from: Pokemons,
        one_source: bool,
        to: Pokemons,
    },
    /// Test-only (M6 35): does nothing, standing in for a kind of effect the solver's rules
    /// haven't classified. No real card file uses it (the fast guard).
    Unclassified,
}

/// The effect's file. The only match over every effect here.
fn handler(effect: &Effect) -> &'static dyn Handler {
    match effect {
        Effect::Discard { .. } => &discard::Discard,
        Effect::Search { .. } => &search::Search,
        Effect::ShuffleDeck => &shuffle_deck::ShuffleDeck,
        Effect::BenchThis => &bench_this::BenchThis,
        Effect::Look { .. } => &look::Look,
        Effect::SwitchActive { .. } => &switch_active::SwitchActive,
        Effect::ShuffleHandIntoDeck { .. } => &shuffle_hand_into_deck::ShuffleHandIntoDeck,
        Effect::EvolveSkippingStage1 => &evolve_skipping_stage_1::EvolveSkippingStage1,
        Effect::EvolveFromDeck { .. } => &evolve_from_deck::EvolveFromDeck,
        Effect::Draw { .. } => &draw::Draw,
        Effect::When { .. } => &when::When,
        Effect::Leave { .. } => &leave::Leave,
        Effect::SpecialCondition { .. } => &special_condition::SpecialCondition,
        Effect::FlipCoin { .. } => &flip_coin::FlipCoin,
        Effect::DrawUntil { .. } => &draw_until::DrawUntil,
        Effect::Lockout(_) => &lockout::Lockout,
        Effect::DrawFor { .. } => &draw_for::DrawFor,
        Effect::Attach { .. } => &attach::Attach,
        Effect::Devolve { .. } => &devolve::Devolve,
        Effect::HandToDeckBottom { .. } => &hand_to_deck_bottom::HandToDeckBottom,
        Effect::OpponentDraws { .. } => &opponent_draws::OpponentDraws,
        Effect::Modes { .. } => &modes::Modes,
        Effect::ThisTurn(_) => &this_turn::ThisTurn,
        Effect::Lasting(_) => &lasting::Lasting,
        Effect::SelfDamage { .. } => &self_damage::SelfDamage,
        Effect::AttackDamage { .. } => &attack_damage::AttackDamage,
        Effect::Damage { .. } => &damage::Damage,
        Effect::Counters { .. } => &counters::Counters,
        Effect::MoveCounters { .. } => &move_counters::MoveCounters,
        Effect::Unclassified => &unclassified::Unclassified,
    }
}

/// What the engine does for one effect: its file's own. Each function gets the effect, a value of the
/// file's variant.
trait Handler {
    /// Whether what both players can see shows the step would do nothing (owner ruling,
    /// `docs/engine.md`, "Playing a card whose effect would do nothing"). Never reads the deck's
    /// contents or the prizes: a search of a deck that still has cards might find something.
    /// `card` is the one played, or the Pokémon using its Ability; `before` are the script's steps
    /// ahead of this one.
    fn does_nothing(&self, s: &Session, player: Player, card: Id, before: &[Effect], effect: &Effect)
    -> bool;

    /// Whether the conditions its text sets for playing the card hold.
    fn condition_met(&self, _s: &Session, _player: Player, _effect: &Effect) -> bool {
        true
    }

    /// Whether it can be a cost: `can_pay` can judge it.
    fn is_a_cost(&self, _cost: &Effect) -> bool {
        false
    }

    /// Whether the player can pay it as a cost now (`card` is the one played).
    fn can_pay(&self, _s: &Session, _player: Player, _card: Id, _cost: &Effect) -> bool {
        false
    }

    /// Runs it. The pause returned waits for the player's choice or the chance's outcome, which
    /// `resume` gets. `EngineError::Unsupported`: a value that isn't built yet.
    fn run(&self, s: &mut Session, player: Player, effect: &Effect) -> Result<Option<Pause>, EngineError>;

    /// Goes on, given the choice or the outcome `run` paused for.
    fn resume(
        &self,
        _s: &mut Session,
        _player: Player,
        effect: &Effect,
        _input: Input,
    ) -> Result<(), EngineError> {
        unreachable!("{effect:?} has no choice")
    }

    /// Of an effect that looks through the deck (`shared::deck_search`): the choice among the cards
    /// in `pool`, once the player looks at it. `left_out`: the Pokémon that get none.
    fn choose_found(
        &self,
        _s: &mut Session,
        _player: Player,
        effect: &Effect,
        _pool: &Contents,
        _left_out: &[Id],
    ) -> Result<Option<Pause>, EngineError> {
        unreachable!("{effect:?} doesn't search the deck")
    }

    /// Then: the cards picked leave the deck.
    fn take_found(
        &self,
        _s: &mut Session,
        _player: Player,
        effect: &Effect,
        _left_out: &[Id],
        _picks: Vec<Pick>,
    ) -> Result<(), EngineError> {
        unreachable!("{effect:?} doesn't search the deck")
    }
}

/// A later step of an effect, waiting in the queue (`Step::Next`): plain data its file declares, for what
/// it does after its first choice or chance.
pub(super) trait NextStep: Debug + Send + Sync {
    /// Runs it; the pause returned waits for what `resume` gets.
    fn exec(&self, s: &mut Session) -> Result<Option<Pause>, EngineError>;

    /// Goes on, given the choice or the outcome `exec` paused for.
    fn resume(&self, _s: &mut Session, _input: Input) -> Result<(), EngineError> {
        unreachable!("{self:?} doesn't wait for a choice")
    }

    /// Whether it names the card (`docs/engine.md`, "Duplicate options").
    fn names(&self, id: Id) -> bool;

    /// The effect it is a step of, when that counts as still to run (`Session::effects_ahead`).
    fn effect(&self) -> Option<&Effect> {
        None
    }

    /// Of a look at the top of the deck: whose, and how many cards.
    fn looks_at(&self) -> Option<(Player, u32)> {
        None
    }
}

impl Step {
    fn next(step: impl NextStep + 'static) -> Step {
        Step::Next(Arc::new(step))
    }
}

/// An effect in a file that isn't its own.
fn another(effect: &Effect) -> ! {
    unreachable!("{effect:?} was handed to another effect's file")
}

pub(super) fn does_nothing(
    s: &Session,
    player: Player,
    card: Id,
    before: &[Effect],
    effect: &Effect,
) -> bool {
    handler(effect).does_nothing(s, player, card, before, effect)
}

/// Whether the conditions a step's text sets for playing the card hold (Rare Candy: a Basic
/// that can evolve now, and a Stage 2 in hand for it).
pub(super) fn condition_met(s: &Session, player: Player, effect: &Effect) -> bool {
    handler(effect).condition_met(s, player, effect)
}

/// The costs `can_pay` can judge. `only_if` takes no other.
pub fn is_a_cost(cost: &Effect) -> bool {
    handler(cost).is_a_cost(cost)
}

pub(super) fn can_pay(s: &Session, player: Player, card: Id, cost: &Effect) -> bool {
    handler(cost).can_pay(s, player, card, cost)
}

pub(super) fn exec(s: &mut Session, step: Step) -> Result<Option<Pause>, EngineError> {
    let pause = match &step {
        Step::Effect { player, effect } => handler(effect).run(s, *player, effect)?,
        Step::Next(next) => next.exec(s)?,
        step => unreachable!("{step:?} isn't an effect step"),
    };
    match pause {
        Some(pause) => s.wait(step, pause),
        None => Ok(None),
    }
}

/// A paused effect step, given the player's choice or the chance's outcome.
pub(super) fn resume(s: &mut Session, step: Step, input: Input) -> Result<(), EngineError> {
    match &step {
        Step::Effect { player, effect } => handler(effect).resume(s, *player, effect, input),
        Step::Next(next) => next.resume(s, input),
        step => unreachable!("{step:?} doesn't wait for a choice"),
    }
}
