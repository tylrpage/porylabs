//! What each word of an effect does, described once, from its own fields (ADR 0009, pillar 8):
//! the cards it moves (which, whose, from where, to where, chosen or drawn, how many), what it
//! changes that the engine judges, and what its own text reads. The forward search's relevance
//! and the map of ways' moves (`Effect::moves`) learn what a card does from here alone.
//!
//! **No catch-all.** Every match names every variant and every field, so a new word, or a new
//! field of one, doesn't compile until it is described. A value nobody has read, or that the
//! engine can't run, is **not known**, with what is missing: the part of a card that uses it (an
//! Ability, an attack, a Trainer's or Energy's text) isn't supported, so it is ignored and named
//! (pillar 6, `relevance::NotSupported`). An effect that moves and changes nothing says why, here.
//!
//! A word is described for what it does wherever it is written; when its card may play it is
//! relevance's to ask. The needs of a play (`Needs`) are only the ones an effect's own fields
//! hold; a script's conditions and a continuous effect's are read where they are.

use std::mem::Discriminant;
use std::sync::LazyLock;

use super::facts::ANY;
use crate::cards;
use crate::engine::{
    Condition, ContinuousEffect, ContinuousKind, Count, Each, Effect, Filter, ModifierKind, Restriction,
    Whose,
};
use crate::game::action::{ConditionKind, Zone};

static EVOLUTIONS: LazyLock<Filter> = LazyLock::new(cards::dsl::evolution_pokemon);
static STAGE_2S: LazyLock<Filter> =
    LazyLock::new(|| cards::dsl::pokemon().of_stage(crate::engine::Stage::Stage2));
static TOOLS: LazyLock<Filter> = LazyLock::new(cards::dsl::pokemon_tool);

/// Whose cards an effect moves, from the side of the player whose card it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Side {
    Yours,
    Opponents,
    Both,
}

impl Side {
    pub(crate) fn yours(self) -> bool {
        matches!(self, Side::Yours | Side::Both)
    }

    pub(crate) fn opponents(self) -> bool {
        matches!(self, Side::Opponents | Side::Both)
    }
}

impl From<Whose> for Side {
    fn from(whose: Whose) -> Side {
        match whose {
            Whose::Yours => Side::Yours,
            Whose::Opponents => Side::Opponents,
        }
    }
}

/// Which of a side's Pokémon a card is attached to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum On {
    Active,
    Benched,
    Any,
}

/// Where a card is, for what an effect moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum At {
    Hand,
    /// The deck, in no known order.
    Deck,
    /// A known place in the deck: its top or its bottom.
    PlaceInDeck,
    Discard,
    /// A Pokémon in the Active Spot, or on the Bench, with all its cards.
    Active,
    Bench,
    /// A Pokémon in play, wherever it is, with all its cards.
    InPlay,
    /// A card of a Pokémon's stack, not the whole Pokémon: what it evolved from, or the
    /// Evolution cards on top.
    Stack,
    /// On top of a Pokémon in play, evolving it: it loses its Special Conditions and takes the new
    /// card's Retreat Cost (`Relevance::frees_the_active`, the game's own evolving too).
    Evolving,
    Attached(On),
}

/// How the cards moved are settled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum How {
    /// The player picks them.
    Chosen,
    /// Whichever come off the deck.
    Drawn,
    /// Every one that passes.
    All,
    /// The Pokémon whose Ability it is, or its cards.
    This,
}

/// Cards of `whose` that pass `cards` moved from one place to another, `most` of them at most
/// (`u32::MAX`: no most).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Move<'a> {
    pub(crate) whose: Side,
    pub(crate) cards: &'a Filter,
    pub(crate) from: At,
    pub(crate) to: At,
    pub(crate) how: How,
    pub(crate) most: u32,
}

/// What an effect changes that the engine judges a play by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Change {
    /// A Pokémon's Retreat Cost, up or down.
    RetreatCost,
    /// An attack's cost, up or down.
    AttackCost,
    /// Pokémon lose Abilities.
    NoAbilities,
    /// ACE SPEC cards can't be played.
    NoAceSpec,
    /// The player's Active gains, loses or swaps a Special Condition that decides whether it can
    /// retreat or attack.
    SpecialConditions,
}

/// What an effect's own fields read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Needs {
    Holds(Condition),
    /// How many cards are in the player's hand.
    HandSize,
    /// How many Pokémon that side has on the Bench.
    Bench(Side),
}

/// What is missing of an effect that isn't read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct NotKnown {
    pub(crate) what: &'static str,
    /// Nothing is known of what it does: it might deal, search or shuffle. If not, what is
    /// described holds, and `what` is what it may bring besides.
    pub(crate) wholly: bool,
}

