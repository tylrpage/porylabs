//! "Set up from here" (#297, `docs/adding-plays.md`, "Set-up boards"): any position of a game → a set-up
//! board with its table. Asked at every node of real Live games and of games the engine played, for every
//! player whose record it is. What is expected is the game's own table, and what the rules let its player see:
//! their prizes only after they looked through their deck, the opponent's hand only where it was shown.

mod common;

use porylabs_solver::game::queries::{
    abilities_used_this_turn, energy_attached_this_turn, entered_play_turn, has_seen_deck,
    knocked_out_last_turn, retreated_this_turn, supporter_played_this_turn,
};
use porylabs_solver::game::record::PLACEHOLDER;
use porylabs_solver::game::state::{Conditions, Pokemon};
use porylabs_solver::game::{
    Id, Player, Record, State, Viewer, check, fold, place_cards, placed_cards, project, set_up_from,
};

fn games() -> Vec<(String, Record)> {
    let cards = common::cards();
    let mut out: Vec<(String, Record)> = ["mlucario-ceruledge", "alakazam-gengar"]
        .map(|name| (name.to_string(), common::solver::import_log(&cards, name)))
        .into();
    for name in [
        "engine-sample",
        "engine-knock-out",
        "engine-conditions",
        "ptcgl-game",
    ] {
        let json = common::read(&format!("tests/fixtures/{name}.json"));
        out.push((name.into(), Record::from_json(&json).unwrap()));
    }
    out
}

fn players(record: &Record) -> Vec<Player> {
    (0..2).filter(|&p| record.viewpoint.includes(p)).collect()
}

type Prints = Vec<Option<String>>;

fn prints(state: &State, ids: &[Id]) -> Prints {
    ids.iter()
        .map(|&id| state.print_of(id).map(String::from))
        .collect()
}

/// A Pokémon in play by its cards, with what is on it.
fn shown(state: &State, pk: &Pokemon) -> (Prints, Prints, u32, Conditions) {
    (
        prints(state, &pk.stack),
        prints(state, &pk.attached),
        pk.counters,
        pk.conditions,
    )
}

/// Everything on one side of the table but the prizes, whose cards are the player's knowledge to say.
fn side(state: &State, player: usize) -> impl PartialEq + std::fmt::Debug + use<> {
    let p = &state.players[player];
    // A hand has no order.
    let mut hand = prints(state, &p.hand);
    hand.sort();
    let known = |pk: &&Pokemon| pk.stack.iter().all(|&id| state.print_of(id).is_some());
    (
        hand,
        prints(state, &p.discard),
        prints(state, &p.lost_zone),
        // An empty Active Spot of the opponent's has the placeholder.
        p.active
            .iter()
            .filter(known)
            .map(|pk| shown(state, pk))
            .filter(|(stack, ..)| stack[0].as_deref() != Some(PLACEHOLDER))
            .collect::<Vec<_>>(),
        p.bench
            .iter()
            .filter(known)
            .map(|pk| shown(state, pk))
            .collect::<Vec<_>>(),
        p.prizes.len(),
    )
}

