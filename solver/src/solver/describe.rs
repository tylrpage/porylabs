//! What each play needs and does, described once, from the card file's own fields (ADR 0009,
//! pillar 8). An effect: the cards it moves (which, whose, from where, to where, chosen or
//! drawn, how many), what it changes that the engine judges, and what its own text reads. A
//! play (`Play`): where its card is used from, what fires it, its limits, what must hold, and
//! its effects; the game's own actions (`GAME`: Benching, evolving, the turn's attachment, the
//! retreat, a Stadium, a Tool) are plays in the same form. The forward search's relevance
//! and the map of ways' moves (`Effect::moves`) learn what a card does from here alone.
//!
//! **No catch-all.** Every match names every variant and every field, so a new word, a new
//! condition, trigger or limit, or a new field of one, doesn't compile until it is described. A value nobody has read, or that the
//! engine can't run, is **not known**, with what is missing: the part of a card that uses it (an
//! Ability, an attack, a Trainer's or Energy's text) isn't supported, so it is ignored and named
//! (pillar 6, `relevance::NotSupported`). An effect that moves and changes nothing says why, here.
//!
//! Whether a limit is reached, and whether a Pokémon may evolve now, are the engine's to say
//! (`Limit::reached`, `Session::lift_to_evolve`).

use std::mem::Discriminant;
use std::sync::LazyLock;

use super::facts::ANY;
use crate::card_data::{Card, Cards};
use crate::cards::dsl::{AttackRules, UsedFrom};
use crate::cards::{
    self, Ability, AttachTrigger, BenchTrigger, CardDef, CardEffect, DamagedTrigger, EnergyEffect,
    PokemonEffect, Script,
};
use crate::engine::continuous::{CostChange, EarlyEvolution, Source, Target};
use crate::engine::{
    AttachAmong, AttachFrom, AttachTo, BenchOf, BenchedFrom, BenchedPokemon, Condition, ContinuousEffect,
    ContinuousKind, Count, Each, Effect, Filter, InPlay, Leaving, LeavingFrom, Lifts, LookTo, ModifierKind,
    Pokemons, Property, PutOntoBench, Rest, Restriction, Role, Session, Share, Trigger, WhichPokemon, Whose,
    skips_stage_1,
};
use crate::game::action::{ConditionKind, Zone};
use crate::game::queries::{
    ability_named_used_this_turn, energy_attached_this_turn, going_firsts_first_turn, retreated_this_turn,
    stadium_played_this_turn, stadium_used_this_turn, supporter_played_this_turn,
};
use crate::game::{Id, Player};

fn with(property: Property) -> Filter {
    Filter {
        all: vec![property],
        or: None,
    }
}

static POKEMON: LazyLock<Filter> = LazyLock::new(cards::dsl::pokemon);
static BASICS: LazyLock<Filter> = LazyLock::new(cards::dsl::basic_pokemon);
static ENERGIES: LazyLock<Filter> = LazyLock::new(|| with(Property::Energy));
static STADIUMS: LazyLock<Filter> = LazyLock::new(|| with(Property::Stadium));
static EVOLUTIONS: LazyLock<Filter> = LazyLock::new(cards::dsl::evolution_pokemon);
static STAGE_2S: LazyLock<Filter> =
    LazyLock::new(|| cards::dsl::pokemon().of_stage(crate::engine::Stage::Stage2));
static TOOLS: LazyLock<Filter> = LazyLock::new(cards::dsl::pokemon_tool);

/// How many units an Energy provides on a Pokémon with this top card, the engine's answer: what it
/// pays of a Retreat Cost there.
pub(super) fn units_on(energy: &Card, holder: &Card) -> u32 {
    cards::energy_provided(energy, holder).len() as u32
}

/// How much an Energy counts for Energy of these types on a Pokémon with this top card, the engine's
/// answer: the one count of it (`cards::energy_counted`).
pub(super) fn counted_on(types: &[String], energy: &Card, holder: &Card) -> u32 {
    cards::energy_counted(types, energy, holder)
}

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
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum On {
    Active,
    Benched,
    Any,
}

/// Which Pokémon a card may be put on to evolve it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Onto {
    /// The one it says it evolves from.
    EvolvesFrom,
    /// The one it says it evolves from, whenever it came into play, evolved or devolved: a text
    /// the timing rule doesn't bind.
    EvolvesFromAnyTurn,
    /// A Basic Pokémon two stages below it.
    SkippingStage1,
}

impl Onto {
    /// Whether `card` may be put on a Pokémon of this name.
    pub(crate) fn takes(self, cards: &Cards, card: &Card, name: &str) -> bool {
        match self {
            Onto::EvolvesFrom | Onto::EvolvesFromAnyTurn => card.evolves_from.as_deref() == Some(name),
            Onto::SkippingStage1 => skips_stage_1(cards, card, name),
        }
    }
}

/// Which known places of the deck.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum End {
    Top,
    Bottom,
    Either,
}

/// Where a card is, for what an effect moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum At {
    Hand,
    /// The deck, in no known order.
    Deck,
    /// A known place in the deck.
    PlaceInDeck(End),
    Discard,
    /// The player's Prize cards. No word's description takes cards from there yet; one that does says
    /// so here, and the bound and relevance read it.
    Prizes,
    /// A Pokémon in the Active Spot, or on the Bench, with all its cards.
    Active,
    Bench,
    /// A Pokémon in play, wherever it is, with all its cards.
    InPlay,
    /// A card of a Pokémon's stack, not the whole Pokémon: what it evolved from, or the
    /// Evolution cards on top.
    Stack,
    /// On top of a Pokémon in play, evolving it: what that does for a retreat is the engine's
    /// (`Relevance::frees_the_active`, the game's own evolving too).
    /// Only a Pokémon the engine lets evolve now (`Relevance::evolves_from`).
    Evolving(Onto),
    Attached(On),
    /// The Stadium in play.
    Stadium,
}

/// How the cards moved are settled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum How {
    /// The player picks them.
    Chosen,
    /// Whichever come off the deck.
    Drawn,
    /// The player picks them among those that come off the deck: a look at its top cards.
    Found,
    /// Every one that passes.
    All,
    /// The Pokémon whose Ability it is, or its cards; of one used from the hand, that card alone.
    This,
}

impl How {
    /// Whether which cards move is a chance step's to say, wholly or before the player picks.
    pub(crate) fn by_chance(self) -> bool {
        matches!(self, How::Drawn | How::Found)
    }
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
    /// A Pokémon's Retreat Cost, down.
    RetreatLess,
    /// A Pokémon's Retreat Cost, up.
    RetreatMore,
    /// An attack's cost, up or down.
    AttackCost,
    /// Pokémon lose Abilities.
    NoAbilities,
    /// ACE SPEC cards can't be played.
    NoAceSpec,
    /// A Pokémon may evolve when the timing rule says it can't: which, and into which, is in
    /// `Lasting::evolves`.
    EvolveEarly,
    /// The player's Active gains, loses or swaps a Special Condition that decides whether it can
    /// retreat or attack.
    SpecialConditions,
}

