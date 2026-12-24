//! The fewest cards an effect may take from the deck, from the top cards of it, or from the discard pile
//! (#325, `Count::fewest`). The seam is the engine's commands; what is expected follows from the rulings: a
//! search for any card takes at least 1, in an attack too
//! (TPCi Rules Team 2026-02-19, https://compendium.pokegym.net/ruling/2301/), and one for a kind of card may find none
//! (2008-05-08, https://compendium.pokegym.net/ruling/903/).

use super::{ChoiceKind, Command, Outcome, Pause, Session};
use crate::cards::testing::*;
use crate::game::record::Contents;

const MAKUHITA: &str = "MEG-72"; // the rest of every deck
const RIOLU: &str = "MEG-76";
const BUDEW: &str = "PRE-4"; // Basic, 30 HP
const LUCARIO: &str = "30C-83"; // from Riolu, no Ability
const FIGHTING: &str = "MEE-14";
const BOSS: &str = "ASC-183";
const FIRE: &str = "MEE-2";
const SALANDIT: &str = "ASC-34";
const SALAZZLE_EX: &str = "POR-16"; // Nasty Plot: up to 2 cards from the deck
const ULTRA_BALL: &str = "MEG-131"; // discard 2: a Pokémon from the deck
const POFFIN: &str = "TEF-144"; // up to 2 Basic Pokémon onto the Bench
const CRISPIN: &str = "PRE-105"; // up to 2 Basic Energy, onto a Pokémon and into the hand
const SALVATORE: &str = "TEF-160"; // evolves 1 of your Pokémon
const NASTY_PLOT: Command = Command::Attack { attack: 0 };
const RUMMAGE: Command = Command::Attack { attack: 0 };
const SALVAGE: Command = Command::Attack { attack: 1 };

fn play(s: &mut Session, print: &str) {
    let card = in_hand(s, print)[0];
    s.submit(Command::PlayCard { card }).unwrap();
}

/// How few and how many the search asked takes.
fn takes(s: &Session) -> (u32, u32) {
    let Pause::Choice(choice) = s.pause() else {
        panic!("{:?}", s.pause());
    };
    assert_eq!(choice.kind, ChoiceKind::Search);
    (choice.min, choice.max)
}

/// Your turn 1, going second: the first of `hand` Active, exactly `deck` left in the deck.
fn with_deck_of(hand: [&str; 7], deck: &[&str]) -> Session<'static> {
    let prizes = [FIGHTING; 6];
    let mut all: Contents = Vec::new();
    for print in hand.iter().chain(&prizes).chain(&[FIGHTING]).chain(deck) {
        match all.iter_mut().find(|(p, _)| p == print) {
            Some((_, n)) => *n += 1,
            None => all.push((print.to_string(), 1)),
        }
    }
    let s = your_turn_1_going_second(all, &hand, 0, &prizes, FIGHTING);
    assert_eq!(s.state().players[0].deck.size() as usize, deck.len());
    s
}

/// The search asked takes from 1 to `max`: nothing is refused, and one card is enough.
fn takes_at_least_1(s: &mut Session, max: u32, what: &str) {
    assert_eq!(takes(s), (1, max), "{what}");
    assert!(s.answer(&[]).is_err(), "{what}: taking nothing is refused");
    let Pause::Choice(choice) = s.pause().clone() else {
        panic!("{what}: {:?}", s.pause());
    };
    s.answer(&choice.options[..1]).unwrap();
    assert_checks(s);
}

#[test]
fn a_search_of_the_deck_for_up_to_2_of_any_card_takes_at_least_1() {
    for (deck, max) in [
        (&[RIOLU, BOSS, MAKUHITA][..], 2),
        (&[RIOLU, BOSS], 2),
        (&[RIOLU], 1),
    ] {
        let what = format!("a Supporter, {} in the deck", deck.len());
        let supporter = SEARCH_2_CARDS_SUPPORTER;
        let hand = [MAKUHITA, supporter, BOSS, BOSS, BOSS, BOSS, BOSS];
        let mut s = with_deck_of(hand, deck);
        play(&mut s, supporter);
        takes_at_least_1(&mut s, max, &what);

        let what = format!("an attack, {} in the deck", deck.len());
        let hand = [SALANDIT, SALAZZLE_EX, FIRE, BOSS, BOSS, BOSS, BOSS];
        let mut s = with_on_active(&with_deck_of(hand, deck), 0, &[SALAZZLE_EX, FIRE]);
        s.submit(NASTY_PLOT).unwrap();
        takes_at_least_1(&mut s, max, &what);
    }
}

