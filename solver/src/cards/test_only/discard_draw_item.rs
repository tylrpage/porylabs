// Discard Draw Item (TEST-54), test-only: "Discard up to 2 Pokémon from your hand, and draw 2
// cards for each card you discarded in this way." Gwynn's words on an Item, for the map of
// ways' test of a choice a later step reads on another kind of effect than a Supporter (ticket
// M6c 41, #176's seam): no real Item or Ability in Standard reads a count chosen earlier in
// its effect (searched the card text for "in this way", "that many" and "for each card you
// discard" with "up to" or "any number": only Supporters, Gwynn, Naveen and Perrin, and
// attacks whose count is damage). A Trainer's "up to" takes at least 1 when there is one
// (TPCi Rules Team 2026-02-19, https://compendium.pokegym.net/ruling/2301/).

card! {
    name: "Discard Draw Item",
    print: "TEST-54",
    review: Draft,
    item: discard(Hand, up_to(2))
        .of(pokemon())
        .then(draw(2).for_each(card_discarded())),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Chance, ChanceKind, Command, Pause, Pick, Session};
    use crate::game::record::Contents;

    const MAKUHITA: &str = "MEG-72";
    const RIOLU: &str = "MEG-76";
    const FIGHTING: &str = "MEE-14";

    fn deck() -> Contents {
        vec![
            (MAKUHITA.into(), 4),
            (RIOLU.into(), 4),
            (DISCARD_DRAW_ITEM.into(), 4),
            (FIGHTING.into(), 48),
        ]
    }

    fn draws(s: &Session, count: u32) -> bool {
        matches!(
            s.pause(),
            Pause::Chance(Chance {
                kind: ChanceKind::Cards { player: 0, count: c },
                ..
            }) if *c == count
        )
    }

    #[test]
    fn discards_up_to_2_pokemon_and_draws_2_for_each() {
        let hand = [
            MAKUHITA,
            DISCARD_DRAW_ITEM,
            MAKUHITA,
            RIOLU,
            FIGHTING,
            FIGHTING,
            FIGHTING,
        ];
        for (n, picks) in [(1usize, 2u32), (2, 4)] {
            let mut s = your_turn_1_going_second(deck(), &hand, 0, &[FIGHTING; 6], FIGHTING);
            let card = in_hand(&s, DISCARD_DRAW_ITEM)[0];
            s.submit(Command::PlayCard { card }).unwrap();
            let Pause::Choice(choice) = s.pause().clone() else {
                panic!("{:?}", s.pause())
            };
            assert_eq!((choice.min, choice.max), (1, 2));
            let riolu = in_hand(&s, RIOLU)[0];
            let makuhita = in_hand(&s, MAKUHITA)[0];
            let answer = [Pick::Card(riolu), Pick::Card(makuhita)];
            s.answer(&answer[..n]).unwrap();
            assert!(draws(&s, picks), "{:?}", s.pause());
            assert_checks(&s);
        }
    }
}
