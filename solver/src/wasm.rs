//! The functions the site calls (through `wasm-bindgen`). Records and results cross as JSON
//! strings, typed on the TS side by the types ts-rs generates (`web/src/game/types/`).
//!
//! `#[wasm_bindgen]` generates the JavaScript glue. A Rust `Err` becomes a thrown JS
//! exception (`JsError`).

use wasm_bindgen::prelude::*;

use crate::game::{self, Record};

fn parse(record: &str) -> Result<Record, JsError> {
    Record::from_json(record).map_err(|e| JsError::new(&e.to_string()))
}

/// The state at `node` (`undefined`: the end of the main line) as JSON.
#[wasm_bindgen]
pub fn fold(record: &str, node: Option<u32>) -> Result<String, JsError> {
    let record = parse(record)?;
    let node = match node {
        Some(n) => Some(n as usize),
        None => record.main_line_end(),
    };
    let state = game::fold(&record, node).map_err(|e| JsError::new(&e.to_string()))?;
    Ok(serde_json::to_string(&state)?)
}

/// What `viewer` knew at `node` (`undefined`: the start), as a `Knowledge` JSON
/// (`docs/replay-viewer.md`, "Knowledge"). `viewer` `undefined`: Both players. One viewer:
/// their opponent's side has the opponent's deck list.
#[wasm_bindgen]
pub fn knowledge(record: &str, node: Option<u32>, viewer: Option<u8>) -> Result<String, JsError> {
    let record = parse(record)?;
    let node = node.map(|n| n as usize);
    let viewpoint = viewer.map_or(game::Viewpoint::Both, game::Viewpoint::Player);
    let err = |e: game::RecordError| JsError::new(&e.to_string());
    let mut known = game::knowledge_for(&record, node, viewpoint).map_err(err)?;
    if let Some(viewer) = viewer {
        let deck = game::knowledge::opponent_deck(&record, node, viewer).map_err(err)?;
        known.players[1 - viewer as usize].opponent_deck = Some(deck);
    }
    Ok(serde_json::to_string(&known)?)
}

/// The Pokémon in play (by bottom card) that used their Ability this turn, in a state from
/// `fold`, as a JSON array.
#[wasm_bindgen]
pub fn abilities_used(state: &str) -> Result<String, JsError> {
    let state: game::State = serde_json::from_str(state)?;
    Ok(serde_json::to_string(&game::queries::abilities_used_this_turn(
        &state,
    ))?)
}

/// Every consistency error in the record (all branches), as a JSON array of `RecordError`.
#[wasm_bindgen]
pub fn check(record: &str) -> Result<String, JsError> {
    let record = parse(record)?;
    Ok(serde_json::to_string(&game::check(&record))?)
}

/// The record with changes made by hand at `node` (`undefined`: the start), as its new last node,
/// as JSON (`game::add_by_hand`). `changes`: a `ChangeKind` array as JSON. Throws, saying why,
/// when they can't be made there or change nothing.
#[wasm_bindgen]
pub fn add_by_hand(record: &str, node: Option<u32>, changes: &str) -> Result<String, JsError> {
    let record = parse(record)?;
    let changes: Vec<game::ChangeKind> = serde_json::from_str(changes)?;
    let added = game::add_by_hand(&record, node.map(|n| n as usize), changes)
        .map_err(|e| JsError::new(&e.message))?;
    Ok(added.to_json())
}

/// Where playing on from `node` (`undefined`: the start) stands after `moves` (a `PlayMove` array as
/// JSON), as a `Played` JSON (`engine::play_on`). `cards`: the card data for every card of the record.
/// Throws when the engine refuses a move.
#[wasm_bindgen]
pub fn play_on(record: &str, node: Option<u32>, moves: &str, cards: &str) -> Result<String, JsError> {
    let record = parse(record)?;
    let moves: Vec<crate::engine::PlayMove> = serde_json::from_str(moves)?;
    let cards = crate::card_data::Cards::from_json(cards).map_err(|e| JsError::new(&e))?;
    let played = crate::engine::play_on(&cards, &record, node.map(|n| n as usize), &moves)
        .map_err(|e| JsError::new(&e))?;
    Ok(serde_json::to_string(&played)?)
}

