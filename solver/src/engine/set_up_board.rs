//! Boards set up for a question (`docs/adding-plays.md`, "Set-up boards"): placing cards → the state, what
//! the queries answer of the turns before, and the plays the engine offers. Expected values are the rules'
//! and the cards' texts'.

use crate::cards::testing::{assert_checks, cards, in_hand, with_changes, with_damage};
use crate::engine::{Command, Matters, Outcome, Pause, Reason, Session, Unstated, UnstatedFact};
use crate::game::action::ConditionKind;
use crate::game::queries::{
    KnockedOutHow, abilities_used_this_turn, energy_attached_this_turn, entered_play_turn, has_seen_deck,
    knocked_out_last_turn, knocked_out_last_turn_that, last_evolved_turn, retreated_this_turn,
    stadium_played_this_turn, supporter_played_that, supporter_played_this_turn,
};
use crate::game::record::{Contents, PLACEHOLDER, Record};
use crate::game::{
    BoardFacts, ChangeKind, Going, Happened, Id, Placed, State, Taken, Zone, add_by_hand, change_placed,
    fold, move_by_hand, move_placed, name_card, new_board, place_cards, placed_cards, set_up_from,
    state_facts, type_deck,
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
        refused(&[(200, 0, FIGHTING, Zone::Deck)]),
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

fn counters(pokemon: Id, count: u32) -> ChangeKind {
    ChangeKind::Counters { pokemon, count }
}

fn heal(pokemon: Id, amount: u32) -> ChangeKind {
    ChangeKind::Heal { pokemon, amount }
}

fn condition(pokemon: Id, add: Option<ConditionKind>, remove: Option<ConditionKind>) -> ChangeKind {
    ChangeKind::Condition { pokemon, add, remove }
}

/// The board with each of these changed on it in turn, as the tools do.
fn changed(record: &Record, changes: &[ChangeKind]) -> Record {
    changes.iter().fold(record.clone(), |record, change| {
        change_placed(&record, 0, vec![change.clone()]).unwrap()
    })
}

/// A Pokémon's damage counters and its Special Conditions: Asleep, Confused or Paralyzed, Burned, Poisoned.
fn on_it(record: &Record, pokemon: Id) -> (u32, Option<ConditionKind>, bool, bool) {
    let state = fold(record, Some(0)).unwrap();
    let mut in_play = state.players.iter().flat_map(|p| p.active.iter().chain(&p.bench));
    let pk = in_play.find(|pk| pk.stack.contains(&pokemon)).unwrap();
    let on = &pk.conditions;
    (pk.counters, on.rotation, on.burned, on.poisoned)
}

fn opponents_active(record: &Record) -> Id {
    let state = fold(record, Some(0)).unwrap();
    state.players[1].active.as_ref().unwrap().stack[0]
}

const CLEAN: (u32, Option<ConditionKind>, bool, bool) = (0, None, false, false);

#[test]
fn damage_and_conditions_are_part_of_the_placing() {
    use ConditionKind::{Asleep, Burned, Confused, Paralyzed, Poisoned};
    let board = board();
    for mon in [100, opponents_active(&board)] {
        let steps = [
            (counters(mon, 5), (5, None, false, false)),
            (heal(mon, 20), (3, None, false, false)),
            (condition(mon, Some(Poisoned), None), (3, None, false, true)),
            (condition(mon, Some(Asleep), None), (3, Some(Asleep), false, true)),
            // Rulebook, Special Conditions: Asleep, Confused and Paralyzed replace each other.
            (
                condition(mon, Some(Paralyzed), None),
                (3, Some(Paralyzed), false, true),
            ),
            (
                condition(mon, Some(Confused), None),
                (3, Some(Confused), false, true),
            ),
            (
                condition(mon, Some(Burned), None),
                (3, Some(Confused), true, true),
            ),
            (condition(mon, None, Some(Confused)), (3, None, true, true)),
            (condition(mon, None, Some(Poisoned)), (3, None, true, false)),
            (condition(mon, None, Some(Burned)), (3, None, false, false)),
            (heal(mon, 30), CLEAN),
        ];
        let mut record = board.clone();
        for (change, expected) in steps {
            record = changed(&record, std::slice::from_ref(&change));
            assert_eq!(on_it(&record, mon), expected, "card {mon} after {change:?}");
            assert_eq!(record.nodes.len(), 1, "{change:?}");
            assert_eq!(crate::game::check(&record), [], "{change:?}");
            assert_eq!(
                Record::from_json(&record.to_json()).unwrap(),
                record,
                "{change:?}"
            );
            // Cards still go on, and it keeps what is on it.
            let more = with(&record, &[(300, 0, FIGHTING, Zone::Attached { on: 104 })]).unwrap();
            assert_eq!(on_it(&more, mon), expected, "placing on after {change:?}");
        }
        assert_eq!(
            placed_cards(&record, 0).unwrap(),
            placed_cards(&board, 0).unwrap()
        );
    }
}

#[test]
fn what_is_on_a_placed_pokemon_goes_with_it() {
    use ConditionKind::Poisoned;
    let hurt =
        |record: &Record, mon| changed(record, &[counters(mon, 4), condition(mon, Some(Poisoned), None)]);
    // The placeholder's goes with it: a real Pokémon there starts with neither, and so does the next placeholder.
    let record = hurt(&board(), opponents_active(&board()));
    let real = with(&record, &[(50, 1, BUDEW, Zone::Active)]).unwrap();
    assert_eq!(on_it(&real, 50), CLEAN);
    let real = hurt(&real, 50);
    let mut placed = placed_cards(&real, 0).unwrap();
    placed.retain(|p| p.id != 50);
    let again = place_cards(&real, 0, placed).unwrap();
    assert_eq!(on_it(&again, opponents_active(&again)), CLEAN);
    // To the Bench: the damage stays on it, and it has no Special Conditions there.
    let mut placed = placed_cards(&real, 0).unwrap();
    let mon = placed.iter_mut().find(|p| p.id == 50).unwrap();
    mon.to = Zone::Bench;
    mon.conditions.clear();
    let benched = place_cards(&real, 0, placed).unwrap();
    assert_eq!(on_it(&benched, 50), (4, None, false, false));
    assert_eq!(on_it(&benched, opponents_active(&benched)), CLEAN);
}

#[test]
fn what_cannot_be_changed_on_the_placing_is_refused_and_the_facts_stay() {
    use ConditionKind::Asleep;
    let record = saying(YES, None);
    let after = changed(&record, &[counters(100, 1)]);
    assert_eq!(after.nodes[0].action.kind, record.nodes[0].action.kind);
    for (what, change) in [
        ("a card in the hand", counters(106, 1)),
        ("no damage to take off", heal(100, 10)),
        ("no such condition on it", condition(100, None, Some(Asleep))),
        ("a Benched Pokémon", condition(104, Some(Asleep), None)),
        ("another kind of change", ChangeKind::Shuffle { player: 0 }),
    ] {
        assert!(change_placed(&record, 0, vec![change]).is_err(), "{what}");
    }
    let added = add_by_hand(&record, Some(0), vec![counters(100, 1)]).unwrap();
    assert_eq!(
        change_placed(&added, 0, vec![counters(100, 1)])
            .unwrap_err()
            .message,
        "the placing can't change once something is added after it"
    );
}

/// What each player has where, by print: the ids of cards that changed hands differ.
fn table(record: &Record, node: usize) -> Vec<String> {
    let state = fold(record, Some(node)).unwrap();
    let prints = |ids: &[Id]| -> Vec<String> {
        let print = |&id: &Id| state.print_of(id).unwrap_or("?").to_string();
        ids.iter().map(print).collect()
    };
    let sorted = |ids: &[Id]| {
        let mut out = prints(ids);
        out.sort();
        out
    };
    let mut out = vec![format!("stadium {:?}", prints(&state.stadium))];
    for (player, p) in state.players.iter().enumerate() {
        for (spot, pk) in p
            .active
            .iter()
            .map(|pk| ("active", pk))
            .chain(p.bench.iter().map(|pk| ("bench", pk)))
        {
            let (stack, attached) = (prints(&pk.stack), sorted(&pk.attached));
            let on = (&pk.counters, &pk.conditions);
            out.push(format!("{player} {spot} {stack:?} {attached:?} {on:?}"));
        }
        out.push(format!("{player} hand {:?}", sorted(&p.hand)));
        out.push(format!("{player} discard {:?}", sorted(&p.discard)));
        out.push(format!("{player} prizes {:?}", sorted(&p.prizes)));
        out.push(format!("{player} lost {:?}", sorted(&p.lost_zone)));
        let mut pool = p.deck.contents.clone().unwrap_or_default();
        pool.retain(|(_, n)| *n > 0);
        pool.sort();
        let (top, bottom) = (prints(&p.deck.top), prints(&p.deck.bottom));
        out.push(format!(
            "{player} deck {top:?} {pool:?} {} {bottom:?}",
            p.deck.count
        ));
    }
    out.sort();
    out
}

/// Every place of `table_with_everything` a card is picked up from, and what picks it up.
fn everything_to_take(state: &State) -> Vec<(String, Taken)> {
    let mut out = Vec::new();
    for (player, p) in state.players.iter().enumerate() {
        for pk in p.active.iter().chain(&p.bench) {
            let card = pk.stack[0];
            out.push((format!("{player}'s Pokémon {card}"), Taken::Pokemon { card }));
            for &card in pk.stack.iter().chain(&pk.attached) {
                out.push((format!("card {card} of {player}'s Pokémon"), Taken::Card { card }));
            }
        }
        let piles = [&p.hand, &p.discard, &p.prizes, &p.deck.top, &p.deck.bottom];
        for &card in piles.into_iter().filter_map(|pile| pile.first()) {
            out.push((format!("{player}'s card {card}"), Taken::Card { card }));
        }
    }
    for &card in &state.stadium {
        out.push(("the Stadium".into(), Taken::Card { card }));
    }
    let deck = |player, print: Option<&str>| Taken::Deck {
        player,
        print: print.map(Into::into),
    };
    out.push(("a card of your deck".into(), deck(0, Some(ABRA))));
    out.push(("a card of their deck".into(), deck(1, None)));
    out
}

/// A table with a card in every place, damage and conditions on both Active Pokémon, and a known card on
/// the top and the bottom of your deck.
fn table_with_everything() -> Record {
    let on = 50;
    let record = with(
        &board(),
        &[
            (on, 1, BUDEW, Zone::Active),
            (51, 1, FIGHTING, Zone::Attached { on }),
            (52, 1, ABRA, Zone::Bench),
            (53, 1, ABRA, Zone::Hand),
            (54, 1, ABRA, Zone::Discard),
            (110, 0, FIGHTING, Zone::Stadium),
            (111, 0, ABRA, Zone::DeckTop),
            (112, 0, RIOLU, Zone::DeckTop),
            (113, 0, KADABRA, Zone::DeckBottom),
        ],
    )
    .unwrap();
    changed(
        &record,
        &[
            counters(100, 2),
            counters(104, 1),
            condition(100, Some(ConditionKind::Poisoned), None),
            condition(on, Some(ConditionKind::Asleep), None),
        ],
    )
}

/// "Moving a card on a board is part of setting it up": the table is the one the same move by hand leaves,
/// and the board is still one placing that can change.
#[test]
fn a_move_on_a_board_is_part_of_the_placing_and_does_what_it_does_by_hand() {
    let record = table_with_everything();
    let state = fold(&record, Some(0)).unwrap();
    // The last one placed on top is the top card.
    assert_eq!(state.print_of(state.players[0].deck.top[0]), Some(RIOLU));
    let mut wrong = Vec::new();
    let mut moves = 0;
    for (what, taken) in everything_to_take(&state) {
        for to in Zone::every(100).chain([Zone::Stack { on: 50 }, Zone::Attached { on: 52 }]) {
            let by_hand = move_by_hand(&record, Some(0), &taken, to);
            let placed = move_placed(&record, 0, &taken, to);
            let (expected, got) = match (by_hand, placed) {
                (Ok(by_hand), Ok(placed)) => {
                    moves += 1;
                    if placed.nodes.len() != 1 || placed_cards(&placed, 0).is_err() {
                        wrong.push(format!("{what} to {to:?}: no longer one placing"));
                    }
                    if !crate::game::check(&placed).is_empty() {
                        wrong.push(format!("{what} to {to:?}: {:?}", crate::game::check(&placed)));
                    }
                    (table(&by_hand, 1), table(&placed, 0))
                }
                (Err(_), Err(_)) => continue,
                (Ok(_), Err(e)) => {
                    // What a board can't be: more than 6 Prize cards, and an unknown card on the deck.
                    let more = to == Zone::Prizes && e.message == "a player has at most 6 Prize cards";
                    let unknown = matches!(to, Zone::DeckTop | Zone::DeckBottom)
                        && e.message
                            == "only a Prize card or one in a hand can be placed without saying which";
                    if !more && !unknown {
                        wrong.push(format!("{what} to {to:?}: refused, {}", e.message));
                    }
                    continue;
                }
                (Err(e), Ok(_)) => {
                    wrong.push(format!("{what} to {to:?}: not refused, {}", e.message));
                    continue;
                }
            };
            // The placeholder comes back to an Active Spot of the opponent's left empty (from their deck's count).
            let emptied = !expected.iter().any(|line| line.starts_with("1 active"));
            let same_side = |line: &&String| !(emptied && line.starts_with("1 "));
            let back = got.iter().any(|line| line.contains(PLACEHOLDER));
            if emptied && !back {
                wrong.push(format!("{what} to {to:?}: no placeholder"));
            }
            if !expected.iter().filter(same_side).eq(got.iter().filter(same_side)) {
                let not_in = |a: &[String], b: &[String]| -> Vec<String> {
                    a.iter().filter(|x| !b.contains(x)).cloned().collect()
                };
                let (by_hand, placed) = (not_in(&expected, &got), not_in(&got, &expected));
                wrong.push(format!(
                    "{what} to {to:?}: by hand {by_hand:?}, placed {placed:?}"
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(moves > 100, "only {moves} moves were made");
}

#[test]
fn the_placeholder_stands_for_the_empty_active_spot_and_is_not_moved() {
    let record = with(
        &empty(),
        &[(50, 1, BUDEW, Zone::Bench), (51, 1, ABRA, Zone::Hand)],
    )
    .unwrap();
    let placeholder = opponents_active(&record);
    for taken in [
        Taken::Pokemon { card: placeholder },
        Taken::Card { card: placeholder },
    ] {
        let why = move_placed(&record, 0, &taken, Zone::Bench).unwrap_err().message;
        assert_eq!(why, "it stands for the empty Active Spot: put a Pokémon there");
    }
    // A real one from the Bench takes its place, and it is gone.
    let after = move_placed(&record, 0, &Taken::Pokemon { card: 50 }, Zone::Active).unwrap();
    let state = fold(&after, Some(0)).unwrap();
    let them = &state.players[1];
    assert_eq!(state.print_of(opponents_active(&after)), Some(BUDEW));
    assert_eq!(them.bench.len(), 0);
    // And back.
    let back = move_placed(&after, 0, &Taken::Pokemon { card: 50 }, Zone::Bench).unwrap();
    let state = fold(&back, Some(0)).unwrap();
    assert_eq!(state.print_of(opponents_active(&back)), Some(PLACEHOLDER));
}

#[test]
fn a_move_keeps_what_the_board_says_of_the_turn_but_a_card_that_left_the_discard_pile() {
    let record = saying(this(PLAYED_JANINE), this(OUT_RIOLU));
    let moved = |card: Id, to: Zone| {
        let after = move_placed(&record, 0, &Taken::Card { card }, to).unwrap();
        after.nodes[0].action.kind.clone()
    };
    assert_eq!(moved(110, Zone::Discard), record.nodes[0].action.kind);
    // The Pokémon Knocked Out isn't in the discard pile any more: which one it was isn't said.
    assert_eq!(
        moved(OUT_RIOLU, Zone::Hand),
        saying(this(PLAYED_JANINE), YES).nodes[0].action.kind
    );
    let game = add_by_hand(&record, Some(0), vec![counters(100, 1)]).unwrap();
    assert_eq!(
        move_placed(&game, 0, &Taken::Card { card: 110 }, Zone::Discard)
            .unwrap_err()
            .message,
        "the placing can't change once something is added after it"
    );
}

/// A deck typed with no decklist: a card moved out of it leaves it, and one moved in is in it.
#[test]
fn a_move_out_of_a_typed_deck_and_into_it_changes_what_it_holds() {
    let game = Session::new_game_from_your_view(cards(), vec![], 1);
    let record = new_board(game.record(), 0).unwrap();
    let record = type_deck(&record, 0, vec![(RIOLU.into(), 2)], Some(20)).unwrap();
    let in_deck = |record: &Record| {
        let state = fold(record, Some(0)).unwrap();
        let deck = &state.players[0].deck;
        let riolu = deck.contents.iter().flatten().find(|(p, _)| p == RIOLU);
        (deck.count, deck.top.len(), riolu.map_or(0, |(_, n)| *n))
    };
    let riolu = Taken::Deck {
        player: 0,
        print: Some(RIOLU.into()),
    };
    let record = move_placed(&record, 0, &riolu, Zone::Hand).unwrap();
    assert_eq!(in_deck(&record), (19, 0, 1));
    let state = fold(&record, Some(0)).unwrap();
    let card = state.players[0].hand[0];
    let top = move_placed(&record, 0, &Taken::Card { card }, Zone::DeckTop).unwrap();
    assert_eq!(in_deck(&top), (19, 1, 1));
    // Its size counts the one on top.
    let typed = type_deck(&top, 0, vec![(RIOLU.into(), 1)], Some(20)).unwrap();
    assert_eq!(in_deck(&typed), (19, 1, 1));
    let back = move_placed(&record, 0, &Taken::Card { card }, Zone::Deck).unwrap();
    assert_eq!(in_deck(&back), (20, 0, 2));
}

/// A name given on the board itself is about what is there: it stays while the board changes, and a
/// Prize card named isn't one the player has seen.
#[test]
fn a_board_with_an_unknown_card_named_on_it_can_still_change() {
    let mut placed = placed_cards(&board(), 0).unwrap();
    placed.push(Placed::new(200, 1, None, Zone::Hand));
    let record = place_cards(&board(), 0, placed).unwrap();
    let state = fold(&record, Some(0)).unwrap();
    let prize = state.players[0].prizes[0];
    let named = name_card(&record, Some(0), &[prize], &FEZANDIPITI_EX.to_string()).unwrap();
    let named = name_card(&named, Some(0), &[200], &BUDEW.to_string()).unwrap();
    let knows = |record: &Record| {
        let known = crate::game::knowledge(record, Some(0), 0).unwrap();
        let of = |id| known.players[0].prizes.iter().find(|c| c.id == id);
        of(prize).and_then(|c| c.card.clone())
    };
    let more = [
        with(&named, &[(300, 0, ABRA, Zone::Bench)]).unwrap(),
        changed(&named, &[counters(100, 1)]),
        move_placed(&named, 0, &Taken::Card { card: 106 }, Zone::Discard).unwrap(),
    ];
    for after in more {
        let state = fold(&after, Some(0)).unwrap();
        assert_eq!(state.print_of(prize), Some(FEZANDIPITI_EX));
        assert_eq!(state.print_of(200), Some(BUDEW));
        assert_eq!(knows(&after), None, "nobody saw that Prize card");
    }
    // The deck holds one Fezandipiti ex: it can't be on the Bench too.
    let why = with(&named, &[(300, 0, FEZANDIPITI_EX, Zone::Bench)]).unwrap_err();
    assert!(why.contains("a Prize card here was named that card"), "{why}");
    // Off the board, its name is gone with it.
    let mut placed = placed_cards(&named, 0).unwrap();
    placed.retain(|p| p.id != prize);
    let off = place_cards(&named, 0, placed).unwrap();
    assert!(with(&off, &[(300, 0, FEZANDIPITI_EX, Zone::Bench)]).is_ok());
}

/// The Checkup rule (rulebook, Paralyzed): it ends after its owner's next turn. One set up before your turn
/// ends with that turn, and the opponent's lasts until the end of theirs.
#[test]
fn paralysis_set_up_on_a_board_ends_as_any_does() {
    use crate::game::queries::paralysis_ends;
    let board = board();
    let theirs = opponents_active(&board);
    let on = |mon| condition(mon, Some(ConditionKind::Paralyzed), None);
    let state = fold(&changed(&board, &[on(100), on(theirs)]), Some(0)).unwrap();
    assert_eq!(paralysis_ends(&state, 100), Some(state.turn));
    assert_eq!(paralysis_ends(&state, theirs), Some(state.turn + 1));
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

/// Ends your turn and the opponent's, by the first answer to everything: your next turn's commands.
fn at_your_next_turn(record: &Record) -> Session<'static> {
    let mut s = Session::at(cards(), record.clone(), Some(0), Some(1), 1).unwrap();
    s.submit(Command::EndTurn).unwrap();
    while s.pause() != &Pause::Commands(0) {
        s.roll().unwrap();
    }
    s
}

#[test]
fn unless_the_board_says_so_none_of_yours_was_knocked_out_and_the_opponents_is_not_known() {
    let record = board();
    let mut s = at_end(&record);
    assert_eq!(knocked_out_last_turn(s.state(), 0), Some(false));
    assert_eq!(knocked_out_last_turn(s.state(), 1), None);
    let hassel = Command::PlayCard {
        card: in_hand(&s, HASSEL)[0],
    };
    assert_eq!(verdict(&s, hassel.clone()), Err(Reason::ConditionNotMet));
    assert_eq!(s.submit(hassel.clone()), Err(Reason::ConditionNotMet));
    let s = at_your_next_turn(&record);
    assert_eq!(knocked_out_last_turn(s.state(), 0), Some(false));
    assert_eq!(verdict(&s, hassel), Err(Reason::ConditionNotMet));
    assert_eq!(s.unstated(), []);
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
    // Hassel and Fezandipiti ex ask about a Knock Out, which the board answers.
    assert_eq!(named(&empty()), []);
    let mega_brave = may_have_used(&cards().of_print(MEGA_LUCARIO_EX).unwrap().id, 0, "Mega Brave");
    assert_eq!(named(&board()), std::slice::from_ref(&mega_brave));
    let budew = with(&board(), &[(200, 1, BUDEW, Zone::Active)]).unwrap();
    let itchy_pollen = may_have_used(BUDEW, 1, "Itchy Pollen");
    assert_eq!(named(&budew), sorted(vec![itchy_pollen.clone(), mega_brave]));
    // Mega Brave stops only the Pokémon that stayed Active: not after a switch.
    let benched = Taken::Pokemon { card: 105 };
    let switched = move_by_hand(&budew, Some(0), &benched, Zone::Active).unwrap();
    assert_eq!(named(&switched), [itchy_pollen]);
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

/// No card file's text asks about the last turn, or the Supporter played, where `conditions_asked` doesn't look.
#[test]
fn every_card_file_that_asks_what_a_board_may_not_state_says_so() {
    let mut wrong = Vec::new();
    let asks = |text: String| ["KnockedOutLastTurn", "SupporterPlayed"].map(|word| text.contains(word));
    for def in crate::cards::defs() {
        let written = asks(format!("{:?}", def.effect));
        let card = cards().of_print(def.print);
        let asked = card.map(|card| asks(format!("{:?}", super::unstated::asked_by(card))));
        if asked.is_some_and(|asked| written != asked) {
            wrong.push(format!("{}: written {written:?}, asked {asked:?}", def.print));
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

// ---- a Supporter already played, and Knocked Out last turn ----

const CROBAT: [&str; 3] = ["SFA-27", "SFA-28", "SFA-29"]; // "if you played Janine's Secret Art from your hand this turn"
const JANINE: &str = "PRE-112";
const ARCHER: &str = "ASC-201"; // "only if any of your Team Rocket's Pokémon were Knocked Out during …"
const MIMIKYU: &str = "ASC-97"; // Team Rocket's Mimikyu
const PLAYED_JANINE: Id = 120;
const PLAYED_HASSEL: Id = 121;
const OUT_MIMIKYU: Id = 122;
const OUT_RIOLU: Id = 123;

/// Crobat Active, Riolu and Fezandipiti ex Benched, two Supporters, two Pokémon and an Energy in the discard
/// pile, and Team Rocket's Archer and Janine's Secret Art in the hand.
fn asking_board() -> Record {
    let list = [
        (CROBAT[0], 1),
        (CROBAT[1], 1),
        (CROBAT[2], 1),
        (JANINE, 2),
        (ARCHER, 1),
        (HASSEL, 1),
        (FEZANDIPITI_EX, 1),
        (MIMIKYU, 1),
        (RIOLU, 2),
        (FIGHTING, 49),
    ];
    let list: Contents = list.map(|(print, n)| (print.to_string(), n)).to_vec();
    let game = Session::new_game_from_your_view(cards(), list, 1);
    let on = 100;
    with(
        &new_board(game.record(), 0).unwrap(),
        &[
            (on, 0, CROBAT[0], Zone::Active),
            (101, 0, CROBAT[1], Zone::Stack { on }),
            (102, 0, CROBAT[2], Zone::Stack { on }),
            (103, 0, RIOLU, Zone::Bench),
            (110, 0, ARCHER, Zone::Hand),
            (111, 0, JANINE, Zone::Hand),
            (104, 0, FEZANDIPITI_EX, Zone::Bench),
            (PLAYED_JANINE, 0, JANINE, Zone::Discard),
            (PLAYED_HASSEL, 0, HASSEL, Zone::Discard),
            (OUT_MIMIKYU, 0, MIMIKYU, Zone::Discard),
            (OUT_RIOLU, 0, RIOLU, Zone::Discard),
            (124, 0, FIGHTING, Zone::Discard),
        ],
    )
    .unwrap()
}

const YES: Option<Happened> = Some(Happened { card: None });

fn this(card: Id) -> Option<Happened> {
    Some(Happened { card: Some(card) })
}

fn saying(supporter_played: Option<Happened>, knocked_out: Option<Happened>) -> Record {
    let facts = BoardFacts {
        supporter_played,
        knocked_out,
        ..BoardFacts::default()
    };
    state_facts(&asking_board(), 0, facts).unwrap()
}

/// Whether the Supporter played is Janine's Secret Art, as the player's texts ask it.
fn janine(s: &Session, player: u8) -> Option<bool> {
    supporter_played_that(s.state(), cards(), player, |c| c.name == "Janine's Secret Art")
}

fn team_rockets(s: &Session, player: u8, how: KnockedOutHow) -> Option<bool> {
    let is = |c: &crate::card_data::Card| c.name.starts_with("Team Rocket's");
    knocked_out_last_turn_that(s.state(), cards(), player, how, Some(&is))
}

/// Whether any was Knocked Out by damage from an attack.
fn by_attack(s: &Session, player: u8) -> Option<bool> {
    knocked_out_last_turn_that(s.state(), cards(), player, KnockedOutHow::ByAttackDamage, None)
}

#[test]
fn a_supporter_already_played_answers_what_is_asked_of_it_and_which_only_when_picked() {
    let mut wrong = Vec::new();
    for (said, played, is_janine) in [
        (None, false, Some(false)),
        (YES, true, None),
        (this(PLAYED_JANINE), true, Some(true)),
        (this(PLAYED_HASSEL), true, Some(false)),
    ] {
        let s = at_end(&saying(said, None));
        let got = (supporter_played_this_turn(s.state(), cards(), 0), janine(&s, 0));
        if got != (played, is_janine) {
            wrong.push(format!("{said:?}: {got:?}"));
        }
        // It is your turn's: the opponent played none.
        if (supporter_played_this_turn(s.state(), cards(), 1), janine(&s, 1)) != (false, Some(false)) {
            wrong.push(format!("{said:?}: the opponent's"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_knock_out_last_turn_answers_what_is_asked_of_it_and_which_only_when_picked() {
    let mut wrong = Vec::new();
    for (said, happened, is_team_rockets) in [
        (None, false, Some(false)),
        (YES, true, None),
        (this(OUT_MIMIKYU), true, Some(true)),
        (this(OUT_RIOLU), true, Some(false)),
    ] {
        let s = at_end(&saying(None, said));
        let state = s.state();
        let any = [knocked_out_last_turn(state, 0), by_attack(&s, 0)];
        if any != [Some(happened); 2] {
            wrong.push(format!("{said:?}, of any Pokémon: {any:?}"));
        }
        for how in [KnockedOutHow::InAnyWay, KnockedOutHow::ByAttackDamage] {
            let got = team_rockets(&s, 0, how);
            if got != is_team_rockets {
                wrong.push(format!("{said:?}, {how:?}: {got:?}, not {is_team_rockets:?}"));
            }
        }
        // Nothing is said of the opponent's Pokémon.
        if knocked_out_last_turn(state, 1).is_some() || by_attack(&s, 1).is_some() {
            wrong.push(format!("{said:?}: the opponent's"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// "If they played a Supporter card from their hand this turn" (Community Center) doesn't ask which, and nor does
/// one of any Pokémon: a plain Yes answers both, as a picked card does.
#[test]
fn a_filter_that_asks_no_more_than_the_board_says_is_answered_by_a_plain_yes() {
    use crate::cards::dsl::{
        any_card, knocked_out_during_opponents_last_turn_of, pokemon, supporter, you_played_this_turn,
    };
    let mut wrong = Vec::new();
    for (supporter_played, knocked_out) in every_pair() {
        let s = at_end(&saying(supporter_played, knocked_out));
        for (condition, happened) in [
            (you_played_this_turn(supporter()), supporter_played),
            (you_played_this_turn(any_card()), supporter_played),
            (knocked_out_during_opponents_last_turn_of(pokemon()), knocked_out),
            (knocked_out_during_opponents_last_turn_of(any_card()), knocked_out),
        ] {
            let got = (
                condition.holds(&s, 0, 100),
                condition.not_stated(s.state(), cards(), 0),
            );
            if got != (happened.is_some(), None) {
                wrong.push(format!("{condition:?} with {happened:?}: {got:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Every pair of answers, by the four each has.
fn every_pair() -> Vec<(Option<Happened>, Option<Happened>)> {
    let supporters = [None, YES, this(PLAYED_JANINE), this(PLAYED_HASSEL)];
    let knock_outs = [None, YES, this(OUT_MIMIKYU), this(OUT_RIOLU)];
    let pairs = supporters.iter().map(|&s| knock_outs.map(|k| (s, k)));
    pairs.flatten().collect()
}

/// What each text may do, by the two answers: worked out from the texts.
#[test]
fn each_text_is_usable_refused_or_not_stated_as_the_board_says() {
    let mut wrong = Vec::new();
    for (supporter, knocked_out) in every_pair() {
        let s = at_end(&saying(supporter, knocked_out));
        let play = |print: &str| Command::PlayCard {
            card: in_hand(&s, print)[0],
        };
        let one_a_turn = |otherwise: Result<(), Reason>| match supporter {
            Some(_) => Err(Reason::SupporterAlreadyPlayed),
            None => otherwise,
        };
        let which = |happened: Option<Happened>, fits: Id| match happened {
            None => Err(Reason::ConditionNotMet),
            Some(Happened { card: None }) => Err(Reason::NotStated),
            Some(Happened { card: Some(card) }) if card == fits => Ok(()),
            Some(_) => Err(Reason::ConditionNotMet),
        };
        let any = match knocked_out {
            Some(_) => Ok(()),
            None => Err(Reason::ConditionNotMet),
        };
        for (what, command, expected) in [
            ("Janine's Secret Art", play(JANINE), one_a_turn(Ok(()))),
            (
                "Team Rocket's Archer",
                play(ARCHER),
                one_a_turn(which(knocked_out, OUT_MIMIKYU)),
            ),
            // A plain Yes is enough for a text that asks of any of your Pokémon.
            ("Flip the Script", Command::UseAbility { pokemon: 104 }, any),
            (
                "Shadowy Envoy",
                Command::UseAbility { pokemon: 100 },
                which(supporter, PLAYED_JANINE),
            ),
        ] {
            let got = verdict(&s, command.clone());
            if got != expected || s.clone().submit(command).err() != expected.err() {
                wrong.push(format!(
                    "{what} with {supporter:?}, {knocked_out:?}: {got:?}, not {expected:?}"
                ));
            }
        }
        let mut named: Vec<_> = s
            .unstated()
            .into_iter()
            .map(|u| (u.card, u.part, u.fact))
            .collect();
        named.sort_by_key(|(card, ..)| card.clone());
        let mut expected = Vec::new();
        if knocked_out == YES {
            expected.push((ARCHER.to_string(), None, UnstatedFact::WhichKnockedOut));
        }
        if supporter == YES {
            let part = Some("Shadowy Envoy".to_string());
            expected.push((CROBAT[2].to_string(), part, UnstatedFact::WhichSupporterPlayed));
        }
        named.retain(|(.., fact)| *fact != UnstatedFact::AttackUsedLastTurn);
        if named != expected {
            wrong.push(format!(
                "{supporter:?}, {knocked_out:?} names {named:?}, not {expected:?}"
            ));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Everything else the queries say, and every command that isn't a text that asks, is as with No and No.
#[test]
fn no_other_fact_of_the_turn_changes() {
    let facts = |s: &Session| {
        let state = s.state();
        let of_players = [0, 1].map(|p| {
            (
                energy_attached_this_turn(state, p),
                stadium_played_this_turn(state, cards(), p),
                retreated_this_turn(state, p),
                has_seen_deck(state, p, state.turn),
                crate::game::queries::prizes_remaining(state, p),
                s.lockouts(p),
            )
        });
        let of_pokemon = [100, 103].map(|id| (entered_play_turn(state, id), last_evolved_turn(state, id)));
        let attacks = s.unstated().into_iter();
        let attacks: Vec<_> = attacks
            .filter(|u| u.fact == UnstatedFact::AttackUsedLastTurn)
            .collect();
        let asks = |c: &Command| matches!(c, Command::PlayCard { .. } | Command::UseAbility { .. });
        let mut commands = s.legal_commands();
        commands.retain(|(c, _)| !asks(c));
        let table = (
            state.turn,
            state.players.clone(),
            state.stadium.clone(),
            state.cards.clone(),
        );
        let lasting = super::continuous::lasting_held(s).len();
        let used = abilities_used_this_turn(state);
        format!("{of_players:?} {of_pokemon:?} {attacks:?} {commands:?} {table:?} {lasting} {used:?}")
    };
    let plain = facts(&at_end(&asking_board()));
    let mut wrong = Vec::new();
    for (supporter, knocked_out) in every_pair() {
        if facts(&at_end(&saying(supporter, knocked_out))) != plain {
            wrong.push(format!("{supporter:?}, {knocked_out:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn both_are_over_by_your_next_turn() {
    let s = at_your_next_turn(&saying(this(PLAYED_JANINE), this(OUT_MIMIKYU)));
    assert!(!supporter_played_this_turn(s.state(), cards(), 0));
    assert_eq!(janine(&s, 0), Some(false));
    assert_eq!(knocked_out_last_turn(s.state(), 0), Some(false));
    assert_eq!(team_rockets(&s, 0, KnockedOutHow::InAnyWay), Some(false));
}

/// The card may leave the discard pile, into the deck too: it is still the one it was.
#[test]
fn a_picked_card_moved_away_later_is_still_the_one() {
    let mut record = saying(this(PLAYED_JANINE), this(OUT_MIMIKYU));
    for (card, to) in [(PLAYED_JANINE, Zone::Deck), (OUT_MIMIKYU, Zone::Hand)] {
        let end = record.nodes.len() - 1;
        record = move_by_hand(&record, Some(end), &Taken::Card { card }, to).unwrap();
    }
    let s = at_end(&record);
    assert_eq!(janine(&s, 0), Some(true));
    assert_eq!(team_rockets(&s, 0, KnockedOutHow::InAnyWay), Some(true));
}

#[test]
fn the_facts_are_part_of_the_placing() {
    let record = saying(this(PLAYED_JANINE), this(OUT_MIMIKYU));
    let facts = |record: &Record| match record.nodes[0].action.kind {
        crate::game::ActionKind::SetUp { facts, .. } => facts,
        _ => unreachable!(),
    };
    let both = facts(&record);
    assert_eq!(Record::from_json(&record.to_json()).unwrap(), record);
    assert_eq!(crate::game::check(&record), []);
    // Placing another card keeps them; taking the picked one off leaves that it happened.
    let more = with(&record, &[(130, 0, FIGHTING, Zone::Hand)]).unwrap();
    assert_eq!(facts(&more), both);
    let mut placed = placed_cards(&record, 0).unwrap();
    placed.retain(|p| p.id != PLAYED_JANINE);
    let without = place_cards(&record, 0, placed).unwrap();
    assert_eq!(
        facts(&without),
        BoardFacts {
            supporter_played: YES,
            ..both
        }
    );
    // A card named has to be in your discard pile, and nothing changes once something was added.
    let in_hand = BoardFacts {
        supporter_played: this(111),
        ..BoardFacts::default()
    };
    assert_eq!(
        state_facts(&record, 0, in_hand).unwrap_err().message,
        "card 111 is not in the discard pile"
    );
    let added = move_by_hand(&record, Some(0), &Taken::Card { card: 124 }, Zone::Hand).unwrap();
    assert_eq!(
        state_facts(&added, 0, both).unwrap_err().message,
        "the placing can't change once something is added after it"
    );
    // A board set up from this one starts afresh.
    assert_eq!(
        facts(&Record {
            nodes: set_up_from(&record, 0, 0).unwrap().nodes.split_off(1),
            ..record
        }),
        BoardFacts::default()
    );
}

// ---- your first turn ----

const FIRST_TURNS: [Option<Going>; 3] = [None, Some(Going::First), Some(Going::Second)];

/// `record`'s board as a later turn (`None`) or the player's first, and nothing else stated.
fn as_first_turn(record: &Record, first_turn: Option<Going>) -> Record {
    let facts = BoardFacts {
        first_turn,
        ..BoardFacts::default()
    };
    state_facts(record, 0, facts).unwrap()
}

#[test]
fn a_board_says_which_turn_of_the_game_it_is_and_keeps_saying_it() {
    let mut wrong = Vec::new();
    for (first_turn, turn, own, first_player) in [
        (None, 3, 2, 0),
        (Some(Going::First), 1, 1, 0),
        (Some(Going::Second), 2, 1, 1),
    ] {
        let record = as_first_turn(&board(), first_turn);
        let loaded = Record::from_json(&record.to_json()).unwrap();
        let more = with(&record, &[(130, 0, FIGHTING, Zone::Hand)]).unwrap();
        for (how, record) in [("stated", &record), ("loaded", &loaded), ("placed on", &more)] {
            assert_eq!(crate::game::check(record), []);
            let state = fold(record, Some(0)).unwrap();
            let got = (
                state.turn,
                state.own_turn_number(0, state.turn),
                state.first_player,
            );
            if got != (turn, Some(own), Some(first_player)) || state.turn_player() != Some(0) {
                wrong.push(format!("{first_turn:?}, {how}: {got:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    // Choosing "a later turn" again is the board as it was, and so is one saved before there was a choice.
    let back = as_first_turn(&as_first_turn(&board(), Some(Going::First)), None);
    assert_eq!(back, board());
    assert!(!board().to_json().contains("firstTurn"));
    // One set up from it is a later turn again.
    let first = as_first_turn(&board(), Some(Going::First));
    let from_it = set_up_from(&first, 0, 0).unwrap();
    assert_eq!(fold(&from_it, Some(1)).unwrap().turn, 3);
}

/// "Going first, the opponent has had no turn": no Pokémon was Knocked Out in it.
#[test]
fn a_knock_out_before_the_games_first_turn_is_refused() {
    let facts = |first_turn| BoardFacts {
        knocked_out: YES,
        first_turn,
        ..BoardFacts::default()
    };
    let refused = state_facts(&asking_board(), 0, facts(Some(Going::First))).unwrap_err();
    assert_eq!(
        refused.message,
        "no Pokémon was Knocked Out last turn: this is the first turn of the game"
    );
    let second = state_facts(&asking_board(), 0, facts(Some(Going::Second))).unwrap();
    let s = at_end(&second);
    assert_eq!(knocked_out_last_turn(s.state(), 0), Some(true));
    // It stands for that turn alone.
    assert_eq!(
        knocked_out_last_turn(at_your_next_turn(&second).state(), 0),
        Some(false)
    );
}

/// The rulebook: the player going first can't attack or play a Supporter on their first turn, and neither player
/// evolves on theirs; but for the texts that say they may.
#[test]
fn the_first_turn_rules_hold_on_a_board_that_is_your_first_turn() {
    const KARRABLAST: &str = "BLK-9"; // "If you have Shelmet in play, this Pokémon can evolve during your first turn"
    const SHELMET: &str = "JTG-12";
    const ESCAVALIER: &str = "BLK-60";
    const CARMINE: &str = "PRE-103"; // "If you go first, you may use this card during your first turn."
    const LILLIES_DETERMINATION: &str = "MEG-119";
    const RARE_CANDY: &str = "MEG-125"; // "You can't use this card during your first turn"
    let list = [
        (RIOLU, 1),
        (ABRA, 1),
        (KADABRA, 1),
        (ALAKAZAM, 1),
        (KARRABLAST, 1),
        (SHELMET, 1),
        (ESCAVALIER, 1),
        (CARMINE, 1),
        (LILLIES_DETERMINATION, 1),
        (RARE_CANDY, 1),
        (FIGHTING, 50),
    ];
    let list: Contents = list.map(|(print, n)| (print.to_string(), n)).to_vec();
    let game = Session::new_game_from_your_view(cards(), list, 1);
    let table = with(
        &new_board(game.record(), 0).unwrap(),
        &[
            (100, 0, RIOLU, Zone::Active),
            (101, 0, FIGHTING, Zone::Attached { on: 100 }),
            (105, 0, FIGHTING, Zone::Attached { on: 100 }),
            (102, 0, ABRA, Zone::Bench),
            (103, 0, KARRABLAST, Zone::Bench),
            (104, 0, SHELMET, Zone::Bench),
            (110, 0, KADABRA, Zone::Hand),
            (111, 0, ALAKAZAM, Zone::Hand),
            (112, 0, ESCAVALIER, Zone::Hand),
            (113, 0, CARMINE, Zone::Hand),
            (114, 0, LILLIES_DETERMINATION, Zone::Hand),
            (115, 0, RARE_CANDY, Zone::Hand),
            (116, 0, FIGHTING, Zone::Hand),
        ],
    )
    .unwrap();
    let evolve = |card, onto| Command::Evolve { card, onto };
    let play = |card| Command::PlayCard { card };
    // For each: whether it may be done on a later turn, on the first going first, and going second.
    let plays = [
        ("a Supporter", play(114), [true, false, true]),
        ("Carmine", play(113), [true, true, true]),
        ("an attack", Command::Attack { attack: 0 }, [true, false, true]),
        ("Kadabra onto Abra", evolve(110, 102), [true, false, false]),
        ("Rare Candy", play(115), [true, false, false]),
        ("Escavalier onto Karrablast", evolve(112, 103), [true, true, true]),
        (
            "an Energy",
            Command::AttachEnergy { card: 116, onto: 100 },
            [true, true, true],
        ),
        ("a retreat", Command::Retreat { to: 102 }, [true, true, true]),
    ];
    let mut wrong = Vec::new();
    for (i, first_turn) in FIRST_TURNS.into_iter().enumerate() {
        let s = at_end(&as_first_turn(&table, first_turn));
        for (what, command, may) in &plays {
            let got = verdict(&s, command.clone());
            let submitted = s.clone().submit(command.clone());
            if got.is_ok() != may[i] || submitted.is_ok() != may[i] {
                wrong.push(format!("{first_turn:?}, {what}: {got:?}, played {submitted:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Going first there was no turn before, so nothing is asked of one. Going second the opponent had theirs, and you
/// had none: only their attack may last.
#[test]
fn a_first_turn_names_only_what_an_earlier_turn_may_have_held() {
    let budew = with(&board(), &[(200, 1, BUDEW, Zone::Active)]).unwrap();
    let mega_brave = may_have_used(&cards().of_print(MEGA_LUCARIO_EX).unwrap().id, 0, "Mega Brave");
    let itchy_pollen = may_have_used(BUDEW, 1, "Itchy Pollen");
    let mut wrong = Vec::new();
    for (first_turn, names, theirs) in [
        (None, vec![itchy_pollen.clone(), mega_brave], None),
        (Some(Going::First), vec![], Some(false)),
        (Some(Going::Second), vec![itchy_pollen], Some(false)),
    ] {
        let s = at_end(&as_first_turn(&budew, first_turn));
        let mut named = s.unstated();
        named.sort_by_key(|u| u.player != 1);
        let asked = [0, 1].map(|player| knocked_out_last_turn(s.state(), player));
        if named != names || asked != [Some(false), theirs] {
            wrong.push(format!("{first_turn:?}: names {named:?}, Knocked Out {asked:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn an_opponent_who_takes_some_of_the_prizes_you_know_in_part_leaves_you_knowing_none() {
    // You know one of their Prize cards and see them take 1 for Abra, not which: it may be the one you
    // knew (as a card that leaves a hand unseen, `docs/game-format.md`, "Projection"). When it is their
    // last, it is the one you knew.
    let record = with(
        &empty(),
        &[
            (100, 0, ABRA, Zone::Active),
            (101, 0, KADABRA, Zone::Bench),
            (200, 1, BUDEW, Zone::Active),
        ],
    )
    .unwrap();
    let mut wrong = Vec::new();
    for (left, forgets) in [(6, true), (1, false)] {
        let s = with_damage(&at_end(&record), 100, 40);
        let mut prizes = s.state().players[1].prizes.clone();
        let known = prizes.remove(0);
        let mut s = with_changes(
            &s,
            vec![
                ChangeKind::NameCard {
                    id: known,
                    card: FIGHTING.into(),
                },
                ChangeKind::Move {
                    cards: prizes.split_off(left - 1),
                    to: crate::game::action::Loc {
                        zone: Zone::Hand,
                        player: Some(1),
                    },
                },
            ],
        );
        s.submit(Command::EndTurn).unwrap();
        s.submit(Command::Attack { attack: 0 }).unwrap();
        let state = s.state();
        let now = (state.players[1].prizes.len(), state.print_of(known).is_none());
        if now != (left - 1, forgets) {
            wrong.push(format!(
                "{left} left: {now:?} (prizes, forgotten), {:?}",
                s.pause()
            ));
        }
        assert_checks(&s);
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

// ---- the opponent's turn ----

/// `record`'s board on the opponent's turn: a later one (`None`), or their first.
fn on_their_turn(record: &Record, first_turn: Option<Going>) -> Record {
    let facts = BoardFacts {
        first_turn,
        opponents_turn: true,
        ..BoardFacts::default()
    };
    state_facts(record, 0, facts).unwrap()
}

/// `table` on the opponent's turn, saved and opened again: they use that attack of their Active Pokémon, a Pokémon of
/// yours that comes up is the first offered, and you draw a Fighting Energy. Your turn after it.
fn after_their_attack(table: &Record, attack: u8) -> Session<'static> {
    let record = Record::from_json(&on_their_turn(table, None).to_json()).unwrap();
    assert_eq!(crate::game::check(&record), []);
    let mut s = Session::at(cards(), record, Some(0), None, 1).unwrap();
    assert_eq!(s.pause(), &Pause::Commands(1));
    s.submit(Command::Attack { attack }).unwrap();
    to_your_turn(s)
}

/// They end their turn with no attack.
fn after_they_end(table: &Record) -> Session<'static> {
    let mut s = Session::at(cards(), on_their_turn(table, None), Some(0), None, 1).unwrap();
    s.submit(Command::EndTurn).unwrap();
    to_your_turn(s)
}

fn to_your_turn(mut s: Session<'static>) -> Session<'static> {
    while s.pause() != &Pause::Commands(0) {
        match s.pause().clone() {
            Pause::Choice(choice) => s.answer(&choice.options[..1]).unwrap(),
            Pause::Chance(_) => {
                let energy = Outcome::Cards(vec![FIGHTING.into()]);
                if s.call(energy).is_err() {
                    s.roll().unwrap();
                }
            }
            other => panic!("{other:?}"),
        }
    }
    s
}

const POKE_PAD: &str = "30C-126";
const YVELTAL: &str = "MEG-88";
const DARKNESS: &str = "MEE-7";

/// A board with nothing placed, of a deck whose cards ask about last turn.
fn asking_deck() -> Record {
    let list = [
        (MIMIKYU, 2),
        (RIOLU, 2),
        (ABRA, 2),
        (FEZANDIPITI_EX, 1),
        (HASSEL, 1),
        (ARCHER, 1),
        (POKE_PAD, 1),
        (FIGHTING, 50),
    ];
    let list: Contents = list.map(|(print, n)| (print.to_string(), n)).to_vec();
    let game = Session::new_game_from_your_view(cards(), list, 1);
    new_board(game.record(), 0).unwrap()
}

#[test]
fn a_board_on_the_opponents_turn_is_theirs_and_your_turn_comes_after() {
    let mut wrong = Vec::new();
    // Their first turn or a later one: the turn, who went first, whose own turn number it is, and yours next.
    for (first_turn, turn, first_player, own, next) in [
        (None, 3, 1, 2, 2),
        (Some(Going::First), 1, 1, 1, 1),
        (Some(Going::Second), 2, 0, 1, 2),
    ] {
        let record = on_their_turn(
            &with(&board(), &[(200, 1, BUDEW, Zone::Active)]).unwrap(),
            first_turn,
        );
        let more = with(&record, &[(130, 0, FIGHTING, Zone::Hand)]).unwrap();
        for (how, record) in [("stated", &record), ("placed on", &more)] {
            let state = fold(record, Some(0)).unwrap();
            let got = (
                state.turn,
                state.first_player,
                state.own_turn_number(1, state.turn),
            );
            if got != (turn, Some(first_player), Some(own)) || state.turn_player() != Some(1) {
                wrong.push(format!("{first_turn:?}, {how}: {got:?}"));
            }
            let mut s = Session::at(cards(), record.clone(), Some(0), None, 1).unwrap();
            // Going first they can't attack (the rulebook).
            let attack = verdict(&s, Command::Attack { attack: 0 });
            if (attack == Err(Reason::FirstTurnGoingFirst)) != (first_turn == Some(Going::First)) {
                wrong.push(format!("{first_turn:?}, {how}: their attack {attack:?}"));
            }
            s.submit(Command::EndTurn).unwrap();
            while s.pause() != &Pause::Commands(0) {
                s.roll().unwrap();
            }
            let state = s.state();
            let evolves = verdict(&s, Command::Evolve { card: 106, onto: 105 }).is_ok();
            let yours = state.own_turn_number(0, state.turn);
            if yours != Some(next) || evolves != (next > 1) {
                wrong.push(format!(
                    "{first_turn:?}, {how}: then your {yours:?}, evolves {evolves}"
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    // Yours again is the board as it was, and one set up from theirs is yours.
    let theirs = on_their_turn(&board(), None);
    assert_eq!(state_facts(&theirs, 0, BoardFacts::default()).unwrap(), board());
    assert!(!board().to_json().contains("opponentsTurn"));
    let from_it = set_up_from(&theirs, 0, 0).unwrap();
    assert_eq!(fold(&from_it, Some(1)).unwrap().turn_player(), Some(0));
}

#[test]
fn on_the_opponents_turn_nothing_of_your_turn_or_the_one_before_is_stated() {
    let mut wrong = Vec::new();
    for (supporter_played, knocked_out) in [(YES, None), (None, YES), (this(PLAYED_HASSEL), None)] {
        let facts = BoardFacts {
            supporter_played,
            knocked_out,
            opponents_turn: true,
            first_turn: None,
        };
        if let Ok(record) = state_facts(&asking_board(), 0, facts) {
            wrong.push(format!("{facts:?} made {:?}", record.nodes[0].action.kind));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Riolu (or `active`) Active with 2 Energy and Abra Benched, against `theirs`; an Item and the cards that ask about
/// last turn in your hand.
fn before_their_attack(active: &str, theirs: &str) -> Record {
    let on = 200;
    with(
        &asking_deck(),
        &[
            (100, 0, active, Zone::Active),
            (101, 0, FIGHTING, Zone::Attached { on: 100 }),
            (102, 0, FIGHTING, Zone::Attached { on: 100 }),
            (103, 0, ABRA, Zone::Bench),
            (104, 0, FEZANDIPITI_EX, Zone::Bench),
            (110, 0, POKE_PAD, Zone::Hand),
            (111, 0, HASSEL, Zone::Hand),
            (112, 0, ARCHER, Zone::Hand),
            (on, 1, theirs, Zone::Active),
            (201, 1, DARKNESS, Zone::Attached { on }),
            (202, 1, DARKNESS, Zone::Attached { on }),
            (203, 1, DARKNESS, Zone::Attached { on }),
        ],
    )
    .unwrap()
}

/// Budew's Itchy Pollen, and Yveltal's Clutch: "During your opponent's next turn, the Defending Pokémon can't
/// retreat." Each holds on your turn after it was used, and then nothing is left to name; not when they only
/// ended their turn.
#[test]
fn what_their_attack_stops_is_stopped_on_your_turn_and_not_named() {
    let pad = Command::PlayCard { card: 110 };
    let retreat = Command::Retreat { to: 103 };
    let mut wrong = Vec::new();
    for (theirs, item, away) in [
        (BUDEW, Err(Reason::ItemsLockedOut), Ok(())),
        (YVELTAL, Ok(()), Err(Reason::RetreatLockedOut)),
    ] {
        let table = before_their_attack(RIOLU, theirs);
        for (how, s, expected) in [
            ("attacked", after_their_attack(&table, 0), (item, away)),
            ("ended their turn", after_they_end(&table), (Ok(()), Ok(()))),
        ] {
            let got = (verdict(&s, pad.clone()), verdict(&s, retreat.clone()));
            // Your own attack on the turn before the board is still not known (Riolu's Accelerating Stab).
            let named: Vec<_> = s.unstated().into_iter().filter(|u| u.player == 1).collect();
            if got != expected || !named.is_empty() {
                wrong.push(format!(
                    "{theirs} {how}: Item and retreat {got:?}, names {named:?}"
                ));
            }
        }
        // On your own turn from the start, the same attack may have been used: named, and not stopped.
        let named = at_end(&table).unstated();
        if !named
            .iter()
            .any(|u| u.player == 1 && u.fact == UnstatedFact::AttackUsedLastTurn)
        {
            wrong.push(format!("{theirs} on your turn: names {named:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Yveltal's Dark Feather does 110 to a Pokémon with 60 or 80 HP. Hassel and Flip the Script ask for any of your
/// Pokémon, Team Rocket's Archer for "any of your Team Rocket's Pokémon".
#[test]
fn a_knock_out_by_their_attack_answers_the_cards_that_ask_which_pokemon_too() {
    let mut wrong = Vec::new();
    for (what, active, attack, expected) in [
        ("Mimikyu out", MIMIKYU, Some(1), [Ok(()), Ok(()), Ok(())]),
        (
            "Riolu out",
            RIOLU,
            Some(1),
            [Ok(()), Ok(()), Err(Reason::ConditionNotMet)],
        ),
        (
            "none out",
            RIOLU,
            Some(0),
            [const { Err(Reason::ConditionNotMet) }; 3],
        ),
        (
            "no attack",
            MIMIKYU,
            None,
            [const { Err(Reason::ConditionNotMet) }; 3],
        ),
    ] {
        let table = before_their_attack(active, YVELTAL);
        let s = match attack {
            Some(attack) => after_their_attack(&table, attack),
            None => after_they_end(&table),
        };
        let got = [
            Command::PlayCard { card: 111 },
            Command::UseAbility { pokemon: 104 },
            Command::PlayCard { card: 112 },
        ]
        .map(|command| verdict(&s, command));
        if got != expected {
            wrong.push(format!("{what}: Hassel, Flip the Script and Archer {got:?}"));
        }
        let named: Vec<_> = s.unstated().into_iter().filter(|u| u.player == 1).collect();
        let asked = s
            .unstated()
            .iter()
            .any(|u| u.fact != UnstatedFact::AttackUsedLastTurn);
        if asked || !named.is_empty() {
            wrong.push(format!("{what}: names {:?}", s.unstated()));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
