// Goldeen (PRE-20), Ability Festival Lead: "If Festival Grounds is in play, this Pokémon may
// use an attack it has twice. If the first attack Knocks Out your opponent's Active Pokémon,
// you may attack again after your opponent chooses a new Active Pokémon." As on Seaking PRE-21
// (`docs/engine.md`, "A second attack").
// Whirlpool {C}{C}, 10: "Flip a coin. If heads, discard an Energy from your opponent's Active
// Pokémon." The flip is for a side effect, so it comes after the damage (owner, 2026-11-29).

card! {
    name: "Goldeen",
    print: "PRE-20",
    review: Draft,
    continuous: attack_twice().when(stadium_in_play("Festival Grounds")),
    attack "Whirlpool": flip_a_coin().if_heads(leaves_play(
        attached(energy(), 1, every(active_pokemon(Opponents))),
        Discard,
    )),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{ChoiceKind, Command, Outcome, Pause, Session};
    use crate::game::Id;
    use crate::game::action::{ActionKind, ChangeKind, Coin, Loc, Zone};

    const GOLDEEN: &str = "PRE-20";
    const FESTIVAL_GROUNDS: &str = "PRE-108";
    const WATER: &str = "MEE-3";
    const FIRE: &str = "MEE-2";
    const MAKUHITA: &str = "MEG-72"; // 80 HP

    /// Going second, Goldeen Active with {W}{W} and Festival Grounds in your hand, against
    /// Makuhita with `on_active` attached and a Benched Makuhita with a {R} attached.
    fn ready(on_active: &[&str]) -> Session<'static> {
        let yours = [GOLDEEN, WATER, WATER, FESTIVAL_GROUNDS];
        let mut theirs = vec![MAKUHITA, MAKUHITA, FIRE];
        theirs.extend(on_active);
        let s = facing_going_second(&yours, 0, &theirs, 1);
        let state = s.state();
        let them = &state.players[1];
        let benched = them.bench[0].stack[0];
        let fire = *them
            .hand
            .iter()
            .find(|&&id| state.print_of(id) == Some(FIRE))
            .unwrap();
        let s = with_changes(
            &s,
            vec![ChangeKind::Move {
                cards: vec![fire],
                to: Loc {
                    zone: Zone::Attached { on: benched },
                    player: None,
                },
            }],
        );
        let s = with_on_active(&s, 1, on_active);
        with_on_active(&s, 0, &[WATER, WATER])
    }

    fn theirs_attached(s: &Session) -> Vec<Id> {
        s.state().players[1].active.as_ref().unwrap().attached.clone()
    }

    /// Whirlpool with the coin called `coin`; returns the attack's node.
    fn whirlpool(s: &mut Session, coin: Coin) -> usize {
        let at = s.record().nodes.len();
        s.submit(Command::Attack { attack: 0 }).unwrap();
        s.call(Outcome::Coin(coin)).unwrap();
        at
    }

    fn changes(s: &Session, at: usize) -> Vec<ChangeKind> {
        let node = &s.record().nodes[at];
        node.action.changes.iter().map(|c| c.kind.clone()).collect()
    }

    fn damage(s: &Session) -> ChangeKind {
        ChangeKind::Damage {
            pokemon: opponents_active(s),
            amount: 10,
        }
    }

    #[test]
    fn on_heads_it_discards_an_energy_of_your_choice_from_their_active_after_the_damage() {
        let mut s = ready(&[WATER, FIRE]);
        let energy = theirs_attached(&s);
        let at = whirlpool(&mut s, Coin::Heads);
        assert_eq!(asked(&s, ChoiceKind::Discard), (energy.clone(), 1, 1));
        pick(&mut s, &[energy[1]]);
        assert_eq!(
            changes(&s, at),
            [
                damage(&s),
                ChangeKind::CoinFlip { result: Coin::Heads },
                ChangeKind::Move {
                    cards: vec![energy[1]],
                    to: Loc {
                        zone: Zone::Discard,
                        player: None
                    }
                },
            ]
        );
        assert_eq!(theirs_attached(&s), [energy[0]]);
        assert_checks(&s);
    }

    #[test]
    fn on_tails_it_only_does_its_damage() {
        let mut s = ready(&[WATER]);
        let energy = theirs_attached(&s);
        let at = whirlpool(&mut s, Coin::Tails);
        assert_eq!(
            changes(&s, at),
            [damage(&s), ChangeKind::CoinFlip { result: Coin::Tails }]
        );
        assert_eq!(theirs_attached(&s), energy);
        assert_checks(&s);
    }

    #[test]
    fn with_no_energy_on_their_active_a_benched_pokemons_energy_stays() {
        let mut s = ready(&[]);
        let at = whirlpool(&mut s, Coin::Heads);
        assert!(!matches!(s.pause(), Pause::Choice(_)));
        assert_eq!(
            changes(&s, at),
            [damage(&s), ChangeKind::CoinFlip { result: Coin::Heads }]
        );
        assert_eq!(s.state().players[1].bench[0].attached.len(), 1);
        assert_checks(&s);
    }

    fn attacks(s: &Session) -> usize {
        s.record()
            .nodes
            .iter()
            .filter(|n| matches!(n.action.kind, ActionKind::Attack { player: 0, .. }))
            .count()
    }

    #[test]
    fn with_festival_grounds_in_play_it_may_use_whirlpool_twice() {
        let mut s = ready(&[]);
        let card = in_hand(&s, FESTIVAL_GROUNDS)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        whirlpool(&mut s, Coin::Tails);
        assert_eq!(s.pause(), &Pause::Commands(0));
        whirlpool(&mut s, Coin::Tails);
        assert_eq!(attacks(&s), 2);
        assert_eq!(s.state().players[1].active.as_ref().unwrap().counters, 2);
        assert_checks(&s);
    }

    #[test]
    fn without_festival_grounds_the_turn_ends_after_one_attack() {
        let mut s = ready(&[]);
        whirlpool(&mut s, Coin::Tails);
        assert_eq!(attacks(&s), 1);
        assert_ne!(s.pause(), &Pause::Commands(0));
        assert_checks(&s);
    }
}
