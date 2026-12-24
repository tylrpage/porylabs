//! Boards set up for a question (`docs/adding-plays.md`, "Set-up boards"): placing cards → the state, what
//! the queries answer of the turns before, and the plays the engine offers. Expected values are the rules'
//! and the cards' texts'.

use crate::cards::testing::{assert_checks, cards, in_hand};
use crate::engine::{Command, Matters, Pause, Reason, Session, Unstated, UnstatedFact};
use crate::game::queries::{
    abilities_used_this_turn, energy_attached_this_turn, entered_play_turn, has_seen_deck,
    knocked_out_last_turn, last_evolved_turn, retreated_this_turn, stadium_played_this_turn,
    supporter_played_this_turn,
};
use crate::game::record::{Contents, PLACEHOLDER, Record};
use crate::game::{
    Id, Placed, Taken, Zone, add_by_hand, fold, move_by_hand, new_board, place_cards, placed_cards,
};

const RIOLU: &str = "MEG-76";
const MEGA_LUCARIO_EX: &str = "MEG-77"; // Mega Brave: "During your next turn, this Pokémon can't use Mega Brave."
const KADABRA: &str = "MEG-55";
const ABRA: &str = "MEG-54";
const ALAKAZAM: &str = "MEG-56";
const FIGHTING: &str = "MEE-14";
const HASSEL: &str = "TWM-151"; // "only if any of your Pokémon were Knocked Out during your opponent's last turn"
const FEZANDIPITI_EX: &str = "ASC-142"; // Flip the Script asks the same
const BUDEW: &str = "ASC-16"; // Itchy Pollen: "During your opponent's next turn, they can't play any Item cards"

fn decklist() -> Contents {
    [
        (RIOLU, 4),
        (MEGA_LUCARIO_EX, 3),
        (ABRA, 4),
        (KADABRA, 4),
        (ALAKAZAM, 3),
        (HASSEL, 1),
        (FEZANDIPITI_EX, 1),
        (FIGHTING, 40),
    ]
    .map(|(print, n)| (print.to_string(), n))
    .to_vec()
}

fn empty() -> Record {
    let game = Session::new_game_from_your_view(cards(), decklist(), 1);
    new_board(game.record(), 0).unwrap()
}

/// The board with these cards placed too, each with the number it is named by.
fn with(record: &Record, more: &[(Id, u8, &str, Zone)]) -> Result<Record, String> {
    let mut placed = placed_cards(record, 0).unwrap();
    placed.extend(
        more.iter()
            .map(|&(id, player, card, to)| Placed::new(id, player, Some(card.into()), to)),
    );
    place_cards(record, 0, placed).map_err(|e| e.message)
}

fn at_end(record: &Record) -> Session<'static> {
    Session::at(cards(), record.clone(), Some(record.nodes.len() - 1), None, 1).unwrap()
}

/// Mega Lucario ex on Riolu with 2 Energy Active, Kadabra and Abra Benched, and a hand.
fn board() -> Record {
    let on = 100;
    with(
        &empty(),
        &[
            (100, 0, RIOLU, Zone::Active),
            (101, 0, MEGA_LUCARIO_EX, Zone::Stack { on }),
            (102, 0, FIGHTING, Zone::Attached { on }),
            (103, 0, FIGHTING, Zone::Attached { on }),
            (104, 0, KADABRA, Zone::Bench),
            (105, 0, ABRA, Zone::Bench),
            (106, 0, KADABRA, Zone::Hand),
            (107, 0, ALAKAZAM, Zone::Hand),
            (108, 0, HASSEL, Zone::Hand),
            (109, 0, FIGHTING, Zone::Discard),
        ],
    )
    .unwrap()
}

#[test]
fn a_new_board_has_unknown_prizes_the_rest_in_the_deck_and_the_placeholder_opponent() {
    let state = fold(&empty(), Some(0)).unwrap();
    let [you, them] = &state.players;
    assert_eq!((you.prizes.len(), you.deck.count, you.hand.len()), (6, 54, 0));
    assert!(you.prizes.iter().all(|&id| state.print_of(id).is_none()));
    assert!(you.active.is_none());
    assert_eq!((them.prizes.len(), them.deck.count), (6, 53));
    let active = them.active.as_ref().unwrap().stack[0];
    assert_eq!(state.print_of(active), Some(PLACEHOLDER));
    // Your turn, and neither player's first.
    assert_eq!(state.turn_player(), Some(0));
    assert!(state.turn > 2);
}

