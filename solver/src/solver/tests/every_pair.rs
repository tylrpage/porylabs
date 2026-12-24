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
//! **Whether both can be played in one turn** is the engine's to say (`both_run`): a line on
//! one of the boards where both cards' texts run or are in force. A pair with none is listed with
//! why, which `why_not` works out from the card files.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

use super::board_filter::by_hand;
use super::can_attack::can_attack;
use super::described::{in_play, label, lasting_words, parts, searched, words_of};
use super::every_word::{
    BOARDS_IN_SUITE, Board, Case, InPlayNow, MOST, MOST_IN_SUITE, Route, Spot, Used, Wants, assert_right,
    assert_right_and_all_asked, board_for, can_start, card_of, defs, effects, moves, on_threads, run,
    scripts,
};
use super::inert::{SOLROCK, SWITCH};
use super::*;
use crate::cards::dsl::UsedFrom;
use crate::cards::{self, Ability, CardDef, CardEffect, Script, dsl};
use crate::engine::continuous::{Role, Source, in_force};
use crate::engine::{Command, Condition, ContinuousKind, Effect, InPlay, Pause, Pick, Restriction};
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
                let mut case = board_for(placed, &[], false);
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
    let mut out: Vec<(bool, Starts, bool)> = Vec::new();
    for (i, &a) in all.iter().enumerate() {
        for &b in &all[i..] {
            // A deck has one ACE SPEC card.
            if !which(a.print, b.print) || [a, b].iter().all(|d| card_of(d.print).ace_spec) {
                continue;
            }
            for (meet, at_a, at_b) in starts(a, b) {
                // Asleep too where both can be used at once, as for a card on its own.
                for asleep in [false, true].into_iter().filter(|asleep| !(*asleep && meet)) {
                    out.push((!meet, [(a.print, at_a), (b.print, at_b)], asleep));
                }
            }
        }
    }
    out.sort_by_key(|(later, ..)| *later);
    let made = |(_, placed, asleep): (bool, Starts, bool)| {
        let placed = placed.map(|(print, at)| (print, (at, Vec::new())));
        let mut case = board_for(placed.to_vec(), &[], asleep);
        case.goals.extend(both_goals(&case));
        case
    };
    let every = out.len().div_ceil(most).max(1);
    out.into_iter().step_by(every).map(made).collect()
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

/// A text of a card, or one mode of it: its words, and how the engine shows that it ran.
struct Text {
    words: BTreeSet<String>,
    ran: Ran,
}

enum Ran {
    /// The engine came to one of these effects.
    Steps(Vec<Effect>),
    /// The continuous effect at this place in the card file applies to something.
    InForce(usize),
}

/// The texts of a card for this turn: each script with what it does whatever mode is chosen, each
/// mode on its own, and each continuous effect.
fn texts(def: &'static CardDef) -> Vec<Text> {
    let named = |words: BTreeMap<String, _>| words.keys().map(|text| label(text)).collect();
    let mut out = Vec::new();
    let watching = def.when_benched.iter().map(|t| &t.script);
    for script in scripts(def).into_iter().map(|(_, s)| s).chain(watching) {
        let mut whole = script.clone();
        for step in &mut whole.steps {
            let Effect::Modes { modes, may: None } = step else {
                continue;
            };
            for mode in std::mem::take(modes) {
                let of_mode = Script {
                    steps: mode.clone(),
                    ..Script::default()
                };
                out.push(Text {
                    words: named(words_of(&of_mode)),
                    ran: Ran::Steps(mode),
                });
            }
        }
        let steps = script.costs.iter().chain(&script.steps).cloned().collect();
        out.push(Text {
            words: named(words_of(&whole)),
            ran: Ran::Steps(steps),
        });
    }
    for (at, e) in def.continuous.iter().enumerate() {
        out.push(Text {
            words: lasting_words(e).iter().map(|(text, _)| label(text)).collect(),
            ran: Ran::InForce(at),
        });
    }
    let all: BTreeSet<String> = out.iter().flat_map(|t| t.words.clone()).collect();
    assert_eq!(all, words(def), "{}", def.print);
    out
}

/// A text of one of the board's two cards.
type Of<'t> = (&'static str, &'t Text);

