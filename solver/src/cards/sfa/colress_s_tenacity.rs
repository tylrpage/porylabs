// Colress's Tenacity (SFA-57): "Search your deck for a Stadium card and an Energy card, reveal
// them, and put them into your hand. Then, shuffle your deck."

card! {
    name: "Colress's Tenacity",
    print: "SFA-57",
    review: Draft,
    supporter: search(Deck, stadium_card(), up_to(1), Hand)
        .reveal()
        .then(search(Deck, energy(), up_to(1), Hand).reveal())
        .then(shuffle_deck()),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Pause, Session};

    const TENACITY: &str = "SFA-57";
    const MAKUHITA: &str = "MEG-72";
    const NIGHTTIME_MINE: &str = "ASC-197"; // Stadium
    const HILDA: &str = "WHT-84"; // Supporter
    const FIGHTING: &str = "MEE-14";
    const MIST_ENERGY: &str = "TEF-161"; // Special

    fn played() -> Session<'static> {
        let deck = [NIGHTTIME_MINE, HILDA, FIGHTING, MIST_ENERGY];
        let mut s = with_in_deck(MAKUHITA, &[], &[TENACITY], &deck);
        let card = in_hand(&s, TENACITY)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        s
    }

    #[test]
    fn it_finds_a_stadium_then_an_energy_basic_or_special() {
        for energy in [FIGHTING, MIST_ENERGY] {
            let mut s = played();
            assert_eq!(may_find(&s), (vec![NIGHTTIME_MINE.into()], 0, 1));
            find(&mut s, &[NIGHTTIME_MINE]);
            let energies = vec![FIGHTING.into(), MIST_ENERGY.into()];
            assert_eq!(may_find(&s), (energies, 0, 1));
            find(&mut s, &[energy]);
            assert_eq!(s.pause(), &Pause::Commands(0));
            for print in [NIGHTTIME_MINE, energy] {
                assert_eq!(in_hand(&s, print).len(), 1, "{print}");
            }
            assert_checks(&s);
        }
    }

    #[test]
    fn it_may_find_only_one_of_them() {
        let mut s = played();
        find(&mut s, &[]);
        find(&mut s, &[FIGHTING]);
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert!(in_hand(&s, NIGHTTIME_MINE).is_empty());
        assert_eq!(in_hand(&s, FIGHTING).len(), 1);
        assert_checks(&s);

        let mut s = played();
        find(&mut s, &[NIGHTTIME_MINE]);
        find(&mut s, &[]);
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(in_hand(&s, NIGHTTIME_MINE).len(), 1);
        assert!(in_hand(&s, FIGHTING).is_empty());
        assert_checks(&s);
    }
}
