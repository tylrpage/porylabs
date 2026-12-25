//! The game record format (`docs/game-format.md`): types, fold, consistency check,
//! projection. `mod x;` includes the file `x.rs`; `pub use` re-exports its items here.

pub mod action;
pub mod by_hand;
pub mod fold;
pub mod knowledge;
mod lives;
pub mod naming;
pub mod past;
pub mod project;
pub mod queries;
pub mod record;
pub mod set_up;
pub mod state;

pub use action::{Action, ActionKind, BoardFacts, Change, ChangeKind, Going, Happened, Loc, NewCard, Zone};
pub use by_hand::{Taken, add_by_hand, move_by_hand};
pub use fold::{check, fold};
pub use knowledge::{Knowledge, Viewpoint, knowledge, knowledge_for};
pub use naming::{name_card, unname_card};
pub use project::{as_they_knew_it, project};
pub use record::{Id, Player, Print, Record, RecordError, Viewer};
pub use set_up::{
    Placed, change_placed, move_placed, new_board, place_cards, placed_cards, set_up_from, state_facts,
    type_deck,
};
pub use state::State;
