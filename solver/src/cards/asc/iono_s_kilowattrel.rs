// Iono's Kilowattrel (ASC-72), Ability Flashing Draw: "You must discard a Basic Lightning Energy
// from this Pokémon in order to use this Ability. Once during your turn, you may draw cards until
// you have 6 cards in your hand." Its attack, Mach Bolt, has no text.
// With 6 or more cards in hand it would draw none, so it can't be used, as for Dudunsparce.

card! {
    name: "Iono's Kilowattrel",
    print: "ASC-72",
    review: Draft,
    ability: once_per_turn(
        only_if(leaves_play(
            attached(basic_energy().of_type(Lightning), 1, this_pokemon()),
            Discard,
        ))
        .then(draw_until(6)),
    ),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Outcome, Pause, Reason, Session};

    const WATTREL: &str = "ASC-71";
    const KILOWATTREL: &str = "ASC-72";
    const LIGHTNING: &str = "MEE-4";
    const PSYCHIC: &str = "MEE-5";
    const BENCHED: &str = "MEG-72";

    /// Kilowattrel Active with `energy` on it, 7 cards in the opening hand.
    fn ready(energy: &[&str]) -> Session<'static> {
        let mut yours = vec![WATTREL, BENCHED, BENCHED, KILOWATTREL];
        yours.extend(energy);
        let s = facing(&yours, 2, &[BENCHED], 0);
        with_on_active(&s, 0, &yours[3..])
    }

    fn use_it(s: &mut Session) -> Result<(), Reason> {
        let pokemon = s.state().players[0].active.as_ref().unwrap().stack[0];
        s.submit(Command::UseAbility { pokemon })
    }

    #[test]
    fn it_discards_a_basic_lightning_energy_from_itself_and_draws_up_to_6() {
        let mut s = ready(&[LIGHTNING]);
        let energy = s.state().players[0].active.as_ref().unwrap().attached.clone();
        let held = s.state().players[0].hand.len();
        use_it(&mut s).unwrap();
        answer_only_choices(&mut s);
        assert!(matches!(s.pause(), Pause::Chance(_)));
        s.call(Outcome::Cards(prints(&vec![BENCHED; 6 - held]))).unwrap();
        assert_eq!(s.state().players[0].hand.len(), 6);
        assert_eq!(s.state().players[0].discard, energy);
        assert_eq!(use_it(&mut s), Err(Reason::AbilityAlreadyUsed));
        assert_checks(&s);
    }

    #[test]
    fn without_a_basic_lightning_energy_on_it_it_cannot_be_used() {
        assert_eq!(use_it(&mut ready(&[PSYCHIC])), Err(Reason::ConditionNotMet));
        assert_eq!(use_it(&mut ready(&[])), Err(Reason::ConditionNotMet));
    }
}
