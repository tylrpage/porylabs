//! Projection: an all-seeing record seen by one player (`docs/game-format.md`,
//! "Projection"). Identities the player never saw become unknown, the opponent's deck
//! looks are dropped, and wherever a card turns face up for the player (it enters a public
//! zone, or their hand), a `reveal` is added so the projected record still folds.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use super::action::{Action, ActionKind, Change, ChangeKind, NewCard, Note, Seen, Zone};
use super::fold::{apply_change, begin_action, face_down_now, finish_action};
use super::queries::{has_seen_deck, prizes_seen_go_in};
use super::record::{Id, Player, PlayerInfo, Print, Record, RecordError, Viewer};
use super::state::State;

/// What the viewer knows after a node: the all-seeing state, and which instances the
/// viewer has seen.
#[derive(Clone)]
struct Progress {
    state: State,
    known: BTreeSet<Id>,
}

/// Which cards a player has had in sight, for the names the record's owner gave.
#[derive(Clone)]
struct Sight {
    state: State,
    seen: BTreeSet<Id>,
    /// Cards named before the player saw them.
    waiting: BTreeSet<Id>,
}

/// Whether any card of the record was named by its owner.
fn names_cards(record: &Record) -> bool {
    let mut changes = record.nodes.iter().flat_map(|n| &n.action.changes);
    changes.any(|c| matches!(c.kind, ChangeKind::NameCard { .. }))
}

/// `record` without the names given to cards `player` hasn't seen: each comes when they see the card, if
/// they do. A deck search shows them the cards that are their prizes then; one that becomes a prize later
/// unseen isn't among them. Everything else stays as the record has it, so its full truth stays its full
/// truth but for those names.
pub(super) fn without_unseen_names(record: &Record, player: Player) -> Result<Cow<'_, Record>, RecordError> {
    if !names_cards(record) {
        return Ok(Cow::Borrowed(record));
    }
    let mut out = record.clone();
    let start = Sight {
        state: State::new_game(&record.start),
        seen: BTreeSet::new(),
        waiting: BTreeSet::new(),
    };
    let mut after: Vec<Sight> = Vec::with_capacity(record.nodes.len());
    for (i, node) in record.nodes.iter().enumerate() {
        let mut sight = match record.parent_of(i) {
            None => start.clone(),
            Some(p) => after[p].clone(),
        };
        let mut changes = Vec::new();
        begin_action(&mut sight.state, i, &node.action)?;
        let face_down = face_down_now(&sight.state);
        for (c, change) in node.action.changes.iter().enumerate() {
            match change.kind {
                ChangeKind::NameCard { id, .. } if !sight.seen.contains(&id) => {
                    sight.waiting.insert(id);
                }
                _ => changes.push(change.clone()),
            }
            apply_change(&mut sight.state, change, face_down).map_err(|message| RecordError {
                node: Some(i),
                change: Some(c),
                message,
            })?;
            match &change.kind {
                ChangeKind::LookAtDeck { player: p, .. } if *p == player => {
                    let prizes = &sight.state.players[player as usize].prizes;
                    sight.seen.extend(prizes);
                }
                ChangeKind::Conceal { cards } => sight.seen.retain(|id| !cards.contains(id)),
                _ => {}
            }
            changes.extend(sight.names_now_seen(player));
        }
        finish_action(&mut sight.state, i, &node.action)?;
        // revealStart flips the starting Pokémon after its changes.
        changes.extend(sight.names_now_seen(player));
        Arc::make_mut(&mut out.nodes[i].action).changes = changes;
        after.push(sight);
    }
    Ok(Cow::Owned(out))
}

impl Sight {
    /// Takes in what the player sees now: the names that waited for it.
    fn names_now_seen(&mut self, player: Player) -> Vec<Change> {
        let Sight { state, seen, waiting } = self;
        let (public, private) = in_sight(state, player);
        seen.extend(public.into_iter().chain(private));
        seen.retain(|id| state.cards.contains_key(id));
        // A name ends with the card (shuffled away) or when the record no longer knows it.
        waiting.retain(|&id| state.print_of(id).is_some());
        let now: Vec<Id> = waiting.intersection(seen).copied().collect();
        waiting.retain(|id| !seen.contains(id));
        now.into_iter()
            .filter_map(|id| {
                let card = state.print_of(id)?.to_string();
                Some(Change {
                    kind: ChangeKind::NameCard { id, card },
                    note: Note::default(),
                })
            })
            .collect()
    }
}

