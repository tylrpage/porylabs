//! Card effects as engine steps (`docs/engine.md`, "Effect kinds", one-shot): what the
//! card files' DSL (`crate::cards::dsl`) builds, and how each step runs.
//!
//! Playing an Item or Supporter: `playCard`, the card moves to pending, its script's costs
//! and steps run (pausing at choices and chance), then it moves to the discard pile and the
//! action ends. A Supporter is one per turn, and not on the first player's turn 1.
//!
//! Using an activated Ability: `useAbility` names the Pokémon, and its script's steps run.

use crate::card_data::{Card, Cards, Kind, has_in_name};
use crate::cards::{self, Ability, CardEffect, PokemonEffect, Script};
use crate::game::action::{ActionKind, ChangeKind, Coin, ConditionKind, DeckPos, NewCard, Seen, Zone};
use crate::game::fold::with_known_cards;
use crate::game::queries::{
    abilities_used_this_turn, ability_named_used_this_turn, bench_limit, going_firsts_first_turn,
    has_seen_deck, prizes_remaining, stadium_played_this_turn, stadium_used_this_turn,
    supporter_played_this_turn, tool_limit, unseen,
};
use crate::game::record::{Contents, Viewer};
use crate::game::{Id, Player};

use super::setup::{at, cards as cards_step};
use super::turn::can_evolve_now;
use super::{
    Chance, ChanceKind, Choice, ChoiceKind, EngineError, Input, Outcome, Pause, Pick, Reason, Session, Step,
    UnknownDeck,
};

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
    /// The player looks through `from` (the deck, or the discard pile) for cards that pass
    /// `filter` and puts the ones they choose into `to` (from the deck: the hand, or the Bench
    /// up to its limit; from the discard pile: the hand, or the deck's pool).
    Search {
        from: Zone,
        filter: Filter,
        count: Count,
        to: Zone,
        /// Both players see the cards found.
        reveal: bool,
    },
    ShuffleDeck,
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
    Modes(Vec<Vec<Effect>>),
    /// "During this turn, …": a continuous effect in force for the player for the rest of the
    /// turn (`Source::ThisTurn`, `continuous::this_turn`: a step a played Trainer always runs).
    /// Nothing happens as it runs.
    ThisTurn(Box<super::ContinuousEffect>),
    /// "During your opponent's next turn, …" / "During your next turn, …" in an attack: a
    /// continuous effect held by this Pokémon or the Defending Pokémon for that turn
    /// (`Source::LeftByAttack`, `continuous::left_by_attacks`). As it runs it marks itself in
    /// force (a `duringNextTurn` change); on the Defending Pokémon, not when the effects of
    /// attacks done to it are prevented then (Mist Energy).
    Lasting(Box<super::continuous::Lasting>),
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

/// The cards that leave play in a `Leave` step.
#[derive(Clone, Debug, PartialEq)]
pub enum Leaving {
    /// `count` cards attached to the Pokémon `from` says that pass `filter`, of the player's
    /// choice (all of them for `Count::all`). An Energy card counts for as many Energy as it
    /// provides there ("discard 2 Energy").
    Attached {
        filter: Filter,
        count: Count,
        from: LeavingFrom,
    },
    /// The Pokémon `LeavingFrom` says, each with its whole stack and every card attached.
    Pokemon(LeavingFrom),
    /// The Stadium in play, whoever's it is.
    Stadium,
}

/// The Pokémon that leave play, or that cards leave.
#[derive(Clone, Debug, PartialEq)]
pub enum LeavingFrom {
    /// The Pokémon whose Ability or attack it is.
    ThisPokemon,
    /// Those of a side, or of both: every one (the cards are then counted over all of them), or
    /// some the player chooses first (then for each of them).
    Of(WhichPokemon),
}

/// The Pokémon a step does something to (`Damage`, `Leave`): those of `among` whose top card
/// passes `filter`, with damage counters on them if `with_counters`; all of them, or as many as
/// `choose` of the player's choice.
#[derive(Clone, Debug, PartialEq)]
pub struct WhichPokemon {
    pub among: Pokemons,
    pub filter: Filter,
    pub with_counters: bool,
    /// How many the player chooses, each once (all there are when fewer); none: every one.
    pub choose: Option<u32>,
}

impl WhichPokemon {
    /// The Pokémon (by bottom card, the Active first) it may be done to now.
    fn list(&self, s: &Session, player: Player) -> Vec<Id> {
        self.among
            .list(s, player)
            .into_iter()
            .filter(|&(_, counters)| !self.with_counters || counters > 0)
            .map(|(id, _)| id)
            .filter(|&id| {
                self.filter.is_any()
                    || super::turn::top_id(s, owner_in_play(s, id), id)
                        .is_some_and(|top| passes(s, top, &self.filter))
            })
            .collect()
    }
}

/// Where an `Attach` takes its cards from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttachFrom {
    Zone(Zone),
    /// Attached to one of the player's Pokémon: "move … from 1 of your Pokémon to another of your
    /// Pokémon". It adds no Energy to those in play, and isn't attaching to an effect that asks for
    /// that (TPCi Rules Team, 2022-02-24, https://compendium.pokegym.net/ruling/1653/).
    AnotherPokemon,
}

impl From<Zone> for AttachFrom {
    fn from(zone: Zone) -> AttachFrom {
        AttachFrom::Zone(zone)
    }
}

/// The Pokémon an `Attach` or a `Look` may give cards to: those of `among` whose top card
/// passes `filter`, and how the cards are shared among them.
#[derive(Clone, Debug, PartialEq)]
pub struct AttachTo {
    pub among: AttachAmong,
    pub filter: Filter,
    pub share: Share,
}

/// Which Pokémon an effect that attaches cards says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttachAmong {
    /// The Pokémon whose Ability or attack it is.
    ThisPokemon,
    /// Some of the player's own, of their choice.
    Of(Pokemons),
}

/// How the cards an `Attach` takes are shared.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Share {
    /// All on one Pokémon: "to 1 of your … Pokémon".
    AllOnOne,
    /// At most one card on each: "to each of your … Pokémon".
    OneEach,
    /// "in any way you like".
    AnyWay,
}

impl AttachTo {
    /// The Pokémon (by bottom card, the Active first) that may get one now. `source`: the Pokémon
    /// whose Ability or attack it is (any card of it).
    fn list(&self, s: &Session, player: Player, source: Id) -> Vec<Id> {
        let all = match self.among {
            AttachAmong::ThisPokemon => leaving_from(s, player, source, &LeavingFrom::ThisPokemon),
            AttachAmong::Of(among) => among.list(s, player).into_iter().map(|(id, _)| id).collect(),
        };
        all.into_iter()
            .filter(|&id| {
                self.filter.is_any()
                    || super::turn::top_id(s, owner_in_play(s, id), id)
                        .is_some_and(|top| passes(s, top, &self.filter))
            })
            .collect()
    }

    /// The kind of the choice among them.
    fn asks(&self) -> ChoiceKind {
        match self.among {
            AttachAmong::Of(Pokemons {
                only: Some(Zone::Bench),
                ..
            }) => ChoiceKind::Benched,
            _ => ChoiceKind::InPlay,
        }
    }

    /// The most cards `pokemon` of them can take.
    fn room(&self, pokemon: usize) -> u32 {
        match self.share {
            Share::OneEach => pokemon as u32,
            Share::AllOnOne | Share::AnyWay if pokemon > 0 => u32::MAX,
            Share::AllOnOne | Share::AnyWay => 0,
        }
    }
}

/// The Pokémon an effect that attaches the cards it took gives them to.
fn given_to(effect: &Effect) -> &AttachTo {
    match effect {
        Effect::Attach { to, .. }
        | Effect::Look {
            to: LookTo::Pokemon(to),
            ..
        } => to,
        effect => unreachable!("{effect:?} attaches nothing"),
    }
}

/// The Pokémon whose Ability or attack is being used (`Id::MAX` for none).
fn user(s: &Session) -> Id {
    match s.building.as_ref().map(|b| &b.action.kind) {
        Some(ActionKind::UseAbility { pokemon, .. } | ActionKind::Attack { pokemon, .. }) => *pokemon,
        _ => Id::MAX,
    }
}

/// The player whose Pokémon in play has this bottom card.
fn owner_in_play(s: &Session, bottom: Id) -> Player {
    (0..2)
        .find(|&p| super::turn::in_play(s, p).contains(&bottom))
        .expect("a Pokémon in play")
}

/// Some of the Pokémon in play: `whose` side's (`None`: both players'), in the Active Spot or on
/// the Bench (`only`), or both (`None`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pokemons {
    pub whose: Option<Whose>,
    pub only: Option<Zone>,
}

impl Pokemons {
    /// Each of these Pokémon (by bottom card) with its damage counters: the player's first, each
    /// side's Active first.
    fn list(self, s: &Session, player: Player) -> Vec<(Id, u32)> {
        let sides = match self.whose {
            Some(whose) => vec![whose.of(player)],
            None => vec![player, 1 - player],
        };
        let mut out = Vec::new();
        for owner in sides {
            let side = &s.state.players[owner as usize];
            let active = side.active.iter().filter(|_| self.only != Some(Zone::Bench));
            let bench = side.bench.iter().filter(|_| self.only != Some(Zone::Active));
            out.extend(active.chain(bench).map(|pk| (pk.stack[0], pk.counters)));
        }
        out
    }
}

/// A `MoveCounters`' sources (by bottom card) with the counters on each: those in `from` with
/// any counters and a Pokémon in `to` other than them. In an attack, not an opponent's Pokémon
/// protected from its effects: "if you try to move damage from something that blocks effects,
/// the damage stays there" (TPCi Rules Team, 2017-05-04,
/// https://compendium.pokegym.net/ruling/79/).
fn counter_sources(s: &Session, player: Player, from: Pokemons, to: Pokemons) -> Vec<(Id, u32)> {
    let targets = to.list(s, player);
    from.list(s, player)
        .into_iter()
        .filter(|&(id, counters)| {
            counters > 0 && targets.iter().any(|&(t, _)| t != id) && !protected_from_attack(s, player, id)
        })
        .collect()
}

/// Whether an attack is running and the Pokémon (by bottom card) is an opponent's protected from
/// its effects.
fn protected_from_attack(s: &Session, player: Player, pokemon: Id) -> bool {
    in_attack(s) && {
        let owner = owner_in_play(s, pokemon);
        owner != player && super::continuous::attack_effects_prevented(s, owner, pokemon)
    }
}

/// The Pokémon (by bottom card) that leave play or that cards leave. `source`: the Pokémon whose
/// Ability or attack it is (any card of it).
fn leaving_from(s: &Session, player: Player, source: Id, from: &LeavingFrom) -> Vec<Id> {
    match from {
        LeavingFrom::ThisPokemon => {
            let bottom = super::turn::bottom(s, player, source);
            let mut mine = super::turn::in_play(s, player);
            mine.retain(|&id| id == bottom);
            mine
        }
        LeavingFrom::Of(which) => which.list(s, player),
    }
}

/// The cards attached to the Pokémon (by bottom card) that pass `filter` there, each with how many
/// it counts for: an Energy card for the Energy it provides there.
fn leaving_cards(s: &Session, pokemon: Id, filter: &Filter) -> Vec<(Id, u32)> {
    let side = &s.state.players[owner_in_play(s, pokemon) as usize];
    let mut all = side.active.iter().chain(&side.bench);
    let Some(pk) = all.find(|pk| pk.stack[0] == pokemon) else {
        return Vec::new();
    };
    let holder = pk.stack.last().and_then(|&id| s.card(id));
    let passing = pk.attached.iter().copied().filter(|&id| match holder {
        Some(holder) if filter.reads_type() => s
            .card(id)
            .is_some_and(|card| filter.passes_attached(card, holder)),
        _ => passes(s, id, filter),
    });
    let counts_for = |id: Id| match (s.card(id), holder) {
        (Some(card), Some(holder)) => cards::energy_provided(card, holder).len().max(1) as u32,
        _ => 1,
    };
    // "All": how many each counts for isn't asked.
    passing.map(|id| (id, counts_for(id))).collect()
}

/// The answers for `count` of these cards when some count for more than 1: "until you've fulfilled
/// the Energy requirement", and never more cards than the number asked for (compendium 2127,
/// 2025-03-27, of the Retreat Cost, https://compendium.pokegym.net/ruling/2127/); as many as there
/// are when there are fewer (2031, 2024-09-12, https://compendium.pokegym.net/ruling/2031/).
fn leaving_sets(cards: &[(Id, u32)], count: u32) -> Vec<Vec<Pick>> {
    let total: u32 = cards.iter().map(|(_, n)| n).sum();
    let mut out: Vec<Vec<Pick>> = Vec::new();
    for mask in 1u64..(1 << cards.len()) {
        if mask.count_ones() > count {
            continue;
        }
        let set = || {
            (0..cards.len())
                .filter(|i| mask & (1 << i) != 0)
                .map(|i| cards[i])
        };
        if set().map(|(_, n)| n).sum::<u32>() >= count.min(total) {
            out.push(set().map(|(id, _)| Pick::Card(id)).collect());
        }
    }
    out.sort_by_key(Vec::len);
    out
}

/// Cards in play into the hand or the discard pile, or into the deck and a shuffle: each its
/// owner's.
fn leave_play(s: &mut Session, cards: Vec<Id>, to: Zone) -> Result<(), EngineError> {
    if cards.is_empty() {
        return Ok(());
    }
    if to != Zone::Deck {
        return s.change(ChangeKind::Move { cards, to: at(to) });
    }
    let owners: Vec<Player> = cards.iter().map(|id| s.state.cards[id].owner).collect();
    s.change(ChangeKind::ToDeck {
        cards,
        pos: DeckPos::Pool,
    })?;
    for player in (0..2).filter(|p| owners.contains(p)) {
        s.change(ChangeKind::Shuffle { player })?;
    }
    Ok(())
}

/// What an `AttackDamage` counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DamageCount {
    /// The heads of the attack's own coin flips.
    Heads(Flips),
    /// The Prize cards `whose` side has taken (6 less those remaining).
    PrizesTaken(Whose),
    /// The cards in `whose` side's hand.
    CardsInHand(Whose),
    /// The Energy of these types attached to these Pokémon, as each card provides it there
    /// (`energy_on`): a unit that is of two of the types counts once.
    EnergyOn { types: &'static [Type], among: Pokemons },
}

/// How much Energy of these types is attached to the Pokémon: an amount of damage and a goal count it
/// the same way (`cards::energy_counted`).
pub fn energy_on(types: &[impl AsRef<str>], pk: &crate::game::state::Pokemon, s: &Session) -> u32 {
    let Some(holder) = pk.stack.last().and_then(|&id| s.card(id)) else {
        return 0;
    };
    let attached = pk.attached.iter().filter_map(|&id| s.card(id));
    attached
        .map(|card| cards::energy_counted(types, card, holder))
        .sum()
}

/// Where `Effect::Counters` puts its damage counters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CountersOn {
    /// "on your opponent's Active Pokémon".
    OpponentsActive,
    /// "on your opponent's Benched Pokémon in any way you like": one pick of a Benched Pokémon
    /// per counter, in one choice (their order doesn't matter).
    OpponentsBenched,
    /// "on the Attacking Pokémon": the opponent's Pokémon that used the latest attack, wherever
    /// it is now (a `when_damaged_by_an_attack` trigger).
    AttackingPokemon,
    /// "on that Pokémon": the Pokémon put onto a Bench that fired the trigger resolving, either
    /// player's (a `whenever_put_onto_bench` trigger, `trigger::that_pokemon`).
    ThatPokemon,
}

