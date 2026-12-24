//! What the solver reads of each kind of effect, condition and trigger, in one place (ticket
//! cards 01). The speed-ups and line rules ask these facts instead of matching on the kinds,
//! so a new `Effect` variant needs one arm here (plus its own file in `engine/effect/`).
//!
//! A kind with no facts of its own (`Effect::Unclassified`, the test-only stand-in) gets
//! `EffectFacts::UNKNOWN`: the conservative answer to each fact. It is never harmless, makes
//! no card inert, isn't classified by the line rules, and may shuffle, draw, fill the deck or
//! take cards back from anywhere.
//!
//! Facts that depend on a card (does this search find it?) carry filters and zones, not
//! answers. `When` and `FlipCoin` carry their inner effect and `Modes` each mode's steps
//! (`Effect::inner`), and `Effect::walk` yields the facts of an effect and of every effect
//! inside it, so readers never recurse themselves: each mode reads as its own effects.
//!
//! Readers that match a whole script's shape keep their own match, as the facts can't say it:
//! - `thin::shuffle_then_draw`: an Item or Supporter that is exactly "shuffle your hand into
//!   your deck, then draw n", then perhaps "your opponent draws m" (its count and condition).
//! - `rules::plain_draw`: an Energy's attach trigger whose every step is a plain draw.
//! - `sure_outs::sure_search`: an Item that is exactly "discard n, search your deck for up to
//!   1 card, then shuffle".

use std::sync::LazyLock;

use super::describe::{At, How, On, describe};
use crate::cards::dsl::UsedFrom;
use crate::cards::{self, Ability, Script};
use crate::engine::{
    AttachFrom, BenchOf, BenchedFrom, BenchedPokemon, Condition, Count, Effect, Filter, Leaving, LeavingFrom,
    LookTo, Property, Rest, Trigger, Whose,
};
use crate::game::action::Zone;

/// Every card passes: what an unknown kind may read or take.
pub(crate) static ANY: Filter = Filter {
    all: Vec::new(),
    or: None,
};

/// Evolution Pokémon cards: what a devolve puts back into the hand.
static EVOLUTIONS: LazyLock<Filter> = LazyLock::new(cards::dsl::evolution_pokemon);

/// A discard: the player picks cards that pass `filter` from `from`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct DiscardFact<'a> {
    pub(crate) from: Zone,
    pub(crate) count: Count,
    pub(crate) filter: &'a Filter,
}

/// A search: the player picks cards that pass `filter` from `from` and puts them into `to`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SearchFact<'a> {
    pub(crate) from: Zone,
    pub(crate) to: Zone,
    pub(crate) filter: &'a Filter,
}

/// A place a card can be, for what an effect moves (the map of ways, ADR 0010).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Spot {
    Hand,
    Discard,
    /// The player's deck, as they know it (with their unknown prizes before their first look
    /// at it).
    Deck,
    /// The player's Active Spot: a Pokémon by its top card.
    Active,
    /// The player's Bench: a Pokémon by its top card.
    Bench,
    /// Attached to the player's Active.
    OnActive,
    /// Attached to one of the player's Benched Pokémon.
    OnBench,
    /// The Stadium in play.
    Stadium,
}

/// The map's places a place of the description is: none for one the map doesn't have yet
/// (`map/holes.rs` says so).
fn spots(at: At) -> &'static [Spot] {
    match at {
        At::Hand => &[Spot::Hand],
        At::Deck => &[Spot::Deck],
        At::Discard => &[Spot::Discard],
        At::Active => &[Spot::Active],
        At::Bench => &[Spot::Bench],
        At::InPlay => &[Spot::Active, Spot::Bench],
        At::Attached(On::Active) => &[Spot::OnActive],
        At::Attached(On::Benched) => &[Spot::OnBench],
        At::Attached(On::Any) => &[Spot::OnActive, Spot::OnBench],
        At::PlaceInDeck(_) | At::Prizes | At::Stack | At::Evolving(_) | At::Stadium => &[],
    }
}

