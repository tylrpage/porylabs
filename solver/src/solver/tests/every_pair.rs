//! Every pair of card words on small boards, against the plain reference (#270): `every_word.rs`'s
//! boards and check, with two cards on each. The boards are made for every two card files whose
//! text does something this turn, so each two words meet on as many boards as there are cards
//! with them, and a new card or word joins by itself.
//!
//! **Where the two start**: each where it is used from, and each wherever the other's effects take
//! a card like it from. Then one's word reads or changes what the other moves, and those boards
//! come first. A continuous effect on the opponent's Pokémon or the opponent also has boards
//! where it is the opponent's own, so that it is the player's plays it changes.
//!
//! **Whether both can be played in one turn** is the engine's to say (`note`): one line of the turn, on a
//! board whose odds are compared, where each word was carried out, held or applied to something, each by a
//! card of its own. A pair with none is listed with the limit that stops it (`why_not`), which no card file lifts.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

use super::board_filter::by_hand;
use super::can_attack::can_attack;
use super::described::{asked, in_play, label, lasting_words, parts, searched};
use super::every_word::{
    BOARDS_IN_SUITE, Board, Case, InPlayNow, MOST, MOST_IN_SUITE, Route, Spot, Stuck, Used, Wants,
    assert_right, assert_right_and_all_asked, board_for, can_start, card_of, defs, effects, moves,
    on_threads, passing, run, scripts,
};
use super::inert::{SOLROCK, SWITCH};
use super::*;
use crate::cards::dsl::UsedFrom;
use crate::cards::testing::MAY_DISCARD_ITEM;
use crate::cards::{self, Ability, CardDef, CardEffect, Script, dsl};
use crate::engine::carried_out::{Shown, Whose, shown};
use crate::engine::continuous::ModifierKind;
use crate::engine::continuous::{Role, Source, in_force};
use crate::engine::{Command, Condition, ContinuousKind, Effect, Filter, InPlay, Pause, Pick, Restriction};
use crate::game::Id;
use crate::solver::describe::{Reader, Word};
use crate::solver::relevance::Relevance;
use crate::solver::{Place, answer_sets};

/// The words of a card's text that can matter before this turn's goal is checked.
fn words(def: &'static CardDef) -> BTreeSet<String> {
    let text = parts(def).into_iter().filter(|(_, this_turn, _)| *this_turn);
    let costs = def
        .continuous
        .iter()
        .filter(|e| matches!(e.source, Source::Attack(_)))
        .flat_map(lasting_words);
    let all = text.flat_map(|(_, _, words)| words).chain(costs);
    all.map(|(text, _)| label(&text)).collect()
}

/// Where the card is when its text can be used at once, or is in force.
fn ready(def: &CardDef) -> Vec<Spot> {
    let CardEffect::Pokemon(p) = &def.effect else {
        return vec![Spot::Hand];
    };
    let from_hand = |a: &Ability| a.trigger.is_some() || a.used_from == UsedFrom::Hand;
    if p.ability.as_ref().is_some_and(from_hand) {
        return vec![Spot::Hand];
    }
    let asks_active = scripts(def)
        .iter()
        .any(|(_, s)| s.conditions.contains(&Condition::ThisPokemonActive));
    let while_active = def
        .continuous
        .iter()
        .any(|e| e.holder_is == Some(InPlay::Active) || matches!(e.source, Source::Attack(_)));
    let mut out = vec![Spot::Bench];
    out.extend((asks_active || while_active).then_some(Spot::Active));
    out
}

/// Whether an effect of it in force is for the other side: then it may be the opponent's.
fn for_the_other_side(def: &CardDef) -> bool {
    let mut effects = def.continuous.iter();
    effects.any(|e| {
        e.source == Source::Ability && matches!(e.target.role, Role::OpponentsActive | Role::Opponent)
    })
}

/// Whether it takes away the Abilities of the Active across from it.
fn removes_their_abilities(def: &'static CardDef) -> bool {
    def.continuous.iter().any(|e| {
        let removes = matches!(
            &e.kind,
            ContinuousKind::Restriction(Restriction::NoAbilities { .. })
        );
        removes && e.target.role == Role::OpponentsActive
    })
}

/// The places `by`'s effects take cards like this one from, where it can start.
fn taken_from(print: &str, by: &CardDef) -> BTreeSet<Spot> {
    let card = card_of(print);
    let used = scripts(by);
    let moved = used.iter().flat_map(|(_, s)| effects(s)).flat_map(moves);
    let passing = moved.filter(|(_, filter)| filter.passes(card));
    let places = passing.map(|((from, ..), _)| from);
    places.filter(|from| can_start(card, *from).is_ok()).collect()
}

/// The boards of two cards: whether one moves the other there, and where each starts.
fn starts(a: &'static CardDef, b: &'static CardDef) -> Vec<(bool, Spot, Spot)> {
    let stadiums = [a, b].iter().all(|d| card_of(d.print).is_stadium());
    if stadiums {
        // One card a turn: the other is in play already.
        return vec![
            (true, Spot::Stadium, Spot::Hand),
            (true, Spot::Hand, Spot::Stadium),
        ];
    }
    let mut out: Vec<(bool, Spot, Spot)> = Vec::new();
    for at in ready(a) {
        out.extend(ready(b).into_iter().map(|other| (false, at, other)));
    }
    for from in taken_from(a.print, b) {
        out.extend(ready(b).into_iter().map(|at| (true, from, at)));
    }
    for from in taken_from(b.print, a) {
        out.extend(ready(a).into_iter().map(|at| (true, at, from)));
    }
    // A Stadium in play that the other card's own is played over: both are in force in one turn.
    let over = |stadium: &'static CardDef, other: &'static CardDef| {
        let its_own = Wants::of(other).stadium;
        card_of(stadium.print).is_stadium() && its_own.is_some_and(|name| name != card_of(stadium.print).name)
    };
    if over(a, b) {
        out.extend(ready(b).into_iter().map(|at| (true, Spot::Stadium, at)));
    }
    if over(b, a) {
        out.extend(ready(a).into_iter().map(|at| (true, at, Spot::Stadium)));
    }
    // The opponent's, against the player's card wherever it is used, the Active Spot too.
    let mine = |def: &'static CardDef| {
        let mut at = ready(def);
        if at.contains(&Spot::Bench) && !at.contains(&Spot::Active) {
            at.push(Spot::Active);
        }
        at
    };
    if for_the_other_side(a) {
        out.extend(mine(b).into_iter().map(|at| (true, Spot::Opponents, at)));
    }
    if for_the_other_side(b) {
        out.extend(mine(a).into_iter().map(|at| (true, at, Spot::Opponents)));
    }
    // Each in the Active Spot takes the other's Ability away: a cycle the engine stops at
    // (`docs/engine.md`, "Ability removal").
    if [a, b].into_iter().all(removes_their_abilities) {
        out.retain(|(_, x, y)| !facing(*x, *y));
    }
    // The same places once, as a board where one moves the other if any is.
    let mut seen: Vec<(bool, Spot, Spot)> = Vec::new();
    for one in out {
        match seen.iter_mut().find(|s| (s.1, s.2) == (one.1, one.2)) {
            Some(same) => same.0 |= one.0,
            None => seen.push(one),
        }
    }
    // One Active Spot.
    seen.retain(|(_, x, y)| !([x, y].iter().all(|at| matches!(at, Spot::Active | Spot::Stack))));
    seen
}

fn facing(x: Spot, y: Spot) -> bool {
    [x, y]
        .iter()
        .all(|at| matches!(at, Spot::Active | Spot::Opponents))
}

/// The boards of two cards left out, and why.
fn left_out() -> Vec<String> {
    let all = of_this_turn();
    let name = |d: &CardDef| format!("{} ({})", card_of(d.print).name, d.print);
    let mut out = Vec::new();
    for (i, a) in all.iter().enumerate() {
        for b in &all[i..] {
            if [a, b].into_iter().all(|d| removes_their_abilities(d)) {
                out.push(format!(
                    "{} facing {}: each takes the other's Ability away, where the engine stops",
                    name(a),
                    name(b)
                ));
            }
        }
    }
    out
}

