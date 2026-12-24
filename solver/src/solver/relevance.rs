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
//! loses a line, so odds are too low, never too high. What a play needs and does, a card's or the
//! game's own, is read from its description alone (`describe.rs`): no effect word, condition,
//! limit, trigger or action of the game is named here, only the kinds of fact a description is
//! made of (a move, a change, a need). Whether a play is allowed, and what it
//! does, is the engine's alone (ADR 0009, pillar 3).
//!
//! **Can it still happen?** `Now::arrives` works out which cards may get into play this turn, and
//! by which moves: those of every play whose limits aren't reached and whose needs could still
//! hold, over and over until nothing more joins. Which Pokémon may evolve is the engine's answer,
//! for those in play and for one put into play, evolved or devolved now: that it may, or what an
//! effect has to lift of the timing rule first (`Session::lift_to_evolve`), which one in force or
//! still to be put into play does (`Relevance::may_evolve`).
//!
//! A part of a card with something not known in its description is **not supported**: it is left
//! out and named (`Relevance::not_supported`), and the rest of the card counts. Also left out,
//! which can only lower the odds: a play whose only gain is a thinner deck. A Trainer or a Special
//! Energy with no card file is never wanted in play, whatever asks for it (`unread.rs`).

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

use super::describe::{
    At, Change, Does, End, Fires, GAME, How, KnocksOut, Lasting, Limit, Move, Needs, NotKnown, On, Onto,
    Play, Reader, Steps, counted_on, units_on,
};
use super::facts::ANY;
use super::unread::is_unread;
use super::{Goal, Place};
use crate::card_data::{Card, Cards, Kind};
use crate::cards::{self, CardDef};
use crate::engine::Matters;
use crate::engine::{Condition, Filter, Lifts, Session};
use crate::game::queries::{abilities_used_this_turn, has_seen_deck};
use crate::game::{Player, Print};
use crate::profile::profile;

/// What of the position relevance reads: two positions alike in these have the same answer.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
struct Turn<'a> {
    /// The search may still go through a draw: if not, a card that only draws doesn't matter.
    draws: bool,
    /// Cards that would only pay for something are told apart by which searches find them, and taken. If
    /// not, none is taken for that.
    to_pay: bool,
    /// The limits reached, of those the plays here have.
    reached: BTreeSet<Limit>,
    /// Whether each of `Relevance::fixed` holds.
    fixed: Vec<bool>,
    /// What an effect has to lift for a Pokémon put into play now to evolve this turn, by the
    /// engine (`None`: it may as it is), for one evolved now, and for one devolved.
    lift_new: Option<Lifts>,
    lift_evolved: Option<Lifts>,
    lift_devolved: Option<Lifts>,
    /// The cards attached to the player's Pokémon, by the decklist's print.
    attached: BTreeSet<&'a str>,
    /// The cards being played now, and the Pokémon whose Ability is being used, by the
    /// decklist's print.
    pending: BTreeSet<&'a str>,
    /// The card whose text something else set off, while it runs.
    set_off: Option<&'a str>,
    /// The Stadium in play is being used.
    using_stadium: bool,
    /// The player is in a look at the top of the deck (`Session::looking`): its cards come, whether
    /// or not the search may go through another draw.
    looking: bool,
    /// The player doesn't know which of their cards are prizes: they have some, and haven't seen their
    /// whole deck.
    prizes_unknown: bool,
    /// The steps left of the play being resolved draw, and the player's prints that a deck
    /// search among them finds.
    drawing: bool,
    finding: BTreeSet<&'a str>,
    /// The player's prints that a step left of the play being resolved may attach from outside play:
    /// that play's own limits are reached, so it isn't one that can still be made (`Now::runs`).
    attaching: BTreeSet<&'a str>,
    /// Such a step may take cards into the hand.
    taking: bool,
    /// For each play being made (`Relevance::being_made`), which of its moves (`Play::moves`) are costs from
    /// the hand that a step left may still take.
    costs_left: Vec<Vec<bool>>,
    /// The moves into play such a step may still make, as `Now::arrives` has them, each with the
    /// player's print.
    arriving: Vec<(&'a str, (At, At))>,
    /// The names of the player's Pokémon in play, each with what an effect has to lift for it to
    /// evolve now.
    evolvable: BTreeSet<(&'a str, Option<Lifts>)>,
    /// The names of the player's Pokémon in play.
    in_play: BTreeSet<&'a str>,
    /// Those of them that more than one has.
    several: BTreeSet<&'a str>,
    /// The names of every card of their stacks: what a devolved or returned Pokémon gives.
    stacked: BTreeSet<&'a str>,
    /// Cards are in a known place in the player's deck (its top or bottom).
    placed: bool,
    /// The name of the player's Active with each of their prints that, put on top of it as the board is,
    /// would let it retreat when it can't, or for less, by the engine (`Session::evolving_helps_retreat`).
    /// Empty where who is Active can't matter: it is read only then (`Relevance::at`).
    helps_retreat: BTreeSet<(&'a str, &'a str)>,
    /// The names of the player's Pokémon that have.
    hurt: BTreeSet<&'a str>,
    /// The names in `in_play` on the Bench.
    benched: BTreeSet<&'a str>,
    /// The ones in play whose Ability hasn't been used.
    ready: BTreeSet<&'a str>,
    /// The player's Active, by the decklist's print.
    active: Option<&'a str>,
    /// The Stadium, the cards attached to either player's Pokémon that have a card file, and the
    /// opponent's Pokémon in play, by the card data's print: what may be in the way (`hampers`).
    stadium: BTreeSet<&'a str>,
    on_pokemon: BTreeSet<&'a str>,
    theirs: BTreeSet<&'a str>,
}

/// A position, with what may still get into play from it.
struct Now<'a, 't> {
    turn: &'t Turn<'a>,
    /// The moves into play each of the player's prints may still make, from where to where, in
    /// the order of `Relevance::prints`. A Pokémon already in play that moves isn't one.
    arrives: Vec<Vec<(At, At)>>,
    /// The plays that can still be made: the game's own, each print's, and the Stadium in play's.
    game: Vec<&'static Play<'static>>,
    runs: Vec<Vec<Run>>,
    stadium_runs: Vec<Run>,
}

impl<'a> std::ops::Deref for Now<'a, '_> {
    type Target = Turn<'a>;

    fn deref(&self) -> &Turn<'a> {
        self.turn
    }
}

impl Now<'_, '_> {
    /// Whether a Pokémon of this print may come into play, as a new one or on top of one.
    fn comes_into_play(&self, i: usize) -> bool {
        self.arrives[i].iter().any(|(_, to)| is_pokemon_spot(*to))
    }

    /// What an effect has to lift for a Pokémon of this print to evolve this turn once it comes into
    /// play, for each way it may: as a new one, or on top of one.
    fn once_there(&self, i: usize) -> impl Iterator<Item = Option<Lifts>> {
        let spots = self.arrives[i].iter().filter(|(_, to)| is_pokemon_spot(*to));
        spots.map(|(_, to)| match to {
            At::Evolving(_) => self.lift_evolved,
            _ => self.lift_new,
        })
    }
}

/// What matters, for the positions with one `Turn`.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Relevant {
    /// Worked out for a line with no draw left, and more would matter with one.
    pub(super) more_with_draws: bool,
    /// Worked out with no card taken just to pay with, and some choice may take one.
    pub(super) more_to_pay: bool,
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
    /// Something still to come this turn can take cards of any kind from the hand: every choice that
    /// takes cards into it may take one just to pay with.
    pub(super) pays: bool,
    /// Who is Active matters.
    pub(super) active: bool,
    /// It does, or would with a draw to come or a card taken to pay with.
    active_may_matter: bool,
    /// The names of the Pokémon that a play other than the retreat may bring into the Active Spot,
    /// as they are or once evolved, while the retreat is still to be made: what is attached to one
    /// on the Bench may pay for it there.
    pub(super) brought_in: BTreeSet<String>,
    /// Which Pokémon Energy is attached to matters.
    pub(super) energy: bool,
    /// The hand's size matters (a draw "until you have"): every play that empties it does.
    pub(super) hand_size: bool,
    /// The prints a play that can still be made may take from the player's prizes.
    pub(super) out_of_prizes: Vec<Print>,
    /// The prints that a card in the hand may be worth discarding for: a move that helps takes one on
    /// from the discard pile to somewhere it couldn't go from the hand.
    pub(super) worth_discarding: BTreeSet<Print>,
}

/// What makes a card's text run.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Used {
    /// The card is played: a Trainer.
    Played,
    /// Its Pokémon is put into play, or uses its Ability there.
    InPlay,
    /// It is attached.
    Attached,
}

impl Used {
    /// Whether the search tries it, by what matters: that the card is played, that it is in play, and what
    /// is attached to the Pokémon it goes on (to any, where that isn't known yet). Both the search and
    /// relevance ask this.
    pub(super) fn is_tried(self, plays: bool, in_play: bool, attached: bool) -> bool {
        match self {
            Used::Played => plays,
            Used::InPlay => in_play,
            Used::Attached => plays || attached,
        }
    }

    fn of(play: &Play) -> Used {
        match play.fires {
            Some(Fires::Moved {
                to: At::Attached(_), ..
            }) => Used::Attached,
            None if play.at == At::Hand => Used::Played,
            _ => Used::InPlay,
        }
    }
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
    /// Which of the opponent's Pokémon is Active matters.
    their_active: bool,
    /// Where a play that helps needs room.
    room: Vec<At>,
    /// A play that helps takes cards of any kind from the hand, or a step left of the one being made
    /// does: a play that leaves more cards there than it takes helps, since the hand may have too few to
    /// spare, and any choice that takes cards into the hand may take one to pay with.
    open_cost: bool,
    /// The moves out of the deck and the discard pile that bring something wanted: what makes a
    /// card worth putting there.
    takes: Vec<Move<'static>>,
    /// The cards that a play that helps takes from the hand whether the player wants it or not (a discard of
    /// the whole hand): one may be worth keeping elsewhere until then.
    swept: Vec<&'static Filter>,
}