/// What an effect moves (ADR 0010, "a way holds what it moves"): the player's own cards that
/// pass `cards` (a Pokémon by its top card), from one place to another. `drawn`: the cards
/// are whichever come off the deck (a draw), not chosen. `this`: the card moved is the Pokémon
/// whose Ability it is, with its attached cards.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct MoveFact<'a> {
    pub(crate) cards: &'a Filter,
    pub(crate) from: Spot,
    pub(crate) to: Spot,
    pub(crate) drawn: bool,
    pub(crate) this: bool,
}

/// What the solver reads of one effect, not counting the effects inside it (`Effect::inner`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct EffectFacts<'a> {
    /// The facts below are the kind's own; `false`: the conservative answers of an unknown kind.
    pub(crate) known: bool,
    /// A line rule reads this kind (`docs/solver.md`, "Outs", Not considered): a card with an
    /// effect no rule classifies is never played by the rules.
    pub(crate) classified: bool,
    /// Harmless for a goal in the hand (owner, 2026-12-03): it can't move a card between zones
    /// (effects on damage, switching an Active, Special Conditions and a deck shuffle alone).
    pub(crate) harmless: bool,
    /// A condition the effect reads (`When`'s, or a draw's count instead).
    pub(crate) condition: Option<&'a Condition>,
    pub(crate) discard: Option<DiscardFact<'a>>,
    pub(crate) search: Option<SearchFact<'a>>,
    /// The filter of the cards an attach picks.
    pub(crate) attach: Option<&'a Filter>,
    /// A filter it reads the player's Pokémon in play by (an attach's target, a devolve's).
    pub(crate) reads_in_play: Option<&'a Filter>,
    /// It takes cards that pass this filter from the discard pile.
    pub(crate) from_discard: Option<&'a Filter>,
    /// It takes cards in play back to the hand or the deck.
    pub(crate) returns_from_play: bool,
    /// It takes a Pokémon out of play (devolving keeps it in play).
    pub(crate) takes_from_play: bool,
    /// It puts cards in play that pass this filter back into the hand (a devolve).
    pub(crate) to_hand_from_play: Option<&'a Filter>,
    /// It puts a Pokémon into play other than into the hand, evolves one from the hand, or
    /// devolves one.
    pub(crate) changes_pokemon_in_play: bool,
    /// It shuffles the player's hand into the deck, or reads the hand's size (which tells a
    /// hand with one more card apart the same way); the hand to the deck's bottom counts.
    pub(crate) shuffles_hand: bool,
    /// It changes the opponent's hand.
    pub(crate) touches_opponents_hand: bool,
    /// It reads the hand's or the deck's size.
    pub(crate) reads_sizes: bool,
    /// It puts cards into the deck.
    pub(crate) fills_deck: bool,
    /// It may put cards into the hand or into play: a draw, a search, an attach, a devolve.
    pub(crate) moves_cards: bool,
    /// It draws cards (any card may come).
    pub(crate) draws: bool,
    /// The most cards it draws (`u32::MAX`: no most, such as "draw until").
    pub(crate) draws_most: u32,
    /// The most Energy it attaches (`u32::MAX`: no most).
    pub(crate) attaches: u32,
    /// It switches the player's own Active with one of their Benched Pokémon (Switch, Kieran's
    /// first mode): a way to the Can attack goal's Active piece.
    pub(crate) switches_your_active: bool,
    /// It evolves a Basic straight to a Stage 2 from the hand (Rare Candy): a way to the In
    /// play piece.
    pub(crate) evolves_skipping_stage_1: bool,
    /// It discards Pokémon Tools in play (Tool Scrapper): a way to turn off what a Tool turns
    /// on (Genesect's ACE Nullifier), ticket M6b 11. Its other facts stay the unknown kind's.
    pub(crate) discards_tools: bool,
}