/// One effect, not counting those inside it (`Effect::inner`).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Does<'a> {
    pub(crate) moves: Vec<Move<'a>>,
    pub(crate) changes: Vec<Change>,
    pub(crate) needs: Vec<Needs>,
    pub(crate) not_known: Option<NotKnown>,
}

impl<'a> Does<'a> {
    /// Moves and changes nothing that a goal or a play of this turn is judged by, and why.
    fn nothing(_why: &'static str) -> Does<'a> {
        Does::default()
    }

    fn moves(moves: impl IntoIterator<Item = Move<'a>>) -> Does<'a> {
        Does {
            moves: moves.into_iter().collect(),
            ..Does::default()
        }
    }

    fn changes(change: Change) -> Does<'a> {
        Does {
            changes: vec![change],
            ..Does::default()
        }
    }

    fn needing(mut self, needs: impl IntoIterator<Item = Needs>) -> Does<'a> {
        self.needs.extend(needs);
        self
    }

    fn not_known(what: &'static str) -> Does<'a> {
        Does {
            not_known: Some(NotKnown { what, wholly: true }),
            ..Does::default()
        }
    }

    /// Damage counters, or a change of HP: nothing moves by the effect itself, and the rest of
    /// the part still counts.
    fn may_knock_out() -> Does<'a> {
        Does {
            not_known: Some(NotKnown {
                what: "a Knock Out it may bring, and the Prize cards taken for it",
                wholly: false,
            }),
            ..Does::default()
        }
    }
}

/// A word of an effect or a continuous effect, whatever its fields hold: what a test hides.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Word {
    Effect(Discriminant<Effect>),
    Modifier(Discriminant<ModifierKind>),
    Restriction(Discriminant<Restriction>),
}

impl Word {
    pub(crate) fn of(effect: &Effect) -> Word {
        Word::Effect(std::mem::discriminant(effect))
    }

    pub(crate) fn of_continuous(effect: &ContinuousEffect) -> Word {
        match &effect.kind {
            ContinuousKind::Modifier(m) => Word::Modifier(std::mem::discriminant(m)),
            ContinuousKind::Restriction(r) => Word::Restriction(std::mem::discriminant(r)),
        }
    }
}

const HIDDEN: &str = "a word whose description is hidden";
const MOVED_ELSEWHERE: &str = "cards moved from or to a place the engine doesn't move them for this word";

/// Reads the descriptions, as if one word had none when `hidden` (the tests').
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Reader {
    pub(crate) hidden: Option<Word>,
}

impl Reader {
    /// What the effect does, then each effect inside it, depth first.
    pub(crate) fn effect<'a>(self, effect: &'a Effect, out: &mut Vec<Does<'a>>) {
        out.push(match (self.hidden == Some(Word::of(effect)), effect) {
            (true, _) => Does::not_known(HIDDEN),
            // It is the continuous effect it holds.
            (false, Effect::ThisTurn(continuous)) => self.continuous(continuous),
            (false, _) => describe(effect),
        });
        for inner in effect.inner() {
            self.effect(inner, out);
        }
    }

    pub(crate) fn continuous(self, effect: &ContinuousEffect) -> Does<'_> {
        match self.hidden == Some(Word::of_continuous(effect)) {
            true => Does::not_known(HIDDEN),
            false => describe_continuous(effect),
        }
    }
}