/// The card files with a text of this turn.
fn of_this_turn() -> Vec<&'static CardDef> {
    defs().filter(|d| !words(d).is_empty()).collect()
}

/// Every board of two cards, the ones where one moves or changes the other first.
fn cases() -> Vec<Case> {
    of_cards(|a, b| a != b)
}

/// Every board of two cards, the same card twice too.
pub(super) fn all_cases() -> Vec<Case> {
    cases().into_iter().chain(copies()).collect()
}

/// Boards of three cards: the opponent's Active with an effect on the player's side, a card of the player's
/// that takes away its Ability or what is attached to it, and any third, which may be what the effect stops.
pub(super) fn three_cards() -> Vec<Case> {
    let all = of_this_turn();
    // One for every Pokémon in play is the opponent's to have too.
    let for_all = |d: &CardDef| {
        let mut effects = d.continuous.iter();
        effects.any(|e| e.source == Source::Ability && e.target.role == Role::EachPokemonInPlay)
    };
    let theirs = all.iter().filter(|d| for_the_other_side(d) || for_all(d));
    let clears = |d: &&&'static CardDef| {
        let discards = Wants::of(d).takes_from_theirs();
        !card_of(d.print).ace_spec && (removes_their_abilities(d) || discards)
    };
    let mut out = Vec::new();
    for opponents in theirs {
        // Each would take the other's Ability away (`left_out`).
        let stops = |d: &&&'static CardDef| removes_their_abilities(opponents) && removes_their_abilities(d);
        for clearer in all.iter().filter(clears).filter(|d| !stops(d)) {
            for stopped in all.iter().filter(|d| !card_of(d.print).is_stadium() && !stops(d)) {
                let at = |spot| (spot, Vec::new());
                let placed = vec![
                    (opponents.print, at(Spot::Opponents)),
                    (clearer.print, at(ready(clearer)[0])),
                    (stopped.print, at(ready(stopped)[0])),
                ];
                let mut case = board_for(placed, &[], Stuck::No);
                if ready(clearer).contains(&Spot::Active) {
                    case.board.hand.push(SWITCH);
                }
                out.push(case);
            }
        }
    }
    out
}

/// Every board of two copies of one card.
fn copies() -> Vec<Case> {
    of_cards(|a, b| a == b)
}

