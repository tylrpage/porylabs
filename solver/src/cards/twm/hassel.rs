// Hassel (TWM-151): "You can use this card only if any of your Pokémon were Knocked Out during your
// opponent's last turn. Look at the top 8 cards of your deck and put up to 3 of them into your hand.
// Shuffle the other cards back into your deck."
// "Up to 3" of cards of any kind is at least 1 (2026-02-19,
// https://compendium.pokegym.net/ruling/2301/). The Knock Out: as Unfair Stamp's (TWM-165).

card! {
    name: "Hassel",
    print: "TWM-151",
    review: Draft,
    supporter: provided(knocked_out_during_opponents_last_turn())
        .then(look_at_top(8, any_card(), up_to(3), Hand, ShuffledIn)),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Pause, Reason, Session};
    use crate::game::action::ChangeKind;

    const HASSEL: &str = "TWM-151";
    const MAKUHITA: &str = "MEG-72"; // 80 HP
    const PIKACHU_EX: &str = "PRE-28"; // Tail Whap {C}: 30
    const FIGHTING: &str = "MEE-14";

    /// At your turn 2's commands with Hassel in hand: their Pikachu ex used Tail Whap on your
    /// Makuhita, with `damage` on it already.
    fn after_their_attack(damage: u32) -> Session<'static> {
        let s = facing(&[MAKUHITA, MAKUHITA, HASSEL], 1, &[PIKACHU_EX, FIGHTING], 0);
        let s = with_on_active(&s, 1, &[FIGHTING]);
        let yours = s.state().players[0].active.as_ref().unwrap().stack[0];
        let mut s = with_damage(&s, yours, damage);
        s.submit(Command::EndTurn).unwrap();
        s.roll().unwrap();
        s.submit(Command::Attack { attack: 0 }).unwrap();
        loop {
            match s.pause().clone() {
                Pause::Commands(0) => return s,
                Pause::Choice(choice) => {
                    let picks: Vec<_> = choice.options.iter().take(choice.min as usize).cloned().collect();
                    s.answer(&picks).unwrap();
                }
                _ => s.roll().unwrap(),
            }
        }
    }

    #[test]
    fn after_a_knock_out_you_take_1_to_3_of_the_top_8() {
        let mut s = after_their_attack(60);
        let card = in_hand(&s, HASSEL)[0];
        let (hand, deck) = (s.state().players[0].hand.len(), s.state().players[0].deck.size());
        s.submit(Command::PlayCard { card }).unwrap();
        s.roll().unwrap();
        let Pause::Choice(choice) = s.pause().clone() else {
            panic!("{:?}", s.pause())
        };
        assert_eq!((choice.min, choice.max), (1, 3));
        s.answer(&choice.options[..3]).unwrap();
        let me = &s.state().players[0];
        assert_eq!((me.hand.len(), me.deck.size()), (hand - 1 + 3, deck - 3));
        assert!(last_changes(&s).contains(&ChangeKind::Shuffle { player: 0 }));
        assert_checks(&s);
    }

    #[test]
    fn with_no_knock_out_it_cannot_be_played() {
        let s = after_their_attack(0);
        let card = in_hand(&s, HASSEL)[0];
        assert!(
            s.legal_commands()
                .contains(&(Command::PlayCard { card }, Err(Reason::ConditionNotMet)))
        );
    }
}
