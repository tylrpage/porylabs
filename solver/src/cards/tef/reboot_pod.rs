// Reboot Pod (TEF-158), an ACE SPEC: "Attach a Basic Energy card from your discard pile to each of your
// Future Pokémon."
// With fewer Energy cards than Future Pokémon it attaches them all, the player choosing which Pokémon
// get one: no ruling on the card (the compendium was searched for it on 2026-12-23); the rule is the
// general one in `docs/rulings.md`, "Playing a card" (an effect is carried out as far as it can be).

card! {
    name: "Reboot Pod",
    print: "TEF-158",
    review: Draft,
    item: attach(
        Discard,
        basic_energy(),
        all(),
        one_on_each(pokemon_in_play(Yours)).that(pokemon().future()),
    ),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{ChoiceKind, Command, Pause, Reason, Session};

    const POD: &str = "TEF-158";
    const IRON_HANDS: &str = "TEF-61"; // Future
    const IRON_LEAVES: &str = "TWM-19"; // Future
    const MAKUHITA: &str = "MEG-72";
    const FIRE: &str = "MEE-2";
    const WATER: &str = "MEE-3";
    const PSYCHIC: &str = "MEE-5";

    fn play(s: &mut Session) -> Result<(), Reason> {
        let card = in_hand(s, POD)[0];
        s.submit(Command::PlayCard { card }).map(|_| ())
    }

    #[test]
    fn every_future_pokemon_gets_one_of_the_energy_chosen() {
        let bench: [&[&str]; 2] = [&[MAKUHITA], &[IRON_LEAVES]];
        let (mut s, pile) = with_discard_pile(&[IRON_HANDS], &bench, &[POD], &[FIRE, WATER, PSYCHIC]);
        let (active, on) = (your_active(&s), benched(&s, 0));
        play(&mut s).unwrap();
        // One for each of the two: no fewer.
        assert_eq!(asked(&s, ChoiceKind::Search), (pile.clone(), 2, 2));
        pick(&mut s, &[pile[0], pile[1]]);
        assert_eq!(asked(&s, ChoiceKind::InPlay), (vec![active, on[1]], 1, 1));
        pick(&mut s, &[on[1]]);
        // The other gets the other.
        assert_eq!(asked(&s, ChoiceKind::InPlay), (vec![active], 1, 1));
        answer_only_choices(&mut s);
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(attached_to(&s, on[1]), [pile[0]]);
        assert_eq!(attached_to(&s, active), [pile[1]]);
        assert_checks(&s);
    }

    #[test]
    fn with_fewer_energy_than_future_pokemon_it_attaches_them_all() {
        let bench: [&[&str]; 2] = [&[IRON_LEAVES], &[IRON_LEAVES]];
        let (mut s, pile) = with_discard_pile(&[IRON_HANDS], &bench, &[POD], &[FIRE, WATER]);
        play(&mut s).unwrap();
        assert_eq!(asked(&s, ChoiceKind::Search), (pile.clone(), 2, 2));
        answer_only(&mut s);
        let (active, on) = (your_active(&s), benched(&s, 0));
        pick(&mut s, &[on[0]]);
        pick(&mut s, &[active]);
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(attached_to(&s, your_active(&s)), [pile[1]]);
        assert_checks(&s);
    }

    #[test]
    fn with_no_future_pokemon_or_no_basic_energy_it_cannot_be_played() {
        let (mut s, _) = with_discard_pile(&[MAKUHITA], &[], &[POD], &[FIRE]);
        assert_eq!(play(&mut s), Err(Reason::WouldHaveNoEffect));
        let (mut s, _) = with_discard_pile(&[IRON_HANDS], &[], &[POD], &[MAKUHITA]);
        assert_eq!(play(&mut s), Err(Reason::WouldHaveNoEffect));
    }
}