/// Whether the effect discards Pokémon Tools in play the opponent's may be among: which ones, and how
/// many, are the engine's to say. Read from: what leaves, where it goes, whose, and whether the
/// filter, or either half of an "or", takes a Tool.
pub(crate) fn discards_tools(effect: &Effect) -> bool {
    let Effect::Leave {
        what: Leaving::Attached { filter, from, .. },
        to: Zone::Discard,
    } = effect
    else {
        return false;
    };
    let theirs = match from {
        LeavingFrom::ThisPokemon => false,
        LeavingFrom::Of(which) => which.among.whose != Some(Whose::Yours),
    };
    let mut halves = std::iter::successors(Some(filter), |half| half.or.as_deref());
    theirs && halves.any(|half| half.all.is_empty() || half.all.contains(&Property::Tool))
}

impl EffectFacts<'static> {
    /// An effect that does nothing the solver reads.
    const QUIET: EffectFacts<'static> = EffectFacts {
        known: true,
        classified: true,
        harmless: true,
        condition: None,
        discard: None,
        search: None,
        attach: None,
        reads_in_play: None,
        from_discard: None,
        returns_from_play: false,
        takes_from_play: false,
        to_hand_from_play: None,
        changes_pokemon_in_play: false,
        shuffles_hand: false,
        touches_opponents_hand: false,
        reads_sizes: false,
        fills_deck: false,
        moves_cards: false,
        draws: false,
        draws_most: 0,
        attaches: 0,
        switches_your_active: false,
        evolves_skipping_stage_1: false,
        discards_tools: false,
    };

    /// A kind no reader knows: the conservative answer to each fact.
    pub(crate) const UNKNOWN: EffectFacts<'static> = EffectFacts {
        known: false,
        classified: false,
        harmless: false,
        condition: None,
        discard: None,
        search: None,
        attach: None,
        reads_in_play: Some(&ANY),
        from_discard: Some(&ANY),
        returns_from_play: true,
        takes_from_play: true,
        to_hand_from_play: Some(&ANY),
        changes_pokemon_in_play: true,
        shuffles_hand: true,
        touches_opponents_hand: true,
        reads_sizes: true,
        fills_deck: true,
        moves_cards: true,
        draws: true,
        draws_most: u32::MAX,
        attaches: u32::MAX,
        switches_your_active: false,
        evolves_skipping_stage_1: false,
        discards_tools: false,
    };
}