/// A fact of the board or the turn that a play, a lasting effect or an effect's own text reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Needs<'a> {
    /// The Stadium of this name in play.
    Stadium(&'static str),
    /// The opponent's Active Pokémon passes.
    TheirActive(&'a Filter),
    /// The Pokémon whose text it is, or the one it is attached to, is in the Active Spot.
    ThisActive,
    /// That Pokémon has a card that passes attached (of which type an Energy is: the engine's).
    ThisHas(&'a Filter),
    /// A Pokémon of the player's that passes is in play, on the Bench if `bench`: one a condition
    /// asks for, the one whose text it is or that it is attached to, or one the text acts on.
    /// `most`: how many of them the text can do something with (`u32::MAX`: every one).
    Passing {
        filter: &'a Filter,
        bench: bool,
        most: u32,
    },
    /// How many cards are in the player's hand.
    HandSize,
    /// How many Pokémon that side has on the Bench.
    Bench(Side),
    /// Free room there: a Bench spot, or a Pokémon that can take another Tool.
    Room(At),
    /// What this change decides lets the player: a Retreat Cost they can pay.
    Judged(Change),
    /// Only a Knock Out changes it during a turn: named by what may Knock Out (`NotKnown`).
    Prizes,
    /// Nothing changes it during a turn, and the engine says whether it holds
    /// (`Condition::fixed_for_the_turn`).
    Fixed(&'a Condition),
    /// An earlier step of the same play moved a card this way (`None`: from anywhere).
    Earlier(Option<At>, At),
}

/// How often a play may be made, or a rule that stops it for the whole turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Limit {
    /// One Supporter a turn.
    Supporter,
    /// Not on the turn of the player going first.
    NotTurn1,
    /// No Item cards, by the opponent's last attack.
    ItemsLockedOut,
    /// One Energy from the hand a turn.
    Attachment,
    /// One Stadium card a turn.
    StadiumCard,
    /// The Stadium in play, once a turn.
    StadiumUse,
    Retreat,
    /// Each Pokémon, once a turn: one that comes into play has its own.
    EachPokemon,
    /// One Ability a turn with this in its name.
    Named(&'static str),
}

impl Limit {
    /// Whether it counts for each Pokémon on its own.
    pub(crate) fn each_pokemon(self) -> bool {
        self == Limit::EachPokemon
    }

    /// Whether the player can't make such a play again this turn, as the engine's queries say.
    /// A limit for each Pokémon is never reached for all of them.
    pub(crate) fn reached(self, s: &Session, player: Player) -> bool {
        let (state, cards) = (s.state(), s.card_data());
        match self {
            // One being played counts.
            Limit::Supporter => {
                supporter_played_this_turn(state, cards, player)
                    || super::inert::playing_a_supporter(s, player)
            }
            Limit::NotTurn1 => going_firsts_first_turn(state),
            Limit::ItemsLockedOut => s.lockouts(player).items,
            Limit::Attachment => energy_attached_this_turn(state, player),
            Limit::StadiumCard => stadium_played_this_turn(state, cards, player),
            // Of the one in play: another put there has its own use.
            Limit::StadiumUse => {
                let used = |&id: &Id| stadium_used_this_turn(state, player, id);
                state.stadium.iter().any(used) && Limit::StadiumCard.reached(s, player)
            }
            Limit::Retreat => retreated_this_turn(state, player),
            Limit::EachPokemon => false,
            Limit::Named(part) => ability_named_used_this_turn(state, cards, player, part),
        }
    }
}

/// What makes a play run by itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Fires<'a> {
    /// The card whose text it is moves there (`from`: only from there).
    Moved { from: Option<At>, to: At },
    /// A Pokémon that passes is put onto a Bench while the card is in play.
    Benched(&'a Filter),
}

/// A play: a card's text the player may run, or an action of the game.
#[derive(Clone, Debug)]
pub(crate) struct Play<'a> {
    /// Where the card is used from. An action of the game: the hand, or in play.
    pub(crate) at: At,
    /// `None`: the player plays it.
    pub(crate) fires: Option<Fires<'a>>,
    /// Making it takes its card from the hand, whatever its steps move: a Trainer card is played, an
    /// Ability used from there leaves its card where it is.
    pub(crate) spends_its_card: bool,
    pub(crate) limits: Vec<Limit>,
    /// What must hold to play it.
    pub(crate) needs: Vec<Needs<'a>>,
    /// What it does: first its costs and the steps that run whatever the player picks, as one, then each
    /// option of each choice in it, after the steps it is offered in. What a step's own text reads is in
    /// its `does.needs`: the play can be made without it.
    pub(crate) steps: Vec<Steps<'a>>,
    /// Each way through its choices: the steps, by their place in `steps`, that run together.
    pub(crate) ways: Vec<Vec<usize>>,
}

/// Steps of a play that run together: those of the play itself, or of one option of a choice in it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Steps<'a> {
    pub(crate) does: Does<'a>,
    /// `None`: they run whatever the player picks.
    pub(crate) option: Option<OptionOf>,
}

/// The choice that steps are one option of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct OptionOf {
    /// The steps the choice is one of, by their place in `Play::steps`.
    pub(crate) within: usize,
    /// Which choice: the same for all its options.
    pub(crate) choice: usize,
    /// The player has to take one of its options, if any is offered.
    pub(crate) must: bool,
}

/// Each way through the choices in the steps at `at`: with one option of each, or with none of one that may be
/// left.
fn ways(steps: &[Steps], at: usize) -> Vec<Vec<usize>> {
    let mut out = vec![vec![at]];
    let options = || steps.iter().enumerate().filter_map(|(i, s)| Some((i, s.option?)));
    let mut choices: Vec<OptionOf> = Vec::new();
    for (_, option) in options().filter(|(_, option)| option.within == at) {
        if !choices.contains(&option) {
            choices.push(option);
        }
    }
    for choice in choices {
        let of_it = options().filter(|(_, option)| *option == choice);
        let mut ways_on: Vec<Vec<usize>> = of_it.flat_map(|(i, _)| ways(steps, i)).collect();
        ways_on.extend((!choice.must).then(Vec::new));
        let each = out.iter();
        out = each
            .flat_map(|way| ways_on.iter().map(|on| [&way[..], on].concat()))
            .collect();
    }
    out
}

impl<'a> Play<'a> {
    /// The steps that run, or that the player may have to choose, once the play is made: all but those of a
    /// choice they may leave.
    pub(crate) fn cant_be_left(&self) -> impl Iterator<Item = &Steps<'a>> {
        let kept = |at: usize| {
            let mut above = std::iter::successors(Some(at), |&at| Some(self.steps[at].option?.within));
            above.all(|at| self.steps[at].option.is_none_or(|option| option.must))
        };
        self.steps
            .iter()
            .enumerate()
            .filter_map(move |(at, steps)| kept(at).then_some(steps))
    }

    /// All it may move, whichever options are taken.
    pub(crate) fn moves(&self) -> impl Iterator<Item = &Move<'a>> {
        self.steps.iter().flat_map(|steps| &steps.does.moves)
    }

    /// What isn't known of it, of an option too: the one that says least of it.
    pub(crate) fn not_known(&self) -> Option<NotKnown> {
        self.steps
            .iter()
            .fold(None, |least, steps| says_least(least, steps.does.not_known))
    }

    /// Whether it moves or changes anything.
    pub(crate) fn acts(&self) -> bool {
        self.moves().next().is_some() || self.steps.iter().any(|steps| !steps.does.changes.is_empty())
    }

    /// Whether it watches a Bench: it runs on another card's play.
    pub(crate) fn watches(&self) -> bool {
        matches!(self.fires, Some(Fires::Benched(_)))
    }

    /// What isn't known of a play that watches a Bench: what it moves and changes isn't read as a
    /// gain of the play that sets it off.
    pub(crate) fn watching_not_known(&self) -> Option<NotKnown> {
        (self.watches() && self.acts()).then_some(NotKnown {
            what: "what it does each time a Pokémon is put onto a Bench",
            wholly: false,
            knocks_out: KnocksOut::Any,
        })
    }
}