/// Whether some line of the turn, played by the engine, has both texts run or in force, by the
/// engine's own report: those of two cards, or with `one_card` of one.
fn both_run(case: &Case, both: [Of; 2], one_card: bool) -> bool {
    let cards = both.map(|(print, _)| print);
    // The cards whose text it was each time, so far.
    let ran = [BTreeSet::new(), BTreeSet::new()];
    let gains = |s: &Session, command: &Command, ran: &[BTreeSet<Id>; 2]| {
        let uses = uses(s, command, &cards);
        uses.iter().zip(ran).any(|(uses, ran)| *uses && ran.is_empty()) || (cards[0] == cards[1] && uses[0])
    };
    let is_there = |s: &Session, ran: &mut _| both_ran(s, both, one_card, ran);
    some_line(
        &case.board.build(),
        &cards,
        ran,
        &is_there,
        &gains,
        &mut STEPS.clone(),
    )
}

/// Notes the texts that ran or are in force at this position.
fn both_ran(s: &Session, both: [Of; 2], one_card: bool, ran: &mut [BTreeSet<Id>; 2]) -> bool {
    let print = |id| s.state().print_of(id);
    for ((of, text), ran) in both.iter().zip(&mut *ran) {
        match &text.ran {
            Ran::Steps(effects) => {
                let came = s.ran().iter();
                let its = came.filter(|(id, effect)| print(*id) == Some(*of) && effects.contains(effect));
                ran.extend(its.map(|(id, _)| *id));
            }
            Ran::InForce(at) => {
                let on = in_force(s, of).into_iter().filter(|(_, i)| i == at);
                ran.extend(on.map(|(id, _)| id));
            }
        }
    }
    let [first, second] = &*ran;
    first.iter().any(|a| second.iter().any(|b| one_card || a != b))
}

