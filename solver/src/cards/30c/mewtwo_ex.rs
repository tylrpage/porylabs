// Mewtwo ex (30C-64), Attack Photon Bullets {P}{P}: "This attack does 50 damage to each of your
// opponent's Pokémon ex. (Don't apply Weakness and Resistance for Benched Pokémon.)"
// Attack Psychic Powers {P}{P}{P}, 230: "During your next turn, this Pokémon can't use attacks."

card! {
    name: "Mewtwo ex",
    print: "30C-64",
    review: Draft,
    attack "Photon Bullets": damage_to(50, every(pokemon_in_play(Opponents)).that(pokemon().ex())),
    attack "Psychic Powers": this_pokemon_cant_attack_next_turn(),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Pause, Reason, Session};
    use crate::game::action::ChangeKind;

    const MEWTWO_EX: &str = "30C-64";
    const PIKACHU_EX: &str = "PRE-28";
    const LATIAS_EX: &str = "SSP-76";
    const KANGASKHAN_EX: &str = "MEG-104"; // Mega Kangaskhan ex, 300 HP
    const MAKUHITA: &str = "MEG-72";
    const PSYCHIC: &str = "MEE-5";

    fn ready(theirs: &[&str]) -> Session<'static> {
        let yours = [MEWTWO_EX, PSYCHIC, PSYCHIC, PSYCHIC];
        let s = facing_going_second(&yours, 0, theirs, theirs.len() - 1);
        with_on_active(&s, 0, &yours[1..])
    }

    #[test]
    fn photon_bullets_does_50_to_each_pokemon_ex_and_nothing_to_the_others() {
        for theirs in [
            [PIKACHU_EX, MAKUHITA, LATIAS_EX, KANGASKHAN_EX],
            [MAKUHITA, MAKUHITA, LATIAS_EX, KANGASKHAN_EX],
        ] {
            let mut s = ready(&theirs);
            let ex: Vec<ChangeKind> = std::iter::once(opponents_active(&s))
                .chain(benched(&s, 1))
                .zip(theirs)
                .filter(|(_, print)| *print != MAKUHITA)
                .map(|(pokemon, _)| ChangeKind::Damage { pokemon, amount: 50 })
                .collect();
            assert_eq!(attack(&mut s, 0), ex);
            assert_checks(&s);
        }
    }

    #[test]
    fn after_psychic_powers_it_cannot_attack_on_your_next_turn() {
        let mut s = ready(&[KANGASKHAN_EX]);
        attack(&mut s, 1);
        s.roll().unwrap(); // their draw
        s.submit(Command::EndTurn).unwrap();
        s.roll().unwrap(); // your draw
        assert_eq!(s.pause(), &Pause::Commands(0));
        for attack in 0..2 {
            let command = Command::Attack { attack };
            assert_eq!(s.submit(command), Err(Reason::AttackLockedOut));
        }
    }
}
