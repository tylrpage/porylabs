// Waitress (ASC-215): "Look at the top 6 cards of your deck and attach a Basic Energy card you find there
// to 1 of your Pokémon. Shuffle the other cards back into your deck."
// It may attach none, though it sees one: only its player sees the cards, as in a search for a card of a
// kind (2008-05-08, https://compendium.pokegym.net/ruling/903/). The compendium has nothing on the card
// (searched 2026-12-23).

card! {
    name: "Waitress",
    print: "ASC-215",
    review: Draft,
    supporter: look_at_top(6, basic_energy(), up_to(1), all_on_1(pokemon_in_play(Yours)), ShuffledIn),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{ChoiceKind, Command, Outcome, Pause, Reason, Session};
    use crate::game::action::ChangeKind;
    use crate::game::record::Contents;

    const WAITRESS: &str = "ASC-215";
    const MAKUHITA: &str = "MEG-72";
    const FIRE: &str = "MEE-2";
    const WATER: &str = "MEE-3";

    fn play(s: &mut Session) {
        let card = in_hand(s, WAITRESS)[0];
        s.submit(Command::PlayCard { card }).unwrap();
    }

    #[test]
    fn it_attaches_one_basic_energy_among_the_top_6_to_1_of_your_pokemon() {
        let mut s = with_in_deck(MAKUHITA, &[MAKUHITA], &[WAITRESS], &[FIRE, WATER]);
        play(&mut s);
        let seen = [FIRE, MAKUHITA, MAKUHITA, WATER, MAKUHITA, MAKUHITA];
        s.call(Outcome::Cards(prints(&seen))).unwrap();
        let (found, min, max) = asked(&s, ChoiceKind::Search);
        assert_eq!((found.len(), min, max), (2, 0, 1));
        pick(&mut s, &found[1..]);
        let on = [your_active(&s), benched(&s, 0)[0]];
        assert_eq!(asked(&s, ChoiceKind::InPlay), (on.to_vec(), 1, 1));
        pick(&mut s, &on[1..]);
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(prints_on(&s, on[1]), [WATER]);
        assert_eq!(s.state().players[0].deck.size(), 45);
        assert!(last_changes(&s).contains(&ChangeKind::Shuffle { player: 0 }));
        assert_checks(&s);
    }

    #[test]
    fn with_no_basic_energy_among_them_they_are_shuffled_in() {
        let mut s = with_in_deck(MAKUHITA, &[], &[WAITRESS], &[FIRE]);
        play(&mut s);
        s.call(Outcome::Cards(prints(&[MAKUHITA; 6]))).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(s.state().players[0].deck.size(), 46);
        assert!(last_changes(&s).contains(&ChangeKind::Shuffle { player: 0 }));
        assert_checks(&s);
    }

    #[test]
    fn with_an_empty_deck_it_would_do_nothing() {
        let deck: Contents = vec![(WAITRESS.into(), 1), (MAKUHITA.into(), 13)];
        let mut hand = [MAKUHITA; 7];
        hand[1] = WAITRESS;
        let s = your_turn_1_going_second(deck, &hand, 0, &[MAKUHITA; 6], MAKUHITA);
        let card = in_hand(&s, WAITRESS)[0];
        let verdict = (Command::PlayCard { card }, Err(Reason::WouldHaveNoEffect));
        assert!(s.legal_commands().contains(&verdict));
    }
}
