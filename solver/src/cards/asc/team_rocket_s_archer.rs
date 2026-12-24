// Team Rocket's Archer (ASC-201): "You can use this card only if any of your Team Rocket's Pokémon
// were Knocked Out during your opponent's last turn. Each player shuffles their hand into their deck.
// Then, you draw 5 cards, and your opponent draws 3 cards."
// A Knock Out in Pokémon Checkup is between turns, not during your opponent's turn (Teammates:
// "Poison damage takes place in between turns", TPCi Rules Team, 2015-02-05,
// https://compendium.pokegym.net/ruling/1184/).

card! {
    name: "Team Rocket's Archer",
    print: "ASC-201",
    review: Draft,
    supporter: provided(knocked_out_during_opponents_last_turn_of(
        pokemon().of_trainer("Team Rocket's"),
    ))
    .then(shuffle_hand_into_deck().each_player())
    .then(draw(5))
    .then(opponent_draws(3)),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Pause, Reason, Session};
    use crate::game::action::ActionKind;

    const ARCHER: &str = "ASC-201";
    const MIMIKYU: &str = "ASC-97"; // Team Rocket's Mimikyu, 60 HP
    const MAKUHITA: &str = "MEG-72"; // 80 HP
    const PIKACHU_EX: &str = "PRE-28"; // Tail Whap {C}: 30
    const FIGHTING: &str = "MEE-14";

    fn to_your_commands(s: &mut Session) {
        loop {
            match s.pause().clone() {
                Pause::Commands(0) => return,
                Pause::Choice(choice) => s.answer(&choice.options[..choice.min as usize]).unwrap(),
                _ => s.roll().unwrap(),
            }
        }
    }

    /// You go first with `active` Active (`damage` on it) and another Pokémon Benched; on their turn 1
    /// Pikachu ex uses Tail Whap; at your turn 2's commands.
    fn after_their_attack(active: &str, benched: &str, damage: u32) -> Session<'static> {
        let s = facing(&[active, benched, ARCHER], 1, &[PIKACHU_EX, FIGHTING], 0);
        let s = with_on_active(&s, 1, &[FIGHTING]);
        let yours = your_active(&s);
        let mut s = with_damage(&s, yours, damage);
        s.submit(Command::EndTurn).unwrap();
        s.roll().unwrap(); // their draw
        s.submit(Command::Attack { attack: 0 }).unwrap();
        to_your_commands(&mut s);
        s
    }

    fn knocked_out(s: &Session) -> bool {
        let is = |n: &crate::game::record::Node| matches!(n.action.kind, ActionKind::KnockOut { .. });
        s.record().nodes.iter().any(is)
    }

    fn cannot_be_played(mut s: Session) {
        let card = in_hand(&s, ARCHER)[0];
        assert_eq!(s.submit(Command::PlayCard { card }), Err(Reason::ConditionNotMet));
    }

    #[test]
    fn after_a_team_rockets_pokemon_was_knocked_out_you_draw_5_and_they_draw_3() {
        let mut s = after_their_attack(MIMIKYU, MAKUHITA, 30);
        assert!(knocked_out(&s));
        let card = in_hand(&s, ARCHER)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        to_your_commands(&mut s);
        assert_eq!(s.state().players[0].hand.len(), 5);
        assert_eq!(s.state().players[1].hand.len(), 3);
        assert_checks(&s);
    }

    #[test]
    fn another_pokemon_knocked_out_does_not_count_whatever_is_in_play() {
        let s = after_their_attack(MAKUHITA, MIMIKYU, 60);
        assert!(knocked_out(&s));
        cannot_be_played(s);
    }

    #[test]
    fn with_no_knock_out_it_cannot_be_played() {
        let s = after_their_attack(MIMIKYU, MAKUHITA, 0);
        assert!(!knocked_out(&s));
        cannot_be_played(s);
    }
}