/// The record with a card, or a whole Pokémon, moved by hand at `node` (`undefined`: the start), as its new
/// last node, as JSON (`game::move_by_hand`). `taken`: a `Taken` as JSON; `to`: a `Zone`. Throws, saying
/// why, when the table can't hold it there.
#[wasm_bindgen]
pub fn move_by_hand(record: &str, node: Option<u32>, taken: &str, to: &str) -> Result<String, JsError> {
    let record = parse(record)?;
    let (taken, to) = (serde_json::from_str(taken)?, serde_json::from_str(to)?);
    let added = game::move_by_hand(&record, node.map(|n| n as usize), &taken, to)
        .map_err(|e| JsError::new(&e.message))?;
    Ok(added.to_json())
}

/// A new board to set up from your decklist (`[print, count][]`), for your turn, as JSON
/// (`game::new_board`): nothing placed but the unknown Prize cards and the opponent's placeholder Pokémon.
/// With an empty decklist the deck is blank cards, to type into (`type_deck`).
/// `cards`: the card data for every card in the decklist.
#[wasm_bindgen]
pub fn new_board(cards: &str, decklist: &str) -> Result<String, JsError> {
    let game = parse(&new_game(cards, decklist)?)?;
    let board = game::new_board(&game, 0).map_err(|e| JsError::new(&e.message))?;
    Ok(board.to_json())
}

/// The record with a board to set up for `player`'s turn, filled with the table at `node` as they knew it, as
/// its new last node, as JSON (`game::set_up_from`). Throws, saying why, when it can't be.
#[wasm_bindgen]
pub fn set_up_from(record: &str, node: u32, player: u8) -> Result<String, JsError> {
    let board =
        game::set_up_from(&parse(record)?, node as usize, player).map_err(|e| JsError::new(&e.message))?;
    Ok(board.to_json())
}

/// The cards placed on the set-up board at node `board`, as a `Placed` JSON array (`game::placed_cards`), or
/// `null` when the node isn't one or something was added after the placing.
#[wasm_bindgen]
pub fn placed_cards(record: &str, board: u32) -> Result<String, JsError> {
    let placed = game::placed_cards(&parse(record)?, board as usize);
    Ok(serde_json::to_string(&placed.ok())?)
}

/// The record with these cards (`Placed[]` as JSON) placed on its set-up board at node `board` and no others, as JSON
/// (`game::place_cards`). Throws, saying why, when the table or a deck can't hold them.
#[wasm_bindgen]
pub fn place_cards(record: &str, board: u32, placed: &str) -> Result<String, JsError> {
    let placed: Vec<game::Placed> = serde_json::from_str(placed)?;
    let board =
        game::place_cards(&parse(record)?, board as usize, placed).map_err(|e| JsError::new(&e.message))?;
    Ok(board.to_json())
}

/// The record with damage counters and Special Conditions changed on the Pokémon of its set-up board at node `board`,
/// as part of the placing (`Change[]` as JSON), as JSON (`game::change_placed`). Throws, saying why, when it can't be.
#[wasm_bindgen]
pub fn change_placed(record: &str, board: u32, changes: &str) -> Result<String, JsError> {
    let changes: Vec<game::ChangeKind> = serde_json::from_str(changes)?;
    let board = game::change_placed(&parse(record)?, board as usize, changes)
        .map_err(|e| JsError::new(&e.message))?;
    Ok(board.to_json())
}

/// The record with a card or a Pokémon (`Taken` as JSON) moved to `to` (a `Zone`) on its set-up board at node `board`,
/// as part of the placing, as JSON (`game::move_placed`). Throws, saying why, when it can't be there.
#[wasm_bindgen]
pub fn move_placed(record: &str, board: u32, taken: &str, to: &str) -> Result<String, JsError> {
    let taken: game::Taken = serde_json::from_str(taken)?;
    let to: game::Zone = serde_json::from_str(to)?;
    let board = game::move_placed(&parse(record)?, board as usize, &taken, to)
        .map_err(|e| JsError::new(&e.message))?;
    Ok(board.to_json())
}

