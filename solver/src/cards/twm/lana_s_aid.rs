// Lana's Aid (TWM-155): "Put up to 3 in any combination of Pokémon that don't have a Rule Box
// and Basic Energy cards from your discard pile into your hand. (Pokémon ex, Pokémon V, etc.
// have Rule Boxes.)"
// "Up to" over the discard pile in a Trainer takes at least 1 when there is one (owner
// 2026-12-07; TPCi Rules Team 2026-02-19, https://compendium.pokegym.net/ruling/2301/).

card! {
    name: "Lana's Aid",
    print: "TWM-155",
    review: Draft,
    supporter: search(Discard, pokemon().without_rule_box().or(basic_energy()), up_to(3), Hand),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{ChoiceKind, Command, Pause, Pick, Reason, Session};
    use crate::game::Id;
    use crate::game::record::Contents;

    const LANAS_AID: &str = "TWM-155";
    const MAKUHITA: &str = "MEG-72";
    const RIOLU: &str = "MEG-76";
    const MEGA_LUCARIO_EX: &str = "MEG-77"; // Rule Box
    const ULTRA_BALL: &str = "MEG-131";
    const FIGHTING: &str = "MEE-14";
    const PSYCHIC: &str = "MEE-5";
    const MIST: &str = "TEF-161"; // Special Energy

    fn deck() -> Contents {
        vec![
            (MAKUHITA.into(), 4),
            (RIOLU.into(), 4),
            (MEGA_LUCARIO_EX.into(), 4),
            (ULTRA_BALL.into(), 4),
            (LANAS_AID.into(), 4),
            (MIST.into(), 4),
            (PSYCHIC.into(), 4),
            (FIGHTING.into(), 32),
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

    /// Plays Lana's Aid; its choice's options, after its count is checked.
    fn play(s: &mut Session, max: u32) -> Vec<Pick> {
        let card = in_hand(s, LANAS_AID)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        let Pause::Choice(choice) = s.pause() else {
            panic!("{:?}", s.pause());
        };
        assert_eq!(
            (choice.kind, choice.min, choice.max),
            (ChoiceKind::Search, 1, max)
        );
        choice.options.clone()
    }

    #[test]
    fn takes_up_to_3_pokemon_without_a_rule_box_and_basic_energy_in_any_combination() {
        let hand = [MAKUHITA, LANAS_AID, RIOLU, RIOLU, FIGHTING, PSYCHIC, MAKUHITA];
        let (mut s, discarded) = board(&hand, 0, &[RIOLU, FIGHTING, PSYCHIC]);
        let options = play(&mut s, 3);
        let all: Vec<Pick> = discarded.iter().map(|&c| Pick::Card(c)).collect();
        assert_eq!(options, all);
        s.answer(&all).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert!(discarded.iter().all(|c| s.state().players[0].hand.contains(c)));
        assert_checks(&s);
    }

    #[test]
    fn not_a_pokemon_with_a_rule_box_a_special_energy_or_a_trainer() {
        let hand = [
            MAKUHITA,
            LANAS_AID,
            MEGA_LUCARIO_EX,
            MIST,
            ULTRA_BALL,
            RIOLU,
            FIGHTING,
        ];
        let discarded = [MEGA_LUCARIO_EX, MIST, ULTRA_BALL, RIOLU, FIGHTING];
        let (mut s, cards) = board(&hand, 0, &discarded);
        // 2 can be taken, so at most 2.
        assert_eq!(play(&mut s, 2), [Pick::Card(cards[3]), Pick::Card(cards[4])]);
        // "Up to": 1 is enough.
        s.answer(&[Pick::Card(cards[3])]).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert!(s.state().players[0].hand.contains(&cards[3]));
        assert!(s.state().players[0].discard.contains(&cards[4]));
        assert_checks(&s);
    }

    #[test]
    fn with_none_of_them_in_the_discard_pile_it_cannot_be_played() {
        let hand = [
            MAKUHITA,
            LANAS_AID,
            MEGA_LUCARIO_EX,
            MIST,
            ULTRA_BALL,
            RIOLU,
            FIGHTING,
        ];
        for discarded in [&[][..], &[MEGA_LUCARIO_EX, MIST, ULTRA_BALL]] {
            let (mut s, _) = board(&hand, 0, discarded);
            let card = in_hand(&s, LANAS_AID)[0];
            assert_eq!(
                s.submit(Command::PlayCard { card }),
                Err(Reason::WouldHaveNoEffect)
            );
            assert_checks(&s);
        }
    }
}
