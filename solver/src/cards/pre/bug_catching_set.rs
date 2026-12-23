// Bug Catching Set (PRE-102): "Look at the top 7 cards of your deck. You may reveal up to 2 in any
// combination of Grass Pokémon and Basic Grass Energy cards you find there and put them into your
// hand. Shuffle the other cards back into your deck."

card! {
    name: "Bug Catching Set",
    print: "PRE-102",
    review: Draft,
    item: look_at_top(
        7,
        pokemon().of_type(Grass).or(basic_energy().of_type(Grass)),
        up_to(2),
        Hand,
        ShuffledIn,
    )
    .reveal(),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Outcome, Pause, Pick, Session};

    const SET: &str = "PRE-102";
    const MAKUHITA: &str = "MEG-72";
    const BUDEW: &str = "PRE-4"; // Grass
    const GRASS: &str = "MEE-1";
    const FIGHTING: &str = "MEE-14";

    fn played(seen: &[&str]) -> Session<'static> {
        let deck = vec![
            (MAKUHITA.into(), 10),
            (SET.into(), 1),
            (BUDEW.into(), 3),
            (GRASS.into(), 3),
            (FIGHTING.into(), 43),
        ];
        let hand = [MAKUHITA, SET, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING];
        let mut s = your_turn_1(deck, &hand, 0, &[FIGHTING; 6], FIGHTING);
        let card = in_hand(&s, SET)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        s.call(Outcome::Cards(prints(seen))).unwrap();
        s
    }

    fn printed(s: &Session, pick: &Pick) -> String {
        match pick {
            Pick::Card(id) => s.state().print_of(*id).unwrap().to_string(),
            pick => panic!("{pick:?}"),
        }
    }

    #[test]
    fn up_to_2_grass_pokemon_and_basic_grass_energy_in_any_combination() {
        let mut s = played(&[BUDEW, GRASS, BUDEW, MAKUHITA, FIGHTING, FIGHTING, FIGHTING]);
        let Pause::Choice(choice) = s.pause().clone() else {
            panic!("{:?}", s.pause())
        };
        assert_eq!((choice.min, choice.max), (0, 2));
        let options: Vec<String> = choice.options.iter().map(|p| printed(&s, p)).collect();
        assert!(options.iter().all(|p| p == BUDEW || p == GRASS), "{options:?}");
        let one = |print: &str| {
            let mut of = choice.options.iter();
            of.find(|p| printed(&s, p) == print).unwrap().clone()
        };
        let picks = [one(BUDEW), one(GRASS)];
        s.answer(&picks).unwrap();
        assert_eq!((in_hand(&s, BUDEW).len(), in_hand(&s, GRASS).len()), (1, 1));
        assert_eq!(s.state().players[0].deck.size(), 44);
        assert_checks(&s);
    }

    #[test]
    fn with_neither_among_them_nothing_is_taken() {
        let s = played(&[
            MAKUHITA, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING,
        ]);
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(s.state().players[0].deck.size(), 46);
        assert_checks(&s);
    }
}
