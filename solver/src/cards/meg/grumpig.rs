// Grumpig (MEG-63), Ability Energized Steps: "Once during your turn, when you play this Pokémon from your
// hand to evolve 1 of your Pokémon, you may use this Ability. Look at the top 4 cards of your deck and
// attach any number of Basic Energy cards you find there to your Pokémon in any way you like. Shuffle the
// other cards back into your deck." Its attack, Psychic Sphere, has no text.

card! {
    name: "Grumpig",
    print: "MEG-63",
    review: Draft,
    ability: once_per_turn(look_at_top(
        4,
        basic_energy(),
        any_number(),
        in_any_way(pokemon_in_play(Yours)),
        ShuffledIn,
    ))
    .when_played_from_hand_to_evolve()
    .may(),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{ChoiceKind, Command, Outcome, Pause, Pick, Session};
    use crate::game::action::ChangeKind;

    const SPOINK: &str = "MEG-62";
    const GRUMPIG: &str = "MEG-63";
    const MAKUHITA: &str = "MEG-72";
    const PSYCHIC: &str = "MEE-5";
    const FIRE: &str = "MEE-2";

    /// Grumpig played onto the Active Spoink, its Ability used or not.
    fn evolved(used: bool) -> Session<'static> {
        let mut s = with_in_deck(SPOINK, &[MAKUHITA], &[GRUMPIG], &[PSYCHIC, PSYCHIC, FIRE]);
        next_turn(&mut s, MAKUHITA);
        let card = in_hand(&s, GRUMPIG)[0];
        let onto = your_active(&s);
        s.submit(Command::Evolve { card, onto }).unwrap();
        assert_eq!(asked(&s, ChoiceKind::May), (vec![onto], 0, 1));
        s.answer(&[Pick::Card(onto)][..used as usize]).unwrap();
        s
    }

    #[test]
    fn when_it_evolves_any_number_go_to_your_pokemon_in_any_way() {
        let mut s = evolved(true);
        s.call(Outcome::Cards(prints(&[FIRE, PSYCHIC, MAKUHITA, PSYCHIC])))
            .unwrap();
        let (found, min, max) = asked(&s, ChoiceKind::Search);
        assert_eq!((found.len(), min, max), (3, 0, 3));
        pick(&mut s, &found);
        let on = [your_active(&s), benched(&s, 0)[0]];
        for onto in [1, 0, 0] {
            assert_eq!(asked(&s, ChoiceKind::InPlay), (on.to_vec(), 1, 1));
            pick(&mut s, &[on[onto]]);
        }
        assert_eq!(
            on.map(|id| prints_on(&s, id)),
            [vec![PSYCHIC, PSYCHIC], vec![FIRE]]
        );
        assert_eq!(last_changes(&s).last(), Some(&ChangeKind::Shuffle { player: 0 }));
        assert_checks(&s);
    }

    #[test]
    fn you_may_leave_it() {
        let s = evolved(false);
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert!(!last_changes(&s).contains(&ChangeKind::Shuffle { player: 0 }));
    }
}
