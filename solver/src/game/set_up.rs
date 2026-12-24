//! A board set up for a question (`docs/adding-plays.md`, "Set-up boards"): a new game whose first
//! action, `setUp`, places every card. The placing is that action's changes and nothing else, so it can
//! be read back and changed until something is added after it. One set up from a position of a game is the
//! same new game, on a line of its own from the start of that record, so its history says the same.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::action::{
    Action, ActionKind, BoardFacts, Change, ChangeKind, ConditionKind, Loc, NewCard, Note, Zone,
};
use super::fold::fold;
use super::knowledge::knowledge;
use super::project::project;
use super::record::{Id, Node, PLACEHOLDER, Player, Print, Record, RecordError, Source};

/// How many Prize cards a player starts with.
const PRIZES: usize = 6;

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

    /// Whether it is the made-up Pokémon in the Active Spot of `player`.
    fn is_placeholder_of(&self, player: Player) -> bool {
        self.card.as_deref() == Some(PLACEHOLDER) && self.player == player
    }
}

/// A board with nothing on it yet, for `player`'s turn, as a node of its own from the start.
fn empty(player: Player, parent: Option<Option<usize>>, set_up_from: Option<usize>) -> Node {
    Node {
        parent,
        set_up_from,
        label: None,
        called: false,
        action: Arc::new(Action {
            kind: ActionKind::SetUp {
                player,
                facts: BoardFacts::default(),
            },
            changes: Vec::new(),
            note: Note::default(),
        }),
    }
}

/// `game`, a new game with nothing played, as a board to set up for `player`'s turn: nothing placed but 6
/// unknown Prize cards for each player and the placeholder Pokémon in the other player's Active Spot.
pub fn new_board(game: &Record, player: Player) -> Result<Record, RecordError> {
    if !game.nodes.is_empty() {
        return Err(RecordError::record("a board is set up from a new game"));
    }
    let mut record = game.clone();
    record.source = Source::Manual;
    record.nodes.push(empty(player, None, None));
    let prizes = [player, 1 - player].into_iter().flat_map(|p| [p; PRIZES]);
    let placed = prizes
        .zip(1..)
        .map(|(player, id)| Placed::new(id, player, None, Zone::Prizes));
    place_cards(&record, 0, placed.collect())
}

/// `record` with a board to set up for `player`'s turn, filled with the table at `node` as `player` knew it
/// there, as its new last node. The board is a line of its own from the start and no node there was
/// changes. What the turn had used, and everything else the game's history says, stays with the game, and so
/// does the place of a card known to be on the top or the bottom of a deck: it is in the deck. A Pokémon
/// face down to `player` (in the setup) isn't placed.
pub fn set_up_from(record: &Record, node: usize, player: Player) -> Result<Record, RecordError> {
    let state = fold(&project(record, player)?, Some(node))?;
    let known = knowledge(record, Some(node), player)?;
    if state.players.iter().any(|p| !p.pending.is_empty()) {
        return Err(RecordError::record("a card is still being played there"));
    }
    let mut placed: Vec<Placed> = Vec::new();
    let mut next = record.next_card_id();
    let mut add = |player: Player, card: Option<Print>, to: Zone| {
        placed.push(Placed::new(next, player, card, to));
        next += 1;
        placed.len() - 1
    };
    let info = |id: Id| (state.cards[&id].owner, state.cards[&id].card.clone());
    let mut on_pokemon = Vec::new();
    for (side, prizes) in state.players.iter().zip(&known.players) {
        let active = side.active.iter().map(|pk| (pk, Zone::Active));
        for (pk, spot) in active.chain(side.bench.iter().map(|pk| (pk, Zone::Bench))) {
            if pk.stack.iter().any(|&id| state.print_of(id).is_none()) {
                continue;
            }
            // The placeholder stands only for an empty Active Spot.
            if spot != Zone::Active && state.print_of(pk.stack[0]) == Some(PLACEHOLDER) {
                continue;
            }
            let (owner, card) = info(pk.stack[0]);
            let bottom = add(owner, card, spot);
            on_pokemon.push((bottom, pk));
        }
        for (pile, to) in [
            (&side.hand, Zone::Hand),
            (&side.discard, Zone::Discard),
            (&side.lost_zone, Zone::LostZone),
        ] {
            for &id in pile {
                let (owner, card) = info(id);
                if card.as_deref() != Some(PLACEHOLDER) {
                    add(owner, card, to);
                }
            }
        }
        for prize in &prizes.prizes {
            add(state.cards[&prize.id].owner, prize.card.clone(), Zone::Prizes);
        }
    }
    for &id in &state.stadium {
        let (owner, card) = info(id);
        add(owner, card, Zone::Stadium);
    }
    for (bottom, pk) in on_pokemon {
        let on = placed[bottom].id;
        let conditions = &pk.conditions;
        placed[bottom].counters = pk.counters;
        placed[bottom].conditions = conditions
            .rotation
            .into_iter()
            .chain(conditions.poisoned.then_some(ConditionKind::Poisoned))
            .chain(conditions.burned.then_some(ConditionKind::Burned))
            .collect();
        let stack = pk.stack[1..].iter().map(|&id| (id, Zone::Stack { on }));
        let attached = pk.attached.iter().map(|&id| (id, Zone::Attached { on }));
        for (id, to) in stack.chain(attached) {
            let (owner, card) = info(id);
            placed.push(Placed::new(next, owner, card, to));
            next += 1;
        }
    }
    let mut out = record.clone();
    let board = out.nodes.len();
    out.nodes.push(empty(player, Some(None), Some(node)));
    place_cards(&out, board, placed)
}

