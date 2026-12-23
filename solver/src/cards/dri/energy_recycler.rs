// Energy Recycler (DRI-164): "Shuffle up to 5 Basic Energy cards from your discard pile into your
// deck."
// "Up to" over the discard pile in a Trainer takes at least 1 when there is one (owner
// 2026-12-07; TPCi Rules Team 2026-02-19, https://compendium.pokegym.net/ruling/2301/).

card! {
    name: "Energy Recycler",
    print: "DRI-164",
    review: Draft,
    item: search(Discard, basic_energy(), up_to(5), Deck).then(shuffle_deck()),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{ChoiceKind, Command, Pause, Reason, Session};
    use crate::game::Id;

    const RECYCLER: &str = "DRI-164";
    const MAKUHITA: &str = "MEG-72";
    const FIRE: &str = "MEE-2";
    const PSYCHIC: &str = "MEE-5";
    const FIGHTING: &str = "MEE-14";
    const MIST_ENERGY: &str = "TEF-161"; // Special

    fn board(discarded: &[&str]) -> (Session<'static>, Vec<Id>) {
        with_discard_pile(&[MAKUHITA], &[], &[RECYCLER], discarded)
    }

    fn play(s: &mut Session) -> Result<(), Reason> {
        let card = in_hand(s, RECYCLER)[0];
        s.submit(Command::PlayCard { card })
    }

    #[test]
    fn it_shuffles_the_chosen_basic_energy_into_the_deck() {
        let (mut s, pile) = board(&[FIRE, MIST_ENERGY, PSYCHIC, MAKUHITA, FIGHTING]);
        let deck = s.state().players[0].deck.size();
        play(&mut s).unwrap();
        // Not the Special Energy or the Pokémon; at least 1.
        assert_eq!(
            asked(&s, ChoiceKind::Search),
            (vec![pile[0], pile[2], pile[4]], 1, 3)
        );
        assert_eq!(s.answer(&[]), Err(Reason::TooFew));
        pick(&mut s, &[pile[0], pile[4]]);
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(s.state().players[0].deck.size(), deck + 2);
        assert_eq!(s.state().players[0].discard[..3], [pile[1], pile[2], pile[3]]);
        assert_checks(&s);
    }

    #[test]
    fn it_takes_up_to_5() {
        let (mut s, _) = board(&[FIRE, FIRE, FIRE, PSYCHIC, PSYCHIC, FIGHTING]);
        play(&mut s).unwrap();
        let (options, min, max) = asked(&s, ChoiceKind::Search);
        assert_eq!((options.len(), min, max), (6, 1, 5));
    }

    #[test]
    fn with_no_basic_energy_in_the_discard_pile_it_cannot_be_played() {
        let (mut s, _) = board(&[MIST_ENERGY, MAKUHITA]);
        assert_eq!(play(&mut s), Err(Reason::WouldHaveNoEffect));
    }
}