/// The record with the deck of its set-up board at node `board`, started with an empty decklist, typed: `cards`
/// (`[print, count][]`) in it and the rest blank, as JSON (`game::type_deck`). `size` sets how many cards it has;
/// `undefined` leaves that as it was. Throws, saying why, when it can't be.
#[wasm_bindgen]
pub fn type_deck(record: &str, board: u32, cards: &str, size: Option<u32>) -> Result<String, JsError> {
    let cards: game::record::Contents = serde_json::from_str(cards)?;
    let board = game::type_deck(&parse(record)?, board as usize, cards, size)
        .map_err(|e| JsError::new(&e.message))?;
    Ok(board.to_json())
}

/// The record with its set-up board at node `board` stating these facts (`BoardFacts` as JSON) of the turn and the
/// one before, as JSON (`game::state_facts`). Throws, saying why, when it can't.
#[wasm_bindgen]
pub fn state_facts(record: &str, board: u32, facts: &str) -> Result<String, JsError> {
    let facts: game::BoardFacts = serde_json::from_str(facts)?;
    let board =
        game::state_facts(&parse(record)?, board as usize, facts).map_err(|e| JsError::new(&e.message))?;
    Ok(board.to_json())
}

/// What the cards' texts ask at `node` that the record doesn't say, as an `Unstated` JSON array
/// (`engine::Session::unstated`). `cards`: the card data for every card of the record.
#[wasm_bindgen]
pub fn unstated(record: &str, node: Option<u32>, cards: &str) -> Result<String, JsError> {
    let record = parse(record)?;
    let cards = crate::card_data::Cards::from_json(cards).map_err(|e| JsError::new(&e))?;
    let session = crate::engine::Session::at(&cards, record, node.map(|n| n as usize), None, 1)
        .map_err(|e| JsError::new(&e.to_string()))?;
    Ok(serde_json::to_string(&session.unstated())?)
}

/// What stands in the way of analysing the position at `node` for `asker`'s goals, as an `Obstacle` JSON array
/// (`engine::obstacles`). `cards`: the card data for every card of the record.
#[wasm_bindgen]
pub fn obstacles(record: &str, node: Option<u32>, asker: u8, cards: &str) -> Result<String, JsError> {
    let record = parse(record)?;
    let cards = crate::card_data::Cards::from_json(cards).map_err(|e| JsError::new(&e))?;
    let found = crate::engine::obstacles(&cards, &record, node.map(|n| n as usize), asker)
        .map_err(|e| JsError::new(&e.to_string()))?;
    Ok(serde_json::to_string(&found)?)
}

/// An all-seeing record as one player sees it, as JSON.
#[wasm_bindgen]
pub fn project(record: &str, player: u8) -> Result<String, JsError> {
    let record = parse(record)?;
    let projected = game::project(&record, player).map_err(|e| JsError::new(&e.to_string()))?;
    Ok(projected.to_json())
}

/// Node 0 of a new game from your decklist against the passive opponent, as you see it
/// (setup odds start here: `docs/solver.md`, "One flow"). `cards`: the card data for every
/// card in the decklist; `decklist`: `[print, count][]`. Returns the record as JSON.
#[wasm_bindgen]
pub fn new_game(cards: &str, decklist: &str) -> Result<String, JsError> {
    let cards = crate::card_data::Cards::from_json(cards).map_err(|e| JsError::new(&e))?;
    let decklist: game::record::Contents = serde_json::from_str(decklist)?;
    let session = crate::engine::Session::new_game_from_your_view(&cards, decklist, 0);
    Ok(session.record().to_json())
}

/// The odds of reaching a goal from `node` (`undefined`: the start) by `horizon` (a `Horizon`:
/// `thisTurn` or `nextTurn` in a turn, `yourTurn1` or `yourTurn2` in the setup), from what the
/// turn player knew (`docs/solver.md`). `goal`: a `Goal` as JSON; `cards`: the card data
/// (`cards.json`); `going`: a `Going` (`first` or `second`) for a setup horizon on a record
/// that doesn't say who goes first. Returns a `GoalOdds` as JSON.
#[wasm_bindgen]
pub fn odds(
    record: &str,
    node: Option<u32>,
    goal: &str,
    horizon: &str,
    cards: &str,
    going: Option<String>,
) -> Result<String, JsError> {
    let record = parse(record)?;
    let goal: crate::solver::Goal = serde_json::from_str(goal)?;
    let horizon: crate::solver::Horizon = serde_json::from_value(serde_json::Value::String(horizon.into()))?;
    let going = parse_going(going)?;
    let cards = crate::card_data::Cards::from_json(cards).map_err(|e| JsError::new(&e))?;
    let node = node.map(|n| n as usize);
    let speed_ups = crate::solver::SpeedUps::ALL;
    let odds = crate::solver::odds_going_with(&cards, &record, node, &goal, horizon, going, speed_ups)
        .map(|(odds, _)| odds)
        .map_err(|e| JsError::new(&e.to_string()))?;
    Ok(serde_json::to_string(&odds)?)
}

