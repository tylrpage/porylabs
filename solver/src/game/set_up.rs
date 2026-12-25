//! A board set up for a question (`docs/adding-plays.md`, "Set-up boards"): a new game whose first
//! action, `setUp`, places every card. The placing is that action's changes and nothing else, so it can
//! be read back and changed. The page takes off what was added after it first. One set up from a position of a game is the
//! same new game, on a line of its own from the start of that record, so its history says the same.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::action::{
    Action, ActionKind, BoardFacts, Change, ChangeKind, ConditionKind, Going, Loc, NewCard, Note, Zone,
};
use super::by_hand::{Taken, add_by_hand, move_by_hand};
use super::fold::fold;
use super::knowledge::knowledge;
use super::naming::name_card;
use super::project::project;
use super::record::{
    BLANK, Contents, Id, Node, PLACEHOLDER, Player, Print, Record, RecordError, Source, Start, StartDeck,
};
use super::state::{Pokemon, State};

/// How many Prize cards a player starts with.
const PRIZES: usize = 6;

/// The most cards a deck has, and how many a player's side comes to until they say how many are in the deck.
const DECK: u32 = 60;

/// One card placed on a set-up board.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Placed {
    /// Its number among the placed cards, which the cards on it name (`to`).
    pub id: Id,
    /// Whose card.
    pub player: Player,
    /// Left out: not known which card (a Prize card, or one in a hand).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub card: Option<Print>,
    /// Where it is. A card on a Pokémon names the Pokémon's bottom card.
    pub to: Zone,
    /// On a Pokémon's bottom card: the damage counters on it.
    #[serde(default, skip_serializing_if = "is_zero")]
    #[ts(as = "Option<u32>", optional)]
    pub counters: u32,
    /// On an Active Pokémon's bottom card: its Special Conditions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<ConditionKind>>", optional)]
    pub conditions: Vec<ConditionKind>,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

impl Placed {
    /// A card with no damage or Special Conditions on it.
    pub fn new(id: Id, player: Player, card: Option<Print>, to: Zone) -> Placed {
        Placed {
            id,
            player,
            card,
            to,
            counters: 0,
            conditions: Vec::new(),
        }
    }

    /// It gets the damage and Special Conditions that are on `pk`, and no others.
    fn put_on(&mut self, pk: &Pokemon) {
        let conditions = &pk.conditions;
        self.counters = pk.counters;
        self.conditions = conditions
            .rotation
            .into_iter()
            .chain(conditions.poisoned.then_some(ConditionKind::Poisoned))
            .chain(conditions.burned.then_some(ConditionKind::Burned))
            .collect();
    }

    /// Whether it is the made-up Pokémon in the Active Spot of `player`.
    fn is_placeholder_of(&self, player: Player) -> bool {
        self.card.as_deref() == Some(PLACEHOLDER) && self.player == player
    }
}

/// A board of `player`'s with nothing on it yet, on their turn, as a node of its own from the start, with the
/// decks `start`.
fn empty(
    player: Player,
    start: Arc<Start>,
    parent: Option<Option<usize>>,
    set_up_from: Option<usize>,
) -> Node {
    Node {
        parent,
        set_up_from,
        starts_play: false,
        label: None,
        called: false,
        action: Arc::new(Action {
            kind: ActionKind::SetUp {
                player,
                facts: BoardFacts::default(),
                start: Some(start),
            },
            changes: Vec::new(),
            note: Note::default(),
        }),
    }
}

/// `game`, a new game with nothing played, as a board of `player`'s to set up, on their turn: nothing placed but 6
/// unknown Prize cards for each player and the placeholder Pokémon in the other player's Active Spot. With an
/// empty decklist, `player`'s deck is typed (`type_deck`).
pub fn new_board(game: &Record, player: Player) -> Result<Record, RecordError> {
    if !game.nodes.is_empty() {
        return Err(RecordError::record("a board is set up from a new game"));
    }
    let mut record = game.clone();
    let mut start = record.start.clone();
    let mine = player as usize;
    if start.players[mine].deck.count == 0 {
        // No decklist: a deck of blank cards, to type the cards that matter into. The board's alone.
        record.players[mine].decklist = None;
        record.start.players[mine].deck = StartDeck::unknown(DECK);
        start.players[mine].deck = StartDeck {
            typed: true,
            fills: true,
            ..StartDeck::of(vec![(BLANK.into(), DECK)])
        };
    }
    record.source = Source::Manual;
    record.nodes.push(empty(player, Arc::new(start), None, None));
    let prizes = [player, 1 - player].into_iter().flat_map(|p| [p; PRIZES]);
    let placed = prizes
        .zip(1..)
        .map(|(player, id)| Placed::new(id, player, None, Zone::Prizes));
    place_cards(&record, 0, placed.collect())
}

