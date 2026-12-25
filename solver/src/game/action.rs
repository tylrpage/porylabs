//! Actions and the changes inside them (`docs/game-format.md`, "Actions and changes").
//!
//! An action is one main entry (something a player did, or a rule step). Its `changes` are
//! the only thing that alters the state.
//!
//! JSON shape: `{ "type": "playCard", "player": 0, "card": 1, "changes": [...] }`. In Rust
//! that's a struct with the common fields (`changes`, `flag`) plus an enum for the
//! type-specific part. `#[serde(tag = "type")]` stores the enum variant as the `"type"`
//! key, and `#[serde(flatten)]` merges the enum's fields into the struct's JSON object.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::record::{Contents, Id, Player, Print, Start, Viewer};

#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Action {
    #[serde(flatten)]
    #[ts(flatten)]
    pub kind: ActionKind,
    #[serde(default)]
    pub changes: Vec<Change>,
    #[serde(flatten)]
    #[ts(flatten)]
    pub note: Note,
}

/// `flag`, which any action or change may carry. Records hold no guesses
/// (`docs/adr/0001-no-guesses-in-records.md`), so the only flag is `inferred`.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub flag: Option<Flag>,
}

#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Flag {
    /// Not in the source; implied by the rules or a known card effect.
    Inferred,
}

#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Coin {
    Heads,
    Tails,
}

#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum EndReason {
    Prizes,
    NoPokemon,
    DeckOut,
    Concede,
    Other,
}

#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum ActionKind {
    OpeningCoinFlip {
        caller: Player,
        call: Coin,
        winner: Player,
    },
    /// Sets who goes first.
    ChooseFirst {
        player: Player,
        first: Player,
    },
    /// Draw 7.
    OpeningHand {
        player: Player,
    },
    /// Reveal, shuffle back, draw 7.
    Mulligan {
        player: Player,
    },
    /// Face-down Active and Bench.
    PlaceStart {
        player: Player,
    },
    /// 6 face-down prizes.
    SetPrizes {
        player: Player,
    },
    /// Extra draws for the opponent's extra mulligans.
    MulliganDraws {
        player: Player,
        count: u32,
    },
    /// Flip the starting Pokémon face up.
    RevealStart,
    /// Includes the draw for turn.
    StartTurn {
        player: Player,
    },
    /// Item, Supporter, Stadium, or Tool.
    PlayCard {
        player: Player,
        card: Id,
    },
    /// To the Bench from hand.
    PlayBasic {
        player: Player,
        card: Id,
    },
    Evolve {
        player: Player,
        card: Id,
        onto: Id,
    },
    /// The once-per-turn attachment from hand.
    AttachEnergy {
        player: Player,
        card: Id,
        onto: Id,
    },
    Retreat {
        player: Player,
        pokemon: Id,
        to: Id,
    },
    UseAbility {
        player: Player,
        pokemon: Id,
    },
    /// Using the Stadium in play ("Once during each player's turn, that player may…"). Not an
    /// Ability: what stops Abilities doesn't stop it.
    UseStadium {
        player: Player,
        card: Id,
    },
    /// Effects that fire by themselves (on play, on KO…).
    Trigger {
        player: Player,
        card: Id,
        /// The Pokémon, by name, that the source's lines for this trigger name as affected
        /// ("Damage to Abra was prevented."): a Live import writes a run of one card's
        /// activations that change nothing on the table as one `trigger` listing them. For
        /// showing only: never read as clues.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(as = "Option<Vec<String>>", optional)]
        affected: Vec<String>,
    },
    Attack {
        player: Player,
        pokemon: Id,
        /// Position in the top card's attacks (or `from`'s).
        attack: u8,
        /// The Tool that grants the attack.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        from: Option<Id>,
    },
    /// Pokémon Checkup between turns.
    Checkup,
    KnockOut {
        pokemon: Id,
    },
    TakePrizes {
        player: Player,
        count: u32,
    },
    /// New Active after a KO.
    Promote {
        player: Player,
        pokemon: Id,
    },
    EndTurn {
        player: Player,
    },
    EndGame {
        /// `null` for a tie.
        winner: Option<Player>,
        reason: EndReason,
    },
    /// A change by hand (`docs/adding-plays.md`): the player wrote its changes, outside the
    /// rules. No player: it is no one's play, and uses none of the turn's limits.
    ByHand,
    /// The first action of a board set up for a question (`docs/adding-plays.md`, "Set-up boards"): it
    /// places every card, at the end of the turn before the one it leaves the game in, so all of it has been there
    /// since an earlier turn. That turn is `player`'s, whose board it is, or their opponent's when `facts` say so, after
    /// the draw: the first of the player whose turn it is when `facts` say so, else neither player's first. What it
    /// doesn't state of the turns before is not known (`queries::knows_turn`).
    SetUp {
        player: Player,
        #[serde(default, skip_serializing_if = "BoardFacts::is_empty")]
        #[ts(as = "Option<BoardFacts>", optional)]
        facts: BoardFacts,
        /// The decks the board starts with, in place of the record's `start`. Left out, as in a board saved
        /// before each kept its own: the record's.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(as = "Option<Start>", optional)]
        start: Option<Arc<Start>>,
    },
}