/// A continuous effect: where its card has to be for it to be in force, what it changes and for
/// whom, and what must hold.
#[derive(Clone, Debug)]
pub(crate) struct Lasting<'a> {
    pub(crate) at: At,
    pub(crate) changes: Vec<Change>,
    pub(crate) not_known: Option<NotKnown>,
    /// Why, when it changes nothing (`Does::why`).
    pub(crate) why: Option<&'static str>,
    pub(crate) needs: Vec<Needs<'a>>,
    /// The evolutions it lets happen early.
    pub(crate) evolves: Option<Early<'a>>,
    /// It is for the opponent's Active, whichever it is.
    pub(crate) on_their_active: bool,
    /// It is an attack's own cost text: a part of the card apart from its Ability.
    pub(crate) own_attack: bool,
}

/// The evolutions a continuous effect lets happen when the timing rule says no.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Early<'a> {
    /// Only the Pokémon whose text it is, or the one it is attached to.
    pub(crate) this: bool,
    /// The Pokémon that evolves, and the card it evolves into.
    pub(crate) from: &'a Filter,
    pub(crate) into: &'a Filter,
    pub(crate) lifts: Lifts,
}

/// A card file's text as described.
#[derive(Clone, Debug, Default)]
pub(crate) struct CardText<'a> {
    pub(crate) plays: Vec<Play<'a>>,
    pub(crate) lasting: Vec<Lasting<'a>>,
    /// What isn't known of the parts that never run before this turn's goal is checked: each
    /// attack by its name, and a trigger on the opponent's
    /// damage.
    pub(crate) later: Vec<(Option<&'static str>, NotKnown)>,
    /// What isn't known of an attack's own cost text, by the attack: whether it can be used may be
    /// this turn's goal.
    pub(crate) attack_costs: Vec<(&'static str, NotKnown)>,
}

/// What is missing of an effect that isn't read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct NotKnown {
    pub(crate) what: &'static str,
    /// Nothing is known of what it does: it might deal, search or shuffle. If not, what is
    /// described holds, and `what` is what it may bring besides.
    pub(crate) wholly: bool,
    pub(crate) knocks_out: KnocksOut,
}

/// Which Pokémon a Knock Out an effect may bring is of, the fewest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum KnocksOut {
    /// One with damage counters that the effect takes cards off: it has the HP of the card under them.
    HurtDevolved,
    /// One with damage counters: its HP changes, and the effect places none.
    Hurt,
    Any,
}

/// One effect, not counting those inside it (`Effect::inner`).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Does<'a> {
    pub(crate) moves: Vec<Move<'a>>,
    pub(crate) changes: Vec<Change>,
    pub(crate) needs: Vec<Needs<'a>>,
    pub(crate) not_known: Option<NotKnown>,
    /// Why it moves and changes nothing, when it is known not to: for the list of how every word
    /// is read (`tests/words.rs`).
    pub(crate) why: Option<&'static str>,
}

impl<'a> Does<'a> {
    /// Moves and changes nothing that a goal or a play of this turn is judged by, and why.
    fn nothing(why: &'static str) -> Does<'a> {
        Does {
            why: Some(why),
            ..Does::default()
        }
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

    /// What another effect that runs with it does too.
    fn add(&mut self, other: Does<'a>) {
        self.moves.extend(other.moves);
        self.changes.extend(other.changes);
        self.needs.extend(other.needs);
        self.not_known = says_least(self.not_known, other.not_known);
    }

    fn needing(mut self, needs: impl IntoIterator<Item = Needs<'a>>) -> Does<'a> {
        self.needs.extend(needs);
        self
    }

    fn not_known(what: &'static str) -> Does<'a> {
        Does {
            not_known: Some(NotKnown {
                what,
                wholly: true,
                knocks_out: KnocksOut::Any,
            }),
            ..Does::default()
        }
    }

    /// Damage counters, or a change of HP (`knocks_out` says of which Pokémon): what is described holds, and the rest of the
    /// part still counts.
    fn may_knock_out(self, knocks_out: KnocksOut) -> Does<'a> {
        Does {
            not_known: Some(NotKnown {
                what: "a Knock Out it may bring, and the Prize cards taken for it",
                wholly: false,
                knocks_out,
            }),
            ..self
        }
    }
}

/// Of what isn't known of two effects, the one that says least; the first of two alike.
fn says_least(a: Option<NotKnown>, b: Option<NotKnown>) -> Option<NotKnown> {
    let key = |n: &NotKnown| (n.wholly, n.knocks_out);
    match (&a, &b) {
        (Some(first), Some(other)) if key(other) > key(first) => b,
        (Some(_), _) => a,
        (None, _) => b,
    }
}

/// A word of an effect or a continuous effect, whatever its fields hold: what a test hides. An attach
/// is a word for each kind of place it takes from, a look that attaches among them, as each is described
/// on its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Word {
    Effect(Discriminant<Effect>, Option<TakesFrom>),
    Modifier(Discriminant<ModifierKind>),
    Restriction(Discriminant<Restriction>),
    Condition(Discriminant<Condition>),
    /// "When you attach this card from your hand to a … Pokémon": which Pokémon.
    AttachedTo,
}

/// The kinds of place an attach takes from: a search of the deck, a look at its top, cards seen, another
/// Pokémon.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum TakesFrom {
    Deck,
    TopOfDeck,
    Pile,
    Pokemon,
}

impl Word {
    pub(crate) fn of(effect: &Effect) -> Word {
        let from = match effect {
            Effect::Attach {
                from: AttachFrom::Zone(Zone::Deck),
                ..
            } => Some(TakesFrom::Deck),
            Effect::Attach {
                from: AttachFrom::Zone(_),
                ..
            } => Some(TakesFrom::Pile),
            Effect::Attach {
                from: AttachFrom::AnotherPokemon,
                ..
            } => Some(TakesFrom::Pokemon),
            Effect::Look {
                to: LookTo::Pokemon(_),
                ..
            } => Some(TakesFrom::TopOfDeck),
            _ => None,
        };
        Word::Effect(std::mem::discriminant(effect), from)
    }

