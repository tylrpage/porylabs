//! The blank card (`Card::blank`) through the engine: a card with no name, type or text. It is drawn,
//! discarded and shuffled back as any card, and no play uses one. What each filter
//! says of it is asked in `solver/tests/words.rs`, from the list of filter words.

use crate::cards::testing::{assert_checks, cards, in_hand};
use crate::engine::{Command, Outcome, Pause, Pick, Session};
use crate::game::record::{BLANK, Contents, Record};
use crate::game::{
    Placed, Zone, fold, move_placed, new_board, place_cards, placed_cards, set_up_from, type_deck,
};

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
    type_deck(record, 0, cards, Some(size)).map_err(|e| e.message)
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
    assert_eq!(deck(&record), (Vec::new(), 54));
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

/// The player's side comes to 60 cards until they set the deck's size: 6 Prize cards leave 54.
#[test]
fn a_deck_nobody_set_the_size_of_fills_up_to_60_with_the_cards_on_the_board() {
    let named = |n| vec![(RIOLU.to_string(), n)];
    let fill = |record: &Record, n: u32| type_deck(record, 0, named(n), None).unwrap();
    let place = |record: &Record, cards: &[(u32, &str)]| {
        let mut placed = placed_cards(record, 0).unwrap();
        placed.extend(
            cards
                .iter()
                .map(|&(id, p)| Placed::new(id, 0, Some(p.into()), Zone::Hand)),
        );
        place_cards(record, 0, placed)
    };
    let record = fill(&empty(), 3);
    assert_eq!(deck(&record), (named(3), 54), "typing takes a blank card's place");
    // A card of the deck, one that isn't, and a blank one: each takes a blank card out.
    let three = place(&record, &[(100, RIOLU), (101, FIGHTING), (102, BLANK)]).unwrap();
    assert_eq!(deck(&three), (named(3), 51));
    let mut placed = placed_cards(&three, 0).unwrap();
    placed.retain(|p| p.id != 101);
    let off = place_cards(&three, 0, placed).unwrap();
    assert_eq!(deck(&off), (named(3), 52), "one taken off is a blank card again");
    let mut placed = placed_cards(&three, 0).unwrap();
    let theirs = Placed::new(200, 1, Some(FIGHTING.into()), Zone::Discard);
    placed.push(theirs);
    let after = place_cards(&three, 0, placed).unwrap();
    assert_eq!(deck(&after), (named(3), 51), "the opponent's cards are theirs");
    // A card typed is moved: it is on the board, and no blank card goes with it.
    let riolu = crate::game::Taken::Deck {
        player: 0,
        print: Some(RIOLU.into()),
    };
    let moved = move_placed(&three, 0, &riolu, Zone::Hand).unwrap();
    assert_eq!(deck(&moved), (named(2), 50));
    // No blank card is left to go: refused, and no card typed goes for it.
    let full = fill(&three, 51);
    assert_eq!(deck(&full), (named(51), 51));
    let why = place(&full, &[(103, FIGHTING)]).unwrap_err().message;
    assert!(why.contains("come to 60 cards, and that makes 61"), "{why}");
    assert!(type_deck(&three, 0, named(52), None).is_err());
    // Set, it stays: whatever is placed or typed.
    let set = typed(&three, &[(RIOLU, 3)], 20).unwrap();
    let more = place(&set, &[(103, FIGHTING)]).unwrap();
    assert_eq!(deck(&more), (named(3), 20));
    assert_eq!(deck(&fill(&more, 4)), (named(4), 20));
    for record in [three, off, after, moved, full, more] {
        assert_eq!(crate::game::check(&record), []);
        assert_eq!(Record::from_json(&record.to_json()).unwrap(), record);
    }
}

