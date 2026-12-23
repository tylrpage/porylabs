//! What a look at the top cards of the deck leaves for a later draw, look, search and shuffle, after
//! each way of treating the cards it doesn't take (#278). The seam is the engine's commands on real
//! cards; what comes next follows from the card texts: the known top cards, then the pool's, then the
//! bottom ones, first those that went there first.

use std::collections::BTreeSet;

use super::{Chance, Command, Outcome, Pause, Pick, Put, Session};
use crate::cards::testing::*;
use crate::game::Id;
use crate::game::record::Contents;

const DREEPY: &str = "ASC-158";
const DRAKLOAK: &str = "ASC-159"; // the top 2: 1 to the hand, the other on the bottom
const DELIBIRD: &str = "DLR-79"; // Active: the top 6, an Energy to the hand, the others on the bottom
const TATSUGIRI: &str = "TWM-131"; // Active: the top 6, a Supporter to the hand, the others shuffled in
const EXPLORER: &str = "PRE-107"; // the top 6: 2 to the hand, the others discarded
const POKEGEAR: &str = "BLK-84"; // the top 7, a Supporter to the hand, the others shuffled in
const ULTRA_BALL: &str = "MEG-131"; // discard 2: search the deck for a Pokémon, then shuffle
const MAKUHITA: &str = "MEG-72";
const HARIYAMA: &str = "MEG-73";
const BUDEW: &str = "PRE-4";
const BOSS: &str = "ASC-183";
const FIGHTING: &str = "MEE-14";
const PSYCHIC: &str = "MEE-5";

/// Your turn 1, going second: the first of `hand` Active, the next `bench` Benched and `deck` left in
/// the deck.
fn ready(hand: [&str; 7], bench: usize, deck: &[&str]) -> Session<'static> {
    let prizes = [FIGHTING; 6];
    let mut all: Contents = Vec::new();
    for print in hand.iter().chain(&prizes).chain(&[FIGHTING]).chain(deck) {
        match all.iter_mut().find(|(p, _)| p == print) {
            Some((_, n)) => *n += 1,
            None => all.push((print.to_string(), 1)),
        }
    }
    let s = your_turn_1_going_second(all, &hand, bench, &prizes, FIGHTING);
    assert_eq!(s.state().players[0].deck.size() as usize, deck.len());
    s
}

/// Two Drakloak in play, evolved from the Active and the Benched Dreepy.
fn two_drakloak(deck: &[&str]) -> Session<'static> {
    let hand = [DREEPY, DREEPY, DRAKLOAK, DRAKLOAK, ULTRA_BALL, FIGHTING, POKEGEAR];
    let mut s = ready(hand, 1, deck);
    for pokemon in in_play(&s) {
        let card = in_hand(&s, DRAKLOAK)[0];
        s = s.with_card_put(card, Put::Evolved(pokemon));
    }
    s
}

fn in_play(s: &Session) -> Vec<Id> {
    let me = &s.state().players[0];
    me.active.iter().chain(&me.bench).map(|pk| pk.stack[0]).collect()
}

fn ability(s: &mut Session, which: usize) {
    let pokemon = in_play(s)[which];
    s.submit(Command::UseAbility { pokemon }).unwrap();
}

fn play(s: &mut Session, print: &str) {
    let card = in_hand(s, print)[0];
    s.submit(Command::PlayCard { card }).unwrap();
}

fn sees(s: &mut Session, cards: &[&str]) {
    s.call(Outcome::Cards(prints(cards))).unwrap();
}

/// The prints of the choice's options.
fn offered(s: &Session) -> BTreeSet<String> {
    let Pause::Choice(choice) = s.pause() else {
        panic!("{:?}", s.pause())
    };
    let print = |pick: &Pick| match pick {
        Pick::Card(id) => s.state().print_of(*id).unwrap().to_string(),
        Pick::Print(print) => print.clone(),
        pick => panic!("{pick:?}"),
    };
    choice.options.iter().map(print).collect()
}

fn take(s: &mut Session, print: &str) {
    let Pause::Choice(choice) = s.pause().clone() else {
        panic!("{:?}", s.pause())
    };
    let is = |pick: &&Pick| match pick {
        Pick::Card(id) => s.state().print_of(*id) == Some(print),
        pick => **pick == Pick::Print(print.into()),
    };
    let pick = choice.options.iter().find(is).unwrap().clone();
    s.answer(&[pick]).unwrap();
}

fn set(cards: &[&str]) -> BTreeSet<String> {
    cards.iter().map(|p| p.to_string()).collect()
}