/// A `Going` (`first` or `second`), if given.
fn parse_going(going: Option<String>) -> Result<Option<crate::solver::Going>, JsError> {
    Ok(going
        .map(|g| serde_json::from_value(serde_json::Value::String(g)))
        .transpose()?)
}

#[wasm_bindgen]
extern "C" {
    /// A JS function called with the share of a run finished (`line_tree`'s `on_share`).
    pub type ShareCallback;
    #[wasm_bindgen(method, js_name = call)]
    fn call(this: &ShareCallback, this_arg: &JsValue, share: f64);
}

/// How often `line_tree` reports the share finished, in positions (a few times a second).
const SHARE_EVERY: u64 = 1000;

/// The answer by the line rules (`docs/solver.md`, "Line rules and draw groups"), with its line
/// tree, within `max_positions` positions (`undefined`: no cap) and `max_memory` bytes of WASM
/// memory (`undefined`: no limit; `crate::memory`): an `Attempt` as JSON, the
/// answer, too big, or failed with the report's solver section (`solver/report.rs`). The site's one call a goal. Arguments as
/// for `odds`; `on_share`, if given, is called with the share of the run finished as it goes
/// (`solver/progress.rs`, for the page's estimated time left). `thinning`: a `Thinning`
/// (`all`, `noSearches` or `none`; `undefined`: `all`).
#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn line_tree(
    record: &str,
    node: Option<u32>,
    goal: &str,
    horizon: &str,
    cards: &str,
    going: Option<String>,
    thinning: Option<String>,
    max_positions: Option<f64>,
    max_memory: Option<f64>,
    on_share: Option<ShareCallback>,
) -> Result<String, JsError> {
    let going = parse_going(going)?;
    let thinning: crate::solver::Thinning = match thinning {
        Some(t) => serde_json::from_value(serde_json::Value::String(t))?,
        None => crate::solver::Thinning::All,
    };
    let record = parse(record)?;
    let goal: crate::solver::Goal = serde_json::from_str(goal)?;
    let horizon: crate::solver::Horizon = serde_json::from_value(serde_json::Value::String(horizon.into()))?;
    let cards = crate::card_data::Cards::from_json(cards).map_err(|e| JsError::new(&e))?;
    let question = crate::solver::Question {
        cards: &cards,
        record: &record,
        node: node.map(|n| n as usize),
        goal: &goal,
        horizon,
        going,
        speed_ups: crate::solver::SpeedUps::ALL,
        expand: crate::solver::Expand::SHOWN,
        thinning,
    };
    let cap = max_positions.map_or(u64::MAX, |n| n.max(1.0) as u64);
    let memory = max_memory.map_or(u64::MAX, |n| n.max(0.0) as u64);
    let on_share = |share| {
        if let Some(f) = &on_share {
            f.call(&JsValue::NULL, share)
        }
    };
    let attempt = crate::solver::reported_attempt_within(&question, cap, memory, SHARE_EVERY, &on_share);
    Ok(serde_json::to_string(&attempt)?)
}

#[wasm_bindgen]
extern "C" {
    /// A JS function asked, with the positions searched, whether to stop (`forward_search`).
    pub type StopCallback;
    #[wasm_bindgen(method, js_name = call)]
    fn call(this: &StopCallback, this_arg: &JsValue, positions: f64) -> bool;

    /// A JS function told the odds found so far and the positions searched (`forward_search`).
    pub type FloorCallback;
    #[wasm_bindgen(method, js_name = call)]
    fn call(this: &FloorCallback, this_arg: &JsValue, odds: f64, positions: f64);
}

