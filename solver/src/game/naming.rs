//! Naming an unknown card (`docs/adding-plays.md`, "Built: naming a card"): the record's owner says
//! which card it is. It isn't a play or a change to the table, so it makes no node: the name is written
//! into the action the position is after, and holds at every later position of every line from there.
//! What a player knows by it is `project`'s to say: only a card they have seen.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::action::{Change, ChangeKind, NewCard, Note};
use super::fold::{apply_change, begin_action, check, face_down_now, finish_action, fold};
use super::knowledge::count;
use super::project::name_new_cards;
use super::record::{Contents, Id, Player, Print, Record, RecordError};
use super::state::State;

/// `record` with one of `cards` named `print` from `node` on. They are cards of one pile nobody can tell
/// apart (the Prize cards as they were set, the unknown hand of a player whose draws nobody here saw), or a
/// single one: the first that the rest of the game fits, one the game later shows to be that card before
/// the others. Refused, saying why, when they have a name, when their owner's decklist can't hold that
/// many, or when the game says otherwise.
pub fn name_card(
    record: &Record,
    node: Option<usize>,
    cards: &[Id],
    print: &Print,
) -> Result<Record, RecordError> {
    let refuse = |message: String| RecordError {
        node,
        change: None,
        message,
    };
    let state = fold(record, node)?;
    let Some(at) = node else {
        return Err(refuse("no card has left the decks yet".into()));
    };
    if let Some(id) = cards.iter().find(|id| !state.cards.contains_key(id)) {
        return Err(refuse(format!("card {id} is not in the game there")));
    }
    let mut unnamed: Vec<Id> = cards.to_vec();
    unnamed.retain(|&id| state.print_of(id).is_none());
    if unnamed.is_empty() {
        return Err(refuse("the record already has its name".into()));
    }
    if !alike(record, &unnamed, state.cards[&unnamed[0]].owner) {
        return Err(refuse(
            "they came off the deck at different times: pick one".into(),
        ));
    }
    unnamed.sort_by_key(|&id| !shown_to_be(record, id, |shown| shown == print));
    let before = check(record);
    let mut why = None;
    for id in unnamed {
        let owner = state.cards[&id].owner;
        match named(record, at, id, print, owner, &before) {
            Ok(out) => return Ok(out),
            Err(message) => why = why.or(Some(message)),
        }
    }
    Err(refuse(why.unwrap_or_default()))
}

/// `record` without the last name given at `node`: Undo. Refused when a later change needs it (the card
/// was moved to where everyone sees it).
pub fn unname_card(record: &Record, node: usize) -> Result<Record, RecordError> {
    let refuse = |message: &str| RecordError {
        node: Some(node),
        change: None,
        message: message.into(),
    };
    let changes = record.nodes.get(node).map(|n| &n.action.changes);
    let last = changes.and_then(|changes| {
        changes
            .iter()
            .rposition(|c| matches!(c.kind, ChangeKind::NameCard { .. }))
    });
    let Some(last) = last else {
        return Err(refuse("no card was named there"));
    };
    let mut out = record.clone();
    Arc::make_mut(&mut out.nodes[node].action).changes.remove(last);
    if fits(&out, &check(record)).is_err() {
        return Err(refuse("a later change by hand needs that name: undo it first"));
    }
    Ok(out)
}

/// Whether nothing the odds read tells these cards of `owner`'s apart. A player knows when each card of
/// theirs came off their deck, and that weighs which cards are prizes; in the other player's record it
/// doesn't.
fn alike(record: &Record, cards: &[Id], owner: Player) -> bool {
    let came = |id: Id| {
        record.nodes.iter().enumerate().find_map(|(i, n)| {
            let mut changes = n.action.changes.iter();
            let at = changes.position(|c| new_cards(&c.kind).iter().any(|c| c.id == id))?;
            Some((i, at))
        })
    };
    !record.viewpoint.includes(owner) || cards.iter().all(|&id| came(id) == came(cards[0]))
}