/// Two cards, each with where it starts.
type Starts = [(&'static str, Spot); 2];

fn of_cards(which: impl Fn(&str, &str) -> bool) -> Vec<Case> {
    some_of_cards(which, usize::MAX)
}

/// At most this many of them, evenly spread. Only those are made: making them all takes seconds.
pub(super) fn some_of_cards(which: impl Fn(&str, &str) -> bool, most: usize) -> Vec<Case> {
    let all = of_this_turn();
    let mut out: Vec<(bool, Starts, Active)> = Vec::new();
    for (i, &a) in all.iter().enumerate() {
        for &b in &all[i..] {
            // A deck has one ACE SPEC card.
            if !which(a.print, b.print) || [a, b].iter().all(|d| card_of(d.print).ace_spec) {
                continue;
            }
            for (meet, at_a, at_b) in starts(a, b) {
                let placed = [(a.print, at_a), (b.print, at_b)];
                // Stuck too where both can be used at once, as for a card on its own.
                let stuck = [Stuck::Asleep, Stuck::CantRetreat].map(Active::Stuck);
                let stuck = stuck.into_iter().filter(|_| !meet);
                // And one that may get a card, where that sets off more of a text.
                let gets = [a, b].into_iter().find_map(gives_to_active);
                let is = |spot| placed.iter().any(|(_, at)| *at == spot);
                let used = |def, at| at == Spot::Opponents || ready(def).contains(&at);
                let both_used = used(a, at_a) && used(b, at_b);
                let gets = gets.filter(|_| both_used && !is(Spot::Active) && a.print != b.print);
                let gets = gets.map(Active::Gets);
                for active in [Active::Usual].into_iter().chain(stuck).chain(gets) {
                    out.push((!meet, placed, active));
                }
            }
        }
    }
    let held = |active: &Active| matches!(active, Active::Stuck(Stuck::CantRetreat));
    out.sort_by_key(|(later, _, active)| (*later, held(active)));
    let made = |(_, placed, active): (bool, Starts, Active)| {
        let placed = placed.map(|(print, at)| (print, (at, Vec::new())));
        let stuck = match active {
            Active::Stuck(stuck) => stuck,
            Active::Usual | Active::Gets(_) => Stuck::No,
        };
        let mut case = board_for(placed.to_vec(), &[], stuck);
        if let Active::Gets(filter) = active {
            let on = case.board.pokemon.iter().flat_map(|p| &p.stack);
            let on: Vec<&str> = on.map(|p| card_of(p).name.as_str()).collect();
            let gets = passing(&filter, &on).expect("a card that may get one");
            case.board.pokemon[0].stack = vec![gets];
            case.goals.push(in_play(gets, Place::Active));
            case.moved = Some(format!("{} Active", card_of(gets).name));
        }
        case.goals.extend(both_goals(&case));
        case
    };
    let every = out.len().div_ceil(most).max(1);
    out.into_iter().step_by(every).map(made).collect()
}

/// The Active of a board of two cards, where neither is it.
enum Active {
    /// As `board_for` has it.
    Usual,
    Stuck(Stuck),
    /// A Basic that passes: it may get a card one of the texts attaches.
    Gets(Filter),
}

/// Of a text that does more when it attached a card to the Active: the Basics that may get one.
fn gives_to_active(def: &'static CardDef) -> Option<Filter> {
    let asks = |s: &&Script| s.conditions_asked().contains(&&Condition::AttachedToActive);
    let to = own_scripts(def).into_iter().filter(asks).flat_map(effects);
    let mut to = to.filter_map(|e| match e {
        Effect::Attach { to, .. } => Some(to.filter.clone()),
        _ => None,
    });
    let mut basic = to.next()?;
    basic.all.extend(dsl::basic_pokemon().all);
    Some(basic)
}

/// Two things at once, which both cards may be needed for: Solrock in the hand with Makuhita
/// Active, and with each other card to get.
fn both_goals(case: &Case) -> Vec<Goal> {
    let solrock = in_hand(SOLROCK, 1);
    let others = case
        .goals
        .iter()
        .filter(|g| matches!(g, Goal::InHand { .. }) && **g != solrock)
        .cloned();
    let active = in_play(MAKUHITA, Place::Active);
    [active]
        .into_iter()
        .chain(others)
        .map(|other| Goal::And {
            parts: vec![solrock.clone(), other],
        })
        .collect()
}

// ---- whether both can be played ------------------------------------------------------------------

/// The most steps tried on one board for a line.
pub(super) const STEPS: u32 = 4_000;
/// Of a choice's answers and a chance's outcomes, the most a line is tried with.
const MOST_ANSWERS: usize = 12;
const MOST_OUTCOMES: usize = 4;

/// How far the lines of a board are tried.
pub(super) struct Tried {
    left: u32,
    /// Some lines weren't: out of steps, or a choice or a chance with more than it goes through.
    pub(super) cut_off: bool,
    /// Only the plays that gain, for the likely lines first: not every line, however many steps are left.
    only_gains: bool,
}

impl Tried {
    pub(super) fn up_to(steps: u32) -> Tried {
        Tried {
            left: steps,
            cut_off: false,
            only_gains: false,
        }
    }
}

/// The words of a card's text reached so far on a line, each with the card that reached it.
type Reached = BTreeSet<(Id, String)>;

/// Two words, in order.
type Pair = (String, String);

fn pair(a: &str, b: &str) -> Pair {
    (a.min(b).to_string(), a.max(b).to_string())
}

/// Adds the words that cards with this print have reached at this position. The engine says it: an effect
/// it carried out, a condition that held as its step ran, one for making the play once a step of
/// that play came, and a continuous effect that applies to something, with its condition.
fn note(s: &Session, print: &str, reached: &mut Reached) {
    let its = |whose: &Whose| whose.print.as_deref() == Some(print);
    let mut add = |id: Id, text: &str| reached.insert((id, label(text)));
    let done = s.carried_out();
    for (whose, effect) in done.effects.iter().filter(|(whose, _)| its(whose)) {
        add(whose.id, &format!("{effect:?}"));
    }
    for (whose, condition) in done.conditions.iter().filter(|(whose, _)| its(whose)) {
        add(whose.id, &asked(condition.clone()).0);
    }
    for (whose, effect) in done.came.iter().filter(|(whose, _)| its(whose)) {
        for script in own_scripts(cards::of(print).unwrap()) {
            if script.costs.iter().chain(&script.steps).any(|e| e == effect) {
                for condition in &script.conditions {
                    add(whose.id, &asked(condition.clone()).0);
                }
            }
        }
    }
    for (id, effect) in in_force(s, print) {
        for (text, _) in lasting_words(effect) {
            add(id, &text);
        }
        if effect.source == Source::ThisTurn {
            add(id, "ThisTurn");
        }
    }
}

/// The scripts of a card for this turn, that of a card in play that watches a Bench too.
fn own_scripts(def: &'static CardDef) -> Vec<&'static Script> {
    let watching = def.when_benched.iter().map(|t| &t.script);
    let own = scripts(def).into_iter().map(|(_, script)| script);
    own.chain(watching).collect()
}

/// The pairs of words both reached, each by a card of its own, or both by the one card a board is for.
fn pairs_in(reached: &[Reached; 2], one_card: bool) -> BTreeSet<Pair> {
    let mut out = BTreeSet::new();
    for (a, first) in &reached[0] {
        for (b, second) in &reached[1] {
            if (a != b && !one_card) || (one_card && first != second) {
                out.insert(pair(first, second));
            }
        }
    }
    out
}

/// Goes through the lines of the turn on this board, and says each set of pairs of its cards' words that a
/// line reached, until `enough` says there is no more to find. The likely lines first, then every line where
/// one is `missed`. Whether some weren't tried.
fn pairs_played(case: &Case, enough: &dyn Fn(BTreeSet<Pair>) -> bool, missed: &dyn Fn() -> bool) -> Tried {
    let one_card = case.cards.len() == 1;
    let prints = [case.cards[0].0, case.cards.last().unwrap().0];
    let all = prints.map(|print| words(cards::of(print).unwrap()).len());
    // A command that uses a card with a word still to reach.
    let gains = |s: &Session, command: &Command, reached: &[Reached; 2]| {
        let uses = uses(s, command, &prints);
        let more = |i: usize| reached[i].len() < all[i] || prints[0] == prints[1];
        (0..2).any(|i| uses[i] && more(i))
    };
    let is_there = |s: &Session, reached: &mut [Reached; 2]| {
        for (print, reached) in prints.iter().zip(&mut *reached) {
            note(s, print, reached);
        }
        enough(pairs_in(reached, one_card))
    };
    let s = case.board.build();
    let go = |mut tried: Tried| {
        let start = [Reached::new(), Reached::new()];
        let done = some_line(&s, &prints, start, &is_there, &gains, &mut tried);
        (done, tried)
    };
    let (done, tried) = go(Tried {
        only_gains: true,
        ..Tried::up_to(STEPS / 4)
    });
    match done || !missed() {
        true => tried,
        false => go(Tried::up_to(STEPS)).1,
    }
}

/// Whether `is_there` holds somewhere on a line of the turn, played by the engine: `so_far` is what it
/// keeps along the line. Lines with these cards are tried first, and of the commands those that gain.
pub(super) fn some_line<T: Clone>(
    s: &Session<'static>,
    cards: &[&str],
    mut so_far: T,
    is_there: &dyn Fn(&Session, &mut T) -> bool,
    gains: &dyn Fn(&Session, &Command, &T) -> bool,
    tried: &mut Tried,
) -> bool {
    if tried.left == 0 {
        tried.cut_off = true;
        return false;
    }
    tried.left -= 1;
    if is_there(s, &mut so_far) {
        return true;
    }
    let print = |id| s.state().print_of(id);
    match s.pause() {
        Pause::Commands(0) => {
            let mut next = Vec::new();
            let mut seen = Vec::new();
            for (command, legal) in s.legal_commands() {
                if legal.is_err() || matches!(command, Command::Attack { .. } | Command::EndTurn) {
                    continue;
                }
                // One that uses a card whose text is still to run comes first.
                let gains = gains(s, &command, &so_far);
                if tried.only_gains && !gains {
                    continue;
                }
                // Copies of a card are tried once.
                let like = alike(s, &command);
                if !seen.contains(&like) {
                    seen.push(like);
                    next.push((!gains, command));
                }
            }
            next.sort_by_key(|(later, _)| *later);
            next.into_iter().any(|(_, command)| {
                let mut then = s.clone();
                then.submit(command).unwrap();
                some_line(&then, cards, so_far.clone(), is_there, gains, tried)
            })
        }
        Pause::Choice(choice) => {
            let answers = choice
                .only_answer()
                .map_or_else(|| answer_sets(choice), |one| vec![one]);
            // The most cards first, and one that takes the other card before those.
            let mut answers: Vec<(bool, usize, Vec<Pick>)> = answers
                .into_iter()
                .map(|picks| {
                    let of_two = |p: &Pick| matches!(p, Pick::Card(id) if print(*id).is_some_and(|p| cards.contains(&p)));
                    (!picks.iter().any(of_two), usize::MAX - picks.len(), picks)
                })
                .collect();
            answers.sort_by_key(|(without, fewer, _)| (*without, *fewer));
            tried.cut_off |= answers.len() > MOST_ANSWERS;
            answers.into_iter().take(MOST_ANSWERS).any(|(.., picks)| {
                let mut then = s.clone();
                then.answer(&picks).is_ok() && some_line(&then, cards, so_far.clone(), is_there, gains, tried)
            })
        }
        Pause::Chance(chance) => {
            let mut outcomes = chance.outcomes();
            let has = |o: &crate::engine::Outcome| match o {
                crate::engine::Outcome::Cards(drawn) => drawn.iter().any(|p| cards.contains(&p.as_str())),
                _ => false,
            };
            outcomes.sort_by_key(|(o, _)| !has(o));
            tried.cut_off |= outcomes.len() > MOST_OUTCOMES;
            outcomes.into_iter().take(MOST_OUTCOMES).any(|(outcome, _)| {
                let mut then = s.clone();
                then.call(outcome).unwrap();
                some_line(&then, cards, so_far.clone(), is_there, gains, tried)
            })
        }
        _ => false,
    }
}

/// The command with each card as its print.
fn alike(s: &Session, command: &Command) -> String {
    let print = |id: &Id| s.state().print_of(*id).map(String::from);
    match command {
        Command::PlayBasic { card } => format!("bench {:?}", print(card)),
        Command::PlayCard { card } => format!("play {:?}", print(card)),
        Command::AttachEnergy { card, onto } => format!("attach {:?} {onto}", print(card)),
        Command::Evolve { card, onto } => format!("evolve {:?} {onto}", print(card)),
        other => format!("{other:?}"),
    }
}

/// Whether the command uses each card: only the order `line` tries commands in, never what ran.
pub(super) fn uses(s: &Session, command: &Command, cards: &[&'static str]) -> Vec<bool> {
    let state = s.state();
    let of = |print: &&'static str| {
        let is = |id: Id| state.print_of(id) == Some(*print);
        let def = cards::of(print).unwrap();
        let used: Vec<Used> = scripts(def).into_iter().map(|(used, _)| used).collect();
        let has = |u: Used| used.contains(&u);
        match command {
            Command::PlayCard { card } => is(*card) && has(Used::FromHand),
            Command::AttachEnergy { card, .. } => is(*card) && has(Used::Attached),
            Command::Evolve { card, .. } => is(*card) && has(Used::Played),
            Command::PlayBasic { card } => {
                (is(*card) && has(Used::Played))
                    || (def.when_benched.is_some() && state.stadium.iter().copied().any(is))
            }
            Command::UseAbility { pokemon } => {
                let mine = state.players[0].active.iter().chain(&state.players[0].bench);
                let mut mine = mine.filter(|pk| pk.stack.contains(pokemon));
                (has(Used::InPlay) && mine.any(|pk| is(*pk.stack.last().unwrap())))
                    || (has(Used::FromHand) && state.players[0].hand.contains(pokemon) && is(*pokemon))
            }
            Command::UseStadium => has(Used::Stadium) && state.stadium.iter().copied().any(is),
            _ => false,
        }
    };
    cards.iter().map(of).collect()
}

/// Every word any card file has, those of attacks too.
fn every_word() -> BTreeSet<String> {
    let all = defs().flat_map(parts).flat_map(|(_, _, words)| words);
    all.map(|(text, _)| label(&text)).collect()
}

/// What keeps two words from both being played in one turn, whatever the board.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Limit {
    /// The goal is checked before an attack, and before the opponent's turn: a word only there never is.
    BeforeAnAttack,
    /// One Supporter is played a turn, and only Supporters have either.
    OneSupporter,
    /// The same: one is a Supporter's, the other needs a Supporter played that it isn't.
    AnotherSupporter,
    /// One Ability has both, used once a turn however many Pokémon have it.
    OncePerTurnNamed,
}

/// The limits an effect would lift, letting a player do more in a turn than the rules or a text say: none
/// so far. No catch-all: a new effect says which it lifts.
fn lifted_by_effect(e: &Effect) -> &'static [Limit] {
    match e {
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
        | Effect::DrawFor { .. }
        | Effect::Attach { .. }
        | Effect::Devolve { .. }
        | Effect::HandToDeckBottom { .. }
        | Effect::OpponentDraws { .. }
        | Effect::SelfDamage { .. }
        | Effect::AttackDamage { .. }
        | Effect::Damage { .. }
        | Effect::Counters { .. }
        | Effect::MoveCounters { .. }
        | Effect::Unclassified => &[],
        // It only stops plays.
        Effect::Lockout(_) => &[],
        Effect::ThisTurn(e) => lifted_by(&e.kind),
        Effect::Lasting(e) => lifted_by(&e.effect.kind),
        // Those inside are asked on their own (`effects`).
        Effect::When { .. } | Effect::FlipCoin { .. } | Effect::Modes { .. } => &[],
    }
}

/// The same of a continuous effect.
fn lifted_by(kind: &ContinuousKind) -> &'static [Limit] {
    match kind {
        ContinuousKind::Modifier(kind) => match kind {
            // A second attack comes after the first.
            ModifierKind::SecondAttack => &[],
            ModifierKind::AttackCost(_)
            | ModifierKind::RetreatCost(_)
            | ModifierKind::DamageDone(_)
            | ModifierKind::DamageTaken(_)
            | ModifierKind::Prevent(_)
            | ModifierKind::Hp(_)
            | ModifierKind::Weakness(_)
            | ModifierKind::Resistance(_)
            | ModifierKind::PrizeCards(_)
            | ModifierKind::EvolveEarly(_) => &[],
        },
        ContinuousKind::Restriction(kind) => match kind {
            Restriction::NoAbilities { .. }
            | Restriction::NoKnockOutItselfAbilities
            | Restriction::NoAceSpec
            | Restriction::NoSpecialConditions
            | Restriction::KeepsWhenEvolving(_) => &[],
        },
    }
}