/// What the effect does by itself (not the effects inside it).
pub(crate) fn describe(effect: &Effect) -> Does<'_> {
    let of = |whose: Side, cards, from, to, how, most| Move {
        whose,
        cards,
        from,
        to,
        how,
        most,
    };
    let yours = |cards, from, to, how, most| of(Side::Yours, cards, from, to, how, most);
    let draws = |most| yours(&ANY, At::Deck, At::Hand, How::Drawn, most);
    match effect {
        Effect::Discard { from, count, filter } => match from {
            Zone::Hand => Does::moves([yours(filter, At::Hand, At::Discard, chosen(*count), count.max)]),
            Zone::Deck
            | Zone::DeckTop
            | Zone::DeckBottom
            | Zone::Active
            | Zone::Bench
            | Zone::Discard
            | Zone::Prizes
            | Zone::LostZone
            | Zone::Stadium
            | Zone::Pending
            | Zone::Stack { .. }
            | Zone::Attached { .. } => Does::not_known(MOVED_ELSEWHERE),
        },
        Effect::Search {
            from,
            filter,
            count,
            to,
            // What the opponent sees: nothing the goal reads.
            reveal: _,
        } => match searched(*from, *to) {
            Some((from, to)) => Does::moves([yours(filter, from, to, chosen(*count), count.max)]),
            None => Does::not_known(MOVED_ELSEWHERE),
        },
        // The cards of a known place join the others.
        Effect::ShuffleDeck => Does::moves([yours(&ANY, At::PlaceInDeck, At::Deck, How::All, u32::MAX)]),
        Effect::SwitchActive {
            whose,
            filter,
            active,
        } => Does::moves([
            of((*whose).into(), filter, At::Bench, At::Active, How::Chosen, 1),
            of((*whose).into(), active, At::Active, At::Bench, How::All, 1),
        ]),
        Effect::ShuffleHandIntoDeck { each_player } => {
            let whose = if *each_player { Side::Both } else { Side::Yours };
            Does::moves([
                of(whose, &ANY, At::Hand, At::Deck, How::All, u32::MAX),
                of(whose, &ANY, At::PlaceInDeck, At::Deck, How::All, u32::MAX),
            ])
        }
        Effect::EvolveSkippingStage1 => {
            Does::moves([yours(&STAGE_2S, At::Hand, At::Evolving, How::Chosen, 1)])
        }
        Effect::Draw {
            count,
            instead,
            each_player,
        } => {
            let most = instead.map_or(*count, |(_, n)| n.max(*count));
            let mut moves = vec![draws(most)];
            if *each_player {
                moves.push(of(Side::Opponents, &ANY, At::Deck, At::Hand, How::Drawn, most));
            }
            Does::moves(moves).needing(instead.map(|(condition, _)| Needs::Holds(condition)))
        }
        // `then` is read on its own (`Effect::inner`).
        Effect::When { condition, then: _ } => {
            Does::nothing("it only asks a condition").needing([Needs::Holds(*condition)])
        }
        Effect::ShuffleThisPokemonIntoDeck => {
            let this = |from| yours(&ANY, from, At::Deck, How::This, u32::MAX);
            Does::moves([
                this(At::InPlay),
                this(At::Stack),
                this(At::Attached(On::Any)),
                yours(&ANY, At::PlaceInDeck, At::Deck, How::All, u32::MAX),
            ])
        }
        Effect::SpecialCondition { whose, condition } => match (whose, condition) {
            // The three replace each other: Confused in place of Asleep may retreat.
            (Whose::Yours, ConditionKind::Asleep | ConditionKind::Confused | ConditionKind::Paralyzed) => {
                Does::changes(Change::SpecialConditions)
            }
            (Whose::Yours, ConditionKind::Poisoned | ConditionKind::Burned) => {
                Does::nothing("damage between turns")
            }
            (
                Whose::Opponents,
                ConditionKind::Asleep
                | ConditionKind::Confused
                | ConditionKind::Paralyzed
                | ConditionKind::Poisoned
                | ConditionKind::Burned,
            ) => Does::nothing("no goal or play of the player's reads the opponent's Special Conditions"),
        },
        Effect::FlipCoin { heads: _ } => Does::nothing("a chance; what heads does is read on its own"),
        Effect::DrawUntil { hand_size: _ } => Does::moves([draws(u32::MAX)]).needing([Needs::HandSize]),
        Effect::DrawFor { count: _, each } => {
            let draws = Does::moves([draws(u32::MAX)]);
            match each {
                Each::Benched(whose) => draws.needing([Needs::Bench((*whose).into())]),
                // An earlier step of the same play, described there.
                Each::Discarded => draws,
            }
        }
        Effect::Attach {
            from,
            filter,
            to,
            // Which Pokémon may take it: the engine's.
            onto: _,
        } => {
            let on = match to {
                Zone::Active => On::Active,
                Zone::Bench => On::Benched,
                // The engine reads any other as "1 of your Pokémon".
                Zone::Hand
                | Zone::Deck
                | Zone::DeckTop
                | Zone::DeckBottom
                | Zone::Discard
                | Zone::Prizes
                | Zone::LostZone
                | Zone::Stadium
                | Zone::Pending
                | Zone::Stack { .. }
                | Zone::Attached { .. } => On::Any,
            };
            match from {
                Zone::Discard => Does::moves([yours(filter, At::Discard, At::Attached(on), How::Chosen, 1)]),
                Zone::Hand
                | Zone::Deck
                | Zone::DeckTop
                | Zone::DeckBottom
                | Zone::Active
                | Zone::Bench
                | Zone::Prizes
                | Zone::LostZone
                | Zone::Stadium
                | Zone::Pending
                | Zone::Stack { .. }
                | Zone::Attached { .. } => Does::not_known(MOVED_ELSEWHERE),
            }
        }
        Effect::MoveAttached { filter } => Does::moves([yours(
            filter,
            At::Attached(On::Any),
            At::Attached(On::Any),
            How::Chosen,
            1,
        )]),
        // `filter` is the Pokémon's top card: the cards moved are the Evolution cards on it, and
        // the card under them is the Pokémon in play again. It loses its Special Conditions.
        Effect::Devolve { filter: _ } => Does {
            changes: vec![Change::SpecialConditions],
            ..Does::moves([
                yours(&EVOLUTIONS, At::Stack, At::Hand, How::Chosen, u32::MAX),
                yours(&ANY, At::Stack, At::InPlay, How::Chosen, 1),
            ])
        },
        Effect::HandToDeckBottom { whose } => Does::moves([of(
            (*whose).into(),
            &ANY,
            At::Hand,
            At::PlaceInDeck,
            How::All,
            u32::MAX,
        )]),
        Effect::OpponentDraws { count } => {
            Does::moves([of(Side::Opponents, &ANY, At::Deck, At::Hand, How::Drawn, *count)])
        }
        Effect::DiscardTools { count } => Does::moves([of(
            Side::Both,
            &TOOLS,
            At::Attached(On::Any),
            At::Discard,
            chosen(*count),
            count.max,
        )]),
        Effect::Modes(_) => Does::nothing("a choice; each mode's steps are read on their own"),
        Effect::ThisTurn(continuous) => describe_continuous(continuous),
        Effect::Lockout(_) | Effect::Lasting(_) => Does::nothing("an attack's, in force during a later turn"),
        Effect::SelfDamage { amount: _ } | Effect::AttackDamage { per: _, count: _ } => {
            Does::nothing("an attack's damage, and the turn ends with the attack")
        }
        Effect::Counters {
            per: _,
            count: _,
            on: _,
        }
        | Effect::MoveCounters {
            count: _,
            from: _,
            one_source: _,
            to: _,
        } => Does::may_knock_out(),
        Effect::Unclassified => Does::not_known("a kind of effect nobody has read"),
    }
}