#[test]
fn an_attacks_look_at_the_top_cards_for_up_to_2_of_any_card_takes_at_least_1() {
    for (seen, max) in [(&[RIOLU, BOSS, FIGHTING, MAKUHITA][..], 2), (&[RIOLU], 1)] {
        let mut s = with_deck_of([RUMMAGING_POKEMON, BOSS, BOSS, BOSS, BOSS, BOSS, BOSS], seen);
        s.submit(RUMMAGE).unwrap();
        if matches!(s.pause(), Pause::Chance(_)) {
            s.call(Outcome::Cards(prints(seen))).unwrap();
        }
        takes_at_least_1(&mut s, max, &format!("{} cards seen", seen.len()));
    }
}

#[test]
fn an_attacks_choice_from_the_discard_pile_of_up_to_2_of_any_card_takes_at_least_1() {
    for (pile, max) in [(&[RIOLU, BOSS, FIGHTING][..], 2), (&[BOSS], 1)] {
        let (mut s, _) = with_discard_pile(&[RUMMAGING_POKEMON], &[], &[], pile);
        s.submit(SALVAGE).unwrap();
        takes_at_least_1(&mut s, max, &format!("{} cards in the pile", pile.len()));
    }
    // Nothing there: nothing to ask, and an attack is legal all the same.
    let (mut s, _) = with_discard_pile(&[RUMMAGING_POKEMON], &[], &[], &[]);
    s.submit(SALVAGE).unwrap();
    assert!(!matches!(s.pause(), Pause::Choice(_)), "{:?}", s.pause());
}

/// The filter names the kind, or for Salvatore what the card does: evolves one of your Pokémon.
#[test]
fn a_search_of_the_deck_for_a_kind_of_card_may_find_none() {
    let deck = [BUDEW, BUDEW, LUCARIO, FIGHTING, FIRE];
    for (print, max) in [(POFFIN, 2), (CRISPIN, 2), (SALVATORE, 1), (ULTRA_BALL, 1)] {
        let hand = [print, BOSS, BOSS];
        let mut s = with_in_deck(RIOLU, &[], &hand, &deck);
        play(&mut s, print);
        if print == ULTRA_BALL {
            let cards = in_hand(&s, BOSS);
            pick(&mut s, &cards);
        }
        assert_eq!(takes(&s), (0, max), "{print}");
        s.answer(&[]).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0), "{print}");
        assert_checks(&s);
    }
}

/// `Count::fewest` over every place, kind and count: any card of the deck or the discard pile, the
/// number the text says, in an attack too.
#[test]
fn the_fewest_cards_by_place_kind_and_count() {
    use crate::cards::dsl::{any_number, exactly, up_to};
    use crate::game::action::Zone::{self, Deck, Discard, Hand};
    let any = |zone: Zone, count: super::Count, attack| count.fewest(zone, true, attack, 5);
    let kind = |zone: Zone, count: super::Count, attack| count.fewest(zone, false, attack, 5);
    let mut wrong = Vec::new();
    for attack in [false, true] {
        for (what, got, expected) in [
            ("any, deck, up to 3", any(Deck, up_to(3), attack), 1),
            ("any, deck, 2", any(Deck, exactly(2), attack), 2),
            ("any, deck, any number", any(Deck, any_number(), attack), 0),
            ("any, discard, up to 3", any(Discard, up_to(3), attack), 1),
            ("any, discard, 2", any(Discard, exactly(2), attack), 2),
            ("any, discard, any number", any(Discard, any_number(), attack), 0),
            (
                "any, 2 where there is 1",
                exactly(2).fewest(Deck, true, attack, 1),
                1,
            ),
            (
                "any, up to 2 where there is none",
                up_to(2).fewest(Deck, true, attack, 0),
                0,
            ),
            ("a kind, deck, up to 3", kind(Deck, up_to(3), attack), 0),
            ("a kind, deck, 2", kind(Deck, exactly(2), attack), 0),
            (
                "a kind, discard, up to 3",
                kind(Discard, up_to(3), attack),
                !attack as u32,
            ),
            ("a kind, discard, 2", kind(Discard, exactly(2), attack), 2),
            (
                "a kind, discard, any number",
                kind(Discard, any_number(), attack),
                0,
            ),
            // The ruling's exception names only the deck and the discard pile.
            ("any, hand, up to 3", any(Hand, up_to(3), attack), !attack as u32),
        ] {
            if got != expected {
                wrong.push(format!("{what}, in an attack: {attack}: {got}, not {expected}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