/// The card files that lift a limit.
fn that_lift(limit: Limit) -> Vec<&'static str> {
    let lifts = |def: &&'static CardDef| {
        let mut steps = own_scripts(def).into_iter().flat_map(effects);
        let mut lasting = def.continuous.iter();
        steps.any(|e| lifted_by_effect(e).contains(&limit))
            || lasting.any(|e| lifted_by(&e.kind).contains(&limit))
    };
    defs().filter(lifts).map(|def| def.print).collect()
}

/// The limit that keeps a card with one word and one with the other from both being played in one turn, if
/// there is one: `a` and `b` are the card files with a text of this turn that has each.
fn why_not(a: &[&'static CardDef], b: &[&'static CardDef]) -> Option<Limit> {
    if a.is_empty() || b.is_empty() {
        return Some(Limit::BeforeAnAttack);
    }
    let supporter = |d: &&'static CardDef| matches!(d.effect, CardEffect::Supporter(_));
    if a.iter().chain(b).all(supporter) {
        return Some(Limit::OneSupporter);
    }
    let another = |d: &&'static CardDef| Wants::of(d).supporter;
    let not_it = |these: &[&'static CardDef], those: &[&'static CardDef]| {
        let other = |d| {
            those
                .iter()
                .all(|t| another(t).is_some_and(|f| !f.passes(card_of(d))))
        };
        these.iter().all(|d| supporter(d) && other(d.print))
    };
    if not_it(a, b) || not_it(b, a) {
        return Some(Limit::AnotherSupporter);
    }
    // One card file has both, so it takes two copies.
    if let ([a], [b]) = (a, b)
        && a.print == b.print
        && let CardEffect::Pokemon(def) = &a.effect
        && let Some(ability) = &def.ability
        && ability.one_per_turn_named.is_some()
    {
        return Some(Limit::OncePerTurnNamed);
    }
    None
}

/// Every two words any card file has, a word with itself too.
fn every_pair() -> Vec<Pair> {
    let every: Vec<String> = every_word().into_iter().collect();
    let of = |(i, a): (usize, &String)| every[i..].iter().map(|b| pair(a, b)).collect::<Vec<_>>();
    every.iter().enumerate().flat_map(of).collect()
}

/// Each two words a limit stops.
fn limits() -> BTreeMap<Pair, Limit> {
    let mut with: BTreeMap<String, Vec<&'static CardDef>> = BTreeMap::new();
    for def in of_this_turn() {
        for word in words(def) {
            with.entry(word).or_default().push(def);
        }
    }
    let with = |word: &str| with.get(word).map_or(&[][..], |defs| &defs[..]);
    let limit = |pair: Pair| why_not(with(&pair.0), with(&pair.1)).map(|limit| (pair, limit));
    every_pair().into_iter().filter_map(limit).collect()
}

/// The effects of this turn's texts whose words the engine can't say were played.
fn not_reported() -> BTreeSet<String> {
    let scripts = defs().flat_map(own_scripts).flat_map(effects);
    let not = scripts.filter(|e| matches!(shown(e), Shown::NotReported));
    not.map(|e| label(&format!("{e:?}"))).collect()
}

/// What the boards say of the pairs of words.
struct Played {
    /// Each with a board where a line reaches both.
    on: BTreeMap<Pair, String>,
    /// The others: the boards whose cards have both, and how many of them weren't gone through to the end.
    not: BTreeMap<Pair, (usize, Vec<String>)>,
    limits: BTreeMap<Pair, Limit>,
}