/// The forward search's answer (`docs/forward-search.md`) to a goal of this turn: a
/// `ForwardResult` as JSON. `stop`, if given, is asked every few hundred positions; true ends
/// the search with the floor found so far (there is no clock in the WASM, so the caller keeps
/// the time). `on_floor`, if given, is told the floor each pass ends with. Other arguments as
/// for `odds`. Only the tool that asks both solvers (`web/scripts/solvers/`) and the Replay
/// page's dev-only solver choice call it until the switch (ADR 0017).
#[wasm_bindgen]
pub fn forward_search(
    record: &str,
    node: Option<u32>,
    goal: &str,
    cards: &str,
    going: Option<String>,
    stop: Option<StopCallback>,
    on_floor: Option<FloorCallback>,
) -> Result<String, JsError> {
    use crate::solver::forward::{Floor, ForwardResult, forward};
    let going = parse_going(going)?;
    let record = parse(record)?;
    let goal: crate::solver::Goal = serde_json::from_str(goal)?;
    let cards = crate::card_data::Cards::from_json(cards).map_err(|e| JsError::new(&e))?;
    let question = crate::solver::Question {
        cards: &cards,
        record: &record,
        node: node.map(|n| n as usize),
        goal: &goal,
        horizon: crate::solver::Horizon::ThisTurn,
        going,
        speed_ups: crate::solver::SpeedUps::ALL,
        expand: crate::solver::Expand::SHOWN,
        thinning: crate::solver::Thinning::None,
    };
    let stop = |positions: u64| {
        stop.as_ref()
            .is_some_and(|f| f.call(&JsValue::NULL, positions as f64))
    };
    let mut on_floor = |floor: &Floor| {
        if let Some(f) = &on_floor {
            f.call(&JsValue::NULL, floor.odds, floor.positions as f64)
        }
    };
    let found = forward(&question, &stop, &mut on_floor).map_err(|e| JsError::new(&e.to_string()))?;
    Ok(serde_json::to_string(&ForwardResult::from(found))?)
}

/// The map of ways' answer (`docs/solver.md`, "The map of ways"), for the map page (`/dev/map`):
/// arguments as for `odds`, with the settings the site's solver takes (`thinning` as for
/// `line_tree`), stopping at `width` (0 to 1; `undefined`: `map::WIDTH`) or `max_positions`
/// (`undefined`: no budget). Returns a `map::MapResult` as JSON (its TS type is generated):
/// the answer, Not answered yet or Too big; any other error is thrown. Only with the `map-page` feature, which
/// every WASM build turns on.
#[cfg(feature = "map-page")]
#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn map_answer(
    record: &str,
    node: Option<u32>,
    goal: &str,
    horizon: &str,
    cards: &str,
    going: Option<String>,
    thinning: Option<String>,
    width: Option<f64>,
    max_positions: Option<f64>,
) -> Result<String, JsError> {
    use crate::solver::map;
    let going = parse_going(going)?;
    let thinning: crate::solver::Thinning = match thinning {
        Some(t) => serde_json::from_value(serde_json::Value::String(t))?,
        None => crate::solver::Thinning::All,
    };
    let record = parse(record)?;
    let goal: crate::solver::Goal = serde_json::from_str(goal)?;
    let horizon: crate::solver::Horizon = serde_json::from_value(serde_json::Value::String(horizon.into()))?;
    let cards = crate::card_data::Cards::from_json(cards).map_err(|e| JsError::new(&e))?;
    let question = crate::solver::Question {
        cards: &cards,
        record: &record,
        node: node.map(|n| n as usize),
        goal: &goal,
        horizon,
        going,
        speed_ups: crate::solver::SpeedUps::ALL,
        expand: crate::solver::Expand::SHOWN,
        thinning,
    };
    let limits = map::Limits {
        width: width.unwrap_or(map::WIDTH),
        max_positions: max_positions.map_or(u64::MAX, |n| n.max(1.0) as u64),
        group_ceilings: true,
    };
    let result = map::MapResult::from_answer(map::map_answer_with(&question, limits))
        .map_err(|e| JsError::new(&e.to_string()))?;
    Ok(serde_json::to_string(&result)?)
}

/// Whether an allocation failed in this module: the WASM ran out of memory, and the call that
/// was running stopped (`crate::memory`). The page reads that run as Too big.
#[wasm_bindgen]
pub fn ran_out_of_memory() -> bool {
    crate::memory::ran_out()
}

