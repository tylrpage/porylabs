//! Goals on a board set up with no decklist (#299, `docs/adding-plays.md`, "Set-up boards"): the cards that
//! matter are typed into the deck, and the rest are blank cards. The seam is each search's odds: against the
//! closed form, and against a decklist with real cards that can't matter in place of the blanks.

use super::by_either_route::{at, odds_of};
use super::described::question;
use super::*;
use crate::cards::testing::{DRAW_4_SUPPORTER, in_hand as hand_ids};
use crate::engine::Command;
use crate::game::action::Zone;
use crate::game::record::{BLANK, Contents};
use crate::game::{Placed, new_board, place_cards, placed_cards, set_up_from, type_deck};
use crate::solver::forward::{Found, forward};

const BOSS: &str = "ASC-183";
/// "You can use this card only if you discard 3 other cards from your hand." Finds an Item, a Tool, a
/// Supporter and a Stadium.
const SECRET_BOX: &str = "TWM-163";
/// Search your deck for a Pokémon that doesn't have a Rule Box.
const POKE_PAD: &str = "30C-126";

const DRAGAPULT_EX: &str = "TWM-130";
const KADABRA: &str = "MEG-55";
const RARE_CANDY: &str = "MEG-125";
const AIR_BALLOON: &str = "ASC-181";
const HASSEL: &str = "TWM-151";
const NIGHTTIME_MINE: &str = "ASC-197";

fn contents(cards: &[(&str, u32)]) -> Contents {
    cards.iter().map(|(p, n)| (p.to_string(), *n)).collect()
}

/// Makuhita Active, `hand`, and a deck of `size` with `outs` in it: the rest typed as blank cards, or with
/// `rest` in their place from a decklist: its first cards in the hand, its others in the deck and the prizes.
fn board(hand: &[&str], outs: &[(&str, u32)], size: u32, rest: Option<[&[&str]; 2]>) -> Record {
    let named: u32 = outs.iter().map(|(_, n)| n).sum();
    let mut others = rest.map(|[_, r]| r.iter().copied().cycle());
    let mut blank = || others.as_mut().map_or(BLANK, |all| all.next().unwrap());
    let mut mine = vec![(MAKUHITA, Zone::Active)];
    let mut held = rest.map(|[held, _]| held.iter().copied().cycle());
    let mut in_hand = || held.as_mut().map_or(BLANK, |all| all.next().unwrap());
    mine.extend(
        hand.iter()
            .map(|&p| (if p == BLANK { in_hand() } else { p }, Zone::Hand)),
    );
    mine.extend((0..6).map(|_| (blank(), Zone::Prizes)));
    let mut list = std::collections::BTreeMap::new();
    if rest.is_some() {
        let on_board = mine.iter().map(|&(p, _)| (p, 1));
        let others: Vec<_> = (named..size).map(|_| (blank(), 1)).collect();
        for (print, n) in on_board.chain(outs.iter().copied()).chain(others) {
            *list.entry(print.to_string()).or_insert(0) += n;
        }
    }
    let list = list.into_iter().collect();
    let game = Session::new_game_from_your_view(cards(), list, 1);
    let empty = new_board(game.record(), 0).unwrap();
    let mut placed = placed_cards(&empty, 0).unwrap();
    // Typed, the prizes stay as a new board has them.
    placed.retain(|p| p.player == 1 || rest.is_none());
    mine.retain(|(_, to)| *to != Zone::Prizes || rest.is_some());
    let ids = 100..;
    placed.extend(
        ids.zip(mine)
            .map(|(id, (card, to))| Placed::new(id, 0, Some(card.into()), to)),
    );
    let board = place_cards(&empty, 0, placed).unwrap();
    if rest.is_some() {
        return board;
    }
    type_deck(&board, 0, contents(outs), Some(size)).unwrap()
}

/// The chance that a draw of `draw` from `size` cards has one of `outs`.
fn closed_form(size: u32, outs: u32, draw: u32) -> f64 {
    let none: f64 = (0..draw)
        .map(|i| f64::from(size - outs - i) / f64::from(size - i))
        .product();
    1.0 - none
}