#[test]
fn placing_reads_back_as_it_was_placed_and_survives_json() {
    let record = board();
    let record = Record::from_json(&record.to_json()).unwrap();
    assert_eq!(crate::game::check(&record), []);
    let mut placed = placed_cards(&record, 0).unwrap();
    assert_eq!(placed.len(), 12 + 10);
    let again = place_cards(&record, 0, placed.clone()).unwrap();
    assert_eq!(again, record);
    // One taken off, and only that one is gone.
    placed.retain(|p| p.id != 109);
    let state = fold(&place_cards(&record, 0, placed).unwrap(), Some(0)).unwrap();
    assert!(state.players[0].discard.is_empty());
    assert_eq!(state.players[0].hand.len(), 3);
}

#[test]
fn a_real_opponents_active_takes_the_placeholders_place_and_gives_it_back() {
    let placed = with(&empty(), &[(50, 1, BUDEW, Zone::Active)]).unwrap();
    let prints = |record: &Record| {
        let state = fold(record, Some(0)).unwrap();
        let active = state.players[1].active.clone().unwrap().stack[0];
        assert_eq!(
            state
                .cards
                .values()
                .filter(|c| c.card.as_deref() == Some(PLACEHOLDER))
                .count()
                == 1,
            state.print_of(active) == Some(PLACEHOLDER)
        );
        state.print_of(active).unwrap().to_string()
    };
    assert_eq!(prints(&placed), BUDEW);
    let mut cards = placed_cards(&placed, 0).unwrap();
    cards.retain(|p| p.id != 50);
    assert_eq!(prints(&place_cards(&placed, 0, cards).unwrap()), PLACEHOLDER);
}

#[test]
fn what_the_table_or_the_deck_cannot_hold_is_refused_with_why() {
    let record = board();
    let refused = |more: &[(Id, u8, &str, Zone)]| with(&record, more).unwrap_err();
    // The deck has one Hassel, and it is in the hand.
    assert_eq!(
        refused(&[(200, 0, HASSEL, Zone::Discard)]),
        "no TWM-151 left in the deck"
    );
    assert_eq!(
        refused(&[(200, 0, ABRA, Zone::Active)]),
        "the Active Spot is taken"
    );
    assert_eq!(
        refused(&[(200, 0, FIGHTING, Zone::Attached { on: 109 })]),
        "card 109 is not a Pokémon in play"
    );
    assert_eq!(
        refused(&[(200, 0, FIGHTING, Zone::Prizes)]),
        "a player has at most 6 Prize cards"
    );
    assert_eq!(
        refused(&[(200, 0, FIGHTING, Zone::DeckTop)]),
        "a card not placed is in the deck or the prizes"
    );
    assert_eq!(
        refused(&[(100, 0, FIGHTING, Zone::Hand)]),
        "card 100 is placed twice"
    );
}

#[test]
fn the_placing_cannot_change_once_something_was_added_after_it() {
    let record = board();
    let taken = Taken::Card { card: 109 };
    let added = move_by_hand(&record, Some(0), &taken, Zone::Hand).unwrap();
    let why = "the placing can't change once something is added after it";
    assert_eq!(placed_cards(&added, 0).unwrap_err().message, why);
    let placed = placed_cards(&record, 0).unwrap();
    assert_eq!(place_cards(&added, 0, placed).unwrap_err().message, why);
    // A game that was played isn't a board.
    let game = Session::new_game(cards(), decklist(), crate::engine::Opponent::Passive, 1);
    assert_eq!(
        placed_cards(game.record(), 0).unwrap_err().message,
        "not a set-up board"
    );
}

#[test]
fn nothing_was_used_this_turn_and_everything_has_been_there_since_an_earlier_one() {
    let s = at_end(&board());
    let state = s.state();
    for player in [0, 1] {
        assert!(!energy_attached_this_turn(state, player));
        assert!(!supporter_played_this_turn(state, cards(), player));
        assert!(!stadium_played_this_turn(state, cards(), player));
        assert!(!retreated_this_turn(state, player));
    }
    assert!(!has_seen_deck(state, 0, state.turn));
    assert!(abilities_used_this_turn(state).is_empty());
    for bottom in [100, 104, 105] {
        assert!(entered_play_turn(state, bottom).unwrap() < state.turn, "{bottom}");
    }
    assert!(last_evolved_turn(state, 100).unwrap() < state.turn);
}

fn verdict(s: &Session, command: Command) -> Result<(), Reason> {
    let offered = s.legal_commands();
    let found = offered.into_iter().find(|(c, _)| *c == command);
    found.unwrap_or_else(|| panic!("{command:?} isn't offered")).1
}