    pub(crate) fn of_condition(condition: &Condition) -> Word {
        Word::Condition(std::mem::discriminant(condition))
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

/// One move, change or need of a word's description: what a test leaves out on its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Part<'a> {
    Move(Move<'a>),
    Change(Change),
    Need(Needs<'a>),
}

/// Reads the descriptions, as if one word had none when `hidden` (the tests').
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Reader {
    pub(crate) hidden: Option<Word>,
    /// As if the words' descriptions didn't have these parts, written out in full (`Part`'s `Debug`).
    #[cfg(test)]
    pub(crate) without: &'static [(Word, &'static str)],
    /// As if this word took any card from the prizes into the hand, which no word does yet.
    #[cfg(test)]
    pub(crate) from_prizes: Option<Word>,
}

#[cfg(test)]
#[path = "tests/words.rs"]
mod words;

#[cfg(test)]
thread_local! {
    /// Every part read since a test put a list here: its word, written out in full, and its kind.
    pub(crate) static PARTS_READ: std::cell::RefCell<Option<Vec<(Word, String, String)>>> =
        const { std::cell::RefCell::new(None) };
}

impl Reader {
    /// Whether the word's description has this part: always, but for the one a test leaves out. Every
    /// part of every description is asked here.
    #[cfg(not(test))]
    fn says(self, _: Word, _: Part) -> bool {
        true
    }

    #[cfg(test)]
    fn says(self, word: Word, part: Part) -> bool {
        PARTS_READ.with_borrow_mut(|read| {
            if let Some(read) = read {
                read.push((word, format!("{part:?}"), words::kind_of(&part)));
            }
        });
        let mut without = self.without.iter();
        !without.any(|(of, without)| *of == word && format!("{part:?}") == *without)
    }

    /// The parts of the effect's own description, written out in full.
    #[cfg(test)]
    pub(crate) fn own_parts(self, effect: &Effect) -> Vec<String> {
        let does = describe(effect);
        let moves = does.moves.into_iter().map(Part::Move);
        let changes = does.changes.into_iter().map(Part::Change);
        let needs = does.needs.into_iter().chain(cost_in_play(effect)).map(Part::Need);
        moves
            .chain(changes)
            .chain(needs)
            .map(|part| format!("{part:?}"))
            .collect()
    }

    /// What the effect moves by itself.
    pub(crate) fn moves(self, effect: &Effect) -> Vec<Move<'_>> {
        self.said(Word::of(effect), describe(effect)).moves
    }

