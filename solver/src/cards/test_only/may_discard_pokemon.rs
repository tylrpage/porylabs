// May Discard Pokémon (TEST-75), test-only: a Basic Pokémon with the Ability "Once during your turn, you
// may discard an Energy from this Pokémon. If you do, draw 2 cards." and the free attack Spend: "You may
// discard an Energy from this Pokémon. If you do, draw 2 cards." An optional step of an Ability, and of an
// attack that can be used with no Energy attached (#310). No Ability in Standard with "you may" and "If you
// do" is one the engine can run yet (cards.json, 2026-12-23: Feraligatr TEF-41, Iron Leaves ex TEF-25,
// Misty's Psyduck DRI-45, Samurott WHT-23 and Jellicent DLR-28 each need another word), and no attack with
// an optional step is free.

card! {
    name: "May Discard Pokémon",
    print: "TEST-75",
    review: Draft,
    ability: once_per_turn(
        you_may(leaves_play(attached(energy(), 1, this_pokemon()), Discard)).if_you_do(draw(2)),
    ),
    attack "Spend": you_may(leaves_play(attached(energy(), 1, this_pokemon()), Discard)).if_you_do(draw(2)),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Outcome, Pause, Pick, Reason, Session};

    const MAKUHITA: &str = "MEG-72";
    const WATER: &str = "MEE-3";
    const SPEND: Command = Command::Attack { attack: 0 };

    fn board(energy: &[&str]) -> Session<'static> {
        let s = facing_going_second(&[MAY_DISCARD_POKEMON, WATER], 0, &[MAKUHITA], 0);
        with_on_active(&s, 0, energy)
    }

    fn ability(s: &Session) -> Command {
        Command::UseAbility {
            pokemon: your_active(s),
        }
    }

    #[test]
    fn taken_the_energy_goes_and_2_cards_are_drawn_in_an_ability_and_an_attack() {
        for attack in [false, true] {
            let mut s = board(&[WATER]);
            let hand = s.state().players[0].hand.len();
            let energy = attached_to(&s, your_active(&s));
            let command = if attack { SPEND } else { ability(&s) };
            s.submit(command).unwrap();
            s.answer(&[Pick::Count(0)]).unwrap();
            answer_only_choices(&mut s);
            s.call(Outcome::Cards(prints(&[MAKUHITA, MAKUHITA]))).unwrap();
            assert_eq!(s.state().players[0].discard, energy);
            assert_eq!(s.state().players[0].hand.len(), hand + 2);
            assert_checks(&s);
        }
    }

    #[test]
    fn left_nothing_moves_and_the_ability_was_used() {
        for attack in [false, true] {
            let mut s = board(&[WATER]);
            let before = s.state().players[0].clone();
            let command = if attack { SPEND } else { ability(&s) };
            s.submit(command).unwrap();
            assert!(matches!(s.pause(), Pause::Choice(c) if (c.min, c.max) == (0, 1)));
            s.answer(&[]).unwrap();
            assert_eq!(s.state().players[0].hand, before.hand);
            assert_eq!(attached_to(&s, your_active(&s)).len(), 1);
            if !attack {
                assert_eq!(s.pause(), &Pause::Commands(0));
                let again = ability(&s);
                assert_eq!(s.submit(again), Err(Reason::AbilityAlreadyUsed));
            }
            assert_checks(&s);
        }
    }

    /// An attack is legal whatever it does; an Ability that would do nothing can't be used.
    #[test]
    fn with_no_energy_the_attack_offers_nothing_and_the_ability_cannot_be_used() {
        let mut s = board(&[]);
        let hand = s.state().players[0].hand.clone();
        let used = ability(&s);
        assert_eq!(s.submit(used), Err(Reason::WouldHaveNoEffect));
        s.submit(SPEND).unwrap();
        assert!(!matches!(s.pause(), Pause::Choice(_)), "{:?}", s.pause());
        assert_eq!(s.state().players[0].hand, hand);
        assert_checks(&s);
    }
}
