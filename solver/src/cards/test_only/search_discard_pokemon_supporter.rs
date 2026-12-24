// Search Discard Pokémon Supporter (TEST-69), test-only: "Search your deck for a Pokémon, reveal it, and
// put it into your hand. Then, shuffle your deck. Discard up to 2 Pokémon from your hand, and draw 2
// cards for each card you discarded in this way." As TEST-68, whose later step
// takes cards of any kind; this one's takes a kind (#317). No Standard card has either.

card! {
    name: "Search Discard Pokémon Supporter",
    print: "TEST-69",
    review: Draft,
    supporter: search(Deck, pokemon(), up_to(1), Hand)
        .reveal()
        .then(shuffle_deck())
        .then(discard(Hand, up_to(2)).of(pokemon()))
        .then(draw(2).for_each(card_discarded())),
}