impl Effect {
    /// The facts the solver reads of this effect (not of the one inside it: see `walk`).
    pub(crate) fn facts(&self) -> EffectFacts<'_> {
        let q = EffectFacts::QUIET;
        match self {
            Effect::Discard { from, count, filter } => EffectFacts {
                harmless: false,
                discard: Some(DiscardFact {
                    from: *from,
                    count: *count,
                    filter,
                }),
                ..q
            },
            // No line rule reads it: neither cards put into play nor into the deck's pool.
            Effect::Search {
                to: Zone::DeckTop, ..
            } => EffectFacts::UNKNOWN,
            // No line rule reads it: a Pokémon into play that no card of the deck or the hand is
            // chosen for.
            Effect::BenchThis => EffectFacts::UNKNOWN,
            Effect::Search {
                from,
                filter,
                count,
                to,
                ..
            } => EffectFacts {
                harmless: false,
                // Back into the deck (Sacred Ash): no rule reads it yet.
                classified: *to != Zone::Deck,
                search: Some(SearchFact {
                    from: *from,
                    to: *to,
                    filter,
                }),
                from_discard: match from {
                    Zone::Deck => None,
                    Zone::Discard => Some(filter),
                    _ => Some(&ANY),
                },
                returns_from_play: !matches!(from, Zone::Deck | Zone::Discard),
                changes_pokemon_in_play: *to != Zone::Hand,
                fills_deck: *to == Zone::Deck,
                moves_cards: true,
                attaches: if matches!(to, Zone::Attached { .. }) {
                    count.max
                } else {
                    0
                },
                ..q
            },
            // No line rule reads it: `classified` keeps them from proposing a line through it.
            Effect::Look {
                count,
                filter,
                take,
                to,
                reveal: _,
                rest,
            } => {
                let most = take.max.min(*count);
                let onto = match to {
                    LookTo::Pokemon(to) => Some(&to.filter),
                    LookTo::Zone(_) => None,
                };
                EffectFacts {
                    classified: false,
                    harmless: false,
                    moves_cards: true,
                    draws: true,
                    draws_most: most,
                    attach: onto.map(|_| filter),
                    attaches: onto.map_or(0, |_| most),
                    reads_in_play: onto,
                    reads_sizes: true,
                    fills_deck: *rest != Rest::Discarded,
                    ..q
                }
            }
            // A switch limited to some Benched Pokémon, or to an Active of a kind, isn't a way
            // to any wanted Active.
            Effect::SwitchActive {
                whose,
                filter,
                active,
            } => EffectFacts {
                switches_your_active: *whose == Whose::Yours && filter.is_any() && active.is_any(),
                ..q
            },
            Effect::ShuffleDeck
            | Effect::SpecialCondition { .. }
            | Effect::ThisTurn(_)
            | Effect::Lasting(_)
            | Effect::Modes { may: None, .. }
            | Effect::Lockout(_)
            | Effect::SelfDamage { .. }
            | Effect::AttackDamage { .. }
            | Effect::Damage { .. } => q,
            // Its Knock Out may take Prize cards; a count of the hand reads its size.
            Effect::Counters { count, .. } => EffectFacts {
                classified: false,
                harmless: false,
                moves_cards: true,
                reads_sizes: matches!(count, Some(crate::engine::DamageCount::CardsInHand(_))),
                ..q
            },
            // Its Knock Out may take Prize cards. It reads only damage counters on Pokémon in
            // play, which no line rule reads yet.
            Effect::MoveCounters { .. } => EffectFacts {
                classified: false,
                harmless: false,
                moves_cards: true,
                ..q
            },
            Effect::ShuffleHandIntoDeck { each_player } => EffectFacts {
                harmless: false,
                shuffles_hand: true,
                touches_opponents_hand: *each_player,
                fills_deck: true,
                ..q
            },
            Effect::EvolveFromDeck { filter: _ } => EffectFacts {
                harmless: false,
                changes_pokemon_in_play: true,
                moves_cards: true,
                ..q
            },
            Effect::EvolveSkippingStage1 => EffectFacts {
                harmless: false,
                changes_pokemon_in_play: true,
                evolves_skipping_stage_1: true,
                ..q
            },
            Effect::Draw {
                count,
                instead,
                each_player,
            } => EffectFacts {
                harmless: false,
                condition: instead.as_ref().map(|(c, _)| c),
                touches_opponents_hand: *each_player,
                moves_cards: true,
                draws: true,
                draws_most: instead.as_ref().map_or(*count, |(_, n)| *n.max(count)),
                ..q
            },
            Effect::When { condition, .. } => EffectFacts {
                condition: Some(condition),
                ..q
            },
            Effect::FlipCoin { .. } => q,
            // The Pokémon whose text it is leaves play, or cards attached to it do.
            Effect::Leave {
                what:
                    what @ (Leaving::Pokemon(LeavingFrom::ThisPokemon)
                    | Leaving::Attached {
                        from: LeavingFrom::ThisPokemon,
                        ..
                    }),
                to,
            } => {
                let whole = matches!(what, Leaving::Pokemon(_));
                EffectFacts {
                    harmless: false,
                    // The line rules read only a Pokémon that shuffles itself into the deck.
                    classified: whole && *to == Zone::Deck,
                    returns_from_play: *to != Zone::Discard,
                    takes_from_play: whole,
                    to_hand_from_play: (*to == Zone::Hand).then_some(&ANY),
                    moves_cards: *to == Zone::Hand,
                    fills_deck: *to == Zone::Deck,
                    ..q
                }
            }
            // Other cards leaving play: no line rule reads them, but for Tools chosen from every
            // Pokémon in play and discarded.
            Effect::Leave {
                what: Leaving::Pokemon(_) | Leaving::Attached { .. } | Leaving::Stadium,
                to: _,
            } => EffectFacts {
                discards_tools: discards_tools(self),
                ..EffectFacts::UNKNOWN
            },
            Effect::DrawUntil { .. } => EffectFacts {
                harmless: false,
                // Reads the hand's size: keeping a card changes what it draws.
                shuffles_hand: true,
                reads_sizes: true,
                moves_cards: true,
                draws: true,
                draws_most: u32::MAX,
                ..q
            },
            Effect::DrawFor { .. } => EffectFacts {
                harmless: false,
                classified: false,
                moves_cards: true,
                draws: true,
                draws_most: u32::MAX,
                ..q
            },
            // From another Pokémon it adds no Energy to those in play, but one to the Pokémon it
            // reaches (the Energy cap). No line rule reads that attach.
            Effect::Attach {
                from: AttachFrom::AnotherPokemon,
                filter: _,
                count,
                // The Pokémon it comes from is any of the player's.
                ..
            } => EffectFacts {
                harmless: false,
                classified: false,
                reads_in_play: Some(&ANY),
                moves_cards: true,
                attaches: count.max,
                ..q
            },
            Effect::Attach {
                from: AttachFrom::Zone(from),
                filter,
                count,
                to,
                different_types: _,
                to_hand,
                reveal: _,
            } => EffectFacts {
                harmless: false,
                classified: false,
                attach: Some(filter),
                // Of what it finds, some may go to the hand.
                search: (*to_hand > 0).then_some(SearchFact {
                    from: *from,
                    to: Zone::Hand,
                    filter,
                }),
                reads_in_play: Some(&to.filter),
                from_discard: match from {
                    Zone::Discard => Some(filter),
                    Zone::Deck => None,
                    _ => Some(&ANY),
                },
                returns_from_play: !matches!(from, Zone::Discard | Zone::Deck),
                moves_cards: true,
                attaches: count.max.saturating_sub(*to_hand),
                ..q
            },
            Effect::Devolve { filter } => EffectFacts {
                harmless: false,
                classified: false,
                reads_in_play: Some(filter),
                returns_from_play: true,
                to_hand_from_play: Some(&EVOLUTIONS),
                changes_pokemon_in_play: true,
                moves_cards: true,
                ..q
            },
            Effect::HandToDeckBottom { whose } => EffectFacts {
                harmless: false,
                classified: false,
                // Your own hand to the bottom of your deck works as a shuffle-in.
                shuffles_hand: *whose == Whose::Yours,
                touches_opponents_hand: *whose == Whose::Opponents,
                fills_deck: *whose == Whose::Yours,
                ..q
            },
            // The opponent's cards: read by no rule (`Search::opponents_unread`). The
            // shuffle-and-draw rule plays a card that ends with it (`thin::shuffle_then_draw`).
            Effect::OpponentDraws { .. } => EffectFacts {
                harmless: false,
                touches_opponents_hand: true,
                ..q
            },
            // A step the player may leave: the line rules don't know it (`describe.rs` reads it).
            Effect::Modes { may: Some(_), .. } | Effect::Unclassified => EffectFacts::UNKNOWN,
        }
    }

    /// What this effect moves of the player's own cards (not the effects inside it), for the map
    /// of ways: its description (`describe.rs`), in the map's places.
    pub(crate) fn moves(&self) -> Vec<MoveFact<'_>> {
        let mut out = Vec::new();
        for m in describe(self).moves {
            // The hand shuffled into the deck is one of the map's holes.
            if !m.whose.yours() || (m.from, m.to) == (At::Hand, At::Deck) {
                continue;
            }
            for &from in spots(m.from) {
                for &to in spots(m.to).iter().filter(|to| **to != from) {
                    out.push(MoveFact {
                        cards: m.cards,
                        from,
                        to,
                        drawn: m.how.by_chance(),
                        this: m.how == How::This,
                    });
                }
            }
        }
        out
    }

    /// The effects that run inside this one: `When`'s `then`, `FlipCoin`'s `heads`, each
    /// step of each of `Modes`' modes. Not those of one the player may leave: it isn't known as a whole, so
    /// nothing in it is read as if it ran.
    pub(crate) fn inner(&self) -> Vec<&Effect> {
        match self {
            Effect::When { condition: _, then } => vec![then],
            Effect::FlipCoin { heads } => heads.as_deref().into_iter().collect(),
            Effect::Modes { modes, may: None } => modes.iter().flatten().collect(),
            Effect::Modes { may: Some(_), .. } => Vec::new(),
            Effect::Discard { .. }
            | Effect::Search { .. }
            | Effect::ShuffleDeck
            | Effect::BenchThis
            | Effect::Look { .. }
            | Effect::SwitchActive { .. }
            | Effect::ShuffleHandIntoDeck { .. }
            | Effect::EvolveSkippingStage1
            | Effect::EvolveFromDeck { .. }
            | Effect::Draw { .. }
            | Effect::Leave { .. }
            | Effect::SpecialCondition { .. }
            | Effect::DrawUntil { .. }
            | Effect::Lockout(_)
            | Effect::Lasting(_)
            | Effect::DrawFor { .. }
            | Effect::Attach { .. }
            | Effect::Devolve { .. }
            | Effect::HandToDeckBottom { .. }
            | Effect::OpponentDraws { .. }
            | Effect::ThisTurn(_)
            | Effect::SelfDamage { .. }
            | Effect::AttackDamage { .. }
            | Effect::Damage { .. }
            | Effect::Counters { .. }
            | Effect::MoveCounters { .. }
            | Effect::Unclassified => Vec::new(),
        }
    }

    /// The facts of this effect, then of each effect inside it, depth first.
    pub(crate) fn walk(&self) -> impl Iterator<Item = EffectFacts<'_>> {
        let mut out = Vec::new();
        let mut stack = vec![self];
        while let Some(effect) = stack.pop() {
            out.push(effect.facts());
            stack.extend(effect.inner().into_iter().rev());
        }
        out.into_iter()
    }
}