/// The pairs a board can have, by the texts of its cards.
fn pairs_on(case: &Case) -> BTreeSet<Pair> {
    let of = |(print, _): &(&'static str, Route)| words(cards::of(print).unwrap());
    let (first, second) = (of(&case.cards[0]), of(case.cards.last().unwrap()));
    let mut out = BTreeSet::new();
    for a in &first {
        let others = second.iter().filter(|b| case.cards.len() > 1 || *b != a);
        out.extend(others.map(|b| pair(a, b)));
    }
    out
}

/// The boards a pair may count on: those of the runs that compare the odds with the plain reference's
/// (`EVERY_CARD`, `EVERY_PAIR`, `EVERY_TWO_COPIES`), and no others.
fn compared() -> Vec<Case> {
    let one = super::every_word::cases();
    let filed = one
        .into_iter()
        .filter(|case| cards::of(case.cards[0].0).is_some());
    filed.chain(cases()).chain(copies()).collect()
}

fn played() -> Played {
    let boards = compared();
    let limits = limits();
    let on: Mutex<BTreeMap<Pair, String>> = Mutex::default();
    let not: Mutex<BTreeMap<Pair, (usize, Vec<String>)>> = Mutex::default();
    on_threads(&boards, &|case| {
        let left = |pairs: &BTreeSet<Pair>, on: &BTreeMap<Pair, String>| -> BTreeSet<Pair> {
            pairs.iter().filter(|p| !on.contains_key(*p)).cloned().collect()
        };
        let wanted = pairs_on(case);
        if left(&wanted, &on.lock().unwrap()).is_empty() {
            return;
        }
        let enough = |found: BTreeSet<Pair>| {
            let mut on = on.lock().unwrap();
            for pair in found {
                assert!(
                    wanted.contains(&pair),
                    "{}: {pair:?} isn't in its words",
                    case.name()
                );
                on.entry(pair).or_insert_with(|| case.name());
            }
            left(&wanted, &on).is_empty()
        };
        // One that a limit stops isn't looked for on every line: a limit is wrong if a likely one has it.
        let no_limit = |pair: &Pair| !limits.contains_key(pair);
        let missed = || left(&wanted, &on.lock().unwrap()).iter().any(no_limit);
        let tried = pairs_played(case, &enough, &missed);
        let mut not = not.lock().unwrap();
        for pair in left(&wanted, &on.lock().unwrap()) {
            let (boards, cut_off) = not.entry(pair).or_default();
            *boards += 1;
            cut_off.extend(tried.cut_off.then(|| case.name()));
        }
    });
    let on = on.into_inner().unwrap();
    let mut seen = not.into_inner().unwrap();
    let not = every_pair().into_iter().filter(|pair| !on.contains_key(pair));
    let not = not.map(|pair| {
        let boards = seen.remove(&pair).unwrap_or_default();
        (pair, boards)
    });
    let not = not.collect();
    Played { on, not, limits }
}

/// The by-hand runs, as `cargo test --lib` finds each.
const EVERY_PAIR: &str = "every_pair_of";
const EVERY_TWO_COPIES: &str = "every_two_copies";

/// `BOARDS_IN_SUITE` of the boards; the rest by hand, below.
#[test]
fn a_pair_of_words_has_the_plain_references_odds() {
    let out = run(
        &some_of_cards(|a, b| a != b, BOARDS_IN_SUITE),
        1,
        false,
        MOST_IN_SUITE,
    );
    assert_right(&out.in_run(EVERY_PAIR));
}

/// Each two words are both played on some board, or a limit is known that no card file lifts.
#[test]
fn every_two_words_are_both_played_on_a_board() {
    let not_reported = not_reported();
    let Played { on, not, limits } = played();
    let mut why: BTreeMap<Limit, Vec<String>> = BTreeMap::new();
    let mut missing = Vec::new();
    for (pair, (boards, cut_off)) in &not {
        let (a, b) = pair;
        match limits.get(pair) {
            Some(limit) => why.entry(*limit).or_default().push(format!("{a} + {b}")),
            None if cut_off.is_empty() => {
                missing.push(format!(
                    "{a} + {b}: no line of {boards} boards, gone through to the end"
                ));
            }
            None => missing.push(format!(
                "{a} + {b}: not found, but {} of {boards} boards were cut off: {cut_off:?}",
                cut_off.len(),
            )),
        }
    }
    println!(
        "{} pairs of words are both played on a board; {} aren't:",
        on.len(),
        not.len()
    );
    for (limit, pairs) in &why {
        println!("{limit:?}: {} {pairs:?}", pairs.len());
    }
    println!("boards left out: {:#?}", left_out());
    // Each limit is checked by the boards too: a pair it stops is on none.
    let on_a_board = limits.iter().filter(|(pair, _)| on.contains_key(*pair));
    let wrong: Vec<_> = on_a_board.map(|(pair, limit)| (pair, limit, &on[pair])).collect();
    let lifted: Vec<_> = why.keys().map(|limit| (limit, that_lift(*limit))).collect();
    let lifted: Vec<_> = lifted.iter().filter(|(_, by)| !by.is_empty()).collect();
    assert!(
        missing.is_empty() && wrong.is_empty() && lifted.is_empty() && not_reported.is_empty(),
        "with no reason: {missing:#?}\nplayed, though a limit says not: {wrong:#?}\nlimits a card file lifts: {lifted:?}\n\
         words the engine doesn't report: {not_reported:?}",
    );
}

/// `BOARDS_IN_SUITE` of the boards of two copies of a card; the rest by hand, below.
#[test]
fn two_copies_have_the_plain_references_odds() {
    let out = run(
        &some_of_cards(|a, b| a == b, BOARDS_IN_SUITE),
        1,
        false,
        MOST_IN_SUITE,
    );
    assert_right(&out.in_run(EVERY_TWO_COPIES));
}

/// Every board of two copies of a card.
#[test]
#[ignore = "the full run, by hand (about 3 minutes)"]
fn every_two_copies_have_the_plain_references_odds() {
    let began = std::time::Instant::now();
    let out = run(&by_hand(copies, copies), 1, true, MOST).in_run(EVERY_TWO_COPIES);
    println!("{} s", began.elapsed().as_secs());
    out.print();
    assert_right_and_all_asked(&out);
}

/// Every board of two cards.
#[test]
#[ignore = "the full run, by hand"]
fn every_pair_of_words_has_the_plain_references_odds() {
    let began = std::time::Instant::now();
    let out = run(&by_hand(cases, cases), 1, true, MOST).in_run(EVERY_PAIR);
    println!("{} s", began.elapsed().as_secs());
    out.print();
    assert_right_and_all_asked(&out);
}

// ---- what counts as played --------------------------------------------------------------------

const JANINE: &str = "PRE-112"; // up to 2 Darkness Pokémon get an Energy from the deck; the Active: Poisoned
const DARKNESS: &str = "MEE-7";
const CRUSHING_HAMMER: &str = "POR-71"; // heads: discards an Energy from an opponent's Pokémon
const POFFIN: &str = "ASC-184"; // up to 2 Basics with 70 HP or less from the deck to the Bench, then a shuffle
const KARRABLAST: &str = "BLK-9"; // evolves early while the player has Shelmet in play
const SHELMET: &str = "JTG-12";
const MUNKIDORI: &str = "ASC-99"; // with {D} on it: moves up to 3 damage counters to the opponent's

/// Every way this card can be played on the board: what it did on the table, as `seen` tells it, and the
/// words it reached.
fn plays<T: Ord>(
    board: &Board,
    print: &'static str,
    seen: &dyn Fn(&Session) -> T,
) -> BTreeSet<(T, Vec<String>)> {
    let mut s = board.build();
    let hand = &s.state().players[0].hand;
    let card = hand.iter().find(|&&id| s.state().print_of(id) == Some(print));
    let card = *card.unwrap();
    s.submit(Command::PlayCard { card }).unwrap();
    let mut out = BTreeSet::new();
    let mut open = vec![s];
    while let Some(s) = open.pop() {
        let mut goes_on = |step: &dyn Fn(&mut Session<'static>)| {
            let mut then = s.clone();
            step(&mut then);
            open.push(then);
        };
        match s.pause() {
            Pause::Choice(choice) => {
                let only = choice.only_answer();
                for picks in only.map_or_else(|| answer_sets(choice), |one| vec![one]) {
                    goes_on(&|s| s.answer(&picks).unwrap());
                }
            }
            Pause::Chance(chance) => {
                for (outcome, _) in chance.outcomes() {
                    goes_on(&|s| s.call(outcome.clone()).unwrap());
                }
            }
            _ => {
                let mut reached = Reached::new();
                note(&s, print, &mut reached);
                out.insert((seen(&s), reached.into_iter().map(|(_, word)| word).collect()));
            }
        }
    }
    out
}

/// Janine's Secret Art gives an Energy to the Active, to a Benched Pokémon or to both. "If you attached Energy
/// to your Active Pokémon in this way, it is now Poisoned" is played only with the first and the last.
#[test]
fn what_is_behind_a_condition_counts_only_when_it_held() {
    let b = board(
        &[(&[SABLEYE], &[]), (&["POR-54"], &[])],
        &[JANINE],
        &[DARKNESS, DARKNESS],
    );
    let plays = plays(&b, JANINE, &|s| {
        let active = s.state().players[0].active.as_ref().unwrap();
        (!active.attached.is_empty(), active.conditions.poisoned)
    });
    let seen: BTreeSet<(bool, bool)> = plays.iter().map(|(seen, _)| *seen).collect();
    assert_eq!(seen, BTreeSet::from([(false, false), (true, true)]));
    for ((given, _), words) in &plays {
        for behind in ["When", "if AttachedToActive", "SpecialCondition"] {
            assert_eq!(words.contains(&behind.to_string()), *given, "{behind}: {words:?}");
        }
        assert!(words.contains(&"ShuffleDeck".to_string()), "{words:?}");
    }
}

/// The coin is flipped either way; only heads discards the Energy.
#[test]
fn tails_does_not_count_what_heads_does() {
    let b = Board {
        theirs: Some(SABLEYE),
        on_theirs: vec![DARKNESS],
        ..board(&[(&[RIOLU], &[])], &[CRUSHING_HAMMER], &[])
    };
    let on_theirs = |s: &Session| s.state().players[1].active.as_ref().unwrap().attached.len();
    let plays = plays(&b, CRUSHING_HAMMER, &on_theirs);
    let words = |words: &[&str]| -> Vec<String> { words.iter().map(|w| w.to_string()).collect() };
    // Its Tool stays.
    let expected = [(1, words(&["FlipCoin", "Leave"])), (2, words(&["FlipCoin"]))];
    assert_eq!(plays, BTreeSet::from(expected));
}

/// "You may discard …. If you do, draw 2 cards": left, only the first draw was played.
#[test]
fn a_choice_left_does_not_count_what_is_in_it() {
    let b = board(&[(&[RIOLU], &[])], &[MAY_DISCARD_ITEM, FIGHTING], &[]);
    let plays = plays(&b, MAY_DISCARD_ITEM, &|s| s.state().players[0].discard.len());
    for (discarded, words) in &plays {
        // The Item itself, and the Energy.
        let done = *discarded == 2;
        for inside in ["Modes", "Discard"] {
            assert_eq!(words.contains(&inside.to_string()), done, "{words:?}");
        }
        assert!(words.contains(&"Draw".to_string()));
    }
    let discarded: BTreeSet<usize> = plays.iter().map(|(n, _)| *n).collect();
    assert_eq!(discarded, BTreeSet::from([1, 2]));
}

/// A search that takes nothing isn't played, the shuffle after it is.
#[test]
fn a_search_that_takes_nothing_does_not_count() {
    let b = board(&[(&[RIOLU], &[])], &[POFFIN], &[ABRA, ABRA]);
    let plays = plays(&b, POFFIN, &|s| s.state().players[0].bench.len());
    for (benched, words) in &plays {
        assert_eq!(
            words.contains(&"Search".to_string()),
            *benched > 0,
            "{benched} {words:?}"
        );
        assert!(words.contains(&"ShuffleDeck".to_string()));
    }
    assert!(plays.iter().any(|(n, _)| *n == 0) && plays.iter().any(|(n, _)| *n > 0));
}

/// Karrablast's effect is in force only with Shelmet in play, and its condition holds only then.
#[test]
fn a_continuous_effect_counts_only_where_it_applies() {
    let words = |other: &'static str| {
        let b = board(
            &[(&[RIOLU], &[]), (&[KARRABLAST], &[]), (&[other], &[])],
            &[],
            &[],
        );
        let mut reached = Reached::new();
        note(&b.build(), KARRABLAST, &mut reached);
        reached.into_iter().map(|(_, word)| word).collect::<Vec<_>>()
    };
    assert_eq!(words(SHELMET), ["EvolveEarly", "if InPlay"]);
    assert!(words(MAKUHITA).is_empty());
}