/// `record` as `player` saw the game, for reading what they knew at `node`. A card of their own that they
/// saw and the record's owner named later counts as named from when it came off their deck: what it says
/// about the rest of the deck is the same as if the record had said so then. Not one that went
/// into the prizes unnamed, which nobody saw, nor the opponent's, which the player saw only later.
pub(super) fn as_seen(
    record: &Record,
    node: Option<usize>,
    player: Player,
) -> Result<Cow<'_, Record>, RecordError> {
    let names = names_cards(record);
    if !names && record.viewpoint != Viewer::All {
        return Ok(Cow::Borrowed(record));
    }
    let mut out = project(record, player)?;
    if !names {
        return Ok(Cow::Owned(out));
    }
    let path = node.map(|n| out.path_to(n)).unwrap_or_default();
    let mut named: BTreeMap<Id, Print> = BTreeMap::new();
    for &i in &path {
        for change in &out.nodes[i].action.changes {
            if let ChangeKind::NameCard { id, card } = &change.kind {
                named.insert(*id, card.clone());
            }
        }
    }
    for &i in &path {
        let seen = |to: Option<Zone>| to != Some(Zone::Prizes);
        name_new_cards(Arc::make_mut(&mut out.nodes[i].action), player, &named, seen);
    }
    Ok(Cow::Owned(out))
}

/// Gives the cards that come off `owner`'s deck in this action, not known to the record, their name in
/// `named`; only those that went where `seen` holds (nowhere: drawn).
pub(super) fn name_new_cards(
    action: &mut Action,
    owner: Player,
    named: &BTreeMap<Id, Print>,
    seen: impl Fn(Option<Zone>) -> bool,
) {
    for change in &mut action.changes {
        let (player, cards, to) = match &mut change.kind {
            ChangeKind::Draw { player, cards } => (*player, cards, None),
            ChangeKind::FromDeck {
                player, cards, to, ..
            } => (*player, cards, Some(to.zone)),
            _ => continue,
        };
        if player == owner && seen(to) {
            for card in cards.iter_mut().filter(|c| c.card.is_none()) {
                card.card = named.get(&card.id).cloned();
            }
        }
    }
}

/// `record` as `viewer` saw it. Their own record is that already, but for the names given to cards
/// they haven't seen: each is left out until they see the card.
pub fn project(record: &Record, viewer: Player) -> Result<Record, RecordError> {
    record.validate()?;
    if viewer > 1 {
        return Err(RecordError::record(format!("no player {viewer}")));
    }
    let record = &*without_unseen_names(record, viewer)?;
    match record.viewpoint {
        Viewer::All => {}
        Viewer::Player(p) if p == viewer => return Ok(record.clone()),
        Viewer::Player(_) => {
            return Err(RecordError::record("can't project another player's record"));
        }
    }

    let mut out = record.clone();
    out.viewpoint = Viewer::Player(viewer);
    let opponent = (1 - viewer) as usize;
    out.players[opponent] = PlayerInfo::default();
    out.start.hide(1 - viewer);

    let start = Progress {
        state: State::new_game(&record.start),
        known: BTreeSet::new(),
    };
    let mut after: Vec<Progress> = Vec::with_capacity(record.nodes.len());
    for (i, node) in record.nodes.iter().enumerate() {
        let mut progress = match record.parent_of(i) {
            None => start.clone(),
            Some(p) => after[p].clone(),
        };
        out.nodes[i].action = Arc::new(project_action(&mut progress, i, &node.action, viewer)?);
        after.push(progress);
    }
    Ok(out)
}

/// A record from `player`'s view as they knew it at `node`: the nodes after it are dropped,
/// and before their first deck search, the prizes still face down there are dealt with no
/// identity, but for those the player saw go in (a change by hand). A Live import names the prizes taken later (and any you filled in), which you
/// didn't know until you looked through your deck; on the record as it is, your deck's
/// contents would follow from them. A card named that they haven't seen has no name (`as_seen`).
pub fn as_they_knew_it(record: &Record, node: Option<usize>, player: Player) -> Result<Record, RecordError> {
    let mut out = match record.viewpoint {
        Viewer::Player(p) if p == player => as_seen(record, node, player)?.into_owned(),
        _ => record.clone(),
    };
    out.nodes.truncate(node.map_or(0, |n| n + 1));
    if record.viewpoint != Viewer::Player(player) {
        return Ok(out);
    }
    let state = super::fold(&out, node)?;
    if has_seen_deck(&state, player, state.turn) {
        return Ok(out);
    }
    let seen = prizes_seen_go_in(&state, player);
    let prizes = state.players[player as usize].prizes.iter().copied();
    let face_down: BTreeSet<Id> = prizes.filter(|id| !seen.contains(id)).collect();
    for i in node.map(|n| out.path_to(n)).unwrap_or_default() {
        if !matches!(out.nodes[i].action.kind, ActionKind::SetPrizes { player: p } if p == player) {
            continue;
        }
        for change in &mut Arc::make_mut(&mut out.nodes[i].action).changes {
            if let ChangeKind::FromDeck { cards, .. } = &mut change.kind {
                for card in cards.iter_mut().filter(|c| face_down.contains(&c.id)) {
                    card.card = None;
                }
            }
        }
    }
    Ok(out)
}

