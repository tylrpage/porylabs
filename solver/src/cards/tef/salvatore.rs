// Salvatore (TEF-160): "Search your deck for a card that has no Abilities and evolves from 1 of
// your Pokémon, and put it onto that Pokémon to evolve it. Then, shuffle your deck. You can use this
// card on a Pokémon you put down when you were setting up to play or on a Pokémon that was put into
// play this turn."
// As Wally, whose text is alike: not with no card there is that evolves from one of your Pokémon
// (TPCi Rules Team, 2018-07-26), and on a Pokémon that evolved this turn (2017-03-16). The card isn't
// played from the hand (TPCi Rules Team, 2024-09-26, of Grand Tree).

card! {
    name: "Salvatore",
    print: "TEF-160",
    review: Draft,
    supporter: evolve_from_deck(pokemon().without_abilities()).then(shuffle_deck()),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{ChoiceKind, Command, Pause, Reason, Session};
    use crate::game::action::{ChangeKind, Loc, Zone};
    use crate::game::queries::{devolved_this_turn, last_evolved_turn};

    const SALVATORE: &str = "TEF-160";
    const RIOLU: &str = "MEG-76";
    const MEGA_LUCARIO_EX: &str = "ASC-113"; // from Riolu, no Ability
    const LUCARIO: &str = "30C-83"; // from Riolu, no Ability
    const MAKUHITA: &str = "MEG-72";
    const HARIYAMA: &str = "MEG-73"; // from Makuhita, with an Ability
    const EVOLVE_DRAW: &str = EVOLVE_DRAW_POKEMON; // from Makuhita, with an Ability
    const BULBASAUR: &str = "MEG-1";
    const IVYSAUR: &str = "MEG-2"; // from Bulbasaur, no Ability
    const MEGA_VENUSAUR_EX: &str = "MEG-3"; // from Ivysaur, with an Ability
    const PIKACHU_EX: &str = "PRE-28"; // nothing evolves from it

    fn play(s: &mut Session) -> Result<(), Reason> {
        let card = in_hand(s, SALVATORE)[0];
        s.submit(Command::PlayCard { card })
    }

    #[test]
    fn on_your_first_turn_it_evolves_a_pokemon_from_setting_up_and_shuffles() {
        let mut s = with_in_deck(
            RIOLU,
            &[],
            &[SALVATORE],
            &[MEGA_LUCARIO_EX, LUCARIO, IVYSAUR, HARIYAMA],
        );
        play(&mut s).unwrap();
        // Not Ivysaur, with no Bulbasaur; not Hariyama, with an Ability.
        let found = [LUCARIO, MEGA_LUCARIO_EX].map(String::from).to_vec();
        assert_eq!(may_find(&s), (found, 0, 1));
        find(&mut s, &[LUCARIO]);
        let riolu = your_active(&s);
        assert_eq!(asked(&s, ChoiceKind::InPlay), (vec![riolu], 1, 1));
        answer_only_choices(&mut s);
        assert_eq!(s.pause(), &Pause::Commands(0));
        let active = s.state().players[0].active.clone().unwrap();
        assert_eq!(active.stack.len(), 2);
        assert_eq!(s.state().print_of(active.stack[1]), Some(LUCARIO));
        assert_eq!(last_evolved_turn(s.state(), riolu), Some(s.state().turn));
        assert!(last_changes(&s).contains(&ChangeKind::Shuffle { player: 0 }));
        assert_checks(&s);
    }

    #[test]
    fn it_evolves_a_pokemon_played_this_turn_and_you_choose_which() {
        let mut s = with_in_deck(RIOLU, &[], &[SALVATORE, RIOLU], &[LUCARIO]);
        next_turn(&mut s, MAKUHITA);
        let card = in_hand(&s, RIOLU)[0];
        s.submit(Command::PlayBasic { card }).unwrap();
        play(&mut s).unwrap();
        find(&mut s, &[LUCARIO]);
        assert_eq!(asked(&s, ChoiceKind::InPlay), (vec![your_active(&s), card], 1, 1));
        pick(&mut s, &[card]);
        assert_eq!(s.state().players[0].bench[0].stack.len(), 2);
        assert_checks(&s);
    }

    #[test]
    fn it_evolves_a_pokemon_that_evolved_this_turn() {
        // The test-only Stage 2 with no Ability evolves from Kadabra.
        const ABRA: &str = "MEG-54";
        const KADABRA: &str = "MEG-55";
        let mut s = with_in_deck(ABRA, &[], &[SALVATORE, KADABRA], &[BLANK_STAGE_2]);
        next_turn(&mut s, MAKUHITA);
        let card = in_hand(&s, KADABRA)[0];
        let abra = your_active(&s);
        s.submit(Command::Evolve { card, onto: abra }).unwrap();
        if matches!(s.pause(), Pause::Choice(_)) {
            s.answer(&[]).unwrap();
        }
        play(&mut s).unwrap();
        find(&mut s, &[BLANK_STAGE_2]);
        answer_only_choices(&mut s);
        assert_eq!(s.state().players[0].active.as_ref().unwrap().stack.len(), 3);
        assert_checks(&s);
    }

    #[test]
    fn the_evolved_pokemon_waits_to_evolve_again() {
        let mut s = with_in_deck(BULBASAUR, &[], &[SALVATORE, MEGA_VENUSAUR_EX], &[IVYSAUR]);
        next_turn(&mut s, MAKUHITA);
        play(&mut s).unwrap();
        find(&mut s, &[IVYSAUR]);
        answer_only_choices(&mut s);
        let card = in_hand(&s, MEGA_VENUSAUR_EX)[0];
        let onto = your_active(&s);
        assert_eq!(
            s.submit(Command::Evolve { card, onto }),
            Err(Reason::EvolvedThisTurn)
        );
    }

    #[test]
    fn it_may_find_nothing_and_your_deck_is_shuffled() {
        for deck in [&[LUCARIO][..], &[]] {
            let mut s = with_in_deck(RIOLU, &[], &[SALVATORE], deck);
            play(&mut s).unwrap();
            if !deck.is_empty() {
                find(&mut s, &[]);
            }
            assert_eq!(s.pause(), &Pause::Commands(0));
            assert_eq!(s.state().players[0].active.as_ref().unwrap().stack.len(), 1);
            assert!(last_changes(&s).contains(&ChangeKind::Shuffle { player: 0 }));
            assert_checks(&s);
        }
    }

    #[test]
    fn with_no_card_there_is_for_your_pokemon_it_cannot_be_played() {
        // The deck and hand are Makuhita, whose evolutions have an Ability; none are in play.
        let mut s = with_in_deck(PIKACHU_EX, &[], &[SALVATORE], &[LUCARIO]);
        assert_eq!(play(&mut s), Err(Reason::WouldHaveNoEffect));
    }

    /// An Ability that needs the Pokémon played from the hand doesn't trigger: here an evolution put
    /// on from the deck by hand, since Salvatore finds none with an Ability.
    #[test]
    fn a_pokemon_evolved_from_the_deck_was_not_played_from_the_hand() {
        let s = with_in_deck(MAKUHITA, &[], &[SALVATORE], &[EVOLVE_DRAW]);
        assert!(!cards().of_print(EVOLVE_DRAW).unwrap().abilities.is_empty());
        let hand = s.state().players[0].hand.len();
        let on = your_active(&s);
        let put = ChangeKind::FromDeck {
            player: 0,
            cards: vec![crate::game::action::NewCard {
                id: 900,
                card: Some(EVOLVE_DRAW.into()),
            }],
            to: Loc {
                zone: Zone::Stack { on },
                player: None,
            },
            seen: None,
        };
        let s = with_changes(&s, vec![put]);
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(s.state().players[0].hand.len(), hand);
    }

    #[test]
    fn evolved_from_the_deck_then_devolved_it_counts_as_devolved_this_turn() {
        let mut s = with_in_deck(RIOLU, &[], &[SALVATORE], &[LUCARIO]);
        play(&mut s).unwrap();
        find(&mut s, &[LUCARIO]);
        answer_only_choices(&mut s);
        let active = s.state().players[0].active.clone().unwrap();
        let back = ChangeKind::Move {
            cards: vec![active.stack[1]],
            to: Loc {
                zone: Zone::Hand,
                player: None,
            },
        };
        let s = with_changes(&s, vec![back]);
        assert!(devolved_this_turn(s.state(), active.stack[0]));
    }
}
