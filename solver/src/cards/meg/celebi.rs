// Celebi (MEG-12), Traverse Time {G}: "Search your deck for up to 3 in any combination of
// Grass Pokémon and Stadium cards, reveal them, and put them into your hand. Then, shuffle your
// deck."

card! {
    name: "Celebi",
    print: "MEG-12",
    review: Draft,
    attack "Traverse Time": search(
        Deck,
        pokemon().of_type(Grass).or(stadium_card()),
        up_to(3),
        Hand,
    )
    .reveal()
    .then(shuffle_deck()),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Session};
    use crate::game::action::{ChangeKind, Seen};

    const CELEBI: &str = "MEG-12";
    const APPLIN: &str = "TWM-17"; // a Grass Pokémon
    const DREEPY: &str = "TWM-128"; // not a Grass Pokémon
    const FESTIVAL_GROUNDS: &str = "PRE-108"; // a Stadium
    const GRASS: &str = "MEE-1";

    /// Traverse Time on your first turn going second, at its search.
    fn searching() -> Session<'static> {
        let deck = [APPLIN, APPLIN, FESTIVAL_GROUNDS, DREEPY, BLANK_ITEM, GRASS];
        let mut s = with_in_deck(CELEBI, &[], &[GRASS], &deck);
        let card = in_hand(&s, GRASS)[0];
        let onto = your_active(&s);
        s.submit(Command::AttachEnergy { card, onto }).unwrap();
        s.submit(Command::Attack { attack: 0 }).unwrap();
        s
    }

    #[test]
    fn traverse_time_finds_up_to_3_grass_pokemon_and_stadiums() {
        // Not Dreepy, the Item, the Energy, or the Makuhita (Fighting) filling the deck.
        let s = searching();
        let expected = [FESTIVAL_GROUNDS, APPLIN, APPLIN].map(String::from).to_vec();
        let mut expected = expected;
        expected.sort();
        assert_eq!(may_find(&s), (expected, 0, 3));
    }

    #[test]
    fn it_reveals_them_puts_them_into_your_hand_and_shuffles() {
        let mut s = searching();
        let at = s.record().nodes.len() - 1;
        find(&mut s, &[APPLIN, FESTIVAL_GROUNDS]);
        assert_eq!(in_hand(&s, APPLIN).len(), 1);
        assert_eq!(in_hand(&s, FESTIVAL_GROUNDS).len(), 1);
        let changes: Vec<&ChangeKind> = s.record().nodes[at..]
            .iter()
            .flat_map(|n| n.action.changes.iter().map(|c| &c.kind))
            .collect();
        assert!(changes.iter().any(|c| matches!(
            c,
            ChangeKind::FromDeck {
                seen: Some(Seen::All),
                ..
            }
        )));
        assert!(changes.contains(&&ChangeKind::Shuffle { player: 0 }));
        assert_checks(&s);
    }
}