/// A second board starts with the deck its line of the record started with, and is its own from there.
#[test]
fn typing_one_boards_deck_changes_no_other_board() {
    let first = typed(&holding(&[FIGHTING]), &[(RIOLU, 3)], 20).unwrap();
    let two = set_up_from(&first, 0, 0).unwrap();
    let on = |record: &Record, board: usize| fold(record, Some(board)).unwrap();
    assert_eq!(deck(&two), (vec![(RIOLU.to_string(), 3)], 20));
    // The size was set: a card taken off leaves it as it is.
    let mut placed = placed_cards(&two, 1).unwrap();
    placed.retain(|p| p.to != Zone::Hand);
    let off = place_cards(&two, 1, placed).unwrap();
    assert_eq!(deck(&off), (vec![(RIOLU.to_string(), 3)], 20));
    let second = type_deck(&two, 1, vec![(FIGHTING.into(), 5)], Some(9)).unwrap();
    assert_eq!(deck(&second), (vec![(FIGHTING.to_string(), 5)], 9));
    assert_eq!(on(&second, 0), on(&first, 0));
    let both = type_deck(&second, 0, vec![(RIOLU.into(), 1)], Some(7)).unwrap();
    assert_eq!(on(&both, 0).players[0].deck.count, 7);
    assert_eq!(on(&both, 1), on(&second, 1));
    // A third, from a position of the second, starts as the second did.
    let third = set_up_from(&both, 1, 0).unwrap();
    assert_eq!(on(&third, 2).start_deck(0), on(&both, 1).start_deck(0));
    for record in [off, second, both, third] {
        assert_eq!(record.start, first.start);
        assert_eq!(crate::game::check(&record), []);
    }
}

/// One set up from a position of a board that fills goes on filling, whatever was drawn there.
#[test]
fn a_board_set_up_from_one_that_fills_comes_to_60_too() {
    let named = vec![(RIOLU.to_string(), 2)];
    let first = type_deck(&holding(&[FIGHTING]), 0, named.clone(), None).unwrap();
    let two = set_up_from(&first, 0, 0).unwrap();
    assert_eq!(deck(&two), (named.clone(), 52));
    let mut placed = placed_cards(&two, 1).unwrap();
    placed.retain(|p| p.to != Zone::Hand);
    assert_eq!(deck(&place_cards(&two, 1, placed).unwrap()), (named, 53));
}

/// A record of two boards saved before each had its own deck: the record's `start` holds the typed one for
/// both, 20 cards with 3 Riolu, beside Riolu Active, Basic Fighting Energy in the hand and 6 blank Prize cards.
fn saved_before() -> Record {
    let board = |from: u32| {
        let prizes: Vec<String> = (from + 2..from + 8)
            .map(|id| format!(r#"{{"id":{id},"card":"blank"}}"#))
            .collect();
        format!(
            r#"{{"parent":null,"action":{{"type":"setUp","player":0,"changes":[
            {{"type":"fromDeck","player":0,"cards":[{{"id":{from},"card":"{RIOLU}"}}],"to":{{"zone":"active"}}}},
            {{"type":"fromDeck","player":0,"cards":[{{"id":{},"card":"{FIGHTING}"}}],"to":{{"zone":"hand"}}}},
            {{"type":"fromDeck","player":0,"cards":[{}],"to":{{"zone":"prizes"}}}},
            {{"type":"fromDeck","player":1,"cards":[{{"id":{},"card":"placeholder"}}],"to":{{"zone":"active"}}}}
            ]}}}}"#,
            from + 1,
            prizes.join(","),
            from + 8,
        )
    };
    Record::from_json(&format!(
        r#"{{"format":"porylabs-game","version":1,"viewpoint":0,"source":"manual","players":[{{}},{{}}],
        "start":{{"players":[{{"deck":{{"count":28,"typed":true,
          "contents":[["{RIOLU}",4],["{FIGHTING}",1],["blank",23]]}}}},{{"deck":{{"count":60}}}}]}},
        "nodes":[{},{}]}}"#,
        board(1),
        board(11),
    ))
    .unwrap()
}

#[test]
fn a_record_saved_before_boards_had_their_own_decks_keeps_them_and_can_change() {
    let record = saved_before();
    assert_eq!(crate::game::check(&record), []);
    let named = |n| vec![(RIOLU.to_string(), n)];
    let on = |record: &Record, board: usize| fold(record, Some(board)).unwrap();
    for board in [0, 1] {
        assert_eq!(on(&record, board).players[0].deck.count, 20);
        // It keeps the size it has.
        let mut placed = placed_cards(&record, board).unwrap();
        placed.push(Placed::new(100, 0, Some(FIGHTING.into()), Zone::Discard));
        let more = place_cards(&record, board, placed).unwrap();
        assert_eq!(on(&more, board).players[0].deck.count, 20);
        assert_eq!(on(&more, 1 - board), on(&record, 1 - board));
        let changed = type_deck(&record, board, named(1), Some(9)).unwrap();
        assert_eq!(on(&changed, board).players[0].deck.count, 9);
        assert_eq!(on(&changed, 1 - board), on(&record, 1 - board));
    }
}
