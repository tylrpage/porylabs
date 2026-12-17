// Lucky Helmet (TWM-158): "If the Pokémon this card is attached to is in the Active Spot and is
// damaged by an attack from your opponent's Pokémon (even if this Pokémon is Knocked Out), draw
// 2 cards."
// The draw is a trigger after the attack, before the check ladder (`docs/engine.md`, "Knock
// Outs, prizes and attacks"): one `trigger` action of the Tool, as Live logs "Lucky Helmet was
// activated." after the attack.
// Order (compendium): the attack's own effects finish first, then this trigger (2091,
// 2024-12-19, Aqua Return before Handheld Fan; 588, 2017-06-08, Sky Return before Shell Trap's
// counters).

card! {
    name: "Lucky Helmet",
    print: "TWM-158",
    review: Draft,
    tool: [],
    when_damaged_by_an_attack: draw(2),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Chance, ChanceKind, Command, Outcome, Pause, Session};
    use crate::game::Viewer;
    use crate::game::action::{ActionKind, ChangeKind, Loc, Zone};

    const HELMET: &str = "TWM-158";
    const MAKUHITA: &str = "MEG-72"; // 80 HP, the holder
    const RIOLU: &str = "SCR-81"; // Punch {F}{C}: 30
    const FIGHTING: &str = "MEE-14";

    /// Going first: your Makuhita Active with Lucky Helmet and `damage` on it, their `attacker`
    /// Active with {F}{F}.
    fn board(attacker: &str, damage: u32) -> Session<'static> {
        let s = facing(&[MAKUHITA, HELMET], 0, &[attacker, FIGHTING, FIGHTING], 0);
        let s = with_on_active(&s, 0, &[HELMET]);
        let s = with_on_active(&s, 1, &[FIGHTING, FIGHTING]);
        let mine = s.state().players[0].active.as_ref().unwrap().stack[0];
        if damage > 0 {
            with_damage(&s, mine, damage)
        } else {
            s
        }
    }

    /// Ends your turn and has the opponent use their Active's attack at `position`.
    fn their_attack(s: &mut Session, position: u8) {
        s.submit(Command::EndTurn).unwrap();
        s.call(Outcome::Cards(prints(&[MAKUHITA]))).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(1));
        s.submit(Command::Attack { attack: position }).unwrap();
    }

    fn helmet(s: &Session) -> crate::game::Id {
        let pk = s.state().players[0].active.as_ref().unwrap();
        pk.attached[0]
    }

    /// The draw of 2: a chance for you, then the record checks.
    fn draws_2(s: &mut Session) {
        let Pause::Chance(Chance {
            kind: ChanceKind::Cards { player: 0, count: 2 },
            ..
        }) = s.pause()
        else {
            panic!("{:?}", s.pause());
        };
        // Your deck is Makuhita apart from the opening hand.
        s.call(Outcome::Cards(prints(&[MAKUHITA, MAKUHITA]))).unwrap();
        assert_checks(s);
    }

    #[test]
    fn damaged_by_their_attack_you_draw_2_in_a_trigger_of_the_helmet() {
        let mut s = board(RIOLU, 0);
        let card = helmet(&s);
        let hand = s.state().players[0].hand.len();
        their_attack(&mut s, 0);
        draws_2(&mut s);
        let node = s
            .record()
            .nodes
            .iter()
            .find(|n| {
                n.action.kind
                    == ActionKind::Trigger {
                        player: 0,
                        card,
                        unaffected: vec![],
                    }
            })
            .expect("the helmet's trigger");
        assert_eq!(node.action.changes.len(), 1, "{:?}", node.action.changes);
        assert_eq!(s.state().players[0].hand.len(), hand + 2);
    }

    #[test]
    fn it_draws_even_when_the_damage_knocks_the_holder_out() {
        // 50 + Punch's 30 = Makuhita's 80 HP: the draw comes before the Knock Out.
        let mut s = board(RIOLU, 50);
        let card = helmet(&s);
        their_attack(&mut s, 0);
        draws_2(&mut s);
        let kinds: Vec<_> = s.record().nodes.iter().map(|n| n.action.kind.clone()).collect();
        let trigger = kinds
            .iter()
            .position(|k| {
                *k == ActionKind::Trigger {
                    player: 0,
                    card,
                    unaffected: vec![],
                }
            })
            .expect("the helmet's trigger");
        assert!(
            matches!(kinds[trigger + 1], ActionKind::KnockOut { .. }),
            "{kinds:?}"
        );
    }

    /// On a table built elsewhere (the importer's), just after their attack: only the
    /// Active's Helmet is a trigger waiting, not the one on the Bench (`docs/live-import.md`,
    /// "No question whose answer changes nothing", #82).
    #[test]
    fn on_a_table_after_their_attack_only_the_actives_helmet_is_waiting() {
        let s = facing(
            &[MAKUHITA, MAKUHITA, HELMET, HELMET],
            1,
            &[RIOLU, FIGHTING, FIGHTING],
            0,
        );
        let s = with_on_active(&s, 0, &[HELMET]);
        let s = with_on_active(&s, 1, &[FIGHTING, FIGHTING]);
        let benched = s.state().players[0].bench[0].stack[0];
        let other = in_hand(&s, HELMET)[0];
        let s = with_changes(
            &s,
            vec![ChangeKind::Move {
                cards: vec![other],
                to: Loc {
                    zone: Zone::Attached { on: benched },
                    player: None,
                },
            }],
        );
        let active_helmet = helmet(&s);
        let mut s = s;
        their_attack(&mut s, 0);
        let attack = s
            .record()
            .nodes
            .iter()
            .position(|n| matches!(n.action.kind, ActionKind::Attack { .. }))
            .expect("their attack");
        let table = crate::game::fold(s.record(), Some(attack)).unwrap();
        let on = Session::on_table(cards(), s.record().start.clone(), Viewer::All, table, 1);
        assert!(on.has_trigger(other));
        assert_eq!(on.pending_triggers(), vec![active_helmet]);
    }

    #[test]
    fn an_attack_that_does_no_damage_draws_nothing() {
        // Glare: no damage, only its lockout.
        let mut s = board(CLINGING_POKEMON, 0);
        their_attack(&mut s, 1);
        assert!(
            !s.record()
                .nodes
                .iter()
                .any(|n| matches!(n.action.kind, ActionKind::Trigger { .. }))
        );
        assert_checks(&s);
    }
}