    /// What the word's description says of it, part by part.
    fn said<'a>(self, word: Word, mut does: Does<'a>) -> Does<'a> {
        does.moves.retain(|m| self.says(word, Part::Move(*m)));
        does.changes.retain(|c| self.says(word, Part::Change(*c)));
        does.needs.retain(|n| self.says(word, Part::Need(*n)));
        does
    }

    /// What the effect does by itself, not counting the effects inside it.
    pub(crate) fn own<'a>(self, effect: &'a Effect) -> Does<'a> {
        let word = Word::of(effect);
        match (self.hidden == Some(word), effect) {
            (true, _) => Does::not_known(HIDDEN),
            // It is the continuous effect it holds, in force from here on for the player.
            (false, Effect::ThisTurn(continuous)) => {
                let lasting = self.continuous(continuous);
                // Read of cards that stay in play only.
                let early = lasting.evolves.map(|_| NotKnown {
                    what: "a Pokémon that may evolve early for the rest of a turn",
                    wholly: true,
                    knocks_out: KnocksOut::Any,
                });
                Does {
                    changes: lasting.changes,
                    needs: lasting.needs,
                    not_known: lasting.not_known.or(early),
                    why: lasting.why,
                    ..Does::default()
                }
            }
            (false, _) => self.reading(read_by(effect), self.said(word, describe(effect))),
        }
    }

    /// Effects that run together, with each option of each choice in them on its own (`Play::steps`).
    pub(crate) fn steps<'a>(self, effects: impl IntoIterator<Item = &'a Effect>) -> Vec<Steps<'a>> {
        let mut out = vec![Steps::default()];
        for effect in effects {
            self.add(effect, 0, &mut out);
        }
        out
    }

    /// Adds what the effect does, and each effect inside it, to the steps at `at`.
    fn add<'a>(self, effect: &'a Effect, at: usize, out: &mut Vec<Steps<'a>>) {
        out[at].does.add(self.own(effect));
        #[cfg(test)]
        if self.from_prizes == Some(Word::of(effect)) {
            out[at].does.moves.push(Move {
                whose: Side::Yours,
                cards: &ANY,
                from: At::Prizes,
                to: At::Hand,
                how: How::Chosen,
                most: 1,
            });
        }
        let Effect::Modes { modes, may } = effect else {
            for inner in effect.inner() {
                self.add(inner, at, out);
            }
            return;
        };
        let choice = out.len();
        for mode in modes {
            let option = out.len();
            out.push(Steps {
                // It is offered only when the step the text makes optional can be done.
                does: Does::default().needing(may.and_then(|step| self.paid_in_play(&mode[step]))),
                option: Some(OptionOf {
                    within: at,
                    choice,
                    must: may.is_none(),
                }),
            });
            for effect in mode {
                self.add(effect, option, out);
            }
        }
    }

    /// What a cost paid in play has to have there; one in the hand is among the moves.
    fn paid_in_play(self, cost: &Effect) -> Option<Needs<'_>> {
        cost_in_play(cost).filter(|need| self.says(Word::of(cost), Part::Need(*need)))
    }

    /// What must hold for the condition to.
    fn condition<'a>(self, condition: &'a Condition) -> Result<Needs<'a>, NotKnown> {
        if self.hidden == Some(Word::of_condition(condition)) {
            return Err(NotKnown {
                what: HIDDEN,
                wholly: true,
                knocks_out: KnocksOut::Any,
            });
        }
        Ok(match condition {
            Condition::PrizesRemaining { whose: _, n: _ }
            | Condition::PrizesAtMost { whose: _, n: _ }
            | Condition::MorePrizes => Needs::Prizes,
            Condition::KnockedOutLastTurn(_) => Needs::Fixed(condition),
            // A Supporter played on the way makes it so, which nothing here walks back to yet.
            Condition::SupporterPlayed(_) => {
                return Err(NotKnown {
                    what: "which Supporter the player has played this turn",
                    wholly: true,
                    knocks_out: KnocksOut::Any,
                });
            }
            Condition::DrewCards => Needs::Earlier(Some(At::Deck), At::Hand),
            Condition::PutAnyInDeck => Needs::Earlier(Some(At::Hand), At::PlaceInDeck(End::Either)),
            Condition::Switched => Needs::Earlier(Some(At::Bench), At::Active),
            // From wherever the step before took it.
            Condition::AttachedToActive => Needs::Earlier(None, At::Attached(On::Active)),
            Condition::InPlay { filter, bench } => Needs::Passing {
                filter,
                bench: *bench,
                most: 1,
            },
            Condition::StadiumInPlay(name) => Needs::Stadium(name),
            Condition::OpponentsActive(filter) => Needs::TheirActive(filter),
            Condition::ThisPokemonActive => Needs::ThisActive,
            Condition::ThisPokemonHasEnergy(_) => Needs::ThisHas(&ENERGIES),
        })
    }

    /// The condition's need: none when a test leaves it out.
    fn asks<'a>(self, condition: &'a Condition) -> Result<Option<Needs<'a>>, NotKnown> {
        let needs = self.condition(condition)?;
        let said = self.says(Word::of_condition(condition), Part::Need(needs));
        Ok(said.then_some(needs))
    }

    /// `does`, whose text reads the condition: not known when the condition isn't.
    fn reading<'a>(self, condition: Option<&'a Condition>, does: Does<'a>) -> Does<'a> {
        match condition.map(|c| self.asks(c)) {
            None => does,
            Some(Ok(needs)) => does.needing(needs),
            Some(Err(not_known)) => Does {
                not_known: Some(not_known),
                ..does
            },
        }
    }

    pub(crate) fn continuous(self, effect: &ContinuousEffect) -> Lasting<'_> {
        let ContinuousEffect {
            source,
            target: Target { role, filter, is },
            condition,
            holder_is,
            when,
            kind,
        } = effect;
        let state = |is: InPlay| match is {
            InPlay::Active => Needs::ThisActive,
            InPlay::ToolAttached => Needs::ThisHas(&TOOLS),
            InPlay::EnergyAttached => Needs::ThisHas(&ENERGIES),
        };
        let mut needs: Vec<Needs> = holder_is.iter().chain(is).copied().map(state).collect();
        needs.extend(condition.as_ref().map(passing));
        // One of the player's own that it changes; the opponent's they can't put into play.
        let (own, on_their_active) = match role {
            Role::Holder | Role::YourPokemon | Role::YourBenched | Role::EachPokemonInPlay => (true, false),
            Role::OpponentsActive => (false, true),
            Role::Opponent => (false, false),
        };
        let early = match kind {
            ContinuousKind::Modifier(ModifierKind::EvolveEarly(EarlyEvolution { into, lifts })) if own => {
                Some(Early {
                    this: *role == Role::Holder,
                    from: filter.as_ref().unwrap_or(&ANY),
                    into: into.as_ref().unwrap_or(&ANY),
                    lifts: *lifts,
                })
            }
            _ => None,
        };
        match role {
            Role::YourBenched => needs.push(Needs::Passing {
                filter: filter.as_ref().unwrap_or(&ANY),
                bench: true,
                most: 1,
            }),
            // Which Pokémon it is for is in `evolves`.
            _ if early.is_some() => {}
            _ => needs.extend(filter.as_ref().filter(|_| own).map(passing)),
        }
        let word = Word::of_continuous(effect);
        needs.retain(|n| self.says(word, Part::Need(*n)));
        let does = match self.hidden == Some(word) {
            true => Does::not_known(HIDDEN),
            false => {
                let theirs = matches!(kind, ContinuousKind::Modifier(ModifierKind::EvolveEarly(_))) && !own;
                let changed = match theirs {
                    true => Does::nothing("the opponent's Pokémon don't evolve during your turn"),
                    false => changed(kind),
                };
                self.reading(when.as_ref(), self.said(word, changed))
            }
        };
        let early = early.filter(|_| does.changes.contains(&Change::EvolveEarly) || self.hidden.is_some());
        needs.extend(does.needs);
        Lasting {
            at: match source {
                Source::Attached => At::Attached(On::Any),
                Source::Ability => At::InPlay,
                Source::Stadium => At::Stadium,
                // As the attack, or the card played, runs.
                Source::Attack(_) | Source::LeftByAttack => At::Active,
                Source::ThisTurn => At::Hand,
            },
            changes: does.changes,
            not_known: does.not_known,
            why: does.why,
            needs,
            evolves: early,
            on_their_active,
            own_attack: matches!(source, Source::Attack(_)),
        }
    }

    /// A script as a play of a card used from `at`.
    fn play<'a>(self, at: At, script: &'a Script) -> Play<'a> {
        let Script {
            conditions,
            costs,
            steps,
            rules:
                AttackRules {
                    unless,
                    // How an attack's damage is worked out.
                    no_weakness_or_resistance: _,
                    no_effects_on_defending: _,
                },
            // A Supporter's own (`card`): no other play is stopped on turn 1.
            first_turn_going_first: _,
        } = script;
        let mut steps = self.steps(costs.iter().chain(steps));
        let mut needs: Vec<Needs> = costs.iter().filter_map(|c| self.paid_in_play(c)).collect();
        let mut missing = None;
        for condition in conditions.iter().chain(unless) {
            match self.asks(condition) {
                Ok(need) => needs.extend(need),
                Err(not_known) => missing = says_least(missing, Some(not_known)),
            }
        }
        steps[0].does.not_known = says_least(missing, steps[0].does.not_known);
        Play {
            at,
            fires: None,
            spends_its_card: false,
            limits: Vec::new(),
            needs,
            ways: ways(&steps, 0),
            steps,
        }
    }

    /// A card file's text: every play it gives, and every continuous effect.
    pub(crate) fn card(self, def: &'static CardDef) -> CardText<'static> {
        let CardDef {
            name: _,
            print: _,
            review: _,
            effect,
            continuous,
            when_damaged,
            stadium_use,
            when_benched,
        } = def;
        let mut out = CardText::default();
        match effect {
            CardEffect::Item(script) => out.plays.push(Play {
                spends_its_card: true,
                limits: vec![Limit::ItemsLockedOut],
                ..self.play(At::Hand, script)
            }),
            CardEffect::Supporter(script) => {
                let mut limits = vec![Limit::Supporter];
                limits.extend((!script.first_turn_going_first).then_some(Limit::NotTurn1));
                out.plays.push(Play {
                    spends_its_card: true,
                    limits,
                    ..self.play(At::Hand, script)
                });
            }
            CardEffect::Pokemon(PokemonEffect { ability, attacks }) => {
                out.plays.extend(ability.as_ref().map(|a| self.ability(a)));
                for (name, script) in attacks {
                    let not_known = self.play(At::Active, script).not_known();
                    out.later.extend(not_known.map(|n| (Some(*name), n)));
                }
            }
            CardEffect::Energy(EnergyEffect {
                // How it pays a cost: the engine's.
                provides: _,
                on_attach,
            }) => {
                let play = |AttachTrigger { onto, script }: &'static AttachTrigger| {
                    let mut play = self.play(At::Attached(On::Any), script);
                    let onto = onto.as_ref().map(passing);
                    play.needs
                        .extend(onto.filter(|n| self.says(Word::AttachedTo, Part::Need(*n))));
                    Play {
                        fires: Some(Fires::Moved {
                            from: Some(At::Hand),
                            to: At::Attached(On::Any),
                        }),
                        ..play
                    }
                };
                out.plays.extend(on_attach.as_ref().map(play));
            }
            // Attached or in play by an action of the game (`GAME`); what it does is below.
            CardEffect::Tool | CardEffect::Stadium => {}
        }
        out.plays.extend(stadium_use.as_ref().map(|script| Play {
            limits: vec![Limit::StadiumUse],
            ..self.play(At::Stadium, script)
        }));
        out.plays
            .extend(when_benched.as_ref().map(|BenchTrigger { on, script }| Play {
                fires: Some(put_onto_bench(on)),
                ..self.play(At::Stadium, script)
            }));
        for effect in continuous {
            let lasting = self.continuous(effect);
            match (effect.source, lasting.not_known) {
                (Source::Attack(name), Some(not_known)) => out.attack_costs.push((name, not_known)),
                // An attack's own cost counts before it is used: whether it can be is a goal.
                (
                    Source::Attack(_)
                    | Source::Attached
                    | Source::Ability
                    | Source::Stadium
                    | Source::ThisTurn
                    | Source::LeftByAttack,
                    _,
                ) => out.lasting.push(lasting),
            }
        }
        if let Some(DamagedTrigger { holder: _, script }) = when_damaged {
            let not_known = self.play(At::Attached(On::Any), script).not_known();
            out.later.extend(not_known.map(|n| (None, n)));
        }
        out
    }

    fn ability(self, ability: &'static Ability) -> Play<'static> {
        let Ability {
            once_per_turn,
            trigger,
            // The player's choice, which the engine asks.
            may: _,
            one_per_turn_named,
            // What Damp reads: the engine's.
            knocks_out_itself: _,
            used_from,
            script,
        } = ability;
        let mut limits = Vec::new();
        limits.extend(once_per_turn.then_some(Limit::EachPokemon));
        limits.extend(one_per_turn_named.map(Limit::Named));
        let at = match used_from {
            UsedFrom::InPlay => At::InPlay,
            UsedFrom::Hand => At::Hand,
        };
        Play {
            fires: trigger.as_ref().map(|trigger| match trigger {
                Trigger::PutOntoBench(on) => put_onto_bench(on),
                Trigger::PlayedFromHandToEvolve => Fires::Moved {
                    from: Some(At::Hand),
                    to: At::Evolving(Onto::EvolvesFrom),
                },
            }),
            limits,
            ..self.play(at, script)
        }
    }
}