/// `record` with a board to set up for `player`'s turn, filled with the table at `node` as `player` knew it
/// there, as its new last node. The board is a line of its own from the start and no node there was
/// changes. Its decks start as the ones of `node`'s line did. What the turn had used, and everything else the game's history says, stays with the game, and so
/// does the place of a card known to be on the top or the bottom of a deck: it is in the deck. A Pokémon
/// face down to `player` (in the setup) isn't placed.
pub fn set_up_from(record: &Record, node: usize, player: Player) -> Result<Record, RecordError> {
    let state = fold(&project(record, player)?, Some(node))?;
    let known = knowledge(record, Some(node), player)?;
    if state.players.iter().any(|p| !p.pending.is_empty()) {
        return Err(RecordError::record("a card is still being played there"));
    }
    let mut placed = on_the_table(&state);
    // Where a card in the deck is stays with the game.
    placed.retain(|p| !matches!(p.to, Zone::DeckTop | Zone::DeckBottom));
    let prizes = known.players.iter().flat_map(|side| &side.prizes);
    let prizes: BTreeMap<Id, &Option<Print>> = prizes.map(|p| (p.id, &p.card)).collect();
    let numbers: BTreeMap<Id, Id> = placed.iter().map(|p| p.id).zip(record.next_card_id()..).collect();
    for card in &mut placed {
        if let Some(print) = prizes.get(&card.id) {
            card.card = (*print).clone();
        }
        card.id = numbers[&card.id];
        if let Zone::Stack { on } | Zone::Attached { on } = &mut card.to {
            *on = numbers[on];
        }
    }
    let mut out = record.clone();
    let board = out.nodes.len();
    let start = fold(record, Some(node))?.start;
    out.nodes.push(empty(player, start, Some(None), Some(node)));
    place(&out, board, placed, None)
}

/// The cards on the table and at a known place in a deck, by their numbers in `state`. The placeholder Pokémon
/// stands only for an empty Active Spot, and a Pokémon with a card nobody has named in it isn't a card to place.
fn on_the_table(state: &State) -> Vec<Placed> {
    let placed = |id: Id, to: Zone| {
        let info = &state.cards[&id];
        Placed::new(id, info.owner, info.card.clone(), to)
    };
    let placeholder = |id: Id| state.print_of(id) == Some(PLACEHOLDER);
    let mut out = Vec::new();
    let mut on_pokemon = Vec::new();
    for side in &state.players {
        let active = side.active.iter().map(|pk| (pk, Zone::Active));
        for (pk, spot) in active.chain(side.bench.iter().map(|pk| (pk, Zone::Bench))) {
            let unnamed = pk.stack.iter().any(|&id| state.print_of(id).is_none());
            if unnamed || (spot != Zone::Active && placeholder(pk.stack[0])) {
                continue;
            }
            let on = pk.stack[0];
            let mut bottom = placed(on, spot);
            bottom.put_on(pk);
            out.push(bottom);
            let stack = pk.stack[1..].iter().map(|&id| placed(id, Zone::Stack { on }));
            let attached = pk.attached.iter().map(|&id| placed(id, Zone::Attached { on }));
            on_pokemon.extend(stack.chain(attached));
        }
        for (pile, to) in [
            (&side.hand, Zone::Hand),
            (&side.discard, Zone::Discard),
            (&side.lost_zone, Zone::LostZone),
            (&side.prizes, Zone::Prizes),
            (&side.deck.bottom, Zone::DeckBottom),
        ] {
            let real = pile.iter().filter(|&&id| !placeholder(id));
            out.extend(real.map(|&id| placed(id, to)));
        }
        // Each goes on top of the one before.
        let top = side.deck.top.iter().rev().filter(|&&id| !placeholder(id));
        out.extend(top.map(|&id| placed(id, Zone::DeckTop)));
    }
    out.extend(state.stadium.iter().map(|&id| placed(id, Zone::Stadium)));
    out.extend(on_pokemon);
    out
}

/// What the placing of a set-up board holds.
struct Placing {
    /// Whose board it is.
    player: Player,
    placed: Vec<Placed>,
    /// Prize cards named there (`name_card`): placed as unknown ones, since nobody has seen them.
    names: Vec<(Id, Print)>,
}