impl Wants<'_> {
    /// A card attached to a Pokémon matters: for the Energy there, or for the Retreat Cost it pays.
    fn attached(&self) -> bool {
        self.energy || self.active
    }

    fn size(&self) -> [usize; 13] {
        [
            self.loose.len(),
            self.in_play.len(),
            self.plays.len(),
            self.active as usize,
            self.energy as usize,
            self.hand_size as usize,
            self.bench_count as usize,
            self.their_bench as usize,
            self.their_active as usize,
            self.takes.len(),
            self.swept.len(),
            self.room.len(),
            self.open_cost as usize,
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
    /// It could matter before this turn's goal is checked. What an attack does, or a trigger of the
    /// opponent's turn, couldn't; whether an attack can be used does when the goal asks it.
    pub this_turn: bool,
    /// Nothing of the part counts. If not, only what it may bring besides (a Knock Out) is left out.
    pub wholly: bool,
}

/// What a card file's text does this turn: a Trainer's or Energy's, or a Pokémon's Ability.
struct Text {
    /// The plays read for what they bring: not one that watches the Bench.
    plays: Vec<Play<'static>>,
    lasting: Vec<Lasting<'static>>,
    /// What isn't known of it. It isn't supported when nothing is known of one of its effects;
    /// one that is known but for a Knock Out it may bring still counts.
    not_known: Vec<NotKnown>,
    /// What isn't known of its parts that never run before the goal is checked, by name.
    later: Vec<(Option<&'static str>, NotKnown)>,
    /// And of its attacks' own cost texts.
    attack_costs: Vec<(&'static str, NotKnown)>,
    /// A script of it that runs by itself may Knock Out a Pokémon.
    fires_knock_out: bool,
    /// While it is in force, or as it ends, a damaged Pokémon may be Knocked Out.
    changes_hp: bool,
    /// A script of it runs by itself on another play (an attachment, a Pokémon put into play),
    /// so it runs even when it isn't supported, and may take cards nothing here knows of.
    runs_unread: bool,
}

impl Text {
    fn of(reader: Reader, def: &'static CardDef) -> Text {
        let text = reader.card(def);
        let mut not_known: Vec<NotKnown> = text
            .plays
            .iter()
            .filter_map(|play| play.not_known())
            .chain(text.lasting.iter().filter_map(|lasting| lasting.not_known))
            .collect();
        let (watching, plays): (Vec<_>, Vec<_>) = text.plays.into_iter().partition(Play::watches);
        not_known.extend(watching.iter().find_map(Play::watching_not_known));
        let unread = |play: &Play| play.not_known().is_some_and(|n| n.wholly);
        let left_out = not_known.iter().any(|n| n.wholly);
        let fired = || plays.iter().filter(|play| play.fires.is_some());
        let runs_unread = fired().any(|play| unread(play) || (left_out && play.acts()))
            || watching.iter().any(|play| unread(play) || play.acts());
        let fires_knock_out = fired().any(|play| play.not_known().is_some());
        let changes_hp = text.lasting.iter().any(|lasting| lasting.not_known.is_some());
        Text {
            plays,
            lasting: text.lasting,
            not_known,
            later: text.later,
            attack_costs: text.attack_costs,
            fires_knock_out,
            changes_hp,
            runs_unread,
        }
    }

    /// Whether it may put cards in a known place in the player's deck.
    fn places(&self) -> bool {
        let mut moves = self.plays.iter().flat_map(|play| play.moves());
        moves.any(|m| m.whose.yours() && matches!(m.to, At::PlaceInDeck(_)))
    }

    fn supported(&self) -> bool {
        !self.not_known.iter().any(|n| n.wholly)
    }
}

/// Whether the goal asks if a Pokémon of this name can use this attack.
fn asks_for_attack(goal: &Goal, name: &str, attack: &str) -> bool {
    match goal {
        Goal::CanAttack { pokemon, attack: a } => pokemon == name && a == attack,
        Goal::And { parts } | Goal::Or { parts } => parts.iter().any(|g| asks_for_attack(g, name, attack)),
        Goal::InHand { .. } | Goal::InPlay { .. } | Goal::EnergyAttached { .. } => false,
    }
}

/// Whether the goal asks if any Pokémon can attack.
fn asks_to_attack(goal: &Goal) -> bool {
    match goal {
        Goal::CanAttack { .. } => true,
        Goal::And { parts } | Goal::Or { parts } => parts.iter().any(asks_to_attack),
        Goal::InHand { .. } | Goal::InPlay { .. } | Goal::EnergyAttached { .. } => false,
    }
}

/// The parts with text of a card that has no card file. An attack's text may be about its cost.
fn no_card_file(goal: &Goal, card: &Card) -> Vec<NotSupported> {
    let part = |part: Option<&str>, this_turn| NotSupported {
        card: card.id.clone(),
        part: part.map(String::from),
        what: "what it does: it has no card file",
        this_turn,
        wholly: true,
    };
    let abilities = card.abilities.iter().map(|a| part(Some(&a.name), true));
    let attacks = card.attacks.iter().filter(|a| !a.text.is_empty());
    let attacks = attacks.map(|a| part(Some(&a.name), asks_for_attack(goal, &card.name, &a.name)));
    // A Trainer's or Special Energy's text is the whole card's.
    let whole = is_unread(card).then(|| part(None, true));
    abilities.chain(attacks).chain(whole).collect()
}

pub(super) struct Relevance<'a> {
    cards: &'a Cards,
    pub(super) reader: Reader,
    /// Each card file's text, as asked for.
    texts: RefCell<HashMap<&'static str, Rc<Text>>>,
    /// One of the player's cards may put cards in a known place in their deck.
    places: bool,
    /// Something not supported runs by itself on a play of the player's cards, so no two cards
    /// can be called alike.
    runs_unread: bool,
    /// Something that runs by itself on such a play may Knock Out a Pokémon.
    fires_knock_out: bool,
    /// The limits of the plays here, and the needs only an earlier turn decides.
    limits: BTreeSet<Limit>,
    fixed: Vec<&'static Condition>,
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

/// `comes`: whether a Pokémon that a part wants in play is there, or may be before the turn ends.
/// A part with none reads nothing: it can't hold.
fn goal_reads(goal: &Goal, comes: &impl Fn(&Goal) -> bool) -> GoalReads {
    match goal {
        // On any of the player's Pokémon, and they always have one.
        Goal::EnergyAttached { pokemon: None, .. } => GoalReads {
            active: false,
            energy: true,
        },
        Goal::InPlay { .. } | Goal::CanAttack { .. } | Goal::EnergyAttached { .. } if !comes(goal) => {
            GoalReads::default()
        }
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
                .map(|part| goal_reads(part, comes))
                .fold(GoalReads::default(), |a, b| GoalReads {
                    active: a.active || b.active,
                    energy: a.energy || b.energy,
                })
        }
    }
}

/// Whether the goal wants this card in the hand for itself.
fn wants_in_hand(goal: &Goal, print: &str, card: &Card) -> bool {
    match goal {
        Goal::InHand { .. } => goal.may_tell_apart(print, card),
        Goal::And { parts } | Goal::Or { parts } => parts.iter().any(|g| wants_in_hand(g, print, card)),
        Goal::InPlay { .. } | Goal::CanAttack { .. } | Goal::EnergyAttached { .. } => false,
    }
}

/// Whether the goal wants this card played or attached. A Pokémon wanted in play is wanted elsewhere
/// only to get there (`Relevance::card`).
fn wants_used(goal: &Goal, print: &str, card: &Card) -> bool {
    match goal {
        Goal::InHand { .. } => false,
        Goal::And { parts } | Goal::Or { parts } => parts.iter().any(|g| wants_used(g, print, card)),
        Goal::InPlay { .. } | Goal::CanAttack { .. } | Goal::EnergyAttached { .. } => {
            card.kind != Kind::Pokemon && goal.may_tell_apart(print, card)
        }
    }
}

/// Whether the goal wants this card in play. `favors`: whether an Energy counts for more on the card
/// than on another Pokémon, for these types.
fn wants_in_play(goal: &Goal, print: &str, card: &Card, favors: &impl Fn(&[String]) -> bool) -> bool {
    match goal {
        Goal::InHand { .. } => false,
        Goal::And { parts } | Goal::Or { parts } => {
            parts.iter().any(|g| wants_in_play(g, print, card, favors))
        }
        // Any Pokémon may have the Energy.
        Goal::EnergyAttached {
            pokemon: None,
            energy,
            ..
        } => favors(energy),
        Goal::InPlay { .. } | Goal::CanAttack { .. } | Goal::EnergyAttached { .. } => {
            card.kind == Kind::Pokemon && goal.may_tell_apart(print, card)
        }
    }
}

/// Whether the goal names this card among those it wants in play.
fn named_in_play(goal: &Goal, print: &str, card: &Card) -> bool {
    match goal {
        Goal::InPlay { .. } => goal.may_tell_apart(print, card),
        Goal::And { parts } | Goal::Or { parts } => parts.iter().any(|g| named_in_play(g, print, card)),
        Goal::InHand { .. } | Goal::CanAttack { .. } | Goal::EnergyAttached { .. } => false,
    }
}

/// A play of a card's text.
#[derive(Clone)]
struct Run {
    text: Rc<Text>,
    /// Which of the text's plays.
    which: usize,
    /// The player's print whose text it is: the index in `Relevance::prints`.
    of: Option<usize>,
}

impl Run {
    /// The text's first play that is so.
    fn first(text: Rc<Text>, of: Option<usize>, is: impl Fn(&Play) -> bool) -> Option<Run> {
        let which = text.plays.iter().position(is)?;
        Some(Run { text, which, of })
    }
}

impl std::ops::Deref for Run {
    type Target = Play<'static>;

    fn deref(&self) -> &Play<'static> {
        &self.text.plays[self.which]
    }
}

/// Whether a place is in play.
fn in_play(at: At) -> bool {
    match at {
        At::Active | At::Bench | At::InPlay | At::Stack | At::Evolving(_) | At::Attached(_) | At::Stadium => {
            true
        }
        At::Hand | At::Deck | At::PlaceInDeck(_) | At::Discard | At::Prizes => false,
    }
}

/// Whether a card there is a Pokémon in play, or the top of one.
fn is_pokemon_spot(at: At) -> bool {
    in_play(at) && !matches!(at, At::Attached(_) | At::Stadium)
}

/// Whether the move takes only the card whose text it is, from outside play: with it in play, its Pokémon
/// moves with all its cards.
fn moves_its_own_card(m: &Move) -> bool {
    m.how == How::This && !in_play(m.from)
}

fn same_place(a: At, b: At) -> bool {
    std::mem::discriminant(&a) == std::mem::discriminant(&b)
}

/// Whether the move takes cards of any kind, of the player's choice, from their hand.
fn is_open_cost(m: &Move) -> bool {
    m.whose.yours() && m.from == At::Hand && !in_play(m.to) && m.cards.is_any() && m.how == How::Chosen
}

/// Whether the move takes cards of a kind from the player's hand.
fn is_cost_of_a_kind(m: &Move) -> bool {
    m.whose.yours() && m.from == At::Hand && !in_play(m.to) && !m.cards.is_any()
}

/// Whether the move brings one of the player's Benched Pokémon into the Active Spot.
fn switches(m: &Move) -> bool {
    m.whose.yours() && m.from == At::Bench && m.to == At::Active
}

/// Whether the move takes a whole Pokémon out of play, not a card off one.
fn leaves_play(m: &Move) -> bool {
    is_pokemon_spot(m.from) && m.from != At::Stack && !in_play(m.to)
}

/// Whether the move is a choice of the player's own cards from their deck, or from those a look saw.
fn searches_deck(m: &Move) -> bool {
    m.whose.yours() && m.from == At::Deck && m.how != How::Drawn
}

/// A card from outside play onto a Pokémon.
fn attaches(m: &Move) -> bool {
    m.whose.yours() && matches!(m.to, At::Attached(_)) && !in_play(m.from)
}

fn draws(m: &Move) -> bool {
    m.whose.yours() && m.how.by_chance()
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
            limits: BTreeSet::new(),
            fixed: Vec::new(),
            goal,
            player,
            prints,
            known: RefCell::default(),
        };
        let texts: Vec<Rc<Text>> = out.prints.iter().filter_map(|p| Some(out.text(p.3?))).collect();
        let plays = || texts.iter().flat_map(|text| &text.plays);
        out.places = texts.iter().any(|text| text.places());
        out.limits = plays()
            .chain(GAME.iter())
            .flat_map(|play| &play.limits)
            .copied()
            .collect();
        for needs in plays().flat_map(|play| &play.needs) {
            if let Needs::Fixed(condition) = needs
                && !out.fixed.contains(condition)
            {
                out.fixed.push(condition);
            }
        }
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

    /// Whether what the player does by using this card's text from there is read: every play of its
    /// text from there is supported. With no `from` the card gets into play by the game's own play (a
    /// Pokémon or an Energy from the hand), whatever its text says of a use from the hand: that is read
    /// when the card has a file, or needs none (`unread.rs`), and a part of it that isn't supported is
    /// left out there. So it is of a Stadium or a Tool, which have no use from the hand in their text.
    pub(super) fn is_read(&self, card: &Card, from: Option<At>) -> bool {
        let used = |play: &Play| Some(play.at) == from && play.fires.is_none();
        !is_unread(card)
            && cards::of(&card.id).is_none_or(|def| {
                let text = self.text(def);
                text.supported() || !text.plays.iter().any(used)
            })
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
            let Some(def) = cards::of(&card.id) else {
                for one in no_card_file(self.goal, card) {
                    if !out.contains(&one) {
                        out.push(one);
                    }
                }
                continue;
            };
            let ability = card.abilities.first().map(|a| a.name.clone());
            let text = self.text(def);
            let of_text = text.not_known.iter().map(|n| (ability.clone(), *n, true));
            let later = text.later.iter().map(|(p, n)| (p.map(String::from), *n, false));
            let costs = text.attack_costs.iter().map(|(attack, n)| {
                let asked = asks_for_attack(self.goal, &card.name, attack);
                (Some(attack.to_string()), *n, asked)
            });
            for (part, not_known, this_turn) in of_text.chain(later).chain(costs) {
                let one = NotSupported {
                    card: card.id.clone(),
                    part,
                    what: not_known.what,
                    this_turn,
                    wholly: not_known.wholly,
                };
                if !out.contains(&one) {
                    out.push(one);
                }
            }
        }
        // What a text asks of an earlier turn that the record doesn't say: the engine's answer.
        out.extend(s.unstated().into_iter().map(|one| NotSupported {
            card: one.card,
            part: one.part,
            what: one.fact.what(),
            this_turn: match one.matters {
                Matters::Now => true,
                Matters::ToAttacks => asks_to_attack(self.goal),
                Matters::Later => false,
            },
            wholly: one.fact.leaves_the_part_out(),
        }));
        out
    }

    /// What matters at the session's position.
    /// `draws`: a line from here may still go through a draw. `to_pay`: a choice may take a card just to pay
    /// with (`Relevant::pays`).
    pub(super) fn at(&self, s: &Session<'a>, draws: bool, to_pay: bool) -> Rc<Relevant> {
        profile!("forward: relevance");
        let mut turn = self.turn(s, draws, to_pay);
        // The engine is asked only where the answer is read: while who is Active matters.
        let relevant = self.of(turn.clone());
        if !relevant.active_may_matter {
            // Every test of the search checks that asking anyway changes nothing.
            #[cfg(test)]
            {
                turn.helps_retreat = self.helps_retreat(s);
                assert_eq!(self.of(turn), relevant, "read though who is Active can't matter");
            }
            return relevant;
        }
        turn.helps_retreat = self.helps_retreat(s);
        match turn.helps_retreat.is_empty() {
            true => relevant,
            false => self.of(turn),
        }
    }

    /// What matters in positions with this `Turn`.
    fn of(&self, turn: Turn<'a>) -> Rc<Relevant> {
        let Turn { draws, to_pay, .. } = turn;
        if let Some(known) = self.known.borrow().get(&turn) {
            return known.clone();
        }
        let mut active_may_matter = false;
        let mut walk = |turn: &Turn<'a>| {
            let relevant = self.walk(turn);
            active_may_matter |= relevant.active;
            relevant
        };
        let mut relevant = walk(&turn);
        if !to_pay {
            let with_them = Turn {
                to_pay: true,
                ..turn.clone()
            };
            relevant.more_to_pay = relevant != walk(&with_them);
        }
        if !draws {
            let with_draws = Turn {
                draws: true,
                ..turn.clone()
            };
            let with_draws = walk(&with_draws);
            relevant.more_with_draws = Relevant {
                more_to_pay: false,
                ..relevant.clone()
            } != with_draws;
            // The bound holds at any reach.
            relevant.out_of_prizes = with_draws.out_of_prizes;
        }
        relevant.active_may_matter = active_may_matter;
        let relevant = Rc::new(relevant);
        self.known.borrow_mut().insert(turn, relevant.clone());
        relevant
    }

    /// `Turn::helps_retreat`, by the engine.
    fn helps_retreat(&self, s: &Session<'a>) -> BTreeSet<(&'a str, &'a str)> {
        let state = s.state();
        let active = state.players[self.player as usize].active.as_ref();
        let top = active.and_then(|pk| state.print_of(*pk.stack.last()?));
        let Some(top) = top.and_then(|print| self.cards.of_print(print)) else {
            return BTreeSet::new();
        };
        let onto = self.that_evolve(&top.name).into_iter().map(|i| self.prints[i].0);
        onto.filter(|print| s.evolving_helps_retreat(self.player, print))
            .map(|print| (top.name.as_str(), print))
            .collect()
    }

    fn turn(&self, s: &Session<'a>, draws: bool, to_pay: bool) -> Turn<'a> {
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
        let attached = || mine().flat_map(|(pk, _)| pk.attached.iter().copied());
        let theirs = &state.players[1 - self.player as usize];
        let in_play = |p: &crate::game::state::PlayerState| {
            p.active.iter().chain(&p.bench).cloned().collect::<Vec<_>>()
        };
        let ahead = self.reader.steps(s.effects_ahead());
        let ahead: Vec<&Move> = ahead.iter().flat_map(|steps| &steps.does.moves).collect();
        let moved = |is: &dyn Fn(&Move) -> bool| {
            let passing = |c: &Card| ahead.iter().any(|m| is(m) && m.cards.passes(c));
            let prints = self.prints.iter().filter(|(_, _, c, _)| passing(c));
            prints.map(|(p, ..)| *p).collect()
        };
        let is_cost = |m: &Move| is_open_cost(m) || is_cost_of_a_kind(m);
        let mut turn = Turn {
            draws,
            to_pay,
            looking: s.looking(),
            prizes_unknown: !me.prizes.is_empty() && !has_seen_deck(state, self.player, state.turn),
            drawing: ahead.iter().any(|m| self::draws(m)),
            finding: moved(&searches_deck),
            attaching: moved(&attaches),
            costs_left: Vec::new(),
            taking: ahead.iter().any(|m| searches_to_hand(m)),
            arriving: {
                let from_outside =
                    |m: &&&Move| m.whose.yours() && is_pokemon_spot(m.to) && !self::in_play(m.from);
                let moves = ahead.iter().filter(from_outside);
                let used = s.ability_in_use().and_then(listed);
                let of = self.prints.iter().position(|(p, ..)| Some(*p) == used);
                let each = moves.flat_map(|m| {
                    let passing = (0..self.prints.len()).filter(move |&i| self.takes(m, of, i));
                    passing.map(|i| (self.prints[i].0, (m.from, m.to)))
                });
                each.collect()
            },
            reached: self
                .limits
                .iter()
                .filter(|limit| limit.reached(s, self.player))
                .copied()
                .collect(),
            fixed: self
                .fixed
                .iter()
                .map(|c| c.fixed_for_the_turn(state, self.cards, self.player) != Some(false))
                .collect(),
            lift_new: s.lift_to_evolve_once_played(),
            lift_evolved: s.lift_to_evolve_once_evolved(),
            lift_devolved: s.lift_to_evolve_once_devolved(),
            attached: attached().filter_map(listed).collect(),
            pending: s
                .card_being_played(self.player)
                .into_iter()
                .chain(s.ability_in_use())
                .filter_map(listed)
                .collect(),
            set_off: s.text_set_off().and_then(listed),
            using_stadium: s.stadium_in_use(),
            evolvable: mine()
                .map(|(pk, c)| (c.name.as_str(), s.lift_to_evolve(pk.stack[0])))
                .collect(),
            in_play: mine().map(|(_, c)| c.name.as_str()).collect(),
            several: {
                let mut seen = BTreeSet::new();
                let names = mine().map(|(_, c)| c.name.as_str());
                names.filter(|name| !seen.insert(*name)).collect()
            },
            stacked: mine()
                .flat_map(|(pk, _)| &pk.stack)
                .filter_map(|&id| card(id).map(|c| c.name.as_str()))
                .collect(),
            placed: !me.deck.top.is_empty() || !me.deck.bottom.is_empty(),
            helps_retreat: BTreeSet::new(),
            hurt: mine()
                .filter(|(pk, _)| pk.counters > 0)
                .map(|(_, c)| c.name.as_str())
                .collect(),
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
            on_pokemon: in_play(me)
                .iter()
                .chain(&in_play(theirs))
                .flat_map(|pk| &pk.attached)
                .filter_map(|&id| print(id))
                .filter(|print| cards::of(print).is_some())
                .collect(),
            theirs: in_play(theirs)
                .iter()
                .filter_map(|pk| print(*pk.stack.last()?))
                .collect(),
        };
        let made: Vec<Run> = self.being_made(&turn).collect();
        let is_left = |m: &Move| is_cost(m) && ahead.contains(&m);
        turn.costs_left = made
            .iter()
            .map(|run| run.moves().map(is_left).collect())
            .collect();
        turn
    }

    /// The position with every card that may still get into play.
    fn now<'t>(&self, turn: &'t Turn<'a>) -> Now<'a, 't> {
        let mut now = Now {
            turn,
            arrives: vec![Vec::new(); self.prints.len()],
            game: Vec::new(),
            runs: Vec::new(),
            stadium_runs: Vec::new(),
        };
        loop {
            now.game = GAME.iter().filter(|play| self.usable(play, None, &now)).collect();
            now.runs = (0..self.prints.len()).map(|i| self.runs(&now, i)).collect();
            now.stadium_runs = self.stadium_runs(&now);
            let runs = now.runs.iter().flatten().chain(&now.stadium_runs);
            let game = now.game.iter().map(|play| (None, *play));
            let plays = game.chain(runs.map(|run| (run.of, &**run)));
            let mut joins: Vec<(usize, (At, At))> = Vec::new();
            for (i, (print, _, card, _)) in self.prints.iter().enumerate() {
                for &(_, (from, to)) in turn.arriving.iter().filter(|(p, _)| p == print) {
                    let known = now.arrives[i].contains(&(from, to)) || joins.contains(&(i, (from, to)));
                    if !known && self.puts_on(to, card, &now) {
                        joins.push((i, (from, to)));
                    }
                }
            }
            for (of, m) in plays.flat_map(|(of, play)| play.moves().map(move |m| (of, m))) {
                let already_there = in_play(m.from) && m.from != At::Stack;
                if !m.whose.yours() || !in_play(m.to) || already_there {
                    continue;
                }
                let arrival = (m.from, m.to);
                for (i, (_, _, card, _)) in self.prints.iter().enumerate() {
                    if self.takes(m, of, i)
                        && !now.arrives[i].contains(&arrival)
                        && !joins.contains(&(i, arrival))
                        && self.lands(m, card, &now)
                    {
                        joins.push((i, arrival));
                    }
                }
            }
            if joins.is_empty() {
                return now;
            }
            for (i, arrival) in joins {
                now.arrives[i].push(arrival);
            }
        }
    }

    /// Whether the move, of a play of the player's print `of` (`None`: of no card of theirs), takes cards of
    /// this print.
    fn takes(&self, m: &Move, of: Option<usize>, i: usize) -> bool {
        m.cards.passes(self.prints[i].2) && (!moves_its_own_card(m) || of == Some(i))
    }

    /// Whether the move can put the card there: on a Pokémon that may evolve into it, by the
    /// engine's word for those in play and for one that comes into play or evolves first.
    fn lands(&self, m: &Move, card: &Card, now: &Now<'a, '_>) -> bool {
        match (m.from, m.to) {
            (At::Stack, to) if !matches!(to, At::Evolving(_)) => now.stacked.contains(card.name.as_str()),
            _ => self.puts_on(m.to, card, now),
        }
    }

    /// Whether the search may put the card there: not one nobody has read into play. For a move that
    /// puts it on a Pokémon, whether there may be one for it to go on.
    fn puts_on(&self, to: At, card: &Card, now: &Now<'a, '_>) -> bool {
        if in_play(to) && is_unread(card) {
            return false;
        }
        !matches!(to, At::Evolving(_)) || self.evolves_from(to, card, now).next().is_some()
    }

    /// The names of the player's Pokémon this card may be put on top of, this turn.
    fn evolves_from<'s>(
        &'s self,
        to: At,
        card: &'s Card,
        now: &'s Now<'a, '_>,
    ) -> impl Iterator<Item = &'a str> + 's {
        let onto = match to {
            At::Evolving(onto) => Some(onto),
            _ => None,
        };
        onto.into_iter().flat_map(move |onto| {
            self.pairs(onto, card, now)
                .filter(move |&(name, lift)| self.may_evolve(onto, name, lift, card, now))
                .map(|(name, _)| name)
        })
    }

    /// The names of the player's Pokémon this card evolves, those in play and those that may still
    /// come, evolve or be devolved, each with what an effect has to lift for it to evolve then.
    fn pairs<'s>(
        &'s self,
        onto: Onto,
        card: &'s Card,
        now: &'s Now<'a, '_>,
    ) -> impl Iterator<Item = (&'a str, Option<Lifts>)> + 's {
        let mine = self.prints.iter().enumerate();
        let new = mine.flat_map(|(i, (_, _, c, _))| now.once_there(i).map(|lift| (c.name.as_str(), lift)));
        // A card under another, once a play takes that one off.
        let taken_off = |m: &Move| m.whose.yours() && m.from == At::Stack;
        let devolves = self.any_run(now, |run| run.moves().any(taken_off));
        let come = self.prints.iter().zip(&now.arrives);
        let come = come.filter(|(_, arrives)| arrives.iter().any(|(_, to)| is_pokemon_spot(*to)));
        let under = now
            .stacked
            .iter()
            .copied()
            .chain(come.map(|(p, _)| p.2.name.as_str()));
        let devolved = under
            .filter(move |_| devolves)
            .map(|name| (name, now.lift_devolved));
        let all = now.evolvable.iter().copied().chain(new).chain(devolved);
        all.filter(move |(name, _)| onto.takes(self.cards, card, name))
    }

    /// Whether a Pokémon of this name may evolve into the card once `lift` of the timing rule is
    /// lifted: it needs no lift, the play isn't bound by the rule, or an effect that lifts it for
    /// the two is in force or may still be. One that skips the Stage 1 sets the rule's limits in its
    /// own text, which nothing lifts (`turn::can_evolve_now`).
    fn may_evolve(
        &self,
        onto: Onto,
        name: &str,
        lift: Option<Lifts>,
        card: &Card,
        now: &Now<'a, '_>,
    ) -> bool {
        let Some(lift) = lift else { return true };
        match onto {
            Onto::EvolvesFromAnyTurn => true,
            Onto::SkippingStage1 => false,
            Onto::EvolvesFrom => {
                let mut mine = self.prints.iter().enumerate();
                let of_mine = mine.any(|(i, (_, _, holder, def))| {
                    def.is_some_and(|def| {
                        let text = self.text(def);
                        text.supported()
                            && text.lasting.iter().any(|lasting| {
                                self.lets_evolve(lasting, &holder.name, name, lift, card)
                                    && self.may_be_in_force(lasting, i, now)
                            })
                    })
                });
                let on_table = |text: Rc<Text>| {
                    let mut lasting = text.lasting.iter();
                    lasting.any(|l| {
                        l.evolves.is_some_and(|early| !early.this)
                            && self.lets_evolve(l, "", name, lift, card)
                            && l.needs.iter().all(|needs| self.could_hold(needs, now))
                    })
                };
                of_mine
                    || [&now.stadium, &now.on_pokemon, &now.theirs]
                        .into_iter()
                        .any(|prints| self.texts_of(prints).any(on_table))
            }
        }
    }

    /// Whether the effect, of a card named `holder`, lifts this much of the timing rule for a Pokémon
    /// of this name evolving into the card.
    fn lets_evolve(&self, lasting: &Lasting, holder: &str, name: &str, lift: Lifts, card: &Card) -> bool {
        lasting.evolves.is_some_and(|early| {
            early.lifts >= lift
                && early.into.passes(card)
                && self.any_named(name, early.from)
                && (!early.this || lasting.at != At::InPlay || holder == name)
        })
    }

    /// Whether the effect of this card of the player's is in force, or may be before the turn ends.
    fn may_be_in_force(&self, lasting: &Lasting, i: usize, now: &Now<'a, '_>) -> bool {
        self.placed(lasting.at, i, now) && lasting.needs.iter().all(|needs| self.could_hold(needs, now))
    }

    /// Whether the effect, of a card named `holder`, lets a Pokémon evolve into a card wanted in play
    /// that the timing rule would stop.
    fn lets_a_wanted_one_evolve(
        &self,
        lasting: &Lasting,
        holder: &str,
        now: &Now<'a, '_>,
        w: &Wants<'a>,
    ) -> bool {
        let by_the_rules = |i: usize| {
            now.arrives[i]
                .iter()
                .any(|(_, to)| *to == At::Evolving(Onto::EvolvesFrom))
        };
        lasting.evolves.is_some()
            && self.prints.iter().enumerate().any(|(i, (print, _, card, _))| {
                w.in_play.contains(print)
                    && by_the_rules(i)
                    && self.pairs(Onto::EvolvesFrom, card, now).any(|(name, lift)| {
                        lift.is_some_and(|lift| self.lets_evolve(lasting, holder, name, lift, card))
                    })
            })
    }

    /// Whether a Pokémon of this print is in play or may be before the turn ends.
    fn in_play_this_turn(&self, now: &Now<'a, '_>, i: usize) -> bool {
        now.in_play.contains(self.prints[i].2.name.as_str()) || now.comes_into_play(i)
    }

    /// Whether the goal, or this part of it, wants this card of the player's in play. For Energy in
    /// total, only what can still be there tells two Pokémon apart: an Energy that is attached or may be,
    /// and another Pokémon in play or to come.
    fn goal_wants_in_play(&self, goal: &Goal, now: &Now<'a, '_>, i: usize) -> bool {
        let (print, _, card, _) = self.prints[i];
        let favors = |types: &[String]| {
            let more = |e: &Card| {
                let here = counted_on(types, e, card);
                let less = |other: &Card| counted_on(types, e, other) < here;
                let mut others = self.prints.iter().enumerate();
                others.any(|(j, p)| self.in_play_this_turn(now, j) && less(p.2))
            };
            self.may_be_attached(now).any(more)
        };
        wants_in_play(goal, print, card, &favors)
    }

    /// The player's cards that are attached to a Pokémon, or may be before the turn ends.
    fn may_be_attached(&self, now: &Now<'a, '_>) -> impl Iterator<Item = &'a Card> {
        let mine = self.prints.iter().enumerate();
        mine.filter(|(i, _)| self.placed(At::Attached(On::Any), *i, now))
            .map(|(_, p)| p.2)
    }

    /// The graph, from the goal back, until nothing more joins.
    fn walk(&self, turn: &Turn<'a>) -> Relevant {
        let now = &self.now(turn);
        let mut w = Wants::default();
        for (i, (print, _, card, _)) in self.prints.iter().enumerate() {
            if wants_in_hand(self.goal, print, card) {
                w.loose.insert(print);
            }
            if self.goal_wants_in_play(self.goal, now, i) && self.in_play_this_turn(now, i) {
                w.in_play.insert(print);
            }
        }
        self.want_used(&mut w, |print, card| wants_used(self.goal, print, card));
        let comes = |part: &Goal| {
            let mut mine = 0..self.prints.len();
            mine.any(|i| self.goal_wants_in_play(part, now, i) && self.in_play_this_turn(now, i))
        };
        let reads = goal_reads(self.goal, &comes);
        (w.active, w.energy) = (reads.active, reads.energy);
        loop {
            let before = w.size();
            // Its Ability is off only while it is Active, so who is Active matters; also for one
            // that a card wanted in play is put on, and one that a play may bring in later.
            if self.abilities_off(turn) && self.wanted_active(now, &w) {
                w.active = true;
            }
            for i in 0..self.prints.len() {
                self.card(now, i, &mut w);
            }
            // As `needs` wants them for a play still to be made.
            if w.attached() {
                self.want_used(&mut w, |print, _| now.attaching.contains(print));
            }
            self.on_the_table(now, &mut w);
            // As `needs` reads the costs of a play still to be made that helps. What the player can't leave runs
            // whatever the play still brings, so cards of a kind that it takes aren't alike with others.
            for (run, left) in self.being_made(now).zip(&now.costs_left) {
                let wanted = self.wanted_steps(&run, run.of, now, &w);
                let is_left = |m: &&Move| run.moves().zip(left).any(|(cost, left)| *left && cost == *m);
                for m in wanted.iter().flat_map(|steps| &steps.does.moves).filter(is_left) {
                    self.want_to_pay(m, &mut w);
                }
                let runs_anyway = run.cant_be_left().flat_map(|steps| &steps.does.moves);
                for m in runs_anyway.filter(is_left).filter(|m| is_cost_of_a_kind(m)) {
                    self.want_passing(m.cards, &mut w);
                }
            }
            if w.size() == before {
                break;
            }
        }
        let own = |set: &BTreeSet<&str>| set.iter().map(|p| p.to_string()).collect::<BTreeSet<Print>>();
        // What may take a card to pay with.
        let takers = match w.open_cost && now.to_pay {
            true => self.takers(now, &w),
            false => Vec::new(),
        };
        let pays = w.open_cost && now.to_pay && (now.taking || !takers.is_empty());
        let roomy = self.roomy_searches(now, &w, takers);
        let ignored = self.kinds(turn, &roomy, &w);
        let out_of_prizes = self.out_of_prizes(now, &w);
        Relevant {
            more_with_draws: false,
            more_to_pay: false,
            deck: self.deck_kinds(now, &w, &ignored, &roomy, &out_of_prizes),
            ignored,
            roomy,
            pays,
            in_play: own(&w.in_play),
            plays: own(&w.plays),
            active: w.active,
            active_may_matter: w.active,
            brought_in: self.brought_in(now, &w).into_iter().map(String::from).collect(),
            energy: w.energy,
            hand_size: w.hand_size,
            out_of_prizes,
            worth_discarding: self.worth_discarding(now, &w),
        }
    }

    /// `Relevant::brought_in`: while the retreat may still be made, the Pokémon in play or to come
    /// that a play may bring in as they are, or as what they may evolve into.
    fn brought_in(&self, now: &Now<'a, '_>, w: &Wants<'a>) -> BTreeSet<&'a str> {
        let retreats = |play: &Play| play.at == At::Active && play.moves().any(switches);
        if !w.active || !now.game.iter().any(|play| retreats(play)) {
            return BTreeSet::new();
        }
        let comes_in = self.comes_in(now, w);
        let passes = |card: &Card| comes_in.iter().any(|which| which.passes(card));
        let mut out: BTreeSet<&'a str> = self
            .prints
            .iter()
            .filter(|p| passes(p.2))
            .map(|p| p.2.name.as_str())
            .collect();
        loop {
            let cards = self.prints.iter().zip(&now.arrives);
            let from: Vec<&'a str> = cards
                .filter(|(p, _)| out.contains(p.2.name.as_str()))
                .flat_map(|(p, arrives)| {
                    arrives
                        .iter()
                        .flat_map(move |(_, to)| self.evolves_from(*to, p.2, now))
                })
                .collect();
            let before = out.len();
            out.extend(from);
            if out.len() == before {
                return out;
            }
        }
    }

    /// The Benched Pokémon a play other than the retreat may bring into the Active Spot: by a
    /// switch, or by the Active leaving play. A Pokémon that takes itself out of play has to be the
    /// Active first: it is, as it is or once evolved, or one of the others here brings it in, or the
    /// retreat does.
    fn comes_in(&self, now: &Now<'a, '_>, w: &Wants<'a>) -> Vec<&'static Filter> {
        let mut out: Vec<&'static Filter> = Vec::new();
        let runs = self.runs_left(now, w);
        let active = now.active.and_then(|p| self.cards.of_print(p));
        let mut actives: BTreeSet<&'a str> = BTreeSet::new();
        actives.extend(active.iter().flat_map(|c| self.may_become(&c.name, now, w)));
        loop {
            // One Knocked Out leaves the Active Spot to any.
            if !out.contains(&&ANY) && actives.iter().any(|name| self.may_be_knocked_out(name, now)) {
                out.push(&ANY);
            }
            for run in &runs {
                for m in run.moves().filter(|m| m.whose.yours()) {
                    let is_active = |i: usize| actives.contains(self.prints[i].2.name.as_str());
                    let this = || m.how != How::This || run.of.is_none_or(is_active);
                    let brings = match switches(m) {
                        true => m.cards,
                        false if leaves_play(m) && m.from != At::Bench && this() => &ANY,
                        false => continue,
                    };
                    if !out.contains(&brings) {
                        out.push(brings);
                    }
                }
            }
            let before = actives.len();
            let brought = |c: &Card| out.iter().any(|which| which.passes(c));
            for (.., card, _) in self.prints.iter().filter(|p| brought(p.2)) {
                if !actives.contains(card.name.as_str()) {
                    actives.extend(self.may_become(&card.name, now, w));
                }
            }
            if actives.len() == before {
                return out;
            }
        }
    }

    /// Whether a Pokémon wanted in play is the Active, as it is or once evolved, or may become it by a
    /// play other than the retreat.
    fn wanted_active(&self, now: &Now<'a, '_>, w: &Wants<'a>) -> bool {
        now.active.is_some_and(|p| self.becomes_wanted(p, now, w)) || {
            let comes_in = self.comes_in(now, w);
            let brought = |c: &Card| comes_in.iter().any(|which| which.passes(c));
            let mut mine = self.prints.iter();
            mine.any(|(print, _, card, _)| brought(card) && self.becomes_wanted(print, now, w))
        }
    }

    /// Whether this Pokémon in play is wanted there, or may evolve into one that is.
    fn becomes_wanted(&self, print: &str, now: &Now<'a, '_>, w: &Wants<'a>) -> bool {
        let name = self.cards.of_print(print).map(|c| c.name.as_str());
        w.in_play.contains(print) || name.is_some_and(|name| !self.evolves_into(name, now, w).is_empty())
    }

    /// The names of the cards wanted in play that may be put on a Pokémon of this name.
    fn evolves_into(&self, name: &str, now: &Now<'a, '_>, w: &Wants<'a>) -> Vec<&'a str> {
        let cards = self.prints.iter().zip(&now.arrives);
        let onto_it = cards.filter(|((print, _, card, _), arrives)| {
            let onto = |(_, to): &(At, At)| self.evolves_from(*to, card, now).any(|from| from == name);
            w.in_play.contains(print) && arrives.iter().any(onto)
        });
        onto_it.map(|(p, _)| p.2.name.as_str()).collect()
    }

    /// Whether a play may end that a Pokémon of this name in play (on the Bench if `bench`) is
    /// `so`: it leaves play, becomes the Active, or evolves or is devolved into one that isn't. A
    /// need that holds by it now is then still wanted: a draw before that has to tell another such
    /// Pokémon apart.
    fn may_end(
        &self,
        name: &'a str,
        bench: bool,
        now: &Now<'a, '_>,
        w: &Wants<'a>,
        so: impl Fn(&Card) -> bool,
    ) -> bool {
        let named = |name: &str| self.cards.named(name);
        // It leaves play, or evolves or is devolved into one that isn't, or that may.
        let leaves = |name: &'a str| {
            let mut becomes = self.may_become(name, now, w).into_iter();
            becomes.any(|as_one| {
                self.may_leave_play(as_one, now) || (as_one != name && !named(as_one).iter().all(|c| so(c)))
            })
        };
        let becomes_active = || {
            let comes_in = self.comes_in(now, w);
            w.active
                || named(name)
                    .iter()
                    .any(|c| comes_in.iter().any(|which| which.passes(c)))
        };
        // One is Active at a time: with two that are so and stay so in play, one stays on the Bench.
        let alone = || self.fewer_than_two(now, |n| named(n).iter().all(|c| so(c)) && !leaves(n));
        leaves(name) || (bench && becomes_active() && alone())
    }

    /// Whether the player has fewer than two such Pokémon in play, by name.
    fn fewer_than_two(&self, now: &Now<'a, '_>, such: impl Fn(&'a str) -> bool) -> bool {
        let names = now.in_play.iter().copied().filter(|name| such(name));
        names
            .map(|name| 1 + now.several.contains(name) as u32)
            .sum::<u32>()
            < 2
    }

    /// The names a Pokémon of this name in play may have before the turn ends: its own, and those
    /// it evolves into (a card wanted in play) or is devolved into, one after another.
    fn may_become(&self, name: &'a str, now: &Now<'a, '_>, w: &Wants<'a>) -> Vec<&'a str> {
        let mut out = vec![name];
        let mut at = 0;
        while let Some(&name) = out.get(at) {
            at += 1;
            let evolved = self.evolves_into(name, now, w);
            let cards = self.cards.named(name);
            let devolved = match self.any_run(now, |run| self.takes_cards_off(run, name)) {
                true => cards.iter().filter_map(|c| c.evolves_from.as_deref()).collect(),
                false => Vec::new(),
            };
            for next in evolved.into_iter().chain(devolved) {
                if !out.contains(&next) {
                    out.push(next);
                }
            }
        }
        out
    }

    /// Whether the play may take a card of this name off the Pokémon it is the top card of: out of play,
    /// not the card under it that is the Pokémon again.
    fn takes_cards_off(&self, run: &Run, name: &str) -> bool {
        let cards = self.cards.named(name);
        let off = |m: &&Move| m.whose.yours() && m.from == At::Stack && !in_play(m.to);
        let mut moves = run.moves().filter(off);
        moves.any(|m| cards.iter().any(|c| m.cards.passes(c)))
    }

    /// Whether a play that can still be made may Knock Out one of the player's Pokémon of this name:
    /// one that moves or places damage counters, or with counters on it now, one that devolves it, or
    /// any that starts or ends a change of HP.
    fn may_be_knocked_out(&self, name: &str, now: &Now<'a, '_>) -> bool {
        let hurt = now.hurt.contains(name);
        let knocks_out = |run: &Run| {
            run.not_known().is_some_and(|n| match n.knocks_out {
                KnocksOut::Any => true,
                KnocksOut::Hurt => hurt,
                KnocksOut::HurtDevolved => hurt && self.takes_cards_off(run, name),
            })
        };
        self.fires_knock_out || self.any_run(now, knocks_out) || (hurt && self.hp_may_change(now))
    }

    /// Whether a play that can still be made may take a Pokémon of this name out of play.
    fn may_leave_play(&self, name: &str, now: &Now<'a, '_>) -> bool {
        self.may_be_knocked_out(name, now)
            || self.any_run(now, |run| {
                run.moves().any(|m| {
                    let this = |i: usize| self.prints[i].2.name == name;
                    let which = || match m.how {
                        How::This => run.of.is_some_and(this),
                        _ => self.cards.named(name).iter().any(|c| m.cards.passes(c)),
                    };
                    m.whose.yours() && leaves_play(m) && which()
                })
            })
    }

    fn any_run(&self, now: &Now<'a, '_>, is: impl Fn(&Run) -> bool) -> bool {
        now.runs.iter().flatten().chain(&now.stadium_runs).any(is)
    }

    /// Adds what this card gives and needs, by what is wanted so far.
    fn card(&self, now: &Now<'a, '_>, i: usize, w: &mut Wants<'a>) {
        let (print, _, card, def) = self.prints[i];
        let covered = self.covered(now, i, w);
        // To be put into play it has to come from somewhere.
        if w.in_play.contains(print) && !(covered && !self.goal_wants_in_play(self.goal, now, i)) {
            w.loose.insert(print);
        }
        self.evolves_to_free(now, i, w);
        for play in &now.game {
            self.played_by_the_rules(play, now, i, w);
        }
        let Some(def) = def else { return };
        for run in &now.runs[i] {
            if !self.helps(run, run.of, now, w) {
                continue;
            }
            self.needs(run, run.of, now, w);
            w.plays.insert(print);
            if run.at == At::InPlay {
                w.in_play.insert(print);
            }
            if !covered {
                w.loose.insert(print);
            }
        }
        let text = self.text(def);
        let supported = |lasting: &&Lasting| lasting.own_attack || text.supported();
        for lasting in text.lasting.iter().filter(supported) {
            let gives = lasting.changes.iter().any(|c| self.gives(*c, now, w))
                || self.lets_a_wanted_one_evolve(lasting, &card.name, now, w);
            if gives && self.placed(lasting.at, i, now) {
                for needs in &lasting.needs {
                    self.want(needs, now, w);
                }
                w.plays.insert(print);
                w.loose.insert(print);
                if lasting.at == At::InPlay {
                    w.in_play.insert(print);
                }
            }
        }
    }

    /// Wants this card, and in play, when a play that can still be made may put it on top of a Pokémon
    /// and that may free the Active: the game's own evolving, or an effect.
    fn evolves_to_free(&self, now: &Now<'a, '_>, i: usize, w: &mut Wants<'a>) {
        let (print, _, card, _) = self.prints[i];
        let frees = |m: &Move| {
            m.whose.yours()
                && matches!(m.to, At::Evolving(_))
                && m.cards.passes(card)
                && self.may_be_at(m.from, now, i)
                && self.frees_the_active(m.to, now, print, card)
        };
        let by_the_rules = || now.game.iter().any(|play| play.moves().any(frees));
        let by_an_effect = || self.any_run(now, |run| run.moves().any(frees));
        if w.active && (by_the_rules() || by_an_effect()) {
            w.loose.insert(print);
            w.in_play.insert(print);
        }
    }

    /// Adds what the game's own play of this card from the hand gives and needs.
    fn played_by_the_rules(&self, play: &Play<'static>, now: &Now<'a, '_>, i: usize, w: &mut Wants<'a>) {
        let (print, _, card, _) = self.prints[i];
        let from_hand = |m: &&Move| m.from == At::Hand && m.cards.passes(card) && self.lands(m, card, now);
        let Some(m) = play.moves().find(from_hand) else {
            return;
        };
        let there = match m.to {
            // Any Energy pays a Retreat Cost or an attack's.
            At::Attached(_) => w.attached() && card.kind == Kind::Energy,
            At::Bench => w.bench_count,
            // Wanted in play already when it may free the Active (`evolves_to_free`).
            At::Evolving(_) => false,
            // The goal's own Stadium.
            At::Stadium => named_in_play(self.goal, print, card),
            At::Hand
            | At::Deck
            | At::PlaceInDeck(_)
            | At::Discard
            | At::Prizes
            | At::Active
            | At::InPlay
            | At::Stack => false,
        };
        // What else the play does: a Stadium replaces the one in play, which may be in the way.
        let besides = |other: &Move<'static>| other.from != At::Hand && self.move_helps(other, None, now, w);
        let besides = play.moves().any(besides);
        if there || besides {
            w.loose.insert(print);
        }
        if there && is_pokemon_spot(m.to) {
            w.in_play.insert(print);
        }
        if besides || (there && m.to == At::Stadium) {
            w.plays.insert(print);
        }
        if there || besides || w.in_play.contains(print) || w.plays.contains(print) {
            for needs in &play.needs {
                self.want(needs, now, w);
            }
            self.want_one_to_evolve(m.to, card, now, w);
        }
    }

    /// Adds the Pokémon that may come into play and then have the card put on top of them by a move
    /// there. One in play already doesn't make up for them: it may evolve first, and another card like
    /// this one would still want one.
    fn want_one_to_evolve(&self, to: At, card: &Card, now: &Now<'a, '_>, w: &mut Wants<'a>) {
        let At::Evolving(onto) = to else { return };
        for (i, (print, _, c, _)) in self.prints.iter().enumerate() {
            let name = c.name.as_str();
            let may = |lift| self.may_evolve(onto, name, lift, card, now);
            if onto.takes(self.cards, card, name) && now.once_there(i).any(may) {
                w.loose.insert(print);
                w.in_play.insert(print);
            }
        }
    }

    /// Adds what the game's plays with no card from the hand (the retreat) and the Stadium in
    /// play, whoever's it is, give and need.
    fn on_the_table(&self, now: &Now<'a, '_>, w: &mut Wants<'a>) {
        for play in now.game.iter().filter(|play| play.at != At::Hand) {
            if self.helps(play, None, now, w) {
                self.needs(play, None, now, w);
            }
        }
        for run in &now.stadium_runs {
            if self.helps(run, run.of, now, w) {
                self.needs(run, run.of, now, w);
            }
        }
        for text in self.texts_of(&now.stadium) {
            for lasting in &text.lasting {
                if lasting.changes.iter().any(|c| self.gives(*c, now, w))
                    || self.lets_a_wanted_one_evolve(lasting, "", now, w)
                {
                    for needs in &lasting.needs {
                        self.want(needs, now, w);
                    }
                }
            }
        }
    }

    /// The plays of the Stadium in play's text that can still be made.
    fn stadium_runs(&self, now: &Now<'a, '_>) -> Vec<Run> {
        let mut out = Vec::new();
        for text in self.texts_of(&now.stadium) {
            for which in 0..text.plays.len() {
                let run = Run {
                    text: text.clone(),
                    which,
                    of: None,
                };
                if run.at == At::Stadium && self.usable(&run, None, now) {
                    out.push(run);
                }
            }
        }
        out
    }

    /// The plays of this card that can still be made this turn: none of a text not supported.
    fn runs(&self, now: &Now<'a, '_>, i: usize) -> Vec<Run> {
        let Some(def) = self.prints[i].3 else {
            return Vec::new();
        };
        let text = self.text(def);
        if !text.supported() {
            return Vec::new();
        }
        let run = |which| Run {
            text: text.clone(),
            which,
            of: Some(i),
        };
        (0..text.plays.len())
            .map(run)
            .filter(|run| self.usable(run, Some(i), now))
            .collect()
    }

    /// Whether the play can still be made this turn: its limits aren't reached, what it needs could
    /// hold, and its card (`None`: no card of the player's own) can be where it is used from, or
    /// make the move that fires it.
    fn usable(&self, play: &Play<'static>, of: Option<usize>, now: &Now<'a, '_>) -> bool {
        if play.limits.iter().any(|limit| now.reached.contains(limit))
            || !play.needs.iter().all(|needs| self.could_hold(needs, now))
        {
            return false;
        }
        let Some(i) = of else { return true };
        match &play.fires {
            Some(Fires::Moved { from, to }) => now.arrives[i]
                .iter()
                .any(|(f, t)| same_place(*t, *to) && from.is_none_or(|from| from == *f)),
            // A card in the hand is no Pokémon in play that has used it: each copy has its own use.
            None if play.at != At::Hand && play.limits.iter().any(|limit| limit.each_pokemon()) => {
                now.ready.contains(self.prints[i].2.name.as_str()) || now.comes_into_play(i)
            }
            Some(Fires::Benched(_)) | None => self.placed(play.at, i, now),
        }
    }

    /// Whether the card is there, for a play or an effect in force from there, or may get there.
    fn placed(&self, at: At, i: usize, now: &Now<'a, '_>) -> bool {
        let (print, _, card, _) = self.prints[i];
        let there = match at {
            At::Hand | At::Deck | At::PlaceInDeck(_) | At::Discard | At::Prizes => true,
            At::Attached(_) => now.attached.contains(print),
            At::Stadium => now.stadium.contains(card.id.as_str()),
            At::Active | At::Bench | At::InPlay | At::Stack | At::Evolving(_) => {
                return self.in_play_this_turn(now, i);
            }
        };
        there || now.arrives[i].iter().any(|(_, to)| same_place(*to, at))
    }

    /// Whether this holds, or could before the turn ends by what the player can still do.
    fn could_hold(&self, needs: &Needs, now: &Now<'a, '_>) -> bool {
        let mine = || self.prints.iter().enumerate();
        match needs {
            Needs::Passing {
                filter,
                bench: _,
                most: _,
            } => {
                now.in_play.iter().any(|name| self.any_named(name, filter))
                    || mine().any(|(i, (_, _, c, _))| filter.passes(c) && now.comes_into_play(i))
            }
            Needs::Stadium(name) => {
                self.stadium_is(name, now)
                    || mine().any(|(i, (_, _, c, _))| c.name == *name && self.placed(At::Stadium, i, now))
            }
            Needs::Fixed(condition) => {
                let at = self.fixed.iter().position(|c| c == condition);
                at.is_none_or(|at| now.fixed[at])
            }
            // The opponent's Pokémon in play don't change on the player's turn, but for which is Active.
            Needs::TheirActive(filter) => {
                let passes = |p: &&str| self.cards.of_print(p).is_some_and(|c| filter.passes(c));
                now.theirs.iter().any(passes)
            }
            // The table changes with the plays, and the engine says when it holds.
            Needs::ThisActive
            | Needs::ThisHas(_)
            | Needs::HandSize
            | Needs::Bench(_)
            | Needs::Room(_)
            | Needs::Judged(_)
            | Needs::Prizes
            | Needs::Earlier(..) => true,
        }
    }

    fn stadium_is(&self, name: &str, now: &Now<'a, '_>) -> bool {
        let is = |p: &&str| self.cards.of_print(p).is_some_and(|c| c.name == name);
        now.stadium.iter().any(is)
    }

    /// Whether evolving into this card may let the Active retreat when it can't, or for less. For the
    /// Active as the board is, the engine says (`Turn::helps_retreat`). For what may still come before the card is
    /// put on, the cards do: another Pokémon that may be the Active by then takes the card's
    /// Retreat Cost, printed and as effects that may come change it, and an Energy that may be
    /// attached may provide more on it.
    fn frees_the_active(&self, to: At, now: &Now<'a, '_>, print: &'a str, card: &Card) -> bool {
        self.evolves_from(to, card, now).any(|name| {
            let printed = |from: &Card| card.retreat.unwrap_or(0) < from.retreat.unwrap_or(0);
            let pays_more = |from: &Card| {
                let mut energy = self.may_be_attached(now);
                energy.any(|e| units_on(e, card) > units_on(e, from))
            };
            let cheaper =
                |from: &Card| printed(from) || pays_more(from) || self.an_effect_favors(card, from, now);
            now.helps_retreat.contains(&(name, print))
                || self.cards.named(name).iter().any(|from| cheaper(from))
        })
    }

    /// The player's prints that some way to evolve puts on a Pokémon of this name.
    fn that_evolve(&self, name: &str) -> Vec<usize> {
        let ways = [Onto::EvolvesFrom, Onto::EvolvesFromAnyTurn, Onto::SkippingStage1];
        let goes = |card: &Card| ways.iter().any(|onto| onto.takes(self.cards, card, name));
        (0..self.prints.len())
            .filter(|&i| goes(self.prints[i].2))
            .collect()
    }

    /// Whether an effect that is in force, or may be before the turn ends, tells the two Pokémon
    /// apart to the new one's gain: it makes the Retreat Cost less for what passes, and only the new one
    /// does, or more, and only the old one does. One only for Pokémon on the Bench never frees the
    /// Active.
    fn an_effect_favors(&self, new: &Card, old: &Card, now: &Now<'a, '_>) -> bool {
        let favors = |lasting: &Lasting| {
            let changes = |change| lasting.changes.contains(&change);
            lasting.needs.iter().any(|needs| match needs {
                Needs::Passing {
                    filter, bench: false, ..
                } => match (filter.passes(new), filter.passes(old)) {
                    (true, false) => changes(Change::RetreatLess),
                    (false, true) => changes(Change::RetreatMore),
                    (true, true) | (false, false) => false,
                },
                _ => false,
            })
        };
        let mine = self.prints.iter().enumerate().any(|(i, (_, _, _, def))| {
            def.is_some_and(|def| {
                let text = self.text(def);
                let mut lasting = text.lasting.iter();
                text.supported() && lasting.any(|l| favors(l) && self.placed(l.at, i, now))
            })
        });
        let others = [&now.stadium, &now.on_pokemon, &now.theirs];
        mine || others
            .into_iter()
            .any(|prints| self.texts_of(prints).any(|text| text.lasting.iter().any(favors)))
    }

    /// Whether a copy in play already gives all this Pokémon could: what it does is limited for
    /// all copies together, and one that hasn't used it is in play and stays there as it is whatever
    /// is played (`may_end`). None does while an effect may take the Active's Abilities away: that copy
    /// may be the Active, where its Ability can't be used.
    fn covered(&self, now: &Now<'a, '_>, i: usize, w: &Wants<'a>) -> bool {
        let (_, _, card, def) = self.prints[i];
        now.ready.contains(card.name.as_str())
            && !self.abilities_off(now)
            && !self.may_end(&card.name, false, now, w, |c| c.name == card.name)
            && def.is_some_and(|def| {
                self.text(def).plays.iter().any(|play| {
                    let shared = |limit: &Limit| !limit.each_pokemon();
                    play.at == At::InPlay && play.fires.is_none() && play.limits.iter().any(shared)
                })
            })
    }

    /// Whether the steps at `at` leave more cards in the hand than they take from it, and so does a way
    /// through the play that has them. A play that runs when its card (`of`) comes from the hand takes that card too,
    /// unless the card is wanted there anyway.
    fn gains(
        &self,
        play: &Play<'static>,
        at: usize,
        of: Option<usize>,
        now: &Now<'a, '_>,
        w: &Wants<'a>,
    ) -> bool {
        let takes_its_card = match play.fires {
            Some(Fires::Moved {
                from: Some(At::Hand),
                to,
            }) => match to {
                At::Attached(_) => !w.attached(),
                _ => of.is_none_or(|i| !w.in_play.contains(self.prints[i].0)),
            },
            _ => play.spends_its_card,
        };
        let left = |at: usize| -> i64 {
            let most = |is: &dyn Fn(&Move) -> bool| -> i64 {
                let moves = play.steps[at].does.moves.iter();
                let moves = moves.filter(|m| m.whose.yours() && is(m));
                moves.map(|m| i64::from(m.most)).sum()
            };
            let its_card = i64::from(at == 0 && takes_its_card);
            most(&|m| m.to == At::Hand && self.comes(m, now)) - most(&|m| m.from == At::Hand) - its_card
        };
        // The steps these are offered in run with them. Another option that takes more than it leaves may
        // be declined, or not offered.
        let mut with_them = vec![at];
        while let Some(option) = play.steps[with_them[with_them.len() - 1]].option {
            with_them.push(option.within);
        }
        let of_way = |way: &Vec<usize>| -> i64 {
            let each = way.iter().map(|&other| match with_them.contains(&other) {
                true => left(other),
                false => left(other).max(0),
            });
            each.sum()
        };
        let mut ways = play.ways.iter().filter(|way| way.contains(&at));
        left(at) > 0 && ways.any(|way| of_way(way) > 0)
    }

    /// Whether the cards the move takes can still come: those off the deck by chance only while the
    /// search may go through a draw, or in the look that sees them.
    fn comes(&self, m: &Move, now: &Now<'a, '_>) -> bool {
        !draws(m) || now.draws || (now.looking && m.how == How::Found)
    }

    /// Whether making this play can bring something wanted.
    fn helps(&self, play: &Play<'static>, of: Option<usize>, now: &Now<'a, '_>, w: &Wants<'a>) -> bool {
        (0..play.steps.len()).any(|at| self.brings(play, at, of, now, w))
    }

    /// Whether the steps at `at` in `Play::steps` can bring something wanted by what they do themselves.
    fn brings(
        &self,
        play: &Play<'static>,
        at: usize,
        of: Option<usize>,
        now: &Now<'a, '_>,
        w: &Wants<'a>,
    ) -> bool {
        let does = &play.steps[at].does;
        does.moves.iter().any(|m| self.move_helps(m, of, now, w))
            || does.changes.iter().any(|c| self.gives(*c, now, w))
            || (w.open_cost && self.gains(play, at, of, now, w))
            || self.shows_prizes(does, now, w)
    }

    /// The steps of the play whose needs are wanted, none when it doesn't help. What an option needs is
    /// wanted for what that option brings, or what one offered in it does, and the steps it is offered in are
    /// wanted with it. An option of a choice the player has to make is wanted as well where the play is worth
    /// making for something that runs beside it: what they have decides which options are offered, so whether
    /// they can make the play and what they may be made to give up.
    fn wanted_steps<'p>(
        &self,
        play: &'p Play<'static>,
        of: Option<usize>,
        now: &Now<'a, '_>,
        w: &Wants<'a>,
    ) -> Vec<&'p Steps<'static>> {
        let all = 0..play.steps.len();
        let brings: Vec<bool> = all.map(|at| self.brings(play, at, of, now, w)).collect();
        let mut wanted = brings.clone();
        // An option comes after the steps it is offered in.
        for (at, steps) in play.steps.iter().enumerate().rev() {
            if let Some(option) = steps.option {
                wanted[option.within] |= wanted[at];
            }
        }
        for (at, steps) in play.steps.iter().enumerate() {
            let Some(option) = steps.option else { continue };
            let mut with_it = play.ways.iter().filter(|way| way.contains(&at));
            wanted[at] |= option.must
                && wanted[option.within]
                && with_it.any(|way| way.iter().any(|&other| brings[other]));
        }
        let steps = play.steps.iter().zip(wanted);
        steps
            .filter_map(|(steps, wanted)| wanted.then_some(steps))
            .collect()
    }

    /// Whether these steps show cards of the deck while the player doesn't know which are prizes:
    /// what they play next may depend on it (which of two Supporters finds its card). Only what the
    /// search may still go through: what it shows is a chance.
    fn shows_prizes(&self, does: &Does<'static>, now: &Now<'a, '_>, w: &Wants<'a>) -> bool {
        now.prizes_unknown && now.draws && !w.loose.is_empty() && does.moves.iter().any(searches_deck)
    }

    /// Whether a move brings something wanted: a card to where it is wanted, or one out of the way.
    /// `of`: the player's print whose play it is, if one's.
    fn move_helps(&self, m: &Move<'static>, of: Option<usize>, now: &Now<'a, '_>, w: &Wants<'a>) -> bool {
        let brings = |set: &BTreeSet<&str>| {
            let mut mine = self.prints.iter().enumerate();
            mine.any(|(i, (p, ..))| set.contains(p) && self.takes(m, of, i) && self.may_be_at(m.from, now, i))
        };
        let arrives = match m.to {
            _ if !self.comes(m, now) => false,
            At::Hand if m.how == How::Drawn => !w.loose.is_empty(),
            At::Hand => brings(&w.loose),
            At::Active | At::Bench | At::InPlay | At::Evolving(_) => match m.from {
                // Who is Active changes.
                At::Active | At::Bench | At::InPlay => w.active,
                At::Hand
                | At::Deck
                | At::PlaceInDeck(_)
                | At::Discard
                | At::Prizes
                | At::Stack
                | At::Evolving(_)
                | At::Stadium
                | At::Attached(_) => {
                    brings(&w.in_play) || (w.bench_count && m.to == At::Bench) || self.taken_on(m, of, now, w)
                }
            },
            At::Attached(_) => w.attached() || brings(&w.plays) || self.taken_on(m, of, now, w),
            At::PlaceInDeck(End::Top | End::Either) => {
                self.taken_on(m, of, now, w) || self.pushes_down(now, w)
            }
            At::Deck | At::PlaceInDeck(End::Bottom) | At::Discard | At::Prizes => {
                self.taken_on(m, of, now, w)
            }
            At::Stack | At::Stadium => false,
        };
        // A card off a Pokémon leaves one that may evolve into something wanted, once devolved.
        let uncovers = m.from == At::Stack && self.evolves_once_devolved(now, w);
        // A Pokémon out of play leaves a spot on the Bench, or the Active Spot to another.
        let leaves = leaves_play(m) && !w.in_play.is_empty();
        // Another Tool may take the place of one that goes.
        let frees_a_slot = matches!(m.from, At::Attached(_))
            && !in_play(m.to)
            && w.room.iter().any(|room| same_place(*room, m.from))
            && self
                .prints
                .iter()
                .any(|(p, _, c, _)| now.attached.contains(p) && m.cards.passes(c));
        // An attached card or a Stadium in the way, or one that turns an opponent's effect on.
        let taken = |cards: &BTreeSet<&'a str>| {
            let passing = |p: &&&str| self.cards.of_print(p).is_some_and(|c| m.cards.passes(c));
            cards.iter().filter(passing).copied().collect()
        };
        let clears = match m.from {
            At::Attached(_) => self.hampers(&taken(&now.on_pokemon), w),
            At::Stadium => self.hampers(&taken(&now.stadium), w),
            _ => false,
        };
        let theirs = match in_play(m.from) {
            true => self.hampers(&now.theirs, w) || (w.their_active && m.to == At::Active),
            false => w.their_bench && m.to == At::Bench,
        };
        (m.whose.yours() && (arrives || leaves || uncovers || frees_a_slot))
            || clears
            || (m.whose.opponents() && theirs)
    }

    /// Whether a card wanted in play may be put on a Pokémon devolved this turn.
    fn evolves_once_devolved(&self, now: &Now<'a, '_>, w: &Wants<'a>) -> bool {
        self.prints
            .iter()
            .zip(&now.arrives)
            .any(|((print, _, card, _), arrives)| {
                w.in_play.contains(print)
                    && arrives.iter().any(|(_, to)| match to {
                        At::Evolving(onto) => self.pairs(*onto, card, now).any(|(name, lift)| {
                            lift == now.lift_devolved && self.may_evolve(*onto, name, lift, card, now)
                        }),
                        _ => false,
                    })
            })
    }

    /// Whether a card may be there before the turn ends.
    fn may_be_at(&self, at: At, now: &Now<'a, '_>, i: usize) -> bool {
        let (print, _, card, _) = self.prints[i];
        match at {
            At::InPlay | At::Stack | At::Evolving(_) | At::Active | At::Bench => {
                now.stacked.contains(card.name.as_str()) || self.in_play_this_turn(now, i)
            }
            // One attached from the hand too: once it is, it can be taken back.
            At::Attached(_) => {
                let put = |(_, to): &(At, At)| same_place(*to, at);
                now.attached.contains(print) || now.arrives[i].iter().any(put)
            }
            At::Hand | At::Deck | At::PlaceInDeck(_) | At::Discard | At::Prizes | At::Stadium => true,
        }
    }

    /// Whether the player knows a card's place in the deck, or may before the turn ends.
    fn may_know_places(&self, now: &Now<'a, '_>) -> bool {
        now.placed || self.places || self.table_text(&now.stadium, Text::places)
    }

    /// Whether any card put on top of the deck helps, for the known ones it pushes down: a draw or a look that
    /// helps then takes others of them.
    fn pushes_down(&self, now: &Now<'a, '_>, w: &Wants<'a>) -> bool {
        self.may_know_places(now) && w.takes.iter().any(|on| on.from == At::Deck && draws(on))
    }

    /// Whether a card put into the deck, the discard pile or play is worth it for where it goes next:
    /// moves that help take a wanted one on from there, to somewhere it couldn't go from where it was.
    fn taken_on(&self, m: &Move<'static>, of: Option<usize>, now: &Now<'a, '_>, w: &Wants<'a>) -> bool {
        if matches!(m.from, At::PlaceInDeck(_)) && !self.may_know_places(now) {
            return false;
        }
        (0..self.prints.len()).any(|i| {
            self.takes(m, of, i)
                && self.may_be_at(m.from, now, i)
                && self.worth_moving(m.from, m.to, i, now, w)
        })
    }

    /// Whether the card matters and moves that help take it on from `to`, to somewhere it couldn't go
    /// from `from`.
    fn worth_moving(&self, from: At, to: At, i: usize, now: &Now<'a, '_>, w: &Wants<'a>) -> bool {
        let print = self.prints[i].0;
        (w.loose.contains(print) || w.in_play.contains(print))
            && self.goes_on(to, from, i, now, w, &mut Vec::new())
    }

    /// `Relevant::worth_discarding`.
    fn worth_discarding(&self, now: &Now<'a, '_>, w: &Wants<'a>) -> BTreeSet<Print> {
        (0..self.prints.len())
            .filter(|&i| self.worth_moving(At::Hand, At::Discard, i, now, w))
            .map(|i| self.prints[i].0.to_string())
            .collect()
    }

    /// Whether moves that help take the card from `at`, through any places it is stored at, to
    /// the hand or into play, when it couldn't get there from `from`.
    fn goes_on(
        &self,
        at: At,
        from: At,
        i: usize,
        now: &Now<'a, '_>,
        w: &Wants<'a>,
        through: &mut Vec<At>,
    ) -> bool {
        let card = self.prints[i].2;
        let into_deck = |at: At| matches!(at, At::Deck | At::PlaceInDeck(_));
        through.push(at);
        w.takes.iter().any(|on| {
            // A Pokémon in play may change its spot, with all that is attached to it, or be evolved.
            let there = on.from == at
                || (into_deck(on.from) && into_deck(at))
                || (is_pokemon_spot(on.from) && is_pokemon_spot(at))
                || (same_place(on.from, at) && matches!(at, At::Attached(_)));
            // Within the deck only the card's place changes: a draw may then find another card, and a
            // look see another; a search finds the same ones.
            if !there || !on.cards.passes(card) || (into_deck(from) && into_deck(at) && !draws(on)) {
                return false;
            }
            match on.to {
                // Back to the hand, once a play has taken the hand's cards away.
                At::Hand => from != At::Hand || w.swept.iter().any(|swept| swept.passes(card)),
                // One from the hand takes the turn's attachment: this is one more.
                At::Attached(_) => true,
                At::Evolving(onto) if from == At::Hand => self.evolves_one_the_hand_cannot(onto, i, now),
                to if in_play(to) => from != At::Hand || !self.put_there_from_the_hand(to, i, now),
                to => to != from && !through.contains(&to) && self.goes_on(to, from, i, now, w, through),
            }
        })
    }

    /// Whether the card in the hand can be put there by a play that nothing but room can stop: no condition,
    /// no other card it takes from the hand, and nothing its steps read.
    fn put_there_from_the_hand(&self, to: At, i: usize, now: &Now<'a, '_>) -> bool {
        let game = now.game.iter().map(|play| (None, *play));
        let runs = now.runs.iter().flatten().chain(&now.stadium_runs);
        let mut plays = game.chain(runs.map(|run| (run.of, &**run)));
        plays.any(|(of, play)| {
            let puts = |m: &Move| m.from == At::Hand && same_place(m.to, to) && self.takes(m, of, i);
            let room = |needs: &Needs| matches!(needs, Needs::Room(_));
            play.needs.iter().all(room)
                && play.ways.iter().any(|way| {
                    let does = || way.iter().map(|&at| &play.steps[at].does);
                    let moves = || does().flat_map(|does| &does.moves);
                    let mut from_hand = moves().filter(|m| m.whose.yours() && m.from == At::Hand);
                    does().flat_map(|does| &does.needs).all(room) && moves().any(puts) && from_hand.all(puts)
                })
        })
    }

    /// Whether this way to evolve puts the card on some Pokémon that no move from the hand can put it on: one
    /// that came into play this turn, whatever others like it did before.
    fn evolves_one_the_hand_cannot(&self, onto: Onto, i: usize, now: &Now<'a, '_>) -> bool {
        let card = self.prints[i].2;
        let may = |onto: Onto| {
            let pairs = self.pairs(onto, card, now);
            pairs.filter(move |&(name, lift)| self.may_evolve(onto, name, lift, card, now))
        };
        let from_the_hand = |pair: &(&'a str, Option<Lifts>)| {
            now.arrives[i].iter().any(|(from, to)| match (from, to) {
                (At::Hand, At::Evolving(onto)) => may(*onto).any(|other| other == *pair),
                _ => false,
            })
        };
        may(onto).any(|pair| !from_the_hand(&pair))
    }

    /// Whether a change made by the player's own card can bring something wanted: to a Retreat
    /// Cost or an attack's (either way), to the Active's Special Conditions, or an Ability gone
    /// that is in the way.
    fn gives(&self, change: Change, turn: &Turn<'a>, w: &Wants<'a>) -> bool {
        match change {
            Change::RetreatLess | Change::RetreatMore | Change::SpecialConditions => w.active,
            Change::AttackCost => w.energy,
            Change::NoAbilities => self.hampers(&turn.theirs, w),
            // It only stops plays.
            Change::NoAceSpec => false,
            // Asked of the evolutions it lets happen (`lets_a_wanted_one_evolve`).
            Change::EvolveEarly => false,
        }
    }

    /// Whether an effect of one of these cards in play may be in the way of something wanted:
    /// it changes a cost, takes Abilities away or stops cards being played.
    fn hampers(&self, prints: &BTreeSet<&'a str>, w: &Wants<'a>) -> bool {
        let in_the_way = |change: &Change| match change {
            Change::RetreatLess | Change::RetreatMore => w.active,
            Change::AttackCost => w.energy,
            Change::NoAbilities => !w.in_play.is_empty(),
            Change::NoAceSpec => true,
            // It stops nothing.
            Change::EvolveEarly => false,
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
            let mut lasting = text.lasting.iter();
            lasting.any(|l| l.on_their_active && l.changes.contains(&Change::NoAbilities))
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

    /// Adds what a play that helps needs: what must hold for it, and what its steps that are wanted
    /// (`wanted_steps`) read and move, where the cards come from. `of`: the player's print whose play it is, if one's.
    fn needs(&self, play: &Play<'static>, of: Option<usize>, now: &Now<'a, '_>, w: &mut Wants<'a>) {
        let wanted = self.wanted_steps(play, of, now, w);
        let does = || wanted.iter().map(|steps| &steps.does);
        for needs in play.needs.iter().chain(does().flat_map(|does| &does.needs)) {
            self.want(needs, now, w);
        }
        for m in does().flat_map(|does| &does.moves).filter(|m| m.whose.yours()) {
            self.want_to_pay(m, w);
            if attaches(m) && w.attached() {
                self.want_used(w, |_, c| m.cards.passes(c));
            }
            // One that puts Energy on the Pokémon of one spot only, when which Pokémon has it matters: a
            // wanted Pokémon in the other spot has to change places first.
            w.active |= w.energy
                && match m.to {
                    At::Attached(On::Benched) => self.wanted_active(now, w),
                    At::Attached(On::Active) => true,
                    _ => false,
                };
            // A switch wants a Pokémon it can move; with nothing else to switch with, any.
            let switches = matches!(m.from, At::Bench | At::Active) && in_play(m.to) && w.active;
            if switches && (!m.cards.is_any() || self.bench_may_run_out(now, w)) {
                self.want_in_play(now, w, |c| m.cards.passes(c));
            }
            // A card it puts on a Pokémon wants one it may go on.
            if matches!(m.to, At::Evolving(_)) {
                for (i, (print, _, card, _)) in self.prints.iter().enumerate() {
                    if w.in_play.contains(print) && m.cards.passes(card) && self.may_be_at(m.from, now, i) {
                        self.want_one_to_evolve(m.to, card, now, w);
                    }
                }
            }
            // With no other Pokémon in play once this one leaves, the game is lost.
            if leaves_play(m) && m.from != At::Bench && self.bench_may_run_out(now, w) {
                self.want_in_play(now, w, |_| true);
            }
            let sweeps = m.from == At::Hand && !in_play(m.to) && m.how == How::All;
            if sweeps && !w.swept.contains(&m.cards) {
                w.swept.push(m.cards);
            }
            let stored = match in_play(m.from) {
                true => !in_play(m.to),
                false => matches!(m.from, At::Deck | At::Discard | At::Prizes),
            };
            if stored && !w.takes.contains(m) && self.move_helps(m, of, now, w) {
                w.takes.push(*m);
            }
        }
    }

    /// Adds what a move takes from the hand: any card pays an open cost; a cost that asks for a kind wants
    /// cards of it.
    fn want_to_pay(&self, m: &Move<'static>, w: &mut Wants<'a>) {
        w.open_cost |= is_open_cost(m);
        if is_cost_of_a_kind(m) {
            self.want_passing(m.cards, w);
        }
    }

    /// Whether the player may have no Benched Pokémon to switch with, or to be left with when another
    /// leaves play, before the turn ends: fewer than two of their Pokémon in play stay there whatever
    /// is played. What comes into play adds to the Bench, and at most leaves it again, so once this is false it stays false: a draw that counts
    /// cards together by it does so for the rest of the turn.
    fn bench_may_run_out(&self, now: &Now<'a, '_>, w: &Wants<'a>) -> bool {
        self.fewer_than_two(now, |name| {
            let mut becomes = self.may_become(name, now, w).into_iter();
            !becomes.any(|as_one| self.may_leave_play(as_one, now))
        })
    }

    /// Adds the cards that are so.
    fn want_passing(&self, filter: &Filter, w: &mut Wants<'a>) {
        for (print, _, card, _) in &self.prints {
            if filter.passes(card) {
                w.loose.insert(print);
            }
        }
    }

    /// Adds the Pokémon that are so and can be in play.
    fn want_in_play(&self, now: &Now<'a, '_>, w: &mut Wants<'a>, is: impl Fn(&Card) -> bool) {
        for (i, (print, _, card, _)) in self.prints.iter().enumerate() {
            if is(card) && self.in_play_this_turn(now, i) {
                w.loose.insert(print);
                w.in_play.insert(print);
            }
        }
    }

    /// Whether a card of this name passes: what a Pokémon in play, known by its name, may be.
    fn any_named(&self, name: &str, filter: &Filter) -> bool {
        self.cards.named(name).iter().any(|c| filter.passes(c))
    }

    /// Whether every card of this name passes (two Miraidon ex, one Future and one Tera): a Pokémon in
    /// play, known by its name, surely does.
    fn all_named(&self, name: &str, filter: &Filter) -> bool {
        self.cards.named(name).iter().all(|c| filter.passes(c))
    }

    /// Adds what makes this so, nothing if it is so already and no play may undo it
    /// (`may_end`).
    fn want(&self, needs: &Needs, now: &Now<'a, '_>, w: &mut Wants<'a>) {
        match needs {
            Needs::Stadium(name) => {
                // Another Stadium card can't end it for a need: one is played a turn, so this one
                // couldn't follow it.
                let goes = |run: &Run| run.moves().any(|m| m.from == At::Stadium);
                let may_go = now.runs.iter().flatten().chain(&now.stadium_runs).any(goes);
                if !self.stadium_is(name, now) || may_go {
                    self.want_played(w, |c| c.name == *name);
                }
            }
            Needs::ThisActive => w.active = true,
            Needs::TheirActive(_) => w.their_active = true,
            Needs::ThisHas(filter) => {
                let energy = |c: &Card| c.kind == Kind::Energy;
                let passing = |c: &Card| filter.passes(c);
                // Which Pokémon an Energy is on matters, and every Energy with it.
                w.energy |= self.prints.iter().any(|(_, _, c, _)| energy(c) && passing(c));
                self.want_played(w, |c| passing(c) && !energy(c));
            }
            Needs::Passing { filter, bench, most } => {
                let there = if *bench { &now.benched } else { &now.in_play };
                let stays = |name: &'a str| {
                    self.all_named(name, filter) && !self.may_end(name, *bench, now, w, |c| filter.passes(c))
                };
                // Of a name on the Bench, one is counted: another may be the Active.
                let staying: u32 = there
                    .iter()
                    .filter(|name| stays(name))
                    .map(|name| 1 + (!*bench && now.several.contains(name)) as u32)
                    .sum();
                // One is Active at a time: of several on the Bench, one may go there (of one,
                // `may_end` says it).
                let goes = *bench && *most > 1 && (w.active || !self.comes_in(now, w).is_empty());
                if staying < most.saturating_add(goes as u32) {
                    self.want_in_play(now, w, |c| filter.passes(c));
                }
            }
            Needs::HandSize => w.hand_size = true,
            Needs::Bench(side) => {
                w.bench_count |= side.yours();
                w.their_bench |= side.opponents();
            }
            Needs::Room(at) => {
                if !w.room.contains(at) {
                    w.room.push(*at);
                }
            }
            Needs::Judged(change) => match change {
                Change::RetreatLess | Change::RetreatMore | Change::SpecialConditions => w.active = true,
                Change::AttackCost => w.energy = true,
                // What takes them away is looked for wherever something is wanted (`hampers`).
                Change::NoAbilities | Change::NoAceSpec | Change::EvolveEarly => {}
            },
            // Named by what may Knock Out; decided before this turn; and the cards an earlier
            // step moves are wanted with the play's other moves (`needs`).
            Needs::Prizes | Needs::Fixed(_) | Needs::Earlier(..) => {}
        }
    }

    /// Adds the cards that are so, wanted played.
    fn want_played(&self, w: &mut Wants<'a>, is: impl Fn(&Card) -> bool) {
        let played = self.want_used(w, |_, card| is(card));
        w.plays.extend(played);
    }

    /// Adds the cards that are so, wanted outside play to be played or attached, whatever asks for
    /// them: never one nobody has read (`unread.rs`). Returns them.
    fn want_used(&self, w: &mut Wants<'a>, is: impl Fn(&str, &Card) -> bool) -> Vec<&'a str> {
        let used = self
            .prints
            .iter()
            .filter(|(p, _, c, _)| !is_unread(c) && is(p, c));
        let used: Vec<&'a str> = used.map(|(print, ..)| *print).collect();
        w.loose.extend(&used);
        used
    }

    /// Whether no card is alike with another: any play may empty the hand, or something not
    /// supported may take any card.
    fn all_apart(&self, turn: &Turn<'a>, w: &Wants<'a>) -> bool {
        w.hand_size || self.runs_unread(turn)
    }

    /// Whether something not supported may run by itself on a play of the player's.
    fn runs_unread(&self, turn: &Turn<'a>) -> bool {
        self.runs_unread || self.table_text(&turn.stadium, |text| text.runs_unread)
    }

    /// Whether the text of any of these cards is so.
    fn table_text(&self, prints: &BTreeSet<&'a str>, is: impl Fn(&Text) -> bool) -> bool {
        prints
            .iter()
            .filter_map(|p| cards::of(p))
            .any(|def| is(&self.text(def)))
    }

    /// Whether a change of HP is in force that may end, or may still start.
    fn hp_may_change(&self, now: &Now<'a, '_>) -> bool {
        let hp = |prints| self.table_text(prints, |text| text.changes_hp);
        // One of the player's cards that isn't in force yet may still get there.
        let may_change_hp = || {
            self.prints.iter().enumerate().any(|(i, (.., def))| {
                def.is_some_and(|def| {
                    let mut lasting = self.text(def).lasting.clone().into_iter();
                    lasting.any(|l| l.not_known.is_some() && self.placed(l.at, i, now))
                })
            })
        };
        [&now.stadium, &now.on_pokemon, &now.theirs].into_iter().any(hp) || may_change_hp()
    }

    /// `Relevant::out_of_prizes`: by a move of a play that can still be made, or of the one being made.
    /// Any print where something not read may run. A Prize card taken for a Knock Out never counts, and
    /// the line ends there (`Search::took_a_prize`).
    fn out_of_prizes(&self, now: &Now<'a, '_>, w: &Wants<'a>) -> Vec<Print> {
        let left = self.runs_left(now, w);
        let runs = || now.runs.iter().flatten().chain(&now.stadium_runs).chain(&left);
        let any = self.runs_unread(now);
        let plays = || now.game.iter().copied().chain(runs().map(|run| &**run));
        let takes = |card: &Card| {
            let mut moves = plays().flat_map(|play| play.moves());
            moves.any(|m| m.whose.yours() && m.from == At::Prizes && m.cards.passes(card))
        };
        let out = self.prints.iter().filter(|(_, _, card, _)| any || takes(card));
        out.map(|(print, ..)| print.to_string()).collect()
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
        now: &Now<'a, '_>,
        w: &Wants<'a>,
        ignored: &[Vec<Print>],
        roomy: &[&'static Filter],
        out_of_prizes: &[Print],
    ) -> Option<Vec<Vec<Print>>> {
        let runs = self.runs_left(now, w);
        let moves = || runs.iter().flat_map(|run| run.moves());
        let any_print = self.all_apart(now, w) || !out_of_prizes.is_empty();
        if any_print || (now.draws && (now.drawing || moves().any(draws))) {
            return None;
        }
        let filters: Vec<&Filter> = moves().filter(|m| searches_deck(m)).map(|m| m.cards).collect();
        let found =
            |print: &str, card: &Card| now.finding.contains(print) || filters.iter().any(|f| f.passes(card));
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

    /// The plays that may still run this turn: those that help, of the card
    /// being played now, and of the Stadium in play.
    fn runs_left(&self, now: &Now<'a, '_>, w: &Wants<'a>) -> Vec<Run> {
        let mut out = now.stadium_runs.clone();
        for ((print, ..), runs) in self.prints.iter().zip(&now.runs) {
            if w.plays.contains(print) {
                out.extend(runs.iter().cloned());
            }
        }
        // An Ability is tried wherever its Pokémon matters, so one may be in use that doesn't help.
        let counts = |run: &Run| run.at == At::Hand || self.helps(run, run.of, now, w);
        out.extend(self.being_made(now).filter(counts));
        out
    }

    /// The play being made: the Trainer's own, for the card being played now, the Pokémon's Ability in use, the
    /// text something else set off, or the Stadium's use.
    fn being_made(&self, now: &Turn<'a>) -> impl Iterator<Item = Run> {
        let mine = self.prints.iter().enumerate();
        let of_mine = mine
            .filter(|(_, (print, ..))| now.pending.contains(print))
            .filter_map(|(i, (.., def))| {
                let is = |play: &Play| match play.at {
                    At::Hand => play.fires.is_none(),
                    at => at == At::InPlay,
                };
                Run::first(self.text((*def)?), Some(i), is)
            });
        let set_off = self.prints.iter().enumerate();
        let set_off = set_off
            .filter(|(_, (print, ..))| now.set_off == Some(*print))
            .filter_map(|(i, (.., def))| {
                Run::first(self.text((*def)?), Some(i), |play| play.fires.is_some())
            });
        let used = now.using_stadium.then(|| self.texts_of(&now.stadium));
        let used = used.into_iter().flatten();
        let is = |play: &Play| play.at == At::Stadium && play.fires.is_none();
        of_mine
            .chain(set_off)
            .chain(used.filter_map(move |text| Run::first(text, None, is)))
    }

    /// The filters of every choice still to come that takes cards into the hand: of each play that can still
    /// be made and that the search tries, whatever for, and of the one being made.
    fn takers(&self, now: &Now<'a, '_>, w: &Wants<'a>) -> Vec<&'static Filter> {
        let mut out: Vec<&'static Filter> = Vec::new();
        let made: Vec<Run> = self.being_made(now).collect();
        let tried = |run: &&Run| {
            let has = |set: &BTreeSet<&str>| run.of.is_some_and(|i| set.contains(self.prints[i].0));
            Used::of(run).is_tried(has(&w.plays), has(&w.in_play), w.attached())
        };
        let runs = now.runs.iter().flatten().filter(tried);
        let runs = runs.chain(&now.stadium_runs).chain(&made);
        for m in runs.flat_map(|run| run.moves()) {
            if searches_to_hand(m) && !out.contains(&m.cards) {
                out.push(m.cards);
            }
        }
        out
    }

    /// The filters of the deck searches to the hand that one play makes for more than one card in all,
    /// and of those that may take a card to pay with (`takers`).
    fn roomy_searches(
        &self,
        now: &Now<'a, '_>,
        w: &Wants<'a>,
        takers: Vec<&'static Filter>,
    ) -> Vec<&'static Filter> {
        let mut out = takers;
        for run in self.runs_left(now, w) {
            let finds = |m: &&Move| m.to == At::Hand && searches_deck(m);
            for way in &run.ways {
                let moves = way.iter().flat_map(|&at| &run.steps[at].does.moves);
                let searches: Vec<&Move<'static>> = moves.filter(finds).collect();
                if searches.iter().fold(0u32, |sum, m| sum.saturating_add(m.most)) < 2 {
                    continue;
                }
                for m in searches {
                    if !out.contains(&m.cards) {
                        out.push(m.cards);
                    }
                }
            }
        }
        out
    }
}
