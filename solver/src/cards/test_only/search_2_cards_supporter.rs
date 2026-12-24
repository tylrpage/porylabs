// Search 2 Cards Supporter (TEST-76), test-only: "Search your deck for up to 2 cards and put them into
// your hand. Then, shuffle your deck." Cassiopeia's search (SFA-56), whose condition no word covers yet.
// At least 1, of any card (TPCi Rules Team 2026-02-19, https://compendium.pokegym.net/ruling/2301/).
// Tested in `engine/fewest_cards.rs`.

card! {
    name: "Search 2 Cards Supporter",
    print: "TEST-76",
    review: Draft,
    supporter: search(Deck, any_card(), up_to(2), Hand).then(shuffle_deck()),
}
