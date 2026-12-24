//! A board set up for a question (`docs/adding-plays.md`, "Set-up boards"): a new game whose first
//! action, `setUp`, places every card. The placing is that action's changes and nothing else, so it can
//! be read back and changed until something is added after it.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::action::{Action, ActionKind, Change, ChangeKind, Loc, NewCard, Note, Zone};
use super::fold::fold;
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
    /// Left out: not known which card (a Prize card, or one in the opponent's hand).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub card: Option<Print>,
    /// Where it is. A card on a Pokémon names the Pokémon's bottom card.
    pub to: Zone,
}

/// `game`, a new game with nothing played, as a board to set up for `player`'s turn: nothing placed but 6
/// unknown Prize cards for each player and the placeholder Pokémon in the other player's Active Spot.
pub fn new_board(game: &Record, player: Player) -> Result<Record, RecordError> {
    if !game.nodes.is_empty() {
        return Err(RecordError::record("a board is set up from a new game"));
    }
    let mut record = game.clone();
    record.source = Source::Manual;
    record.nodes.push(Node {
        parent: None,
        label: None,
        called: false,
        action: Arc::new(Action {
            kind: ActionKind::SetUp { player },
            changes: Vec::new(),
            note: Note::default(),
        }),
    });
    let prizes = [player, 1 - player].into_iter().flat_map(|p| [p; PRIZES]);
    let placed = prizes.zip(1..).map(|(player, id)| Placed {
        id,
        player,
        card: None,
        to: Zone::Prizes,
    });
    place_cards(&record, placed.collect())
}

/// The cards placed on a set-up board, and the player whose turn it is.
fn read(record: &Record) -> Result<(Player, Vec<Placed>), RecordError> {
    let Some((player, node)) = record.nodes.first().and_then(|node| match node.action.kind {
        ActionKind::SetUp { player } => Some((player, node)),
        _ => None,
    }) else {
        return Err(RecordError::record("not a set-up board"));
    };
    let mut placed = Vec::new();
    for change in &node.action.changes {
        match &change.kind {
            ChangeKind::FromDeck {
                player, cards, to, ..
            } => placed.extend(cards.iter().map(|card| Placed {
                id: card.id,
                player: *player,
                card: card.card.clone(),
                to: to.zone,
            })),
            _ => return Err(RecordError::record(ADDED_TO)),
        }
    }
    Ok((player, placed))
}

const ADDED_TO: &str = "the placing can't change once something is added after it";

/// The cards placed on a set-up board, in the order they were placed, but for the placeholder Pokémon.
/// Refused once anything was added after the placing.
pub fn placed_cards(record: &Record) -> Result<Vec<Placed>, RecordError> {
    let (_, placed) = read(record)?;
    if record.nodes.len() > 1 {
        return Err(RecordError::record(ADDED_TO));
    }
    let placeholder = Some(PLACEHOLDER);
    Ok(placed
        .into_iter()
        .filter(|p| p.card.as_deref() != placeholder)
        .collect())
}

/// `record`, a set-up board nothing was added to, with these cards placed and no others. The other
/// player's Active Spot has the placeholder Pokémon while none of `placed` is in it. Refused, saying why,
/// when the table or a player's deck can't hold them.
pub fn place_cards(record: &Record, mut placed: Vec<Placed>) -> Result<Record, RecordError> {
    placed_cards(record)?;
    let (player, _) = read(record)?;
    let refused = |message: String| Err(RecordError::record(message));
    for (i, card) in placed.iter().enumerate() {
        if placed[..i].iter().any(|other| other.id == card.id) {
            return refused(format!("card {} is placed twice", card.id));
        }
        match card.to {
            Zone::Deck | Zone::DeckTop | Zone::DeckBottom | Zone::Pending => {
                return refused("a card not placed is in the deck or the prizes".into());
            }
            to if card.card.is_none()
                && to != Zone::Prizes
                && (to, card.player) != (Zone::Hand, 1 - player) =>
            {
                return refused(
                    "only a Prize card or one in the opponent's hand can be placed without saying which"
                        .into(),
                );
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
    let other = 1 - player;
    if !placed.iter().any(|p| p.player == other && p.to == Zone::Active) {
        placed.push(Placed {
            id: placed.iter().map(|p| p.id).max().unwrap_or(0) + 1,
            player: other,
            card: Some(PLACEHOLDER.into()),
            to: Zone::Active,
        });
    }
    // A card on a Pokémon after the Pokémon. The unknown cards last, while the deck's contents still say
    // what is left of each card.
    placed.sort_by_key(|p| match p.to {
        _ if p.card.is_none() => 2,
        Zone::Stack { .. } | Zone::Attached { .. } => 1,
        _ => 0,
    });
    let mut changes: Vec<Change> = Vec::new();
    for Placed { id, player, card, to } in placed {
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
    let mut out = record.clone();
    Arc::make_mut(&mut out.nodes[0].action).changes = changes;
    fold(&out, Some(0)).map_err(|e| RecordError::record(e.message))?;
    Ok(out)
}
