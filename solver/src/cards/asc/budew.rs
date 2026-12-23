// Budew (ASC-16), Itchy Pollen {}, 10: "During your opponent's next turn, they can't play any
// Item cards from their hand." A lockout on the player (`docs/engine.md`, "Lockouts").

card! {
    name: "Budew",
    print: "ASC-16",
    review: Draft,
    attack "Itchy Pollen": opponent_cant_play_items_next_turn(),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Outcome, Pause, Reason, Session};
    use crate::game::action::ChangeKind;

    const BUDEW: &str = "ASC-16";
    const AIR_BALLOON: &str = "ASC-181"; // a Pokémon Tool, so not an Item
    const MAKUHITA: &str = "MEG-72";

    /// Their card of this print played from their hand, as the engine judges it.
    fn their_verdict(s: &Session, print: &str) -> Result<(), Reason> {
        let state = s.state();
        let card = *state.players[1]
            .hand
            .iter()
            .find(|&&id| state.print_of(id) == Some(print))
            .unwrap_or_else(|| panic!("{print} in their hand"));
        s.legal_commands()
            .into_iter()
            .find(|(c, _)| *c == Command::PlayCard { card })
            .map(|(_, v)| v)
            .expect("a generated command")
    }

    /// Itchy Pollen on your first turn going second, then at their commands.
    fn after_itchy_pollen() -> Session<'static> {
        let theirs = [MAKUHITA, BLANK_ITEM, AIR_BALLOON, BLANK_SUPPORTER];
        let mut s = facing_going_second(&[BUDEW, BLANK_ITEM], 0, &theirs, 0);
        let target = opponents_active(&s);
        assert_eq!(
            attack(&mut s, 0),
            [ChangeKind::Damage {
                pokemon: target,
                amount: 10
            }]
        );
        s.call(Outcome::Cards(prints(&[MAKUHITA]))).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(1));
        s
    }

    #[test]
    fn during_their_next_turn_they_cant_play_items_but_can_play_other_trainers() {
        let s = after_itchy_pollen();
        assert_eq!(their_verdict(&s, BLANK_ITEM), Err(Reason::ItemsLockedOut));
        assert_eq!(their_verdict(&s, AIR_BALLOON), Ok(()));
        assert_eq!(their_verdict(&s, BLANK_SUPPORTER), Ok(()));
        assert_checks(&s);
    }

    #[test]
    fn the_turn_after_that_they_can_play_items_again() {
        let mut s = after_itchy_pollen();
        s.submit(Command::EndTurn).unwrap();
        s.call(Outcome::Cards(prints(&[MAKUHITA]))).unwrap();
        // Your own Items are never locked.
        let card = in_hand(&s, BLANK_ITEM)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        s.submit(Command::EndTurn).unwrap();
        s.call(Outcome::Cards(prints(&[MAKUHITA]))).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(1));
        assert_eq!(their_verdict(&s, BLANK_ITEM), Ok(()));
        assert_checks(&s);
    }
}