/// The Pokémon (by bottom card) that used the latest attack, if it's still in play for `side`.
fn attacking_pokemon(s: &Session, side: Player) -> Option<Id> {
    let attacker = s
        .state
        .history
        .iter()
        .rev()
        .find_map(|step| match step.action.kind {
            ActionKind::Attack { player, pokemon, .. } if player == side => Some(pokemon),
            _ => None,
        })?;
    let theirs = &s.state.players[side as usize];
    theirs
        .active
        .iter()
        .chain(&theirs.bench)
        .any(|pk| pk.stack[0] == attacker)
        .then_some(attacker)
}

/// A count that needs no coin flip, read now (`None` for coin heads).
fn count_now(s: &Session, player: Player, count: DamageCount) -> Option<u32> {
    match count {
        DamageCount::Heads(_) => None,
        DamageCount::PrizesTaken(whose) => {
            Some(6u32.saturating_sub(prizes_remaining(&s.state, whose.of(player))))
        }
        DamageCount::CardsInHand(whose) => Some(s.state.players[whose.of(player) as usize].hand.len() as u32),
        DamageCount::EnergyOn { types, among } => {
            let on = |(id, _): (Id, u32)| {
                let side = &s.state.players[owner_in_play(s, id) as usize];
                let mut all = side.active.iter().chain(&side.bench);
                let pk = all.find(|pk| pk.stack[0] == id).expect("listed in play");
                energy_on(types, pk, s)
            };
            Some(among.list(s, player).into_iter().map(on).sum())
        }
    }
}

/// `per`, or `per` for each of `count` now (`None` for coin heads).
fn amount_now(s: &Session, player: Player, per: u32, count: Option<DamageCount>) -> Option<u32> {
    match count {
        None => Some(per),
        Some(count) => count_now(s, player, count).map(|n| per * n),
    }
}

/// Damage counters an effect of the player's puts on `pokemon` (its bottom card), owned by
/// `owner`, unless a prevention of effects stops them.
fn place_counters(
    s: &mut Session,
    player: Player,
    owner: Player,
    pokemon: Id,
    count: u32,
) -> Result<(), EngineError> {
    if count == 0
        || (in_attack(s) && owner != player && super::continuous::attack_effects_prevented(s, owner, pokemon))
    {
        return Ok(());
    }
    s.change(ChangeKind::Counters { pokemon, count })
}

/// How many coins an attack flips for its damage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flips {
    /// "Flip n coins."
    Coins(u32),
    /// "Flip a coin until you get tails."
    UntilTails,
}

/// What a `DrawFor` counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Each {
    /// "for each of your opponent's Benched Pokémon": that side's Benched Pokémon as it draws.
    Benched(Whose),
    /// "for each card you discarded in this way": the cards the player's earlier steps of this
    /// action discarded.
    Discarded,
}

/// Whose Pokémon a step acts on, from the side of the player whose card it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whose {
    Yours,
    Opponents,
}

impl Whose {
    fn of(self, player: Player) -> Player {
        match self {
            Whose::Yours => player,
            Whose::Opponents => 1 - player,
        }
    }
}

/// Something about the table a step's text depends on, checked as the step runs.
#[derive(Clone, Debug, PartialEq)]
pub enum Condition {
    /// `whose` side has exactly this many Prize cards remaining.
    PrizesRemaining { whose: Whose, n: u32 },
    /// Any of the player's Pokémon were Knocked Out during their opponent's last turn
    /// (`queries::knocked_out_last_turn`).
    KnockedOutLastTurn,
    /// An earlier step of this effect drew a card ("If you drew any cards in this way").
    DrewCards,
    /// The player has a Pokémon in play whose top card passes `filter` ("if you have Solrock in
    /// play", "if you have any Tera Pokémon in play"), or on the Bench only ("if you have Lunatone
    /// on your Bench").
    InPlay { filter: Filter, bench: bool },
    /// The player has more Prize cards remaining than their opponent.
    MorePrizes,
    /// `whose` side has `n` or fewer Prize cards remaining ("if your opponent has 3 or fewer
    /// Prize cards remaining").
    PrizesAtMost { whose: Whose, n: u32 },
    /// An earlier step of this effect put a card into a deck ("If they put any cards on the
    /// bottom of their deck in this way").
    PutAnyInDeck,
    /// The Pokémon using the Ability is the player's Active ("if this Pokémon is in the Active
    /// Spot").
    ThisPokemonActive,
    /// An earlier step of this effect switched the player's Active ("If you do", after a
    /// switch).
    Switched,
    /// An earlier step of this effect attached a card to the player's Active ("If you attached
    /// Energy to your Active Pokémon in this way").
    AttachedToActive,
    /// A Stadium with this name is in play, either player's ("If Festival Grounds is in
    /// play").
    StadiumInPlay(&'static str),
    /// The opponent's Active Pokémon's top card passes the filter ("If your opponent's Active
    /// Pokémon is a Pokémon ex").
    OpponentsActive(Filter),
    /// The Pokémon whose Ability or attack it is has an Energy attached that provides this
    /// type, as provided on that Pokémon now (`cards::energy_provided`): "if this Pokémon has
    /// any Darkness Energy attached".
    ThisPokemonHasEnergy(Type),
}

impl Condition {
    /// `source` is the card played or the Pokémon using its Ability (any card of it).
    pub(super) fn holds(&self, s: &Session, player: Player, source: Id) -> bool {
        match *self {
            Condition::ThisPokemonActive => s.state.players[player as usize]
                .active
                .as_ref()
                .is_some_and(|pk| pk.stack.contains(&source)),
            Condition::PrizesRemaining { whose, n } => prizes_remaining(&s.state, whose.of(player)) == n,
            Condition::KnockedOutLastTurn => crate::game::queries::knocked_out_last_turn(&s.state, player),
            Condition::PrizesAtMost { whose, n } => prizes_remaining(&s.state, whose.of(player)) <= n,
            Condition::DrewCards => s.building.as_ref().is_some_and(|b| {
                b.action.changes.iter().any(
                    |c| matches!(&c.kind, ChangeKind::Draw { player: p, cards } if *p == player && !cards.is_empty()),
                )
            }),
            Condition::Switched => s.building.as_ref().is_some_and(|b| {
                b.action
                    .changes
                    .iter()
                    .any(|c| matches!(c.kind, ChangeKind::Switch { player: p, .. } if p == player))
            }),
            Condition::AttachedToActive => {
                let active = s.state.players[player as usize].active.as_ref();
                let onto_it = |zone: Zone| matches!(zone, Zone::Attached { on } if active.is_some_and(|pk| pk.stack[0] == on));
                s.building.as_ref().is_some_and(|b| {
                    b.action
                        .changes
                        .iter()
                        .any(|c| matches!(&c.kind, ChangeKind::Move { to, .. } if onto_it(to.zone)))
                })
            }
            Condition::PutAnyInDeck => s.building.as_ref().is_some_and(|b| {
                b.action
                    .changes
                    .iter()
                    .any(|c| matches!(&c.kind, ChangeKind::ToDeck { cards, .. } if !cards.is_empty()))
            }),
            Condition::StadiumInPlay(name) => s
                .state
                .stadium
                .iter()
                .any(|&id| s.card(id).is_some_and(|c| c.name == name)),
            Condition::OpponentsActive(ref filter) => s.state.players[1 - player as usize]
                .active
                .as_ref()
                .and_then(|pk| s.card(*pk.stack.last()?))
                .is_some_and(|c| filter.passes(c)),
            Condition::ThisPokemonHasEnergy(t) => {
                let me = &s.state.players[player as usize];
                let Some(pk) = me.active.iter().chain(&me.bench).find(|pk| pk.stack.contains(&source)) else {
                    return false;
                };
                let Some(holder) = pk.stack.last().and_then(|&id| s.card(id)) else {
                    return false;
                };
                pk.attached.iter().any(|&id| {
                    s.card(id).is_some_and(|c| {
                        cards::energy_provided(c, holder)
                            .iter()
                            .any(|u| u.counts_for(t.name()))
                    })
                })
            }
            Condition::InPlay { ref filter, bench } => {
                let me = &s.state.players[player as usize];
                me.active
                    .iter()
                    .filter(|_| !bench)
                    .chain(&me.bench)
                    .any(|pk| pk.stack.last().and_then(|&id| s.card(id)).is_some_and(|c| filter.passes(c)))
            }
            Condition::MorePrizes => {
                prizes_remaining(&s.state, player) > prizes_remaining(&s.state, 1 - player)
            }
        }
    }

    /// Whether the condition reads only facts that can't change for the rest of the turn
    /// (`docs/game-format.md`, "State and query registry", the Fixed for the turn column).
    /// Nothing during a turn writes an earlier turn's history, so a query of only that is fixed.
    pub fn is_fixed_for_the_turn(&self) -> bool {
        match self {
            Condition::KnockedOutLastTurn => true,
            // Prizes are taken during a turn (a Knock Out by an Ability or an attack); the
            // others read the table, or what an earlier step of the effect did.
            Condition::PrizesRemaining { .. }
            | Condition::PrizesAtMost { .. }
            | Condition::MorePrizes
            | Condition::DrewCards
            | Condition::InPlay { .. }
            | Condition::StadiumInPlay(_)
            | Condition::OpponentsActive(_)
            | Condition::PutAnyInDeck
            | Condition::ThisPokemonActive
            | Condition::ThisPokemonHasEnergy(_)
            | Condition::Switched
            | Condition::AttachedToActive => false,
        }
    }

    /// Whether the condition, for `player`'s card, holds now, when it is fixed for the turn
    /// (`is_fixed_for_the_turn`); `None` when it may change during the turn.
    pub fn fixed_for_the_turn(&self, state: &crate::game::State, player: Player) -> Option<bool> {
        match self {
            Condition::KnockedOutLastTurn => Some(crate::game::queries::knocked_out_last_turn(state, player)),
            _ => {
                debug_assert!(!self.is_fixed_for_the_turn(), "{self:?}");
                None
            }
        }
    }

    /// Whether what both players can see shows the condition can't hold when its step runs.
    fn cannot_hold(&self, s: &Session, player: Player) -> bool {
        match self {
            Condition::PrizesRemaining { .. } | Condition::PrizesAtMost { .. } | Condition::MorePrizes => {
                false
            }
            // The history is public and no step changes it.
            Condition::KnockedOutLastTurn => !crate::game::queries::knocked_out_last_turn(&s.state, player),
            Condition::DrewCards => s.state.players[player as usize].deck.size() == 0,
            // The table is public, but a step before this one may change it.
            Condition::InPlay { .. }
            | Condition::StadiumInPlay(_)
            | Condition::OpponentsActive(_)
            | Condition::PutAnyInDeck
            | Condition::ThisPokemonActive
            | Condition::ThisPokemonHasEnergy(_)
            | Condition::Switched
            | Condition::AttachedToActive => false,
        }
    }
}

/// What a card must be: every property holds, or the `or` filter passes ("a Pokémon or a
/// Basic Energy card").
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Filter {
    pub all: Vec<Property>,
    pub or: Option<Box<Filter>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Property {
    Pokemon,
    /// A Pokémon card's stage (with `Pokemon`: a Basic Pokémon, a Stage 1 Pokémon, …).
    Stage(Stage),
    /// An Evolution Pokémon card: Stage 1 or Stage 2.
    Evolution,
    /// An Energy card, Basic or Special.
    Energy,
    /// Printed HP at most this.
    HpAtMost(u32),
    /// No Rule Box (Pokémon ex, Mega Evolution Pokémon ex).
    NoRuleBox,
    /// No Ability printed on it.
    NoAbilities,
    /// A Trainer card of any kind: an Item, a Pokémon Tool, a Supporter or a Stadium.
    Trainer,
    /// A Supporter card.
    Supporter,
    /// An Item card.
    Item,
    /// A Pokémon Tool card.
    Tool,
    /// A Stadium card.
    Stadium,
    /// A Basic Energy card.
    BasicEnergy,
    /// A Special Energy card.
    SpecialEnergy,
    /// Of this type: a Pokémon of it, or an Energy that provides it ("Basic Fighting
    /// Energy", "Basic Fighting Pokémon").
    OfType(Type),
    /// A Tera Pokémon.
    Tera,
    /// An Ancient Pokémon.
    Ancient,
    /// A Future Pokémon.
    Future,
    /// A Pokémon ex (Mega Evolution Pokémon ex too).
    Ex,
    /// These words in its name, whole words anywhere in it: "has "Team Rocket" in its name", and
    /// a trainer's Pokémon ("Lillie's Pokémon", with `Pokemon`).
    InName(&'static str),
    /// A card with this name.
    Named(&'static str),
    /// Not a card with this name ("except any Pecharunt ex").
    NotNamed(&'static str),
    /// Not of this type ("non-Darkness"): not a Pokémon of it, nor an Energy that provides it.
    NotOfType(Type),
}

/// A Pokémon card's stage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Basic,
    Stage1,
    Stage2,
}

impl Stage {
    /// As `cards.json` names it.
    pub fn name(self) -> &'static str {
        match self {
            Stage::Basic => "Basic",
            Stage::Stage1 => "Stage 1",
            Stage::Stage2 => "Stage 2",
        }
    }
}

/// A Pokémon or Energy type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Type {
    Grass,
    Fire,
    Water,
    Lightning,
    Psychic,
    Fighting,
    Darkness,
    Metal,
    Dragon,
    Colorless,
}

impl AsRef<str> for Type {
    fn as_ref(&self) -> &str {
        self.name()
    }
}

impl Type {
    /// As `cards.json` names it.
    pub fn name(self) -> &'static str {
        match self {
            Type::Grass => "Grass",
            Type::Fire => "Fire",
            Type::Water => "Water",
            Type::Lightning => "Lightning",
            Type::Psychic => "Psychic",
            Type::Fighting => "Fighting",
            Type::Darkness => "Darkness",
            Type::Metal => "Metal",
            Type::Dragon => "Dragon",
            Type::Colorless => "Colorless",
        }
    }
}

/// How many cards a step takes: between `min` and `max` (fewer when there aren't that many).
/// `up_to` marks a printed "up to": `min` is then 1, what a Trainer or an Ability takes, and
/// `least` gives the minimum where it is used. The raw minimum is private: always read it
/// through `least()`, which knows an attack's "up to" may take 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Count {
    min: u32,
    pub max: u32,
    pub up_to: bool,
}

impl Count {
    pub fn new(min: u32, max: u32, up_to: bool) -> Count {
        Count { min, max, up_to }
    }

    /// The least the player takes when they can. "Up to" in an attack may take 0; in a Trainer
    /// or an Ability it takes at least 1 (TPCi Rules Team 2026-02-19,
    /// https://compendium.pokegym.net/ruling/2301/; owner 2026-12-07). A deck search with it
    /// may still find none (the deck is hidden): that is the search's own rule, not this.
    pub fn least(self, in_attack: bool) -> u32 {
        if self.up_to && in_attack { 0 } else { self.min }
    }

