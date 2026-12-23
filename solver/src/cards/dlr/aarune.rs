// Aarune (DLR-89): "Search your deck for up to 3 in any combination of Supporter and Stadium cards,
// reveal them, and put them into your hand. Then, shuffle your deck."

card! {
    name: "Aarune",
    print: "DLR-89",
    review: Draft,
    supporter: search(Deck, supporter().or(stadium_card()), up_to(3), Hand)
        .reveal()
        .then(shuffle_deck()),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Pause, Session};

    const AARUNE: &str = "DLR-89";
    const MAKUHITA: &str = "MEG-72";
    const HILDA: &str = "WHT-84"; // Supporter
    const PETREL: &str = "ASC-207"; // Supporter
    const NIGHTTIME_MINE: &str = "ASC-197"; // Stadium
    const RARE_CANDY: &str = "MEG-125"; // Item
    const AIR_BALLOON: &str = "ASC-181"; // Pokémon Tool
    const FIGHTING: &str = "MEE-14";

    fn played() -> Session<'static> {
        let deck = [
            PETREL,
            NIGHTTIME_MINE,
            NIGHTTIME_MINE,
            HILDA,
            RARE_CANDY,
            AIR_BALLOON,
            FIGHTING,
        ];
        let mut s = with_in_deck(MAKUHITA, &[], &[AARUNE], &deck);
        let card = in_hand(&s, AARUNE)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        s
    }

    #[test]
    fn it_finds_supporters_and_stadiums_in_any_combination() {
        let finds = [NIGHTTIME_MINE, NIGHTTIME_MINE, PETREL, HILDA].map(String::from);
        for found in [
            [PETREL, HILDA, NIGHTTIME_MINE],
            [HILDA, NIGHTTIME_MINE, NIGHTTIME_MINE],
        ] {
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