#[test]
fn every_position_of_a_game_gives_a_board_with_its_table_and_nothing_of_its_turn() {
    let cards = common::cards();
    let mut wrong: Vec<String> = Vec::new();
    let mut asked = 0;
    for (name, record) in games() {
        for player in players(&record) {
            let seen = project(&record, player).unwrap();
            for node in 0..record.nodes.len() {
                asked += 1;
                let mut fail =
                    |what: String| wrong.push(format!("{name}, player {player}, node {node}: {what}"));
                let board = match set_up_from(&record, node, player) {
                    Ok(board) => board,
                    Err(e) => {
                        fail(format!("refused: {}", e.message));
                        continue;
                    }
                };
                let at = record.nodes.len();
                let game = fold(&seen, Some(node)).unwrap();
                let state = fold(&board, Some(at)).unwrap();
                for p in 0..2 {
                    let (is, was) = (format!("{:?}", side(&state, p)), format!("{:?}", side(&game, p)));
                    if is != was {
                        fail(format!("side {p} is {is}, was {was}"));
                    }
                }
                if prints(&state, &state.stadium) != prints(&game, &game.stadium) {
                    fail("another Stadium".into());
                }
                // A player looks at their prizes by looking through their deck, and not before.
                let prizes = prints(&state, &state.players[player as usize].prizes);
                let named = prizes.iter().flatten().count();
                if !has_seen_deck(&game, player, game.turn) && named > 0 {
                    fail(format!("prizes nobody saw are named: {prizes:?}"));
                }
                // Nothing of the game's turns.
                let me = player;
                let used = [
                    energy_attached_this_turn(&state, me),
                    supporter_played_this_turn(&state, &cards, me),
                    retreated_this_turn(&state, me),
                    !abilities_used_this_turn(&state).is_empty(),
                ];
                if used != [false; 4] {
                    fail(format!("used this turn: {used:?}"));
                }
                // The board starts at No for both of what it states, and says nothing of the opponent's.
                let out = [me, 1 - me].map(|p| knocked_out_last_turn(&state, p));
                if out != [Some(false), None] {
                    fail(format!("Knocked Out last turn: {out:?}"));
                }
                let in_play = state.players.iter().flat_map(|p| p.active.iter().chain(&p.bench));
                for pk in in_play {
                    if entered_play_turn(&state, pk.stack[0]).is_none_or(|t| t >= state.turn) {
                        fail(format!("{:?} was just played", state.print_of(pk.stack[0])));
                    }
                }
                if state.turn_player() != Some(me) {
                    fail("not that player's turn".into());
                }
                // The game is as it was, and the board can be placed again as it is.
                if board.nodes[..at] != record.nodes[..] || board.main_line_end() != record.main_line_end() {
                    fail("the game changed".into());
                }
                let placed = placed_cards(&board, at).unwrap();
                if place_cards(&board, at, placed).unwrap() != board {
                    fail("it doesn't read back as it was placed".into());
                }
            }
        }
    }
    assert!(asked > 200, "{asked}");
    let shown: Vec<_> = wrong.iter().take(30).collect();
    assert!(wrong.is_empty(), "{} wrong: {shown:#?}", wrong.len());
}

/// The records name prizes their players hadn't seen: without that the test above would say nothing.
#[test]
fn the_games_name_prizes_their_players_have_not_seen() {
    // The hand-made Live record names none.
    for (name, record) in games().into_iter().filter(|(name, _)| name != "ptcgl-game") {
        let unseen = players(&record).into_iter().any(|player| {
            (0..record.nodes.len()).any(|node| {
                let state = fold(&record, Some(node)).unwrap();
                !has_seen_deck(&state, player, state.turn)
                    && prints(&state, &state.players[player as usize].prizes)
                        .iter()
                        .any(Option::is_some)
            })
        });
        assert!(unseen, "{name}");
    }
}

#[test]
fn the_record_with_a_board_in_it_checks_and_survives_json() {
    for (name, record) in games() {
        let player = players(&record)[0];
        for node in [record.nodes.len() / 2, record.nodes.len() - 1] {
            let board = set_up_from(&record, node, player).unwrap();
            assert_eq!(check(&board), check(&record), "{name}");
            assert_eq!(Record::from_json(&board.to_json()).unwrap(), board, "{name}");
            let new = board.nodes.last().unwrap();
            assert_eq!((new.parent, new.set_up_from), (Some(None), Some(node)));
            // A board from the board: the same table again, on a line of its own.
            let again = set_up_from(&board, record.nodes.len(), player).unwrap();
            let end = again.nodes.len() - 1;
            let table = |node| {
                let state = fold(&again, Some(node)).unwrap();
                format!("{:?}", (side(&state, 0), side(&state, 1)))
            };
            assert_eq!(table(end), table(end - 1), "{name}");
        }
    }
}

#[test]
fn another_players_record_and_a_node_that_is_not_there_are_refused() {
    let (_, record) = games().remove(0);
    let Viewer::Player(you) = record.viewpoint else {
        panic!("a Live import is one player's");
    };
    assert!(set_up_from(&record, 5, 1 - you).is_err());
    assert!(set_up_from(&record, record.nodes.len(), you).is_err());
}
