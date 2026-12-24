//! Changes by hand (`docs/adding-plays.md`, "By hand"): an action whose changes the player
//! writes, added to a record from any node. It alters the table and nothing else: the rules
//! don't judge it, only the fold's consistency checks do.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::action::{Action, ActionKind, Change, ChangeKind, DeckPos, Loc, NewCard, Note, Zone};
use super::fold::{apply_action, face_down_now, fold};
use super::record::{Id, Node, Player, Print, Record, RecordError};
use super::state::{Pokemon, State};

/// `record` with `changes` made by hand at `node` (`None`: the start), as its new last node: at
/// the end of a line they extend it, anywhere else they start a branch, and no node there was
/// moves. Refused, saying why, when the fold refuses them there (a card that isn't a Pokémon in
/// play) or when the table is the same after them.
pub fn add_by_hand(
    record: &Record,
    node: Option<usize>,
    changes: Vec<ChangeKind>,
) -> Result<Record, RecordError> {
    let before = fold(record, node)?;
    let action = Arc::new(Action {
        kind: ActionKind::ByHand,
        changes: changes
            .into_iter()
            .map(|kind| Change {
                kind,
                note: Note::default(),
            })
            .collect(),
        note: Note::default(),
    });
    let new = record.nodes.len();
    let mut after = before.clone();
    apply_action(&mut after, new, &action)?;
    after.history.pop();
    if after == before {
        return Err(RecordError {
            node: Some(new),
            change: None,
            message: "the change by hand changes nothing".into(),
        });
    }
    let mut out = record.clone();
    out.nodes.push(Node {
        set_up_from: None,
        starts_play: false,
        // Left out when it's the node before, as every linear record does.
        parent: (node != new.checked_sub(1)).then_some(node),
        label: None,
        called: false,
        action,
    });
    Ok(out)
}

/// What a move by hand picks up.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "from", rename_all = "camelCase", rename_all_fields = "camelCase")]
#[ts(export)]
pub enum Taken {
    /// One card the record tracks, wherever it is; out of play, one card of a Pokémon leaves the rest.
    Card { card: Id },
    /// The whole Pokémon that has `card` in its stack, with everything on it.
    Pokemon { card: Id },
    /// A card from between the deck's known top and bottom cards; `print` left out: not known which.
    Deck {
        player: Player,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        print: Option<Print>,
    },
}

/// `record` with a card, or a whole Pokémon, moved to `to` by hand at `node`, as `add_by_hand` adds it.
/// Any card goes to any place the table has for one, on its owner's side; what the table can't hold is
/// refused, saying why. What the rules forbid isn't.
///
/// - A whole Pokémon onto another goes on as its Evolution with what was on it still attached, or is
///   attached whole. From the Bench to a taken Active Spot, the two switch.
/// - Into the deck's pool, the deck is shuffled.
/// - A card taken off a Pokémon and put into play is a Pokémon of its own.
pub fn move_by_hand(
    record: &Record,
    node: Option<usize>,
    taken: &Taken,
    to: Zone,
) -> Result<Record, RecordError> {
    let state = fold(record, node)?;
    let changes = move_changes(&state, record.next_card_id(), taken, to).map_err(|message| RecordError {
        node: Some(record.nodes.len()),
        change: None,
        message,
    })?;
    add_by_hand(record, node, changes)
}

fn move_changes(state: &State, new_id: Id, taken: &Taken, to: Zone) -> Result<Vec<ChangeKind>, String> {
    if to == Zone::Pending {
        return Err("a card is only being played while an action goes on".into());
    }
    let named = |id: Id| state.print_of(id).is_some();
    let unnamed = || Err("a card that isn't known can't go where everyone sees it".into());
    let shows = to.is_public() && !(face_down_now(state) && matches!(to, Zone::Active | Zone::Bench));
    let of = |id: Id| in_play(state).find(|(_, pk)| pk.stack.contains(&id));
    let (cards, stack, whole) = match taken {
        Taken::Deck { player, print } => {
            if to == Zone::Deck {
                return already_there();
            }
            if shows && print.is_none() {
                return unnamed();
            }
            check_active(state, *player, to)?;
            check_stadium(state, to)?;
            if let Zone::Stack { on } | Zone::Attached { on } = to {
                of(on).ok_or_else(|| format!("card {on} is not a Pokémon in play"))?;
            }
            return Ok(vec![ChangeKind::FromDeck {
                player: *player,
                cards: vec![NewCard {
                    id: new_id,
                    card: print.clone(),
                }],
                to: at(to),
                seen: None,
            }]);
        }
        Taken::Card { card } => (vec![*card], vec![*card], false),
        Taken::Pokemon { card } => {
            let (_, pk) = of(*card).ok_or_else(|| format!("card {card} is not a Pokémon in play"))?;
            let all = pk.stack.iter().chain(&pk.attached).copied().collect();
            (all, pk.stack.clone(), true)
        }
    };
    let Some(owner) = state.cards.get(&cards[0]).map(|info| info.owner) else {
        return Err(format!("card {} is not in the game any more", cards[0]));
    };
    if shows && !cards.iter().all(|&id| named(id)) {
        return unnamed();
    }
    let card = cards[0];
    if !whole
        && let Some((_, pk)) = of(card)
        && pk.stack.len() == 1
        && !pk.attached.is_empty()
    {
        return Err("the cards attached to it would have no Pokémon: move the whole Pokémon".into());
    }
    let place = |id: Id| place_of(state, id);
    Ok(match to {
        Zone::Active | Zone::Bench => {
            // The whole Pokémon moves, or a card that isn't one yet comes into play as one.
            let (from, pk) = match of(card) {
                Some((from, pk)) if whole || pk.stack.len() == 1 => (from, Some(pk)),
                _ => (to, None),
            };
            match pk {
                Some(_) if from == to => return already_there(),
                Some(_) if to == Zone::Active && state.players[owner as usize].active.is_some() => {
                    vec![ChangeKind::Switch {
                        player: owner,
                        bench: card,
                    }]
                }
                _ => {
                    check_active(state, owner, to)?;
                    // A card of a stack moved to a spot takes the whole Pokémon with it, so one alone
                    // leaves the stack first.
                    let off = pk.is_none() && of(card).is_some();
                    let mut changes = Vec::new();
                    if off {
                        changes.push(moved(cards.clone(), Zone::Pending));
                    }
                    changes.push(moved(vec![card], to));
                    changes
                }
            }
        }
        Zone::Stack { on } | Zone::Attached { on } => {
            let (_, target) = of(on).ok_or_else(|| format!("card {on} is not a Pokémon in play"))?;
            // Named by a card of it that stays: its bottom one, unless that's what moves.
            let Some(&on) = target.stack.iter().find(|id| !cards.contains(id)) else {
                return Err("a Pokémon can't go onto itself".into());
            };
            let onto_stack = matches!(to, Zone::Stack { .. });
            let there = if onto_stack {
                &target.stack
            } else {
                &target.attached
            };
            if there.contains(&card) {
                return already_there();
            }
            if onto_stack {
                let rest: Vec<Id> = cards.iter().copied().filter(|id| !stack.contains(id)).collect();
                let mut changes = vec![moved(stack, Zone::Stack { on })];
                if !rest.is_empty() {
                    changes.push(moved(rest, Zone::Attached { on }));
                }
                changes
            } else {
                vec![moved(cards, Zone::Attached { on })]
            }
        }
        Zone::Deck | Zone::DeckTop | Zone::DeckBottom => {
            let deck = &state.players[owner as usize].deck;
            let there = match to {
                Zone::DeckTop => deck.top.first() == Some(&card),
                Zone::DeckBottom => deck.bottom.last() == Some(&card),
                _ => false,
            };
            if there {
                return already_there();
            }
            let pos = match to {
                Zone::DeckTop => DeckPos::Top,
                Zone::DeckBottom => DeckPos::Bottom,
                _ => DeckPos::Pool,
            };
            let mut owners: Vec<Player> = cards.iter().map(|id| state.cards[id].owner).collect();
            owners.sort_unstable();
            owners.dedup();
            let mut changes = vec![ChangeKind::ToDeck { cards, pos }];
            if to == Zone::Deck {
                changes.extend(owners.into_iter().map(|player| ChangeKind::Shuffle { player }));
            }
            changes
        }
        Zone::Hand | Zone::Discard | Zone::Prizes | Zone::LostZone | Zone::Stadium | Zone::Pending => {
            if place(card) == Some(to) {
                return already_there();
            }
            check_stadium(state, to)?;
            vec![moved(cards, to)]
        }
    })
}

