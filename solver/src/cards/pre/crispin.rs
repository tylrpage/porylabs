// Crispin (PRE-105): "Search your deck for up to 2 Basic Energy cards of different types, reveal them,
// and put 1 of them into your hand. Attach the other to 1 of your Pokémon. Then, shuffle your deck."
// "If you only get one Basic Energy card you have to put it in your hand" (TPCi Rules Team, 2024-09-12,
// https://compendium.pokegym.net/ruling/2027/).

card! {
    name: "Crispin",
    print: "PRE-105",
    review: Draft,
    supporter: attach(Deck, basic_energy(), up_to(2), all_on_1(pokemon_in_play(Yours)))
        .of_different_types()
        .first_into_your_hand(1)
        .reveal()
        .then(shuffle_deck()),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{ChoiceKind, Command, Pause, Pick, Session};
    use crate::game::action::{ChangeKind, Seen};

    const CRISPIN: &str = "PRE-105";
    const RIOLU: &str = "MEG-76";
    const MAKUHITA: &str = "MEG-72";
    const FIRE: &str = "MEE-2";
    const WATER: &str = "MEE-3";
    const ENRICHING_ENERGY: &str = "SSP-191"; // Special Energy

    /// Crispin played with Riolu Active and Makuhita on the Bench, `deck` in the deck.
    fn played(deck: &[&str]) -> Session<'static> {
        let mut s = with_in_deck(RIOLU, &[MAKUHITA], &[CRISPIN], deck);
        let card = in_hand(&s, CRISPIN)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        s
    }

    fn shuffled(s: &Session) -> bool {
        last_changes(s).contains(&ChangeKind::Shuffle { player: 0 })
    }

    #[test]
    fn of_2_found_1_goes_to_your_hand_and_the_other_onto_the_pokemon_you_choose() {
        for (kept, other) in [(FIRE, WATER), (WATER, FIRE)] {
            for onto in [0, 1] {
                let mut s = played(&[FIRE, FIRE, WATER, ENRICHING_ENERGY]);
                let basics = [FIRE, FIRE, WATER].map(String::from).to_vec();
                assert_eq!(may_find(&s), (basics, 0, 2));
                find(&mut s, &[FIRE, WATER]);
                let (found, least, most) = asked(&s, ChoiceKind::Search);
                assert_eq!((found.len(), least, most), (2, 1, 1));
                let is_kept = |&&id: &&u32| s.state().print_of(id) == Some(kept);
                let kept_card = *found.iter().find(is_kept).unwrap();
                pick(&mut s, &[kept_card]);
                let on = [your_active(&s), benched(&s, 0)[0]];
                assert_eq!(asked(&s, ChoiceKind::InPlay), (on.to_vec(), 1, 1));
                pick(&mut s, &[on[onto]]);
                assert_eq!(s.pause(), &Pause::Commands(0));
                assert_eq!((in_hand(&s, kept).len(), in_hand(&s, other).len()), (1, 0));
                assert_eq!(prints_on(&s, on[onto]), [other]);
                assert!(prints_on(&s, on[1 - onto]).is_empty());
                assert!(shuffled(&s));
                assert_checks(&s);
            }
        }
    }

    #[test]
    fn both_players_see_what_it_finds() {
        let mut s = played(&[FIRE, WATER]);
        find(&mut s, &[FIRE]);
        let revealed = |c: &ChangeKind| {
            matches!(
                c,
                ChangeKind::FromDeck {
                    seen: Some(Seen::All),
                    ..
                }
            )
        };
        assert!(last_changes(&s).iter().any(revealed));
    }

    #[test]
    fn it_never_finds_2_of_one_type() {
        let mut s = played(&[FIRE, FIRE, WATER]);
        let two = [Pick::Print(FIRE.into()), Pick::Print(FIRE.into())];
        assert!(s.answer(&two).is_err());
        // With one type in the deck, 1 is all it finds.
        let s = played(&[FIRE, FIRE]);
        assert_eq!(may_find(&s).2, 1);
    }

    /// Chosen, with two types in the deck, or all there is.
    #[test]
    fn the_only_energy_found_goes_to_your_hand() {
        for deck in [&[FIRE, WATER][..], &[FIRE]] {
            let mut s = played(deck);
            find(&mut s, &[FIRE]);
            assert_eq!(s.pause(), &Pause::Commands(0));
            assert_eq!(in_hand(&s, FIRE).len(), 1);
            assert!(prints_on(&s, your_active(&s)).is_empty());
            assert!(shuffled(&s));
            assert_checks(&s);
        }
    }

    #[test]
    fn it_may_find_nothing_and_your_deck_is_shuffled() {
        for deck in [&[FIRE, WATER][..], &[]] {
            let mut s = played(deck);
            if !deck.is_empty() {
                find(&mut s, &[]);
            }
            assert_eq!(s.pause(), &Pause::Commands(0));
            assert!(in_hand(&s, FIRE).is_empty() && in_hand(&s, WATER).is_empty());
            assert!(shuffled(&s));
            assert_checks(&s);
        }
    }

    #[test]
    fn the_energy_it_attaches_leaves_the_turns_own_attachment() {
        let mut s = played(&[FIRE, WATER]);
        find(&mut s, &[FIRE, WATER]);
        let (found, ..) = asked(&s, ChoiceKind::Search);
        pick(&mut s, &found[..1]);
        let riolu = your_active(&s);
        pick(&mut s, &[riolu]);
        let hand = [in_hand(&s, FIRE), in_hand(&s, WATER)].concat();
        s.submit(Command::AttachEnergy {
            card: hand[0],
            onto: riolu,
        })
        .unwrap();
        assert_eq!(prints_on(&s, riolu), [FIRE, WATER]);
        assert_checks(&s);
    }
}
