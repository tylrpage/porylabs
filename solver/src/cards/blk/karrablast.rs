// Karrablast (BLK-9), Ability Stimulated Evolution: "If you have Shelmet in play, this Pokémon can
// evolve during your first turn or the turn you play it."
// Horn Attack {C}, 10, has no text.

card! {
    name: "Karrablast",
    print: "BLK-9",
    review: Draft,
    continuous: can_evolve_on_your_first_turn_or_the_turn_played().when(in_play_named("Shelmet")),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Reason, Session};
    use crate::game::Id;

    const KARRABLAST: &str = "BLK-9";
    const ESCAVALIER: &str = "BLK-60"; // Stage 1
    const SHELMET: &str = "JTG-12"; // no Ability
    const ACCELGOR: &str = "WHT-9"; // Stage 1, from Shelmet
    const MAKUHITA: &str = "MEG-72";

    fn evolve(s: &mut Session, print: &str, onto: Id) -> Result<(), Reason> {
        let card = in_hand(s, print)[0];
        s.submit(Command::Evolve { card, onto })
    }

    #[test]
    fn with_shelmet_in_play_it_evolves_on_your_first_turn() {
        let mut s = with_in_deck(KARRABLAST, &[SHELMET], &[ESCAVALIER], &[]);
        let onto = your_active(&s);
        evolve(&mut s, ESCAVALIER, onto).unwrap();
        assert_checks(&s);
    }

    #[test]
    fn without_it_or_with_only_your_opponents_it_waits() {
        let alone = with_in_deck(KARRABLAST, &[], &[ESCAVALIER], &[]);
        let theirs = facing(&[KARRABLAST, ESCAVALIER], 0, &[SHELMET], 0);
        for mut s in [alone, theirs] {
            let onto = your_active(&s);
            assert_eq!(evolve(&mut s, ESCAVALIER, onto), Err(Reason::FirstTurn));
        }
    }

    #[test]
    fn it_evolves_the_turn_you_play_it() {
        let mut s = with_in_deck(MAKUHITA, &[SHELMET], &[KARRABLAST, ESCAVALIER], &[]);
        next_turn(&mut s, MAKUHITA);
        let card = in_hand(&s, KARRABLAST)[0];
        s.submit(Command::PlayBasic { card }).unwrap();
        evolve(&mut s, ESCAVALIER, card).unwrap();
        assert_checks(&s);
    }

    #[test]
    fn once_shelmet_has_evolved_it_is_not_in_play() {
        let mut s = with_in_deck(MAKUHITA, &[SHELMET], &[KARRABLAST, ESCAVALIER, ACCELGOR], &[]);
        next_turn(&mut s, MAKUHITA);
        let card = in_hand(&s, KARRABLAST)[0];
        s.submit(Command::PlayBasic { card }).unwrap();
        let other = benched(&s, 0)[0];
        evolve(&mut s, ACCELGOR, other).unwrap();
        assert_eq!(evolve(&mut s, ESCAVALIER, card), Err(Reason::PutIntoPlayThisTurn));
    }
}