/// The condition an effect's own text reads.
fn read_by(effect: &Effect) -> Option<&Condition> {
    match effect {
        Effect::When { condition, .. } => Some(condition),
        Effect::Draw { instead, .. } => instead.as_ref().map(|(condition, _)| condition),
        _ => None,
    }
}

/// What the effect does by itself (not the effects inside it, nor the condition it reads: `read_by`).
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
            Some((from, to)) => {
                let found = yours(filter, from, to, chosen(*count), count.max);
                // The rest of the deck is shuffled before the cards go on it.
                let shuffles = from == At::Deck && matches!(to, At::PlaceInDeck(_));
                Does::moves([found].into_iter().chain(shuffles.then(|| shuffled(Side::Yours))))
            }
            None => Does::not_known(MOVED_ELSEWHERE),
        },
        // The engine takes it from nowhere else, and room there is its to say, as for a search that Benches.
        Effect::BenchThis => Does::moves([yours(&ANY, At::Hand, At::Bench, How::This, 1)]),
        Effect::ShuffleDeck => Does::moves([shuffled(Side::Yours)]),
        Effect::Look {
            count,
            filter,
            take,
            to,
            // What the opponent sees: nothing the goal reads.
            reveal: _,
            rest,
        } => {
            let others = |to| yours(&ANY, At::Deck, to, How::Drawn, *count);
            let most = take.max.min(*count);
            let (to, needs) = match to {
                LookTo::Zone(Zone::Hand) => (At::Hand, Vec::new()),
                LookTo::Zone(_) => return Does::not_known(MOVED_ELSEWHERE),
                LookTo::Pokemon(to) => match given(to, most) {
                    Ok((on, needs)) => (At::Attached(on), needs),
                    Err(what) => return Does::not_known(what),
                },
            };
            Does::moves([
                yours(filter, At::Deck, to, How::Found, most),
                match rest {
                    // As a `ShuffleDeck`.
                    Rest::ShuffledIn => shuffled(Side::Yours),
                    Rest::OnTheBottom => others(At::PlaceInDeck(End::Bottom)),
                    Rest::Discarded => others(At::Discard),
                },
            ])
            .needing(needs)
        }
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
                shuffled(whose),
            ])
        }
        Effect::EvolveSkippingStage1 => Does::moves([yours(
            &STAGE_2S,
            At::Hand,
            At::Evolving(Onto::SkippingStage1),
            How::Chosen,
            1,
        )]),
        Effect::EvolveFromDeck { filter } => Does::moves([yours(
            filter,
            At::Deck,
            At::Evolving(Onto::EvolvesFromAnyTurn),
            How::Chosen,
            1,
        )]),
        Effect::Draw {
            count,
            instead,
            each_player,
        } => {
            let most = instead.as_ref().map_or(*count, |(_, n)| *n.max(count));
            let mut moves = vec![draws(most)];
            if *each_player {
                moves.push(of(Side::Opponents, &ANY, At::Deck, At::Hand, How::Drawn, most));
            }
            Does::moves(moves)
        }
        // `then` is read on its own (`Effect::inner`).
        Effect::When {
            condition: _,
            then: _,
        } => Does::nothing("it only asks a condition"),
        Effect::Leave { what, to } => leaving(what, *to),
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
            count,
            to,
            // It only leaves out some sets of cards that pass: which are allowed is the engine's.
            different_types,
            to_hand,
            // What the opponent sees: nothing the goal reads.
            reveal: _,
        } => {
            // The others go to the hand.
            let attached = count.max.saturating_sub(*to_hand);
            let (on, mut needs) = match given(to, attached) {
                Ok(given) => given,
                Err(what) => return Does::not_known(what),
            };
            let at = match from {
                AttachFrom::Zone(Zone::Discard) => At::Discard,
                // Cards that don't matter count together, whatever their types: with room for
                // two of them in the hand, which two may be found would be read as alike.
                AttachFrom::Zone(Zone::Deck) if *different_types && *to_hand > 1 => {
                    return Does::not_known("several cards of different types found for the hand");
                }
                AttachFrom::Zone(Zone::Deck) => At::Deck,
                // One Pokémon holds the card and another gets it: the holder is any of theirs.
                AttachFrom::AnotherPokemon if count.max == 1 => {
                    needs.push(Needs::Passing {
                        filter: &POKEMON,
                        bench: false,
                        most: 2,
                    });
                    At::Attached(On::Any)
                }
                AttachFrom::AnotherPokemon => {
                    return Does::not_known("several cards moved from the player's Pokémon to others");
                }
                AttachFrom::Zone(
                    Zone::Hand
                    | Zone::DeckTop
                    | Zone::DeckBottom
                    | Zone::Active
                    | Zone::Bench
                    | Zone::Prizes
                    | Zone::LostZone
                    | Zone::Stadium
                    | Zone::Pending
                    | Zone::Stack { .. }
                    | Zone::Attached { .. },
                ) => return Does::not_known(MOVED_ELSEWHERE),
            };
            let into_hand = yours(filter, at, At::Hand, How::Chosen, *to_hand);
            let attached = yours(filter, at, At::Attached(on), How::Chosen, attached);
            let into_hand = (*to_hand > 0).then_some(into_hand);
            Does::moves(into_hand.into_iter().chain([attached])).needing(needs)
        }
        // `filter` is the Pokémon's top card: the cards moved are the Evolution cards on it, and
        // the card under them is the Pokémon in play again. It loses its Special Conditions, and has
        // that card's HP.
        Effect::Devolve { filter } => Does {
            changes: vec![Change::SpecialConditions],
            needs: vec![passing(filter)],
            ..Does::moves([
                yours(&EVOLUTIONS, At::Stack, At::Hand, How::Chosen, u32::MAX),
                yours(&ANY, At::Stack, At::InPlay, How::Chosen, 1),
            ])
        }
        .may_knock_out(KnocksOut::HurtDevolved),
        Effect::HandToDeckBottom { whose } => Does::moves([of(
            (*whose).into(),
            &ANY,
            At::Hand,
            At::PlaceInDeck(End::Bottom),
            How::All,
            u32::MAX,
        )]),
        Effect::OpponentDraws { count } => {
            Does::moves([of(Side::Opponents, &ANY, At::Deck, At::Hand, How::Drawn, *count)])
        }
        Effect::Modes { modes: _, may: None } => {
            Does::nothing("a choice the player has to make; each option is read on its own")
        }
        Effect::Modes {
            modes: _,
            may: Some(_),
        } => Does::nothing("a choice the player may leave; what it offers is read on its own"),
        Effect::ThisTurn(continuous) => changed(&continuous.kind),
        Effect::Lockout(_) | Effect::Lasting(_) => Does::nothing("an attack's, in force during a later turn"),
        Effect::SelfDamage { amount: _ }
        | Effect::AttackDamage { per: _, count: _ }
        | Effect::Damage {
            per: _,
            count: _,
            to:
                WhichPokemon {
                    among: _,
                    filter: _,
                    with_counters: _,
                    choose: _,
                },
        } => Does::nothing("an attack's damage, and the turn ends with the attack"),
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
        } => Does::default().may_knock_out(KnocksOut::Any),
        Effect::Unclassified => Does::not_known("a kind of effect nobody has read"),
    }
}

