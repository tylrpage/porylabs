// Slowpoke (SCR-57), Dangle Tail {C}: "Put a Pokémon from your discard pile into your hand."

card! {
    name: "Slowpoke",
    print: "SCR-57",
    review: Draft,
    attack "Dangle Tail": search(Discard, pokemon(), exactly(1), Hand),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{ChoiceKind, Command, Pause, Session};
    use crate::game::Id;
    use crate::game::action::{ChangeKind, Loc, Zone};

    const SLOWPOKE: &str = "SCR-57";
    const RIOLU: &str = "MEG-76";
    const DREEPY: &str = "TWM-128";
    const FIGHTING: &str = "MEE-14";

    /// Going second, Slowpoke Active with an Energy attached and `discarded` in your discard
    /// pile.
    fn ready(discarded: &[&str]) -> (Session<'static>, Vec<Id>) {
        let (mut s, pile) = with_discard_pile(&[SLOWPOKE], &[], &[FIGHTING], discarded);
        let card = in_hand(&s, FIGHTING)[0];
        let onto = your_active(&s);
        s.submit(Command::AttachEnergy { card, onto }).unwrap();
        (s, pile)
    }

    fn into_hand(card: Id) -> ChangeKind {
        ChangeKind::Move {
            cards: vec![card],
            to: Loc {
                zone: Zone::Hand,
                player: None,
            },
        }
    }

    /// Dangle Tail, answered with `card`: the attack's changes.
    fn dangle_tail(s: &mut Session, card: Id) -> Vec<ChangeKind> {
        let at = s.record().nodes.len();
        s.submit(Command::Attack { attack: 0 }).unwrap();
        pick(s, &[card]);
        let node = &s.record().nodes[at];
        node.action.changes.iter().map(|c| c.kind.clone()).collect()
    }

    #[test]
    fn dangle_tail_puts_1_pokemon_from_your_discard_pile_into_your_hand() {
        let (mut s, pile) = ready(&[RIOLU, FIGHTING, DREEPY]);
        s.submit(Command::Attack { attack: 0 }).unwrap();
        assert_eq!(asked(&s, ChoiceKind::Search), (vec![pile[0], pile[2]], 1, 1));
        let (mut s, pile) = ready(&[RIOLU, FIGHTING, DREEPY]);
        assert_eq!(dangle_tail(&mut s, pile[2]), [into_hand(pile[2])]);
        assert!(s.state().players[0].hand.contains(&pile[2]));
        assert_eq!(s.state().players[0].discard, [pile[0], pile[1]]);
        assert_checks(&s);
    }

    #[test]
    fn with_one_pokemon_there_it_is_still_asked() {
        let (mut s, pile) = ready(&[RIOLU, FIGHTING]);
        s.submit(Command::Attack { attack: 0 }).unwrap();
        assert_eq!(answer_only(&mut s).kind, ChoiceKind::Search);
        assert!(s.state().players[0].hand.contains(&pile[0]));
        assert_checks(&s);
    }

    #[test]
    fn with_no_pokemon_there_the_attack_can_be_used_and_takes_nothing() {
        let (mut s, pile) = ready(&[FIGHTING]);
        assert_eq!(attack(&mut s, 0), []);
        assert_eq!(s.state().players[0].discard, pile);
        assert!(!matches!(s.pause(), Pause::Choice(_)));
        assert_checks(&s);
    }
}
