// Archaludon ex (SSP-130), Ability Assemble Alloy: "When you play this Pokémon from your hand to evolve 1
// of your Pokémon during your turn, you may attach up to 2 Basic Metal Energy cards from your discard
// pile to your Metal Pokémon in any way you like."
// Attack Metal Defender {M}{M}{M}, 220: "During your opponent's next turn, this Pokémon has no Weakness."
// "Up to 2" in an Ability is at least 1 once it is used (TPCi Rules Team, 2026-02-19,
// https://compendium.pokegym.net/ruling/2301/).

card! {
    name: "Archaludon ex",
    print: "SSP-130",
    review: Draft,
    ability: once_per_turn(attach(
        Discard,
        basic_energy().of_type(Metal),
        up_to(2),
        in_any_way(pokemon_in_play(Yours)).that(pokemon().of_type(Metal)),
    ))
    .when_played_from_hand_to_evolve()
    .may(),
    attack "Metal Defender": during_opponents_next_turn(weakness(None)),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{ChoiceKind, Command, Pause, Session};
    use crate::game::Id;

    const DURALUDON: &str = "PFL-74"; // Metal
    const ARCHALUDON_EX: &str = "SSP-130"; // Metal
    const MAKUHITA: &str = "MEG-72";
    const METAL: &str = "MEE-8";
    const FIRE: &str = "MEE-2";

    /// Archaludon ex put onto the Active Duraludon on your second turn.
    fn evolved(bench: &[&[&str]], discarded: &[&str]) -> (Session<'static>, Vec<Id>) {
        let (mut s, pile) = with_discard_pile(&[DURALUDON], bench, &[ARCHALUDON_EX], discarded);
        next_turn(&mut s, MAKUHITA);
        let card = in_hand(&s, ARCHALUDON_EX)[0];
        let onto = your_active(&s);
        s.submit(Command::Evolve { card, onto }).unwrap();
        (s, pile)
    }

    fn may(s: &mut Session, yes: bool) {
        let Pause::Choice(choice) = s.pause() else {
            panic!("{:?}", s.pause());
        };
        assert_eq!(choice.kind, ChoiceKind::May);
        let answer = if yes { choice.options.clone() } else { Vec::new() };
        s.answer(&answer).unwrap();
    }

    #[test]
    fn when_it_evolves_2_basic_metal_energy_go_to_your_metal_pokemon_in_any_way() {
        let bench: [&[&str]; 2] = [&[DURALUDON], &[MAKUHITA]];
        for (first, second) in [(0, 0), (0, 1), (1, 1)] {
            let (mut s, pile) = evolved(&bench, &[METAL, FIRE, METAL, METAL]);
            let on = [your_active(&s), benched(&s, 0)[0]];
            may(&mut s, true);
            assert_eq!(asked(&s, ChoiceKind::Search), (vec![pile[0], pile[0]], 1, 2));
            pick(&mut s, &[pile[0], pile[0]]);
            // One Pokémon for each card; the same one may get both.
            for onto in [first, second] {
                assert_eq!(asked(&s, ChoiceKind::InPlay), (on.to_vec(), 1, 1));
                pick(&mut s, &[on[onto]]);
            }
            assert_eq!(s.pause(), &Pause::Commands(0));
            let on_active = [first, second].iter().filter(|&&i| i == 0).count();
            assert_eq!(attached_to(&s, on[0]).len(), on_active);
            assert_eq!(attached_to(&s, on[1]).len(), 2 - on_active);
            assert_checks(&s);
        }
    }

    #[test]
    fn it_may_attach_none_by_not_being_used() {
        let (mut s, _) = evolved(&[], &[METAL]);
        may(&mut s, false);
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert!(attached_to(&s, your_active(&s)).is_empty());
        assert_checks(&s);
    }

    #[test]
    fn with_no_basic_metal_energy_in_the_discard_pile_it_is_not_asked() {
        let (s, _) = evolved(&[], &[FIRE]);
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_checks(&s);
    }
}
