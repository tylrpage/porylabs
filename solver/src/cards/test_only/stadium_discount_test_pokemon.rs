// Stadium Discount Test Pokémon (TEST-57), test-only: its Ability, "Once during your turn, you may
// draw a card", and Fair Tackle {C}{C}{C}, 30: "If Lively
// Stadium is in play, this attack costs {C}{C} less." An attack's own cost text under a
// condition another card meets. No Standard card's attack costs less under a condition
// (cards.json, "this attack costs", "this attack can be used", 2026-12-22: only one for having
// damage counters, Grapploct and Crawdaunt, which no word reads yet).

card! {
    name: "Stadium Discount Test Pokémon",
    print: "TEST-57",
    review: Draft,
    ability: once_per_turn(draw(1)),
    continuous: attack_cost(less(&[Colorless, Colorless]))
        .of_attack("Fair Tackle")
        .when(stadium_in_play("Lively Stadium")),
    attack "Fair Tackle": Script::default(),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Reason};

    #[test]
    fn it_costs_3_without_lively_stadium() {
        let s = with_attached(STADIUM_DISCOUNT_POKEMON, &[], &["MEE-14"]);
        let commands = s.legal_commands();
        let (_, verdict) = commands
            .iter()
            .find(|(c, _)| *c == Command::Attack { attack: 0 })
            .unwrap();
        assert_eq!(*verdict, Err(Reason::AttackCostNotMet));
    }
}