/// Each word is reached by a card of its own: Munkidori's Ability, used once a turn by each.
#[test]
fn one_munkidori_is_not_munkidori_with_itself() {
    let played = |munkidori: usize| {
        let on: (&[&'static str], &[&'static str]) = (&[MUNKIDORI], &[DARKNESS]);
        let pokemon = [vec![(&[RIOLU][..], &[][..])], vec![on; munkidori]].concat();
        let case = Case {
            cards: vec![(MUNKIDORI, (Spot::Bench, Vec::new())); 2],
            stuck: Stuck::No,
            moved: None,
            board: Board {
                counters: 6,
                ..board(&pokemon, &[], &[])
            },
            goals: Vec::new(),
        };
        let found: Mutex<BTreeSet<Pair>> = Mutex::default();
        let all = |pairs: BTreeSet<Pair>| {
            found.lock().unwrap().extend(pairs);
            false
        };
        pairs_played(&case, &all, &|| true);
        found.into_inner().unwrap()
    };
    assert_eq!(played(1), BTreeSet::new());
    assert!(played(2).contains(&pair("MoveCounters", "MoveCounters")));
}

// ---- what the pairs found ---------------------------------------------------------------------

const ENERGY_SWITCH: &str = "MEG-115"; // a Basic Energy from 1 of your Pokémon to another
const PECHARUNT_EX: &str = "SFA-39"; // switches in a Benched Darkness Pokémon, not a Pecharunt ex
const SABLEYE: &str = "TEF-107"; // Basic, Darkness, Retreat Cost 1
const FLUTTER_MANE: &str = "PRE-43"; // Active: the opponent's Active has no Abilities
const RARE_CANDY: &str = "MEG-125";
const DREEPY: &str = "ASC-158"; // Basic, Retreat Cost 1
const ONIX: &str = "MEG-70"; // Basic, Fighting, Retreat Cost 4
const STEELIX: &str = "MEG-93"; // Stage 1 from Onix, Metal, Retreat Cost 4
const GENESECT: &str = "SFA-40"; // Basic, Metal
const MAGNETIC_METAL: &str = "CRI-85"; // The Metal Pokémon it is on has no Retreat Cost
const PIDOVE: &str = "BLK-71"; // Basic, Retreat Cost 1
const UNFEZANT: &str = "BLK-73"; // Stage 2 from Pidove, no Ability, Retreat Cost 0
const DRAGAPULT_EX: &str = "ASC-160"; // Stage 2 from Dreepy, no Ability, Retreat Cost 1
const WONDROUS_PATCH: &str = "PFL-94"; // Basic Psychic Energy, discard pile to a Benched Psychic Pokémon
const ABRA: &str = "MEG-54"; // Basic, Psychic, Retreat Cost 1
const PSYCHIC: &str = "MEE-5";
const NIGHT_STRETCHER: &str = "ASC-196"; // a Pokémon or a Basic Energy, discard pile to the hand
const LUNATONE: &str = "ASC-105"; // with Solrock, discards {F}: draws 3, one a turn for all copies
const LIVELY_STADIUM: &str = "SSP-180"; // each Basic has 30 more HP
const EEVEE: &str = "TWM-135"; // Basic, Colorless
const UMBREON: &str = "30C-91"; // from Eevee, Darkness, Retreat Cost 1
const DUDUNSPARCE: &str = "PRE-80"; // draws 3, then goes into the deck
const FILLER: &str = crate::cards::testing::FILLER_STAGE_2;