fn chosen(count: Count) -> How {
    match count.is_all() {
        true => How::All,
        false => How::Chosen,
    }
}

/// Where a search takes cards from and puts them, for the places the engine runs it for.
fn searched(from: Zone, to: Zone) -> Option<(At, At)> {
    let to = match to {
        Zone::Hand => At::Hand,
        Zone::Deck => At::Deck,
        Zone::Discard => At::Discard,
        Zone::Bench => At::Bench,
        Zone::DeckTop
        | Zone::DeckBottom
        | Zone::Active
        | Zone::Prizes
        | Zone::LostZone
        | Zone::Stadium
        | Zone::Pending
        | Zone::Stack { .. }
        | Zone::Attached { .. } => return None,
    };
    match (from, to) {
        (Zone::Deck, At::Hand | At::Bench | At::Discard) => Some((At::Deck, to)),
        (Zone::Discard, At::Hand | At::Deck) => Some((At::Discard, to)),
        (
            Zone::Hand
            | Zone::Deck
            | Zone::DeckTop
            | Zone::DeckBottom
            | Zone::Active
            | Zone::Bench
            | Zone::Discard
            | Zone::Prizes
            | Zone::LostZone
            | Zone::Stadium
            | Zone::Pending
            | Zone::Stack { .. }
            | Zone::Attached { .. },
            _,
        ) => None,
    }
}

/// What the continuous effect changes while it is in force. When it is, and for whom, is read
/// from its other fields where that is asked (`Relevance::lasting_needs`) or is the engine's.
fn describe_continuous(effect: &ContinuousEffect) -> Does<'_> {
    let ContinuousEffect {
        source: _,
        target: _,
        condition: _,
        holder_is: _,
        when: _,
        kind,
    } = effect;
    const DAMAGE: &str = "an attack's damage, and the turn ends with the attack";
    match kind {
        ContinuousKind::Modifier(modifier) => match modifier {
            ModifierKind::AttackCost(_) => Does::changes(Change::AttackCost),
            ModifierKind::RetreatCost(_) => Does::changes(Change::RetreatCost),
            ModifierKind::DamageDone(_)
            | ModifierKind::DamageTaken(_)
            | ModifierKind::Prevent(_)
            | ModifierKind::Weakness(_)
            | ModifierKind::Resistance(_) => Does::nothing(DAMAGE),
            // Less HP as it starts, or as more HP ends.
            ModifierKind::Hp(_) => Does::may_knock_out(),
            ModifierKind::PrizeCards(_) => {
                Does::nothing("how many Prize cards a Knock Out gives: named by what Knocks Out")
            }
            ModifierKind::SecondAttack => Does::nothing("the goal is checked before the first attack"),
        },
        ContinuousKind::Restriction(restriction) => match restriction {
            Restriction::NoAbilities { except: _ } | Restriction::NoKnockOutItselfAbilities => {
                Does::changes(Change::NoAbilities)
            }
            Restriction::NoAceSpec => Does::changes(Change::NoAceSpec),
            Restriction::NoSpecialConditions => Does::changes(Change::SpecialConditions),
        },
    }
}
