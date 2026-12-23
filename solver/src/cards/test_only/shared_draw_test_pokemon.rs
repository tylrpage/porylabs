// Shared Draw Test Pokémon (TEST-59), test-only, Ability Shared Draw: "Once during your turn, you may
// draw 2 cards. You can't use more than 1 Shared Draw Ability each turn." A Pokémon with such a
// limit that may stop being it before its Ability is used: it devolves. No Standard Pokémon with an
// Ability used from play evolves and has the limit (cards.json, "can't use more than 1", 2026-12-22).

card! {
    name: "Shared Draw Test Pokémon",
    print: "TEST-59",
    review: Draft,
    ability: once_per_turn(draw(2)).only_one_per_turn_named("Shared Draw"),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Reason};

    const MAKUHITA: &str = "MEG-72";
    const FIGHTING: &str = "MEE-14";

    /// Two in play, both evolved on your turn 2: after one's Ability, neither may be used.
    #[test]
    fn one_a_turn_for_all_copies() {
        let deck = vec![
            (MAKUHITA.into(), 4),
            (SHARED_DRAW_POKEMON.into(), 4),
            (FIGHTING.into(), 52),
        ];
        let [m, d, f] = [MAKUHITA, SHARED_DRAW_POKEMON, FIGHTING];
        let mut s = your_turn_1(deck, &[m, m, d, d, f, f, f], 1, &[f; 6], f);
        next_turn(&mut s, f);
        let me = &s.state().players[0];
        let both = me.active.iter().chain(&me.bench).map(|pk| pk.stack[0]);
        let both: Vec<_> = both.collect();
        for (card, &onto) in in_hand(&s, SHARED_DRAW_POKEMON).into_iter().zip(&both) {
            s.submit(Command::Evolve { card, onto }).unwrap();
        }
        let use_it = |i: usize| Command::UseAbility { pokemon: both[i] };
        assert_eq!(s.check_command(&use_it(1)), Ok(()));
        s.submit(use_it(0)).unwrap();
        s.roll().unwrap();
        // 3 Energy, a draw each turn, and the 2 now.
        assert_eq!(s.state().players[0].hand.len(), 7);
        assert_eq!(s.check_command(&use_it(0)), Err(Reason::AbilityAlreadyUsed));
        assert_eq!(s.check_command(&use_it(1)), Err(Reason::NamedAbilityUsed));
    }
}
