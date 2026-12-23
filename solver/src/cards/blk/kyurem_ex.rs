// Kyurem ex (BLK-28), Attack Blizzard Burst {W}{W}{C}, 130: "This attack also does 10 damage to each
// of your opponent's Benched Pokémon for each Prize card your opponent has taken. (Don't apply
// Weakness and Resistance for Benched Pokémon.)"
// Its other attack, Slash {C}{C}, 50, has no text.

card! {
    name: "Kyurem ex",
    print: "BLK-28",
    review: Draft,
    attack "Blizzard Burst": damage_to_for_each(
        10,
        prize_cards_your_opponent_took(),
        every(benched_pokemon(Opponents)),
    ),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::game::action::ChangeKind;

    const KYUREM_EX: &str = "BLK-28";
    const MAKUHITA: &str = "MEG-72";
    const WATER: &str = "MEE-3";

    #[test]
    fn each_benched_pokemon_takes_10_for_each_prize_card_the_opponent_took() {
        for taken in [0, 3] {
            let yours = [KYUREM_EX, WATER, WATER, WATER];
            let s = facing_going_second(&yours, 0, &[MAKUHITA; 3], 2);
            let mut s = with_on_active(&s, 0, &yours[1..]);
            if taken > 0 {
                s = after_the_opponent_takes_prizes(s, taken);
            }
            let damage = |pokemon, amount| ChangeKind::Damage { pokemon, amount };
            let mut expected = vec![damage(opponents_active(&s), 130)];
            if taken > 0 {
                expected.extend(benched(&s, 1).into_iter().map(|id| damage(id, 10 * taken)));
            }
            assert_eq!(attack(&mut s, 1), expected, "{taken}");
            assert_checks(&s);
        }
    }
}
