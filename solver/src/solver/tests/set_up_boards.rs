//! A goal on a board set up for a question (#296, `docs/adding-plays.md`): the same odds as on a played
//! game with that table and those facts. The seam is each search's odds at the two nodes. The odds
//! expected are worked out from the card text: the goals need one more card, the only copy not seen, and
//! "Shuffle your hand into your deck. Then, draw 4 cards" is the only way to it.

use super::by_either_route::{at, odds_of};
use super::described::in_play;
use super::every_word::{Board, InPlayNow};
use super::*;
use crate::cards::testing::{BLANK_SUPPORTER, DRAW_4_SUPPORTER, FILLER_STAGE_2 as F};
use crate::engine::Command;
use crate::game::{
    BoardFacts, ChangeKind, Going, Happened, Placed, Zone, add_by_hand, fold, new_board, place_cards,
    placed_cards, set_up_from, state_facts,
};
use crate::solver::forward::{Found, forward};

const BOSS: &str = "ASC-183";
/// "Any of your Pokémon were Knocked Out during your opponent's last turn"; look at the top 8, take up to 3.
const HASSEL: &str = "TWM-151";

/// Riolu Active and Makuhita Benched, a Supporter that draws 4 in the hand with `hand`, 10 cards in the
/// deck, one of them Boss's Orders, and 6 Prize cards.
fn board(hand: &[&'static str], prizes_unknown: bool) -> Board {
    let of = |print: &'static str| InPlayNow {
        stack: vec![print],
        attached: Vec::new(),
    };
    let mut deck = vec![BOSS];
    deck.resize(10, F);
    Board {
        pokemon: vec![of(RIOLU), of(MAKUHITA)],
        hand: [hand, &[DRAW_4_SUPPORTER]].concat(),
        deck,
        prizes_unknown,
        ..Board::default()
    }
}

/// The table of `played` as a set-up board: every card of the player's outside their deck, their Prize
/// cards too when `prizes`, and the opponent's Pokémon.
fn set_up(played: &Session, prizes: bool) -> Record {
    let state = played.state();
    let list = played.state().start_deck(0).contents.clone().unwrap();
    let game = Session::new_game_from_your_view(cards(), list, 1);
    let empty = new_board(game.record(), 0).unwrap();
    let mut placed = placed_cards(&empty, 0).unwrap();
    if prizes {
        placed.retain(|p| p.player != 0);
    }
    let mut add = |ids: &[u32], player: usize, to: Zone| {
        for &id in ids {
            let card = state.print_of(id).unwrap().into();
            placed.push(Placed::new(id + 1000, player as u8, Some(card), to));
        }
    };
    let me = &state.players[0];
    for (pile, to) in [
        (&me.hand, Zone::Hand),
        (&me.discard, Zone::Discard),
        (&me.lost_zone, Zone::LostZone),
    ] {
        add(pile, 0, to);
    }
    if prizes {
        add(&me.prizes, 0, Zone::Prizes);
    }
    for (player, side) in state.players.iter().enumerate() {
        let spots = side.active.iter().map(|pk| (pk, Zone::Active));
        for (pk, spot) in spots.chain(side.bench.iter().map(|pk| (pk, Zone::Bench))) {
            let on = pk.stack[0] + 1000;
            add(&pk.stack[..1], player, spot);
            add(&pk.stack[1..], player, Zone::Stack { on });
            add(&pk.attached, player, Zone::Attached { on });
        }
    }
    place_cards(&empty, 0, placed).unwrap()
}

