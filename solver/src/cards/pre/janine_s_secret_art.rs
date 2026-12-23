// Janine's Secret Art (PRE-112): "Choose up to 2 of your Darkness Pokémon. For each of those Pokémon,
// search your deck for a Basic Darkness Energy card and attach it to that Pokémon. Then, shuffle your
// deck. If you attached Energy to your Active Pokémon in this way, it is now Poisoned."
// The Pokémon are chosen before the search. "Up to 2" is at least 1 (TPCi Rules Team, 2026-02-19,
// https://compendium.pokegym.net/ruling/2301/).

card! {
    name: "Janine's Secret Art",
    print: "PRE-112",
    review: Draft,
    supporter: attach(
        Deck,
        basic_energy().of_type(Darkness),
        up_to(2),
        one_on_each(pokemon_in_play(Yours)).that(pokemon().of_type(Darkness)),
    )
    .then(shuffle_deck())
    .then(when(attached_to_your_active(), your_active_is_now(Poisoned))),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{ChoiceKind, Command, Pause, Session};
    use crate::game::Id;
    use crate::game::action::ChangeKind;

    const JANINE: &str = "PRE-112";
    const SABLEYE: &str = "TEF-107"; // Darkness
    const CHIEN_PAO: &str = "POR-54"; // Darkness
    const MAKUHITA: &str = "MEG-72"; // Fighting
    const DARKNESS: &str = "MEE-7";
    const FIRE: &str = "MEE-2";

    /// Janine's Secret Art played with `active` Active, Chien-Pao and Makuhita on the Bench.
    fn played(active: &str, deck: &[&str]) -> Session<'static> {
        let mut s = with_in_deck(active, &[CHIEN_PAO, MAKUHITA], &[JANINE], deck);
        let card = in_hand(&s, JANINE)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        s
    }

    fn poisoned(s: &Session) -> bool {
        s.state().players[0].active.as_ref().unwrap().conditions.poisoned
    }

    fn dark(s: &Session) -> [Id; 2] {
        [your_active(s), benched(s, 0)[0]]
    }

    fn done(s: &Session, on_active: usize, on_benched: usize) {
        assert_eq!(s.pause(), &Pause::Commands(0));
        let on = dark(s).map(|id| attached_to(s, id).len());
        assert_eq!(on, [on_active, on_benched]);
        assert!(prints_on(s, benched(s, 0)[1]).is_empty());
        assert_eq!(poisoned(s), on_active > 0);
        assert!(last_changes(s).contains(&ChangeKind::Shuffle { player: 0 }));
        assert_checks(s);
    }

    #[test]
    fn each_of_2_darkness_pokemon_gets_1_and_the_active_is_poisoned() {
        let mut s = played(SABLEYE, &[DARKNESS, DARKNESS, DARKNESS, FIRE]);
        // The Pokémon first, before the deck is seen.
        let on = dark(&s);
        assert_eq!(asked(&s, ChoiceKind::InPlay), (on.to_vec(), 1, 2));
        pick(&mut s, &on);
        assert_eq!(may_find(&s), (vec![DARKNESS.to_string(); 3], 0, 2));
        find(&mut s, &[DARKNESS, DARKNESS]);
        // The first card's Pokémon, then the other gets the other.
        pick(&mut s, &on[..1]);
        answer_only_choices(&mut s);
        done(&s, 1, 1);
    }

    #[test]
    fn the_active_is_poisoned_only_when_it_got_energy() {
        for (chosen, on) in [(0, [1, 0]), (1, [0, 1])] {
            let mut s = played(SABLEYE, &[DARKNESS, DARKNESS]);
            let pokemon = dark(&s)[chosen];
            pick(&mut s, &[pokemon]);
            assert_eq!(may_find(&s).2, 1);
            find(&mut s, &[DARKNESS]);
            answer_only_choices(&mut s);
            done(&s, on[0], on[1]);
        }
    }

    #[test]
    fn with_1_found_for_2_chosen_you_say_which_gets_it() {
        for (gets, on) in [(0, [1, 0]), (1, [0, 1])] {
            let mut s = played(SABLEYE, &[DARKNESS, DARKNESS]);
            let both = dark(&s);
            pick(&mut s, &both);
            find(&mut s, &[DARKNESS]);
            assert_eq!(asked(&s, ChoiceKind::InPlay), (both.to_vec(), 1, 1));
            pick(&mut s, &[both[gets]]);
            done(&s, on[0], on[1]);
        }
    }

    #[test]
    fn it_may_find_nothing() {
        for deck in [&[DARKNESS][..], &[]] {
            let mut s = played(SABLEYE, deck);
            let both = dark(&s);
            pick(&mut s, &both);
            if !deck.is_empty() {
                find(&mut s, &[]);
            }
            done(&s, 0, 0);
        }
    }

    #[test]
    fn it_cant_be_played_with_no_darkness_pokemon() {
        let mut s = with_in_deck(MAKUHITA, &[MAKUHITA], &[JANINE], &[DARKNESS]);
        let card = in_hand(&s, JANINE)[0];
        assert!(s.submit(Command::PlayCard { card }).is_err());
    }

    #[test]
    fn an_active_of_another_type_isnt_chosen_or_poisoned() {
        let mut s = played(MAKUHITA, &[DARKNESS]);
        let chien_pao = benched(&s, 0)[0];
        assert_eq!(asked(&s, ChoiceKind::InPlay), (vec![chien_pao], 1, 1));
        pick(&mut s, &[chien_pao]);
        find(&mut s, &[DARKNESS]);
        answer_only_choices(&mut s);
        done(&s, 0, 1);
    }
}
