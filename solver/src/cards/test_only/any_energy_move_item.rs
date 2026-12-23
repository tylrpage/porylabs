// Any Energy Move Item (TEST-64), test-only: "Move an Energy from 1 of your Pokémon to another of
// your Pokémon." For the attach trigger's tests: Enriching Energy moved this way draws nothing. No
// real Standard card moves a Special Energy with these words alone (searched `cards.json` for
// "move … Energy … to").

card! {
    name: "Any Energy Move Item",
    print: "TEST-64",
    review: Draft,
    item: attach(AnotherPokemon, energy(), exactly(1), all_on_1(pokemon_in_play(Yours))),
}
