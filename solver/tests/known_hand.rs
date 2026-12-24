//! What a player still knows of the other's hand once a card of it has gone to a hidden place
//! (`docs/game-format.md`, "Projection"): the cards they knew are forgotten only when they didn't see
//! which card left.

use porylabs_solver::game::{self, Record, State};
use serde_json::{Value, json};

const ROTOM: &str = "PRE-9";
const DUSKULL: &str = "PRE-10";
const ENERGY: &str = "MEE-1";
/// The hand every record here starts from, by id.
const HAND: [(u32, &str); 4] = [(1, ROTOM), (2, DUSKULL), (3, ENERGY), (4, ENERGY)];

/// `owner` draws the hand, then these actions.
fn record(owner: usize, actions: &[Value]) -> Record {
    let cards: Vec<Value> = HAND
        .iter()
        .map(|(id, card)| json!({ "id": id, "card": card }))
        .collect();
    let mut nodes = vec![
        json!({ "action": { "type": "openingHand", "player": owner, "changes": [
        { "type": "draw", "player": owner, "cards": cards }] } }),
    ];
    nodes.extend(actions.iter().map(|a| json!({ "action": a })));
    let mut decks = [
        json!({ "deck": { "count": 0 } }),
        json!({ "deck": { "count": 0 } }),
    ];
    decks[owner] = json!({ "deck": { "count": 10, "contents": [[ROTOM, 4], [DUSKULL, 2], [ENERGY, 4]] } });
    let record = json!({
        "format": "porylabs-game", "version": 1, "viewpoint": "all", "source": "handwritten",
        "players": [{}, {}], "start": { "players": decks }, "nodes": nodes,
    });
    Record::from_json(&record.to_string()).unwrap_or_else(|e| panic!("{e}"))
}

fn by_hand(changes: Value) -> Value {
    json!({ "type": "byHand", "changes": changes })
}

fn reveal(ids: &[u32], to: Value) -> Value {
    let cards: serde_json::Map<String, Value> = HAND
        .iter()
        .filter(|(id, _)| ids.contains(id))
        .map(|(id, card)| (id.to_string(), json!(card)))
        .collect();
    json!({ "type": "reveal", "cards": cards, "to": to })
}

fn to_deck(ids: &[u32], pos: &str) -> Value {
    json!({ "type": "toDeck", "cards": ids, "pos": pos })
}

/// The table as `viewer` sees it at the end.
fn seen_by(record: &Record, viewer: usize) -> State {
    let view = game::project(record, viewer as u8).unwrap();
    assert!(game::check(&view).is_empty(), "{:?}", game::check(&view));
    game::fold(&view, view.main_line_end()).unwrap()
}

/// The ids of the hand's cards `viewer` knows at the end, wherever they are.
fn known(record: &Record, viewer: usize) -> Vec<u32> {
    let s = seen_by(record, viewer);
    let ids = HAND.iter().map(|&(id, _)| id);
    ids.filter(|&id| s.print_of(id).is_some()).collect()
}

