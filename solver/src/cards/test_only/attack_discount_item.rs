// Attack Discount Item (TEST-58), test-only: "During this turn, attacks used by your Pokémon cost
// {C}{C} less." No Standard Trainer or Ability says it (cards.json, "attack", "cost" and "this
// turn" together, 2026-12-22).

card! {
    name: "Attack Discount Item",
    print: "TEST-58",
    review: Draft,
    item: during_this_turn(attack_cost(less(&[Colorless, Colorless])).to(your_pokemon())),
}
