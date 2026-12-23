// Black Belt's Training (JTG-143): "During this turn, attacks used by your Pokémon do 40 more
// damage to your opponent's Active Pokémon ex (before applying Weakness and Resistance)."

card! {
    name: "Black Belt's Training",
    print: "JTG-143",
    review: Draft,
    supporter: during_this_turn(damage_done(40).to(opponents_active().that(pokemon().ex()))),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Outcome, Session};
    use crate::game::action::ChangeKind;

    const TRAINING: &str = "JTG-143";
    const MAKUHITA: &str = "MEG-72"; // Corkscrew Punch {F}: 10
    const TATSUGIRI_EX: &str = "SSP-142"; // no Weakness
    const PIKACHU_EX: &str = "PRE-28"; // Weakness Fighting
    const FIGHTING: &str = "MEE-14";

    /// Going second, Makuhita Active with {F}, Black Belt's Training in hand, against
    /// `defender`.
    fn ready(defender: &str) -> Session<'static> {
        let s = facing_going_second(&[MAKUHITA, FIGHTING, TRAINING], 0, &[defender], 0);
        with_on_active(&s, 0, &[FIGHTING])
    }

    fn train(s: &mut Session) {
        let card = in_hand(s, TRAINING)[0];
        s.submit(Command::PlayCard { card }).unwrap();
    }

    fn does(s: &mut Session, amount: u32) {
        let target = opponents_active(s);
        assert_eq!(
            attack(s, 0),
            [ChangeKind::Damage {
                pokemon: target,
                amount
            }]
        );
        assert_checks(s);
    }

    #[test]
    fn it_does_40_more_to_their_active_ex_before_weakness() {
        // 10 + 40; for Pikachu ex, weak to Fighting, (10 + 40) × 2.
        for (ex, amount) in [(TATSUGIRI_EX, 50), (PIKACHU_EX, 100)] {
            let mut s = ready(ex);
            train(&mut s);
            does(&mut s, amount);
        }
    }

    #[test]
    fn it_adds_nothing_against_a_pokemon_that_is_not_ex() {
        let mut s = ready(MAKUHITA);
        train(&mut s);
        does(&mut s, 10);
    }

    #[test]
    fn it_lasts_only_the_turn_it_was_played() {
        let mut s = ready(TATSUGIRI_EX);
        train(&mut s);
        s.submit(Command::EndTurn).unwrap();
        s.call(Outcome::Cards(prints(&[MAKUHITA]))).unwrap();
        s.submit(Command::EndTurn).unwrap();
        s.call(Outcome::Cards(prints(&[MAKUHITA]))).unwrap();
        does(&mut s, 10);
    }
}