/// Runs the case for each player's hand: `known` to the other player at the end, and what is still in
/// the game to its owner.
fn check(case: &str, actions: impl Fn(usize) -> Vec<Value>, expected: &[u32], owners: &[u32]) {
    let mut wrong = Vec::new();
    for owner in [0, 1] {
        let record = record(owner, &actions(1 - owner));
        for (who, viewer, expected) in [
            ("the other player", 1 - owner, expected),
            ("its owner", owner, owners),
        ] {
            let got = known(&record, viewer);
            if got != expected {
                wrong.push(format!(
                    "{case}, player {owner}'s hand: {who} knows {got:?}, expected {expected:?}"
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn an_energy_you_choose_from_a_revealed_hand_goes_to_the_bottom_and_the_rest_stays_known() {
    // Energy Swatter (POR-73): "Your opponent reveals their hand, and you choose an Energy card you find
    // there and put it on the bottom of their deck."
    let swatter = |viewer: usize| {
        vec![by_hand(json!([
            reveal(&[1, 2, 3, 4], json!("all")),
            reveal(&[3], json!(viewer)),
            to_deck(&[3], "bottom")
        ]))]
    };
    check("Energy Swatter", swatter, &[1, 2, 3, 4], &[1, 2, 3, 4]);
    let s = seen_by(&record(1, &swatter(0)), 0);
    assert_eq!(s.players[1].deck.bottom, [3]);
    assert_eq!(s.print_of(3), Some(ENERGY));
}

#[test]
fn a_random_card_revealed_and_shuffled_into_the_deck_leaves_the_others_known() {
    // Paw-cket Pilfer (Team Rocket's Meowth, ASC-161): "Choose a random card from your opponent's hand.
    // Your opponent reveals that card and shuffles it into their deck."
    for (case, before, left) in [
        ("a card already known", vec![1, 2], vec![1]),
        ("a card not known before", vec![1], vec![1]),
    ] {
        let pilfer = |viewer: usize| {
            let owner = 1 - viewer;
            vec![
                by_hand(json!([reveal(&before, json!("all"))])),
                by_hand(json!([
                    reveal(&[2], json!("all")),
                    to_deck(&[2], "pool"),
                    { "type": "shuffle", "player": owner }
                ])),
            ]
        };
        check(case, pilfer, &left, &[1, 3, 4]);
    }
}

#[test]
fn a_card_that_leaves_unseen_may_be_any_card_of_the_hand() {
    let whole = [1, 2, 3, 4];
    let cases: [(&str, Value, &[u32]); 7] = [
        // Academy at Night (SFA-54): "that player may put a card from their hand on top of their deck."
        (
            "Academy at Night, a known card",
            json!([to_deck(&[1], "top")]),
            &whole,
        ),
        ("on the bottom", json!([to_deck(&[2], "bottom")]), &whole),
        ("shuffled in", json!([to_deck(&[2], "pool")]), &[1, 3, 4]),
        (
            "into the prizes",
            json!([{ "type": "move", "cards": [2], "to": { "zone": "prizes" } }]),
            &whole,
        ),
        // The hand revealed by the same effect, and the card then picked face down.
        (
            "the hand shown, the card not",
            json!([reveal(&whole, json!("all")), to_deck(&[2], "top")]),
            &whole,
        ),
        // Another card shown than the one that leaves; one of the two that leave.
        (
            "another card shown",
            json!([reveal(&[1], json!("all")), to_deck(&[2], "top")]),
            &whole,
        ),
        (
            "one of two shown",
            json!([reveal(&[1], json!("all")), to_deck(&[1, 2], "top")]),
            &whole,
        ),
    ];
    for (case, changes, owners) in cases {
        for before in [&whole[..], &whole[..2]] {
            let actions = |_| {
                vec![
                    by_hand(json!([reveal(before, json!("all"))])),
                    by_hand(changes.clone()),
                ]
            };
            check(case, actions, &[], owners);
        }
    }
}

#[test]
fn a_card_shown_only_to_its_owner_left_unseen() {
    let actions = |viewer: usize| {
        vec![
            by_hand(json!([reveal(&[1, 2], json!("all"))])),
            by_hand(json!([reveal(&[1], json!(1 - viewer)), to_deck(&[1], "top")])),
        ]
    };
    check("shown to its owner", actions, &[], &[1, 2, 3, 4]);
}

#[test]
fn a_card_seen_going_into_the_prizes_is_known_there() {
    let actions = |_| {
        vec![by_hand(json!([
            reveal(&[1, 2], json!("all")),
            reveal(&[2], json!("all")),
            { "type": "move", "cards": [2], "to": { "zone": "prizes" } }
        ]))]
    };
    check("shown, then prized", actions, &[1, 2], &[1, 2, 3, 4]);
}

#[test]
fn a_card_that_leaves_for_a_place_everyone_sees_leaves_the_others_known() {
    // An Item being played goes through the pending zone.
    let actions = |_| {
        vec![
            by_hand(json!([reveal(&[1, 2], json!("all"))])),
            by_hand(json!([
                { "type": "move", "cards": [3], "to": { "zone": "pending" } },
                { "type": "move", "cards": [3], "to": { "zone": "discard" } },
                { "type": "move", "cards": [4], "to": { "zone": "discard" } }
            ])),
        ]
    };
    check("played and discarded", actions, &[1, 2, 3, 4], &[1, 2, 3, 4]);
}

#[test]
fn a_whole_hand_that_leaves_together_hides_nothing() {
    // Special Red Card's hand: every known card is in the group on the bottom.
    let actions = |_| {
        vec![
            by_hand(json!([reveal(&[1, 2], json!("all"))])),
            by_hand(json!([to_deck(&[1, 2, 3, 4], "bottomGroup")])),
        ]
    };
    check("the whole hand", actions, &[1, 2], &[1, 2, 3, 4]);
}