    /// Every card that passes (`discard_your_hand`): at least and at most all of them.
    pub fn all() -> Count {
        Count::new(u32::MAX, u32::MAX, false)
    }

    /// Takes every card that passes, however many.
    pub fn is_all(self) -> bool {
        self.min == u32::MAX
    }
}

impl Filter {
    /// Every card passes ("discard 2 other cards").
    pub fn any() -> Filter {
        Filter {
            all: Vec::new(),
            or: None,
        }
    }

    pub fn is_any(&self) -> bool {
        self.all.is_empty() && self.or.is_none()
    }

    pub fn passes(&self, card: &Card) -> bool {
        self.passes_as(card, &|t| of_type(card, t))
    }

    /// Whether the card passes while attached to a Pokémon whose top card is `holder`: an Energy is
    /// of every type it provides there (compendium 1776, 2022-10-13,
    /// https://compendium.pokegym.net/ruling/1776/).
    pub fn passes_attached(&self, card: &Card, holder: &Card) -> bool {
        let provided = cards::energy_provided(card, holder);
        self.passes_as(card, &|t| provided.iter().any(|u| u.counts_for(t.name())))
    }

    /// Whether whether it passes may depend on the card's type.
    pub fn reads_type(&self) -> bool {
        self.asks_type() || self.or.as_ref().is_some_and(|f| f.reads_type())
    }

    /// Whether what stands before the "or" asks a type.
    pub fn asks_type(&self) -> bool {
        let asks = |p: &Property| matches!(p, Property::OfType(_) | Property::NotOfType(_));
        self.all.iter().any(asks)
    }

    fn passes_as(&self, card: &Card, is_of: &dyn Fn(Type) -> bool) -> bool {
        self.all.iter().all(|p| match p {
            Property::Pokemon => card.kind == Kind::Pokemon,
            Property::Stage(stage) => card.stage.as_deref() == Some(stage.name()),
            Property::Evolution => {
                matches!(card.stage.as_deref(), Some(s) if s == Stage::Stage1.name() || s == Stage::Stage2.name())
            }
            Property::Energy => card.kind == Kind::Energy,
            Property::HpAtMost(hp) => card.hp.is_some_and(|h| h <= *hp),
            Property::NoRuleBox => card.rule_box().is_none(),
            Property::NoAbilities => card.abilities.is_empty(),
            Property::Trainer => card.kind == Kind::Trainer,
            Property::Supporter => card.is_supporter(),
            Property::Item => card.kind == Kind::Trainer && card.trainer.as_deref() == Some("Item"),
            Property::Tool => card.is_tool(),
            Property::Stadium => card.is_stadium(),
            Property::BasicEnergy => card.kind == Kind::Energy && card.basic,
            Property::SpecialEnergy => card.kind == Kind::Energy && !card.basic,
            Property::OfType(t) => is_of(*t),
            Property::Tera => card.kind == Kind::Pokemon && card.tags.iter().any(|t| t == "Tera"),
            Property::Ancient => {
                card.kind == Kind::Pokemon && card.tags.iter().any(|t| t == "Ancient")
            }
            Property::Future => card.kind == Kind::Pokemon && card.tags.iter().any(|t| t == "Future"),
            Property::Ex => card.kind == Kind::Pokemon && card.tags.iter().any(|t| t == "ex"),
            Property::InName(words) => has_in_name(&card.name, words),
            Property::Named(name) => card.name == *name,
            Property::NotNamed(name) => card.name != *name,
            Property::NotOfType(t) => !is_of(*t),
        }) || self.or.as_ref().is_some_and(|f| f.passes_as(card, is_of))
    }
}

/// A Pokémon of the type, or an Energy that provides it.
fn of_type(card: &Card, t: Type) -> bool {
    match card.kind {
        Kind::Pokemon => card.types.iter().any(|name| name == t.name()),
        Kind::Energy => card.provides.as_deref() == Some(t.name()),
        _ => false,
    }
}

/// Whether the two cards have a type in common, as `of_type` reads it.
fn share_a_type(a: &Card, b: &Card) -> bool {
    let types = |card: &Card| match card.kind {
        Kind::Pokemon => card.types.clone(),
        Kind::Energy => card.provides.iter().cloned().collect(),
        Kind::Trainer => Vec::new(),
    };
    types(a).iter().any(|t| types(b).contains(t))
}

/// The effect of a card from the hand, if it has a card file.
fn effect(s: &Session, card: Id) -> Option<&'static CardEffect> {
    let data = s.card(card)?;
    Some(&cards::of(&data.id)?.effect)
}

/// An Item's or Supporter's script: its card file's, or none (blank) for one without a card
/// file (`docs/engine.md`, "Unsupported cards").
fn script(s: &Session, card: Id) -> &'static Script {
    static BLANK: Script = Script {
        conditions: Vec::new(),
        costs: Vec::new(),
        steps: Vec::new(),
        rules: crate::cards::dsl::AttackRules {
            unless: None,
            no_weakness_or_resistance: false,
            no_effects_on_defending: false,
        },
        first_turn_going_first: false,
    };
    effect(s, card).and_then(CardEffect::script).unwrap_or(&BLANK)
}

/// Whether the player can play this Trainer now. Reads only what the player can see.
pub(super) fn check_play(s: &Session, player: Player, card: Id) -> Result<(), Reason> {
    let me = &s.state.players[player as usize];
    if !me.hand.contains(&card) {
        return Err(Reason::NotInHand);
    }
    let Some(data) = s.card(card).filter(|c| c.kind == Kind::Trainer) else {
        return Err(Reason::NotATrainer);
    };
    if data.ace_spec
        && let Some(reason) = super::continuous::ace_spec_restricted(s, player)
    {
        return Err(reason);
    }
    if data.trainer.as_deref() == Some("Item") && super::lockout::lockouts(s, player).items {
        return Err(Reason::ItemsLockedOut);
    }
    if data.is_stadium() {
        return check_stadium(s, player, data);
    }
    if data.is_tool() {
        if tool_targets(s, player).is_empty() {
            return Err(Reason::NoRoomForTool);
        }
        return Ok(());
    }
    if data.is_supporter() {
        if going_firsts_first_turn(&s.state) && !script(s, card).first_turn_going_first {
            return Err(Reason::FirstTurnGoingFirst);
        }
        if supporter_played_this_turn(&s.state, s.cards, player) {
            return Err(Reason::SupporterAlreadyPlayed);
        }
    }
    check_script(s, player, card, script(s, card))
}

/// A Stadium (none has an effect yet): one per turn, and not while a Stadium with the same
/// name is in play.
fn check_stadium(s: &Session, player: Player, card: &Card) -> Result<(), Reason> {
    if stadium_played_this_turn(&s.state, s.cards, player) {
        return Err(Reason::StadiumAlreadyPlayed);
    }
    if s.state
        .stadium
        .iter()
        .any(|&id| s.card(id).is_some_and(|c| c.name == card.name))
    {
        return Err(Reason::SameStadiumInPlay);
    }
    Ok(())
}

/// The player's Pokémon in play (by bottom card) with room for another Tool (none has an
/// effect yet), the Active first.
fn tool_targets(s: &Session, player: Player) -> Vec<Id> {
    let me = &s.state.players[player as usize];
    me.active
        .iter()
        .chain(&me.bench)
        .filter(|pk| {
            let tools = pk
                .attached
                .iter()
                .filter(|&&id| s.card(id).is_some_and(Card::is_tool))
                .count();
            tools < tool_limit(&s.state, pk.stack[0])
        })
        .map(|pk| pk.stack[0])
        .collect()
}

/// The Ability of the player's Pokémon that `pokemon` is part of (its top card's), if it has
/// a card file and no restriction removed it (the Has Ability query).
pub(super) fn ability(s: &Session, player: Player, pokemon: Id) -> Result<&'static Ability, Reason> {
    let me = &s.state.players[player as usize];
    let pk = me
        .active
        .iter()
        .chain(&me.bench)
        .find(|pk| pk.stack.contains(&pokemon))
        .ok_or(Reason::NotInPlay)?;
    let top = pk
        .stack
        .last()
        .and_then(|&id| s.card(id))
        .ok_or(Reason::NoAbility)?;
    if top.abilities.is_empty() {
        return Err(Reason::NoAbility);
    }
    if let Some(reason) = super::continuous::ability_removed(s, pk.stack[0]) {
        return Err(reason);
    }
    match cards::of(&top.id).map(|def| &def.effect) {
        Some(CardEffect::Pokemon(PokemonEffect {
            ability: Some(ability),
            ..
        })) => Ok(ability),
        _ => Err(Reason::AbilityUnsupported),
    }
}

/// Whether anything on the table still reads that the player's Pokémon `pokemon` is part of
/// used its Ability this turn: its once-a-turn limit, unless a limit on the player ("You
/// can't use more than 1 Lunar Cycle Ability each turn") covers the Ability itself, which
/// already stops every use the mark would. `None` when the Ability has no card file.
pub(super) fn use_mark_read(s: &Session, player: Player, pokemon: Id) -> Option<bool> {
    let ability = ability(s, player, pokemon).ok()?;
    let me = &s.state.players[player as usize];
    let name = me
        .active
        .iter()
        .chain(&me.bench)
        .find(|pk| pk.stack.contains(&pokemon))
        .and_then(|pk| pk.stack.last())
        .and_then(|&top| s.card(top))
        .and_then(|c| c.abilities.first())
        .map(|a| a.name.as_str())
        .unwrap_or_default();
    let covered = ability
        .one_per_turn_named
        .is_some_and(|part| has_in_name(name, part));
    Some(ability.once_per_turn && !covered)
}

/// Whether the player can use the Ability of their Pokémon that `pokemon` is part of now.
/// Reads only what the player can see.
pub(super) fn check_ability(s: &Session, player: Player, pokemon: Id) -> Result<(), Reason> {
    let ability = ability(s, player, pokemon)?;
    if ability.trigger.is_some() {
        return Err(Reason::TriggeredAbility);
    }
    check_use(s, player, pokemon, ability)
}

/// Whether the player's Pokémon that `pokemon` is part of can use its Ability now, whether
/// by a command or as it fires: its limits, then its script's conditions.
pub(super) fn check_use(s: &Session, player: Player, pokemon: Id, ability: &Ability) -> Result<(), Reason> {
    let bottom = super::turn::bottom(s, player, pokemon);
    if ability.once_per_turn && abilities_used_this_turn(&s.state).contains(&bottom) {
        return Err(Reason::AbilityAlreadyUsed);
    }
    if let Some(part) = ability.one_per_turn_named
        && ability_named_used_this_turn(&s.state, s.cards, player, part)
    {
        return Err(Reason::NamedAbilityUsed);
    }
    check_script(s, player, bottom, &ability.script)
}

/// A script's costs and conditions, and whether it would do anything. `source` is the
/// played card (pending, so not one of the hand's "other" cards) or the Pokémon using it.
fn check_script(s: &Session, player: Player, source: Id, script: &Script) -> Result<(), Reason> {
    if !script.conditions.iter().all(|c| c.holds(s, player, source)) {
        return Err(Reason::ConditionNotMet);
    }
    for cost in &script.costs {
        if !can_pay(s, player, source, cost) {
            return Err(Reason::ConditionNotMet);
        }
    }
    if !script.steps.iter().all(|e| condition_met(s, player, e)) {
        return Err(Reason::ConditionNotMet);
    }
    if script_does_nothing(s, player, source, script) {
        return Err(Reason::WouldHaveNoEffect);
    }
    Ok(())
}

/// Whether what both players can see shows every step of a script would do nothing.
pub(super) fn script_does_nothing(s: &Session, player: Player, source: Id, script: &Script) -> bool {
    let nothing = |(i, e): (usize, &Effect)| does_nothing(s, player, source, &script.steps[..i], e);
    !script.steps.is_empty() && script.steps.iter().enumerate().all(nothing)
}

/// Whether the conditions a step's text sets for playing the card hold (Rare Candy: a Basic
/// that can evolve now, and a Stage 2 in hand for it).
fn condition_met(s: &Session, player: Player, effect: &Effect) -> bool {
    match effect {
        Effect::EvolveSkippingStage1 => !stage_2_targets(s, player).is_empty(),
        Effect::Modes(modes) => modes
            .iter()
            .any(|mode| mode.iter().all(|e| condition_met(s, player, e))),
        _ => true,
    }
}

/// Rare Candy's targets: each of the player's Basic Pokémon in play (by its bottom card) that
/// can evolve now, with the Stage 2 cards in the hand that evolve from it, one per print.
fn stage_2_targets(s: &Session, player: Player) -> Vec<(Id, Vec<Id>)> {
    let me = &s.state.players[player as usize];
    me.active
        .iter()
        .chain(&me.bench)
        .filter_map(|pk| {
            let basic = s.card(*pk.stack.last()?)?;
            if basic.stage.as_deref() != Some("Basic") || can_evolve_now(s, pk.stack[0]).is_err() {
                return None;
            }
            let mut stage_2s: Vec<Id> = Vec::new();
            for &id in &me.hand {
                let print = s.state.print_of(id);
                let new_print = stage_2s.iter().all(|&other| s.state.print_of(other) != print);
                if new_print && s.card(id).is_some_and(|c| skips_stage_1(s.cards, c, &basic.name)) {
                    stage_2s.push(id);
                }
            }
            (!stage_2s.is_empty()).then_some((pk.stack[0], stage_2s))
        })
        .collect()
}

/// The player's Pokémon in play (by bottom card) that `card` evolves from, by the name on it:
/// all an `EvolveFromDeck` asks of them.
fn evolves_from_yours(s: &Session, player: Player, card: &Card) -> Vec<Id> {
    let me = &s.state.players[player as usize];
    me.active
        .iter()
        .chain(&me.bench)
        .filter(|pk| {
            let top = pk.stack.last().and_then(|&id| s.card(id));
            top.is_some_and(|top| card.evolves_from.as_ref() == Some(&top.name))
        })
        .map(|pk| pk.stack[0])
        .collect()
}

/// Whether `card` is a Stage 2 that evolves from a Stage 1 that evolves from `basic` (by
/// name).
pub fn skips_stage_1(cards: &Cards, card: &Card, basic: &str) -> bool {
    card.stage.as_deref() == Some("Stage 2")
        && card.evolves_from.as_deref().is_some_and(|stage_1| {
            cards
                .named(stage_1)
                .iter()
                .any(|c| c.stage.as_deref() == Some("Stage 1") && c.evolves_from.as_deref() == Some(basic))
        })
}

