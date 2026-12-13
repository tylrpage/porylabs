// Carmine (PRE-103): "If you go first, you may use this card during your first turn. Discard
// your hand and draw 5 cards."

card! {
    name: "Carmine",
    print: "PRE-103",
    review: Draft,
    supporter: discard_your_hand()
        .then(draw(5))
        .usable_on_your_first_turn_going_first(),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Chance, ChanceKind, ChoiceKind, Command, Outcome, Pause, Reason, Session};
    use crate::game::Id;
    use crate::game::action::{ChangeKind, Loc, Zone};
    use crate::game::record::Contents;

    const CARMINE: &str = "TWM-145";
    const MAKUHITA: &str = "MEG-72";
    const RIOLU: &str = "MEG-76";
    const FIGHTING: &str = "MEE-14";

    const PRIZES: [&str; 6] = [FIGHTING; 6];

    fn deck() -> Contents {
        vec![
            (MAKUHITA.into(), 4),
            (RIOLU.into(), 4),
            (FIGHTING.into(), 48),
            (CARMINE.into(), 4),
        ]
    }

    const HAND: [&str; 7] = [MAKUHITA, CARMINE, RIOLU, RIOLU, FIGHTING, FIGHTING, FIGHTING];

    fn verdict(s: &Session, card: Id) -> Option<Result<(), Reason>> {
        s.legal_commands()
            .into_iter()
            .find(|(c, _)| *c == Command::PlayCard { card })
            .map(|(_, verdict)| verdict)
    }

    fn others(s: &Session, card: Id) -> Vec<Id> {
        s.state().players[0]
            .hand
            .iter()
            .copied()
            .filter(|&id| id != card)
            .collect()
    }

    #[test]
    fn going_first_it_discards_your_hand_and_draws_5_on_your_first_turn() {
        let mut s = your_turn_1(deck(), &HAND, 0, &PRIZES, RIOLU);
        let carmine = in_hand(&s, CARMINE)[0];
        let rest = others(&s, carmine);
        assert_eq!(rest.len(), 6);
        assert_eq!(verdict(&s, carmine), Some(Ok(())));
        s.submit(Command::PlayCard { card: carmine }).unwrap();

        // The whole hand is the one allowed answer.
        let choice = answer_only(&mut s);
        assert_eq!(choice.kind, ChoiceKind::Discard);
        assert_eq!((choice.min, choice.max), (6, 6));
        let Pause::Chance(Chance {
            kind: ChanceKind::Cards { player: 0, count: 5 },
            ..
        }) = s.pause().clone()
        else {
            panic!("{:?}", s.pause());
        };
        s.call(Outcome::Cards(prints(&[
            RIOLU, MAKUHITA, FIGHTING, FIGHTING, FIGHTING,
        ])))
        .unwrap();

        assert_eq!(s.pause(), &Pause::Commands(0));
        let changes = last_changes(&s);
        let discard = Loc {
            zone: Zone::Discard,
            player: None,
        };
        assert!(
            changes.contains(&ChangeKind::Move {
                cards: rest.clone(),
                to: discard.clone()
            }),
            "{changes:?}"
        );
        assert_eq!(s.state().players[0].hand.len(), 5);
        let pile = &s.state().players[0].discard;
        assert!(rest.iter().chain([&carmine]).all(|id| pile.contains(id)));
        assert_checks(&s);
    }

    #[test]
    fn it_is_still_one_supporter_a_turn() {
        let hand = [MAKUHITA, CARMINE, CARMINE, RIOLU, FIGHTING, FIGHTING, FIGHTING];
        let mut s = your_turn_1(deck(), &hand, 0, &PRIZES, RIOLU);
        let carmine = in_hand(&s, CARMINE)[0];
        s.submit(Command::PlayCard { card: carmine }).unwrap();
        answer_only(&mut s);
        s.call(Outcome::Cards(prints(&[
            CARMINE, MAKUHITA, FIGHTING, FIGHTING, FIGHTING,
        ])))
        .unwrap();
        let second = in_hand(&s, CARMINE)[0];
        assert_eq!(verdict(&s, second), Some(Err(Reason::SupporterAlreadyPlayed)));
    }

    #[test]
    fn going_second_it_can_be_played_on_your_first_turn() {
        let s = your_turn_1_going_second(deck(), &HAND, 0, &PRIZES, RIOLU);
        let carmine = in_hand(&s, CARMINE)[0];
        assert_eq!(verdict(&s, carmine), Some(Ok(())));
    }

    #[test]
    fn with_no_other_card_in_your_hand_it_only_draws() {
        // Active Makuhita, 5 Benched Basics, the draw for turn attached: only Carmine is left.
        let hand = [MAKUHITA, MAKUHITA, RIOLU, RIOLU, RIOLU, RIOLU, CARMINE];
        let mut s = your_turn_1(deck(), &hand, 5, &PRIZES, FIGHTING);
        let active = s.state().players[0].active.as_ref().unwrap().stack[0];
        let energy = in_hand(&s, FIGHTING)[0];
        s.submit(Command::AttachEnergy {
            card: energy,
            onto: active,
        })
        .unwrap();
        let carmine = in_hand(&s, CARMINE)[0];
        assert_eq!(s.state().players[0].hand, vec![carmine]);
        s.submit(Command::PlayCard { card: carmine }).unwrap();
        s.roll().unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(s.state().players[0].hand.len(), 5);
        assert_checks(&s);
    }
}