fn project_action(
    progress: &mut Progress,
    node: usize,
    action: &Arc<Action>,
    viewer: Player,
) -> Result<Action, RecordError> {
    let setting = matches!(action.kind, ActionKind::SetPrizes { .. });
    let mut changes = Vec::new();
    begin_action(&mut progress.state, node, action)?;
    let face_down = face_down_now(&progress.state);
    for (c, change) in action.changes.iter().enumerate() {
        let before = c.checked_sub(1).map(|b| &action.changes[b]);
        changes.extend(conceal_hand(progress, before, change, viewer, face_down));
        if let Some(projected) = project_change(progress, change, viewer, setting) {
            changes.push(projected);
        }
        // Apply the original to the all-seeing state, then see what turned face up.
        apply_change(&mut progress.state, change, face_down).map_err(|message| RecordError {
            node: Some(node),
            change: Some(c),
            message,
        })?;
        progress.known.retain(|id| progress.state.cards.contains_key(id));
        changes.extend(sweep(progress, viewer));
    }
    finish_action(&mut progress.state, node, action)?;
    // revealStart flips the starting Pokémon after its changes.
    changes.extend(sweep(progress, viewer));
    let mut kind = action.kind.clone();
    if let ActionKind::SetUp {
        start: Some(start), ..
    } = &mut kind
    {
        Arc::make_mut(start).hide(1 - viewer);
    }
    Ok(Action {
        kind,
        changes,
        note: action.note.clone(),
    })
}

/// Some but not all cards of the other player's hand go to a place the viewer can't see, and the viewer
/// didn't see which (Academy at Night): any card of that hand they knew may be one that went, and they
/// know none of them now. `before`: the change just before this one in the action.
fn conceal_hand(
    progress: &mut Progress,
    before: Option<&Change>,
    change: &Change,
    viewer: Player,
    face_down: bool,
) -> Option<Change> {
    let cards = match &change.kind {
        ChangeKind::ToDeck { cards, .. } => cards,
        ChangeKind::Move { cards, to } if hides(to.zone, face_down) => cards,
        _ => return None,
    };
    let hand = &progress.state.players[1 - viewer as usize].hand;
    let some = cards.iter().any(|id| hand.contains(id));
    if !some || hand.iter().all(|id| cards.contains(id)) || shown_leaving(before, cards, viewer) {
        return None;
    }
    let known: Vec<Id> = hand
        .iter()
        .copied()
        .filter(|id| progress.known.contains(id))
        .collect();
    if known.is_empty() {
        return None;
    }
    progress.known.retain(|id| !known.contains(id));
    Some(Change {
        kind: ChangeKind::Conceal { cards: known },
        note: Note::default(),
    })
}

/// Whether a card moved from the other player's hand to `zone` is out of the viewer's sight there.
fn hides(zone: Zone, face_down: bool) -> bool {
    match zone {
        Zone::Prizes | Zone::Deck | Zone::DeckTop | Zone::DeckBottom => true,
        // The Pokémon put down during the setup.
        Zone::Active | Zone::Bench => face_down,
        // A card being played is face up.
        Zone::Pending => false,
        Zone::Hand
        | Zone::Discard
        | Zone::LostZone
        | Zone::Stadium
        | Zone::Stack { .. }
        | Zone::Attached { .. } => false,
    }
}

/// Whether the viewer saw which cards left: the change just before is a `reveal` to them of these cards
/// and no other. A reveal of more (the whole hand) says what could leave, not what did.
fn shown_leaving(before: Option<&Change>, cards: &[Id], viewer: Player) -> bool {
    let Some(ChangeKind::Reveal { cards: shown, to }) = before.map(|b| &b.kind) else {
        return false;
    };
    to.includes(viewer) && shown.len() == cards.len() && cards.iter().all(|id| shown.contains_key(id))
}