#[test]
fn placed_pokemon_evolve_attack_and_retreat_this_turn() {
    let s = at_end(&board());
    assert_eq!(s.pause(), &Pause::Commands(0));
    let ok = |command: Command| assert_eq!(verdict(&s, command.clone()), Ok(()), "{command:?}");
    ok(Command::Evolve { card: 106, onto: 105 });
    // Kadabra placed as an evolved Pokémon evolves too.
    ok(Command::Evolve { card: 107, onto: 104 });
    ok(Command::Retreat { to: 105 });
    // Aura Jab, and Mega Brave, whose use last turn isn't stated.
    ok(Command::Attack { attack: 0 });
    ok(Command::Attack { attack: 1 });
    let mut played = s;
    played.submit(Command::Evolve { card: 106, onto: 105 }).unwrap();
    while let Pause::Choice(choice) = played.pause().clone() {
        played.answer(&choice.options[..choice.min as usize]).unwrap();
    }
    assert_checks(&played);
}

#[test]
fn a_pokemon_put_into_play_by_hand_after_the_placing_was_just_played() {
    let record = board();
    let from_deck = Taken::Deck {
        player: 0,
        print: Some(ABRA.into()),
    };
    let added = move_by_hand(&record, Some(0), &from_deck, Zone::Bench).unwrap();
    let s = at_end(&added);
    let new = s.state().players[0].bench.last().unwrap().stack[0];
    let onto_new = Command::Evolve { card: 106, onto: new };
    assert_eq!(verdict(&s, onto_new), Err(Reason::PutIntoPlayThisTurn));
}

#[test]
fn a_knock_out_last_turn_is_not_known_until_a_whole_turn_was_played() {
    let record = board();
    let mut s = at_end(&record);
    assert_eq!(knocked_out_last_turn(s.state(), 0), None);
    assert_eq!(knocked_out_last_turn(s.state(), 1), None);
    // Refused for what isn't known, not as if the condition weren't met.
    let hassel = Command::PlayCard {
        card: in_hand(&s, HASSEL)[0],
    };
    assert_eq!(verdict(&s, hassel.clone()), Err(Reason::NotStated));
    assert_eq!(s.submit(hassel.clone()), Err(Reason::NotStated));
    // Your turn ends: their next turn knows what happened in it, and yours after theirs.
    let mut s = Session::at(cards(), record, Some(0), Some(1), 1).unwrap();
    s.submit(Command::EndTurn).unwrap();
    while s.pause() != &Pause::Commands(0) {
        s.roll().unwrap();
    }
    assert_eq!(knocked_out_last_turn(s.state(), 0), Some(false));
    assert_eq!(verdict(&s, hassel), Err(Reason::ConditionNotMet));
    assert_eq!(s.unstated(), []);
}

fn asks_knock_out(card: &str, part: Option<&str>) -> Unstated {
    Unstated {
        card: card.into(),
        player: 0,
        part: part.map(String::from),
        fact: UnstatedFact::KnockedOutLastTurn,
        matters: Matters::Now,
    }
}

fn may_have_used(card: &str, player: u8, attack: &str) -> Unstated {
    Unstated {
        card: card.into(),
        player,
        part: Some(attack.into()),
        fact: UnstatedFact::AttackUsedLastTurn,
        matters: if player == 0 {
            Matters::ToAttacks
        } else {
            Matters::Now
        },
    }
}

#[test]
fn the_texts_that_ask_what_the_board_does_not_state_are_named() {
    let sorted = |mut all: Vec<Unstated>| {
        all.sort_by_key(|u| u.card.clone());
        all
    };
    let named = |record: &Record| sorted(at_end(record).unstated());
    let hassel = asks_knock_out(HASSEL, None);
    let fezandipiti = asks_knock_out(FEZANDIPITI_EX, Some("Flip the Script"));
    // Whatever the decklist holds, wherever it is.
    assert_eq!(named(&empty()), sorted(vec![fezandipiti.clone(), hassel.clone()]));
    let mega_brave = may_have_used(&cards().of_print(MEGA_LUCARIO_EX).unwrap().id, 0, "Mega Brave");
    let own = vec![fezandipiti.clone(), mega_brave.clone(), hassel.clone()];
    assert_eq!(named(&board()), sorted(own));
    let budew = with(&board(), &[(200, 1, BUDEW, Zone::Active)]).unwrap();
    let itchy_pollen = may_have_used(BUDEW, 1, "Itchy Pollen");
    let all = vec![
        fezandipiti.clone(),
        itchy_pollen.clone(),
        mega_brave,
        hassel.clone(),
    ];
    assert_eq!(named(&budew), sorted(all));
    // Mega Brave stops only the Pokémon that stayed Active: not after a switch.
    let benched = Taken::Pokemon { card: 105 };
    let switched = move_by_hand(&budew, Some(0), &benched, Zone::Active).unwrap();
    assert_eq!(named(&switched), sorted(vec![fezandipiti, itchy_pollen, hassel]));
}

