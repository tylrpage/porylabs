// Sableye (TEF-107), Attack Damage Collection {C}{C}: "You may move any number of damage
// counters from your opponent's Benched Pokémon to their Active Pokémon." Claw Slash is vanilla.
// "You can choose as many Benched Pokémon as you like, but all of the damage gets moved to the
// opponent's Active Pokémon" (TPCi Rules Team 2024-03-21,
// https://compendium.pokegym.net/ruling/1955/). Moving damage to something that blocks effects
// makes it disappear; from it, the damage stays (TPCi Rules Team 2017-05-04,
// https://compendium.pokegym.net/ruling/79/).

card! {
    name: "Sableye",
    print: "TEF-107",
    review: Draft,
    attack "Damage Collection": move_damage_counters(any_number(), benched_pokemon(Opponents), active_pokemon(Opponents)),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{ChoiceKind, Command, Pause, Pick, Session};
    use crate::game::Id;
    use crate::game::action::{ActionKind, ChangeKind, Loc, Zone};

    const SABLEYE: &str = "TEF-107";
    const DARKNESS: &str = "MEE-7";
    const MAKUHITA: &str = "MEG-72"; // 80 HP
    const MIST: &str = "TEF-161";

    const DAMAGE_COLLECTION: u8 = 1;

    fn active(s: &Session, player: usize) -> Id {
        s.state().players[player].active.as_ref().unwrap().stack[0]
    }

    fn benched(s: &Session, i: usize) -> Id {
        s.state().players[1].bench[i].stack[0]
    }

    /// Going second: Sableye Active with {D}{D}; their Makuhita Active and two Benched, with 20
    /// and 30 damage (Mist Energy in their hand).
    fn board() -> Session<'static> {
        let s = facing_going_second(
            &[SABLEYE, DARKNESS, DARKNESS],
            0,
            &[MAKUHITA, MAKUHITA, MAKUHITA, MIST],
            2,
        );
        let s = with_on_active(&s, 0, &[DARKNESS, DARKNESS]);
        let (first, second) = (benched(&s, 0), benched(&s, 1));
        let s = with_damage(&s, first, 20);
        with_damage(&s, second, 30)
    }

    /// Their Mist Energy attached to `on`.
    fn with_mist_on(s: &Session, on: Id) -> Session<'static> {
        let state = s.state();
        let mist = *state.players[1]
            .hand
            .iter()
            .find(|&&id| state.print_of(id) == Some(MIST))
            .unwrap();
        with_changes(
            s,
            vec![ChangeKind::Move {
                cards: vec![mist],
                to: Loc {
                    zone: Zone::Attached { on },
                    player: None,
                },
            }],
        )
    }

    fn choice(s: &Session) -> crate::engine::Choice {
        match s.pause() {
            Pause::Choice(c) => c.clone(),
            p => panic!("{p:?}"),
        }
    }

    /// Damage Collection with these counters (a source per counter), onto their Active; the
    /// attack's changes.
    fn damage_collection(s: &mut Session, picks: &[Id]) -> Vec<ChangeKind> {
        let at = s.record().nodes.len();
        s.submit(Command::Attack {
            attack: DAMAGE_COLLECTION,
        })
        .unwrap();
        let picks: Vec<Pick> = picks.iter().map(|&id| Pick::Card(id)).collect();
        s.answer(&picks).unwrap();
        answer_only_choices(s);
        let node = &s.record().nodes[at];
        assert!(matches!(node.action.kind, ActionKind::Attack { .. }));
        node.action.changes.iter().map(|c| c.kind.clone()).collect()
    }

    fn heal(pokemon: Id, n: u32) -> ChangeKind {
        ChangeKind::Heal {
            pokemon,
            amount: n * 10,
        }
    }

    fn counters(pokemon: Id, count: u32) -> ChangeKind {
        ChangeKind::Counters { pokemon, count }
    }

    #[test]
    fn it_offers_any_number_of_the_counters_on_their_benched_pokemon() {
        let mut s = board();
        let (first, second) = (benched(&s, 0), benched(&s, 1));
        s.submit(Command::Attack {
            attack: DAMAGE_COLLECTION,
        })
        .unwrap();
        let c = choice(&s);
        assert_eq!(c.kind, ChoiceKind::InPlay);
        assert_eq!(c.options, [first, first, second, second, second].map(Pick::Card));
        assert_eq!((c.min, c.max), (0, 5));
    }

    #[test]
    fn counters_from_several_benched_pokemon_all_go_to_their_active() {
        let mut s = board();
        let (theirs, first, second) = (active(&s, 1), benched(&s, 0), benched(&s, 1));
        assert_eq!(
            damage_collection(&mut s, &[first, second, second]),
            [
                heal(first, 1),
                counters(theirs, 1),
                heal(second, 2),
                counters(theirs, 2)
            ]
        );
        let state = s.state();
        assert_eq!(state.players[1].active.as_ref().unwrap().counters, 3);
        assert_eq!(state.players[1].bench[0].counters, 1);
        assert_eq!(state.players[1].bench[1].counters, 1);
        assert_checks(&s);
    }

    #[test]
    fn moving_none_changes_nothing() {
        let mut s = board();
        assert_eq!(damage_collection(&mut s, &[]), []);
        assert_checks(&s);
    }

    #[test]
    fn with_no_counters_on_their_bench_the_attack_still_goes_and_does_nothing() {
        let s = facing_going_second(&[SABLEYE, DARKNESS, DARKNESS], 0, &[MAKUHITA, MAKUHITA], 1);
        let mut s = with_on_active(&s, 0, &[DARKNESS, DARKNESS]);
        assert_eq!(attack(&mut s, DAMAGE_COLLECTION), []);
        assert_checks(&s);
    }

    #[test]
    fn moved_counters_that_reach_its_hp_knock_out_their_active() {
        // Their 80 HP Active has 30 damage: 5 more counters Knock it Out.
        let s = board();
        let theirs = active(&s, 1);
        let mut s = with_damage(&s, theirs, 30);
        let (first, second) = (benched(&s, 0), benched(&s, 1));
        damage_collection(&mut s, &[first, first, second, second, second]);
        assert!(
            s.record()
                .nodes
                .iter()
                .any(|n| n.action.kind == ActionKind::KnockOut { pokemon: theirs })
        );
        assert_checks(&s);
    }

    #[test]
    fn counters_stay_on_a_benched_pokemon_protected_by_mist_energy() {
        let s = board();
        let (first, second) = (benched(&s, 0), benched(&s, 1));
        let mut s = with_mist_on(&s, first);
        s.submit(Command::Attack {
            attack: DAMAGE_COLLECTION,
        })
        .unwrap();
        assert_eq!(choice(&s).options, [second, second, second].map(Pick::Card));
    }

    #[test]
    fn counters_moved_onto_an_active_protected_by_mist_energy_vanish() {
        let s = board();
        let (theirs, first) = (active(&s, 1), benched(&s, 0));
        let mut s = with_mist_on(&s, theirs);
        assert_eq!(damage_collection(&mut s, &[first, first]), [heal(first, 2)]);
        assert_eq!(s.state().players[1].active.as_ref().unwrap().counters, 0);
        assert_checks(&s);
    }
}