/// The cards a change takes off a deck.
fn new_cards(change: &ChangeKind) -> &[NewCard] {
    match change {
        ChangeKind::Draw { cards, .. } | ChangeKind::FromDeck { cards, .. } => cards,
        _ => &[],
    }
}

fn named(
    record: &Record,
    at: usize,
    id: Id,
    print: &Print,
    owner: Player,
    before: &[RecordError],
) -> Result<Record, String> {
    let mut out = record.clone();
    let action = Arc::make_mut(&mut out.nodes[at].action);
    action.changes.push(Change {
        kind: ChangeKind::NameCard {
            id,
            card: print.clone(),
        },
        note: Note::default(),
    });
    let all_along = as_all_along(&out, at, owner);
    let decklist = record.start.players[owner as usize].deck.contents.as_ref();
    if let Some(decklist) = decklist.or(record.players[owner as usize].decklist.as_ref()) {
        let holds = copies(decklist, print);
        if holds == 0 {
            return Err("that card isn't in the decklist".into());
        }
        // `all_along` stops where a deck runs out of the card, so the record as named counts too.
        let most = |r: &Record| most_at_once(r, at, id, owner, print);
        if most(&out).max(most(&all_along)) > holds {
            return Err(format!("the decklist holds {holds}, all elsewhere in this game"));
        }
    }
    if fits(&out, before).is_err() {
        let other = shown_to_be(record, id, |shown| shown != print);
        return Err(match other {
            true => "this game shows it to be another card later".into(),
            false => "that doesn't fit the rest of this game".into(),
        });
    }
    // The deck it came off had it to give.
    let lines = lines_through(record, at);
    let wrong =
        |e: &RecordError| e.node.is_some_and(|n| lines[n]) && !before.iter().any(|b| b.node == e.node);
    if check(&all_along).iter().any(wrong) {
        return Err("the deck had none of that card left when it came off".into());
    }
    Ok(out)
}

/// Whether the record folds as well as it did (`before`: its errors then); else the first new error.
fn fits(record: &Record, before: &[RecordError]) -> Result<(), RecordError> {
    let new = |e: &RecordError| !before.iter().any(|b| b.node == e.node);
    check(record).into_iter().find(new).map_or(Ok(()), Err)
}

/// The nodes on the path to `at` and the ones after it.
fn lines_through(record: &Record, at: usize) -> Vec<bool> {
    let path = record.path_to(at);
    (0..record.nodes.len())
        .map(|i| path.contains(&i) || after(record, i, at))
        .collect()
}

/// Whether node `i` is `at` or comes after it.
fn after(record: &Record, mut i: usize, at: usize) -> bool {
    while i > at {
        match record.parent_of(i) {
            Some(p) => i = p,
            None => return false,
        }
    }
    i == at
}

/// `record` with the cards of `owner`'s named on the lines through `at` known from when they came off the
/// deck: a card was that one all along. One named differently on two of those lines stays unknown there.
fn as_all_along(record: &Record, at: usize, owner: Player) -> Record {
    let lines = lines_through(record, at);
    let mut names: BTreeMap<Id, Option<Print>> = BTreeMap::new();
    for (node, _) in record.nodes.iter().zip(&lines).filter(|(_, on)| **on) {
        for change in &node.action.changes {
            if let ChangeKind::NameCard { id, card } = &change.kind {
                let name = names.entry(*id).or_insert_with(|| Some(card.clone()));
                if name.as_ref() != Some(card) {
                    *name = None;
                }
            }
        }
    }
    let names = names
        .into_iter()
        .filter_map(|(id, name)| Some((id, name?)))
        .collect();
    let mut out = record.clone();
    for node in &mut out.nodes {
        name_new_cards(Arc::make_mut(&mut node.action), owner, &names, |_| true);
    }
    out
}

fn copies(list: &Contents, print: &Print) -> u32 {
    list.iter().filter(|(p, _)| p == print).map(|(_, n)| n).sum()
}

