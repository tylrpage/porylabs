// Hippowdon (DRI-106), Attack Super Sandstorm {F}{F}{C}, 150: "This attack also does 40 damage to each
// Benched Pokémon that has any damage counters on it (both yours and your opponent's). (Don't apply
// Weakness and Resistance for Benched Pokémon.)"
// Its other attack, Ram {F}{F}, 60, has no text.

card! {
    name: "Hippowdon",
    print: "DRI-106",
    review: Draft,
    attack "Super Sandstorm": damage_to(40, every(benched_pokemon(Opponents)).with_damage_counters())
        .then(damage_to(40, every(benched_pokemon(Yours)).with_damage_counters())),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::game::Id;
    use crate::game::action::ChangeKind;

    const HIPPOPOTAS: &str = "PRE-52";
    const HIPPOWDON: &str = "DRI-106";
    const MAKUHITA: &str = "MEG-72";
    const LATIAS_EX: &str = "SSP-76"; // 210 HP, Resistance Fighting
    const FIGHTING: &str = "MEE-14";

    #[test]
    fn it_also_does_40_to_each_benched_pokemon_with_damage_counters() {
        let yours = [
            HIPPOPOTAS, MAKUHITA, MAKUHITA, HIPPOWDON, FIGHTING, FIGHTING, FIGHTING,
        ];
        let s = facing_going_second(&yours, 2, &[LATIAS_EX, MAKUHITA, MAKUHITA], 2);
        let s = with_on_active(&s, 0, &yours[3..]);
        let (theirs, mine) = (benched(&s, 1)[1], benched(&s, 0)[0]);
        let s = with_damage(&s, theirs, 10);
        let mut s = with_damage(&s, mine, 20);
        let damage = |pokemon: Id, amount| ChangeKind::Damage { pokemon, amount };
        let active = opponents_active(&s);
        assert_eq!(
            attack(&mut s, 1),
            [damage(active, 120), damage(theirs, 40), damage(mine, 40)]
        );
        assert_checks(&s);
    }
}