/// The placing of the set-up board `board` (its node), which nothing was added to.
fn read(record: &Record, board: usize) -> Result<Placing, RecordError> {
    let Some((player, node)) = record.nodes.get(board).and_then(|node| match node.action.kind {
        ActionKind::SetUp { player, .. } => Some((player, node)),
        _ => None,
    }) else {
        return Err(RecordError::record("not a set-up board"));
    };
    let mut placed = Vec::new();
    let mut names = Vec::new();
    for change in &node.action.changes {
        match &change.kind {
            ChangeKind::FromDeck {
                player, cards, to, ..
            } => placed.extend(
                cards
                    .iter()
                    .map(|card| Placed::new(card.id, *player, card.card.clone(), to.zone)),
            ),
            ChangeKind::Counters { pokemon, count } => {
                if let Some(p) = placed.iter_mut().find(|p| p.id == *pokemon) {
                    p.counters += count;
                }
            }
            ChangeKind::Condition {
                pokemon,
                add: Some(kind),
                remove: None,
            } => {
                if let Some(p) = placed.iter_mut().find(|p| p.id == *pokemon) {
                    p.conditions.push(*kind);
                }
            }
            ChangeKind::NameCard { id, card } => match placed.iter_mut().find(|p| p.id == *id) {
                Some(p) if p.to != Zone::Prizes => p.card = Some(card.clone()),
                _ => names.push((*id, card.clone())),
            },
            _ => return Err(RecordError::record("not a set-up board")),
        }
    }
    if (0..record.nodes.len()).any(|n| record.parent_of(n) == Some(board)) {
        return Err(RecordError::record(ADDED_TO));
    }
    Ok(Placing {
        player,
        placed,
        names,
    })
}

const ADDED_TO: &str = "the placing can't change once something is added after it";

/// The cards placed on the set-up board `board` (its node), in the order they were placed, but for the
/// placeholder Pokémon. Refused once anything was added after the placing.
pub fn placed_cards(record: &Record, board: usize) -> Result<Vec<Placed>, RecordError> {
    let Placing {
        player, mut placed, ..
    } = read(record, board)?;
    placed.retain(|p| !p.is_placeholder_of(1 - player));
    Ok(placed)
}

/// The decks the board `board` (its node) starts with.
fn start_of(record: &Record, board: usize) -> Result<Arc<Start>, RecordError> {
    Ok(fold(record, Some(board))?.start)
}

/// A typed deck started as `deck` was, with `left` still in it and `player`'s cards among `placed` on the
/// board: each print once and the blank cards last. While nobody set its size (`StartDeck::fills`), the
/// blank cards left are as many as make it 60 cards.
fn typed_deck(
    deck: &StartDeck,
    player: Player,
    mut left: Contents,
    placed: &[Placed],
) -> Result<StartDeck, RecordError> {
    let theirs = placed.iter().filter(|p| p.player == player);
    let on_board: Contents = theirs.filter_map(|p| Some((p.card.clone()?, 1))).collect();
    if deck.fills {
        left.retain(|(print, _)| print != BLANK);
        let named: u32 = left.iter().chain(&on_board).map(|(_, n)| n).sum();
        let Some(blank) = DECK.checked_sub(named) else {
            return Err(RecordError::record(format!(
                "your deck and your cards on the board come to {DECK} cards, and that makes {named}: take one off, or \
                 set how many cards are in the deck"
            )));
        };
        left.push((BLANK.into(), blank));
    }
    let mut contents: Contents = Vec::new();
    for (print, n) in left.into_iter().chain(on_board).filter(|(_, n)| *n > 0) {
        match contents.iter_mut().find(|(p, _)| *p == print) {
            Some(entry) => entry.1 += n,
            None => contents.push((print, n)),
        }
    }
    contents.sort_by_key(|(print, _)| print == BLANK);
    Ok(StartDeck {
        typed: true,
        fills: deck.fills,
        ..StartDeck::of(contents)
    })
}

/// `record` with the decks of its set-up board `board` (its node) starting as `start`, the board's alone.
fn with_start(record: &Record, board: usize, decks: Arc<Start>) -> Record {
    let mut out = record.clone();
    if let ActionKind::SetUp { start, .. } = &mut Arc::make_mut(&mut out.nodes[board].action).kind {
        *start = Some(decks);
    }
    out
}

