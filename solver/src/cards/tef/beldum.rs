// Beldum (TEF-113), Iron Tackle {M}{C}{C}, 50: "This Pokémon also does 10 damage to itself."

card! {
    name: "Beldum",
    print: "TEF-113",
    review: Draft,
    attack "Iron Tackle": self_damage(10),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::game::action::ChangeKind;

    const BELDUM: &str = "TEF-113";
    const METAL: &str = "MEE-8";
    const MAKUHITA: &str = "MEG-72"; // no Metal Weakness or Resistance

    #[test]
    fn iron_tackle_does_50_to_the_opponent_then_10_to_itself() {
        let s = facing_going_second(&[BELDUM, METAL, METAL, METAL], 0, &[MAKUHITA], 0);
        let mut s = with_on_active(&s, 0, &[METAL, METAL, METAL]);
        let (beldum, target) = (your_active(&s), opponents_active(&s));
        assert_eq!(
            attack(&mut s, 1),
            [
                ChangeKind::Damage {
                    pokemon: target,
                    amount: 50
                },
                ChangeKind::Damage {
                    pokemon: beldum,
                    amount: 10
                },
            ]
        );
        assert_checks(&s);
    }
}
