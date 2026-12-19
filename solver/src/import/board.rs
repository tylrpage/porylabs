//! Whether two answers to a question can be told apart at any node you could analyse
//! (`docs/live-import.md`, "No question whose answer changes nothing"): the boards of both
//! runs, from the question's node to the end of its turn on your turn, or only at the end
//! of the turn on the opponent's, compared with identical copies counted as one.

use std::sync::Arc;

use crate::game::action::ActionKind;
use crate::game::fold::apply_action;
use crate::game::queries;
use crate::game::record::{Id, Start};
use crate::game::state::{Pokemon, State};

use super::build::Run;
use super::log::YOU;

/// The boards of `run` you could analyse that the question at `node` can change, or `None`
/// when the run doesn't fold.
pub fn analysable(run: &Run, node: usize) -> Option<Vec<String>> {
    let mut state = State::new_game(&Start {
        players: run.start.clone(),
    });
    for (i, action) in run.actions.iter().enumerate().take(node) {
        apply_action(&mut state, i, &Arc::new(action.clone())).ok()?;
    }
    let mut boards = Vec::new();
    let mut yours = None;
    for (i, action) in run.actions.iter().enumerate().skip(node) {
        if i > node && matches!(action.kind, ActionKind::StartTurn { .. }) {
            break;
        }
        apply_action(&mut state, i, &Arc::new(action.clone())).ok()?;
        let you = *yours.get_or_insert(state.turn_player() == Some(YOU));
        if you {
            boards.push(board(&state, true));
        } else {
            // Only the end of their turn, without its marks: they're gone by your turn.
            boards = vec![board(&state, false)];
        }
    }
    Some(boards)
}

/// Whether `alt` shows the same boards as `run` wherever the question at `node` matters.
pub fn same(run_boards: &Option<Vec<String>>, alt: &Run, node: usize) -> bool {
    run_boards.is_some() && *run_boards == analysable(alt, node)
}

/// The board as you see it, with cards by print and identical copies interchangeable: each
/// zone's cards sorted where order means nothing, Pokémon by what they hold and, with
/// `this_turn`, the marks this turn leaves on them.
fn board(state: &State, this_turn: bool) -> String {
    let print = |id: &Id| state.print_of(*id).unwrap_or("?").to_string();
    let prints = |ids: &[Id]| ids.iter().map(print).collect::<Vec<_>>();
    let sorted = |ids: &[Id]| {
        let mut v = prints(ids);
        v.sort();
        v
    };
    let used = if this_turn {
        queries::abilities_used_this_turn(state)
    } else {
        Vec::new()
    };
    let pokemon = |pk: &Pokemon| {
        let bottom = pk.stack[0];
        format!(
            "{:?}|{:?}|{}|{:?}|{}|{}|{:?}|{:?}",
            prints(&pk.stack),
            sorted(&pk.attached),
            pk.counters,
            pk.conditions,
            pk.face_down,
            used.contains(&bottom),
            queries::play_turns(state, bottom),
            queries::paralysis_ends(state, bottom),
        )
    };
    let side = |p: usize| {
        let s = &state.players[p];
        let mut bench: Vec<_> = s.bench.iter().map(pokemon).collect();
        bench.sort();
        format!(
            "deck {:?} {} {:?} {:?} {:?}; hand {:?}; active {:?}; bench {:?}; discard {:?}; prizes {:?}; lost {:?}; pending {:?}; {}",
            prints(&s.deck.top),
            s.deck.count,
            s.deck.contents,
            prints(&s.deck.bottom),
            s.deck.bottom_groups,
            sorted(&s.hand),
            s.active.as_ref().map(pokemon),
            bench,
            prints(&s.discard),
            sorted(&s.prizes),
            sorted(&s.lost_zone),
            sorted(&s.pending),
            s.mulligans,
        )
    };
    format!(
        "{} {:?} {:?} {:?}\n{}\n{}",
        state.turn,
        state.phase,
        state.result,
        prints(&state.stadium),
        side(0),
        side(1)
    )
}