fn already_there<T>() -> Result<T, String> {
    Err("it is already there".into())
}

fn at(zone: Zone) -> Loc {
    Loc { zone, player: None }
}

fn moved(cards: Vec<Id>, to: Zone) -> ChangeKind {
    ChangeKind::Move { cards, to: at(to) }
}

/// The Active Spot holds one Pokémon.
/// The table has one place for a Stadium, and every rule that reads "the Stadium" means that one.
fn check_stadium(state: &State, to: Zone) -> Result<(), String> {
    if to == Zone::Stadium && !state.stadium.is_empty() {
        return Err("a Stadium is already in play: move that one first".into());
    }
    Ok(())
}

fn check_active(state: &State, player: Player, to: Zone) -> Result<(), String> {
    if to == Zone::Active && state.players[player as usize].active.is_some() {
        return Err("the Active Spot is taken".into());
    }
    Ok(())
}

/// Every Pokémon in play, with its spot.
fn in_play(state: &State) -> impl Iterator<Item = (Zone, &Pokemon)> {
    state.players.iter().flat_map(|p| {
        let bench = p.bench.iter().map(|pk| (Zone::Bench, pk));
        p.active.iter().map(|pk| (Zone::Active, pk)).chain(bench)
    })
}

/// The pile a card is in, for a card that isn't in play on a Pokémon or in the deck.
fn place_of(state: &State, id: Id) -> Option<Zone> {
    if state.stadium.contains(&id) {
        return Some(Zone::Stadium);
    }
    state.players.iter().find_map(|p| {
        let piles = [
            (&p.hand, Zone::Hand),
            (&p.discard, Zone::Discard),
            (&p.prizes, Zone::Prizes),
            (&p.lost_zone, Zone::LostZone),
        ];
        piles
            .into_iter()
            .find(|(pile, _)| pile.contains(&id))
            .map(|(_, zone)| zone)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::testing::*;
    use crate::engine::{ChoiceKind, Command, Pause, Reason, Session};
    use crate::game::check;
    use crate::game::queries::{
        ability_named_used_this_turn, energy_attached_this_turn, knocked_out_by_attack_damage,
        knocked_out_last_turn, retreated_this_turn, stadium_used_this_turn, supporter_played_this_turn,
    };

    const ABRA: &str = "MEG-54";
    const KADABRA: &str = "MEG-55";
    const PSYCHIC: &str = "MEE-5";
    const MAKUHITA: &str = "MEG-72"; // 80 HP, retreat cost 2

    fn active(s: &Session, player: usize) -> Id {
        s.state().players[player].active.as_ref().unwrap().stack[0]
    }

    fn add(pokemon: Id, count: u32) -> Vec<ChangeKind> {
        vec![ChangeKind::Counters { pokemon, count }]
    }

    fn remove(pokemon: Id, amount: u32) -> Vec<ChangeKind> {
        vec![ChangeKind::Heal { pokemon, amount }]
    }

    /// The damage counters on `player`'s Active at `node`.
    fn on_active(record: &Record, node: usize, player: usize) -> u32 {
        let state = fold(record, Some(node)).unwrap();
        state.players[player].active.as_ref().unwrap().counters
    }

    /// The session's record with these changes by hand at its end, played on from there.
    fn by_hand(s: &Session, changes: Vec<ChangeKind>) -> Session<'static> {
        let record = s.record();
        let record = add_by_hand(record, Some(record.nodes.len() - 1), changes).unwrap();
        let last = record.nodes.len() - 1;
        Session::at(cards(), record, Some(last), s.passive(), 1).unwrap()
    }

    #[test]
    fn at_the_end_of_a_line_counters_added_and_removed_extend_it() {
        let s = facing(&[MAKUHITA], 0, &[MAKUHITA], 0);
        let (record, theirs) = (s.record(), active(&s, 1));
        let end = record.nodes.len() - 1;
        let added = add_by_hand(record, Some(end), add(theirs, 5)).unwrap();
        let removed = add_by_hand(&added, Some(end + 1), remove(theirs, 20)).unwrap();
        assert_eq!(removed.main_line_end(), Some(end + 2));
        assert_eq!(removed.nodes[end + 1].action.kind, ActionKind::ByHand);
        assert_eq!(on_active(&removed, end + 1, 1), 5);
        assert_eq!(on_active(&removed, end + 2, 1), 3);
        assert_eq!(check(&removed), []);
    }

    #[test]
    fn anywhere_else_they_start_a_branch_and_the_game_is_unchanged() {
        let s = facing(&[MAKUHITA], 0, &[MAKUHITA], 0);
        let (record, yours) = (s.record(), active(&s, 0));
        let end = record.nodes.len() - 1;
        let branched = add_by_hand(record, Some(end - 1), add(yours, 2)).unwrap();
        assert_eq!(branched.nodes[..=end], record.nodes[..]);
        assert_eq!(branched.main_line_end(), Some(end));
        assert_eq!(branched.parent_of(end + 1), Some(end - 1));
        assert_eq!(on_active(&branched, end, 0), 0);
        assert_eq!(on_active(&branched, end + 1, 0), 2);
        // The next one goes on along the branch.
        let on = add_by_hand(&branched, Some(end + 1), add(yours, 1)).unwrap();
        assert_eq!(on.parent_of(end + 2), Some(end + 1));
        assert_eq!(on_active(&on, end + 2, 0), 3);
    }

    #[test]
    fn a_change_that_cannot_be_made_is_refused_with_why() {
        let s = facing(&[MAKUHITA], 0, &[MAKUHITA], 0);
        let (record, theirs) = (s.record(), active(&s, 1));
        let end = record.nodes.len() - 1;
        let refused = |node: Option<usize>, changes| add_by_hand(record, node, changes).unwrap_err().message;
        let in_hand = s.state().players[0].hand[0];
        assert_eq!(
            refused(Some(end), add(in_hand, 1)),
            format!("card {in_hand} is not a Pokémon in play")
        );
        // Nothing in play yet at the start.
        assert_eq!(
            refused(None, add(theirs, 1)),
            format!("card {theirs} is not a Pokémon in play")
        );
        let nothing = "the change by hand changes nothing";
        assert_eq!(refused(Some(end), remove(theirs, 10)), nothing);
        assert_eq!(refused(Some(end), add(theirs, 0)), nothing);
        assert_eq!(refused(Some(end), Vec::new()), nothing);
        assert_eq!(
            refused(Some(end + 9), add(theirs, 1)),
            format!("no node {}", end + 9)
        );
    }

    #[test]
    fn a_change_by_hand_uses_none_of_the_turns_limits() {
        // Nothing used yet, then with the turn's Energy attached: every command the rules allow
        // or refuse is the same after counters go on and come off.
        let mut s = facing_going_second(&[MAKUHITA, PSYCHIC, BLANK_SUPPORTER], 0, &[MAKUHITA], 0);
        for _ in 0..2 {
            let yours = active(&s, 0);
            let after = by_hand(&by_hand(&s, add(yours, 2)), remove(yours, 10));
            assert_eq!(after.legal_commands(), s.legal_commands());
            let limits = |s: &Session| {
                (
                    energy_attached_this_turn(s.state(), 0),
                    supporter_played_this_turn(s.state(), cards(), 0),
                    retreated_this_turn(s.state(), 0),
                )
            };
            assert_eq!(limits(&after), limits(&s));
            if let Some((attach, _)) = s
                .legal_commands()
                .into_iter()
                .find(|(c, ok)| ok.is_ok() && matches!(c, Command::AttachEnergy { .. }))
            {
                s.submit(attach).unwrap();
            }
        }
        assert!(energy_attached_this_turn(s.state(), 0));
    }

    #[test]
    fn an_ability_waiting_on_an_evolution_still_waits_after_a_change_by_hand() {
        // Kadabra's Psychic Draw: "When you play this Pokémon from your hand to evolve 1 of your
        // Pokémon during your turn, you may draw 2 cards."
        let hand = [ABRA, KADABRA, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC];
        let deck = vec![(ABRA.into(), 4), (KADABRA.into(), 4), (PSYCHIC.into(), 52)];
        let mut s = your_turn_1(deck, &hand, 0, &[PSYCHIC; 6], PSYCHIC);
        next_turn(&mut s, PSYCHIC);
        let onto = active(&s, 0);
        let card = in_hand(&s, KADABRA)[0];
        s.submit(Command::Evolve { card, onto }).unwrap();
        assert!(matches!(s.pause(), Pause::Choice(c) if c.kind == ChoiceKind::May));
        let after = by_hand(&s, add(active(&s, 1), 1));
        assert_eq!(after.pause(), s.pause());
    }

    #[test]
    fn correcting_an_attacks_damage_by_hand_leaves_the_knock_out_the_attacks() {
        // docs/adding-plays.md: "Tap the damage to correct it; the correction is By hand."
        let s = facing(&[MAKUHITA], 0, &[MAKUHITA], 0);
        let (yours, theirs) = (active(&s, 0), active(&s, 1));
        // The attack as an import writes it, its Knock Out not written yet, then a change by hand.
        let corrected = |changes: Vec<ChangeKind>| {
            let note = Note::default;
            let mut record = s.record().clone();
            record.nodes.push(Node {
                set_up_from: None,
                starts_play: false,
                parent: None,
                label: None,
                called: false,
                action: Arc::new(Action {
                    kind: ActionKind::Attack {
                        player: 0,
                        pokemon: yours,
                        attack: 0,
                        from: None,
                    },
                    changes: changes
                        .into_iter()
                        .map(|kind| Change { kind, note: note() })
                        .collect(),
                    note: note(),
                }),
            });
            let attack = record.nodes.len() - 1;
            let record = add_by_hand(&record, Some(attack), add(theirs, 1)).unwrap();
            let state = fold(&record, Some(attack + 1)).unwrap();
            knocked_out_by_attack_damage(&state, theirs, state.history.len()).map(|k| k.attacker)
        };
        let hit = ChangeKind::Damage {
            pokemon: theirs,
            amount: 70,
        };
        assert_eq!(corrected(vec![hit]), Some(yours));
        // Counters by hand are never themselves an attack's damage.
        assert_eq!(corrected(Vec::new()), None);
    }

    /// The session's record with a card moved by hand at its end, played on from there.
    fn moved_by_hand(s: &Session, taken: Taken, to: Zone) -> Session<'static> {
        try_move(s, taken, to).unwrap()
    }

    fn try_move(s: &Session, taken: Taken, to: Zone) -> Result<Session<'static>, String> {
        let end = s.record().nodes.len() - 1;
        let record = move_by_hand(s.record(), Some(end), &taken, to).map_err(|e| e.message)?;
        assert_eq!(check(&record), []);
        Ok(Session::at(cards(), record, Some(end + 1), s.passive(), 1).unwrap())
    }

    const TOOL: &str = HEAVY_TOOL;
    const LUNATONE: &str = "ASC-105";

    /// Your Makuhita Active and Abra Benched, theirs Makuhita Active, with a card of yours in every place
    /// the table has: each `(where, card)`. The Abra has a Kadabra on it, an Energy and a Tool attached.
    fn a_card_everywhere() -> (Session<'static>, Vec<(Zone, Id)>) {
        let hand = [MAKUHITA, ABRA, KADABRA, PSYCHIC, TOOL, PLAIN_STADIUM, BLANK_ITEM];
        let s = your_turn_1(
            vec![
                (MAKUHITA.into(), 30),
                (ABRA.into(), 4),
                (KADABRA.into(), 4),
                (PSYCHIC.into(), 10),
                (TOOL.into(), 4),
                (PLAIN_STADIUM.into(), 4),
                (BLANK_ITEM.into(), 4),
            ],
            &hand,
            1,
            &[MAKUHITA; 6],
            MAKUHITA,
        );
        let abra = s.state().players[0].bench[0].stack[0];
        let mut s = s;
        let from_deck = |print: &str| Taken::Deck {
            player: 0,
            print: Some(print.into()),
        };
        let mut placed = vec![(Zone::Bench, abra)];
        for zone in Zone::every(abra) {
            let print = match zone {
                Zone::Active | Zone::Bench | Zone::Pending | Zone::Deck => continue,
                Zone::Stadium => PLAIN_STADIUM,
                Zone::Stack { .. } => KADABRA,
                Zone::Attached { .. } => TOOL,
                _ => PSYCHIC,
            };
            s = moved_by_hand(&s, from_deck(print), zone);
            placed.push((zone, s.record().next_card_id() - 1));
        }
        placed.push((Zone::Active, active(&s, 0)));
        // Nothing leaves a card being played but a record that stops there.
        let item = in_hand(&s, BLANK_ITEM)[0];
        let s = with_changes(&s, vec![moved(vec![item], Zone::Pending)]);
        placed.push((Zone::Pending, item));
        (s, placed)
    }

    /// Where a card is, read off the table.
    fn where_is(state: &State, id: Id) -> Option<Zone> {
        let me = &state.players[state.cards.get(&id)?.owner as usize];
        for pk in state.players.iter().flat_map(|p| p.active.iter().chain(&p.bench)) {
            if pk.attached.contains(&id) {
                return Some(Zone::Attached { on: pk.stack[0] });
            }
            if pk.stack[1..].contains(&id) {
                return Some(Zone::Stack { on: pk.stack[0] });
            }
        }
        [
            (me.hand.clone(), Zone::Hand),
            (me.discard.clone(), Zone::Discard),
            (me.prizes.clone(), Zone::Prizes),
            (me.lost_zone.clone(), Zone::LostZone),
            (me.pending.clone(), Zone::Pending),
            (state.stadium.clone(), Zone::Stadium),
            (me.deck.top.clone(), Zone::DeckTop),
            (me.deck.bottom.clone(), Zone::DeckBottom),
            (me.active.iter().map(|p| p.stack[0]).collect(), Zone::Active),
            (me.bench.iter().map(|p| p.stack[0]).collect(), Zone::Bench),
        ]
        .into_iter()
        .find(|(ids, _)| ids.contains(&id))
        .map(|(_, zone)| zone)
    }

    /// How many cards of the player's there are, tracked or not.
    fn cards_of(state: &State, player: Player) -> usize {
        let tracked = state.cards.values().filter(|c| c.owner == player).count();
        tracked + state.players[player as usize].deck.count as usize
    }

    #[test]
    fn a_card_goes_from_every_place_to_every_place_or_is_refused_with_why() {
        let (s, placed) = a_card_everywhere();
        let abra = placed[0].1;
        for zone in Zone::every(abra).filter(|&z| z != Zone::Deck) {
            assert!(placed.iter().any(|&(z, _)| z == zone), "no card in {zone:?}");
        }
        let mut sources: Vec<(Zone, Taken)> = placed
            .iter()
            .map(|&(zone, card)| (zone, Taken::Card { card }))
            .collect();
        let print = Some(PSYCHIC.to_string());
        sources.push((Zone::Deck, Taken::Deck { player: 0, print }));
        let (mut worked, mut refused) = (0, 0);
        for (from, taken) in sources {
            for to in Zone::every(abra) {
                let onto_abra = matches!(to, Zone::Stack { .. } | Zone::Attached { .. });
                let why = match (from, to) {
                    (_, Zone::Pending) => Some("a card is only being played while an action goes on"),
                    // The Abra is taken from under its Kadabra, which stays: a Pokémon of its own on the
                    // Bench, or attached to the Kadabra. It is in that Pokémon's stack already.
                    (Zone::Bench, Zone::Bench | Zone::Attached { .. }) => None,
                    (Zone::Bench, Zone::Stack { .. }) => Some("it is already there"),
                    (from, to) if from == to => Some("it is already there"),
                    (_, Zone::Active) => Some("the Active Spot is taken"),
                    (_, Zone::Stadium) => Some("a Stadium is already in play: move that one first"),
                    _ => None,
                };
                let got = try_move(&s, taken.clone(), to);
                if let Some(why) = why {
                    assert_eq!(got.err().as_deref(), Some(why), "{from:?} to {to:?}");
                    refused += 1;
                    continue;
                }
                let after = got.unwrap_or_else(|e| panic!("{from:?} to {to:?}: {e}"));
                worked += 1;
                let state = after.state();
                assert_eq!(cards_of(state, 0), 60, "{from:?} to {to:?}");
                let id = match &taken {
                    Taken::Card { card } | Taken::Pokemon { card } => *card,
                    Taken::Deck { .. } => after.record().next_card_id() - 1,
                };
                let to_pool = to == Zone::Deck;
                match where_is(state, id) {
                    None => assert!(to_pool, "{from:?} to {to:?}: nowhere"),
                    // The Abra itself put on its Kadabra or attached to it: that is the Pokémon now.
                    Some(Zone::Stack { .. }) => assert!(matches!(to, Zone::Stack { .. })),
                    Some(Zone::Attached { .. }) => assert!(matches!(to, Zone::Attached { .. })),
                    Some(there) => assert_eq!(there, to, "from {from:?}"),
                }
                // The rest of the Pokémon stays as it was, less the card.
                if !matches!(from, Zone::Bench) && !onto_abra {
                    let on = |s: &State| {
                        let pk = s.players[0].bench.iter().find(|p| p.stack[0] == abra).unwrap();
                        let all = pk.stack.iter().chain(&pk.attached).copied();
                        all.filter(|&c| c != id).collect::<Vec<_>>()
                    };
                    assert_eq!(on(state), on(s.state()), "{from:?} to {to:?}");
                }
            }
        }
        assert!(worked > 100 && refused > 20, "{worked} worked, {refused} refused");
    }

    #[test]
    fn a_whole_pokemon_goes_to_every_place_with_what_is_on_it() {
        let (s, placed) = a_card_everywhere();
        let (abra, yours, theirs) = (placed[0].1, active(&s, 0), active(&s, 1));
        let pk = s.state().players[0].bench[0].clone();
        assert_eq!((pk.stack.len(), pk.attached.len()), (2, 1));
        let damaged = by_hand(&s, add(abra, 3));
        for on in [yours, theirs, abra] {
            for to in Zone::every(on) {
                let got = try_move(&damaged, Taken::Pokemon { card: pk.stack[1] }, to);
                let onto = matches!(to, Zone::Stack { .. } | Zone::Attached { .. });
                let why = match to {
                    Zone::Pending => Some("a card is only being played while an action goes on"),
                    Zone::Bench => Some("it is already there"),
                    Zone::Stadium => Some("a Stadium is already in play: move that one first"),
                    _ if onto && on == abra => Some("a Pokémon can't go onto itself"),
                    _ => None,
                };
                if let Some(why) = why {
                    assert_eq!(got.err().as_deref(), Some(why), "to {to:?}");
                    continue;
                }
                let after = got.unwrap_or_else(|e| panic!("to {to:?}: {e}"));
                let state = after.state();
                assert_eq!(cards_of(state, 0), 60, "to {to:?}");
                if to == Zone::Active {
                    // The two switched, each with what was on it.
                    let now = state.players[0].active.as_ref().unwrap();
                    assert_eq!(
                        (&now.stack, &now.attached, now.counters),
                        (&pk.stack, &pk.attached, 3)
                    );
                    assert_eq!(state.players[0].bench[0].stack, [yours]);
                    continue;
                }
                assert!(state.players[0].bench.is_empty(), "to {to:?}");
                let there = |id: &Id| match (where_is(state, *id), to) {
                    (None, Zone::Deck) => true,
                    // On as its Evolution: what was attached to it is attached to the Pokémon it's on.
                    (Some(Zone::Attached { .. }), Zone::Stack { .. }) => pk.attached.contains(id),
                    (there, _) => there == Some(to),
                };
                assert!(pk.stack.iter().chain(&pk.attached).all(there), "to {to:?}");
            }
        }
    }

    #[test]
    fn a_card_no_one_knows_goes_only_where_it_stays_hidden() {
        let (s, _) = a_card_everywhere();
        let theirs = active(&s, 1);
        for to in Zone::every(theirs) {
            let unknown = Taken::Deck {
                player: 1,
                print: None,
            };
            let hidden = matches!(to, Zone::Hand | Zone::DeckTop | Zone::DeckBottom | Zone::Prizes);
            match try_move(&s, unknown, to) {
                Ok(after) => {
                    assert!(hidden, "to {to:?}");
                    assert_eq!(cards_of(after.state(), 1), 60);
                }
                Err(_) => assert!(!hidden, "to {to:?}"),
            }
        }
    }

    #[test]
    fn a_pokemon_with_cards_attached_is_not_taken_from_under_them() {
        let s = facing(&[MAKUHITA, PSYCHIC], 0, &[MAKUHITA], 0);
        let (yours, energy) = (active(&s, 0), in_hand(&s, PSYCHIC)[0]);
        let s = moved_by_hand(&s, Taken::Card { card: energy }, Zone::Attached { on: yours });
        assert_eq!(
            try_move(&s, Taken::Card { card: yours }, Zone::Discard)
                .err()
                .unwrap(),
            "the cards attached to it would have no Pokémon: move the whole Pokémon"
        );
        let s = moved_by_hand(&s, Taken::Pokemon { card: yours }, Zone::Discard);
        assert_eq!(s.state().players[0].discard, [yours, energy]);
    }

    /// Your turn 2 going first, Abra Active: Abra, Kadabra, Alakazam and Energy in the hand.
    fn on_turn_2() -> Session<'static> {
        let hand = [ABRA, KADABRA, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC, ABRA];
        let deck = vec![(ABRA.into(), 4), (KADABRA.into(), 4), (PSYCHIC.into(), 52)];
        let mut s = your_turn_1(deck, &hand, 0, &[PSYCHIC; 6], PSYCHIC);
        next_turn(&mut s, KADABRA);
        s
    }

    fn may_evolve(s: &Session, onto: Id) -> Result<(), Reason> {
        let card = in_hand(s, KADABRA)[0];
        let mut commands = s.legal_commands().into_iter();
        commands
            .find(|(c, _)| *c == Command::Evolve { card, onto })
            .unwrap()
            .1
    }

    #[test]
    fn a_pokemon_put_onto_the_bench_by_hand_evolves_only_from_that_players_next_turn() {
        let s = on_turn_2();
        // It counts from when it was put there, wherever it came from: the hand, or the deck.
        let from_deck = Taken::Deck {
            player: 0,
            print: Some(ABRA.into()),
        };
        let in_hand_now = in_hand(&s, ABRA)[0];
        for taken in [Taken::Card { card: in_hand_now }, from_deck] {
            let mut s = moved_by_hand(&s, taken, Zone::Bench);
            let benched = s.state().players[0].bench[0].stack[0];
            assert_eq!(may_evolve(&s, active(&s, 0)), Ok(()));
            assert_eq!(may_evolve(&s, benched), Err(Reason::PutIntoPlayThisTurn));
            next_turn(&mut s, PSYCHIC);
            assert_eq!(may_evolve(&s, benched), Ok(()));
        }
    }

    #[test]
    fn an_energy_attached_by_hand_leaves_the_turns_attachment() {
        let s = on_turn_2();
        let yours = active(&s, 0);
        let [first, second, ..] = in_hand(&s, PSYCHIC)[..] else {
            panic!("two Energy in hand");
        };
        let mut s = moved_by_hand(&s, Taken::Card { card: first }, Zone::Attached { on: yours });
        assert!(!energy_attached_this_turn(s.state(), 0));
        s.submit(Command::AttachEnergy {
            card: second,
            onto: yours,
        })
        .unwrap();
        assert!(energy_attached_this_turn(s.state(), 0));
        assert_eq!(attached_to(&s, yours), [first, second]);
        // Moved off by hand, the turn's attachment is still used.
        let s = moved_by_hand(&s, Taken::Card { card: second }, Zone::Hand);
        assert!(energy_attached_this_turn(s.state(), 0));
    }

    #[test]
    fn a_pokemon_put_onto_the_bench_by_hand_fires_no_ability() {
        // Risky Ruins: "Whenever any player puts a Basic non-Darkness Pokémon onto their Bench during their
        // turn, place 2 damage counters on that Pokémon." A change by hand is only the change.
        let s = facing(&[MAKUHITA, "MEG-127", MAKUHITA], 0, &[MAKUHITA], 0);
        let ruins = in_hand(&s, "MEG-127")[0];
        let s = moved_by_hand(&s, Taken::Card { card: ruins }, Zone::Stadium);
        let [card, other, ..] = in_hand(&s, MAKUHITA)[..] else {
            panic!("two Makuhita in hand");
        };
        let mut s = moved_by_hand(&s, Taken::Card { card }, Zone::Bench);
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(s.state().players[0].bench[0].counters, 0);
        // Played, it does fire.
        s.submit(Command::PlayBasic { card: other }).unwrap();
        assert_eq!(s.state().players[0].bench[1].counters, 2);
    }

    #[test]
    fn an_ability_waiting_is_gone_with_the_card_a_change_by_hand_took_off() {
        let mut s = on_turn_2();
        let (onto, card) = (active(&s, 0), in_hand(&s, KADABRA)[0]);
        s.submit(Command::Evolve { card, onto }).unwrap();
        assert!(matches!(s.pause(), Pause::Choice(c) if c.kind == ChoiceKind::May));
        for to in [Zone::Hand, Zone::Bench] {
            let after = moved_by_hand(&s, Taken::Card { card }, to);
            assert_eq!(after.pause(), &Pause::Commands(0), "{to:?}");
        }
    }

    #[test]
    fn a_card_put_into_the_prizes_from_the_hand_is_known_there_and_not_in_the_deck() {
        // Your own record before your first deck search: one Kadabra in hand of 4. Put into the prizes, 3
        // are left that could be in the deck or among the 6 unknown prizes.
        let s = as_you_saw_it(&on_turn_2(), 0);
        let own = |s: &Session| {
            let end = s.record().nodes.len() - 1;
            let k = crate::game::knowledge(s.record(), Some(end), 0).unwrap();
            let own = k.players[0].own_deck.clone().unwrap();
            let kadabra = |list: &crate::game::record::Contents| {
                list.iter().find(|(p, _)| p == KADABRA).map_or(0, |&(_, n)| n)
            };
            let shown = k.players[0].prizes.iter().filter(|c| c.card.is_some()).count();
            (
                kadabra(&own.not_seen_yet) + kadabra(&own.known_in_deck),
                own.split_prizes,
                shown,
            )
        };
        let held = in_hand(&s, KADABRA).len() as u32;
        assert_eq!(own(&s), (4 - held, 6, 0));
        let card = in_hand(&s, KADABRA)[0];
        let s = moved_by_hand(&s, Taken::Card { card }, Zone::Prizes);
        assert_eq!(own(&s), (4 - held, 6, 1));
        // Out again, everything is as it was.
        let s = moved_by_hand(&s, Taken::Card { card }, Zone::Hand);
        assert_eq!(own(&s), (4 - held, 6, 0));
    }

    #[test]
    fn a_prize_put_back_by_hand_is_known_to_the_odds_too() {
        // Your own record before your first deck search, all 6 prizes named by it (as a Live import may
        // have them). One taken out by hand and put back: you know that one, and none of the rest.
        let s = as_you_saw_it(&on_turn_2(), 6);
        let card = s.state().players[0].prizes[0];
        let s = moved_by_hand(&s, Taken::Card { card }, Zone::Hand);
        let s = moved_by_hand(&s, Taken::Card { card }, Zone::Prizes);
        let end = Some(s.record().nodes.len() - 1);
        let known = crate::game::as_they_knew_it(s.record(), end, 0).unwrap();
        let state = fold(&known, end).unwrap();
        for &id in &state.players[0].prizes {
            assert_eq!(state.print_of(id).is_some(), id == card, "{id}");
        }
    }

    #[test]
    fn a_card_put_into_the_prizes_from_the_deck_is_known_to_its_owner_only() {
        let s = on_turn_2();
        let print = Some(KADABRA.to_string());
        let s = moved_by_hand(&s, Taken::Deck { player: 0, print }, Zone::Prizes);
        let card = s.record().next_card_id() - 1;
        for viewer in [0, 1] {
            let seen = crate::game::project(s.record(), viewer).unwrap();
            let state = fold(&seen, Some(seen.nodes.len() - 1)).unwrap();
            assert_eq!(state.print_of(card).is_some(), viewer == 0);
        }
    }

    #[test]
    fn a_pokemon_whose_basic_was_taken_from_under_it_by_hand_is_still_the_one_that_was_hit_or_attacked() {
        // Spiky Energy: "If the Pokémon this card is attached to is in the Active Spot and is damaged by an
        // attack from your opponent's Pokémon …, put 2 damage counters on the Attacking Pokémon."
        const SPIKY: &str = "JTG-159";
        let s = facing(&[ABRA, KADABRA, SPIKY], 0, &[ABRA, KADABRA], 0);
        let s = with_on_active(&with_on_active(&s, 0, &[KADABRA, SPIKY]), 1, &[KADABRA]);
        let (yours, theirs) = (active(&s, 0), active(&s, 1));
        let record = written(s.record().clone(), ActionKind::EndTurn { player: 0 }, Vec::new());
        let record = written(record, ActionKind::StartTurn { player: 1 }, Vec::new());
        let attack = ActionKind::Attack {
            player: 1,
            pokemon: theirs,
            attack: 0,
            from: None,
        };
        let hit = ChangeKind::Damage {
            pokemon: yours,
            amount: 10,
        };
        let record = written(record, attack, vec![hit]);
        let end = record.nodes.len() - 1;
        for taken in [vec![], vec![yours], vec![theirs], vec![yours, theirs]] {
            let mut record = record.clone();
            for &card in &taken {
                let last = Some(record.nodes.len() - 1);
                record = move_by_hand(&record, last, &Taken::Card { card }, Zone::Hand).unwrap();
            }
            let last = record.nodes.len() - 1;
            let s = Session::at(cards(), record, Some(last), None, 1).unwrap();
            let attacker = fold(s.record(), Some(last)).unwrap().players[1]
                .active
                .as_ref()
                .unwrap()
                .stack[0];
            let counters = s.record().nodes[end + 1..]
                .iter()
                .find_map(|n| match n.action.kind {
                    ActionKind::Trigger { .. } => Some(n.action.changes[0].kind.clone()),
                    _ => None,
                });
            let expected = ChangeKind::Counters {
                pokemon: attacker,
                count: 2,
            };
            assert_eq!(counters, Some(expected), "without {taken:?}");
        }
    }

    #[test]
    fn a_second_attack_is_still_open_to_the_attacker_whose_basic_was_taken_from_under_it() {
        // Festival Lead: "If Festival Grounds is in play, this Pokémon may use an attack it has twice."
        let [goldeen, seaking, water, grounds] = ["PRE-20", "PRE-21", "MEE-3", "PRE-108"];
        let s = facing_going_second(&[goldeen, seaking, water, grounds], 0, &[MAKUHITA], 0);
        let mut s = with_on_active(&s, 0, &[seaking, water]);
        let card = in_hand(&s, grounds)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        s.submit(Command::Attack { attack: 0 }).unwrap();
        s.call(crate::engine::Outcome::Cards(prints(&[MAKUHITA, MAKUHITA])))
            .unwrap();
        let may = |s: &Session| {
            let legal = s.legal_commands();
            legal
                .iter()
                .any(|(c, v)| matches!(c, Command::Attack { .. }) && v.is_ok())
        };
        assert!(may(&s));
        let basic = active(&s, 0);
        assert!(may(&moved_by_hand(&s, Taken::Card { card: basic }, Zone::Hand)));
    }

    /// The card shuffled into its owner's deck by hand: the record no longer tracks it.
    fn shuffled_away(s: &Session, card: Id) -> Session<'static> {
        let after = moved_by_hand(s, Taken::Card { card }, Zone::Deck);
        assert!(!after.state().cards.contains_key(&card));
        after
    }

    /// The record with one more action written after its last, nothing played on from it.
    fn written(mut record: Record, kind: ActionKind, changes: Vec<ChangeKind>) -> Record {
        let note = Note::default;
        let changes = changes.into_iter().map(|kind| Change { kind, note: note() });
        record.nodes.push(Node {
            set_up_from: None,
            starts_play: false,
            parent: None,
            label: None,
            called: false,
            action: Arc::new(Action {
                kind,
                changes: changes.collect(),
                note: note(),
            }),
        });
        record
    }

    /// Whole and settled at the end of the record, as a solver reads it.
    fn both_ways(s: &Session, what: impl Fn(&State) -> bool) -> [bool; 2] {
        let mut settled = s.state().clone();
        settled.settle();
        [what(s.state()), what(&settled)]
    }

    #[test]
    fn a_supporter_shuffled_away_by_hand_was_still_played_this_turn() {
        let mut s = facing_going_second(&[MAKUHITA, BLANK_SUPPORTER, BLANK_SUPPORTER], 0, &[MAKUHITA], 0);
        let card = in_hand(&s, BLANK_SUPPORTER)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        for s in [
            moved_by_hand(&s, Taken::Card { card }, Zone::Hand),
            shuffled_away(&s, card),
        ] {
            assert_eq!(
                both_ways(&s, |s| supporter_played_this_turn(s, cards(), 0)),
                [true; 2]
            );
        }
    }

    #[test]
    fn a_pokemon_knocked_out_then_shuffled_away_by_hand_was_still_knocked_out_last_turn() {
        let s = facing(&[MAKUHITA], 0, &[MAKUHITA], 1);
        let (theirs, end_turn) = (active(&s, 1), ActionKind::EndTurn { player: 0 });
        let s = with_action(&s, ActionKind::KnockOut { pokemon: theirs });
        let s = shuffled_away(&s, theirs);
        let record = with_action(&s, end_turn).record().clone();
        let mut state = fold(&record, Some(record.nodes.len() - 1)).unwrap();
        let start = Arc::new(Action {
            kind: ActionKind::StartTurn { player: 1 },
            changes: Vec::new(),
            note: Note::default(),
        });
        apply_action(&mut state, record.nodes.len(), &start).unwrap();
        assert_eq!(knocked_out_last_turn(&state, 1), Some(true));
        assert_eq!(knocked_out_last_turn(&state, 0), Some(false));
        state.settle();
        assert_eq!(knocked_out_last_turn(&state, 1), Some(true));
    }

    #[test]
    fn a_named_ability_used_by_a_pokemon_shuffled_away_by_hand_was_still_used() {
        // Lunatone: "You can't use more than 1 Lunar Cycle Ability each turn."
        let s = facing_going_second(&[MAKUHITA, LUNATONE], 0, &[MAKUHITA], 0);
        let card = in_hand(&s, LUNATONE)[0];
        let s = moved_by_hand(&s, Taken::Card { card }, Zone::Bench);
        let pokemon = card;
        let s = shuffled_away(
            &with_action(&s, ActionKind::UseAbility { player: 0, pokemon }),
            card,
        );
        let used = |s: &State| ability_named_used_this_turn(s, cards(), 0, "Lunar Cycle");
        assert_eq!(both_ways(&s, used), [true; 2]);
    }

    #[test]
    fn a_stadium_used_then_taken_out_and_put_back_by_hand_is_another_stadium() {
        let s = facing(&[MAKUHITA, PLAIN_STADIUM], 0, &[MAKUHITA], 0);
        let card = in_hand(&s, PLAIN_STADIUM)[0];
        let s = moved_by_hand(&s, Taken::Card { card }, Zone::Stadium);
        let s = with_action(&s, ActionKind::UseStadium { player: 0, card });
        let used = |s: &State| stadium_used_this_turn(s, 0, card);
        assert_eq!(both_ways(&s, used), [true; 2]);
        let s = moved_by_hand(&s, Taken::Card { card }, Zone::Hand);
        let s = moved_by_hand(&s, Taken::Card { card }, Zone::Stadium);
        assert_eq!(both_ways(&s, used), [false; 2]);
    }

    #[test]
    fn an_attacks_lockout_outlasts_the_attacker_shuffled_away_by_hand() {
        // Budew's Itchy Pollen: "During your opponent's next turn, they can't play any Item cards from
        // their hand."
        let s = facing(&[MAKUHITA, BLANK_ITEM], 0, &["ASC-16", MAKUHITA], 1);
        let theirs = active(&s, 1);
        let act = |record: Record, kind: ActionKind| written(record, kind, Vec::new());
        let record = act(s.record().clone(), ActionKind::EndTurn { player: 0 });
        let record = act(record, ActionKind::StartTurn { player: 1 });
        let attack = ActionKind::Attack {
            player: 1,
            pokemon: theirs,
            attack: 0,
            from: None,
        };
        let record = act(record, attack);
        let end = Some(record.nodes.len() - 1);
        let gone = move_by_hand(&record, end, &Taken::Pokemon { card: theirs }, Zone::Deck).unwrap();
        for record in [record, gone] {
            let record = act(record, ActionKind::EndTurn { player: 1 });
            let record = act(record, ActionKind::StartTurn { player: 0 });
            let state = fold(&record, Some(record.nodes.len() - 1)).unwrap();
            let start = record.start.clone();
            let s = Session::on_table(cards(), start, crate::game::Viewer::All, state, 0);
            assert!(s.lockouts(0).items);
        }
    }

    #[test]
    fn damage_that_hit_a_pokemon_is_not_the_one_put_in_its_place_by_hand() {
        let s = facing(&[MAKUHITA], 0, &[MAKUHITA], 0);
        let (yours, theirs) = (active(&s, 0), active(&s, 1));
        let attack = ActionKind::Attack {
            player: 0,
            pokemon: yours,
            attack: 0,
            from: None,
        };
        let hit = ChangeKind::Damage {
            pokemon: theirs,
            amount: 30,
        };
        let mut record = written(s.record().clone(), attack, vec![hit]);
        let mut by = |to: Zone, on: &str| {
            let end = record.nodes.len() - 1;
            let taken = match on {
                "it" => Taken::Card { card: theirs },
                print => Taken::Deck {
                    player: 1,
                    print: Some(print.into()),
                },
            };
            record = move_by_hand(&record, Some(end), &taken, to).unwrap();
            let state = fold(&record, Some(end + 1)).unwrap();
            let bottom = state.players[1].active.as_ref().map(|pk| pk.stack[0]);
            bottom.and_then(|b| knocked_out_by_attack_damage(&state, b, state.history.len()))
        };
        // Another card put on it, then the first taken from under: still the Pokémon that was hit.
        assert!(by(Zone::Stack { on: theirs }, MAKUHITA).is_some());
        assert!(by(Zone::Hand, "it").is_some());
        // The card that was hit, back in play, is another Pokémon.
        assert!(by(Zone::Bench, "it").is_some());
        let end = record.nodes.len() - 1;
        let state = fold(&record, Some(end)).unwrap();
        assert!(knocked_out_by_attack_damage(&state, theirs, state.history.len()).is_none());
    }

    #[test]
    fn a_card_that_is_no_pokemon_can_be_put_where_one_goes() {
        // What the rules forbid isn't refused: an Energy as a Pokémon, on the Bench or Active.
        let s = facing(&[MAKUHITA, PSYCHIC], 0, &[MAKUHITA], 0);
        let (yours, energy) = (active(&s, 0), in_hand(&s, PSYCHIC)[0]);
        let benched = moved_by_hand(&s, Taken::Card { card: energy }, Zone::Bench);
        benched.legal_commands();
        let record = move_by_hand(
            s.record(),
            Some(s.record().nodes.len() - 1),
            &Taken::Pokemon { card: yours },
            Zone::Hand,
        )
        .unwrap();
        let end = record.nodes.len() - 1;
        let record = move_by_hand(&record, Some(end), &Taken::Card { card: energy }, Zone::Active).unwrap();
        assert_eq!(check(&record), []);
        let s = Session::at(cards(), record, Some(end + 1), s.passive(), 1).unwrap();
        s.legal_commands();
    }
}