/// Where the cards an effect attaches end up, `attached` of them at most, and what its text needs in play
/// for them. Or what isn't known.
fn given(to: &AttachTo, attached: u32) -> Result<(On, Vec<Needs<'_>>), &'static str> {
    let AttachTo { among, filter, share } = to;
    let only = match among {
        // The Pokémon whose text it is: it is there as the text runs.
        AttachAmong::ThisPokemon => return Ok((On::Any, Vec::new())),
        AttachAmong::Of(Pokemons {
            whose: Some(Whose::Yours),
            only,
        }) => *only,
        AttachAmong::Of(_) => return Err("cards attached to a Pokémon that isn't the player's"),
    };
    let on = spot(only);
    // How many Pokémon it can give a card to. With one that may take every card, another
    // that passes adds nothing by being there: where the Energy is wanted is the goal's
    // to say. At most one each, more of them take more cards out of the pile.
    let most = match share {
        Share::AllOnOne | Share::AnyWay => 1,
        Share::OneEach => attached,
    };
    let needs = vec![Needs::Passing {
        filter,
        bench: on == On::Benched,
        most,
    }];
    Ok((on, needs))
}

/// What a cost paid with cards in play needs there: only those attached to the Pokémon whose text it
/// is pay one (`engine::effect::can_pay`).
fn cost_in_play(cost: &Effect) -> Option<Needs<'_>> {
    match cost {
        Effect::Leave {
            what: Leaving::Attached { filter, .. },
            ..
        } => Some(Needs::ThisHas(attached_as(filter))),
        _ => None,
    }
}

fn passing(filter: &Filter) -> Needs<'_> {
    Needs::Passing {
        filter,
        bench: false,
        most: 1,
    }
}

fn put_onto_bench(on: &PutOntoBench) -> Fires<'_> {
    let PutOntoBench {
        // Whose Bench, and in whose turn: errs towards firing.
        whose: BenchOf::Yours | BenchOf::Either,
        which,
        from,
        when: _,
    } = on;
    match which {
        BenchedPokemon::This => Fires::Moved {
            from: match from {
                BenchedFrom::PlayedFromHand => Some(At::Hand),
                BenchedFrom::AnyZone => None,
            },
            to: At::Bench,
        },
        BenchedPokemon::Passing(filter) => Fires::Benched(filter),
    }
}

/// The game's own actions, as plays: what the rulebook lets the player do with any card of the
/// kind. The card played as a Trainer then goes to the discard pile, which is never a gain:
/// what takes it from there puts it back where it was.
pub(crate) static GAME: LazyLock<Vec<Play<'static>>> = LazyLock::new(|| {
    let of = |cards, from, to, how| Move {
        whose: Side::Yours,
        cards,
        from,
        to,
        how,
        most: 1,
    };
    let play = |at, limits, needs, moves: Vec<Move<'static>>| Play {
        at,
        fires: None,
        spends_its_card: false,
        limits,
        needs,
        steps: vec![Steps {
            does: Does::moves(moves),
            option: None,
        }],
        ways: vec![vec![0]],
    };
    vec![
        // A Basic Pokémon onto the Bench.
        play(
            At::Hand,
            Vec::new(),
            vec![Needs::Room(At::Bench)],
            vec![of(&BASICS, At::Hand, At::Bench, How::Chosen)],
        ),
        play(
            At::Hand,
            Vec::new(),
            Vec::new(),
            vec![of(
                &EVOLUTIONS,
                At::Hand,
                At::Evolving(Onto::EvolvesFrom),
                How::Chosen,
            )],
        ),
        // The turn's Energy.
        play(
            At::Hand,
            vec![Limit::Attachment],
            Vec::new(),
            vec![of(&ENERGIES, At::Hand, At::Attached(On::Any), How::Chosen)],
        ),
        // A Tool.
        play(
            At::Hand,
            Vec::new(),
            vec![Needs::Room(At::Attached(On::Any))],
            vec![of(&TOOLS, At::Hand, At::Attached(On::Any), How::Chosen)],
        ),
        // A Stadium, in place of the one in play, whoever's.
        play(
            At::Hand,
            vec![Limit::StadiumCard],
            Vec::new(),
            vec![
                of(&STADIUMS, At::Hand, At::Stadium, How::Chosen),
                Move {
                    whose: Side::Both,
                    ..of(&STADIUMS, At::Stadium, At::Discard, How::All)
                },
            ],
        ),
        // The retreat: the Active's Energy for its Retreat Cost.
        play(
            At::Active,
            vec![Limit::Retreat],
            vec![
                Needs::Judged(Change::RetreatLess),
                Needs::Judged(Change::SpecialConditions),
            ],
            vec![
                Move {
                    most: u32::MAX,
                    ..of(&ENERGIES, At::Attached(On::Active), At::Discard, How::Chosen)
                },
                of(&ANY, At::Bench, At::Active, How::Chosen),
                of(&ANY, At::Active, At::Bench, How::All),
            ],
        ),
    ]
});

fn chosen(count: Count) -> How {
    match count.is_all() {
        true => How::All,
        false => How::Chosen,
    }
}

