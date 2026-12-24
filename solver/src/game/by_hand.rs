//! Changes by hand (`docs/adding-plays.md`, "By hand"): an action whose changes the player
//! writes, added to a record from any node. It alters the table and nothing else: the rules
//! don't judge it, only the fold's consistency checks do.

use std::sync::Arc;

use super::action::{Action, ActionKind, Change, ChangeKind, Note};
use super::fold::{apply_action, fold};
use super::record::{Node, Record, RecordError};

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
        // Left out when it's the node before, as every linear record does.
        parent: (node != new.checked_sub(1)).then_some(node),
        label: None,
        called: false,
        action,
    });
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::testing::*;
    use crate::engine::{ChoiceKind, Command, Pause, Session};
    use crate::game::queries::{
        energy_attached_this_turn, knocked_out_by_attack_damage, retreated_this_turn,
        supporter_played_this_turn,
    };
    use crate::game::{Id, check};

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
}