/// An Ability's script, as the readers of scripts take it. No line rule reads one used from the hand: it is
/// read as one step nobody knows, whatever its own steps are, so that no reader takes it
/// for one used in play or for one that does nothing.
pub(crate) fn ability_script(ability: &'static Ability) -> &'static Script {
    static NOT_KNOWN: LazyLock<Script> = LazyLock::new(|| Effect::Unclassified.into());
    match ability.used_from {
        UsedFrom::InPlay => &ability.script,
        UsedFrom::Hand => &NOT_KNOWN,
    }
}

/// The facts of every effect of the script, costs then steps, each walked.
pub(crate) fn of_script(script: &Script) -> impl Iterator<Item = EffectFacts<'_>> {
    script.costs.iter().chain(&script.steps).flat_map(Effect::walk)
}

/// `of_script` of a card's script, each fact with the index of its effect among the costs
/// then steps, worked out once on this thread and kept: a card's script is static, so its
/// address names it, and its facts never change.
pub(crate) fn of_card_script(script: &'static Script) -> std::rc::Rc<[(usize, EffectFacts<'static>)]> {
    type Kept = std::collections::HashMap<usize, std::rc::Rc<[(usize, EffectFacts<'static>)]>>;
    thread_local! {
        static KEPT: std::cell::RefCell<Kept> = std::cell::RefCell::new(Kept::new());
    }
    let at = script as *const Script as usize;
    KEPT.with(|kept| {
        if let Some(facts) = kept.borrow().get(&at) {
            return facts.clone();
        }
        let facts: std::rc::Rc<[_]> = script
            .costs
            .iter()
            .chain(&script.steps)
            .enumerate()
            .flat_map(|(i, effect)| effect.walk().map(move |f| (i, f)))
            .collect();
        kept.borrow_mut().insert(at, facts.clone());
        facts
    })
}

impl Condition {
    /// The filter the condition reads the player's Pokémon in play by, if it reads any.
    pub(crate) fn in_play(&self) -> Option<&Filter> {
        match self {
            Condition::InPlay { filter, bench: _ } => Some(filter),
            Condition::PrizesRemaining { .. }
            | Condition::PrizesAtMost { .. }
            | Condition::MorePrizes
            | Condition::KnockedOutLastTurn(_)
            | Condition::SupporterPlayed(_)
            | Condition::DrewCards
            | Condition::PutAnyInDeck
            | Condition::ThisPokemonActive
            | Condition::StadiumInPlay(_)
            | Condition::OpponentsActive(_)
            | Condition::ThisPokemonHasEnergy(_)
            | Condition::Switched
            | Condition::AttachedToActive => None,
        }
    }

    /// The name it asks for, when it asks for one: all the line rules' outs read of `in_play`.
    pub(crate) fn named_in_play(&self) -> Option<&'static str> {
        self.in_play()?.all.iter().find_map(|p| match p {
            Property::Named(name) => Some(*name),
            _ => None,
        })
    }

    /// `Some(n)` when the condition holds exactly while the player has `n` Prize cards left.
    pub(crate) fn prizes_exactly(&self) -> Option<u32> {
        match *self {
            Condition::PrizesRemaining {
                whose: Whose::Yours,
                n,
            } => Some(n),
            Condition::PrizesRemaining {
                whose: Whose::Opponents,
                ..
            }
            | Condition::KnockedOutLastTurn(_)
            | Condition::SupporterPlayed(_)
            | Condition::InPlay { .. }
            | Condition::PrizesAtMost { .. }
            | Condition::MorePrizes
            | Condition::DrewCards
            | Condition::PutAnyInDeck
            | Condition::ThisPokemonActive
            | Condition::StadiumInPlay(_)
            | Condition::OpponentsActive(_)
            | Condition::ThisPokemonHasEnergy(_)
            | Condition::Switched
            | Condition::AttachedToActive => None,
        }
    }
}

impl Trigger {
    /// Whether the trigger fires only on the Pokémon being benched from the hand (one that
    /// might fire on a card moving from the hand otherwise breaks the rules that read it).
    pub(crate) fn only_benched_from_hand(&self) -> bool {
        match self {
            Trigger::PutOntoBench(on) => {
                on.which == BenchedPokemon::This && on.from == BenchedFrom::PlayedFromHand
            }
            Trigger::PlayedFromHandToEvolve => false,
        }
    }

    /// Whether playing this Pokémon from the hand onto the Bench fires it: a "put onto a
    /// Bench" trigger for this Pokémon, onto its owner's Bench (a play is always during the
    /// owner's turn, by any route the trigger takes).
    pub(crate) fn fires_on_playing_it(&self) -> bool {
        match self {
            Trigger::PutOntoBench(on) => on.which == BenchedPokemon::This && on.whose == BenchOf::Yours,
            Trigger::PlayedFromHandToEvolve => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::cards::dsl::*;

    #[test]
    fn a_choose_one_walks_each_modes_steps_as_its_own_effects() {
        // A draw in one mode and a search in the other: both are read, after the modes.
        let modes = choose_one([
            Script::from(draw(2)),
            search(Deck, pokemon(), up_to(1), Hand).then(shuffle_deck()),
        ]);
        let facts: Vec<_> = modes.walk().collect();
        assert_eq!(facts.len(), 4);
        assert!(facts[0].harmless && !facts[0].draws);
        assert!(facts[1].draws);
        assert!(facts[2].search.is_some());
        assert!(!facts.iter().all(|f| f.harmless));
    }
}