/// Whether `is_there` holds somewhere on a line of the turn, played by the engine: `so_far` is what it
/// keeps along the line. Lines with these cards are tried first, and of the commands those that gain.
pub(super) fn some_line<T: Clone>(
    s: &Session<'static>,
    cards: &[&str],
    mut so_far: T,
    is_there: &dyn Fn(&Session, &mut T) -> bool,
    gains: &dyn Fn(&Session, &Command, &T) -> bool,
    steps: &mut u32,
) -> bool {
    if *steps == 0 {
        return false;
    }
    *steps -= 1;
    if is_there(s, &mut so_far) {
        return true;
    }
    let print = |id| s.state().print_of(id);
    match s.pause() {
        Pause::Commands(0) => {
            let mut next = Vec::new();
            let mut tried = Vec::new();
            for (command, legal) in s.legal_commands() {
                if legal.is_err() || matches!(command, Command::Attack { .. } | Command::EndTurn) {
                    continue;
                }
                // One that uses a card whose text is still to run comes first.
                let gains = gains(s, &command, &so_far);
                // Copies of a card are tried once.
                let like = alike(s, &command);
                if !tried.contains(&like) {
                    tried.push(like);
                    next.push((!gains, command));
                }
            }
            next.sort_by_key(|(later, _)| *later);
            next.into_iter().any(|(_, command)| {
                let mut then = s.clone();
                then.submit(command).unwrap();
                some_line(&then, cards, so_far.clone(), is_there, gains, steps)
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
            answers.into_iter().take(12).any(|(.., picks)| {
                let mut then = s.clone();
                then.answer(&picks).is_ok() && some_line(&then, cards, so_far.clone(), is_there, gains, steps)
            })
        }
        Pause::Chance(chance) => {
            let mut outcomes = chance.outcomes();
            let has = |o: &crate::engine::Outcome| match o {
                crate::engine::Outcome::Cards(drawn) => drawn.iter().any(|p| cards.contains(&p.as_str())),
                _ => false,
            };
            outcomes.sort_by_key(|(o, _)| !has(o));
            outcomes.into_iter().take(4).any(|(outcome, _)| {
                let mut then = s.clone();
                then.call(outcome).unwrap();
                some_line(&then, cards, so_far.clone(), is_there, gains, steps)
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

/// Why no two cards with these words are both played in one turn, if the card files say.
fn why_not(a: &str, b: &str) -> Option<&'static str> {
    let with = |word: &str| -> Vec<&'static CardDef> {
        let has = |d: &&&'static CardDef| words(d).contains(word);
        of_this_turn().iter().filter(has).copied().collect()
    };
    let (a, b) = (with(a), with(b));
    if a.is_empty() || b.is_empty() {
        return Some(
            "one is only in attacks, or in what runs in the opponent's turn: after the goal is checked",
        );
    }
    let supporter = |d: &&'static CardDef| matches!(d.effect, CardEffect::Supporter(_));
    if a.iter().chain(&b).all(supporter) {
        return Some("only Supporters have either, and one is played a turn");
    }
    let stadium = |d: &&'static CardDef| card_of(d.print).is_stadium();
    let another = |d: &&'static CardDef| Wants::of(d).stadium.is_some();
    if (a.iter().all(stadium) && b.iter().all(another)) || (b.iter().all(stadium) && a.iter().all(another)) {
        return Some("one is a Stadium's, the other needs another Stadium in play");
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
    if not_it(&a, &b) || not_it(&b, &a) {
        return Some("one is a Supporter's, the other needs another Supporter played");
    }
    // One card file has both, so it takes two copies.
    if let ([a], [b]) = (&a[..], &b[..])
        && a.print == b.print
    {
        if stadium(a) {
            return Some("one Stadium has them, and one is in play at a time");
        }
        if let CardEffect::Pokemon(def) = &a.effect
            && def
                .ability
                .as_ref()
                .is_some_and(|ability| ability.one_per_turn_named.is_some())
        {
            return Some("one Ability has them, used once a turn however many have it");
        }
    }
    None
}

/// The pairs of words no board has both of played on, and of the others how many.
fn not_played() -> (usize, Vec<(String, String)>) {
    let every: Vec<String> = every_word().into_iter().collect();
    let boards: Vec<Case> = super::every_word::cases()
        .into_iter()
        .filter(|case| cards::of(case.cards[0].0).is_some())
        .chain(cases())
        .chain(copies())
        .collect();
    let played: Mutex<BTreeSet<(String, String)>> = Mutex::default();
    on_threads(&boards, &|case| {
        let of = |(print, _): &(&'static str, Route)| (*print, texts(cards::of(print).unwrap()));
        let first = of(&case.cards[0]);
        let second = of(case.cards.last().unwrap());
        let one_card = case.cards.len() == 1;
        for a in &first.1 {
            for b in &second.1 {
                let pairs = pairs_of(a, b, one_card);
                let new = !pairs.is_subset(&played.lock().unwrap());
                if new && both_run(case, [(first.0, a), (second.0, b)], one_card) {
                    played.lock().unwrap().extend(pairs);
                }
            }
        }
    });
    let played = played.into_inner().unwrap();
    let mut not = Vec::new();
    for (i, a) in every.iter().enumerate() {
        for b in &every[i..] {
            let pair = (a.clone(), b.clone());
            if !played.contains(&pair) {
                not.push(pair);
            }
        }
    }
    (played.len(), not)
}

/// The pairs of words two texts have: one of each. Of one card, two different words.
fn pairs_of(first: &Text, second: &Text, one_card: bool) -> BTreeSet<(String, String)> {
    let mut out = BTreeSet::new();
    for a in &first.words {
        for b in second.words.iter().filter(|b| !one_card || *b != a) {
            out.insert((a.min(b).clone(), a.max(b).clone()));
        }
    }
    out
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

/// Each two words are both played on some board, or it is known why they can't be.
#[test]
fn every_two_words_are_both_played_on_a_board() {
    let (played, not) = not_played();
    let mut why: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for (a, b) in &not {
        let reason = why_not(a, b).unwrap_or("NOT KNOWN");
        why.entry(reason).or_default().push(format!("{a} + {b}"));
    }
    println!(
        "{played} pairs of words are both played on a board; {} aren't:",
        not.len()
    );
    for (reason, pairs) in &why {
        println!("{reason}: {} {pairs:?}", pairs.len());
    }
    println!("boards left out: {:#?}", left_out());
    assert!(!why.contains_key("NOT KNOWN"));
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