/// Whether the game shows card `id` anywhere, to be a card that `is` holds for.
fn shown_to_be(record: &Record, id: Id, is: impl Fn(&Print) -> bool) -> bool {
    let new = |c: &NewCard| c.id == id && c.card.as_ref().is_some_and(&is);
    let mut changes = record.nodes.iter().flat_map(|n| &n.action.changes);
    changes.any(|c| match &c.kind {
        ChangeKind::Reveal { cards, .. } => cards.get(&id).is_some_and(&is),
        ChangeKind::Draw { cards, .. } | ChangeKind::FromDeck { cards, .. } => cards.iter().any(new),
        _ => false,
    })
}

/// The most copies of `print` that are certainly `owner`'s at one position on the lines through `at`, from
/// when card `id` came off the deck: the ones the record can point at, and the ones that went into the deck
/// and can't all have left it.
fn most_at_once(record: &Record, at: usize, id: Id, owner: Player, print: &Print) -> u32 {
    type Walked = (State, BTreeMap<Print, u32>);
    let start: Walked = (State::new_game(&record.start), BTreeMap::new());
    let mut after: Vec<Option<Walked>> = Vec::with_capacity(record.nodes.len());
    let lines = lines_through(record, at);
    let mut most = 0;
    for (i, node) in record.nodes.iter().enumerate() {
        let parent = record.parent_of(i);
        let before = parent.map_or(Some(&start), |p| after[p].as_ref());
        let walked = before.cloned().and_then(|(mut state, mut in_deck)| {
            begin_action(&mut state, i, &node.action).ok()?;
            let face_down = face_down_now(&state);
            for change in &node.action.changes {
                count(&state, &change.kind, owner, &mut in_deck);
                apply_change(&mut state, change, face_down).ok()?;
            }
            finish_action(&mut state, i, &node.action).ok()?;
            Some((state, in_deck))
        });
        let counts = |state: &State| lines[i] && (i >= at || state.cards.contains_key(&id));
        if let Some((state, in_deck)) = walked.as_ref().filter(|(state, _)| counts(state)) {
            let mine = state.cards.values().filter(|c| c.owner == owner);
            let out = mine.filter(|c| c.card.as_ref() == Some(print)).count() as u32;
            let known = in_deck.get(print).copied().unwrap_or(0);
            let contents = state.players[owner as usize].deck.contents.as_ref();
            most = most.max(out + known.max(contents.map_or(0, |list| copies(list, print))));
        }
        after.push(walked);
    }
    most
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::testing::*;
    use crate::engine::Session;
    use crate::game::action::{ActionKind, ConditionKind, Zone};
    use crate::game::state::Conditions;
    use crate::game::{Taken, add_by_hand, as_they_knew_it, knowledge, move_by_hand, project};
    use crate::solver::forward::forward;
    use crate::solver::{CardGroup, Expand, Goal, GoalOdds, Horizon, Question, SpeedUps, Thinning, odds};

    const ABRA: &str = "MEG-54";
    const KADABRA: &str = "MEG-55";
    const PSYCHIC: &str = "MEE-5";
    const MAKUHITA: &str = "MEG-72";

    /// Your second turn, going first, as you saw it: Abra Active, 2 Kadabra in hand, no deck search yet.
    /// Your decklist has 2 Makuhita, neither seen: they are among the 45 cards in the deck and the 6 prizes.
    fn your_game() -> Record {
        let hand = [ABRA, KADABRA, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC];
        let deck = vec![
            (ABRA.into(), 4),
            (KADABRA.into(), 4),
            (MAKUHITA.into(), 2),
            (PSYCHIC.into(), 50),
        ];
        let mut s = your_turn_1(deck, &hand, 0, &[PSYCHIC; 6], PSYCHIC);
        next_turn(&mut s, KADABRA);
        as_you_saw_it(&s, 0).record().clone()
    }

    fn end(record: &Record) -> Option<usize> {
        Some(record.nodes.len() - 1)
    }

    fn at(record: &Record, node: Option<usize>) -> State {
        fold(record, node).unwrap()
    }

    fn name(record: &Record, node: Option<usize>, cards: &[Id], print: &str) -> Result<Record, String> {
        let out = name_card(record, node, cards, &print.to_string()).map_err(|e| e.message)?;
        assert_eq!(check(&out), []);
        assert_eq!(out.nodes.len(), record.nodes.len(), "a name makes no node");
        Ok(out)
    }

    /// The record with a change by hand at its end.
    fn by_hand(record: &Record, change: ChangeKind) -> Record {
        add_by_hand(record, end(record), vec![change]).unwrap()
    }

    fn searched(record: &Record) -> Record {
        let mut out = record.clone();
        let look = ChangeKind::LookAtDeck {
            player: 0,
            contents: None,
        };
        let last = out.nodes.last_mut().unwrap();
        Arc::make_mut(&mut last.action).changes.push(Change {
            kind: look,
            note: Note::default(),
        });
        out
    }

    /// The last card you drew, as a recorder who didn't see it writes it.
    fn with_the_last_draw_unknown(record: &Record) -> (Record, Id) {
        let id = *at(record, end(record)).players[0].hand.last().unwrap();
        (with_unknown(record, id), id)
    }

    fn with_unknown(record: &Record, id: Id) -> Record {
        let mut out = record.clone();
        for node in &mut out.nodes {
            for change in &mut Arc::make_mut(&mut node.action).changes {
                if let ChangeKind::Draw { cards, .. } | ChangeKind::FromDeck { cards, .. } = &mut change.kind
                {
                    for card in cards.iter_mut().filter(|c| c.id == id) {
                        card.card = None;
                    }
                }
            }
        }
        out
    }

    fn makuhita_in_hand() -> Goal {
        Goal::InHand {
            cards: CardGroup {
                names: vec!["Makuhita".into()],
                prints: Vec::new(),
            },
            at_least: 1,
        }
    }

    /// The odds of a Makuhita in hand this turn, which only Kadabra's Psychic Draw (evolve: draw 2) can
    /// bring: the exhaustive search's and the forward search's, which agree.
    fn odds_of_makuhita(record: &Record) -> f64 {
        let goal = makuhita_in_hand();
        let GoalOdds::Odds { odds: exact, .. } =
            odds(cards(), record, end(record), &goal, Horizon::ThisTurn).unwrap()
        else {
            panic!("already true");
        };
        let question = Question {
            cards: cards(),
            record,
            node: end(record),
            goal: &goal,
            horizon: Horizon::ThisTurn,
            going: None,
            speed_ups: SpeedUps::ALL,
            expand: Expand::SHOWN,
            thinning: Thinning::None,
        };
        let found = forward(&question, &|_| false, &mut |_| {}).unwrap();
        let found: crate::solver::forward::ForwardResult = found.into();
        let found = serde_json::to_value(&found).unwrap();
        assert!(
            (found["odds"].as_f64().unwrap() - exact).abs() < 1e-9,
            "{found} vs {exact}"
        );
        exact
    }

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9, "{a} vs {b}");
    }

    #[test]
    fn a_named_card_is_that_card_at_every_later_position_until_it_is_shuffled_away() {
        let (record, id) = with_the_last_draw_unknown(&your_game());
        let named_at = end(&record);
        // The game goes on, on two lines, before the card is named.
        let on = by_hand(
            &record,
            ChangeKind::Move {
                cards: vec![id],
                to: crate::game::Loc {
                    zone: Zone::Prizes,
                    player: None,
                },
            },
        );
        let shuffled = move_by_hand(&on, end(&on), &Taken::Card { card: id }, Zone::Deck).unwrap();
        let branch = move_by_hand(&shuffled, named_at, &Taken::Card { card: id }, Zone::DeckTop).unwrap();
        let named = name(&branch, named_at, &[id], KADABRA).unwrap();
        let print = |node| at(&named, Some(node)).print_of(id).map(str::to_string);
        let n = named_at.unwrap();
        assert_eq!(at(&named, Some(n - 1)).print_of(id), None);
        for node in [n, n + 1, n + 3] {
            assert_eq!(print(node).as_deref(), Some(KADABRA), "node {node}");
        }
        assert!(!at(&named, Some(n + 2)).cards.contains_key(&id));
        // Nothing on the table changed, and Undo leaves the record as it was.
        assert_eq!(at(&named, Some(n)).players, at(&branch, Some(n)).players);
        assert_eq!(unname_card(&named, n).unwrap(), branch);
    }

    #[test]
    fn a_card_named_more_often_than_the_decklist_holds_is_refused_with_a_reason() {
        let record = your_game();
        let prizes = at(&record, end(&record)).players[0].prizes.clone();
        let mut record = record;
        for _ in 0..2 {
            record = name(&record, end(&record), &prizes, MAKUHITA).unwrap();
        }
        assert_eq!(
            name(&record, end(&record), &prizes, MAKUHITA).unwrap_err(),
            "the decklist holds 2, all elsewhere in this game"
        );
        assert_eq!(
            name(&record, end(&record), &prizes, "PRE-20").unwrap_err(),
            "that card isn't in the decklist"
        );
        // One that went back into the deck counts too, though no card stands for it any more.
        let mut record = your_game();
        let state = at(&record, end(&record));
        let mut kadabra = state.players[0].hand.clone();
        kadabra.retain(|&id| state.print_of(id) == Some(KADABRA));
        for card in kadabra {
            record = move_by_hand(&record, end(&record), &Taken::Card { card }, Zone::Deck).unwrap();
        }
        for _ in 0..2 {
            record = name(&record, end(&record), &prizes, KADABRA).unwrap();
        }
        assert!(name(&record, end(&record), &prizes, KADABRA).is_err());
        // So does one that shows up later: the Kadabra drawn on turn 2, for a prize named on turn 1.
        let record = your_game();
        let turn_1 = record
            .nodes
            .iter()
            .position(|n| matches!(n.action.kind, ActionKind::StartTurn { player: 0 }));
        let mut record = record;
        for _ in 0..2 {
            record = name(&record, turn_1, &prizes, KADABRA).unwrap();
        }
        assert!(name(&record, turn_1, &prizes, KADABRA).is_err());
    }

    #[test]
    fn a_name_the_game_contradicts_or_a_card_already_named_is_refused() {
        let (record, id) = with_the_last_draw_unknown(&your_game());
        let last = end(&record);
        let shown = by_hand(
            &record,
            ChangeKind::Reveal {
                cards: BTreeMap::from([(id, KADABRA.to_string())]),
                to: crate::game::Viewer::All,
            },
        );
        assert_eq!(
            name(&shown, last, &[id], ABRA).unwrap_err(),
            "this game shows it to be another card later"
        );
        let named = name(&shown, last, &[id], KADABRA).unwrap();
        assert_eq!(
            name(&named, last, &[id], ABRA).unwrap_err(),
            "the record already has its name"
        );
        assert!(name(&record, None, &[id], ABRA).is_err());
        // Undo is refused while a later change needs the name.
        let named = name(&record, last, &[id], KADABRA).unwrap();
        let out = move_by_hand(&named, last, &Taken::Card { card: id }, Zone::Discard).unwrap();
        assert!(unname_card(&out, last.unwrap()).is_err());
    }

    #[test]
    fn with_no_decklist_any_card_can_be_named_and_the_one_the_game_shows_it_to_be_is_picked() {
        // The opponent's hand in your record: unknown cards, and no decklist.
        let record = your_game();
        let theirs = at(&record, end(&record)).players[1].hand.clone();
        let named = name(&record, end(&record), &theirs, "PRE-20").unwrap();
        assert_eq!(at(&named, end(&named)).print_of(theirs[0]), Some("PRE-20"));
        // Their third card is shown to be a Goldeen later: that's the one a Goldeen named now is.
        let shown = by_hand(
            &record,
            ChangeKind::Reveal {
                cards: BTreeMap::from([(theirs[2], "PRE-20".to_string())]),
                to: crate::game::Viewer::All,
            },
        );
        let named = name(&shown, end(&record), &theirs, "PRE-20").unwrap();
        assert_eq!(at(&named, end(&record)).print_of(theirs[2]), Some("PRE-20"));
        assert_eq!(at(&named, end(&record)).print_of(theirs[0]), None);
    }

    #[test]
    fn naming_a_prize_changes_no_odds_before_the_first_deck_search_and_is_used_after_it() {
        let record = your_game();
        let prizes = at(&record, end(&record)).players[0].prizes.clone();
        // 2 Makuhita among 51 cards not seen; 2 are drawn.
        let two_of_51 = 1.0 - (49.0 * 48.0) / (51.0 * 50.0);
        close(odds_of_makuhita(&record), two_of_51);
        let named = name(&record, end(&record), &prizes, MAKUHITA).unwrap();
        close(odds_of_makuhita(&named), two_of_51);
        let shown = |r: &Record| {
            let known = knowledge(r, end(r), 0).unwrap();
            let prizes = known.players[0].prizes.iter();
            prizes.filter_map(|c| c.card.clone()).collect::<Vec<_>>()
        };
        assert!(shown(&named).is_empty());
        // After it, a prize with no name counts as in the deck (docs/live-import.md), one with a name
        // doesn't: 1 Makuhita among 50. The same named before the search or after it.
        close(odds_of_makuhita(&searched(&record)), two_of_51);
        let after = name(&searched(&record), end(&record), &prizes, MAKUHITA).unwrap();
        for r in [searched(&named), after] {
            close(odds_of_makuhita(&r), 2.0 / 50.0);
            assert_eq!(shown(&r), [MAKUHITA]);
        }
        // Both named: none can be drawn.
        let both = name(&searched(&named), end(&record), &prizes, MAKUHITA).unwrap();
        close(odds_of_makuhita(&both), 0.0);
    }

    #[test]
    fn a_card_of_your_own_hand_named_later_gives_the_odds_of_the_game_with_it_known_all_along() {
        // Every zone a card you saw may have gone to since, and with cards of its print shuffled back
        // before it was drawn, which weighs the prizes.
        let whole = your_game();
        let back = {
            let s = at(&whole, end(&whole));
            let hand = &s.players[0].hand;
            let card = *hand.iter().find(|&&id| s.print_of(id) == Some(KADABRA)).unwrap();
            let mut r = move_by_hand(&whole, end(&whole), &Taken::Card { card }, Zone::Deck).unwrap();
            let id = r.next_card_id();
            r = by_hand(
                &r,
                ChangeKind::Draw {
                    player: 0,
                    cards: vec![NewCard {
                        id,
                        card: Some(KADABRA.into()),
                    }],
                },
            );
            r
        };
        for whole in [whole, back] {
            let (unknown, id) = with_the_last_draw_unknown(&whole);
            for to in [None, Some(Zone::DeckTop), Some(Zone::Prizes)] {
                let moved = |r: &Record| match to {
                    Some(to) => move_by_hand(r, end(r), &Taken::Card { card: id }, to).unwrap(),
                    None => r.clone(),
                };
                let (whole, unknown) = (moved(&whole), moved(&unknown));
                let named = name(&unknown, end(&unknown), &[id], KADABRA).unwrap();
                close(odds_of_makuhita(&named), odds_of_makuhita(&whole));
                let own = |r: &Record| knowledge(r, end(r), 0).unwrap().players;
                assert_eq!(own(&named), own(&whole), "{to:?}");
            }
        }
    }

    #[test]
    fn what_a_player_has_not_seen_has_no_name_in_what_they_know() {
        // A card of the opponent's hand, their prize, yours, and one put from your deck into your prizes
        // unseen: named, and nobody saw any of them. In your own record, and in an all-seeing one.
        let own = your_game();
        let all = {
            let mut r = own.clone();
            r.viewpoint = crate::game::Viewer::All;
            r
        };
        for record in [own, all] {
            let from_deck = Taken::Deck {
                player: 0,
                print: None,
            };
            let record = move_by_hand(&record, end(&record), &from_deck, Zone::Prizes).unwrap();
            let state = at(&record, end(&record));
            let [me, them] = &state.players;
            let cards = [
                them.hand[0],
                them.prizes[0],
                me.prizes[0],
                *me.prizes.last().unwrap(),
            ];
            let mut named = record.clone();
            for id in cards {
                named = name(&named, end(&named), &[id], PSYCHIC).unwrap();
            }
            let knew = |r: &Record| {
                let seen = project(r, 0).unwrap();
                let knew = as_they_knew_it(&seen, end(r), 0).unwrap();
                let state = at(&knew, end(r));
                cards.map(|id| state.print_of(id).is_some())
            };
            assert_eq!(knew(&named), [false; 4]);
            assert_eq!(
                knowledge(&named, end(&named), 0).unwrap(),
                knowledge(&record, end(&record), 0).unwrap()
            );
            // Your deck search shows you your prizes, and theirs go face up when they are discarded.
            assert_eq!(knew(&searched(&named)), [false, false, true, true]);
            let discard = move_by_hand(
                &named,
                end(&named),
                &Taken::Card { card: cards[0] },
                Zone::Discard,
            );
            assert_eq!(knew(&discard.unwrap()), [true, false, false, false]);
        }
    }

    fn draw(record: &Record, player: Player, card: Option<&str>) -> (Record, Id) {
        let id = record.next_card_id();
        let cards = vec![NewCard {
            id,
            card: card.map(str::to_string),
        }];
        (by_hand(record, ChangeKind::Draw { player, cards }), id)
    }

    fn shuffled_back(record: &Record, card: Id) -> Record {
        move_by_hand(record, end(record), &Taken::Card { card }, Zone::Deck).unwrap()
    }

    fn a_kadabra(record: &Record) -> Id {
        let s = at(record, end(record));
        let hand = &s.players[0].hand;
        *hand.iter().find(|&&id| s.print_of(id) == Some(KADABRA)).unwrap()
    }

    #[test]
    fn a_card_that_became_a_prize_unseen_after_the_deck_search_is_unknown_until_the_next_one() {
        let from_deck = Taken::Deck {
            player: 0,
            print: None,
        };
        let own = searched(&your_game());
        let mut all = own.clone();
        all.viewpoint = crate::game::Viewer::All;
        for record in [own, all] {
            let record = move_by_hand(&record, end(&record), &from_deck, Zone::Prizes).unwrap();
            let id = *at(&record, end(&record)).players[0].prizes.last().unwrap();
            let named = name(&record, end(&record), &[id], MAKUHITA).unwrap();
            let shown = |r: &Record| {
                let known = knowledge(r, end(r), 0).unwrap();
                let mut prizes = known.players[0].prizes.iter();
                prizes.any(|c| c.id == id && c.card.is_some())
            };
            assert!(!shown(&named));
            close(odds_of_makuhita(&named), odds_of_makuhita(&record));
            assert!(shown(&searched(&named)));
        }
    }

    #[test]
    fn cards_of_your_own_that_came_off_the_deck_at_different_times_are_named_one_at_a_time() {
        let record = your_game();
        let (record, first) = draw(&record, 0, None);
        let (record, second) = draw(&shuffled_back(&record, a_kadabra(&record)), 0, None);
        assert_eq!(
            name(&record, end(&record), &[first, second], KADABRA).unwrap_err(),
            "they came off the deck at different times: pick one"
        );
        let named = name(&record, end(&record), &[second], KADABRA).unwrap();
        assert_eq!(at(&named, end(&named)).print_of(second), Some(KADABRA));
    }

    #[test]
    fn a_name_given_to_the_opponents_card_doesnt_change_what_you_knew_before_you_saw_it() {
        // A Goldeen of theirs you know goes into their deck, they draw, and a Goldeen is shown from their hand.
        let record = your_game();
        let hand = at(&record, end(&record)).players[1].hand.clone();
        let reveal = |record: &Record, id: Id| {
            by_hand(
                record,
                ChangeKind::Reveal {
                    cards: BTreeMap::from([(id, "PRE-20".to_string())]),
                    to: crate::game::Viewer::All,
                },
            )
        };
        let record = shuffled_back(&reveal(&record, hand[0]), hand[0]);
        let (record, _) = draw(&record, 1, None);
        let before = end(&record);
        let record = reveal(&record, hand[1]);
        let named = name(&record, before, &hand[1..], "PRE-20").unwrap();
        for node in [before, end(&record)] {
            let deck = |r: &Record| crate::game::knowledge::opponent_deck(r, node, 0).unwrap();
            assert_eq!(deck(&named), deck(&record));
        }
    }

    #[test]
    fn copies_count_from_when_the_card_came_off_the_deck_not_from_where_it_was_named() {
        // All 4 Kadabra are out of the prizes and known. Then they go back and two unknown cards are drawn.
        let mut record = your_game();
        for _ in 0..2 {
            record = draw(&record, 0, Some(KADABRA)).0;
        }
        for _ in 0..4 {
            record = shuffled_back(&record, a_kadabra(&record));
        }
        for _ in 0..2 {
            record = draw(&record, 0, None).0;
        }
        let prizes = at(&record, end(&record)).players[0].prizes.clone();
        assert_eq!(
            name(&record, end(&record), &prizes, KADABRA).unwrap_err(),
            "the decklist holds 4, all elsewhere in this game"
        );
        name(&record, end(&record), &prizes, MAKUHITA).unwrap();
    }

    #[test]
    fn a_face_down_starting_pokemon_named_before_the_reveal_is_known_from_the_reveal() {
        // A record whose reveal says no print it has already: the name is the only one that does.
        let mut record = your_game();
        let is_reveal = |n: &crate::game::record::Node| n.action.kind == ActionKind::RevealStart;
        let reveal = record.nodes.iter().position(is_reveal).unwrap();
        let theirs = at(&record, Some(reveal)).players[1]
            .active
            .as_ref()
            .unwrap()
            .stack[0];
        let print = at(&record, Some(reveal)).print_of(theirs).unwrap().to_string();
        record = with_unknown(&record, theirs);
        let named = name(&record, Some(reveal - 1), &[theirs], &print).unwrap();
        let mut bare = named.clone();
        Arc::make_mut(&mut bare.nodes[reveal].action).changes.clear();
        for r in [named, bare] {
            let known = |node| {
                let seen = project(&r, 0).unwrap();
                at(&seen, Some(node)).print_of(theirs).is_some()
            };
            assert!(!known(reveal - 1));
            assert!(known(reveal));
        }
    }

    #[test]
    fn every_special_condition_goes_on_and_comes_off_by_hand_and_the_three_replace_each_other() {
        // Rulebook, Special Conditions: Asleep, Confused and Paralyzed replace each other; Poisoned and
        // Burned stay beside any of them.
        use ConditionKind::*;
        let s: Session = facing(&[MAKUHITA], 0, &[MAKUHITA], 0);
        let pokemon = opponents_active(&s);
        let condition = |add, remove| ChangeKind::Condition { pokemon, add, remove };
        let on = |r: &Record| at(r, end(r)).players[1].active.as_ref().unwrap().conditions;
        for kind in [Asleep, Confused, Paralyzed, Poisoned, Burned] {
            let added = by_hand(s.record(), condition(Some(kind), None));
            assert_ne!(on(&added), Conditions::default(), "{kind:?}");
            assert_eq!(
                on(&by_hand(&added, condition(None, Some(kind)))),
                Conditions::default()
            );
        }
        let mut record = s.record().clone();
        for kind in [Poisoned, Burned, Asleep, Confused, Paralyzed] {
            record = by_hand(&record, condition(Some(kind), None));
        }
        assert_eq!(
            on(&record),
            Conditions {
                rotation: Some(Paralyzed),
                poisoned: true,
                burned: true
            }
        );
    }
}