/// Cards that leave play for the hand, the discard pile or the deck, whose known cards the shuffle
/// then mixes in.
fn leaving(what: &Leaving, to: Zone) -> Does<'_> {
    let to = match to {
        Zone::Hand => At::Hand,
        Zone::Discard => At::Discard,
        Zone::Deck => At::Deck,
        Zone::DeckTop
        | Zone::DeckBottom
        | Zone::Active
        | Zone::Bench
        | Zone::Prizes
        | Zone::LostZone
        | Zone::Stadium
        | Zone::Pending
        | Zone::Stack { .. }
        | Zone::Attached { .. } => return Does::not_known(MOVED_ELSEWHERE),
    };
    let (whose, moves, which) = match what {
        Leaving::Stadium => {
            let stadium = |whose| Move {
                whose,
                cards: &STADIUMS,
                from: At::Stadium,
                to,
                how: How::All,
                most: 1,
            };
            (Side::Both, vec![stadium(Side::Both)], None)
        }
        Leaving::Attached { filter, count, from } => {
            let (whose, on, which) = left(from);
            let how = match (count.is_all(), from) {
                (true, LeavingFrom::ThisPokemon) => How::This,
                (true, LeavingFrom::Of(_)) => How::All,
                (false, _) => How::Chosen,
            };
            let times = which.and_then(|which| which.choose).unwrap_or(1);
            let attached = Move {
                whose,
                cards: attached_as(filter),
                from: At::Attached(on),
                to,
                how,
                most: count.max.saturating_mul(times),
            };
            (whose, vec![attached], which)
        }
        Leaving::Pokemon(from) => {
            let (whose, on, which) = left(from);
            let spot = match on {
                On::Active => At::Active,
                On::Benched => At::Bench,
                On::Any => At::InPlay,
            };
            let choose = which.and_then(|which| which.choose);
            let how = match (which, choose) {
                (None, _) => How::This,
                (Some(_), Some(_)) => How::Chosen,
                (Some(_), None) => How::All,
            };
            let of = |cards, from, most| Move {
                whose,
                cards,
                from,
                to,
                how,
                most,
            };
            // The Pokémon by its top card, then all that is with it.
            let top = which.map_or(&ANY, |which| &which.filter);
            let moves = vec![
                of(top, spot, choose.unwrap_or(u32::MAX)),
                of(&ANY, At::Stack, u32::MAX),
                of(&ANY, At::Attached(on), u32::MAX),
            ];
            (whose, moves, which)
        }
    };
    let into_deck = (to == At::Deck).then(|| shuffled(whose));
    let does = Does::moves(moves.into_iter().chain(into_deck));
    match which {
        None => does,
        Some(which) if which.with_counters => {
            Does::not_known("cards leaving only a Pokémon with damage counters on it")
        }
        // One of the player's own that passes.
        Some(WhichPokemon { among, filter, .. }) if whose.yours() && !filter.is_any() => {
            does.needing([Needs::Passing {
                filter,
                bench: among.only == Some(Zone::Bench),
                most: 1,
            }])
        }
        Some(_) => does,
    }
}

/// Whose Pokémon cards leave, where those are, and which of them (`None`: the one whose text it is).
fn left(from: &LeavingFrom) -> (Side, On, Option<&WhichPokemon>) {
    let LeavingFrom::Of(which) = from else {
        return (Side::Yours, On::Any, None);
    };
    let Pokemons { whose, only } = which.among;
    (whose.map_or(Side::Both, Side::from), spot(only), Some(which))
}

/// Which of a side's Pokémon `Pokemons::only` says.
fn spot(only: Option<Zone>) -> On {
    match only {
        Some(Zone::Active) => On::Active,
        Some(Zone::Bench) => On::Benched,
        // The engine reads any other as both.
        _ => On::Any,
    }
}

/// The cards attached that may pass: which types a Special Energy is of there is the engine's to say,
/// so a filter that asks an Energy's type takes any Energy, unless it is a Basic one's. With an "or",
/// any card: each half may pass others.
fn attached_as(filter: &Filter) -> &Filter {
    let mut halves = std::iter::successors(Some(filter), |half| half.or.as_deref());
    let asks = |half: &Filter| half.asks_type() && !half.all.contains(&Property::BasicEnergy);
    match (halves.any(asks), &filter.or) {
        (false, _) => filter,
        (true, None) => &ENERGIES,
        (true, Some(_)) => &ANY,
    }
}

/// A shuffle of the deck: the cards of a known place join the others.
fn shuffled<'a>(whose: Side) -> Move<'a> {
    Move {
        whose,
        cards: &ANY,
        from: At::PlaceInDeck(End::Either),
        to: At::Deck,
        how: How::All,
        most: u32::MAX,
    }
}

/// Where a search takes cards from and puts them, for the places the engine runs it for.
fn searched(from: Zone, to: Zone) -> Option<(At, At)> {
    let to = match to {
        Zone::Hand => At::Hand,
        Zone::Deck => At::Deck,
        Zone::Discard => At::Discard,
        Zone::Bench => At::Bench,
        // In the order the player picks, the engine's to ask.
        Zone::DeckTop => At::PlaceInDeck(End::Top),
        Zone::DeckBottom
        | Zone::Active
        | Zone::Prizes
        | Zone::LostZone
        | Zone::Stadium
        | Zone::Pending
        | Zone::Stack { .. }
        | Zone::Attached { .. } => return None,
    };
    match (from, to) {
        (Zone::Deck, At::Hand | At::Bench | At::Discard | At::PlaceInDeck(End::Top)) => Some((At::Deck, to)),
        (Zone::Discard, At::Hand | At::Deck) => Some((At::Discard, to)),
        (Zone::Hand, At::PlaceInDeck(End::Top)) => Some((At::Hand, to)),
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

/// What a continuous effect changes while it is in force.
fn changed<'a>(kind: &ContinuousKind) -> Does<'a> {
    const DAMAGE: &str = "an attack's damage, and the turn ends with the attack";
    match kind {
        ContinuousKind::Modifier(modifier) => match modifier {
            ModifierKind::AttackCost(_) => Does::changes(Change::AttackCost),
            ModifierKind::RetreatCost(cost) => match cost {
                CostChange::Less(_) => Does::changes(Change::RetreatLess),
                CostChange::More(_) => Does::changes(Change::RetreatMore),
                CostChange::Set(to) if to.is_empty() => Does::changes(Change::RetreatLess),
                // Up or down, by the Pokémon.
                CostChange::Set(_) => Does {
                    changes: vec![Change::RetreatLess, Change::RetreatMore],
                    ..Does::default()
                },
            },
            ModifierKind::DamageDone(_)
            | ModifierKind::DamageTaken(_)
            | ModifierKind::Prevent(_)
            | ModifierKind::Weakness(_)
            | ModifierKind::Resistance(_) => Does::nothing(DAMAGE),
            // Less HP as it starts, or as more HP ends.
            ModifierKind::Hp(_) => Does::default().may_knock_out(KnocksOut::Hurt),
            ModifierKind::PrizeCards(_) => {
                Does::nothing("how many Prize cards a Knock Out gives: named by what Knocks Out")
            }
            ModifierKind::SecondAttack => Does::nothing("the goal is checked before the first attack"),
            ModifierKind::EvolveEarly(_) => Does::changes(Change::EvolveEarly),
        },
        ContinuousKind::Restriction(restriction) => match restriction {
            Restriction::NoAbilities { except: _ } | Restriction::NoKnockOutItselfAbilities => {
                Does::changes(Change::NoAbilities)
            }
            Restriction::NoAceSpec => Does::changes(Change::NoAceSpec),
            Restriction::NoSpecialConditions => Does::changes(Change::SpecialConditions),
            Restriction::KeepsWhenEvolving(condition) => match condition {
                ConditionKind::Confused => Does::nothing("a Confused Pokémon can retreat and attack"),
                // An effect may stop the Pokémon that have one of the others from retreating.
                ConditionKind::Asleep
                | ConditionKind::Paralyzed
                | ConditionKind::Poisoned
                | ConditionKind::Burned => Does::not_known("evolving that doesn't let the Active retreat"),
            },
        },
    }
}