/// Each a Pokémon's stack and what is attached, the Active first; the deck is `deck` and 5 cards
/// that do nothing here.
fn board(
    pokemon: &[(&[&'static str], &[&'static str])],
    hand: &[&'static str],
    deck: &[&'static str],
) -> Board {
    let of = |(stack, attached): &(&[&'static str], &[&'static str])| InPlayNow {
        stack: stack.to_vec(),
        attached: attached.to_vec(),
    };
    Board {
        pokemon: pokemon.iter().map(of).collect(),
        hand: hand.to_vec(),
        deck: [deck, &[FILLER; 5]].concat(),
        ..Board::default()
    }
}

fn odds(board: &Board, goal: &Goal) -> f64 {
    searched(&board.build(), goal, None).odds
}

/// Makuhita has an Energy. The one in hand goes onto Riolu, then Energy Switch moves the other
/// there too: certain. An Energy already attached can still come to another Pokémon.
#[test]
fn an_energy_in_play_that_can_be_moved_counts_for_another_pokemon() {
    let b = board(
        &[(&[RIOLU], &[]), (&[MAKUHITA], &[FIGHTING])],
        &[ENERGY_SWITCH, FIGHTING],
        &[],
    );
    let goal = Goal::EnergyAttached {
        pokemon: Some(name(RIOLU)),
        energy: Vec::new(),
        at_least: 2,
    };
    assert_eq!(odds(&b, &goal), 1.0);
    // Only the word's description says so: `attach`, here with nothing that takes from elsewhere.
    let attach = Word::of(&dsl::attach(
        dsl::AnotherPokemon,
        dsl::energy(),
        dsl::exactly(1),
        dsl::all_on_1(dsl::pokemon_in_play(dsl::Yours)),
    ));
    assert_eq!(searched(&b.build(), &goal, Some(attach)).odds, 0.0);
}

/// With the turn's attachment used, an Energy outside play is wanted when an effect can attach it from
/// the discard pile, and not when one can only move an Energy already in play.
#[test]
fn moving_an_energy_in_play_wants_none_from_outside() {
    // Not an Energy goal, which wants every Energy for itself: here one may only pay the retreat.
    let goal = in_play(RIOLU, Place::Active);
    let ignored = |item| {
        let b = board(
            &[(&[MAKUHITA], &[]), (&[RIOLU], &[])],
            &[item, FIGHTING],
            &[FIGHTING],
        );
        let mut s = b.build();
        let card = s.state().players[0].hand.iter().copied();
        let card = card
            .into_iter()
            .find(|&id| s.state().print_of(id) == Some(FIGHTING));
        let onto = s.state().players[0].active.as_ref().unwrap().stack[0];
        s.submit(Command::AttachEnergy {
            card: card.unwrap(),
            onto,
        })
        .unwrap();
        let prints = [(MAKUHITA, 1), (RIOLU, 1), (item, 1), (FIGHTING, 2), (FILLER, 5)];
        let relevance = Relevance::new(
            crate::cards::testing::cards(),
            &goal,
            0,
            prints,
            Reader::default(),
        );
        let relevant = relevance.at(&s, true, true);
        assert!(relevant.plays.contains(item), "{item} helps: {relevant:?}");
        relevant.ignored.iter().flatten().any(|p| p.as_str() == FIGHTING)
    };
    assert!(ignored(ENERGY_SWITCH));
    assert!(!ignored(crate::cards::testing::ENERGY_ATTACH_ITEM));
}

/// The Energy goes onto Hariyama before Draw 4 Supporter shuffles the hand's other card (this
/// turn's draw) into the deck of 6, and 4 of the 7 are drawn. With the Devolve Item it is Makuhita with that Energy: Corkscrew Punch {F}.
#[test]
fn a_pokemon_that_may_devolve_carries_its_energy() {
    let b = board(
        &[(&[MAKUHITA, HARIYAMA], &[]), (&[RIOLU], &[])],
        &[DRAW_4_SUPPORTER, FIGHTING],
        &[DEVOLVE_ITEM],
    );
    let odds = odds(&b, &can_attack(MAKUHITA, "Corkscrew Punch"));
    assert!(close(odds, 4.0 / 7.0), "{odds}");
}

/// Hand Reset Search Item discards the hand and finds Pecharunt ex, which brings Sableye in. The
/// retreat then needs the Energy, so it goes onto Sableye on the Bench before the hand is
/// discarded: certain.
#[test]
fn an_energy_goes_onto_a_benched_pokemon_that_a_switch_brings_in_later() {
    let b = board(
        &[(&[RIOLU], &[]), (&[SABLEYE], &[]), (&[MAKUHITA], &[])],
        &[HAND_RESET_SEARCH_ITEM, FIGHTING],
        &[PECHARUNT_EX],
    );
    assert_eq!(odds(&b, &in_play(MAKUHITA, Place::Active)), 1.0);
}

/// The opponent's Flutter Mane takes the Ability of the Active. The Basic that Rare Candy evolves
/// is the Active, so it retreats first, and Evolve Draw 3 draws 3 of the 6.
#[test]
fn a_pokemon_that_evolves_leaves_the_active_spot_where_it_has_no_ability() {
    let mut b = board(
        &[(&[MAKUHITA], &[FIGHTING, FIGHTING]), (&[RIOLU], &[])],
        &[RARE_CANDY, EVOLVE_DRAW_STAGE_2],
        &[SOLROCK],
    );
    b.theirs = Some(FLUTTER_MANE);
    let odds = odds(&b, &in_hand(SOLROCK, 1));
    assert!(close(odds, 3.0 / 6.0), "{odds}");
}

/// Makuhita Draw Pokémon draws 2 while Makuhita is in play, and Makuhita evolves into Evolve Draw
/// Pokémon, which draws 2: 4 of the 7. Once it has evolved another Makuhita is wanted, so the
/// one in the deck is told apart from the start (`searched` checks it).
#[test]
fn a_condition_that_holds_until_a_pokemon_evolves_still_wants_its_pokemon() {
    let b = board(
        &[
            (&[RIOLU], &[]),
            (&[MAKUHITA], &[]),
            (&[MAKUHITA_DRAW_POKEMON], &[]),
        ],
        &[EVOLVE_DRAW_POKEMON],
        &[SOLROCK, MAKUHITA],
    );
    let odds = odds(&b, &in_hand(SOLROCK, 1));
    assert!(close(odds, 4.0 / 7.0), "{odds}");
}

/// The same for a Pokémon that has to be on the Bench: Wondrous Patch takes Abra there, until the
/// retreat brings it in. The draw of 2 of the 7 tells another Abra apart from a card that does
/// nothing (`searched` checks it).
#[test]
fn a_condition_on_the_bench_still_wants_its_pokemon_when_a_switch_may_bring_it_in() {
    let mut b = board(
        &[(&[DRAW_2_POKEMON], &[]), (&[MAKUHITA], &[]), (&[ABRA], &[])],
        &[WONDROUS_PATCH, FIGHTING],
        &[ABRA, SOLROCK],
    );
    b.discard = vec![PSYCHIC];
    let goal = Goal::And {
        parts: vec![in_hand(SOLROCK, 1), in_play(MAKUHITA, Place::Active)],
    };
    let odds = odds(&b, &goal);
    assert!(close(odds, 2.0 / 7.0), "{odds}");
}

/// The Energy goes onto Eevee before Draw 4 Supporter shuffles the hand's other card (this turn's
/// draw) into the deck of 6, and 4 of the 7 are drawn. With Umbreon, a Darkness Pokémon, Eevee
/// evolves, Pecharunt ex brings it in and it retreats for {C}: 4 in 7.
#[test]
fn an_energy_goes_onto_a_benched_pokemon_that_evolves_before_the_switch() {
    let b = board(
        &[
            (&[RIOLU], &[]),
            (&[EEVEE], &[]),
            (&[PECHARUNT_EX], &[]),
            (&[MAKUHITA], &[]),
        ],
        &[DRAW_4_SUPPORTER, FIGHTING],
        &[UMBREON],
    );
    let odds = odds(&b, &in_play(MAKUHITA, Place::Active));
    assert!(close(odds, 4.0 / 7.0), "{odds}");
}

/// Dudunsparce draws 3 of the 7 and shuffles itself into the deck, so the Benched Abra is Active.
/// Wondrous Patch, drawn, then needs another Abra for the Bench: both of the two in 3 of 7, 1 in 7.
/// Who is Active matters to nothing else.
#[test]
fn a_condition_on_the_bench_still_wants_its_pokemon_when_the_active_may_leave() {
    let mut b = board(
        &[(&["PRE-79", DUDUNSPARCE], &[]), (&[ABRA], &[])],
        &[],
        &[ABRA, WONDROUS_PATCH],
    );
    b.discard = vec![PSYCHIC];
    let goal = Goal::EnergyAttached {
        pokemon: Some(name(ABRA)),
        energy: Vec::new(),
        at_least: 1,
    };
    let odds = odds(&b, &goal);
    assert!(close(odds, 1.0 / 7.0), "{odds}");
}

/// The first Dudunsparce draws 3 of the 7 and goes into the deck with its Dunsparce, and the other
/// draws 3 of the 6 there are then: Switch, which brings Makuhita in, 3/7 + 4/7 × 3/6 = 5/7. Makuhita
/// stays on the Bench whatever leaves, so no other Pokémon is wanted for the switch, before the
/// first has left or after (`searched` checks it).
#[test]
fn a_bench_that_cannot_run_out_still_cannot_once_a_pokemon_has_left() {
    let dudunsparce: (&[&str], &[&str]) = (&["PRE-79", DUDUNSPARCE], &[]);
    let b = board(
        &[(&[RIOLU], &[]), (&[MAKUHITA], &[]), dudunsparce, dudunsparce],
        &[],
        &[SWITCH, SOLROCK],
    );
    let odds = odds(&b, &in_play(MAKUHITA, Place::Active));
    assert!(close(odds, 5.0 / 7.0), "{odds}");
}

/// Draw 2 Pokémon draws 2 of the 7 and Shared Draw 2 of the 5 left: Solrock 4 in 7. The Devolve Item
/// then makes two Makuhita of the one Makuhita and Shared Draw Test Pokémon. It may also be played
/// before Shared Draw is used, and another copy of that Pokémon is wanted then, so the copy in play
/// doesn't make the one in the deck like any other card (`searched` checks it).
#[test]
fn a_copy_that_may_devolve_first_does_not_stand_in_for_another() {
    let b = board(
        &[
            (&[DRAW_2_POKEMON], &[]),
            (&[MAKUHITA, SHARED_DRAW_POKEMON], &[]),
            (&[MAKUHITA], &[]),
        ],
        &[DEVOLVE_ITEM],
        &[SOLROCK, SHARED_DRAW_POKEMON],
    );
    let two = Goal::InPlay {
        cards: CardGroup {
            names: vec![name(MAKUHITA)],
            prints: Vec::new(),
        },
        at_least: 2,
        place: Place::InPlay,
    };
    let goal = Goal::And {
        parts: vec![in_hand(SOLROCK, 1), two],
    };
    let odds = odds(&b, &goal);
    assert!(close(odds, 4.0 / 7.0), "{odds}");
}

/// Draw 2 Pokémon draws 2 of the 7, and with Fighting Energy among them Makuhita has one: 2 in 7.
/// Night Stretcher could take back an Energy a retreat discards, one attached from the hand too, so the
/// retreat matters before the Energy is attached as after it: Mega Lucario ex, which would free an Active
/// Riolu, is told apart from the start (`searched` checks it).
#[test]
fn an_energy_attached_from_the_hand_counts_the_same_before_and_after() {
    let b = Board {
        asleep: true,
        discard: vec![SOLROCK],
        ..board(
            &[(&[DRAW_2_POKEMON], &[]), (&[MAKUHITA], &[]), (&[RIOLU], &[])],
            &[NIGHT_STRETCHER],
            &[FIGHTING, MEGA_LUCARIO_EX],
        )
    };
    let goal = Goal::EnergyAttached {
        pokemon: Some(name(MAKUHITA)),
        energy: Vec::new(),
        at_least: 1,
    };
    let odds = odds(&b, &goal);
    assert!(close(odds, 2.0 / 7.0), "{odds}");
}

/// Flutter Mane takes the Active Lunatone's Ability, and the one Energy can't pay both its retreat and
/// Lunar Cycle. Draw 2 Pokémon draws 2 of the 7: Makuhita, 6 in 21, or the other Lunatone without
/// it, 5 in 21, which is Benched and draws 3 of the 5 left. 6/21 + 5/21 × 3/5 = 3/7.
#[test]
fn a_copy_whose_ability_is_taken_away_does_not_stand_in_for_another() {
    let mut b = board(
        &[(&[LUNATONE], &[]), (&[SOLROCK], &[]), (&[DRAW_2_POKEMON], &[])],
        &[FIGHTING],
        &[LUNATONE, MAKUHITA],
    );
    b.theirs = Some(FLUTTER_MANE);
    let odds = odds(&b, &in_hand(MAKUHITA, 1));
    assert!(close(odds, 3.0 / 7.0), "{odds}");
}

/// Solrock (110 HP) holds 120 damage under Lively Stadium, and is Knocked Out once the Plain Test Stadium
/// replaces it. Draw 2 Pokémon's 2 and Lunar Cycle's 3 come first: Makuhita 5 in 7. As Solrock may
/// be gone before Lunar Cycle, another is told apart from the start (`searched` checks it).
#[test]
fn a_condition_still_wants_its_pokemon_when_it_may_be_knocked_out() {
    let b = Board {
        stadium: Some(LIVELY_STADIUM),
        counters: 12,
        ..board(
            &[(&[SOLROCK], &[]), (&[LUNATONE], &[]), (&[DRAW_2_POKEMON], &[])],
            &[FIGHTING, PLAIN_STADIUM],
            &[SOLROCK, MAKUHITA],
        )
    };
    let goal = Goal::And {
        parts: vec![in_hand(MAKUHITA, 1), in_play(PLAIN_STADIUM, Place::InPlay)],
    };
    let odds = odds(&b, &goal);
    assert!(close(odds, 5.0 / 7.0), "{odds}");
}

/// Rare Candy puts Dragapult ex on the Active Dreepy, which wakes it up, and the Fighting Energy
/// pays its Retreat Cost of 1 for Makuhita: 100%. Dragapult ex draws and searches nothing, so waking the
/// Active up is all it is wanted for. In the deck with a draw it is told apart: Draw 2 Pokémon finds it
/// among the 7 in 2 of 7.
#[test]
fn a_pokemon_put_on_the_active_by_an_effect_wakes_it_up() {
    let goal = in_play(MAKUHITA, Place::Active);
    let dreepy_asleep = |hand: &[&'static str], deck: &[&'static str]| Board {
        asleep: true,
        ..board(
            &[(&[DREEPY], &[]), (&[MAKUHITA], &[]), (&[DRAW_2_POKEMON], &[])],
            hand,
            deck,
        )
    };
    let in_hand = odds(&dreepy_asleep(&[FIGHTING, RARE_CANDY, DRAGAPULT_EX], &[]), &goal);
    assert!(close(in_hand, 1.0), "{in_hand}");
    let to_draw = dreepy_asleep(&[FIGHTING, RARE_CANDY], &[DRAGAPULT_EX, SOLROCK]);
    let to_draw = odds(&to_draw, &goal);
    assert!(close(to_draw, 2.0 / 7.0), "{to_draw}");
}

/// The same for a Retreat Cost: with no Energy, Rare Candy puts Unfezant (Retreat Cost 0) on the Active
/// Pidove (1), which then retreats for Makuhita.
#[test]
fn a_pokemon_put_on_the_active_by_an_effect_makes_it_cheaper_to_retreat() {
    let b = board(
        &[(&[PIDOVE], &[]), (&[MAKUHITA], &[])],
        &[RARE_CANDY, UNFEZANT],
        &[],
    );
    let odds = odds(&b, &in_play(MAKUHITA, Place::Active));
    assert!(close(odds, 1.0), "{odds}");
}

/// The same where only an effect makes the new card's Retreat Cost less: Magnetic Metal Energy is on
/// Onix (Fighting, Retreat Cost 4), and Steelix (4 as printed) is a Metal Pokémon, so it has none.
/// Another Metal Pokémon in play doesn't help: it isn't the one with the Energy.
#[test]
fn evolving_makes_the_active_one_an_effect_lets_retreat() {
    let b = board(
        &[
            (&[ONIX], &[MAGNETIC_METAL]),
            (&[MAKUHITA], &[]),
            (&[GENESECT], &[]),
        ],
        &[STEELIX],
        &[],
    );
    let odds = odds(&b, &in_play(MAKUHITA, Place::Active));
    assert!(close(odds, 1.0), "{odds}");
}