/// `record` with the deck of its set-up board `board` (its node) typed: `cards` in it and the rest blank. `size` sets
/// how many cards it has, whatever is placed from then on; `None` leaves that as it was: the size set before, or
/// what makes 60 with the cards on the board. The cards placed on the board aren't counted, but for those on the
/// deck's top or bottom. Only for a board started with no decklist. No other board changes, nor anything of the game.
pub fn type_deck(
    record: &Record,
    board: usize,
    cards: Contents,
    size: Option<u32>,
) -> Result<Record, RecordError> {
    let Placing { player, placed, .. } = read(record, board)?;
    let state = fold(record, Some(board))?;
    let mut deck = state.start_deck(player).clone();
    if !deck.typed {
        return Err(RecordError::record("this board's deck is from a decklist"));
    }
    let mut left = cards;
    left.retain(|(print, _)| print != BLANK);
    deck.fills &= size.is_none();
    if !deck.fills {
        let size = size.unwrap_or(state.players[player as usize].deck.size());
        // The cards placed on its top or bottom are in it.
        let known = |p: &&Placed| p.player == player && matches!(p.to, Zone::DeckTop | Zone::DeckBottom);
        let named = left.iter().map(|(_, n)| n).sum::<u32>() + placed.iter().filter(known).count() as u32;
        let Some(blank) = size.checked_sub(named) else {
            return Err(RecordError::record(format!(
                "a deck of {size} can't hold {named} cards"
            )));
        };
        if size > DECK {
            return Err(RecordError::record(format!("a deck has at most {DECK} cards")));
        }
        left.push((BLANK.into(), blank));
    }
    let mut start = state.start;
    Arc::make_mut(&mut start).players[player as usize].deck = typed_deck(&deck, player, left, &placed)?;
    let out = with_start(record, board, start);
    fold(&out, Some(board)).map_err(|e| RecordError::record(e.message))?;
    Ok(out)
}

/// `record` with these cards placed on its set-up board `board` (its node), which nothing was added to, and
/// no others. The other player's Active Spot has the placeholder Pokémon while none of `placed` is in it.
/// Refused, saying why, when the table or a player's deck can't hold them. A card a fact names
/// (`state_facts`) that isn't in the discard pile any more leaves the fact with no card named. With a typed deck
/// (`type_deck`) a card of the player's that isn't said is a blank one, so every card typed into the deck is in it, and
/// placing a card takes none of those out of it.
pub fn place_cards(record: &Record, board: usize, placed: Vec<Placed>) -> Result<Record, RecordError> {
    let left = fold(record, Some(board))?.players.map(|p| p.deck.contents);
    place(record, board, placed, Some(left))
}