/// The cards placed on the set-up board `board` (its node), and the player whose turn it is.
fn read(record: &Record, board: usize) -> Result<(Player, Vec<Placed>), RecordError> {
    let Some((player, node)) = record.nodes.get(board).and_then(|node| match node.action.kind {
        ActionKind::SetUp { player, .. } => Some((player, node)),
        _ => None,
    }) else {
        return Err(RecordError::record("not a set-up board"));
    };
    let mut placed = Vec::new();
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
            _ => return Err(RecordError::record(ADDED_TO)),
        }
    }
    if (0..record.nodes.len()).any(|n| record.parent_of(n) == Some(board)) {
        return Err(RecordError::record(ADDED_TO));
    }
    Ok((player, placed))
}

const ADDED_TO: &str = "the placing can't change once something is added after it";

/// The cards placed on the set-up board `board` (its node), in the order they were placed, but for the
/// placeholder Pokémon. Refused once anything was added after the placing.
pub fn placed_cards(record: &Record, board: usize) -> Result<Vec<Placed>, RecordError> {
    let (player, mut placed) = read(record, board)?;
    placed.retain(|p| !p.is_placeholder_of(1 - player));
    Ok(placed)
}

/// `record` with these cards placed on its set-up board `board` (its node), which nothing was added to, and
/// no others. The other player's Active Spot has the placeholder Pokémon while none of `placed` is in it.
/// Refused, saying why, when the table or a player's deck can't hold them. A card a fact names
/// (`state_facts`) that isn't in the discard pile any more leaves the fact with no card named.
pub fn place_cards(record: &Record, board: usize, mut placed: Vec<Placed>) -> Result<Record, RecordError> {
    let (player, before) = read(record, board)?;
    let refused = |message: String| Err(RecordError::record(message));
    let other = 1 - player;
    let placeholder = before.into_iter().find(|p| p.is_placeholder_of(other));
    if !placed.iter().any(|p| p.player == other && p.to == Zone::Active) {
        // The one that was there, with the damage on it.
        placed.push(placeholder.unwrap_or_else(|| {
            let highest = placed.iter().map(|p| p.id + 1).max().unwrap_or(1);
            let id = highest.max(record.next_card_id());
            Placed::new(id, other, Some(PLACEHOLDER.into()), Zone::Active)
        }));
    } else if let Some(gone) = placeholder {
        // What was on it goes with it.
        placed.retain(|p| !matches!(p.to, Zone::Stack { on } | Zone::Attached { on } if on == gone.id));
    }
    for (i, card) in placed.iter().enumerate() {
        if placed[..i].iter().any(|other| other.id == card.id) {
            return refused(format!("card {} is placed twice", card.id));
        }
        match card.to {
            Zone::Deck | Zone::DeckTop | Zone::DeckBottom | Zone::Pending => {
                return refused("a card not placed is in the deck or the prizes".into());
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
    let mut action = Arc::clone(&record.nodes[board].action);
    if let ActionKind::SetUp { facts, .. } = &mut Arc::make_mut(&mut action).kind {
        let stated = [&mut facts.supporter_played, &mut facts.knocked_out];
        for happened in stated.into_iter().flatten() {
            happened.card = happened.card.filter(|&id| in_discard(&placed, player, id));
        }
    }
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
    let mut out = record.clone();
    out.nodes[board].action = action;
    fold(&out, Some(board)).map_err(|e| RecordError::record(e.message))?;
    Ok(out)
}

/// Whether `placed` has that card in `player`'s discard pile.
fn in_discard(placed: &[Placed], player: Player, id: Id) -> bool {
    let there = |p: &Placed| p.id == id && p.player == player && p.to == Zone::Discard;
    placed.iter().any(there)
}

/// `record` with its set-up board `board` (its node), which nothing was added to, stating `facts` of the
/// player's turn and the one before. A card they name is one placed in that player's discard pile; whether it
/// is a Supporter, or a Pokémon, is not asked here, where no card data is.
pub fn state_facts(record: &Record, board: usize, facts: BoardFacts) -> Result<Record, RecordError> {
    let (player, placed) = read(record, board)?;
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
    let mut out = record.clone();
    Arc::make_mut(&mut out.nodes[board].action).kind = ActionKind::SetUp { player, facts };
    Ok(out)
}
