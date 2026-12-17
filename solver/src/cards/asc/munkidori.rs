// Munkidori (ASC-99), Ability Adrena-Brain: "Once during your turn, if this Pokémon has any
// Darkness Energy attached, you may move up to 3 damage counters from 1 of your Pokémon to 1 of
// your opponent's Pokémon." Its attack, Mind Bend, is the Confused template.
// "Up to 3" in an Ability is at least 1 (TPCi Rules Team 2026-02-19,
// https://compendium.pokegym.net/ruling/2301/). Moving damage counters isn't healing (TPCi Rules
// Team 2024-06-27, https://compendium.pokegym.net/ruling/1995/). Mist Energy prevents only
// effects of attacks, not an Ability's (TPCi Rules Team 2026-03-26,
// https://compendium.pokegym.net/ruling/2310/).

card! {
    name: "Munkidori",
    print: "ASC-99",
    review: Draft,
    ability: once_per_turn(
        provided(this_pokemon_has_energy(Darkness))
            .then(move_damage_counters(up_to(3), pokemon_in_play(Yours), pokemon_in_play(Opponents)).from_1_pokemon()),
    ),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{ChoiceKind, Command, Pause, Pick, Reason, Session};
    use crate::game::Id;
    use crate::game::action::{ActionKind, ChangeKind};

    const MUNKIDORI: &str = "ASC-99";
    const DARKNESS: &str = "MEE-7";
    const PSYCHIC: &str = "MEE-5";
    const MAKUHITA: &str = "MEG-72"; // 80 HP
    const MIST: &str = "TEF-161";

    fn active(s: &Session, player: usize) -> Id {
        s.state().players[player].active.as_ref().unwrap().stack[0]
    }

    fn benched(s: &Session, player: usize, i: usize) -> Id {
        s.state().players[player].bench[i].stack[0]
    }

    fn verdict(s: &Session, pokemon: Id) -> Option<Result<(), Reason>> {
        s.legal_commands()
            .into_iter()
            .find(|(c, _)| *c == Command::UseAbility { pokemon })
            .map(|(_, verdict)| verdict)
    }

    /// Going first: Munkidori Active with `energy` attached and `damage` on it, a Makuhita on
    /// your Bench; their Makuhita Active and one Benched (with `extra` in their hand).
    fn board(energy: &[&'static str], damage: u32, extra: &[&'static str]) -> Session<'static> {
        let mut yours = vec![MUNKIDORI, MAKUHITA];
        yours.extend_from_slice(energy);
        let mut theirs = vec![MAKUHITA, MAKUHITA];
        theirs.extend_from_slice(extra);
        let s = facing(&yours, 1, &theirs, 1);
        let s = with_on_active(&s, 0, energy);
        if damage == 0 {
            return s;
        }
        let munkidori = active(&s, 0);
        with_damage(&s, munkidori, damage)
    }

    fn choice(s: &Session) -> crate::engine::Choice {
        match s.pause() {
            Pause::Choice(c) => c.clone(),
            p => panic!("{p:?}"),
        }
    }

    /// Uses Adrena-Brain: source `from`, `n` counters, onto `onto`; returns the changes.
    fn adrena_brain(s: &mut Session, from: Id, n: usize, onto: Id) -> Vec<ChangeKind> {
        let munkidori = active(s, 0);
        s.submit(Command::UseAbility { pokemon: munkidori }).unwrap();
        assert_eq!(choice(s).kind, ChoiceKind::InPlay);
        s.answer(&[Pick::Card(from)]).unwrap();
        s.answer(&vec![Pick::Card(from); n]).unwrap();
        s.answer(&[Pick::Card(onto)]).unwrap();
        let node = s
            .record()
            .nodes
            .iter()
            .rev()
            .find(|n| matches!(n.action.kind, ActionKind::UseAbility { .. }))
            .unwrap();
        node.action.changes.iter().map(|c| c.kind.clone()).collect()
    }

    fn moved(from: Id, onto: Id, n: u32) -> Vec<ChangeKind> {
        vec![
            ChangeKind::Heal {
                pokemon: from,
                amount: n * 10,
            },
            ChangeKind::Counters {
                pokemon: onto,
                count: n,
            },
        ]
    }

    #[test]
    fn without_a_darkness_energy_adrena_brain_cannot_be_used() {
        for energy in [&[][..], &[PSYCHIC][..]] {
            let mut s = board(energy, 30, &[]);
            let munkidori = active(&s, 0);
            assert_eq!(verdict(&s, munkidori), Some(Err(Reason::ConditionNotMet)));
            assert_eq!(
                s.submit(Command::UseAbility { pokemon: munkidori }),
                Err(Reason::ConditionNotMet)
            );
        }
    }

    #[test]
    fn with_no_damage_counters_on_your_pokemon_it_would_do_nothing() {
        let s = board(&[DARKNESS], 0, &[]);
        assert_eq!(verdict(&s, active(&s, 0)), Some(Err(Reason::WouldHaveNoEffect)));
    }

    #[test]
    fn it_offers_each_of_your_pokemon_with_damage_counters_then_up_to_3_then_each_of_theirs() {
        let s = board(&[DARKNESS], 50, &[]);
        let mut s = with_damage(&s, benched(&s, 0, 0), 10);
        let (munkidori, makuhita) = (active(&s, 0), benched(&s, 0, 0));
        assert_eq!(verdict(&s, munkidori), Some(Ok(())));
        s.submit(Command::UseAbility { pokemon: munkidori }).unwrap();
        let sources = choice(&s);
        assert_eq!(sources.options, [Pick::Card(munkidori), Pick::Card(makuhita)]);
        assert_eq!((sources.min, sources.max), (1, 1));
        s.answer(&[Pick::Card(munkidori)]).unwrap();
        // 5 counters on it: at most 3, at least 1.
        let count = choice(&s);
        assert_eq!(count.options, vec![Pick::Card(munkidori); 3]);
        assert_eq!((count.min, count.max), (1, 3));
        s.answer(&[Pick::Card(munkidori)]).unwrap();
        let targets = choice(&s);
        assert_eq!(
            targets.options,
            [Pick::Card(active(&s, 1)), Pick::Card(benched(&s, 1, 0))]
        );
        assert_eq!((targets.min, targets.max), (1, 1));
    }

    #[test]
    fn from_a_pokemon_with_fewer_than_3_counters_it_moves_at_most_those() {
        let s = board(&[DARKNESS], 0, &[]);
        let mut s = with_damage(&s, benched(&s, 0, 0), 20);
        let makuhita = benched(&s, 0, 0);
        s.submit(Command::UseAbility {
            pokemon: active(&s, 0),
        })
        .unwrap();
        s.answer(&[Pick::Card(makuhita)]).unwrap();
        let count = choice(&s);
        assert_eq!(count.options, vec![Pick::Card(makuhita); 2]);
        assert_eq!((count.min, count.max), (1, 2));
    }

    #[test]
    fn it_moves_1_2_or_3_counters() {
        for n in 1..=3 {
            let mut s = board(&[DARKNESS], 30, &[]);
            let (munkidori, theirs) = (active(&s, 0), benched(&s, 1, 0));
            assert_eq!(
                adrena_brain(&mut s, munkidori, n, theirs),
                moved(munkidori, theirs, n as u32)
            );
            let state = s.state();
            assert_eq!(state.players[0].active.as_ref().unwrap().counters, 3 - n as u32);
            assert_eq!(state.players[1].bench[0].counters, n as u32);
            assert_eq!(s.pause(), &Pause::Commands(0));
            assert_checks(&s);
        }
    }

    #[test]
    fn moved_counters_that_reach_its_hp_knock_out_their_pokemon() {
        // Their 80 HP Makuhita has 50 damage: 3 more counters Knock it Out.
        let s = board(&[DARKNESS], 30, &[]);
        let mut s = with_damage(&s, active(&s, 1), 50);
        let (munkidori, makuhita) = (active(&s, 0), active(&s, 1));
        assert_eq!(
            adrena_brain(&mut s, munkidori, 3, makuhita),
            moved(munkidori, makuhita, 3)
        );
        assert!(
            s.record()
                .nodes
                .iter()
                .any(|n| n.action.kind == ActionKind::KnockOut { pokemon: makuhita })
        );
        // They promote their Benched Makuhita.
        assert_eq!(choice(&s).kind, ChoiceKind::Promote);
        assert_checks(&s);
    }

    #[test]
    fn mist_energy_does_not_stop_an_ability() {
        let s = board(&[DARKNESS], 30, &[MIST]);
        let mut s = with_on_active(&s, 1, &[MIST]);
        let (munkidori, makuhita) = (active(&s, 0), active(&s, 1));
        assert_eq!(
            adrena_brain(&mut s, munkidori, 2, makuhita),
            moved(munkidori, makuhita, 2)
        );
        assert_checks(&s);
    }

    #[test]
    fn adrena_brain_is_once_a_turn() {
        let mut s = board(&[DARKNESS], 30, &[]);
        let (munkidori, theirs) = (active(&s, 0), benched(&s, 1, 0));
        adrena_brain(&mut s, munkidori, 1, theirs);
        assert!(verdict(&s, munkidori).is_some_and(|v| v.is_err()));
    }
}
