// Dragapult ex (ASC-160), Attack Phantom Dive {R}{P}, 200: "Put 6 damage counters on your
// opponent's Benched Pokémon in any way you like."
// Its other attack, Jet Headbutt {C}, 70, has no text.

card! {
    name: "Dragapult ex",
    print: "ASC-160",
    review: Draft,
    attack "Phantom Dive": damage_counters(6, on_opponents_benched_in_any_way()),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Pause, Pick, Session};
    use crate::game::Id;
    use crate::game::action::{ActionKind, ChangeKind};

    const DRAGAPULT_EX: &str = "ASC-160";
    const DREEPY: &str = "ASC-158";
    const DRAKLOAK: &str = "ASC-159";
    const KANGASKHAN: &str = "MEG-104"; // Mega Kangaskhan ex, 300 HP
    const MAKUHITA: &str = "MEG-72";
    const BUDEW: &str = "ASC-16"; // 30 HP
    const FIRE: &str = "MEE-2";
    const PSYCHIC: &str = "MEE-5";
    const PHANTOM_DIVE: u8 = 1;

    /// Dragapult ex Active with {R}{P} against Mega Kangaskhan ex, `bench` on their Bench.
    fn ready(bench: &[&'static str]) -> Session<'static> {
        let theirs: Vec<&str> = [KANGASKHAN].iter().chain(bench).copied().collect();
        let yours = [DREEPY, DRAKLOAK, DRAGAPULT_EX, FIRE, PSYCHIC];
        let s = facing_going_second(&yours, 0, &theirs, bench.len());
        with_on_active(&s, 0, &yours[1..])
    }

    fn benched(s: &Session) -> Vec<Id> {
        s.state().players[1].bench.iter().map(|pk| pk.stack[0]).collect()
    }

    /// Phantom Dive with these picks; the changes of the attack.
    fn dive(s: &mut Session, on: &[Id]) -> Vec<ChangeKind> {
        let at = s.record().nodes.len();
        s.submit(Command::Attack { attack: PHANTOM_DIVE }).unwrap();
        if !on.is_empty() {
            let Pause::Choice(choice) = s.pause() else {
                panic!("{:?}", s.pause());
            };
            assert_eq!((choice.min, choice.max), (6, 6));
            let picks: Vec<Pick> = on.iter().map(|&id| Pick::Card(id)).collect();
            s.answer(&picks).unwrap();
        }
        let node = &s.record().nodes[at];
        assert!(matches!(node.action.kind, ActionKind::Attack { .. }));
        node.action.changes.iter().map(|c| c.kind.clone()).collect()
    }

    fn damage(pokemon: Id) -> ChangeKind {
        ChangeKind::Damage { pokemon, amount: 200 }
    }

    fn counters(pokemon: Id, count: u32) -> ChangeKind {
        ChangeKind::Counters { pokemon, count }
    }

    #[test]
    fn phantom_dive_does_200_and_shares_6_counters_among_the_benched_pokemon() {
        let mut s = ready(&[MAKUHITA, MAKUHITA]);
        let target = opponents_active(&s);
        let [a, b] = benched(&s)[..] else { panic!() };
        assert_eq!(
            dive(&mut s, &[a, b, a, a, b, a]),
            [damage(target), counters(a, 4), counters(b, 2)]
        );
        assert_checks(&s);
    }

    #[test]
    fn all_6_may_go_on_one() {
        let mut s = ready(&[MAKUHITA, MAKUHITA]);
        let target = opponents_active(&s);
        let [_, b] = benched(&s)[..] else { panic!() };
        assert_eq!(dive(&mut s, &[b; 6]), [damage(target), counters(b, 6)]);
        assert_checks(&s);
    }

    #[test]
    fn the_counters_knock_out_a_benched_pokemon_after_the_attack() {
        let mut s = ready(&[BUDEW, MAKUHITA]);
        let [budew, makuhita] = benched(&s)[..] else {
            panic!()
        };
        let at = s.record().nodes.len();
        dive(&mut s, &[budew, budew, budew, makuhita, makuhita, makuhita]);
        assert_eq!(
            s.record().nodes[at + 1].action.kind,
            ActionKind::KnockOut { pokemon: budew }
        );
        assert_checks(&s);
    }

    #[test]
    fn with_no_benched_pokemon_it_does_only_its_damage() {
        let mut s = ready(&[]);
        let target = opponents_active(&s);
        assert_eq!(dive(&mut s, &[]), [damage(target)]);
        assert_checks(&s);
    }
}