/// `place_cards`, where a deck that is typed has `left` (by player) still in it, and what it started as follows.
/// `None`: what it started as stays, and what isn't placed is in it.
fn place(
    record: &Record,
    board: usize,
    mut placed: Vec<Placed>,
    left: Option<[Option<Contents>; 2]>,
) -> Result<Record, RecordError> {
    let Placing {
        player,
        placed: before,
        names,
    } = read(record, board)?;
    let refused = |message: String| Err(RecordError::record(message));
    let other = 1 - player;
    let mut start = start_of(record, board)?;
    let typed = start.players[player as usize].deck.typed;
    if typed {
        for card in placed.iter_mut().filter(|p| p.player == player) {
            card.card.get_or_insert_with(|| BLANK.into());
        }
    }
    let placeholder = before.into_iter().find(|p| p.is_placeholder_of(other));
    if !placed.iter().any(|p| p.player == other && p.to == Zone::Active) {
        // The one that was there, with the damage on it.
        placed.push(placeholder.unwrap_or_else(|| {
            let highest = placed.iter().map(|p| p.id + 1).max().unwrap_or(1);
            let id = highest.max(record.next_card_id());
            Placed::new(id, other, Some(PLACEHOLDER.into()), Zone::Active)
        }));
    } else if let Some(gone) = placeholder.filter(|p| placed.iter().all(|q| q.id != p.id)) {
        // What was on it goes with it.
        placed.retain(|p| !matches!(p.to, Zone::Stack { on } | Zone::Attached { on } if on == gone.id));
    }
    for (i, card) in placed.iter().enumerate() {
        if placed[..i].iter().any(|other| other.id == card.id) {
            return refused(format!("card {} is placed twice", card.id));
        }
        match card.to {
            Zone::Deck | Zone::Pending => {
                return refused("a card not placed is in the deck or the prizes".into());
            }
            Zone::Active | Zone::Bench | Zone::Stadium | Zone::Stack { .. } | Zone::Attached { .. }
                if card.card.as_deref() == Some(BLANK) =>
            {
                return refused("a blank card can't be in play".into());
            }
            to if card.card.is_none() && !matches!(to, Zone::Prizes | Zone::Hand) => {
                return refused(
                    "only a Prize card or one in a hand can be placed without saying which".into(),
                );
            }
            to if card.counters > 0 && !matches!(to, Zone::Active | Zone::Bench) => {
                return refused("only a Pokémon in play has damage on it".into());
            }
            to if !card.conditions.is_empty() && to != Zone::Active => {
                return refused("only an Active Pokémon has Special Conditions".into());
            }
            Zone::Stack { on } | Zone::Attached { on } => {
                let bottom = |p: &Placed| p.id == on && matches!(p.to, Zone::Active | Zone::Bench);
                if !placed.iter().any(bottom) {
                    return refused(format!("card {on} is not a Pokémon in play"));
                }
            }
            _ => {}
        }
    }
    if placed.iter().filter(|p| p.to == Zone::Stadium).count() > 1 {
        return refused("a Stadium is already in play: take that one off first".into());
    }
    for player in [0, 1] {
        let prizes = placed
            .iter()
            .filter(|p| p.player == player && p.to == Zone::Prizes);
        if prizes.count() > PRIZES {
            return refused(format!("a player has at most {PRIZES} Prize cards"));
        }
    }
    if let Some(mut left) = left.filter(|_| typed) {
        let left = left[player as usize].take().unwrap_or_default();
        let deck = &mut Arc::make_mut(&mut start).players[player as usize].deck;
        *deck = typed_deck(deck, player, left, &placed)?;
    }
    let mut out = with_start(record, board, start);
    let mut action = Arc::clone(&out.nodes[board].action);
    if let ActionKind::SetUp { facts, .. } = &mut Arc::make_mut(&mut action).kind {
        let stated = [&mut facts.supporter_played, &mut facts.knocked_out];
        for happened in stated.into_iter().flatten() {
            happened.card = happened.card.filter(|&id| in_discard(&placed, player, id));
        }
    }
    let unseen = |id: Id| placed.iter().any(|p| p.id == id && p.card.is_none());
    let names: Vec<_> = names.into_iter().filter(|&(id, _)| unseen(id)).collect();
    // A card on a Pokémon after the Pokémon. The unknown cards last, while the deck's contents still say
    // what is left of each card.
    placed.sort_by_key(|p| match p.to {
        _ if p.card.is_none() => 2,
        Zone::Stack { .. } | Zone::Attached { .. } => 1,
        _ => 0,
    });
    let mut changes: Vec<Change> = Vec::new();
    // The damage and Special Conditions last: an Evolution put on a Pokémon takes conditions off it.
    let mut on_them: Vec<ChangeKind> = Vec::new();
    for Placed {
        id,
        player,
        card,
        to,
        counters,
        conditions,
    } in placed
    {
        if counters > 0 {
            on_them.push(ChangeKind::Counters {
                pokemon: id,
                count: counters,
            });
        }
        on_them.extend(conditions.into_iter().map(|kind| ChangeKind::Condition {
            pokemon: id,
            add: Some(kind),
            remove: None,
        }));
        let card = NewCard { id, card };
        // Cards that go to one place together are one change, as a play writes them.
        if let Some(ChangeKind::FromDeck {
            player: p,
            cards,
            to: there,
            ..
        }) = changes.last_mut().map(|c| &mut c.kind)
            && (*p, there.zone) == (player, to)
        {
            cards.push(card);
            continue;
        }
        changes.push(Change {
            kind: ChangeKind::FromDeck {
                player,
                cards: vec![card],
                to: Loc {
                    zone: to,
                    player: None,
                },
                seen: None,
            },
            note: Note::default(),
        });
    }
    changes.extend(on_them.into_iter().map(|kind| Change {
        kind,
        note: Note::default(),
    }));
    Arc::make_mut(&mut action).changes = changes;
    out.nodes[board].action = action;
    fold(&out, Some(board)).map_err(|e| RecordError::record(e.message))?;
    for (id, card) in names {
        out = name_card(&out, Some(board), &[id], &card).map_err(|e| {
            RecordError::record(format!("a Prize card here was named that card: {}", e.message))
        })?;
    }
    Ok(out)
}

