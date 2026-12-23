// Luxio (POR-27), Ability Fighting Roar: "If your opponent's Active Pokémon is a Pokémon ex, this
// Pokémon can evolve during your first turn or the turn you play it."
// Static Shock {L}{C}, 40, has no text.

card! {
    name: "Luxio",
    print: "POR-27",
    review: Draft,
    continuous: can_evolve_on_your_first_turn_or_the_turn_played().when(opponents_active_is(pokemon().ex())),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Reason, Session};

    const SHINX: &str = "POR-26";
    const LUXIO: &str = "POR-27";
    const LUXRAY: &str = "POR-28"; // Stage 2
    const PIKACHU_EX: &str = "PRE-28";
    const MEGA_LUCARIO_EX: &str = "ASC-113";
    const RIOLU: &str = "MEG-76";
    const MAKUHITA: &str = "MEG-72";

    /// Your turn 2, going second: Shinx Active evolved into Luxio this turn, Luxray in hand,
    /// against `theirs` with `bench` of them Benched.
    fn evolved(theirs: &[&str], bench: usize) -> Session<'static> {
        let mut s = facing_going_second(&[SHINX, LUXIO, LUXRAY], 0, theirs, bench);
        s.submit(Command::EndTurn).unwrap();
        answer_only_choices(&mut s);
        s
    }

    fn evolve(s: &mut Session, print: &str) -> Result<(), Reason> {
        let card = in_hand(s, print)[0];
        let onto = your_active(s);
        s.submit(Command::Evolve { card, onto })
    }

    fn to_your_turn(s: &mut Session) {
        use crate::engine::{Outcome, Pause};
        while !matches!(s.pause(), Pause::Commands(0)) {
            match s.pause().clone() {
                Pause::Chance(_) => s.call(Outcome::Cards(prints(&[MAKUHITA]))).unwrap(),
                Pause::Commands(_) => s.submit(Command::EndTurn).unwrap(),
                _ => answer_only_choices(s),
            }
        }
    }

    #[test]
    fn against_an_active_pokemon_ex_it_evolves_the_turn_it_evolved() {
        let mut s = evolved(&[PIKACHU_EX], 0);
        to_your_turn(&mut s);
        evolve(&mut s, LUXIO).unwrap();
        evolve(&mut s, LUXRAY).unwrap();
        assert_checks(&s);
    }

    #[test]
    fn a_mega_evolution_pokemon_ex_is_one() {
        let s = facing_going_second(&[SHINX, LUXIO, LUXRAY], 0, &[RIOLU, MEGA_LUCARIO_EX], 0);
        let mut s = with_on_active(&s, 1, &[MEGA_LUCARIO_EX]);
        s.submit(Command::EndTurn).unwrap();
        to_your_turn(&mut s);
        evolve(&mut s, LUXIO).unwrap();
        evolve(&mut s, LUXRAY).unwrap();
    }

    #[test]
    fn against_any_other_active_it_waits_a_pokemon_ex_on_the_bench_too() {
        let mut s = evolved(&[MAKUHITA, PIKACHU_EX], 1);
        to_your_turn(&mut s);
        evolve(&mut s, LUXIO).unwrap();
        assert_eq!(evolve(&mut s, LUXRAY), Err(Reason::EvolvedThisTurn));
    }

    #[test]
    fn its_text_is_not_shinxs() {
        let s = facing_going_second(&[SHINX, LUXIO], 0, &[PIKACHU_EX], 0);
        let mut s = s;
        assert_eq!(evolve(&mut s, LUXIO), Err(Reason::FirstTurn));
    }
}