/// The pool of the chance the session waits for.
fn pool(s: &Session) -> Contents {
    let Pause::Chance(Chance { pool, .. }) = s.pause() else {
        panic!("{:?}", s.pause())
    };
    let mut pool: Contents = pool.iter().filter(|(_, n)| *n > 0).cloned().collect();
    pool.sort();
    pool
}

fn contents(cards: &[(&str, u32)]) -> Contents {
    let mut out: Contents = cards.iter().map(|(p, n)| (p.to_string(), *n)).collect();
    out.sort();
    out
}

#[test]
fn a_look_after_one_put_a_card_on_the_bottom_sees_the_others_first() {
    // Boss's Orders goes to the bottom; the 2 above it are the next look's.
    let mut s = two_drakloak(&[BOSS, MAKUHITA, BUDEW, HARIYAMA]);
    ability(&mut s, 0);
    sees(&mut s, &[BOSS, MAKUHITA]);
    take(&mut s, MAKUHITA);
    ability(&mut s, 1);
    assert_eq!(pool(&s), contents(&[(BUDEW, 1), (HARIYAMA, 1)]));
    sees(&mut s, &[BUDEW, HARIYAMA]);
    take(&mut s, BUDEW);
    // First the card that went to the bottom first.
    let bottom = s.state().players[0].deck.bottom.clone();
    let named: Vec<_> = bottom.iter().map(|&id| s.state().print_of(id).unwrap()).collect();
    assert_eq!(named, [BOSS, HARIYAMA]);
    assert_checks(&s);
}

#[test]
fn a_look_that_reaches_the_card_on_the_bottom_sees_it_for_certain() {
    let mut s = two_drakloak(&[BOSS, MAKUHITA, BUDEW]);
    ability(&mut s, 0);
    sees(&mut s, &[BOSS, MAKUHITA]);
    take(&mut s, MAKUHITA);
    ability(&mut s, 1);
    // One of the 2 comes from the pool.
    assert_eq!(pool(&s), contents(&[(BUDEW, 1)]));
    sees(&mut s, &[BUDEW]);
    assert_eq!(offered(&s), set(&[BOSS, BUDEW]));
    take(&mut s, BOSS);
    assert_eq!(in_hand(&s, BOSS).len(), 1);
    assert_checks(&s);
}

#[test]
fn a_look_at_only_known_cards_is_no_chance() {
    let mut s = two_drakloak(&[BOSS, MAKUHITA]);
    ability(&mut s, 0);
    sees(&mut s, &[BOSS, MAKUHITA]);
    take(&mut s, MAKUHITA);
    ability(&mut s, 1);
    // The one card left goes into the hand (Twilight Masquerade FAQ, 2024-05-23).
    answer_only(&mut s);
    assert_eq!(s.pause(), &Pause::Commands(0));
    assert_eq!(in_hand(&s, BOSS).len(), 1);
    assert_eq!(s.state().players[0].deck.size(), 0);
    assert_checks(&s);
}

#[test]
fn the_draw_for_the_turn_takes_the_card_on_the_bottom_once_no_other_is_left() {
    let mut s = two_drakloak(&[BOSS, MAKUHITA]);
    ability(&mut s, 0);
    sees(&mut s, &[BOSS, MAKUHITA]);
    take(&mut s, MAKUHITA);
    s.submit(Command::EndTurn).unwrap();
    while s.pause() != &Pause::Commands(0) {
        s.roll().unwrap();
    }
    assert_eq!(in_hand(&s, BOSS).len(), 1);
    assert_checks(&s);
}

#[test]
fn a_search_finds_the_card_on_the_bottom_and_its_shuffle_ends_its_place() {
    let mut s = two_drakloak(&[MAKUHITA, BUDEW, HARIYAMA, BOSS]);
    ability(&mut s, 0);
    sees(&mut s, &[MAKUHITA, BUDEW]);
    take(&mut s, BUDEW);
    play(&mut s, ULTRA_BALL);
    let Pause::Choice(cost) = s.pause().clone() else {
        panic!("{:?}", s.pause())
    };
    let fighting = |p: &&Pick| matches!(p, Pick::Card(id) if s.state().print_of(*id) == Some(FIGHTING));
    let paid: Vec<Pick> = cost.options.iter().filter(fighting).take(2).cloned().collect();
    s.answer(&paid).unwrap();
    assert_eq!(offered(&s), set(&[MAKUHITA, HARIYAMA]));
    take(&mut s, HARIYAMA);
    // The card on the bottom is one of the pool's again.
    ability(&mut s, 1);
    assert_eq!(pool(&s), contents(&[(MAKUHITA, 1), (BOSS, 1)]));
    assert_checks(&s);
}

