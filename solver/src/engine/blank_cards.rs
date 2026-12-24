//! The blank card (`Card::blank`) through the engine: a card with no name, type or text. It is drawn,
//! discarded and shuffled back as any card, and every filter decides on it as on any card.

use crate::cards::dsl::*;
use crate::cards::testing::{assert_checks, cards, in_hand};
use crate::engine::{Command, Outcome, Pause, Pick, Session};
use crate::game::record::{BLANK, Contents, Record};
use crate::game::{Placed, Zone, new_board, place_cards, placed_cards, set_up_from, type_deck};

const RIOLU: &str = "MEG-76";
const FIGHTING: &str = "MEE-14";
/// "You can use this card only if you discard 2 other cards from your hand. Search your deck for a Pokémon"
const ULTRA_BALL: &str = "30C-128";
/// "Each player shuffles their hand into their deck and draws 4 cards."
const JUDGE: &str = "POR-76";

fn empty() -> Record {
    let game = Session::new_game_from_your_view(cards(), Contents::new(), 1);
    new_board(game.record(), 0).unwrap()
}

/// Riolu Active and these cards in the hand.
fn holding(hand: &[&str]) -> Record {
    let record = empty();
    let mut placed = placed_cards(&record, 0).unwrap();
    placed.push(Placed::new(100, 0, Some(RIOLU.into()), Zone::Active));
    placed.extend(
        (101..)
            .zip(hand)
            .map(|(id, &p)| Placed::new(id, 0, Some(p.into()), Zone::Hand)),
    );
    place_cards(&record, 0, placed).unwrap()
}

fn typed(record: &Record, cards: &[(&str, u32)], size: u32) -> Result<Record, String> {
    let cards = cards.iter().map(|(p, n)| (p.to_string(), *n)).collect();
    type_deck(record, 0, cards, size).map_err(|e| e.message)
}

fn at_board(record: &Record) -> Session<'static> {
    Session::at(cards(), record.clone(), Some(record.nodes.len() - 1), Some(1), 1).unwrap()
}

/// The player's deck there: its named cards and how many it has.
fn deck(record: &Record) -> (Contents, u32) {
    let s = at_board(record);
    let deck = &s.state().players[0].deck;
    let mut named = deck.contents.clone().unwrap();
    named.retain(|(p, _)| p != BLANK);
    (named, deck.count)
}

#[test]
fn every_filter_decides_on_a_blank_card_as_on_a_card_with_nothing_printed() {
    let blank = cards().of_print(BLANK).unwrap();
    let asks: Vec<(&str, Filter, bool)> = vec![
        ("any card", any_card(), true),
        ("a Pokémon", pokemon(), false),
        ("a Basic Pokémon", basic_pokemon(), false),
        ("an Evolution", evolution_pokemon(), false),
        ("an Energy", energy(), false),
        ("a Basic Energy", basic_energy(), false),
        ("an Item", item(), false),
        ("a Tool", pokemon_tool(), false),
        ("a Supporter", supporter(), false),
        ("a Stadium", stadium_card(), false),
    ];
    let wrong: Vec<_> = asks
        .iter()
        .filter(|(_, f, passes)| f.passes(blank) != *passes)
        .map(|(what, ..)| what)
        .collect();
    assert!(wrong.is_empty(), "{wrong:?}");
}

#[test]
fn blank_cards_pay_a_cost_of_any_cards_and_no_play_uses_one() {
    let record = typed(&holding(&[ULTRA_BALL, BLANK, BLANK]), &[(RIOLU, 2)], 10).unwrap();
    let mut s = at_board(&record);
    let blanks = in_hand(&s, BLANK);
    let offered = s.legal_commands().into_iter();
    for (command, _) in offered.filter(|(_, verdict)| verdict.is_ok()) {
        let played = match command {
            Command::PlayCard { card } | Command::PlayBasic { card } => Some(card),
            Command::AttachEnergy { card, .. } | Command::Evolve { card, .. } => Some(card),
            _ => None,
        };
        assert!(played.is_none_or(|id| !blanks.contains(&id)), "{command:?}");
    }
    let card = in_hand(&s, ULTRA_BALL)[0];
    s.submit(Command::PlayCard { card }).unwrap();
    if let Pause::Choice(cost) = s.pause().clone()
        && cost.options.contains(&Pick::Card(blanks[0]))
    {
        s.answer(&blanks.iter().map(|&id| Pick::Card(id)).collect::<Vec<_>>())
            .unwrap();
    }
    assert!(blanks.iter().all(|id| s.state().players[0].discard.contains(id)));
    let Pause::Choice(search) = s.pause().clone() else {
        panic!("{:?}", s.pause());
    };
    // Each copy, and no blank card.
    assert_eq!(search.options, vec![Pick::Print(RIOLU.into()); 2]);
    assert_checks(&s);
}

