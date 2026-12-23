// Applin (TWM-126), Find a Friend {C}: "Search your deck for a Pokémon, reveal it, and put it
// into your hand. Then, shuffle your deck."
// The other Applin in this set is `applin.rs` (TWM-17).

card! {
    name: "Applin",
    print: "TWM-126",
    review: Draft,
    attack "Find a Friend": search(Deck, pokemon(), up_to(1), Hand)
        .reveal()
        .then(shuffle_deck()),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Session};
    use crate::game::action::{ChangeKind, Seen};

    const APPLIN: &str = "TWM-126";
    const DREEPY: &str = "TWM-128"; // Basic
    const FLOETTE: &str = "TWM-87"; // Stage 1
    const MAKUHITA: &str = "MEG-72"; // the rest of the deck
    const FIGHTING: &str = "MEE-14";

    /// Find a Friend on your first turn going second, at its search.
    fn searching() -> Session<'static> {
        let deck = [DREEPY, FLOETTE, BLANK_ITEM, FIGHTING];
        let mut s = with_in_deck(APPLIN, &[], &[FIGHTING], &deck);
        let card = in_hand(&s, FIGHTING)[0];
        let onto = your_active(&s);
        s.submit(Command::AttachEnergy { card, onto }).unwrap();
        s.submit(Command::Attack { attack: 0 }).unwrap();
        s
    }

    #[test]
    fn find_a_friend_finds_any_pokemon_1_at_most() {
        let (mut found, min, max) = may_find(&searching());
        found.dedup();
        let mut expected = [MAKUHITA, FLOETTE, DREEPY].map(String::from).to_vec();
        expected.sort();
        assert_eq!(found, expected);
        assert_eq!((min, max), (0, 1));
    }

    #[test]
    fn it_reveals_it_puts_it_into_your_hand_and_shuffles() {
        let mut s = searching();
        let at = s.record().nodes.len() - 1;
        find(&mut s, &[FLOETTE]);
        assert_eq!(in_hand(&s, FLOETTE).len(), 1);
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
