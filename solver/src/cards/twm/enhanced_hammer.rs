// Enhanced Hammer (TWM-148): "Discard a Special Energy from 1 of your opponent's Pokémon."

card! {
    name: "Enhanced Hammer",
    print: "TWM-148",
    review: Draft,
    item: leaves_play(
        attached(special_energy(), 1, choose(1, pokemon_in_play(Opponents))),
        Discard,
    ),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{ChoiceKind, Command, Pause, Reason, Session};
    use crate::game::Id;

    const HAMMER: &str = "TWM-148";
    const MAKUHITA: &str = "MEG-72";
    const FIGHTING: &str = "MEE-14";
    const MIST_ENERGY: &str = "TEF-161";
    const PRISM_ENERGY: &str = "ASC-216";
    const AIR_BALLOON: &str = "ASC-181";

    /// The Hammer in hand, `yours` on your Active and `theirs` on the opponent's.
    fn board(yours: &[&str], theirs: &[&str]) -> Session<'static> {
        let s = facing(
            &[MAKUHITA, HAMMER, MIST_ENERGY],
            0,
            &[
                MAKUHITA,
                MAKUHITA,
                FIGHTING,
                MIST_ENERGY,
                PRISM_ENERGY,
                AIR_BALLOON,
            ],
            1,
        );
        with_on_active(&with_on_active(&s, 0, yours), 1, theirs)
    }

    fn on_theirs(s: &Session) -> Vec<Id> {
        s.state().players[1].active.as_ref().unwrap().attached.clone()
    }

    fn play(s: &mut Session) -> Result<(), Reason> {
        let card = in_hand(s, HAMMER)[0];
        s.submit(Command::PlayCard { card })
    }

    #[test]
    fn it_discards_the_special_energy_chosen_from_an_opponents_pokemon_that_has_one() {
        let mut s = board(&[], &[FIGHTING, MIST_ENERGY, AIR_BALLOON, PRISM_ENERGY]);
        let on = on_theirs(&s);
        play(&mut s).unwrap();
        // Their Benched Pokémon has none.
        assert_eq!(asked(&s, ChoiceKind::InPlay), (vec![opponents_active(&s)], 1, 1));
        let theirs = opponents_active(&s);
        pick(&mut s, &[theirs]);
        assert_eq!(asked(&s, ChoiceKind::Discard), (vec![on[1], on[3]], 1, 1));
        pick(&mut s, &[on[3]]);
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(s.state().players[1].discard, [on[3]]);
        assert_eq!(on_theirs(&s), on[..3]);
        assert_checks(&s);
    }

    #[test]
    fn with_no_special_energy_on_the_opponents_pokemon_it_cannot_be_played() {
        let mut s = board(&[MIST_ENERGY], &[FIGHTING, AIR_BALLOON]);
        assert_eq!(play(&mut s), Err(Reason::WouldHaveNoEffect));
    }
}