/// A game holds every turn: it never leaves a question of the texts unanswered.
#[test]
fn nothing_is_unstated_anywhere_in_a_played_game() {
    let record: Record =
        Record::from_json(include_str!("../../tests/fixtures/engine-knock-out.json")).unwrap();
    for node in 0..record.nodes.len() {
        let state = fold(&record, Some(node)).unwrap();
        for player in [0, 1] {
            assert!(knocked_out_last_turn(&state, player).is_some(), "node {node}");
        }
    }
}

#[test]
fn changes_by_hand_go_on_from_a_board() {
    use crate::game::ChangeKind;
    let record = add_by_hand(
        &board(),
        Some(0),
        vec![ChangeKind::Counters {
            pokemon: 100,
            count: 3,
        }],
    )
    .unwrap();
    let s = at_end(&record);
    assert_eq!(s.state().players[0].active.as_ref().unwrap().counters, 3);
    assert_eq!(s.pause(), &Pause::Commands(0));
}

/// A Prize card named after the placing is one nobody saw go in: it changes no odds and isn't shown until
/// the player looks through their deck.
#[test]
fn a_prize_named_on_a_board_is_known_from_the_next_deck_search() {
    use crate::game::{Change, ChangeKind, knowledge, name_card};
    let prize = 1;
    let named = name_card(&board(), Some(0), &[prize], &FIGHTING.to_string()).unwrap();
    let shown = |record: &Record| {
        let known = knowledge(record, Some(record.nodes.len() - 1), 0).unwrap();
        let prizes = known.players[0].prizes.iter();
        prizes.filter_map(|c| c.card.clone()).collect::<Vec<_>>()
    };
    assert_eq!(shown(&named), [""; 0]);
    let mut searched = named.clone();
    let look = Change {
        kind: ChangeKind::LookAtDeck {
            player: 0,
            contents: None,
        },
        note: Default::default(),
    };
    let mut node = searched.nodes[0].clone();
    node.parent = None;
    node.action = std::sync::Arc::new(crate::game::Action {
        kind: crate::game::ActionKind::ByHand,
        changes: vec![look],
        note: Default::default(),
    });
    searched.nodes.push(node);
    assert_eq!(shown(&searched), [FIGHTING]);
}

/// No card file's text asks about the last turn where `conditions_asked` doesn't look.
#[test]
fn every_card_file_that_asks_about_a_knock_out_last_turn_says_so() {
    let mut wrong = Vec::new();
    for def in crate::cards::defs() {
        let written = format!("{:?}", def.effect).contains("KnockedOutLastTurn");
        let card = cards().of_print(def.print);
        let asked = card.is_some_and(|card| {
            super::unstated::asked_by(card)
                .iter()
                .any(|(_, c, _)| format!("{c:?}").contains("KnockedOutLastTurn"))
        });
        if card.is_some() && written != asked {
            wrong.push(format!("{}: written {written}, asked {asked}", def.print));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// "During your opponent's next turn, they can't play any Item cards": it goes on whoever is Active since,
/// unlike an attack that stops the Pokémon that used it.
#[test]
fn an_attack_that_may_have_been_used_stays_named_after_its_pokemon_left_the_active_spot() {
    let other = &[(200, 1, BUDEW, Zone::Active), (201, 1, ABRA, Zone::Bench)];
    let board = with(&board(), other).unwrap();
    let switched = move_by_hand(&board, Some(0), &Taken::Pokemon { card: 201 }, Zone::Active).unwrap();
    let named = at_end(&switched).unstated();
    assert!(
        named.contains(&may_have_used(BUDEW, 1, "Itchy Pollen")),
        "{named:?}"
    );
}

/// A hand can hold cards nobody has named: it isn't said to be empty. A Pokémon in play can't be one.
#[test]
fn a_hand_holds_unknown_cards_and_the_table_cannot() {
    let unknown = |player, to| {
        let mut placed = placed_cards(&board(), 0).unwrap();
        placed.push(Placed::new(300, player, None, to));
        place_cards(&board(), 0, placed)
    };
    for (player, hand) in [(0, 4), (1, 1)] {
        let state = fold(&unknown(player, Zone::Hand).unwrap(), Some(0)).unwrap();
        assert_eq!(state.players[player as usize].hand.len(), hand);
    }
    assert!(unknown(1, Zone::Bench).is_err());
}
