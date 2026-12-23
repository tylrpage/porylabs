// Emolga (TWM-69), Attack Sky Wave {C}, 10: "This attack also does 10 damage to each Benched Pokémon
// (both yours and your opponent's). (Don't apply Weakness and Resistance for Benched Pokémon.)"

card! {
    name: "Emolga",
    print: "TWM-69",
    review: Draft,
    attack "Sky Wave": damage_to(10, every(benched_pokemon(Opponents)))
        .then(damage_to(10, every(benched_pokemon(Yours)))),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::game::Id;
    use crate::game::action::ChangeKind;

    const EMOLGA: &str = "TWM-69"; // Lightning
    const MAKUHITA: &str = "MEG-72";
    const SKARMORY: &str = "DRI-142"; // Weakness Lightning
    const LIGHTNING: &str = "MEE-4";

    fn damage(pokemon: Id, amount: u32) -> ChangeKind {
        ChangeKind::Damage { pokemon, amount }
    }

    #[test]
    fn it_does_10_to_the_active_and_10_to_every_benched_pokemon_of_both_players() {
        // Skarmory's Weakness counts in the Active Spot and not on either Bench.
        let yours = [EMOLGA, SKARMORY, MAKUHITA, LIGHTNING];
        let s = facing_going_second(&yours, 2, &[SKARMORY, SKARMORY, MAKUHITA], 2);
        let mut s = with_on_active(&s, 0, &[LIGHTNING]);
        let mut expected = vec![damage(opponents_active(&s), 20)];
        expected.extend(benched(&s, 1).into_iter().map(|id| damage(id, 10)));
        expected.extend(benched(&s, 0).into_iter().map(|id| damage(id, 10)));
        assert_eq!(expected.len(), 5);
        assert_eq!(attack(&mut s, 0), expected);
        assert_checks(&s);
    }

    #[test]
    fn with_no_benched_pokemon_it_does_only_its_10() {
        let s = facing_going_second(&[EMOLGA, LIGHTNING], 0, &[MAKUHITA], 0);
        let mut s = with_on_active(&s, 0, &[LIGHTNING]);
        let active = opponents_active(&s);
        assert_eq!(attack(&mut s, 0), [damage(active, 10)]);
    }
}