/// Whether what both players can see shows the step would do nothing (owner ruling,
/// `docs/engine.md`, "Playing a card whose effect would do nothing"). Never reads the deck's
/// contents or the prizes: a search of a deck that still has cards might find something.
/// `before` are the script's steps ahead of this one.
fn does_nothing(s: &Session, player: Player, card: Id, before: &[Effect], effect: &Effect) -> bool {
    let me = &s.state.players[player as usize];
    let opponent = &s.state.players[Whose::Opponents.of(player) as usize];
    match effect {
        Effect::Discard { count, filter, .. } => {
            let passing = discardable(s, player, card, filter);
            passing == 0 || (!count.is_all() && passing < count.least(in_attack(s)))
        }
        Effect::Search {
            from: Zone::Discard,
            filter,
            to,
            ..
        } => discard_found(s, player, filter).is_empty() || room(s, player, *to) == 0,
        Effect::Search { to, .. }
        | Effect::Look {
            to: LookTo::Zone(to), ..
        } => me.deck.size() == 0 || room(s, player, *to) == 0,
        Effect::Look {
            to: LookTo::Pokemon(to),
            ..
        } => me.deck.size() == 0 || to.list(s, player, card).is_empty(),
        // "Then, shuffle your deck" only follows a search: on its own it isn't an effect.
        Effect::ShuffleDeck => true,
        Effect::SwitchActive {
            whose,
            filter,
            active,
        } => {
            let side = &s.state.players[whose.of(player) as usize];
            let active_passes = side
                .active
                .as_ref()
                .and_then(|pk| pk.stack.last())
                .and_then(|&id| s.card(id))
                .is_some_and(|c| active.passes(c));
            !active_passes || switchable(s, whose.of(player), filter).is_empty()
        }
        // Lillie's Determination: nothing to shuffle in and nothing to draw (owner, 2026-11-28).
        // Judge: nor in the opponent's hand or deck.
        Effect::ShuffleHandIntoDeck { each_player } => {
            me.hand.iter().all(|&id| id == card)
                && (!each_player
                    || s.state.players[Whose::Opponents.of(player) as usize]
                        .hand
                        .is_empty())
        }
        Effect::Draw { each_player, .. } => {
            me.deck.size() == 0
                && (!each_player || s.state.players[Whose::Opponents.of(player) as usize].deck.size() == 0)
        }
        // With no card there is that evolves from one of their Pokémon, it can't be played
        // (TPCi Rules Team, 2018-07-26, of Wally).
        Effect::EvolveFromDeck { filter } => {
            let evolves = |c: &Card| filter.passes(c) && !evolves_from_yours(s, player, c).is_empty();
            me.deck.size() == 0 || !s.cards.iter().any(evolves)
        }
        // Its condition already asks for a Basic to evolve and a Stage 2 to do it with.
        Effect::EvolveSkippingStage1 => false,
        Effect::When { condition, then } => {
            // "If they put any cards … in this way", "If you do": not when every earlier step
            // does nothing.
            let none_put = matches!(
                condition,
                Condition::PutAnyInDeck | Condition::Switched | Condition::AttachedToActive
            ) && before
                .iter()
                .enumerate()
                .all(|(i, e)| does_nothing(s, player, card, &before[..i], e));
            condition.cannot_hold(s, player) || none_put || does_nothing(s, player, card, before, then)
        }
        Effect::Leave { what, .. } => match what {
            Leaving::Stadium => s.state.stadium.is_empty(),
            Leaving::Pokemon(from) => leaving_from(s, player, card, from).is_empty(),
            Leaving::Attached {
                filter,
                count: _,
                from,
            } => leaving_from(s, player, card, from)
                .iter()
                .all(|&id| leaving_cards(s, id, filter).is_empty()),
        },
        Effect::SpecialCondition { whose, .. } => s.state.players[whose.of(player) as usize].active.is_none(),
        Effect::FlipCoin { .. } => false,
        Effect::DrawUntil { hand_size } => {
            let others = me.hand.iter().filter(|&&id| id != card).count() as u32;
            me.deck.size() == 0 || others >= *hand_size
        }
        Effect::DrawFor { each, .. } => {
            me.deck.size() == 0
                || match each {
                    Each::Benched(whose) => s.state.players[whose.of(player) as usize].bench.is_empty(),
                    // Nothing to count unless an earlier step can discard.
                    Each::Discarded => before
                        .iter()
                        .enumerate()
                        .filter(|(_, e)| matches!(e, Effect::Discard { .. }))
                        .all(|(i, e)| does_nothing(s, player, card, &before[..i], e)),
                }
        }
        // A search: what it might find is hidden.
        Effect::Attach {
            from: AttachFrom::Zone(Zone::Deck),
            to,
            to_hand,
            ..
        } => me.deck.size() == 0 || (*to_hand == 0 && to.list(s, player, card).is_empty()),
        Effect::Attach { from, filter, to, .. } => {
            let onto = to.list(s, player, card);
            attachable(s, player, *from, filter, &onto).is_some_and(|cards| cards.is_empty())
                || onto.is_empty()
        }
        Effect::Devolve { filter } => devolve_targets(s, player, filter).is_empty(),
        Effect::HandToDeckBottom { whose } => s.state.players[whose.of(player) as usize].hand.is_empty(),
        Effect::OpponentDraws { .. } => opponent.deck.size() == 0,
        Effect::Modes(modes) => modes.iter().all(|mode| mode_does_nothing(s, player, card, mode)),
        Effect::ThisTurn(_)
        | Effect::Lasting(_)
        | Effect::Lockout(_)
        | Effect::SelfDamage { .. }
        | Effect::AttackDamage { .. }
        | Effect::Unclassified => false,
        Effect::MoveCounters { from, to, .. } => counter_sources(s, player, *from, *to).is_empty(),
        Effect::Damage { to, .. } => to.list(s, player).is_empty(),
        Effect::Counters { on, .. } => {
            let theirs = &opponent;
            match on {
                CountersOn::OpponentsActive => theirs.active.is_none(),
                CountersOn::OpponentsBenched => theirs.bench.is_empty(),
                CountersOn::AttackingPokemon => attacking_pokemon(s, 1 - player).is_none(),
                CountersOn::ThatPokemon => super::trigger::that_pokemon(s, card).is_none(),
            }
        }
    }
}

/// Whether the card passes `filter`. A filter every card passes ("2 other cards") looks at no
/// print, so it reads nothing (`Session::reads`); the card must still be known, but on a
/// table built from a log (`Session::on_table`) an unknown card could be any card.
fn passes(s: &Session, id: Id, filter: &Filter) -> bool {
    if s.hidden_may_be_any() && s.state.print_of(id).is_none() {
        return true;
    }
    if filter.is_any() {
        return s.state.print_of(id).is_some();
    }
    s.card(id).is_some_and(|c| filter.passes(c))
}

/// The side's Benched Pokémon (by bottom card) whose top card passes `filter`.
fn switchable(s: &Session, side: Player, filter: &Filter) -> Vec<Id> {
    s.state.players[side as usize]
        .bench
        .iter()
        .filter(|pk| pk.stack.last().is_some_and(|&id| passes(s, id, filter)))
        .map(|pk| pk.stack[0])
        .collect()
}

/// Whether every step of a mode would do nothing (its earlier steps are its `before`).
fn mode_does_nothing(s: &Session, player: Player, card: Id, mode: &[Effect]) -> bool {
    mode.iter()
        .enumerate()
        .all(|(i, e)| does_nothing(s, player, card, &mode[..i], e))
}

/// The modes of a "Choose 1" the player is offered, by index: those whose conditions hold and
/// that wouldn't do nothing.
fn offered_modes(s: &Session, player: Player, modes: &[Vec<Effect>]) -> Vec<usize> {
    let card = building_source(s);
    (0..modes.len())
        .filter(|&i| {
            modes[i].iter().all(|e| condition_met(s, player, e))
                && !mode_does_nothing(s, player, card, &modes[i])
        })
        .collect()
}

/// The card played or the Pokémon using its Ability in the action being built: not one of the
/// hand's other cards (`Id::MAX` for none).
fn building_source(s: &Session) -> Id {
    match s.building.as_ref().map(|b| &b.action.kind) {
        Some(ActionKind::PlayCard { card, .. }) | Some(ActionKind::AttachEnergy { card, .. }) => *card,
        Some(ActionKind::UseAbility { pokemon, .. }) => *pokemon,
        Some(ActionKind::UseStadium { card, .. }) => *card,
        _ => Id::MAX,
    }
}

/// The card whose text runs in the action being built: of a Pokémon its top card, a triggered
/// text's its own (`Id::MAX` for none).
#[cfg(test)]
pub(super) fn running_card(s: &Session) -> Id {
    match s.building.as_ref().map(|b| &b.action.kind) {
        Some(ActionKind::Trigger { card, .. }) => *card,
        Some(ActionKind::UseAbility { pokemon, .. }) => {
            let players = s.state.players.iter();
            let mut all = players.flat_map(|p| p.active.iter().chain(&p.bench));
            let top = all
                .find(|pk| pk.stack[0] == *pokemon)
                .and_then(|pk| pk.stack.last());
            top.copied().unwrap_or(*pokemon)
        }
        _ => building_source(s),
    }
}

/// The place of a "During this turn" effect that runs now among those of the script of the
/// card being played (`Script::during_this_turn`). None outside a `playCard`.
fn this_turn_place(s: &Session, effect: &super::ContinuousEffect) -> Option<usize> {
    let Some(ActionKind::PlayCard { card, .. }) = s.building.as_ref().map(|b| &b.action.kind) else {
        return None;
    };
    let script = s.card(*card).and_then(|c| cards::of(&c.id)?.effect.script())?;
    script.during_this_turn().iter().position(|e| **e == *effect)
}

/// The place of a lasting effect that runs now among those of the script of the attack being
/// used (`Script::lasting`), from the attacking Pokémon's card file. None outside an attack.
fn lasting_place(s: &Session, lasting: &super::continuous::Lasting) -> Option<usize> {
    let Some(&ActionKind::Attack {
        player,
        pokemon,
        attack,
        from,
    }) = s.building.as_ref().map(|b| &b.action.kind)
    else {
        return None;
    };
    let source = match from {
        Some(tool) => tool,
        None => {
            let active = s.state.players[player as usize].active.as_ref()?;
            *active.stack.last().filter(|_| active.stack[0] == pokemon)?
        }
    };
    let script = cards::attack_script(s.card(source)?, attack as usize)?;
    script.lasting().iter().position(|l| **l == *lasting)
}

/// A mode's steps, next in the queue.
fn queue_mode(s: &mut Session, player: Player, mode: &[Effect]) {
    for effect in mode.iter().rev() {
        s.queue.push_front(Step::Effect {
            player,
            effect: effect.clone(),
        });
    }
}

/// Whether the step runs inside an attack (its text), not a Trainer, an Ability or a trigger.
fn in_attack(s: &Session) -> bool {
    matches!(
        s.building.as_ref().map(|b| &b.action.kind),
        Some(ActionKind::Attack { .. })
    )
}

/// How many of the player's other cards in hand pass `filter` (`card` is the one played).
fn discardable(s: &Session, player: Player, card: Id, filter: &Filter) -> u32 {
    s.state.players[player as usize]
        .hand
        .iter()
        .filter(|&&id| id != card && passes(s, id, filter))
        .count() as u32
}

/// The costs `can_pay` can judge. `only_if` takes no other.
pub fn is_a_cost(cost: &Effect) -> bool {
    matches!(
        cost,
        Effect::Discard { from: Zone::Hand, .. }
            | Effect::Leave {
                what: Leaving::Attached {
                    from: LeavingFrom::ThisPokemon,
                    ..
                },
                ..
            }
    )
}

fn can_pay(s: &Session, player: Player, card: Id, cost: &Effect) -> bool {
    match cost {
        Effect::Discard {
            from: Zone::Hand,
            count,
            filter,
        } => discardable(s, player, card, filter) >= count.least(in_attack(s)),
        Effect::Leave {
            what:
                Leaving::Attached {
                    filter,
                    count,
                    from: from @ LeavingFrom::ThisPokemon,
                },
            ..
        } => {
            let on = leaving_from(s, player, card, from);
            let there = on.iter().flat_map(|&id| leaving_cards(s, id, filter));
            there.map(|(_, n)| n).sum::<u32>() >= count.least(in_attack(s))
        }
        _ => false,
    }
}

/// The cards that pass `filter` an `Attach` may take: those of the discard pile, in pile order, or
/// those attached to the player's Pokémon (the Active's first) that another of `onto` may get. None:
/// not from there.
fn attachable(
    s: &Session,
    player: Player,
    from: AttachFrom,
    filter: &Filter,
    onto: &[Id],
) -> Option<Vec<Id>> {
    match from {
        AttachFrom::Zone(Zone::Discard) => Some(discard_found(s, player, filter)),
        AttachFrom::Zone(_) => None,
        AttachFrom::AnotherPokemon => {
            let me = &s.state.players[player as usize];
            let holders = me.active.iter().chain(&me.bench);
            Some(
                holders
                    .filter(|pk| onto.iter().any(|&id| id != pk.stack[0]))
                    .flat_map(|pk| pk.attached.iter().copied())
                    .filter(|&id| passes(s, id, filter))
                    .collect(),
            )
        }
    }
}

/// Whether `card` is attached to the player's Pokémon whose bottom card is `pokemon`.
fn is_on(s: &Session, player: Player, card: Id, pokemon: Id) -> bool {
    let me = &s.state.players[player as usize];
    let mut mine = me.active.iter().chain(&me.bench);
    mine.any(|pk| pk.stack[0] == pokemon && pk.attached.contains(&card))
}

/// The player's evolved Pokémon (2 or more cards in the stack) whose top card passes `filter`,
/// by bottom card, the Active first.
fn devolve_targets(s: &Session, player: Player, filter: &Filter) -> Vec<Id> {
    let me = &s.state.players[player as usize];
    me.active
        .iter()
        .chain(&me.bench)
        .filter(|pk| pk.stack.len() > 1)
        .filter(|pk| pk.stack.last().is_some_and(|&id| passes(s, id, filter)))
        .map(|pk| pk.stack[0])
        .collect()
}

/// The steps of a checked `PlayCard`.
pub(super) fn play_steps(s: &Session, player: Player, card: Id) -> Vec<Step> {
    if s.card(card).is_some_and(Card::is_stadium) {
        return vec![Step::PlayStadium { player, card }];
    }
    if s.card(card).is_some_and(Card::is_tool) {
        return vec![Step::PlayTool { player, card }];
    }
    let script = script(s, card);
    let mut steps = vec![Step::PlayTrainer { player, card }];
    steps.extend(
        script
            .costs
            .iter()
            .chain(&script.steps)
            .map(|effect| Step::Effect {
                player,
                effect: effect.clone(),
            }),
    );
    steps.push(Step::TrainerDone { player, card });
    steps
}

/// The script a player runs by using the Stadium in play, and the Stadium's card.
pub(super) fn stadium_use(s: &Session) -> Result<(Id, &'static Script), Reason> {
    let &card = s.state.stadium.last().ok_or(Reason::NoStadium)?;
    let script = s
        .card(card)
        .and_then(|c| cards::of(&c.id))
        .and_then(|def| def.stadium_use.as_ref())
        .ok_or(Reason::StadiumUnsupported)?;
    Ok((card, script))
}

/// Whether the player can use the Stadium in play now: once during each player's turn (that
/// Stadium; a Stadium played after it is another card), then its script's conditions. Not an
/// Ability: what stops Abilities doesn't stop it.
pub(super) fn check_stadium_use(s: &Session, player: Player) -> Result<(), Reason> {
    let (card, script) = stadium_use(s)?;
    if stadium_used_this_turn(&s.state, player, card) {
        return Err(Reason::StadiumAlreadyUsed);
    }
    check_script(s, player, card, script)
}

/// The steps of a checked `UseStadium`.
pub(super) fn stadium_steps(s: &Session, player: Player) -> Vec<Step> {
    let (card, script) = stadium_use(s).expect("checked");
    let mut steps = vec![Step::UseStadium { player, card }];
    steps.extend(
        script
            .costs
            .iter()
            .chain(&script.steps)
            .map(|effect| Step::Effect {
                player,
                effect: effect.clone(),
            }),
    );
    steps.push(Step::Finish);
    steps
}

