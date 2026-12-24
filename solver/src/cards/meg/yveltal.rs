// Yveltal (MEG-88), Attack Clutch {D}, 20: "During your opponent's next turn, the Defending Pokémon
// can't retreat."
// A lockout (`docs/engine.md`, "Lockouts"): it ends when the Pokémon moves to the Bench, evolves or
// devolves.

card! {
    name: "Yveltal",
    print: "MEG-88",
    review: Draft,
    attack "Clutch": defending_cant_retreat_next_turn(),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Outcome, Pause, Reason, Session};
    use crate::game::action::ChangeKind;

    const YVELTAL: &str = "MEG-88";
    const DARKNESS: &str = "MEE-7";
    const RIOLU: &str = "ASC-112"; // Retreat Cost 2
    const LUCARIO: &str = "30C-83"; // Stage 1 from Riolu, Retreat Cost 2
    const FIGHTING: &str = "MEE-6";

    /// Clutch on Riolu, with 2 Energy, on your first turn going second; then at their commands.
    fn after_clutch() -> Session<'static> {
        let theirs = [RIOLU, RIOLU, FIGHTING, FIGHTING, LUCARIO];
        let s = facing_going_second(&[YVELTAL, DARKNESS], 0, &theirs, 1);
        let s = with_on_active(&s, 0, &[DARKNESS]);
        let mut s = with_on_active(&s, 1, &[FIGHTING, FIGHTING]);
        let target = opponents_active(&s);
        let damage = ChangeKind::Damage {
            pokemon: target,
            amount: 20,
        };
        assert_eq!(attack(&mut s, 0), [damage]);
        s.call(Outcome::Cards(prints(&["MEG-72"]))).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(1));
        s
    }

    fn retreat(s: &mut Session) -> Result<(), Reason> {
        let to = s.state().players[1].bench[0].stack[0];
        s.submit(Command::Retreat { to })
    }

    #[test]
    fn the_defending_pokemon_cant_retreat_during_the_opponents_next_turn() {
        let mut s = after_clutch();
        assert_eq!(retreat(&mut s), Err(Reason::RetreatLockedOut));
        assert_checks(&s);
    }

    #[test]
    fn once_it_evolves_it_can() {
        let mut s = after_clutch();
        let state = s.state();
        let hand = &state.players[1].hand;
        let card = *hand
            .iter()
            .find(|id| state.print_of(**id) == Some(LUCARIO))
            .unwrap();
        let onto = active_of(&s, 1);
        s.submit(Command::Evolve { card, onto }).unwrap();
        assert_eq!(retreat(&mut s), Ok(()));
        assert_checks(&s);
    }

    fn active_of(s: &Session, player: usize) -> crate::game::Id {
        s.state().players[player].active.as_ref().unwrap().stack[0]
    }
}
