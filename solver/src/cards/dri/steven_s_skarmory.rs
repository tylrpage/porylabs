// Steven's Skarmory (DRI-142), Attack Sonic Double {M}{M}{C}: "This attack does 50 damage to 2 of
// your opponent's Pokémon. (Don't apply Weakness and Resistance for Benched Pokémon.)"
// Its other attack, Razor Wing {C}{C}, 30, has no text.

card! {
    name: "Steven's Skarmory",
    print: "DRI-142",
    review: Draft,
    attack "Sonic Double": damage_to(50, choose(2, pokemon_in_play(Opponents))),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Pause, Session};
    use crate::game::Id;
    use crate::game::action::{ActionKind, ChangeKind};

    const SKARMORY: &str = "DRI-142";
    const MAKUHITA: &str = "MEG-72";
    const BUDEW: &str = "PRE-4"; // 30 HP
    const METAL: &str = "MEE-8";
    const SONIC_DOUBLE: u8 = 1;

    fn ready(theirs: &[&str]) -> Session<'static> {
        let yours = [SKARMORY, METAL, METAL, METAL];
        let s = facing_going_second(&yours, 0, theirs, theirs.len() - 1);
        with_on_active(&s, 0, &yours[1..])
    }

    fn damage(pokemon: Id) -> ChangeKind {
        ChangeKind::Damage { pokemon, amount: 50 }
    }

    fn range(s: &mut Session) -> (u32, u32) {
        s.submit(Command::Attack { attack: SONIC_DOUBLE }).unwrap();
        match s.pause() {
            Pause::Choice(choice) => (choice.min, choice.max),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn it_does_50_to_each_of_2_different_pokemon() {
        assert_eq!(range(&mut ready(&[MAKUHITA, MAKUHITA, BUDEW])), (2, 2));
        let mut s = ready(&[MAKUHITA, MAKUHITA, BUDEW]);
        let (active, bench) = (opponents_active(&s), benched(&s, 1));
        assert_eq!(
            attack_choosing(&mut s, SONIC_DOUBLE, &[active, bench[1]]),
            [damage(active), damage(bench[1])]
        );
        assert_checks(&s);
    }

    #[test]
    fn with_1_pokemon_it_does_50_to_that_one() {
        assert_eq!(range(&mut ready(&[MAKUHITA])), (1, 1));
        let mut s = ready(&[MAKUHITA]);
        let active = opponents_active(&s);
        assert_eq!(attack(&mut s, SONIC_DOUBLE), [damage(active)]);
        assert_checks(&s);
    }

    #[test]
    fn two_knocked_out_at_once_give_2_prize_cards() {
        let mut s = ready(&[MAKUHITA, BUDEW, BUDEW]);
        let bench = benched(&s, 1);
        let at = s.record().nodes.len();
        attack_choosing(&mut s, SONIC_DOUBLE, &bench);
        let kinds: Vec<ActionKind> = s.record().nodes[at..]
            .iter()
            .map(|n| n.action.kind.clone())
            .collect();
        for pokemon in bench {
            assert!(kinds.contains(&ActionKind::KnockOut { pokemon }), "{kinds:?}");
        }
        let taken: u32 = kinds
            .iter()
            .filter_map(|k| match k {
                ActionKind::TakePrizes { player: 0, count } => Some(*count),
                _ => None,
            })
            .sum();
        assert_eq!(taken, 2);
        assert_checks(&s);
    }
}