#[test]
fn a_draw_of_4_from_20_cards_with_3_outs_has_the_closed_forms_odds() {
    let expected = closed_form(20, 3, 4);
    assert!((expected - 0.509).abs() < 0.0005);
    let board = board(&[DRAW_4_SUPPORTER], &[(RIOLU, 3)], 20, None);
    assert_eq!(at(&board, 0).state().players[0].deck.size(), 20);
    let odds = odds_of(&board, 0, &in_hand(RIOLU, 1));
    assert!(
        odds.iter().all(|&o| close(o, expected)),
        "{odds:?}, not {expected}"
    );
}

/// Boards where the blanks are drawn, shuffled back and discarded for a cost.
#[test]
fn real_cards_that_cannot_matter_in_place_of_the_blanks_change_no_odds() {
    type Case<'a> = (
        &'a str,
        &'a [&'a str],
        &'a [(&'a str, u32)],
        u32,
        Goal,
        Option<f64>,
    );
    let both = Goal::And {
        parts: vec![in_hand(RIOLU, 1), in_hand(BOSS, 1)],
    };
    let cases: [Case; 6] = [
        // The 2 blanks of the hand go into the 20 cards first.
        (
            "shuffled back",
            &[DRAW_4_SUPPORTER, BLANK, BLANK],
            &[(RIOLU, 3)],
            20,
            in_hand(RIOLU, 1),
            Some(closed_form(22, 3, 4)),
        ),
        (
            "two copies wanted",
            &[DRAW_4_SUPPORTER, BLANK],
            &[(RIOLU, 3)],
            12,
            in_hand(RIOLU, 2),
            None,
        ),
        (
            "a search or the draw",
            &[DRAW_4_SUPPORTER, BLANK],
            &[(RIOLU, 1), (POKE_PAD, 2), (BOSS, 1)],
            12,
            both,
            None,
        ),
        // 3 blanks pay for it, and it finds the Supporter.
        (
            "a cost of any 3 cards",
            &[SECRET_BOX, BLANK, BLANK, BLANK],
            &[(BOSS, 1)],
            12,
            in_hand(BOSS, 1),
            Some(1.0),
        ),
        (
            "a cost with a card too few",
            &[SECRET_BOX, BLANK, BLANK],
            &[(BOSS, 1)],
            12,
            in_hand(BOSS, 1),
            Some(0.0),
        ),
        (
            "nothing named in the deck",
            &[DRAW_4_SUPPORTER, POKE_PAD],
            &[],
            12,
            in_hand(BOSS, 1),
            Some(0.0),
        ),
    ];
    let mut wrong = Vec::new();
    for (what, hand, outs, size, goal, expected) in cases {
        let typed = odds_of(&board(hand, outs, size, None), 0, &goal);
        // Real cards of every kind, none of which can matter: no Drakloak to evolve, nothing for Rare Candy to
        // evolve, no Knock Out for Hassel. In the hand only cards that can't be played there: an Energy, a Tool or a
        // Stadium could be, which thins what a shuffle puts back, and the exhaustive search counts that. Kadabra
        // is one Poké Pad could take, which thins too.
        let all = [
            DRAGAPULT_EX,
            RARE_CANDY,
            HASSEL,
            FIGHTING,
            AIR_BALLOON,
            NIGHTTIME_MINE,
        ];
        let pads = hand.contains(&POKE_PAD) || outs.iter().any(|(p, _)| *p == POKE_PAD);
        let with_kadabra = [&[KADABRA][..], &all].concat();
        let others = if pads { &all[..] } else { &with_kadabra };
        for rest in [
            [&[DRAGAPULT_EX, RARE_CANDY, HASSEL][..], others],
            [&[HASSEL, DRAGAPULT_EX], &[DRAGAPULT_EX]],
            [&[RARE_CANDY], &[FIGHTING]],
        ] {
            let real = odds_of(&board(hand, outs, size, Some(rest)), 0, &goal);
            if (0..3).any(|i| !close(typed[i], real[i])) {
                wrong.push(format!("{what}: {typed:?} with blanks, {real:?} with {rest:?}"));
            }
        }
        let expected = expected.unwrap_or(typed[2]);
        if typed.iter().any(|&o| !close(o, expected)) {
            wrong.push(format!("{what}: {typed:?}, not {expected}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_blank_card_is_not_named_as_not_supported() {
    let board = board(&[DRAW_4_SUPPORTER, BLANK], &[(RIOLU, 3)], 20, None);
    let goal = in_hand(RIOLU, 1);
    let Found::Odds(odds) = forward(&question(&board, &goal), &|_| false, &mut |_| {}).unwrap() else {
        panic!("already true");
    };
    let named: Vec<_> = odds.not_supported.iter().map(|n| &n.card).collect();
    assert!(!named.iter().any(|card| *card == BLANK), "{named:?}");
    let blank = cards().of_print(BLANK).unwrap();
    assert!(matches!(
        crate::cards::status(blank),
        crate::cards::Status::Supported(_)
    ));
}

/// None of the cards typed into the deck can be a Prize card, on a board copied from it too.
#[test]
fn a_board_set_up_from_one_with_no_decklist_has_its_odds() {
    let first = board(&[DRAW_4_SUPPORTER], &[(RIOLU, 3)], 20, None);
    let second = set_up_from(&first, 0, 0).unwrap();
    let node = second.nodes.len() - 1;
    let odds = odds_of(&second, node, &in_hand(RIOLU, 1));
    assert!(odds.iter().all(|&o| close(o, closed_form(20, 3, 4))), "{odds:?}");
}

/// Boards of one record, each with its own typed deck, have the odds each has in a record of its own:
/// a draw of 4 from as many cards, with as many outs.
#[test]
fn each_board_of_a_record_has_the_odds_of_its_own_deck() {
    let first = board(&[DRAW_4_SUPPORTER], &[(RIOLU, 3)], 20, None);
    let typed = |record: &Record, at, n, size| type_deck(record, at, contents(&[(RIOLU, n)]), size).unwrap();
    let two = set_up_from(&first, 0, 0).unwrap();
    let two = typed(&two, 1, 2, Some(10));
    // Set up from the board whose deck was changed, then from the first.
    let three = set_up_from(&two, 1, 0).unwrap();
    let four = set_up_from(&three, 0, 0).unwrap();
    let all = typed(&four, 0, 1, Some(8));
    let expected = [(8, 1), (10, 2), (10, 2), (20, 3)];
    let mut wrong = Vec::new();
    for (node, (size, outs)) in expected.into_iter().enumerate() {
        let expected = closed_form(size, outs, 4);
        let odds = odds_of(&all, node, &in_hand(RIOLU, 1));
        if odds.iter().any(|&o| !close(o, expected)) {
            wrong.push(format!("board {node}: {odds:?}, not {expected}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Nobody set its size: 60 less the 6 Prize cards, Makuhita and the Supporter.
#[test]
fn a_deck_that_fills_up_has_the_odds_of_the_cards_that_makes() {
    let sized = board(&[DRAW_4_SUPPORTER], &[(RIOLU, 3)], 52, None);
    let game = Session::new_game_from_your_view(cards(), Contents::new(), 1);
    let empty = new_board(game.record(), 0).unwrap();
    let filled = place_cards(&empty, 0, placed_cards(&sized, 0).unwrap()).unwrap();
    let filled = type_deck(&filled, 0, contents(&[(RIOLU, 3)]), None).unwrap();
    let odds = odds_of(&filled, 0, &in_hand(RIOLU, 1));
    assert!(odds.iter().all(|&o| close(o, closed_form(52, 3, 4))), "{odds:?}");
}

/// The first look at the deck says nothing new: which cards are in it was typed.
#[test]
fn a_search_finds_the_typed_cards_and_never_a_blank_one() {
    let board = board(&[POKE_PAD], &[(RIOLU, 1), (BOSS, 1)], 5, None);
    let mut s = at(&board, 0);
    let card = hand_ids(&s, POKE_PAD)[0];
    s.submit(Command::PlayCard { card }).unwrap();
    let crate::engine::Pause::Choice(choice) = s.pause().clone() else {
        panic!("{:?}", s.pause());
    };
    assert_eq!(choice.options, [crate::engine::Pick::Print(RIOLU.into())]);
}

/// Only cards with nothing printed are read with no card file: Basic Energy, and the blank card.
#[test]
fn the_cards_with_no_text_are_the_basic_energies() {
    let no_text =
        |c: &&crate::card_data::Card| c.kind != crate::card_data::Kind::Pokemon && c.rules.is_empty();
    let all = crate::cards::testing::real_cards();
    let wrong: Vec<_> = all
        .iter()
        .filter(no_text)
        .filter(|c| !c.basic)
        .map(|c| &c.id)
        .collect();
    assert!(wrong.is_empty(), "{wrong:?}");
}
