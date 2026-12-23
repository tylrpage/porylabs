// Drakloak (ASC-159), Ability Recon Directive: "Once during your turn, you may look at the top 2 cards
// of your deck and put 1 of them into your hand. Put the other card on the bottom of your deck." Its
// attack, Dragon Headbutt, has no text.
// With one card left in the deck, that card goes into the hand (Twilight Masquerade FAQ; TPCi Rules
// Team, 2024-05-23, https://compendium.pokegym.net/ruling/1976/). A card of any kind must be taken
// (2013-08-15, of Computer Search, https://compendium.pokegym.net/ruling/968/).

card! {
    name: "Drakloak",
    print: "ASC-159",
    review: Draft,
    ability: once_per_turn(look_at_top(2, any_card(), exactly(1), Hand, OnTheBottom)),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Chance, ChanceKind, ChoiceKind, Command, Outcome, Pause, Pick, Reason, Session};
    use crate::game::action::{ActionKind, ChangeKind, DeckPos, Loc, Seen, Zone};
    use crate::game::{Id, project};

    const DREEPY: &str = "ASC-158";
    const DRAKLOAK: &str = "ASC-159";
    const MAKUHITA: &str = "MEG-72";
    const BOSS: &str = "ASC-183";
    const FIGHTING: &str = "MEE-14";

    /// Drakloak Active at your turn 1's commands, with `left` cards in the deck: Boss's Orders, then
    /// Makuhita.
    fn ready(left: usize) -> (Session<'static>, Command) {
        let mut deck = vec![(DREEPY.into(), 1), (DRAKLOAK.into(), 1), (FIGHTING.into(), 12)];
        let rest: [&str; 2] = [BOSS, MAKUHITA];
        deck.extend(rest[..left].iter().map(|p| (p.to_string(), 1)));
        let hand = [DREEPY, DRAKLOAK, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING];
        let s = your_turn_1(deck, &hand, 0, &[FIGHTING; 6], FIGHTING);
        let pokemon = s.state().players[0].active.as_ref().unwrap().stack[0];
        let card = in_hand(&s, DRAKLOAK)[0];
        let s = s.with_card_put(card, crate::engine::Put::Evolved(pokemon));
        (s, Command::UseAbility { pokemon })
    }

    fn found(s: &Session, print: &str) -> Id {
        let pending = &s.state().players[0].pending;
        let is = |id: &&Id| s.state().print_of(**id) == Some(print);
        *pending.iter().find(is).unwrap()
    }

    #[test]
    fn you_look_at_2_put_1_into_your_hand_and_the_other_on_the_bottom() {
        let (mut s, recon) = ready(2);
        s.submit(recon.clone()).unwrap();
        let Pause::Chance(Chance { kind, .. }) = s.pause() else {
            panic!("{:?}", s.pause())
        };
        assert_eq!(*kind, ChanceKind::Cards { player: 0, count: 2 });
        s.call(Outcome::Cards(prints(&[BOSS, MAKUHITA]))).unwrap();
        let (boss, makuhita) = (found(&s, BOSS), found(&s, MAKUHITA));
        let Pause::Choice(choice) = s.pause().clone() else {
            panic!("{:?}", s.pause())
        };
        assert_eq!(choice.kind, ChoiceKind::Search);
        assert_eq!(choice.options, [Pick::Card(boss), Pick::Card(makuhita)]);
        assert_eq!((choice.min, choice.max), (1, 1));
        s.answer(&[Pick::Card(makuhita)]).unwrap();
        let hand = Loc {
            zone: Zone::Hand,
            player: None,
        };
        assert_eq!(
            last_changes(&s)[1..],
            [
                ChangeKind::Move {
                    cards: vec![makuhita],
                    to: hand
                },
                ChangeKind::ToDeck {
                    cards: vec![boss],
                    pos: DeckPos::BottomGroup
                },
            ]
        );
        let me = &s.state().players[0];
        assert!(me.hand.contains(&makuhita));
        assert_eq!((me.deck.size(), &me.deck.bottom), (1, &vec![boss]));
        assert!(me.pending.is_empty());
        // Once a turn.
        assert_eq!(s.submit(recon), Err(Reason::AbilityAlreadyUsed));
        assert_checks(&s);
    }

    #[test]
    fn with_one_card_left_it_goes_into_your_hand() {
        let (mut s, recon) = ready(1);
        s.submit(recon).unwrap();
        s.call(Outcome::Cards(prints(&[BOSS]))).unwrap();
        answer_only(&mut s);
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(in_hand(&s, BOSS).len(), 1);
        assert_eq!(s.state().players[0].deck.size(), 0);
        assert_checks(&s);
    }

    #[test]
    fn with_no_card_left_it_would_do_nothing() {
        let (s, recon) = ready(0);
        assert!(
            s.legal_commands()
                .contains(&(recon, Err(Reason::WouldHaveNoEffect)))
        );
    }

    #[test]
    fn your_opponent_sees_neither_card() {
        let (mut s, recon) = ready(2);
        s.submit(recon).unwrap();
        s.call(Outcome::Cards(prints(&[BOSS, MAKUHITA]))).unwrap();
        s.answer(&[Pick::Card(found(&s, BOSS))]).unwrap();
        let theirs = project(s.record(), 1).unwrap();
        let node = theirs.nodes.last().unwrap();
        assert!(matches!(node.action.kind, ActionKind::UseAbility { .. }));
        let ChangeKind::FromDeck { cards, seen, .. } = &node.action.changes[0].kind else {
            panic!("{:?}", node.action.changes[0])
        };
        assert!(cards.iter().all(|c| c.card.is_none()));
        assert_ne!(*seen, Some(Seen::All));
        assert!(
            !node
                .action
                .changes
                .iter()
                .any(|c| matches!(c.kind, ChangeKind::Reveal { .. }))
        );
    }
}