/// The steps of a checked `UseAbility`.
pub(super) fn ability_steps(s: &Session, player: Player, pokemon: Id) -> Vec<Step> {
    let script = &ability(s, player, pokemon).expect("checked").script;
    let pokemon = super::turn::bottom(s, player, pokemon);
    let mut steps = vec![Step::UseAbility { player, pokemon }];
    steps.extend(
        script
            .costs
            .iter()
            .chain(&script.steps)
            .map(|effect| Step::Effect {
                player,
                effect: effect.clone(),
            }),
    );
    steps.push(Step::Finish);
    steps
}

/// The steps of an attach trigger that fires (`docs/engine.md`, "Attach trigger"): the
/// Energy `card` just attached from the hand by `attachEnergy`, whose action is still open,
/// to the Pokémon `onto` (any card of it). Empty when the card has no attach trigger or the
/// Pokémon's top card doesn't pass its `onto`, or when what both players can see shows its
/// script would do nothing (the same check as cards and Abilities: Telepathic Psychic Energy
/// with a full Bench neither searches nor shuffles); else its script, then the end of the
/// action.
pub(super) fn attach_steps(s: &Session, player: Player, card: Id, onto: Id) -> Vec<Step> {
    let trigger = match effect(s, card) {
        Some(CardEffect::Energy(energy)) => energy.on_attach.as_ref(),
        _ => None,
    };
    let Some(trigger) = trigger else {
        return Vec::new();
    };
    let me = &s.state.players[player as usize];
    let top = me
        .active
        .iter()
        .chain(&me.bench)
        .find(|pk| pk.stack.contains(&onto))
        .and_then(|pk| s.card(*pk.stack.last()?));
    if !trigger
        .onto
        .as_ref()
        .is_none_or(|f| top.is_some_and(|c| f.passes(c)))
    {
        return Vec::new();
    }
    let script = &trigger.script;
    if script_does_nothing(s, player, card, script) {
        return Vec::new();
    }
    let mut steps: Vec<Step> = script
        .costs
        .iter()
        .chain(&script.steps)
        .map(|effect| Step::Effect {
            player,
            effect: effect.clone(),
        })
        .collect();
    steps.push(Step::Finish);
    steps
}