/// The line tree from where a line's moves (`Move[]` as JSON) reach, for a chance outcome the
/// tree listed without its line: a `LineStep` as JSON. Other arguments as for `line_tree`
/// (`going` last).
#[wasm_bindgen]
pub fn line_tree_from(
    record: &str,
    node: Option<u32>,
    goal: &str,
    horizon: &str,
    cards: &str,
    moves: &str,
    going: Option<String>,
) -> Result<String, JsError> {
    let going = parse_going(going)?;
    let record = parse(record)?;
    let goal: crate::solver::Goal = serde_json::from_str(goal)?;
    let horizon: crate::solver::Horizon = serde_json::from_value(serde_json::Value::String(horizon.into()))?;
    let cards = crate::card_data::Cards::from_json(cards).map_err(|e| JsError::new(&e))?;
    let moves: Vec<crate::solver::Move> = serde_json::from_str(moves)?;
    let node = node.map(|n| n as usize);
    let step = crate::solver::line_tree_from(
        &cards,
        &record,
        node,
        &goal,
        horizon,
        going,
        &moves,
        crate::solver::Expand::SHOWN,
    )
    .map_err(|e| JsError::new(&e.to_string()))?;
    Ok(serde_json::to_string(&step)?)
}

/// Whether pasted text looks like a PTCG Live log (rather than a record or anything else).
#[wasm_bindgen]
pub fn is_live_log(text: &str) -> bool {
    crate::import::log::looks_like_live_log(text)
}

/// Imports a PTCG Live log (`docs/live-import.md`). `cards`: the card data for every name
/// in the log and the decklist (`cards.json` entries, or the whole file); `input`: an
/// `ImportInput` (decklist, prizes, answers). Returns an `ImportResult` as JSON.
#[wasm_bindgen]
pub fn import_live(log: &str, cards: &str, input: &str) -> Result<String, JsError> {
    let cards = crate::card_data::Cards::from_json(cards).map_err(|e| JsError::new(&e))?;
    let input: crate::import::ImportInput = serde_json::from_str(input)?;
    Ok(serde_json::to_string(&crate::import::import(
        log, &cards, &input,
    ))?)
}

/// What your decklist needs to fit a PTCG Live log (`import::log_needs`). `cards`: the card
/// data for every name in the log. Returns `LogNeed[]` as JSON.
#[wasm_bindgen]
pub fn log_needs(log: &str, cards: &str) -> Result<String, JsError> {
    let cards = crate::card_data::Cards::from_json(cards).map_err(|e| JsError::new(&e))?;
    Ok(serde_json::to_string(&crate::import::log_needs(log, &cards))?)
}

/// The prize question for a Live log import: same arguments as `import_live`. Returns a
/// `PrizeQuestion` as JSON.
#[wasm_bindgen]
pub fn prize_question(log: &str, cards: &str, input: &str) -> Result<String, JsError> {
    let cards = crate::card_data::Cards::from_json(cards).map_err(|e| JsError::new(&e))?;
    let input: crate::import::ImportInput = serde_json::from_str(input)?;
    Ok(serde_json::to_string(&crate::import::prize_question(
        log, &cards, &input,
    ))?)
}

/// The record with one of `cards` (ids as a JSON array: cards nobody can tell apart) named `print` from
/// `node` on, as JSON (`game::name_card`): no node is added. Throws, saying why, when it can't be that card.
#[wasm_bindgen]
pub fn name_card(record: &str, node: Option<u32>, cards: &str, print: &str) -> Result<String, JsError> {
    let record = parse(record)?;
    let cards: Vec<game::Id> = serde_json::from_str(cards)?;
    let named = game::name_card(&record, node.map(|n| n as usize), &cards, &print.to_string())
        .map_err(|e| JsError::new(&e.message))?;
    Ok(named.to_json())
}

/// The record without the last name given at `node`, as JSON (`game::unname_card`). Throws, saying why.
#[wasm_bindgen]
pub fn unname_card(record: &str, node: u32) -> Result<String, JsError> {
    let record = parse(record)?;
    let out = game::unname_card(&record, node as usize).map_err(|e| JsError::new(&e.message))?;
    Ok(out.to_json())
}
