// Shelmet (WHT-8), Ability Stimulated Evolution: "If you have Karrablast in play, this Pokémon can
// evolve during your first turn or the turn you play it."
// Headbutt Bounce {C}, 10, has no text.

card! {
    name: "Shelmet",
    print: "WHT-8",
    review: Draft,
    continuous: can_evolve_on_your_first_turn_or_the_turn_played().when(in_play_named("Karrablast")),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Reason, Session};
    use crate::game::Id;

    const SHELMET: &str = "WHT-8";
    const ACCELGOR: &str = "WHT-9"; // Stage 1
    const KARRABLAST: &str = "JTG-9"; // no Ability
    const ESCAVALIER: &str = "BLK-60"; // Stage 1, from Karrablast
    const MAKUHITA: &str = "MEG-72";

    fn evolve(s: &mut Session, print: &str, onto: Id) -> Result<(), Reason> {
        let card = in_hand(s, print)[0];
        s.submit(Command::Evolve { card, onto })
    }

    #[test]
    fn with_karrablast_in_play_it_evolves_on_your_first_turn() {
        let mut s = with_in_deck(SHELMET, &[KARRABLAST], &[ACCELGOR], &[]);
        let onto = your_active(&s);
        evolve(&mut s, ACCELGOR, onto).unwrap();
        assert_checks(&s);
    }

    #[test]
    fn without_it_or_with_only_your_opponents_it_waits() {
        let alone = with_in_deck(SHELMET, &[], &[ACCELGOR], &[]);
        let theirs = facing(&[SHELMET, ACCELGOR], 0, &[KARRABLAST], 0);
        for mut s in [alone, theirs] {
            let onto = your_active(&s);
            assert_eq!(evolve(&mut s, ACCELGOR, onto), Err(Reason::FirstTurn));
        }
    }

    #[test]
    fn it_evolves_the_turn_you_play_it() {
        let mut s = with_in_deck(MAKUHITA, &[KARRABLAST], &[SHELMET, ACCELGOR], &[]);
        next_turn(&mut s, MAKUHITA);
        let card = in_hand(&s, SHELMET)[0];
        s.submit(Command::PlayBasic { card }).unwrap();
        evolve(&mut s, ACCELGOR, card).unwrap();
        assert_checks(&s);
    }

    #[test]
    fn once_karrablast_has_evolved_it_is_not_in_play() {
        let mut s = with_in_deck(MAKUHITA, &[KARRABLAST], &[SHELMET, ACCELGOR, ESCAVALIER], &[]);
        next_turn(&mut s, MAKUHITA);
        let card = in_hand(&s, SHELMET)[0];
        s.submit(Command::PlayBasic { card }).unwrap();
        let other = benched(&s, 0)[0];
        evolve(&mut s, ESCAVALIER, other).unwrap();
        assert_eq!(evolve(&mut s, ACCELGOR, card), Err(Reason::PutIntoPlayThisTurn));
    }
}