pub(super) fn exec(s: &mut Session, step: Step) -> Result<Option<Pause>, EngineError> {
    match step {
        Step::PlayTrainer { player, card } => {
            s.begin(ActionKind::PlayCard { player, card })?;
            s.change(ChangeKind::Move {
                cards: vec![card],
                to: at(Zone::Pending),
            })?;
            Ok(None)
        }
        Step::PlayStadium { player, card } => {
            let old = s.state.stadium.clone();
            s.begin(ActionKind::PlayCard { player, card })?;
            s.change(ChangeKind::Move {
                cards: vec![card],
                to: at(Zone::Stadium),
            })?;
            // The Stadium it replaces goes to its owner's discard pile.
            if !old.is_empty() {
                s.change(ChangeKind::Move {
                    cards: old,
                    to: at(Zone::Discard),
                })?;
            }
            s.finish()?;
            Ok(None)
        }
        Step::PlayTool { player, .. } => {
            let targets = s.listed(|| tool_targets(s, player));
            let choice = Choice {
                player,
                kind: ChoiceKind::InPlay,
                options: targets.into_iter().map(Pick::Card).collect(),
                min: 1,
                max: 1,
                only: Vec::new(),
                alike: Vec::new(),
            };
            s.wait(step, Pause::Choice(choice))
        }
        Step::UseAbility { player, pokemon } => {
            s.begin(ActionKind::UseAbility { player, pokemon })?;
            Ok(None)
        }
        Step::UseStadium { player, card } => {
            s.begin(ActionKind::UseStadium { player, card })?;
            Ok(None)
        }
        Step::TrainerDone { card, .. } => {
            s.change(ChangeKind::Move {
                cards: vec![card],
                to: at(Zone::Discard),
            })?;
            s.finish()?;
            Ok(None)
        }
        Step::Effect { player, ref effect } => match effect.clone() {
            Effect::Discard {
                from: Zone::Hand,
                count,
                ref filter,
            } => {
                let hand: Vec<Id> = s.listed(|| {
                    s.state.players[player as usize]
                        .hand
                        .iter()
                        .copied()
                        .filter(|&id| passes(s, id, filter))
                        .collect()
                });
                // A cost is checked before (`can_pay`); an attack's discard takes what it can.
                let max = count.max.min(hand.len() as u32);
                let min = count.least(in_attack(s)).min(max);
                if max == 0 {
                    return Ok(None);
                }
                let choice = Choice {
                    player,
                    kind: ChoiceKind::Discard,
                    options: hand.into_iter().map(Pick::Card).collect(),
                    min,
                    max,
                    only: Vec::new(),
                    alike: Vec::new(),
                };
                s.wait(step, Pause::Choice(choice))
            }
            Effect::Search { from: Zone::Deck, .. } | Effect::EvolveFromDeck { .. } => {
                s.queue.push_front(Step::SearchDeck {
                    player,
                    effect: effect.clone(),
                    left_out: Vec::new(),
                });
                Ok(None)
            }
            Effect::Search {
                from: Zone::Discard,
                ref filter,
                count,
                to: to @ (Zone::Hand | Zone::Deck),
                ..
            } => {
                // The discard pile is public: its cards have ids, so the options are cards.
                let found = s.listed(|| discard_found(s, player, filter));
                let max = count.max.min(found.len() as u32).min(room(s, player, to));
                let min = count.least(in_attack(s)).min(max);
                if max == 0 {
                    return Ok(None);
                }
                let choice = Choice {
                    player,
                    kind: ChoiceKind::Search,
                    options: found.into_iter().map(Pick::Card).collect(),
                    min,
                    max,
                    only: Vec::new(),
                    alike: Vec::new(),
                };
                s.wait(step, Pause::Choice(choice))
            }
            Effect::ShuffleDeck => {
                s.change(ChangeKind::Shuffle { player })?;
                Ok(None)
            }
            Effect::Look {
                count,
                to: LookTo::Zone(Zone::Hand) | LookTo::Pokemon(_),
                ..
            } => {
                let count = count.min(s.state.players[player as usize].deck.size());
                if count > 0 {
                    s.queue.push_front(Step::LookFound {
                        player,
                        effect: effect.clone(),
                        count,
                    });
                    s.queue.push_front(cards_step(player, count, Zone::Pending));
                }
                Ok(None)
            }
            Effect::SwitchActive {
                whose,
                ref filter,
                ref active,
            } => {
                let side = whose.of(player);
                let bench = s.listed(|| switchable(s, side, filter));
                let active_passes = s.state.players[side as usize]
                    .active
                    .as_ref()
                    .and_then(|pk| pk.stack.last())
                    .is_some_and(|&id| passes(s, id, active));
                // A card's switch is checked before (`does_nothing`); an attack's switch with
                // an empty Bench, or an Active that doesn't pass, does nothing.
                if bench.is_empty() || !active_passes {
                    return Ok(None);
                }
                let choice = Choice {
                    player,
                    kind: match whose {
                        Whose::Yours => ChoiceKind::Benched,
                        Whose::Opponents => ChoiceKind::OpponentsBenched,
                    },
                    options: bench.into_iter().map(Pick::Card).collect(),
                    min: 1,
                    max: 1,
                    only: Vec::new(),
                    alike: Vec::new(),
                };
                s.wait(step, Pause::Choice(choice))
            }
            Effect::ShuffleHandIntoDeck { each_player } => {
                let players = if each_player {
                    vec![player, Whose::Opponents.of(player)]
                } else {
                    vec![player]
                };
                for p in players {
                    let hand = s.state.players[p as usize].hand.clone();
                    if !hand.is_empty() {
                        s.change(ChangeKind::ToDeck {
                            cards: hand,
                            pos: DeckPos::Pool,
                        })?;
                    }
                    s.change(ChangeKind::Shuffle { player: p })?;
                }
                Ok(None)
            }
            Effect::Draw {
                count,
                instead,
                each_player,
            } => {
                let count = match instead {
                    Some((condition, n)) if condition.holds(s, player, building_source(s)) => n,
                    _ => count,
                };
                // Queued at the front: the opponent's draw first, so it comes after yours.
                if each_player {
                    let them = Whose::Opponents.of(player);
                    let theirs = count.min(s.state.players[them as usize].deck.size());
                    if theirs > 0 {
                        s.queue.push_front(cards_step(them, theirs, Zone::Hand));
                    }
                }
                let count = count.min(s.state.players[player as usize].deck.size());
                if count > 0 {
                    s.queue.push_front(cards_step(player, count, Zone::Hand));
                }
                Ok(None)
            }
            Effect::DrawUntil { hand_size } => {
                let me = &s.state.players[player as usize];
                let count = hand_size.saturating_sub(me.hand.len() as u32).min(me.deck.size());
                if count > 0 {
                    s.queue.push_front(cards_step(player, count, Zone::Hand));
                }
                Ok(None)
            }
            Effect::DrawFor { count, each } => {
                let n = match each {
                    Each::Benched(whose) => s.state.players[whose.of(player) as usize].bench.len() as u32,
                    Each::Discarded => discarded_in_this_action(s, player),
                };
                let count = (count * n).min(s.state.players[player as usize].deck.size());
                if count > 0 {
                    s.queue.push_front(cards_step(player, count, Zone::Hand));
                }
                Ok(None)
            }
            Effect::OpponentDraws { count } => {
                let them = Whose::Opponents.of(player);
                let count = count.min(s.state.players[them as usize].deck.size());
                if count > 0 {
                    s.queue.push_front(cards_step(them, count, Zone::Hand));
                }
                Ok(None)
            }
            Effect::HandToDeckBottom { whose } => {
                // Shuffled first, so no one knows their order: one bottom group.
                let hand = s.state.players[whose.of(player) as usize].hand.clone();
                if !hand.is_empty() {
                    s.change(ChangeKind::ToDeck {
                        cards: hand,
                        pos: DeckPos::BottomGroup,
                    })?;
                }
                Ok(None)
            }
            // "For each of those Pokémon, search your deck": the player says which before they see it.
            Effect::Attach {
                from: AttachFrom::Zone(Zone::Deck),
                count,
                ref to,
                ..
            } if to.share == Share::OneEach => {
                let targets = s.listed(|| to.list(s, player, user(s)));
                let max = count.max.min(targets.len() as u32);
                if max == 0 {
                    return Ok(None);
                }
                let choice = Choice {
                    player,
                    kind: to.asks(),
                    options: targets.into_iter().map(Pick::Card).collect(),
                    min: count.least(in_attack(s)).min(max),
                    max,
                    only: Vec::new(),
                    alike: Vec::new(),
                };
                s.wait(step, Pause::Choice(choice))
            }
            Effect::Attach {
                from: AttachFrom::Zone(Zone::Deck),
                ..
            } => {
                s.queue.push_front(Step::SearchDeck {
                    player,
                    effect: effect.clone(),
                    left_out: Vec::new(),
                });
                Ok(None)
            }
            // Several cards already in play may be on several Pokémon: not built.
            Effect::Attach {
                from,
                ref filter,
                count,
                ref to,
                ..
            } if from == AttachFrom::Zone(Zone::Discard)
                || (from == AttachFrom::AnotherPokemon && count.max == 1) =>
            {
                let onto = to.list(s, player, user(s));
                let found =
                    s.listed(|| attachable(s, player, from, filter, &onto).expect("a place it takes from"));
                // A card's attach is checked before (`does_nothing`); an attack's does nothing
                // without a card or a Pokémon for it.
                let room = to.room(onto.len());
                let max = count.max.min(found.len() as u32).min(room);
                if max == 0 {
                    return Ok(None);
                }
                let choice = Choice {
                    player,
                    kind: match from {
                        AttachFrom::AnotherPokemon => ChoiceKind::Attached,
                        AttachFrom::Zone(_) => ChoiceKind::Search,
                    },
                    options: found.into_iter().map(Pick::Card).collect(),
                    min: count.least(in_attack(s)).min(max),
                    max,
                    only: Vec::new(),
                    alike: Vec::new(),
                };
                s.wait(step, Pause::Choice(choice))
            }
            Effect::Devolve { ref filter } => {
                let targets = s.listed(|| devolve_targets(s, player, filter));
                if targets.is_empty() {
                    return Ok(None);
                }
                let choice = Choice {
                    player,
                    kind: ChoiceKind::InPlay,
                    options: targets.into_iter().map(Pick::Card).collect(),
                    min: 1,
                    max: 1,
                    only: Vec::new(),
                    alike: Vec::new(),
                };
                s.wait(step, Pause::Choice(choice))
            }
            Effect::SelfDamage { amount } => {
                if let Some(pk) = &s.state.players[player as usize].active {
                    let attacker = pk.stack[0];
                    super::turn::attack_damages(s, player, amount, &[attacker])?;
                }
                Ok(None)
            }
            Effect::AttackDamage { per, count } => match count {
                DamageCount::Heads(flips) => {
                    s.queue.push_front(Step::DamageFlip {
                        player,
                        per,
                        flips,
                        heads: 0,
                        flipped: 0,
                    });
                    Ok(None)
                }
                DamageCount::PrizesTaken(_) | DamageCount::CardsInHand(_) | DamageCount::EnergyOn { .. } => {
                    let n = count_now(s, player, count).expect("no coin flip");
                    super::turn::place_attack_damage(s, player, per * n)?;
                    Ok(None)
                }
            },
            Effect::Damage { per, count, ref to } => {
                let Some(n) = amount_now(s, player, per, count) else {
                    return Err(EngineError::Unsupported(unsupported(effect)));
                };
                let hit = s.listed(|| to.list(s, player));
                if hit.is_empty() || n == 0 {
                    return Ok(None);
                }
                let Some(choose) = to.choose else {
                    super::turn::attack_damages(s, player, n, &hit)?;
                    return Ok(None);
                };
                let choose = choose.min(hit.len() as u32);
                let choice = Choice {
                    player,
                    kind: ChoiceKind::InPlay,
                    options: hit.into_iter().map(Pick::Card).collect(),
                    min: choose,
                    max: choose,
                    only: Vec::new(),
                    alike: Vec::new(),
                };
                s.wait(step, Pause::Choice(choice))
            }
            Effect::Counters { per, count, on } => {
                let Some(n) = amount_now(s, player, per, count) else {
                    return Err(EngineError::Unsupported(unsupported(effect)));
                };
                let owner = 1 - player;
                let theirs = &s.state.players[owner as usize];
                match on {
                    CountersOn::OpponentsActive => {
                        if let Some(pokemon) = theirs.active.as_ref().map(|pk| pk.stack[0]) {
                            place_counters(s, player, owner, pokemon, n)?;
                        }
                        Ok(None)
                    }
                    CountersOn::AttackingPokemon => {
                        if let Some(pokemon) = attacking_pokemon(s, owner) {
                            place_counters(s, player, owner, pokemon, n)?;
                        }
                        Ok(None)
                    }
                    CountersOn::ThatPokemon => {
                        let card = match s.building.as_ref().map(|b| &b.action.kind) {
                            Some(&ActionKind::Trigger { card, .. }) => Some(card),
                            Some(&ActionKind::UseAbility { pokemon, .. }) => Some(pokemon),
                            _ => None,
                        };
                        if let Some((owner, pokemon)) = card.and_then(|c| super::trigger::that_pokemon(s, c))
                        {
                            place_counters(s, player, owner, pokemon, n)?;
                        }
                        Ok(None)
                    }
                    CountersOn::OpponentsBenched => {
                        let bench: Vec<Id> = s.listed(|| theirs.bench.iter().map(|pk| pk.stack[0]).collect());
                        match bench[..] {
                            [] => Ok(None),
                            _ if n == 0 => Ok(None),
                            _ => {
                                // Each Benched Pokémon listed once per counter: an answer is
                                // how many go on each.
                                let options = (0..n)
                                    .flat_map(|_| bench.iter().map(|&id| Pick::Card(id)))
                                    .collect();
                                let choice = Choice {
                                    player,
                                    kind: ChoiceKind::InPlay,
                                    options,
                                    min: n,
                                    max: n,
                                    only: Vec::new(),
                                    alike: Vec::new(),
                                };
                                s.wait(step, Pause::Choice(choice))
                            }
                        }
                    }
                }
            }
            Effect::MoveCounters {
                from, one_source, to, ..
            } => {
                let sources: Vec<Id> = s.listed(|| {
                    counter_sources(s, player, from, to)
                        .into_iter()
                        .map(|(id, _)| id)
                        .collect()
                });
                if sources.is_empty() {
                    return Ok(None);
                }
                if !one_source {
                    s.queue.push_front(Step::CountersFrom {
                        player,
                        effect: effect.clone(),
                        sources,
                    });
                    return Ok(None);
                }
                let choice = Choice {
                    player,
                    kind: ChoiceKind::InPlay,
                    options: sources.into_iter().map(Pick::Card).collect(),
                    min: 1,
                    max: 1,
                    only: Vec::new(),
                    alike: Vec::new(),
                };
                s.wait(step, Pause::Choice(choice))
            }
            Effect::ThisTurn(ref effect) => {
                // Marks it in force: `continuous::this_turn` reads the mark (M8 12).
                if let Some(at) = this_turn_place(s, effect) {
                    s.change(ChangeKind::Choose {
                        what: super::continuous::DURING_THIS_TURN.into(),
                        value: at.to_string(),
                    })?;
                }
                Ok(None)
            }
            Effect::Lasting(ref lasting) => {
                // Marks it in force: `continuous::left_by_attacks` reads the mark (M8 14).
                let Some(at) = lasting_place(s, lasting) else {
                    return Err(EngineError::Unsupported(
                        "a lasting effect outside an attack's card file",
                    ));
                };
                let prevented = match lasting.held_by {
                    super::continuous::HeldBy::ThisPokemon => false,
                    super::continuous::HeldBy::DefendingPokemon => {
                        let opponent = 1 - player;
                        match s.state.players[opponent as usize].active.as_ref() {
                            Some(pk) => super::continuous::attack_effects_prevented(s, opponent, pk.stack[0]),
                            None => true,
                        }
                    }
                };
                if !prevented {
                    s.change(ChangeKind::Choose {
                        what: super::continuous::DURING_NEXT_TURN.into(),
                        value: at.to_string(),
                    })?;
                }
                Ok(None)
            }
            Effect::Lockout(_) | Effect::Unclassified => Ok(None),
            Effect::Modes(ref modes) => match s.listing(|| offered_modes(s, player, modes))[..] {
                [] => Ok(None),
                ref offered => {
                    let choice = Choice {
                        player,
                        kind: ChoiceKind::Mode,
                        options: offered.iter().map(|&i| Pick::Count(i as u32)).collect(),
                        min: 1,
                        max: 1,
                        only: Vec::new(),
                        alike: Vec::new(),
                    };
                    s.wait(step, Pause::Choice(choice))
                }
            },
            Effect::EvolveSkippingStage1 => {
                let basics: Vec<Id> = s.listed(|| {
                    stage_2_targets(s, player)
                        .into_iter()
                        .map(|(onto, _)| onto)
                        .collect()
                });
                let choice = Choice {
                    player,
                    kind: ChoiceKind::InPlay,
                    options: basics.into_iter().map(Pick::Card).collect(),
                    min: 1,
                    max: 1,
                    only: Vec::new(),
                    alike: Vec::new(),
                };
                s.wait(step, Pause::Choice(choice))
            }
            Effect::When { condition, then } => {
                if condition.holds(s, player, building_source(s)) {
                    s.queue.push_front(Step::Effect {
                        player,
                        effect: *then,
                    });
                }
                Ok(None)
            }
            Effect::Leave {
                ref what,
                to: to @ (Zone::Hand | Zone::Discard | Zone::Deck),
            } => {
                let (from, attached) = match what {
                    Leaving::Stadium => {
                        let cards = s.state.stadium.clone();
                        return leave_play(s, cards, to).map(|()| None);
                    }
                    Leaving::Pokemon(from) => (from, None),
                    Leaving::Attached { filter, from, .. } => (from, Some(filter)),
                };
                let source = user(s);
                if source == Id::MAX && *from == LeavingFrom::ThisPokemon {
                    return Err(EngineError::Unsupported(THIS_POKEMON));
                }
                let pokemon: Vec<Id> = s.listing(|| {
                    let mut all = leaving_from(s, player, source, from);
                    all.retain(|&id| attached.is_none_or(|filter| !leaving_cards(s, id, filter).is_empty()));
                    all
                });
                let choose = match from {
                    LeavingFrom::Of(which) => which.choose,
                    LeavingFrom::ThisPokemon => None,
                };
                if pokemon.is_empty() {
                    return Ok(None);
                }
                let Some(n) = choose else {
                    let effect = effect.clone();
                    s.queue.push_front(Step::LeaveFrom {
                        player,
                        effect,
                        pokemon,
                    });
                    return Ok(None);
                };
                let n = n.min(pokemon.len() as u32);
                let choice = Choice {
                    player,
                    kind: ChoiceKind::InPlay,
                    options: pokemon.into_iter().map(Pick::Card).collect(),
                    min: n,
                    max: n,
                    only: Vec::new(),
                    alike: Vec::new(),
                };
                s.wait(step, Pause::Choice(choice))
            }
            Effect::SpecialCondition { whose, condition } => {
                if let Some(pk) = &s.state.players[whose.of(player) as usize].active {
                    let pokemon = pk.stack[0];
                    let target = whose.of(player);
                    // "can't be affected by any Special Conditions" (Festival Grounds), or
                    // "Prevent all effects of attacks used by your opponent's Pokémon" (Mist
                    // Energy) for an attack's on the opponent's Pokémon.
                    if super::continuous::protected_from_conditions(s, pokemon)
                        || (in_attack(s)
                            && target != player
                            && super::continuous::attack_effects_prevented(s, target, pokemon))
                    {
                        return Ok(None);
                    }
                    s.change(ChangeKind::Condition {
                        pokemon,
                        add: Some(condition),
                        remove: None,
                    })?;
                }
                Ok(None)
            }
            Effect::FlipCoin { .. } => {
                let chance = Chance {
                    kind: ChanceKind::CoinFlip,
                    pool: Vec::new(),
                    unknown: None,
                };
                s.wait(step, Pause::Chance(chance))
            }
            effect => Err(EngineError::Unsupported(unsupported(&effect))),
        },
        Step::DamageFlip { .. } => {
            let chance = Chance {
                kind: ChanceKind::CoinFlip,
                pool: Vec::new(),
                unknown: None,
            };
            s.wait(step, Pause::Chance(chance))
        }
        Step::SearchDeck {
            player,
            effect,
            left_out,
        } => search_deck(s, player, effect, left_out),
        Step::SearchFound {
            player,
            effect:
                Effect::Attach {
                    ref filter,
                    count,
                    ref to,
                    different_types,
                    to_hand,
                    ..
                },
            ref pool,
            ref left_out,
        } => {
            let found: Vec<(&str, u32)> = pool
                .iter()
                .filter(|(print, _)| s.cards.of_print(print).is_some_and(|c| filter.passes(c)))
                .map(|(print, n)| (print.as_str(), *n))
                .collect();
            let there = s.listed(|| to.list(s, player, user(s)));
            let there = there.iter().filter(|id| !left_out.contains(id)).count();
            let most = count
                .max
                .min(s.state.players[player as usize].deck.count)
                .min(to.room(there).saturating_add(to_hand));
            // Sets of cards no two of which are of one type.
            let only = match different_types {
                true => sets_of_different_types(s.cards, &found, most),
                false => Vec::new(),
            };
            let options: Vec<Pick> = found
                .iter()
                .flat_map(|(print, n)| std::iter::repeat_n(Pick::Print(print.to_string()), *n as usize))
                .collect();
            let max = match different_types {
                true => only.iter().map(|set| set.len() as u32).max().unwrap_or(0),
                false => most.min(options.len() as u32),
            };
            if max == 0 {
                return Ok(None);
            }
            let choice = Choice {
                player,
                kind: ChoiceKind::Search,
                options,
                // The deck is hidden: a search for cards of a kind may find none.
                min: 0,
                max,
                only,
                alike: Vec::new(),
            };
            s.wait(step, Pause::Choice(choice))
        }
        Step::AttachFound {
            player, ref cards, ..
        } => {
            let choice = Choice {
                player,
                kind: ChoiceKind::Search,
                options: cards.iter().copied().map(Pick::Card).collect(),
                min: 1,
                max: 1,
                only: Vec::new(),
                alike: Vec::new(),
            };
            s.wait(step, Pause::Choice(choice))
        }
        Step::SearchFound {
            player,
            effect:
                Effect::Search {
                    ref filter,
                    count,
                    to,
                    ..
                },
            ref pool,
            left_out: _,
        } => {
            let found: Vec<Pick> = pool
                .iter()
                .filter(|(print, _)| s.cards.of_print(print).is_some_and(|c| filter.passes(c)))
                .flat_map(|(print, n)| std::iter::repeat_n(Pick::Print(print.clone()), *n as usize))
                .collect();
            // The pool can hold the unknown cards outside the deck too (owner, 2026-11-29):
            // a part finds at most the cards left in the deck, none once it is empty.
            let left = s.state.players[player as usize].deck.count;
            let max = count
                .max
                .min(found.len() as u32)
                .min(room(s, player, to))
                .min(left);
            if max == 0 {
                return Ok(None);
            }
            let choice = Choice {
                player,
                kind: ChoiceKind::Search,
                // The deck is hidden: an "up to" search may find none.
                min: if count.up_to { 0 } else { count.min.min(max) },
                max,
                options: found,
                only: Vec::new(),
                alike: Vec::new(),
            };
            s.wait(step, Pause::Choice(choice))
        }
        Step::LookFound {
            player,
            effect:
                Effect::Look {
                    ref filter,
                    take,
                    ref to,
                    rest,
                    ..
                },
            count,
        } => {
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
            s.wait(step, Pause::Choice(choice))
        }
        Step::SearchFound {
            player,
            effect: Effect::EvolveFromDeck { ref filter },
            ref pool,
            left_out: _,
        } => {
            let onto = |print: &str| {
                s.cards
                    .of_print(print)
                    .filter(|c| filter.passes(c))
                    .is_some_and(|c| !evolves_from_yours(s, player, c).is_empty())
            };
            let found: Vec<Pick> = s.listing(|| {
                pool.iter()
                    .filter(|(print, _)| onto(print))
                    .flat_map(|(print, n)| std::iter::repeat_n(Pick::Print(print.clone()), *n as usize))
                    .collect()
            });
            if found.is_empty() || s.state.players[player as usize].deck.count == 0 {
                return Ok(None);
            }
            let choice = Choice {
                player,
                kind: ChoiceKind::Search,
                options: found,
                // The deck is hidden: a search for cards of a kind may find none.
                min: 0,
                max: 1,
                only: Vec::new(),
                alike: Vec::new(),
            };
            s.wait(step, Pause::Choice(choice))
        }
        Step::EvolveFound {
            player, ref print, ..
        } => {
            let card = s.cards.of_print(print).expect("found by the card data");
            let onto = s.listed(|| evolves_from_yours(s, player, card));
            let choice = Choice {
                player,
                kind: ChoiceKind::InPlay,
                options: onto.into_iter().map(Pick::Card).collect(),
                min: 1,
                max: 1,
                only: Vec::new(),
                alike: Vec::new(),
            };
            s.wait(step, Pause::Choice(choice))
        }
        Step::Stage2Onto { player, onto } => {
            let stage_2s = s.listed(|| {
                stage_2_targets(s, player)
                    .into_iter()
                    .find(|(basic, _)| *basic == onto)
                    .map(|(_, cards)| cards)
                    .expect("checked")
            });
            let choice = Choice {
                player,
                kind: ChoiceKind::Evolution,
                options: stage_2s.into_iter().map(Pick::Card).collect(),
                min: 1,
                max: 1,
                only: Vec::new(),
                alike: Vec::new(),
            };
            s.wait(step, Pause::Choice(choice))
        }
        Step::LookRest { player, count, rest } => put_rest(s, player, count, rest).map(|()| None),
        Step::AttachOnto {
            player,
            ref effect,
            ref cards,
            ref given,
        } => {
            let to = given_to(effect);
            let mut targets = s.listed(|| to.list(s, player, user(s)));
            // "To this Pokémon": nothing to choose.
            if to.among == AttachAmong::ThisPokemon {
                let &this = targets.first().ok_or(EngineError::Unsupported(THIS_POKEMON))?;
                return attach(s, cards.clone(), this).map(|()| None);
            }
            if to.share == Share::OneEach {
                targets.retain(|id| !given.contains(id));
            }
            // Another Pokémon than the one it is on.
            targets.retain(|&id| !is_on(s, player, cards[0], id));
            let choice = Choice {
                player,
                kind: to.asks(),
                options: targets.into_iter().map(Pick::Card).collect(),
                min: 1,
                max: 1,
                only: Vec::new(),
                alike: Vec::new(),
            };
            s.wait(step, Pause::Choice(choice))
        }
        Step::CountersFrom {
            player,
            effect: Effect::MoveCounters { count, from, to, .. },
            ref sources,
        } => {
            let on: Vec<(Id, u32)> = s.listing(|| {
                counter_sources(s, player, from, to)
                    .into_iter()
                    .filter(|(id, _)| sources.contains(id))
                    .collect()
            });
            // Each source listed once per counter it has (at most the count): an answer is how
            // many come from each.
            let options: Vec<Pick> = on
                .iter()
                .flat_map(|&(id, n)| (0..n.min(count.max)).map(move |_| Pick::Card(id)))
                .collect();
            let most = (options.len() as u32).min(count.max);
            if most == 0 {
                return Ok(None);
            }
            let choice = Choice {
                player,
                kind: ChoiceKind::InPlay,
                options,
                min: count.least(in_attack(s)).min(most),
                max: most,
                only: Vec::new(),
                alike: Vec::new(),
            };
            s.wait(step, Pause::Choice(choice))
        }
        Step::CountersOnto {
            player,
            effect: Effect::MoveCounters { to, .. },
            ref moved,
        } => {
            let targets: Vec<Id> = s.listed(|| {
                to.list(s, player)
                    .into_iter()
                    .map(|(id, _)| id)
                    .filter(|id| !moved.contains(id))
                    .collect()
            });
            if targets.is_empty() {
                return Ok(None);
            }
            let choice = Choice {
                player,
                kind: ChoiceKind::InPlay,
                options: targets.into_iter().map(Pick::Card).collect(),
                min: 1,
                max: 1,
                only: Vec::new(),
                alike: Vec::new(),
            };
            s.wait(step, Pause::Choice(choice))
        }
        Step::LeaveFrom {
            player,
            effect: Effect::Leave { ref what, to },
            ref pokemon,
        } => {
            let mut on = pokemon.clone();
            on.retain(|&id| !protected_from_attack(s, player, id));
            let (filter, count) = match what {
                Leaving::Attached {
                    filter,
                    count,
                    from: _,
                } => (filter, *count),
                Leaving::Pokemon(_) => {
                    let players = s.state.players.iter();
                    let all = players.flat_map(|p| p.active.iter().chain(&p.bench));
                    let whole = all.filter(|pk| on.contains(&pk.stack[0]));
                    let cards = whole.flat_map(|pk| pk.stack.iter().chain(&pk.attached));
                    let cards = cards.copied().collect();
                    return leave_play(s, cards, to).map(|()| None);
                }
                Leaving::Stadium => unreachable!("not a Pokémon"),
            };
            let cards: Vec<(Id, u32)> =
                s.listing(|| on.iter().flat_map(|&id| leaving_cards(s, id, filter)).collect());
            if cards.is_empty() {
                return Ok(None);
            }
            let there = cards.len() as u32;
            if count.is_all() {
                return leave_play(s, cards.into_iter().map(|(id, _)| id).collect(), to).map(|()| None);
            }
            let (min, max) = (count.least(in_attack(s)), count.max);
            // "Up to n": any n cards, each for at least 1.
            let only = match !count.up_to && max > 1 && min == max && cards.iter().any(|(_, n)| *n > 1) {
                true => leaving_sets(&cards, max),
                false => Vec::new(),
            };
            let sizes = only.first().zip(only.last());
            let sizes = sizes.map(|(least, most)| (least.len() as u32, most.len() as u32));
            let (min, max) = sizes.unwrap_or((min.min(there), max.min(there)));
            let choice = Choice {
                player,
                kind: match to {
                    Zone::Discard => ChoiceKind::Discard,
                    _ => ChoiceKind::Attached,
                },
                options: cards.into_iter().map(|(id, _)| Pick::Card(id)).collect(),
                min,
                max,
                only,
                alike: Vec::new(),
            };
            s.wait(step, Pause::Choice(choice))
        }
        Step::DevolveTo { player, pokemon } => {
            // The cards it can devolve to: every card of its stack but the top one.
            let below = s.listed(|| devolve_options(s, player, pokemon));
            let choice = Choice {
                player,
                kind: ChoiceKind::Devolve,
                options: below.into_iter().map(Pick::Card).collect(),
                min: 1,
                max: 1,
                only: Vec::new(),
                alike: Vec::new(),
            };
            s.wait(step, Pause::Choice(choice))
        }
        step => unreachable!("{step:?} isn't an effect step"),
    }
}

