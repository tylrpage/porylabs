// Glass Trumpet (ASC-189): "You can use this card only if you have any Tera Pokémon in play. Choose up
// to 2 of your Benched Colorless Pokémon and attach a Basic Energy card from your discard pile to each
// of them."
// With one Energy card or one such Pokémon it does as much as it can: no ruling on the card (the
// compendium was searched for it on 2026-12-23); the rule is the general one in `docs/rulings.md`,
// "Playing a card".

card! {
    name: "Glass Trumpet",
    print: "ASC-189",
    review: Draft,
    item: provided(in_play(pokemon().tera())).then(attach(
        Discard,
        basic_energy(),
        up_to(2),
        one_on_each(benched_pokemon(Yours)).that(pokemon().of_type(Colorless)),
    )),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{ChoiceKind, Command, Pause, Reason, Session};

    const TRUMPET: &str = "ASC-189";
    const TERAPAGOS_EX: &str = "ASC-179"; // Tera, Colorless
    const DUNSPARCE: &str = "JTG-120"; // Colorless
    const HOOTHOOT: &str = "SCR-114"; // Colorless
    const MAKUHITA: &str = "MEG-72"; // Fighting
    const FIRE: &str = "MEE-2";
    const WATER: &str = "MEE-3";
    const PSYCHIC: &str = "MEE-5";

    fn play(s: &mut Session) -> Result<(), Reason> {
        let card = in_hand(s, TRUMPET)[0];
        s.submit(Command::PlayCard { card }).map(|_| ())
    }

    #[test]
    fn attaches_a_basic_energy_to_each_of_2_benched_colorless_pokemon() {
        let bench: [&[&str]; 4] = [&[DUNSPARCE], &[MAKUHITA], &[HOOTHOOT], &[TERAPAGOS_EX]];
        let (mut s, pile) = with_discard_pile(&[TERAPAGOS_EX], &bench, &[TRUMPET], &[FIRE, WATER, PSYCHIC]);
        let on = benched(&s, 0);
        play(&mut s).unwrap();
        assert_eq!(asked(&s, ChoiceKind::Search), (pile.clone(), 1, 2));
        pick(&mut s, &[pile[0], pile[2]]);
        // Not Makuhita, nor the Active: one Pokémon for each card, never the same one.
        assert_eq!(asked(&s, ChoiceKind::Benched), (vec![on[0], on[2], on[3]], 1, 1));
        pick(&mut s, &[on[2]]);
        assert_eq!(asked(&s, ChoiceKind::Benched), (vec![on[0], on[3]], 1, 1));
        pick(&mut s, &[on[0]]);
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(attached_to(&s, on[2]), [pile[0]]);
        assert_eq!(attached_to(&s, on[0]), [pile[2]]);
        assert_checks(&s);
    }

    #[test]
    fn with_one_benched_colorless_pokemon_it_attaches_one() {
        let (mut s, pile) = with_discard_pile(&[TERAPAGOS_EX], &[&[DUNSPARCE]], &[TRUMPET], &[FIRE, WATER]);
        play(&mut s).unwrap();
        assert_eq!(asked(&s, ChoiceKind::Search), (pile.clone(), 1, 1));
        pick(&mut s, &[pile[1]]);
        answer_only_choices(&mut s);
        assert_eq!(attached_to(&s, benched(&s, 0)[0]), [pile[1]]);
        assert_checks(&s);
    }

    #[test]
    fn with_one_energy_in_the_discard_pile_one_pokemon_of_the_players_choice_gets_it() {
        let bench: [&[&str]; 2] = [&[DUNSPARCE], &[HOOTHOOT]];
        let (mut s, pile) = with_discard_pile(&[TERAPAGOS_EX], &bench, &[TRUMPET], &[FIRE]);
        play(&mut s).unwrap();
        answer_only(&mut s);
        let on = benched(&s, 0);
        assert_eq!(asked(&s, ChoiceKind::Benched), (on.clone(), 1, 1));
        pick(&mut s, &[on[1]]);
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(attached_to(&s, on[1]), pile);
        assert_checks(&s);
    }

    #[test]
    fn with_no_tera_pokemon_in_play_it_cannot_be_played() {
        let (mut s, _) = with_discard_pile(&[MAKUHITA], &[&[DUNSPARCE]], &[TRUMPET], &[FIRE]);
        assert_eq!(play(&mut s), Err(Reason::ConditionNotMet));
        // One on the Bench is in play.
        let (mut s, _) = with_discard_pile(&[MAKUHITA], &[&[TERAPAGOS_EX]], &[TRUMPET], &[FIRE]);
        assert_eq!(play(&mut s), Ok(()));
    }

    #[test]
    fn with_no_benched_colorless_pokemon_or_no_basic_energy_it_cannot_be_played() {
        let (mut s, _) = with_discard_pile(&[TERAPAGOS_EX], &[&[MAKUHITA]], &[TRUMPET], &[FIRE]);
        assert_eq!(play(&mut s), Err(Reason::WouldHaveNoEffect));
        let (mut s, _) = with_discard_pile(&[TERAPAGOS_EX], &[&[DUNSPARCE]], &[TRUMPET], &[MAKUHITA]);
        assert_eq!(play(&mut s), Err(Reason::WouldHaveNoEffect));
    }
}
