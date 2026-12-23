// Applin (TWM-17), Tumbling Attack {G}, damage "10+": "Flip a coin. If heads, this attack does
// 20 more damage."
// The flip changes the damage, so it comes before it (owner, 2026-11-29).

card! {
    name: "Applin",
    print: "TWM-17",
    review: Draft,
    attack "Tumbling Attack": damage_for_each(20, coin_heads(1)),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Outcome};
    use crate::game::action::{ChangeKind, Coin};

    const APPLIN: &str = "TWM-17";
    const GRASS: &str = "MEE-1";
    const MAKUHITA: &str = "MEG-72"; // no Grass Weakness

    fn tumbling_attack(coin: Coin, amount: u32) {
        let s = facing_going_second(&[APPLIN, GRASS], 0, &[MAKUHITA], 0);
        let mut s = with_on_active(&s, 0, &[GRASS]);
        let target = opponents_active(&s);
        let at = s.record().nodes.len();
        s.submit(Command::Attack { attack: 0 }).unwrap();
        s.call(Outcome::Coin(coin)).unwrap();
        let changes: Vec<ChangeKind> = s.record().nodes[at]
            .action
            .changes
            .iter()
            .map(|c| c.kind.clone())
            .collect();
        assert_eq!(
            changes,
            [
                ChangeKind::CoinFlip { result: coin },
                ChangeKind::Damage {
                    pokemon: target,
                    amount
                },
            ]
        );
        assert_checks(&s);
    }

    #[test]
    fn heads_flipped_before_the_damage_does_10_and_20_more() {
        tumbling_attack(Coin::Heads, 30);
    }

    #[test]
    fn tails_does_the_printed_10() {
        tumbling_attack(Coin::Tails, 10);
    }
}
