// Rummaging Test Pokémon (TEST-77), test-only. Rummage {}: "Look at the top 4 cards of your deck and put
// up to 2 of them into your hand. Shuffle the other cards back into your deck." Salvage {}: "Put up to 2
// cards from your discard pile into your hand." Any card, so at least 1 in an attack too (TPCi Rules Team
// 2026-02-19, https://compendium.pokegym.net/ruling/2301/). No Standard attack says either (searched
// `cards.json` for "look at the top" and "from your discard pile", 2026-12-24). Tested in
// `engine/fewest_cards.rs`. Toss {}: "Discard a card from your hand.", as Klefki's attack begins (SSP-128,
// which has no card file, 2026-12-24), for `engine/playing_on_tests.rs`: an attack that asks which card of
// the hand.

card! {
    name: "Rummaging Test Pokémon",
    print: "TEST-77",
    review: Draft,
    attack "Rummage": look_at_top(4, any_card(), up_to(2), Hand, ShuffledIn),
    attack "Salvage": search(Discard, any_card(), up_to(2), Hand),
    attack "Toss": discard(Hand, 1),
}