#[test]
fn a_look_that_shuffles_the_others_in_ends_every_known_place() {
    let mut s = two_drakloak(&[MAKUHITA, BUDEW, HARIYAMA, BOSS]);
    ability(&mut s, 0);
    sees(&mut s, &[MAKUHITA, BUDEW]);
    take(&mut s, BUDEW);
    play(&mut s, POKEGEAR);
    // 3 cards are left: the look sees them all.
    sees(&mut s, &[HARIYAMA, BOSS]);
    assert_eq!(offered(&s), set(&[BOSS]));
    s.answer(&[]).unwrap();
    let deck = &s.state().players[0].deck;
    assert_eq!((deck.size(), deck.bottom.len(), deck.top.len()), (3, 0, 0));
    ability(&mut s, 1);
    assert_eq!(pool(&s), contents(&[(MAKUHITA, 1), (HARIYAMA, 1), (BOSS, 1)]));
    assert_checks(&s);
}

#[test]
fn several_cards_on_the_bottom_are_a_group_a_later_draw_takes_any_of() {
    // Delibird sees all but 1 of the 7 and takes the Energy: 5 go to the bottom.
    let hand = [
        DELIBIRD, MAKUHITA, EXPLORER, FIGHTING, FIGHTING, FIGHTING, FIGHTING,
    ];
    let mut s = ready(
        hand,
        0,
        &[PSYCHIC, BOSS, BUDEW, BUDEW, HARIYAMA, HARIYAMA, MAKUHITA],
    );
    ability(&mut s, 0);
    sees(&mut s, &[PSYCHIC, BOSS, BUDEW, BUDEW, HARIYAMA, HARIYAMA]);
    assert_eq!(offered(&s), set(&[PSYCHIC]));
    take(&mut s, PSYCHIC);
    // The next draw is the one card above the group; the one after it is any of the 5.
    for (n, left) in [
        contents(&[(MAKUHITA, 1)]),
        contents(&[(BOSS, 1), (BUDEW, 2), (HARIYAMA, 2)]),
    ]
    .into_iter()
    .enumerate()
    {
        s.submit(Command::EndTurn).unwrap();
        while s.state().turn % 2 == 1 || pool_is_theirs(&s) {
            s.roll().unwrap();
        }
        assert_eq!(pool(&s), left, "draw {n}");
        sees(&mut s, &[if n == 0 { MAKUHITA } else { BOSS }]);
    }
    assert_eq!(in_hand(&s, BOSS).len(), 1);
    assert_checks(&s);
}

fn pool_is_theirs(s: &Session) -> bool {
    use super::ChanceKind::Cards;
    let yours = |c: &Chance| matches!(c.kind, Cards { player: 0, .. });
    !matches!(s.pause(), Pause::Chance(c) if yours(c))
}

#[test]
fn the_others_discarded_are_gone_from_the_deck() {
    let hand = [
        TATSUGIRI, MAKUHITA, EXPLORER, FIGHTING, FIGHTING, FIGHTING, FIGHTING,
    ];
    let deck = [
        BOSS, BUDEW, BUDEW, HARIYAMA, HARIYAMA, MAKUHITA, PSYCHIC, BOSS, BOSS,
    ];
    let mut s = ready(hand, 0, &deck);
    play(&mut s, EXPLORER);
    sees(&mut s, &[BOSS, BUDEW, BUDEW, HARIYAMA, HARIYAMA, MAKUHITA]);
    let Pause::Choice(choice) = s.pause().clone() else {
        panic!("{:?}", s.pause())
    };
    let of = |print: &str| {
        let is = |p: &&Pick| matches!(p, Pick::Card(id) if s.state().print_of(*id) == Some(print));
        choice.options.iter().find(is).unwrap().clone()
    };
    let picks = [of(BUDEW), of(MAKUHITA)];
    s.answer(&picks).unwrap();
    ability(&mut s, 0);
    assert_eq!(pool(&s), contents(&[(PSYCHIC, 1), (BOSS, 2)]));
    // All 3 are seen, though the text says 6.
    sees(&mut s, &[PSYCHIC, BOSS, BOSS]);
    assert_eq!(offered(&s), set(&[BOSS]));
    take(&mut s, BOSS);
    assert_eq!(s.state().players[0].deck.size(), 2);
    assert_checks(&s);
}
