// N's PP Up (ASC-195): "Attach a Basic Energy card from your discard pile to 1 of your Benched
// N's Pokémon."

card! {
    name: "N's PP Up",
    print: "ASC-195",
    review: Draft,
    item: attach(Discard, basic_energy(), exactly(1), all_on_1(benched_pokemon(Yours)).that(pokemon().of_trainer("N's"))),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{ChoiceKind, Command, Pause, Pick, Reason, Session};
    use crate::game::Id;
    use crate::game::record::Contents;

    const PP_UP: &str = "ASC-195";
    const NS_ZORUA: &str = "ASC-136";
    const NS_DARUMAKA: &str = "ASC-32";
    const MAKUHITA: &str = "MEG-72";
    const FIGHTING: &str = "MEE-14";
    const PSYCHIC: &str = "MEE-5";
    const MIST: &str = "TEF-161"; // Special Energy

    fn deck() -> Contents {
        vec![
            (NS_ZORUA.into(), 4),
            (NS_DARUMAKA.into(), 4),
            (MAKUHITA.into(), 4),
            (PP_UP.into(), 4),
            (MIST.into(), 4),
            (PSYCHIC.into(), 4),
            (FIGHTING.into(), 36),
        ]
    }

    /// Your turn with `hand` (its first card Active, the next `bench` Benched) and these cards of your hand
    /// in your discard pile, in this order.
    fn board(hand: &[&str], bench: usize, discarded: &[&str]) -> (Session<'static>, Vec<Id>) {
        let s = your_turn_1_going_second(deck(), hand, bench, &[FIGHTING; 6], FIGHTING);
        let mut cards: Vec<Id> = Vec::new();
        for print in discarded {
            let card = in_hand(&s, print)
                .into_iter()
                .find(|c| !cards.contains(c))
                .unwrap();
            cards.push(card);
        }
        (with_in_discard(&s, &cards), cards)
    }

    fn options(s: &Session, kind: ChoiceKind) -> Vec<Pick> {
        let Pause::Choice(choice) = s.pause() else {
            panic!("{:?}", s.pause());
        };
        assert_eq!((choice.kind, choice.min, choice.max), (kind, 1, 1));
        choice.options.clone()
    }

    #[test]
    fn attaches_the_chosen_basic_energy_to_the_chosen_benched_ns_pokemon() {
        // N's Zorua Active: only the Benched ones are options, and not Makuhita.
        let hand = [
            NS_ZORUA,
            NS_ZORUA,
            NS_DARUMAKA,
            MAKUHITA,
            PP_UP,
            FIGHTING,
            PSYCHIC,
        ];
        let (mut s, discarded) = board(&hand, 3, &[FIGHTING, PSYCHIC]);
        let bench: Vec<Id> = s.state().players[0].bench.iter().map(|pk| pk.stack[0]).collect();
        let card = in_hand(&s, PP_UP)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        // Basic Energy of any type.
        assert_eq!(
            options(&s, ChoiceKind::Search),
            [Pick::Card(discarded[0]), Pick::Card(discarded[1])]
        );
        s.answer(&[Pick::Card(discarded[1])]).unwrap();
        assert_eq!(
            options(&s, ChoiceKind::Benched),
            [Pick::Card(bench[0]), Pick::Card(bench[1])]
        );
        s.answer(&[Pick::Card(bench[1])]).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(s.state().players[0].bench[1].attached, [discarded[1]]);
        // It isn't the turn's attachment.
        let energy = in_hand(&s, FIGHTING)[0];
        s.submit(Command::AttachEnergy {
            card: energy,
            onto: bench[0],
        })
        .unwrap();
        assert_checks(&s);
    }

    fn cannot_be_played(mut s: Session) {
        let card = in_hand(&s, PP_UP)[0];
        assert_eq!(
            s.submit(Command::PlayCard { card }),
            Err(Reason::WouldHaveNoEffect)
        );
        assert_checks(&s);
    }

    #[test]
    fn with_no_basic_energy_in_the_discard_pile_it_cannot_be_played() {
        let hand = [MAKUHITA, NS_ZORUA, PP_UP, MIST, FIGHTING, FIGHTING, FIGHTING];
        cannot_be_played(board(&hand, 1, &[MIST]).0);
    }

    #[test]
    fn with_no_benched_ns_pokemon_it_cannot_be_played() {
        let hand = [NS_ZORUA, MAKUHITA, PP_UP, FIGHTING, FIGHTING, FIGHTING, FIGHTING];
        cannot_be_played(board(&hand, 1, &[FIGHTING]).0);
    }
}