/// The cards the Pokémon whose bottom card is `pokemon` can devolve to: each card of its stack
/// below the top, top first.
fn devolve_options(s: &Session, player: Player, pokemon: Id) -> Vec<Id> {
    let me = &s.state.players[player as usize];
    let pk = me
        .active
        .iter()
        .chain(&me.bench)
        .find(|pk| pk.stack[0] == pokemon)
        .expect("a devolve target is in play");
    pk.stack[..pk.stack.len() - 1].iter().rev().copied().collect()
}

/// The Evolution cards above `to` on the Pokémon whose bottom card is `pokemon` into the hand,
/// top first. The fold clears its Special Conditions (devolving, owner 2026-12-04).
fn devolve(s: &mut Session, player: Player, pokemon: Id, to: Id) -> Result<(), EngineError> {
    let me = &s.state.players[player as usize];
    let stack = &me
        .active
        .iter()
        .chain(&me.bench)
        .find(|pk| pk.stack[0] == pokemon)
        .expect("a devolve target is in play")
        .stack;
    let i = stack
        .iter()
        .position(|&id| id == to)
        .expect("a card of its stack");
    let cards = stack[i + 1..].iter().rev().copied().collect();
    s.change(ChangeKind::Move {
        cards,
        to: at(Zone::Hand),
    })
}

/// `cards` attached to the Pokémon whose bottom card is `onto`.
fn attach(s: &mut Session, cards: Vec<Id>, onto: Id) -> Result<(), EngineError> {
    s.change(ChangeKind::Move {
        cards,
        to: at(Zone::Attached { on: onto }),
    })
}

/// The cards the player's earlier steps of this action moved to their discard pile (the card
/// being played moves there only at the end).
fn discarded_in_this_action(s: &Session, player: Player) -> u32 {
    let Some(building) = s.building.as_ref() else {
        return 0;
    };
    building
        .action
        .changes
        .iter()
        .filter_map(|c| match &c.kind {
            ChangeKind::Move { cards, to } if to.zone == Zone::Discard => Some(cards),
            _ => None,
        })
        .flatten()
        .filter(|&&id| s.state.cards.get(&id).is_some_and(|info| info.owner == player))
        .count() as u32
}

/// Cards found in the discard pile into `to`: a `move` into the hand, or a `toDeck` into the
/// deck's pool.
fn put_found(s: &mut Session, cards: Vec<Id>, to: Zone) -> Result<(), EngineError> {
    match to {
        Zone::Deck => s.change(ChangeKind::ToDeck {
            cards,
            pos: DeckPos::Pool,
        }),
        to => s.change(ChangeKind::Move { cards, to: at(to) }),
    }
}

/// A search of the deck (`effect`'s), up to its choice: the cards it may find, or the chance of which
/// of the player's unseen cards are prizes when the session doesn't know.
fn search_deck(
    s: &mut Session,
    player: Player,
    effect: Effect,
    left_out: Vec<Id>,
) -> Result<Option<Pause>, EngineError> {
    let deck = &s.state.players[player as usize].deck;
    if let Some(pool) = deck.contents.clone() {
        return look_at_deck(s, player, effect, left_out, Some(pool.clone()), pool);
    }
    let count = deck.count;
    let Some(unseen) = unseen_cards(s, player) else {
        return Err(EngineError::Unsupported(
            "a search of a deck the session doesn't know",
        ));
    };
    let outside = unseen.iter().map(|(_, n)| n).sum::<u32>() - count;
    if outside == 0 {
        return look_at_deck(s, player, effect, left_out, Some(unseen.clone()), unseen);
    }
    // Only known top and bottom cards left: every unseen card is outside the deck.
    if count == 0 {
        return look_at_deck(s, player, effect, left_out, Some(Vec::new()), Vec::new());
    }
    // The player has seen their deck, but the record doesn't hold it (a Live log
    // that didn't list a search): assume the unknown cards outside it aren't the
    // ones searched for (owner, 2026-11-29). Before the first search the chance stays: the solver needs it.
    if has_seen_deck(&s.state, player, s.state.turn) {
        return look_at_deck(s, player, effect, left_out, None, unseen);
    }
    // Cards seen going back into the deck can't be prizes: the prizes' weights
    // say how likely each split is. (Not seen yet also holds the prizes a Live
    // import fills in, which the record knows and `unseen` leaves out; the solver
    // deals them face down, `game::as_they_knew_it`.)
    let weights = match s.own_deck_now(player)? {
        Some((_, weights)) if !weights.0.is_empty() => Some(weights),
        _ => None,
    };
    let chance = Chance {
        kind: ChanceKind::Prizes {
            player,
            count: outside,
        },
        pool: unseen,
        unknown: weights.map(|weights| UnknownDeck {
            prizes: outside,
            weights,
        }),
    };
    let step = Step::SearchDeck {
        player,
        effect,
        left_out,
    };
    s.wait(step, Pause::Chance(chance))
}

/// The player looks at their deck (`contents` when the session knows them), and the search
/// finds among `pool`. Both are the pool without the deck's known top and bottom cards: they
/// rejoin it as the player looks (the search ends with a shuffle), so both gain them here.
fn look_at_deck(
    s: &mut Session,
    player: Player,
    effect: Effect,
    left_out: Vec<Id>,
    contents: Option<Contents>,
    pool: Contents,
) -> Result<Option<Pause>, EngineError> {
    let contents = contents.and_then(|c| with_known_cards(&s.state, player, c));
    let pool = with_known_cards(&s.state, player, pool.clone()).unwrap_or(pool);
    s.change(ChangeKind::LookAtDeck { player, contents })?;
    s.queue.push_front(Step::SearchFound {
        player,
        effect,
        pool,
        left_out,
    });
    Ok(None)
}

/// Every set of up to `most` of these cards no two of which are of one type, none among them (the
/// deck is hidden, so a search may find none). A card of no type is like no other.
fn sets_of_different_types(cards: &Cards, found: &[(&str, u32)], most: u32) -> Vec<Vec<Pick>> {
    let alike = |a: &str, b: &str| {
        let (card, other) = (cards.of_print(a), cards.of_print(b));
        a == b
            || card
                .zip(other)
                .is_some_and(|(card, other)| share_a_type(card, other))
    };
    let mut sets: Vec<Vec<&str>> = vec![Vec::new()];
    for (print, _) in found {
        let with: Vec<Vec<&str>> = sets
            .iter()
            .filter(|set| (set.len() as u32) < most && !set.iter().any(|other| alike(print, other)))
            .map(|set| set.iter().copied().chain([*print]).collect())
            .collect();
        sets.extend(with);
    }
    let picks = |set: Vec<&str>| set.into_iter().map(|p| Pick::Print(p.into())).collect();
    sets.into_iter().map(picks).collect()
}

/// The cards an `Attach` found in the deck come out of it, and go where its text says.
fn take_to_attach(
    s: &mut Session,
    player: Player,
    effect: Effect,
    left_out: Vec<Id>,
    picks: Vec<Pick>,
) -> Result<(), EngineError> {
    let &Effect::Attach { reveal, .. } = &effect else {
        unreachable!("an attach")
    };
    if picks.is_empty() {
        return Ok(());
    }
    let new = new_cards(s, picks);
    let cards: Vec<Id> = new.iter().map(|card| card.id).collect();
    s.change(ChangeKind::FromDeck {
        player,
        cards: new,
        to: at(Zone::Pending),
        seen: reveal.then_some(Seen::All),
    })?;
    share_found(s, player, effect, cards, left_out, 0)
}

/// Each of the `cards` an `Attach` found, waiting among the player's pending ones, goes to one place:
/// first into the hand, as many as its text says (`in_hand` are there already), then onto the Pokémon.
fn share_found(
    s: &mut Session,
    player: Player,
    effect: Effect,
    cards: Vec<Id>,
    left_out: Vec<Id>,
    in_hand: u32,
) -> Result<(), EngineError> {
    let &Effect::Attach { to_hand, .. } = &effect else {
        unreachable!("an attach")
    };
    let more = to_hand - in_hand;
    if cards.is_empty() {
        return Ok(());
    }
    if cards.len() as u32 <= more {
        return put_found(s, cards, Zone::Hand);
    }
    s.queue.push_front(match more {
        0 => Step::AttachOnto {
            player,
            cards,
            effect,
            given: left_out,
        },
        _ => Step::AttachFound {
            player,
            cards,
            effect,
            left_out,
            in_hand,
        },
    });
    Ok(())
}

/// Cards picked by print from the deck, as they come out of it.
fn new_cards(s: &mut Session, picks: Vec<Pick>) -> Vec<NewCard> {
    picks
        .into_iter()
        .map(|p| match p {
            Pick::Print(print) => NewCard {
                id: s.new_id(),
                card: Some(print),
            },
            p => unreachable!("{p:?} isn't a card in the deck"),
        })
        .collect()
}

/// The `count` cards a look put among the player's pending cards, in the order they came.
pub(super) fn looked_at<'a>(s: &'a Session, player: Player, count: u32) -> &'a [Id] {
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

/// The player's unseen cards (`queries::unseen`), when the session knows their deck at the
/// start.
fn unseen_cards(s: &Session, player: Player) -> Option<Contents> {
    let deck = s.record.start.players[player as usize].deck.contents.as_ref()?;
    Some(unseen(&s.state, deck, player))
}

/// The cards in the player's discard pile that pass `filter`, in pile order.
fn discard_found(s: &Session, player: Player, filter: &Filter) -> Vec<Id> {
    s.state.players[player as usize]
        .discard
        .iter()
        .copied()
        .filter(|&id| passes(s, id, filter))
        .collect()
}

/// How many cards `to` can take: the free Bench spaces, or any number.
fn room(s: &Session, player: Player, to: Zone) -> u32 {
    match to {
        Zone::Bench => {
            let bench = s.state.players[player as usize].bench.len();
            bench_limit(&s.state, player).saturating_sub(bench) as u32
        }
        _ => u32::MAX,
    }
}

const THIS_POKEMON: &str = "\"this Pokémon\" outside an Ability or an attack";

fn unsupported(effect: &Effect) -> &'static str {
    match effect {
        Effect::Discard { .. } => "a discard from anywhere but the hand",
        Effect::Search { .. } => {
            "a search of anything but the deck, or of the discard pile into anywhere but the hand or the deck"
        }
        Effect::Leave { .. } => "cards leaving play for anywhere but the hand, the discard pile or the deck",
        Effect::Attach { .. } => {
            "an attach from anywhere but the discard pile or the deck, or of several cards already in play"
        }
        Effect::ShuffleDeck => "shuffling the deck",
        Effect::Look { .. } => {
            "a look at the top of the deck for cards that go anywhere but the hand or the player's Pokémon"
        }
        Effect::SwitchActive { .. }
        | Effect::ShuffleHandIntoDeck { .. }
        | Effect::Draw { .. }
        | Effect::EvolveSkippingStage1
        | Effect::EvolveFromDeck { .. }
        | Effect::When { .. }
        | Effect::SpecialCondition { .. }
        | Effect::FlipCoin { .. }
        | Effect::DrawUntil { .. }
        | Effect::DrawFor { .. }
        | Effect::Devolve { .. }
        | Effect::HandToDeckBottom { .. }
        | Effect::OpponentDraws { .. }
        | Effect::Modes(_)
        | Effect::ThisTurn(_)
        | Effect::Lasting(_)
        | Effect::Lockout(_)
        | Effect::SelfDamage { .. }
        | Effect::AttackDamage { .. }
        | Effect::Unclassified => {
            unreachable!("always supported")
        }
        Effect::Counters { .. } => "a count of damage counters from coin flips",
        Effect::Damage { .. } => "damage to other Pokémon counted from coin flips",
        Effect::MoveCounters { .. } => unreachable!("always supported"),
    }
}

/// A paused effect step, given the player's choice or the chance's outcome.
/// A Tool played from the hand onto one of the player's Pokémon: one `playCard` action.
fn attach_tool(s: &mut Session, player: Player, card: Id, onto: Id) -> Result<(), EngineError> {
    s.begin(ActionKind::PlayCard { player, card })?;
    s.change(ChangeKind::Move {
        cards: vec![card],
        to: at(Zone::Attached { on: onto }),
    })?;
    s.finish()
}