/// What a set-up board states of `player`'s turn and the one before, besides the table
/// (`docs/adding-plays.md`, "Set-up boards"). Left out: it didn't happen.
#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BoardFacts {
    /// They have played their Supporter this turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub supporter_played: Option<Happened>,
    /// One of their Pokémon was Knocked Out during their opponent's last turn, by damage from an attack.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub knocked_out: Option<Happened>,
    /// It is the first turn of the game of the player whose turn it is, and whether they went first or second.
    /// Left out: it is a later turn of theirs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub first_turn: Option<Going>,
    /// The board starts on their opponent's turn. Left out: on their own.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub opponents_turn: bool,
}

impl BoardFacts {
    fn is_empty(&self) -> bool {
        *self == BoardFacts::default()
    }
}

/// Whether a player goes first or second.
#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Going {
    First,
    Second,
}

/// Something a set-up board says happened.
#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Happened {
    /// The card it happened with. Left out: which one isn't known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub card: Option<Id>,
}

impl ActionKind {
    /// Whether the action sets out `player`'s Prize cards: what they see go into their deck after it is
    /// no Prize card.
    pub fn sets_prizes(&self, player: Player) -> bool {
        match self {
            ActionKind::SetPrizes { player: p } => *p == player,
            ActionKind::SetUp { .. } => true,
            _ => false,
        }
    }
}

#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    #[serde(flatten)]
    #[ts(flatten)]
    pub kind: ChangeKind,
    #[serde(flatten)]
    #[ts(flatten)]
    pub note: Note,
}

/// A card instance being created: `{ "id": 14, "card": "MEE-1" }`, or `{ "id": 14 }` when
/// its identity is unknown to the viewer.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NewCard {
    pub id: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub card: Option<Print>,
}

/// Who saw cards taken from the deck (only in `"all"` records).
#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Seen {
    Owner,
    All,
}

#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum DeckPos {
    /// The unordered part. Cards put here stop being tracked instances.
    Pool,
    Top,
    Bottom,
    /// On the bottom as one group with no order inside (shuffled first, as Special Red
    /// Card's hand): a draw that reaches it takes any of them.
    BottomGroup,
}

#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub enum ConditionKind {
    Asleep,
    Confused,
    Paralyzed,
    Poisoned,
    Burned,
}