#[test]
fn a_goal_has_the_odds_of_a_played_game_with_that_table() {
    let mut wrong = Vec::new();
    for prizes_unknown in [false, true] {
        // The turn's draw is shuffled into the 10 cards of the deck, and 4 are drawn. With the prizes not
        // placed, Boss's Orders is one of 16 cards, 6 of them prized.
        let in_deck = if prizes_unknown { 10.0 / 16.0 } else { 1.0 };
        let expected = in_deck * 4.0 / 11.0;
        let played = board(&[], prizes_unknown).build();
        let board = set_up(&played, !prizes_unknown);
        assert_eq!(
            at(&board, 0).state().players[0].deck.size(),
            played.state().players[0].deck.size()
        );
        let end = played.record().nodes.len() - 1;
        for goal in [
            in_hand(BOSS, 1),
            Goal::And {
                parts: vec![in_play(MAKUHITA, crate::solver::Place::Bench), in_hand(BOSS, 1)],
            },
        ] {
            let what = format!("prizes unknown: {prizes_unknown}, {goal:?}");
            let plays = odds_of(played.record(), end, &goal);
            let set_up = odds_of(&board, 0, &goal);
            for (how, odds) in [("played", plays), ("set up", set_up)] {
                if odds.iter().any(|&o| !close(o, expected)) {
                    wrong.push(format!("{what}, {how}: {odds:?}, not {expected}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The turn starts afresh: an Evolution and the turn's Energy are still to come.
#[test]
fn a_goal_that_takes_the_turns_plays_can_be_reached_on_a_board() {
    let played = board(&[MEGA_LUCARIO_EX, FIGHTING], false).build();
    let goal = Goal::CanAttack {
        pokemon: "Mega Lucario ex".into(),
        attack: "Aura Jab".into(),
    };
    assert_eq!(odds_of(&set_up(&played, true), 0, &goal), [1.0; 3]);
}

const ARCHER: &str = "ASC-201";
/// Team Rocket's Mimikyu.
const MIMIKYU: &str = "ASC-97";

/// `board`, saying these happened: a card is one of its discard pile, by its print.
fn saying(board: &Record, supporter: Option<Option<&str>>, knocked_out: Option<Option<&str>>) -> Record {
    let placed = placed_cards(board, 0).unwrap();
    let happened = |said: Option<Option<&str>>| {
        said.map(|print| Happened {
            card: print.map(|print| {
                let is = |p: &&Placed| p.to == Zone::Discard && p.card.as_deref() == Some(print);
                placed.iter().find(is).unwrap().id
            }),
        })
    };
    let facts = BoardFacts {
        supporter_played: happened(supporter),
        knocked_out: happened(knocked_out),
        ..BoardFacts::default()
    };
    state_facts(board, 0, facts).unwrap()
}

/// What the forward search names as not supported of this card, on the board.
fn left_out(board: &Record, goal: &Goal, print: &str) -> Vec<&'static str> {
    let asked = super::described::question(board, goal);
    let Found::Odds(odds) = forward(&asked, &|_| false, &mut |_| {}).unwrap() else {
        panic!("already true");
    };
    let named = odds.not_supported.into_iter().filter(|n| n.card == print);
    named
        .filter(|n| n.wholly && n.this_turn)
        .map(|n| n.what)
        .collect()
}

/// Said on the board, a Knock Out gives a goal the odds it has in a game where it happened; unsaid, those of a
/// game where none did.
#[test]
fn a_knock_out_the_board_states_counts_as_in_a_game() {
    let played = Board {
        knocked_out: true,
        ..board(&[HASSEL], false)
    }
    .build();
    let goal = in_hand(BOSS, 1);
    // Hassel finds the card among the top 8 of 10; without it the other Supporter draws 4 of 12 cards: the
    // deck, the turn's draw and Hassel. The line rules propose no line with Hassel.
    let in_game = odds_of(played.record(), played.record().nodes.len() - 1, &goal);
    let empty = set_up(&played, true);
    let on_board = odds_of(&saying(&empty, None, Some(None)), 0, &goal);
    for odds in [in_game, on_board] {
        assert!(close(odds[0], 0.8) && close(odds[2], 0.8), "{odds:?}");
    }
    let without = odds_of(&empty, 0, &goal);
    assert!(without.iter().all(|&o| close(o, 4.0 / 12.0)), "{without:?}");
    assert_eq!(left_out(&empty, &goal, HASSEL), [""; 0]);
}

/// "Any of your Team Rocket's Pokémon": counted only when the picked card is one, and named when the board
/// says one was Knocked Out and not which.
#[test]
fn a_card_that_asks_which_pokemon_counts_only_when_the_picked_one_fits() {
    let played = Board {
        discard: vec![MIMIKYU, RIOLU],
        ..board(&[ARCHER], false)
    }
    .build();
    let empty = set_up(&played, true);
    let goal = in_hand(BOSS, 1);
    // Each shuffles the other Supporter and the turn's draw into the 10 cards, and draws 4 of the 12, or 5.
    let mut wrong = Vec::new();
    for (said, expected, named) in [
        (None, 4.0 / 12.0, 0),
        (Some(None), 4.0 / 12.0, 1),
        (Some(Some(RIOLU)), 4.0 / 12.0, 0),
        (Some(Some(MIMIKYU)), 5.0 / 12.0, 0),
    ] {
        let board = saying(&empty, None, said);
        let odds = odds_of(&board, 0, &goal);
        if odds.iter().any(|&o| !close(o, expected)) {
            wrong.push(format!("{said:?}: {odds:?}, not {expected}"));
        }
        let what = left_out(&board, &goal, ARCHER);
        if what.len() != named {
            wrong.push(format!("{said:?}: names {what:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The turn's Supporter is played, whichever it was: no odds count on another.
#[test]
fn with_a_supporter_already_played_the_odds_count_on_none() {
    let played = Board {
        discard: vec![BLANK_SUPPORTER],
        ..board(&[], false)
    }
    .build();
    let empty = set_up(&played, true);
    let goal = in_hand(BOSS, 1);
    let odds = odds_of(&empty, 0, &goal);
    assert!(odds.iter().all(|&o| close(o, 4.0 / 11.0)), "{odds:?}");
    for said in [None, Some(BLANK_SUPPORTER)] {
        assert_eq!(
            odds_of(&saying(&empty, Some(said), None), 0, &goal),
            [0.0; 3],
            "{said:?}"
        );
    }
}

/// "If you played Janine's Secret Art from your hand this turn, you may draw cards until you have 8 cards": two
/// Supporters played leave the same table, and only one lets Crobat draw. The search with every speed-up
/// tells them apart; the forward search doesn't read the text and names it.
#[test]
fn two_supporters_played_are_not_the_same_when_a_text_asks_which() {
    const JANINE: &str = "PRE-112";
    let crobat = |hand: &[&'static str]| {
        let mut out = Board {
            hand: hand.to_vec(),
            discard: vec![JANINE, BLANK_SUPPORTER],
            ..board(&[], false)
        };
        out.pokemon[0].stack = vec!["SFA-27", "SFA-28", CROBAT];
        out.build()
    };
    let goal = in_hand(BOSS, 1);
    // The turn's draw and the other Supporter stay in hand: Crobat draws 6 of the 10 cards.
    for hand in [[JANINE, BLANK_SUPPORTER], [BLANK_SUPPORTER, JANINE]] {
        let played = crobat(&hand);
        let end = Some(played.record().nodes.len() - 1);
        let odds = odds_at(played.record(), end, &goal);
        assert!(close(odds, 0.6), "{hand:?}: {odds}");
        assert_eq!(left_out(played.record(), &goal, CROBAT).len(), 1);
    }
    // Already played on a board: the turn's draw alone in hand, 7 of the 10 cards drawn.
    let empty = set_up(&crobat(&[]), true);
    for (said, expected) in [(None, 0.0), (Some(BLANK_SUPPORTER), 0.0), (Some(JANINE), 0.7)] {
        let odds = odds_at(&saying(&empty, Some(said), None), Some(0), &goal);
        assert!(close(odds, expected), "{said:?}: {odds}, not {expected}");
    }
}

/// "This Pokémon can't use Accelerating Stab" could change no goal but one about attacking, so a card that
/// can't be reached is a sure 0%.
#[test]
fn an_attack_that_may_be_stopped_matters_only_to_a_goal_about_attacking() {
    let board = set_up(&board(&[], false).build(), true);
    let attack = |goal: &Goal| {
        let asked = super::described::question(&board, goal);
        let Found::Odds(odds) = forward(&asked, &|_| false, &mut |_| {}).unwrap() else {
            panic!("already true");
        };
        let mut named = odds.not_supported.into_iter();
        named
            .find(|n| n.part.as_deref() == Some("Accelerating Stab"))
            .unwrap()
    };
    assert!(!attack(&in_hand(BOSS, 1)).this_turn);
    let goal = Goal::CanAttack {
        pokemon: "Riolu".into(),
        attack: "Accelerating Stab".into(),
    };
    assert!(attack(&goal).this_turn);
}

/// Playing on: what a play used is used, as in any game.
#[test]
fn a_supporter_played_on_the_board_is_the_turns_supporter() {
    let played = board(&[DRAW_4_SUPPORTER], false).build();
    let mut s = at(&set_up(&played, true), 0);
    let cards_in_hand = crate::cards::testing::in_hand(&s, DRAW_4_SUPPORTER);
    s.submit(Command::PlayCard {
        card: cards_in_hand[0],
    })
    .unwrap();
    while s.pause() != &crate::engine::Pause::Commands(0) {
        s.roll().unwrap();
    }
    assert!(crate::game::queries::supporter_played_this_turn(
        s.state(),
        cards(),
        0
    ));
}

/// Every command offered there, with its verdict, each card by its name: two boards number theirs apart.
fn offered(record: &Record, node: usize) -> Vec<String> {
    let s = at(record, node);
    let named = |number: &str| {
        let card = number.parse().ok().and_then(|id| s.state().print_of(id));
        card.unwrap_or(number).to_string()
    };
    let mut out: Vec<String> = Vec::new();
    for (command, verdict) in s.legal_commands() {
        let (mut line, mut number) = (String::new(), String::new());
        for c in format!("{command:?}: {verdict:?}").chars() {
            if c.is_ascii_digit() {
                number.push(c);
                continue;
            }
            if !number.is_empty() {
                line += &named(&std::mem::take(&mut number));
            }
            line.push(c);
        }
        out.push(line);
    }
    out.sort();
    out
}

/// A board set up from a game after a deck search starts with the game's decklist, not with what the search saw.
/// The prizes are known by then.
#[test]
fn a_board_set_up_from_a_game_after_a_deck_search_has_the_odds_of_that_table() {
    let mut played = board(&["30C-126"], true).build();
    let pad = crate::cards::testing::in_hand(&played, "30C-126")[0];
    played.submit(Command::PlayCard { card: pad }).unwrap();
    for _ in 0..4 {
        match played.pause().clone() {
            crate::engine::Pause::Choice(_) => played.answer(&[]).unwrap(),
            crate::engine::Pause::Chance(_) => played.roll().unwrap(),
            _ => break,
        }
    }
    let game = played.record();
    let end = game.nodes.len() - 1;
    let searched = fold(game, Some(end)).unwrap();
    assert!(crate::game::queries::has_seen_deck(&searched, 0, searched.turn));
    let record = set_up_from(game, end, 0).unwrap();
    let node = record.nodes.len() - 1;
    let there = fold(&record, Some(node)).unwrap();
    assert_eq!(there.start_deck(0), searched.start_deck(0));
    let mut alone = record.clone();
    alone.nodes = vec![record.nodes[node].clone()];
    alone.nodes[0].set_up_from = None;
    let goal = in_hand(BOSS, 1);
    let odds = odds_of(&record, node, &goal);
    assert!(
        odds.iter()
            .zip(odds_of(&alone, 0, &goal))
            .all(|(&a, b)| close(a, b)),
        "{odds:?}"
    );
    // Where the search showed it: a Prize card is never drawn. In the deck, what is left of the hand goes back
    // into it, and 4 are drawn.
    let me = &searched.players[0];
    let in_deck = me
        .deck
        .contents
        .iter()
        .flatten()
        .any(|(p, n)| p == BOSS && *n > 0);
    let back = me.hand.len() as u32 - 1;
    let expected = if in_deck {
        4.0 / f64::from(me.deck.size() + back)
    } else {
        0.0
    };
    assert!(in_deck, "the board asks nothing with it prized");
    assert!(
        odds.iter().all(|&o| close(o, expected)),
        "{odds:?}, not {expected}"
    );
}

/// One table set up from the decklist and from the game, whose turn has used its Supporter and its Energy:
/// the same plays and the same odds, and neither is used on the board (#297).
#[test]
fn a_board_set_up_from_a_game_is_the_one_set_up_from_the_decklist() {
    let attach = Goal::EnergyAttached {
        pokemon: Some("Riolu".into()),
        energy: vec!["Fighting".into()],
        at_least: 2,
    };
    // The turn's draw goes back into the 10 cards of the deck, and 4 are drawn. With the prizes unknown,
    // Boss's Orders is one of 16 cards, 6 of them prized.
    let cases = [
        (
            vec![BLANK_SUPPORTER, FIGHTING],
            in_hand(BOSS, 1),
            false,
            4.0 / 11.0,
        ),
        (
            vec![BLANK_SUPPORTER, FIGHTING],
            in_hand(BOSS, 1),
            true,
            10.0 / 16.0 * 4.0 / 11.0,
        ),
        (
            vec![BLANK_SUPPORTER, FIGHTING, FIGHTING],
            attach.clone(),
            false,
            1.0,
        ),
        (vec![BLANK_SUPPORTER, FIGHTING, FIGHTING], attach, true, 1.0),
    ];
    let mut wrong = Vec::new();
    for (hand, goal, prizes_unknown, expected) in cases {
        for asleep in [false, true] {
            let what = format!("{goal:?}, prizes unknown {prizes_unknown}, asleep {asleep}");
            let mut played = Board {
                counters: 3,
                asleep,
                ..board(&hand, prizes_unknown)
            }
            .build();
            let card = |s: &Session, print| crate::cards::testing::in_hand(s, print)[0];
            let active = played.state().players[0].active.as_ref().unwrap().stack[0];
            let supporter = card(&played, BLANK_SUPPORTER);
            played.submit(Command::PlayCard { card: supporter }).unwrap();
            let energy = card(&played, FIGHTING);
            let onto_active = Command::AttachEnergy {
                card: energy,
                onto: active,
            };
            played.submit(onto_active).unwrap();
            let game = played.record();
            let end = game.nodes.len() - 1;
            // The damage and the condition go on by hand on the board from the decklist.
            let listed = set_up(&played, !prizes_unknown);
            let pokemon = active + 1000;
            let mut on_it = vec![ChangeKind::Counters { pokemon, count: 3 }];
            on_it.extend(asleep.then_some(ChangeKind::Condition {
                pokemon,
                add: Some(crate::game::action::ConditionKind::Asleep),
                remove: None,
            }));
            let listed = add_by_hand(&listed, Some(0), on_it).unwrap();
            let from_game = set_up_from(game, end, 0).unwrap();
            let ways = [("decklist", &listed, 1), ("game", &from_game, end + 1)];

            let [a, b] = ways.map(|(_, record, node)| offered(record, node));
            if a != b {
                wrong.push(format!("{what}: the plays are {a:#?} and {b:#?}"));
            }
            // In the game both are used.
            let in_game = odds_of(game, end, &goal);
            if in_game != [0.0; 3] {
                wrong.push(format!("{what}, in the game: {in_game:?}"));
            }
            for (way, record, node) in ways {
                let odds = odds_of(record, node, &goal);
                if odds.iter().any(|&o| !close(o, expected)) {
                    wrong.push(format!("{what}, from the {way}: {odds:?}, not {expected}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The first turn of the game, going first or second: a board that says it is that turn has the plays and the odds
/// of a game played to it. The rulebook: going first there is no Supporter and no attack, and neither player
/// evolves on their first turn, but for the texts that say they may. "Can attack" leaves the first of these out
/// (`docs/solver.md`, "Goals").
#[test]
fn a_first_turn_board_has_the_plays_and_the_odds_of_a_games_first_turn() {
    use crate::solver::Place;
    const ABRA: &str = "MEG-54";
    const KADABRA: &str = "MEG-55";
    const ALAKAZAM: &str = "MEG-56";
    const RARE_CANDY: &str = "MEG-125";
    const KARRABLAST: &str = "BLK-9"; // evolves on your first turn with Shelmet in play
    const SHELMET: &str = "JTG-12";
    const ESCAVALIER: &str = "BLK-60";
    const CARMINE: &str = "PRE-103"; // "If you go first, you may use this card during your first turn."
    let attack = Goal::CanAttack {
        pokemon: "Riolu".into(),
        attack: "Accelerating Stab".into(),
    };
    // Boss's Orders is one of the 16 cards not seen, 6 of them prized.
    let in_deck = 10.0 / 16.0;
    // The hand besides fillers, the goal, and its odds going first, going second and on a later turn.
    let cases = [
        // The 3 fillers are shuffled into the 10 cards, and 4 drawn.
        (
            vec![DRAW_4_SUPPORTER],
            in_hand(BOSS, 1),
            [0.0, in_deck * 4.0 / 13.0, in_deck * 4.0 / 13.0],
        ),
        // Discards the hand and draws 5 of the 10.
        (vec![CARMINE], in_hand(BOSS, 1), [in_deck * 0.5; 3]),
        (vec![FIGHTING], attack, [1.0; 3]),
        (vec![KADABRA], in_play(KADABRA, Place::Bench), [0.0, 0.0, 1.0]),
        (
            vec![RARE_CANDY, ALAKAZAM],
            in_play(ALAKAZAM, Place::Bench),
            [0.0, 0.0, 1.0],
        ),
        (vec![ESCAVALIER], in_play(ESCAVALIER, Place::Bench), [1.0; 3]),
    ];
    let mut wrong = Vec::new();
    for (cards_in_hand, goal, expected) in cases {
        let mut opening = vec![RIOLU, ABRA, KARRABLAST, SHELMET];
        opening.extend(&cards_in_hand);
        opening.resize(7, F);
        let mut list = vec![(BOSS.to_string(), 1), (F.to_string(), 15 + 1)];
        for &print in &opening {
            match list.iter_mut().find(|(p, _)| p == print) {
                Some((_, n)) => *n += 1,
                None => list.push((print.into(), 1)),
            }
        }
        let [first, second, later] = expected;
        for (going, expected) in [(Going::First, first), (Going::Second, second)] {
            let what = format!("{cards_in_hand:?}, {goal:?}, going {going:?}");
            let start = match going {
                Going::First => your_turn_1,
                Going::Second => your_turn_1_going_second,
            };
            let played = start(list.clone(), &opening, 3, &[F; 6], F);
            let table = set_up(&played, false);
            let facts = BoardFacts {
                first_turn: Some(going),
                ..BoardFacts::default()
            };
            let board = state_facts(&table, 0, facts).unwrap();
            // The game as the player knew it: their prizes face down.
            let game = project(played.record(), 0).unwrap();
            let end = game.nodes.len() - 1;
            let (in_game, on_board) = (offered(&game, end), offered(&board, 0));
            if in_game != on_board {
                wrong.push(format!("{what}: the plays are {in_game:#?} and {on_board:#?}"));
            }
            let (plays, set_up) = (odds_of(&game, end, &goal), odds_of(&board, 0, &goal));
            // The line rules propose no line with some of these cards, in the game either.
            if !close(plays[1], set_up[1]) {
                wrong.push(format!("{what}, by the line rules: {plays:?} and {set_up:?}"));
            }
            for (how, [forward, _, exhaustive], expected) in [
                ("played", plays, expected),
                ("set up", set_up, expected),
                ("set up as a later turn", odds_of(&table, 0, &goal), later),
            ] {
                if !close(forward, expected) || !close(exhaustive, expected) {
                    wrong.push(format!("{what}, {how}: {forward}, {exhaustive}, not {expected}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Your turn after the opponent's from `node`: they use that attack of their Active, or only end their turn, and
/// you draw a filler. Where it is your turn there, you end it first.
fn after_their_turn(record: &Record, node: usize, attack: Option<u8>) -> Record {
    use crate::engine::{Outcome, Pause};
    let mut s = Session::at(cards(), record.clone(), Some(node), None, 1).unwrap();
    if s.pause() == &Pause::Commands(0) {
        s = on_to_their_turn(s);
    }
    s.submit(attack.map_or(Command::EndTurn, |attack| Command::Attack { attack }))
        .unwrap();
    while s.pause() != &Pause::Commands(0) {
        match s.pause().clone() {
            Pause::Choice(choice) => s.answer(&choice.only_answer().unwrap()).unwrap(),
            Pause::Chance(_) => {
                if s.call(Outcome::Cards(vec![F.into()])).is_err() {
                    s.roll().unwrap();
                }
            }
            other => panic!("{other:?}"),
        }
    }
    s.record().clone()
}

fn on_to_their_turn(mut s: Session<'static>) -> Session<'static> {
    s.submit(Command::EndTurn).unwrap();
    while s.pause() != &crate::engine::Pause::Commands(1) {
        s.roll().unwrap();
    }
    s
}

/// A board set up on the opponent's turn, played on to yours: the plays and the odds of a game with that table and
/// that attack. Budew's Itchy Pollen: "During your opponent's next turn, they can't play any Item cards from their
/// hand." Yveltal's Clutch: "During your opponent's next turn, the Defending Pokémon can't retreat." Its Dark
/// Feather does 110 to Abra, with 50 HP.
#[test]
fn after_the_opponents_turn_a_board_has_the_plays_and_the_odds_of_a_game() {
    const ABRA: &str = "MEG-54";
    const POKE_PAD: &str = "30C-126";
    const BUDEW: &str = "ASC-16";
    const YVELTAL: &str = "MEG-88";
    const DARKNESS: &str = "MEE-7";
    let attack = Goal::CanAttack {
        pokemon: "Riolu".into(),
        attack: "Accelerating Stab".into(),
    };
    // Your hand, their Active, the goal, whether it needs the card in the deck, and its odds then: after they only
    // ended their turn, and after an attack.
    let cases = [
        // Poké Pad finds the card.
        (POKE_PAD, BUDEW, in_hand(MAKUHITA, 1), true, 1.0, vec![(0, 0.0)]),
        // The turn's Energy goes on Riolu; Abra has to retreat for it, or is Knocked Out.
        (FIGHTING, YVELTAL, attack, false, 1.0, vec![(0, 0.0), (1, 1.0)]),
        // "Any of your Pokémon were Knocked Out": the top 8 of the 10 cards.
        (
            HASSEL,
            YVELTAL,
            in_hand(BOSS, 1),
            true,
            0.0,
            vec![(0, 0.0), (1, 0.8)],
        ),
    ];
    let mut wrong = Vec::new();
    for (card, theirs, goal, from_deck, ended, attacks) in cases {
        for prizes_unknown in [false, true] {
            // Not prized: one of the 16 cards not seen after the draw, 6 of them prized.
            let there = if prizes_unknown && from_deck {
                10.0 / 16.0
            } else {
                1.0
            };
            let of = |print: &'static str, attached: Vec<&'static str>| InPlayNow {
                stack: vec![print],
                attached,
            };
            let mut deck = vec![BOSS, MAKUHITA];
            deck.resize(11, F);
            let played = Board {
                pokemon: vec![of(ABRA, vec![FIGHTING]), of(RIOLU, vec![])],
                hand: vec![card],
                deck,
                theirs: Some(theirs),
                on_theirs: vec![DARKNESS; 3],
                prizes_unknown,
                ..Board::default()
            }
            .build();
            let game = played.record();
            let end = game.nodes.len() - 1;
            // The table as their turn starts.
            let their_turn = Session::at(cards(), game.clone(), Some(end), None, 1).unwrap();
            let table = set_up(&on_to_their_turn(their_turn), !prizes_unknown);
            let facts = BoardFacts {
                opponents_turn: true,
                ..BoardFacts::default()
            };
            let board = state_facts(&table, 0, facts).unwrap();
            let used = attacks.iter().map(|&(attack, odds)| (Some(attack), odds));
            for (attack, expected) in [(None, ended)].into_iter().chain(used) {
                let what =
                    format!("{card} against {theirs}, prizes unknown {prizes_unknown}, attack {attack:?}");
                let expected = expected * there;
                let ways = [(game, end), (&board, 0)].map(|(record, node)| {
                    let after = after_their_turn(record, node, attack);
                    let node = after.nodes.len() - 1;
                    (offered(&after, node), odds_of(&after, node, &goal))
                });
                let [(in_game, plays), (on_board, set_up)] = ways;
                if in_game != on_board {
                    wrong.push(format!("{what}: the plays are {in_game:#?} and {on_board:#?}"));
                }
                // The line rules propose no line with Hassel, in the game either.
                if !close(plays[1], set_up[1]) {
                    wrong.push(format!("{what}, by the line rules: {plays:?} and {set_up:?}"));
                }
                for (how, [forward, _, exhaustive]) in [("played", plays), ("set up", set_up)] {
                    if !close(forward, expected) || !close(exhaustive, expected) {
                        wrong.push(format!("{what}, {how}: {forward}, {exhaustive}, not {expected}"));
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