#[test]
fn blank_cards_are_shuffled_back_and_drawn() {
    let record = typed(&holding(&[JUDGE, BLANK, BLANK]), &[(RIOLU, 1)], 3).unwrap();
    let mut s = at_board(&record);
    let card = in_hand(&s, JUDGE)[0];
    s.submit(Command::PlayCard { card }).unwrap();
    let Pause::Chance(chance) = s.pause().clone() else {
        panic!("{:?}", s.pause());
    };
    // The 2 of the hand with the 2 of the deck, and Riolu.
    let mut pool = chance.pool.clone();
    pool.sort();
    assert_eq!(pool, [(RIOLU.to_string(), 1), (BLANK.to_string(), 4)]);
    s.call(Outcome::Cards(vec![BLANK.into(); 4])).unwrap();
    assert_eq!(in_hand(&s, BLANK).len(), 4);
    assert_checks(&s);
}

#[test]
fn a_new_board_with_no_decklist_has_a_deck_of_blank_cards_and_blank_prizes() {
    let record = empty();
    assert_eq!(deck(&record), (Vec::new(), 47));
    let s = at_board(&record);
    let prizes = &s.state().players[0].prizes;
    assert_eq!(prizes.len(), 6);
    assert!(prizes.iter().all(|&id| s.state().print_of(id) == Some(BLANK)));
    assert_eq!(record.players[0].decklist, None);
}

#[test]
fn the_deck_is_as_typed_whatever_is_placed_before_or_after() {
    let named = |n| vec![(RIOLU.to_string(), n)];
    let record = typed(&holding(&[ULTRA_BALL]), &[(RIOLU, 3)], 20).unwrap();
    assert_eq!(deck(&record), (named(3), 20));
    // One more in the hand, of a card in the deck and of one that isn't, and a Prize card said.
    let mut placed = placed_cards(&record, 0).unwrap();
    placed.push(Placed::new(200, 0, Some(RIOLU.into()), Zone::Hand));
    placed.push(Placed::new(201, 0, Some(FIGHTING.into()), Zone::Discard));
    let prize = placed
        .iter_mut()
        .find(|p| p.player == 0 && p.to == Zone::Prizes)
        .unwrap();
    prize.card = Some(FIGHTING.into());
    let id = prize.id;
    let more = place_cards(&record, 0, placed.clone()).unwrap();
    assert_eq!(deck(&more), (named(3), 20));
    assert_eq!(Record::from_json(&more.to_json()).unwrap(), more);
    // Not said again, it is a blank one: none of the deck's.
    placed.iter_mut().find(|p| p.id == id).unwrap().card = None;
    let again = place_cards(&more, 0, placed).unwrap();
    assert_eq!(at_board(&again).state().print_of(id), Some(BLANK));
    assert_eq!(deck(&again), (named(3), 20));
    // Typed again: the placed cards stay.
    let shorter = typed(&more, &[(RIOLU, 1)], 1).unwrap();
    assert_eq!(deck(&shorter), (named(1), 1));
    assert_eq!(
        placed_cards(&shorter, 0).unwrap(),
        placed_cards(&more, 0).unwrap()
    );
    assert_eq!(crate::game::check(&shorter), []);
}

#[test]
fn what_a_typed_deck_cannot_be_is_refused_with_why() {
    let record = holding(&[]);
    assert_eq!(
        typed(&record, &[(RIOLU, 3)], 2).unwrap_err(),
        "a deck of 2 can't hold 3 cards"
    );
    assert_eq!(
        typed(&record, &[], 61).unwrap_err(),
        "a deck has at most 60 cards"
    );
    let two = set_up_from(&record, 0, 0).unwrap();
    let why = "the deck can't change here: another board of this record has the same one";
    let on_second = type_deck(&two, 1, Vec::new(), 5).unwrap_err();
    assert_eq!(on_second.message, why);
    let game = Session::new_game_from_your_view(cards(), vec![(RIOLU.into(), 60)], 1);
    let listed = new_board(game.record(), 0).unwrap();
    assert_eq!(
        typed(&listed, &[], 5).unwrap_err(),
        "this board's deck is from a decklist"
    );
    let mut placed = placed_cards(&record, 0).unwrap();
    placed.push(Placed::new(200, 0, Some(BLANK.into()), Zone::Bench));
    assert_eq!(
        place_cards(&record, 0, placed).unwrap_err().message,
        "a blank card can't be in play"
    );
}

/// A second board of the record keeps the first one's cards: what is taken off it is in its deck.
#[test]
fn a_second_board_has_the_first_ones_cards() {
    let first = typed(&holding(&[FIGHTING]), &[(RIOLU, 3)], 20).unwrap();
    let two = set_up_from(&first, 0, 0).unwrap();
    assert_eq!(deck(&two), (vec![(RIOLU.to_string(), 3)], 20));
    let mut placed = placed_cards(&two, 1).unwrap();
    let hand = placed.iter().position(|p| p.to == Zone::Hand).unwrap();
    placed.remove(hand);
    let moved = place_cards(&two, 1, placed).unwrap();
    assert_eq!(
        deck(&moved),
        (vec![(RIOLU.to_string(), 3), (FIGHTING.to_string(), 1)], 21)
    );
    assert_eq!(moved.start, first.start);
}
