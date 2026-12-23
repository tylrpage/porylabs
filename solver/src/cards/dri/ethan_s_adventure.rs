// Ethan's Adventure (DRI-165): "Search your deck for up to 3 in any combination of Ethan's Pokémon
// and Basic Fire Energy cards, reveal them, and put them into your hand. Then, shuffle your deck."

card! {
    name: "Ethan's Adventure",
    print: "DRI-165",
    review: Draft,
    supporter: search(
        Deck,
        pokemon().of_trainer("Ethan's").or(basic_energy().of_type(Fire)),
        up_to(3),
        Hand,
    )
    .reveal()
    .then(shuffle_deck()),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Pause, Session};

    const ADVENTURE: &str = "DRI-165";
    const MAKUHITA: &str = "MEG-72";
    const CYNDAQUIL: &str = "DRI-32"; // Ethan's, Basic
    const TYPHLOSION: &str = "DRI-34"; // Ethan's, Stage 2
    const FIRE: &str = "MEE-2";
    const FIGHTING: &str = "MEE-14";

    fn played() -> Session<'static> {
        // The second Ethan's Adventure has "Ethan's" in its name and isn't a Pokémon.
        let deck = [CYNDAQUIL, TYPHLOSION, FIRE, FIRE, FIGHTING, ADVENTURE];
        let mut s = with_in_deck(MAKUHITA, &[], &[ADVENTURE], &deck);
        let card = in_hand(&s, ADVENTURE)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        s
    }

    #[test]
    fn it_finds_ethans_pokemon_and_basic_fire_energy_in_any_combination() {
        let finds = [CYNDAQUIL, TYPHLOSION, FIRE, FIRE].map(String::from);
        for found in [[CYNDAQUIL, TYPHLOSION, FIRE], [CYNDAQUIL, FIRE, FIRE]] {
            let mut s = played();
            assert_eq!(may_find(&s), (finds.to_vec(), 0, 3));
            find(&mut s, &found);
            assert_eq!(s.pause(), &Pause::Commands(0));
            for print in found {
                let copies = found.iter().filter(|&&p| p == print).count();
                assert_eq!(in_hand(&s, print).len(), copies, "{print}");
            }
            assert_checks(&s);
        }
    }

    #[test]
    fn it_may_find_nothing() {
        let mut s = played();
        let hand = s.state().players[0].hand.len();
        find(&mut s, &[]);
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(s.state().players[0].hand.len(), hand);
        assert_checks(&s);
    }
}