pub(super) fn resume(s: &mut Session, step: Step, input: Input) -> Result<(), EngineError> {
    let picks = match (&step, input) {
        (
            Step::Effect {
                player,
                effect: Effect::FlipCoin { heads },
            },
            Input::Outcome(Outcome::Coin(result)),
        ) => {
            s.change(ChangeKind::CoinFlip { result })?;
            if let (Coin::Heads, Some(heads)) = (result, heads) {
                s.queue.push_front(Step::Effect {
                    player: *player,
                    effect: (**heads).clone(),
                });
            }
            return Ok(());
        }
        (
            &Step::DamageFlip {
                player,
                per,
                flips,
                heads,
                flipped,
            },
            Input::Outcome(Outcome::Coin(result)),
        ) => {
            s.change(ChangeKind::CoinFlip { result })?;
            let (heads, flipped) = (heads + u32::from(result == Coin::Heads), flipped + 1);
            let more = match flips {
                Flips::Coins(n) => flipped < n,
                Flips::UntilTails => result == Coin::Heads,
            };
            if more {
                s.queue.push_front(Step::DamageFlip {
                    player,
                    per,
                    flips,
                    heads,
                    flipped,
                });
                return Ok(());
            }
            return super::turn::place_attack_damage(s, player, per * heads);
        }
        // A deck search's Prizes chance.
        (
            Step::SearchDeck {
                player,
                effect,
                left_out,
            },
            input,
        ) => {
            let unseen = unseen_cards(s, *player).expect("a Prizes chance has unseen cards");
            return match input {
                // The deck is the unseen cards less those outside it.
                Input::Outcome(Outcome::Cards(outside)) => {
                    let mut deck = unseen;
                    for print in &outside {
                        let entry = deck
                            .iter_mut()
                            .find(|(p, n)| p == print && *n > 0)
                            .expect("checked");
                        entry.1 -= 1;
                    }
                    deck.retain(|(_, n)| *n > 0);
                    look_at_deck(
                        s,
                        *player,
                        effect.clone(),
                        left_out.clone(),
                        Some(deck.clone()),
                        deck,
                    )
                }
                input => unreachable!("a search got {input:?}"),
            }
            .map(|_| ());
        }
        (_, Input::Picks(picks)) => picks,
        (step, _) => unreachable!("{step:?} got an outcome it didn't ask for"),
    };
    let (player, effect) = match step {
        // The Pokémon chosen before the search: the others get none.
        Step::Effect {
            player,
            effect:
                effect @ Effect::Attach {
                    from: AttachFrom::Zone(Zone::Deck),
                    ..
                },
        } => {
            let Effect::Attach { to, .. } = &effect else {
                unreachable!("matched")
            };
            let chosen: Vec<Id> = picks.into_iter().map(card_pick).collect();
            let mut left_out = to.list(s, player, user(s));
            left_out.retain(|id| !chosen.contains(id));
            if !chosen.is_empty() {
                s.queue.push_front(Step::SearchDeck {
                    player,
                    effect,
                    left_out,
                });
            }
            return Ok(());
        }
        Step::SearchFound {
            player,
            effect: effect @ Effect::Attach { .. },
            left_out,
            ..
        } => return take_to_attach(s, player, effect, left_out, picks),
        Step::AttachFound {
            player,
            effect,
            mut cards,
            left_out,
            in_hand,
        } => {
            let card = card_pick(picks.into_iter().next().expect("min 1"));
            cards.retain(|&id| id != card);
            put_found(s, vec![card], Zone::Hand)?;
            return share_found(s, player, effect, cards, left_out, in_hand + 1);
        }
        Step::Effect { player, effect } | Step::SearchFound { player, effect, .. } => (player, effect),
        Step::EvolveFound { player, print, .. } => {
            let onto = card_pick(picks.into_iter().next().expect("min 1"));
            s.note_read(onto);
            // From the deck straight onto the Pokémon: not played from the hand.
            let cards = new_cards(s, vec![Pick::Print(print)]);
            return s.change(ChangeKind::FromDeck {
                player,
                cards,
                to: at(Zone::Stack { on: onto }),
                seen: Some(Seen::All),
            });
        }
        Step::Stage2Onto { onto, .. } => {
            let card = card_pick(picks.into_iter().next().expect("min 1"));
            return evolve(s, card, onto);
        }
        Step::PlayTool { player, card } => {
            let onto = card_pick(picks.into_iter().next().expect("min 1"));
            return attach_tool(s, player, card, onto);
        }
        Step::AttachOnto {
            player,
            mut cards,
            effect,
            mut given,
        } => {
            let onto = card_pick(picks.into_iter().next().expect("min 1"));
            // All of them, or the first: the others are asked next.
            let now = match given_to(&effect).share {
                Share::OneEach | Share::AnyWay => 1,
                Share::AllOnOne => cards.len(),
            };
            let left = cards.split_off(now);
            attach(s, cards, onto)?;
            if !left.is_empty() {
                given.push(onto);
                s.queue.push_front(Step::AttachOnto {
                    player,
                    cards: left,
                    effect,
                    given,
                });
            }
            return Ok(());
        }
        Step::LookFound {
            player,
            effect,
            count,
        } => {
            let &Effect::Look {
                ref to, reveal, rest, ..
            } = &effect
            else {
                unreachable!("a look")
            };
            let taken: Vec<Id> = picks.into_iter().map(card_pick).collect();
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
                    LookTo::Pokemon(_) => {
                        s.queue.push_front(Step::LookRest {
                            player,
                            count: count - taken.len() as u32,
                            rest,
                        });
                        s.queue.push_front(Step::AttachOnto {
                            player,
                            cards: taken,
                            effect,
                            given: Vec::new(),
                        });
                        return Ok(());
                    }
                }
            }
            return put_rest(s, player, count - taken.len() as u32, rest);
        }
        Step::LeaveFrom {
            effect: Effect::Leave { to, .. },
            ..
        } => {
            return leave_play(s, picks.into_iter().map(card_pick).collect(), to);
        }
        Step::DevolveTo { player, pokemon } => {
            let to = card_pick(picks.into_iter().next().expect("min 1"));
            return devolve(s, player, pokemon, to);
        }
        Step::CountersFrom { player, effect, .. } => {
            let moved: Vec<Id> = picks.into_iter().map(card_pick).collect();
            if !moved.is_empty() {
                s.queue.push_front(Step::CountersOnto {
                    player,
                    effect,
                    moved,
                });
            }
            return Ok(());
        }
        Step::CountersOnto { player, moved, .. } => {
            let onto = card_pick(picks.into_iter().next().expect("min 1"));
            return move_counters(s, player, &moved, onto);
        }
        step => unreachable!("{step:?} doesn't wait for a choice"),
    };
    match effect {
        // "Up to": none chosen.
        Effect::Discard { .. }
        | Effect::Search {
            from: Zone::Discard, ..
        }
        | Effect::Attach { .. }
            if picks.is_empty() =>
        {
            Ok(())
        }
        Effect::Discard { .. } => {
            let cards = picks.into_iter().map(card_pick).collect();
            discard(s, cards)
        }
        Effect::Search {
            from: Zone::Discard,
            to,
            ..
        } => {
            let cards = picks.into_iter().map(card_pick).collect();
            put_found(s, cards, to)
        }
        Effect::Attach { .. } => {
            let cards = picks.into_iter().map(card_pick).collect();
            s.queue.push_front(Step::AttachOnto {
                player,
                cards,
                effect,
                given: Vec::new(),
            });
            Ok(())
        }
        Effect::Leave { ref what, .. } => {
            let chosen: Vec<Id> = picks.into_iter().map(card_pick).collect();
            // Whole Pokémon leave together; of cards attached, some for each Pokémon.
            let together = match what {
                Leaving::Attached { .. } => 1,
                Leaving::Pokemon(_) | Leaving::Stadium => chosen.len(),
            };
            for pokemon in chosen.chunks(together).rev() {
                s.queue.push_front(Step::LeaveFrom {
                    player,
                    effect: effect.clone(),
                    pokemon: pokemon.to_vec(),
                });
            }
            Ok(())
        }
        Effect::MoveCounters { .. } => {
            let source = card_pick(picks.into_iter().next().expect("min 1"));
            s.queue.push_front(Step::CountersFrom {
                player,
                effect,
                sources: vec![source],
            });
            Ok(())
        }
        Effect::Devolve { .. } => {
            let pokemon = card_pick(picks.into_iter().next().expect("min 1"));
            s.queue.push_front(Step::DevolveTo { player, pokemon });
            Ok(())
        }
        Effect::Search { to, reveal, .. } => {
            if picks.is_empty() {
                return Ok(());
            }
            let cards = new_cards(s, picks);
            s.change(ChangeKind::FromDeck {
                player,
                cards,
                to: at(to),
                seen: reveal.then_some(Seen::All),
            })
        }
        Effect::SwitchActive { whose, .. } => {
            let bench = card_pick(picks.into_iter().next().expect("min 1"));
            s.change(ChangeKind::Switch {
                player: whose.of(player),
                bench,
            })
        }
        effect @ Effect::EvolveFromDeck { .. } => {
            if let Some(Pick::Print(print)) = picks.into_iter().next() {
                s.queue.push_front(Step::EvolveFound {
                    player,
                    effect,
                    print,
                });
            }
            Ok(())
        }
        Effect::EvolveSkippingStage1 => {
            let onto = card_pick(picks.into_iter().next().expect("min 1"));
            s.queue.push_front(Step::Stage2Onto { player, onto });
            Ok(())
        }
        Effect::Modes(modes) => {
            let Some(Pick::Count(mode)) = picks.into_iter().next() else {
                unreachable!("a mode is picked by its index")
            };
            queue_mode(s, player, &modes[mode as usize]);
            Ok(())
        }
        Effect::ShuffleDeck
        | Effect::Look { .. }
        | Effect::ShuffleHandIntoDeck { .. }
        | Effect::Draw { .. }
        | Effect::When { .. }
        | Effect::SpecialCondition { .. }
        | Effect::FlipCoin { .. }
        | Effect::DrawUntil { .. }
        | Effect::DrawFor { .. }
        | Effect::HandToDeckBottom { .. }
        | Effect::OpponentDraws { .. }
        | Effect::ThisTurn(_)
        | Effect::Lasting(_)
        | Effect::Lockout(_)
        | Effect::SelfDamage { .. }
        | Effect::AttackDamage { .. }
        | Effect::Unclassified => {
            unreachable!("this step has no choice")
        }
        Effect::Damage { per, count, .. } => {
            let hit: Vec<Id> = picks.into_iter().map(card_pick).collect();
            let n = amount_now(s, player, per, count).expect("no coin flip: checked before the choice");
            super::turn::attack_damages(s, player, n, &hit)
        }
        Effect::Counters { .. } => {
            let owner = 1 - player;
            let bench: Vec<Id> = s.state.players[owner as usize]
                .bench
                .iter()
                .map(|pk| pk.stack[0])
                .collect();
            for pokemon in bench {
                let count = picks.iter().filter(|p| **p == Pick::Card(pokemon)).count() as u32;
                place_counters(s, player, owner, pokemon, count)?;
            }
            Ok(())
        }
    }
}

/// Damage counters moved onto `onto` (by bottom card), one from each Pokémon in `moved` per
/// time it's named: for each source a `heal` of its counters, then `counters` on `onto`, as
/// the importer writes "moved n damage counters from … to …". Counters an attack moves onto an
/// opponent's Pokémon protected from its effects vanish (`place_counters`).
fn move_counters(s: &mut Session, player: Player, moved: &[Id], onto: Id) -> Result<(), EngineError> {
    let owner = owner_in_play(s, onto);
    let mut sources: Vec<Id> = Vec::new();
    for &id in moved {
        if !sources.contains(&id) {
            sources.push(id);
        }
    }
    for source in sources {
        let count = moved.iter().filter(|&&id| id == source).count() as u32;
        s.change(ChangeKind::Heal {
            pokemon: source,
            amount: count * 10,
        })?;
        place_counters(s, player, owner, onto, count)?;
    }
    Ok(())
}

fn card_pick(pick: Pick) -> Id {
    match pick {
        Pick::Card(id) => id,
        p => unreachable!("{p:?} isn't a card"),
    }
}

/// `card` from the hand onto the stack of the Pokémon whose bottom card is `onto`.
fn evolve(s: &mut Session, card: Id, onto: Id) -> Result<(), EngineError> {
    s.change(ChangeKind::Move {
        cards: vec![card],
        to: at(Zone::Stack { on: onto }),
    })
}

fn discard(s: &mut Session, cards: Vec<Id>) -> Result<(), EngineError> {
    s.change(ChangeKind::Move {
        cards,
        to: at(Zone::Discard),
    })
}

#[cfg(test)]
mod tests {
    use crate::cards::dsl::*;
    use crate::cards::testing::cards;

    fn passes(filter: Filter, print: &str) -> bool {
        filter.passes(cards().of_print(print).unwrap())
    }

    const MAKUHITA: &str = "MEG-72"; // Basic
    const HARIYAMA: &str = "MEG-73"; // Stage 1
    const ALAKAZAM: &str = "MEG-56"; // Stage 2
    const FIGHTING: &str = "MEE-14"; // Basic Energy
    const MIST: &str = "TEF-161"; // Special Energy
    const RARE_CANDY: &str = "MEG-125";

    #[test]
    fn a_stage_passes_only_pokemon_of_that_stage() {
        assert!(passes(pokemon().of_stage(Stage1), HARIYAMA));
        assert!(!passes(pokemon().of_stage(Stage1), MAKUHITA));
        assert!(!passes(pokemon().of_stage(Stage1), ALAKAZAM));
        assert!(passes(pokemon().of_stage(Stage2), ALAKAZAM));
        assert!(!passes(pokemon().of_stage(Stage2), HARIYAMA));
        assert!(passes(basic_pokemon(), MAKUHITA));
        assert!(!passes(basic_pokemon(), HARIYAMA));
    }

    #[test]
    fn an_evolution_pokemon_is_stage_1_or_stage_2() {
        assert!(passes(evolution_pokemon(), HARIYAMA));
        assert!(passes(evolution_pokemon(), ALAKAZAM));
        assert!(!passes(evolution_pokemon(), MAKUHITA));
        assert!(!passes(evolution_pokemon(), RARE_CANDY));
    }

    #[test]
    fn an_energy_card_is_basic_or_special() {
        assert!(passes(energy(), FIGHTING));
        assert!(passes(energy(), MIST));
        assert!(!passes(energy(), MAKUHITA));
        assert!(!passes(energy(), RARE_CANDY));
        assert!(!passes(basic_energy(), MIST));
    }

    #[test]
    fn on_the_bench_counts_only_benched_pokemon_with_the_name() {
        use crate::cards::testing::facing;
        const LUNATONE: &str = "MEG-74";
        const SOLROCK: &str = "MEG-75";
        // Lunatone Active, Solrock Benched.
        let s = facing(&[LUNATONE, SOLROCK], 1, &[], 0);
        let source = s.state().players[0].active.as_ref().unwrap().stack[0];
        let holds = |c: Condition| c.holds(&s, 0, source);
        assert!(holds(in_play_named("Lunatone")));
        assert!(!holds(in_play_named("Lunatone").on_bench()));
        assert!(holds(in_play_named("Solrock").on_bench()));
    }
}