/// `record` with a card, or a whole Pokémon, moved to `to` on its set-up board `board` (its node), as part of the
/// placing. It does what it does as a change by hand (`move_by_hand`), and is refused where that is or where the
/// table can't be placed (`place_cards`). A card that goes into the deck isn't placed any more. With a typed deck
/// (`type_deck`) a card moved out of the deck leaves it, and one moved into it is in it: a size set goes down or up by it.
pub fn move_placed(record: &Record, board: usize, taken: &Taken, to: Zone) -> Result<Record, RecordError> {
    let Placing {
        player,
        placed,
        names,
    } = read(record, board)?;
    if let Taken::Card { card } | Taken::Pokemon { card } = taken
        && placed
            .iter()
            .any(|p| p.id == *card && p.is_placeholder_of(1 - player))
    {
        return Err(RecordError::record(
            "it stands for the empty Active Spot: put a Pokémon there",
        ));
    }
    let moved = move_by_hand(record, Some(board), taken, to)?;
    let state = fold(&moved, Some(record.nodes.len()))?;
    let mut placed = on_the_table(&state);
    for card in placed.iter_mut().filter(|p| p.to == Zone::Prizes) {
        if names.iter().any(|(id, _)| *id == card.id) {
            card.card = None;
        }
    }
    let left = state.players.map(|p| p.deck.contents);
    place(record, board, placed, Some(left))
}

/// `record` with damage counters and Special Conditions put on or taken off the Pokémon of its set-up board
/// `board` (its node), the placeholder too, as part of the placing. `changes` do what they do as a change by hand
/// (`add_by_hand`), and are refused where those are, or on a Benched Pokémon for a Special Condition.
pub fn change_placed(record: &Record, board: usize, changes: Vec<ChangeKind>) -> Result<Record, RecordError> {
    let mut placed = read(record, board)?.placed;
    let on_a_pokemon = |change: &ChangeKind| {
        matches!(
            change,
            ChangeKind::Counters { .. } | ChangeKind::Heal { .. } | ChangeKind::Condition { .. }
        )
    };
    if !changes.iter().all(on_a_pokemon) {
        return Err(RecordError::record(
            "only damage and Special Conditions change on a placed Pokémon",
        ));
    }
    let by_hand = add_by_hand(record, Some(board), changes)?;
    let state = fold(&by_hand, Some(record.nodes.len()))?;
    for pk in state.players.iter().flat_map(|p| p.active.iter().chain(&p.bench)) {
        if let Some(bottom) = placed.iter_mut().find(|p| p.id == pk.stack[0]) {
            bottom.put_on(pk);
        }
    }
    place_cards(record, board, placed)
}

/// Whether `placed` has that card in `player`'s discard pile.
fn in_discard(placed: &[Placed], player: Player, id: Id) -> bool {
    let there = |p: &Placed| p.id == id && p.player == player && p.to == Zone::Discard;
    placed.iter().any(there)
}

/// `record` with its set-up board `board` (its node), which nothing was added to, stating `facts` of the
/// player's turn and the one before, or that it is their opponent's turn. A card they name is one placed in that
/// player's discard pile; whether it is a Supporter, or a Pokémon, is not asked here, where no card data is. Before the
/// first turn of the game there was none to be Knocked Out in, and on the opponent's turn the player's own hasn't come.
pub fn state_facts(record: &Record, board: usize, facts: BoardFacts) -> Result<Record, RecordError> {
    let Placing { player, placed, .. } = read(record, board)?;
    for card in [facts.supporter_played, facts.knocked_out]
        .into_iter()
        .filter_map(|happened| happened?.card)
    {
        if !in_discard(&placed, player, card) {
            return Err(RecordError::record(format!(
                "card {card} is not in the discard pile"
            )));
        }
    }
    if facts.first_turn == Some(Going::First) && facts.knocked_out.is_some() {
        return Err(RecordError::record(
            "no Pokémon was Knocked Out last turn: this is the first turn of the game",
        ));
    }
    if facts.opponents_turn && (facts.supporter_played.is_some() || facts.knocked_out.is_some()) {
        return Err(RecordError::record(
            "on the opponent's turn a board doesn't say what happened on yours: play it",
        ));
    }
    let mut out = record.clone();
    if let ActionKind::SetUp { facts: stated, .. } = &mut Arc::make_mut(&mut out.nodes[board].action).kind {
        *stated = facts;
    }
    Ok(out)
}
