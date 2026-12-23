// Darmanitan (BLK-14), Attack Smashing Headbutt {R}{C}{C}{C}, 180: "Discard 2 Energy from this
// Pokémon." Its other attack, Searing Flame, is the Burned template.
// The Energy is discarded after the damage (2024-07-11,
// https://compendium.pokegym.net/ruling/2002/); a card counts for the Energy it provides (2024-09-12,
// https://compendium.pokegym.net/ruling/2031/).

card! {
    name: "Darmanitan",
    print: "BLK-14",
    review: Draft,
    attack "Smashing Headbutt": leaves_play(attached(energy(), 2, this_pokemon()), Discard),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Pause, Pick, Session};
    use crate::game::Id;
    use crate::game::action::ChangeKind;

    const DARUMAKA: &str = "BLK-13";
    const DARMANITAN: &str = "BLK-14";
    const FIRE: &str = "MEE-2";
    const MAKUHITA: &str = "MEG-72";

    /// Darmanitan with these Energy, after Smashing Headbutt's damage: the cards on it, and the
    /// answers there are.
    fn headbutt(energy: &[&str]) -> (Session<'static>, Vec<Id>, Vec<Vec<Pick>>) {
        let yours = [&[DARUMAKA, DARMANITAN][..], energy].concat();
        let s = facing_going_second(&yours, 0, &[MAKUHITA, MAKUHITA], 1);
        let mut s = with_on_active(&s, 0, &yours[1..]);
        let on = s.state().players[0].active.as_ref().unwrap().attached.clone();
        s.submit(Command::Attack { attack: 1 }).unwrap();
        let Pause::Choice(choice) = s.pause().clone() else {
            panic!("{:?}", s.pause())
        };
        let answers = match choice.only.is_empty() {
            false => choice.only,
            true => vec![choice.options.into_iter().take(choice.min as usize).collect()],
        };
        (s, on, answers)
    }

    #[test]
    fn it_does_180_then_discards_2_energy() {
        let (mut s, on, _) = headbutt(&[FIRE, FIRE, FIRE, FIRE]);
        let at = s.record().nodes.len();
        assert_eq!(s.answer(&[Pick::Card(on[0])]), Err(crate::engine::Reason::TooFew));
        s.answer(&[Pick::Card(on[0]), Pick::Card(on[1])]).unwrap();
        assert_eq!(s.state().players[0].discard, on[..2]);
        let changes = &s.record().nodes[at].action.changes;
        assert!(matches!(changes[0].kind, ChangeKind::Damage { amount: 180, .. }));
        assert_checks(&s);
    }

    #[test]
    fn a_card_that_provides_2_energy_is_enough_alone() {
        let (mut s, on, answers) = headbutt(&[FIRE, FIRE, DOUBLE_COLORLESS_ENERGY]);
        assert!(answers.contains(&vec![Pick::Card(on[2])]), "{answers:?}");
        assert!(!answers.contains(&vec![Pick::Card(on[0])]), "{answers:?}");
        s.answer(&[Pick::Card(on[2])]).unwrap();
        assert_eq!(s.state().players[0].discard, [on[2]]);
        assert_checks(&s);
    }
}