#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum ChangeKind {
    /// From the top of the deck (known top cards first) to hand.
    Draw {
        player: Player,
        cards: Vec<NewCard>,
    },
    /// Search or look: takes cards from the pool.
    FromDeck {
        player: Player,
        cards: Vec<NewCard>,
        to: Loc,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        seen: Option<Seen>,
    },
    /// Moves exactly those instances.
    Move {
        cards: Vec<Id>,
        to: Loc,
    },
    ToDeck {
        cards: Vec<Id>,
        pos: DeckPos,
    },
    /// Known top and bottom cards rejoin the pool.
    Shuffle {
        player: Player,
    },
    /// Makes identities known. JSON object keys are strings (`{ "1": "PRE-9" }`); serde
    /// reads them as numbers. `BTreeMap` is a map kept sorted by key.
    Reveal {
        #[serde(deserialize_with = "id_keys")]
        #[ts(type = "Record<number, string>")]
        cards: BTreeMap<Id, Print>,
        to: Viewer,
    },
    /// The record no longer knows these cards' identities: a card left the opponent's hand
    /// holding them for a hidden place, and the viewer didn't see which (Academy at Night), so
    /// any of them may be the one that went. A later reveal names them again.
    Conceal {
        cards: Vec<Id>,
    },
    /// The record's owner says which card this unknown one is (`docs/adding-plays.md`): the record
    /// knows it from here on. Nobody sees it by this: a player knows it only once they have seen the
    /// card itself (`project`).
    NameCard {
        id: Id,
        card: Print,
    },
    /// The player sees their whole deck pool (e.g. during a search). Without `contents`:
    /// they saw it, but the record doesn't know all of it (a Live import with unknown
    /// prizes), so the pool's contents stay as they were.
    LookAtDeck {
        player: Player,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        contents: Option<Contents>,
    },
    /// Swaps the Active with that Benched Pokémon.
    Switch {
        player: Player,
        bench: Id,
    },
    /// After Weakness and Resistance; stored as counters.
    Damage {
        pokemon: Id,
        amount: u32,
    },
    /// Damage counters placed directly.
    Counters {
        pokemon: Id,
        count: u32,
    },
    Heal {
        pokemon: Id,
        amount: u32,
    },
    Condition {
        pokemon: Id,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        add: Option<ConditionKind>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        remove: Option<ConditionKind>,
    },
    CoinFlip {
        result: Coin,
    },
    /// A choice that changes nothing on the table but that later queries need.
    Choose {
        what: String,
        value: String,
    },
}

/// Reads `{ "1": "PRE-9" }` into a map with number keys. serde can usually do this itself, but
/// not inside a `flatten`ed enum (it buffers the keys as strings first), which `Change` is.
fn id_keys<'de, D: serde::Deserializer<'de>>(d: D) -> Result<BTreeMap<Id, Print>, D::Error> {
    let raw = BTreeMap::<String, Print>::deserialize(d)?;
    raw.into_iter()
        .map(|(k, v)| {
            k.parse::<Id>()
                .map(|id| (id, v))
                .map_err(|_| serde::de::Error::custom(format!("bad instance ID {k:?}")))
        })
        .collect()
}

/// A location. `player` defaults to the card's owner.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Loc {
    #[serde(flatten)]
    #[ts(flatten)]
    pub zone: Zone,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub player: Option<Player>,
}

#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(tag = "zone", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Zone {
    Hand,
    /// The pool.
    Deck,
    DeckTop,
    DeckBottom,
    Active,
    Bench,
    Discard,
    Prizes,
    LostZone,
    Stadium,
    /// Being played or looked at.
    Pending,
    /// On top of that Pokémon's stack (evolving).
    Stack {
        on: Id,
    },
    /// Energy, Tools.
    Attached {
        on: Id,
    },
}

impl Zone {
    /// Every place the table has for a card, those on a Pokémon being on `on`. Each variant names the
    /// next, so one added to the type doesn't compile until it's here.
    pub fn every(on: Id) -> impl Iterator<Item = Zone> {
        std::iter::successors(Some(Zone::Hand), move |zone| match zone {
            Zone::Hand => Some(Zone::Deck),
            Zone::Deck => Some(Zone::DeckTop),
            Zone::DeckTop => Some(Zone::DeckBottom),
            Zone::DeckBottom => Some(Zone::Active),
            Zone::Active => Some(Zone::Bench),
            Zone::Bench => Some(Zone::Discard),
            Zone::Discard => Some(Zone::Prizes),
            Zone::Prizes => Some(Zone::LostZone),
            Zone::LostZone => Some(Zone::Stadium),
            Zone::Stadium => Some(Zone::Pending),
            Zone::Pending => Some(Zone::Stack { on }),
            Zone::Stack { .. } => Some(Zone::Attached { on }),
            Zone::Attached { .. } => None,
        })
    }

    /// Zones whose cards everyone can see (face-down setup Pokémon aside).
    pub fn is_public(self) -> bool {
        matches!(
            self,
            Zone::Active
                | Zone::Bench
                | Zone::Discard
                | Zone::LostZone
                | Zone::Stadium
                | Zone::Stack { .. }
                | Zone::Attached { .. }
        )
    }
}
