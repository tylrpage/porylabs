// Unread Discount Test Pokémon (TEST-67), test-only: two attacks for {C}{C}{C}, 30, each {C}{C} less
// under a condition a card with no card file would meet. Stadium Tackle: "If Unsupported Test Stadium
// is in play, this attack costs {C}{C} less." Tool Tackle: "If this Pokémon has a Pokémon Tool attached,
// this attack costs {C}{C} less." No Standard card's condition on a Tool changes more than damage or
// what the opponent may play (cards.json, "has a Pokémon Tool attached", 2026-12-23).

card! {
    name: "Unread Discount Test Pokémon",
    print: "TEST-67",
    review: Draft,
    continuous: [
        attack_cost(less(&[Colorless, Colorless]))
            .of_attack("Stadium Tackle")
            .when(stadium_in_play("Unsupported Test Stadium")),
        attack_cost(less(&[Colorless, Colorless]))
            .of_attack("Tool Tackle")
            .while_holder(has_a_tool_attached()),
    ],
    attack "Stadium Tackle": Script::default(),
    attack "Tool Tackle": Script::default(),
}
