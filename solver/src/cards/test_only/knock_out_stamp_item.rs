// Knock Out Stamp Item (TEST-55), test-only: Unfair Stamp's text (TWM-165), "You can use this
// card only if any of your Pokémon were Knocked Out during your opponent's last turn. Each
// player shuffles their hand into their deck. Then, you draw 5 cards, and your opponent draws 2
// cards." For the solver's live-shuffler tests (#138) while Unfair Stamp's own file waits to be
// registered: registered, Lucario node 44 goes past the tests' positions cap (owner call).
// The engine's tests of the effect are Unfair Stamp's own (`twm/unfair_stamp.rs`).

card! {
    name: "Knock Out Stamp Item",
    print: "TEST-55",
    review: Draft,
    item: provided(knocked_out_during_opponents_last_turn())
        .then(shuffle_hand_into_deck().each_player())
        .then(draw(5))
        .then(opponent_draws(2)),
}