/// The change as the viewer sees it, or `None` if they don't see it at all. `setting`: the action sets
/// the prizes.
fn project_change(progress: &mut Progress, change: &Change, viewer: Player, setting: bool) -> Option<Change> {
    let kind = match &change.kind {
        ChangeKind::Draw { player, cards } => {
            let cards = cards
                .iter()
                .map(|card| {
                    // A drawn card that was a known top or bottom card keeps its identity if
                    // the viewer knew it.
                    let knew = progress.known.contains(&card.id);
                    learn(progress, card, *player == viewer || knew)
                })
                .collect();
            ChangeKind::Draw {
                player: *player,
                cards,
            }
        }
        ChangeKind::FromDeck {
            player,
            cards,
            to,
            seen,
        } => {
            // Prizes are set face down: not even the owner sees them. One put there later by hand they
            // do (`queries::prizes_seen_go_in`).
            let owner_sees = *player == viewer && !(setting && to.zone == Zone::Prizes);
            let sees = to.zone.is_public() || *seen == Some(Seen::All) || owner_sees;
            let cards = cards
                .iter()
                .map(|card| {
                    // A look may take a known top or bottom card.
                    let knew = progress.known.contains(&card.id);
                    learn(progress, card, sees || knew)
                })
                .collect();
            ChangeKind::FromDeck {
                player: *player,
                cards,
                to: to.clone(),
                seen: None,
            }
        }
        ChangeKind::Reveal { cards, to } => {
            if !to.includes(viewer) {
                return None;
            }
            progress.known.extend(cards.keys());
            ChangeKind::Reveal {
                cards: cards.clone(),
                to: *to,
            }
        }
        ChangeKind::Conceal { cards } => {
            for id in cards {
                progress.known.remove(id);
            }
            ChangeKind::Conceal { cards: cards.clone() }
        }
        // The names left are of cards the viewer has seen (`without_unseen_names`).
        ChangeKind::NameCard { id, .. } => {
            progress.known.insert(*id);
            change.kind.clone()
        }
        // The viewer sees the other player search their deck, not what they saw: the known
        // top and bottom cards still rejoin the pool.
        ChangeKind::LookAtDeck { player, .. } if *player != viewer => ChangeKind::Shuffle { player: *player },
        other => other.clone(),
    };
    Some(Change {
        kind,
        note: change.note.clone(),
    })
}

fn learn(progress: &mut Progress, card: &NewCard, sees: bool) -> NewCard {
    if sees {
        // One the record doesn't know is known once it is named.
        if card.card.is_some() {
            progress.known.insert(card.id);
        }
        card.clone()
    } else {
        NewCard {
            id: card.id,
            card: None,
        }
    }
}

/// The cards everyone can see (face-up cards in play and in discard / Lost Zone / Stadium), and the ones
/// only the viewer does: their own hand and pending zone.
fn in_sight(state: &State, viewer: Player) -> (Vec<Id>, Vec<Id>) {
    let mut public: Vec<Id> = state.stadium.clone();
    let mut private: Vec<Id> = Vec::new();
    for (i, p) in state.players.iter().enumerate() {
        public.extend(&p.discard);
        public.extend(&p.lost_zone);
        for pokemon in p.active.iter().chain(p.bench.iter()) {
            if !pokemon.face_down {
                public.extend(&pokemon.stack);
            }
            public.extend(&pokemon.attached);
        }
        if i == viewer as usize {
            private.extend(&p.hand);
            private.extend(&p.pending);
        }
    }
    (public, private)
}

/// Reveals for every card the viewer can now see but hadn't (`in_sight`): to everyone, or to the viewer.
fn sweep(progress: &mut Progress, viewer: Player) -> Vec<Change> {
    let state = &progress.state;
    let (public, private) = in_sight(state, viewer);
    let mut reveal = |ids: Vec<Id>, to: Viewer| -> Option<Change> {
        let cards: BTreeMap<Id, Print> = ids
            .into_iter()
            .filter(|id| !progress.known.contains(id))
            .filter_map(|id| Some((id, state.cards.get(&id)?.card.clone()?)))
            .collect();
        if cards.is_empty() {
            return None;
        }
        progress.known.extend(cards.keys());
        Some(Change {
            kind: ChangeKind::Reveal { cards, to },
            note: Note::default(),
        })
    };
    let mut out: Vec<Change> = Vec::new();
    out.extend(reveal(public, Viewer::All));
    out.extend(reveal(private, Viewer::Player(viewer)));
    out
}
