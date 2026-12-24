// Lasting Test Pokémon (TEST-56), test-only. Protect {}: "During your opponent's next turn,
// prevent all damage done to this Pokémon by attacks."; Lucky Protect {}: "Flip a coin. If
// heads, during your opponent's next turn, prevent all damage done to this Pokémon by
// attacks."; Tangle {}: "During your opponent's next turn, the Defending Pokémon's Retreat
// Cost is {C} more."; Mark {}: "During your next turn, the Defending Pokémon takes 30 more
// damage from attacks (after applying Weakness and Resistance)."; Jab {}: 10; Silence {}:
// "During your opponent's next turn, the Defending Pokémon has no Abilities."
// Attack effects that last past the attack, held by a Pokémon (`docs/engine.md`, "Lasting
// effects of attacks", M8 14): each ends at its turn's end, and when its holder leaves play,
// moves to the Bench, evolves or devolves.

card! {
    name: "Lasting Test Pokémon",
    print: "TEST-56",
    review: Draft,
    attack "Protect": during_opponents_next_turn(prevent_all_damage_from_attacks()),
    attack "Lucky Protect": flip_a_coin().if_heads(during_opponents_next_turn(prevent_all_damage_from_attacks())),
    attack "Tangle": during_opponents_next_turn(retreat_cost(more(&[Colorless]))).on_the_defending_pokemon(),
    attack "Mark": during_your_next_turn(damage_taken(30)).on_the_defending_pokemon(),
    attack "Silence": during_opponents_next_turn(no_abilities()).on_the_defending_pokemon(),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::continuous::{attack_damage_prevented, retreat_cost};
    use crate::engine::{Command, Outcome, Pause, Reason, Session};
    use crate::game::Id;
    use crate::game::action::{ChangeKind, Coin};

    const MAKUHITA: &str = "MEG-72"; // Retreat 2; Corkscrew Punch {F}: 10
    const HARIYAMA: &str = "MEG-73"; // Stage 1 from Makuhita; Retreat 3
    const SWITCH: &str = "MEG-130";
    const BOSS_S_ORDERS: &str = "ASC-183";
    const FIGHTING: &str = "MEE-14";

    const PROTECT: u8 = 0;
    const LUCKY_PROTECT: u8 = 1;
    const TANGLE: u8 = 2;
    const MARK: u8 = 3;
    const JAB: u8 = 4;
    const SILENCE: u8 = 5;

    /// The next turn's player draws (every card left is Makuhita).
    fn draw(s: &mut Session) {
        s.call(Outcome::Cards(prints(&[MAKUHITA]))).unwrap();
        assert!(matches!(s.pause(), Pause::Commands(_)), "{:?}", s.pause());
    }

    fn end_turn(s: &mut Session) {
        s.submit(Command::EndTurn).unwrap();
        draw(s);
    }

    /// The player whose turn it is attacks; the next turn starts.
    fn use_attack(s: &mut Session, position: u8) {
        s.submit(Command::Attack { attack: position }).unwrap();
        draw(s);
    }

    /// A card of this print in the hand of the player whose turn it is.
    fn in_turn_players_hand(s: &Session, print: &str) -> Id {
        let state = s.state();
        let Pause::Commands(player) = *s.pause() else {
            panic!("not at commands: {:?}", s.pause());
        };
        *state.players[player as usize]
            .hand
            .iter()
            .find(|&&id| state.print_of(id) == Some(print))
            .unwrap_or_else(|| panic!("{print} in hand"))
    }

    fn play(s: &mut Session, print: &str) {
        let card = in_turn_players_hand(s, print);
        s.submit(Command::PlayCard { card }).unwrap();
        answer_only_choices(s);
    }

    /// Your Active's attack at `position`: its damage to the opponent's Active, none when it
    /// writes no `damage`.
    fn damage_done(s: &mut Session, position: u8) -> Option<u32> {
        let target = opponents_active(s);
        let changes = attack(s, position);
        assert_checks(s);
        changes.into_iter().find_map(|c| match c {
            ChangeKind::Damage { pokemon, amount } if pokemon == target => Some(amount),
            _ => None,
        })
    }

    fn active(s: &Session, player: usize) -> Id {
        s.state().players[player].active.as_ref().unwrap().stack[0]
    }

    /// Going first against Lasting Test Pokémon (`their_bench` more Benched): your turn 1 ends,
    /// and on their turn 1 it uses Protect; you're at your turn 2's commands.
    fn after_their_protect(yours: &[&str], their_bench: usize) -> Session<'static> {
        let theirs = vec![LASTING_POKEMON; 1 + their_bench];
        let mut s = facing(yours, 0, &theirs, their_bench);
        end_turn(&mut s);
        use_attack(&mut s, PROTECT);
        assert_eq!(s.pause(), &Pause::Commands(0));
        s
    }

    #[test]
    fn protect_prevents_attack_damage_during_the_opponents_next_turn_only() {
        let mut s = after_their_protect(&[LASTING_POKEMON], 0);
        assert_eq!(damage_done(&mut s, JAB), None);
        assert_eq!(s.state().players[1].active.as_ref().unwrap().counters, 0);
        // Their turn 2 ends; on your turn 3 it's over.
        draw(&mut s);
        end_turn(&mut s);
        assert_eq!(damage_done(&mut s, JAB), Some(10));
    }

    #[test]
    fn lucky_protect_is_in_force_after_heads_not_after_tails() {
        for (coin, damage) in [(Coin::Heads, None), (Coin::Tails, Some(10))] {
            let mut s = facing(&[LASTING_POKEMON], 0, &[LASTING_POKEMON], 0);
            end_turn(&mut s);
            s.submit(Command::Attack {
                attack: LUCKY_PROTECT,
            })
            .unwrap();
            assert!(matches!(s.pause(), Pause::Chance(_)));
            s.call(Outcome::Coin(coin)).unwrap();
            draw(&mut s);
            assert_eq!(damage_done(&mut s, JAB), damage, "{coin:?}");
        }
    }

    #[test]
    fn protect_ends_when_its_pokemon_moves_to_the_bench() {
        let mut s = after_their_protect(&[LASTING_POKEMON, BOSS_S_ORDERS], 1);
        let protected = active(&s, 1);
        assert!(attack_damage_prevented(&s, 1, protected, true, false));
        // Boss's Orders brings their Benched Pokémon in: Protect's holder is on the Bench.
        play(&mut s, BOSS_S_ORDERS);
        assert_ne!(active(&s, 1), protected);
        assert!(!attack_damage_prevented(&s, 1, protected, true, false));
        assert_checks(&s);
    }

    // "Prevent all damage done to this Pokémon by attacks" left by an attack is on the
    // Pokémon, so an attack whose damage "isn't affected by any effects on your opponent's
    // Active Pokémon" ignores it: Safeguard on the Active doesn't stop Demolish (compendium
    // 2095, 2025-01-16, https://compendium.pokegym.net/ruling/2095/).
    #[test]
    fn an_attack_not_affected_by_effects_on_the_defending_pokemon_ignores_protect() {
        let mut s = facing(&[PIERCING_POKEMON, FIGHTING], 0, &[LASTING_POKEMON], 0);
        let card = in_hand(&s, FIGHTING)[0];
        let onto = active(&s, 0);
        s.submit(Command::AttachEnergy { card, onto }).unwrap();
        end_turn(&mut s);
        use_attack(&mut s, PROTECT);
        assert_eq!(damage_done(&mut s, 0), Some(10));
    }

    /// Going first, your Active Lasting Test Pokémon against `theirs` (its first card Active,
    /// `their_bench` Benched): both turn 1s end, and on your turn 2 it uses the attack at
    /// `position`; they're at their turn 2's commands.
    fn after_your(
        position: u8,
        yours: &[&str],
        your_bench: usize,
        theirs: &[&str],
        their_bench: usize,
    ) -> Session<'static> {
        let mut s = facing(yours, your_bench, theirs, their_bench);
        end_turn(&mut s);
        end_turn(&mut s);
        use_attack(&mut s, position);
        assert_eq!(s.pause(), &Pause::Commands(1));
        s
    }

    #[test]
    fn tangle_adds_to_the_defending_pokemons_retreat_cost_during_their_next_turn() {
        let mut s = after_your(TANGLE, &[LASTING_POKEMON], 0, &[MAKUHITA], 0);
        assert_eq!(retreat_cost(&s, 1), 3);
        // Your turn 3 ends; on their turn 3 it's over.
        end_turn(&mut s);
        end_turn(&mut s);
        assert_eq!(s.pause(), &Pause::Commands(1));
        assert_eq!(retreat_cost(&s, 1), 2);
    }

    #[test]
    fn tangle_ends_when_the_defending_pokemon_evolves() {
        let mut s = after_your(TANGLE, &[LASTING_POKEMON], 0, &[MAKUHITA, HARIYAMA], 0);
        assert_eq!(retreat_cost(&s, 1), 3);
        let onto = active(&s, 1);
        let card = in_turn_players_hand(&s, HARIYAMA);
        s.submit(Command::Evolve { card, onto }).unwrap();
        // Hariyama's printed 3, not 4.
        assert_eq!(retreat_cost(&s, 1), 3);
        assert_checks(&s);
    }

    /// Hariyama's 3 is Makuhita's 2 and 1 more, so it is no less; what Tangle adds goes all the same, and
    /// counts where Latias ex hides it: a Basic has no Retreat Cost.
    #[test]
    fn evolving_helps_a_retreat_that_tangle_makes_dearer() {
        const RIOLU: &str = "ASC-112"; // Retreat 2
        const LUCARIO: &str = "30C-83"; // Stage 1 from Riolu; Retreat 2
        const LATIAS_EX: &str = "SSP-76";
        for bench in [MAKUHITA, LATIAS_EX] {
            let s = after_your(TANGLE, &[LASTING_POKEMON], 0, &[RIOLU, bench], 1);
            assert!(s.evolving_helps_retreat(1, LUCARIO), "{bench} on the Bench");
            let s = after_your(JAB, &[LASTING_POKEMON], 0, &[RIOLU, bench], 1);
            assert!(!s.evolving_helps_retreat(1, LUCARIO), "{bench} on the Bench");
        }
    }

    #[test]
    fn tangle_ends_when_the_defending_pokemon_moves_to_the_bench() {
        let mut s = after_your(
            TANGLE,
            &[LASTING_POKEMON],
            0,
            &[MAKUHITA, MAKUHITA, SWITCH, SWITCH],
            1,
        );
        let defending = active(&s, 1);
        assert_eq!(retreat_cost(&s, 1), 3);
        play(&mut s, SWITCH);
        assert_ne!(active(&s, 1), defending);
        assert_eq!(retreat_cost(&s, 1), 2);
        // Back in the Active Spot, it isn't the Defending Pokémon any more.
        play(&mut s, SWITCH);
        assert_eq!(active(&s, 1), defending);
        assert_eq!(retreat_cost(&s, 1), 2);
        assert_checks(&s);
    }

    // An earlier attack's damage increase left on the Defending Pokémon is an effect on it:
    // it counts for your other attacks and not for one "not affected by any effects on your
    // opponent's Active Pokémon" (compendium 1877, 2023-08-31,
    // https://compendium.pokegym.net/ruling/1877/: G-Max Pulverization and an earlier +90).
    fn after_mark() -> Session<'static> {
        let mut s = after_your(
            MARK,
            &[LASTING_POKEMON, PIERCING_POKEMON, FIGHTING, SWITCH],
            1,
            &[LASTING_POKEMON],
            0,
        );
        // Their turn 2 ends: your next turn.
        end_turn(&mut s);
        assert_eq!(s.pause(), &Pause::Commands(0));
        s
    }

    #[test]
    fn mark_adds_30_to_your_attacks_during_your_next_turn() {
        let mut s = after_mark();
        assert_eq!(damage_done(&mut s, JAB), Some(40));
    }

    #[test]
    fn an_attack_not_affected_by_effects_on_the_defending_pokemon_ignores_mark() {
        let mut s = after_mark();
        play(&mut s, SWITCH);
        let card = in_hand(&s, FIGHTING)[0];
        let onto = active(&s, 0);
        s.submit(Command::AttachEnergy { card, onto }).unwrap();
        assert_eq!(damage_done(&mut s, 0), Some(10));
    }

    #[test]
    fn mark_is_not_in_force_during_the_opponents_turn() {
        let s = after_your(MARK, &[LASTING_POKEMON], 0, &[LASTING_POKEMON], 0);
        let defending = active(&s, 1);
        assert!(crate::engine::continuous::damage_taken(&s, 1, defending, false).is_empty());
    }

    #[test]
    fn silence_removes_the_defending_pokemons_ability_during_their_next_turn() {
        let mut s = after_your(SILENCE, &[LASTING_POKEMON], 0, &[HEXING_POKEMON], 0);
        let hexing = active(&s, 1);
        assert_eq!(
            s.submit(Command::UseAbility { pokemon: hexing }),
            Err(Reason::AbilitiesRemoved)
        );
        // Your turn 3 ends; on their turn 3 it's over.
        end_turn(&mut s);
        end_turn(&mut s);
        s.submit(Command::UseAbility { pokemon: hexing }).unwrap();
        assert_checks(&s);
    }

    // Mist Energy: "Prevent all effects of attacks used by your opponent's Pokémon done to the
    // Pokémon this card is attached to." A lasting effect on the Defending Pokémon is such an
    // effect, judged as the attack is used, as a lockout is.
    #[test]
    fn tangle_does_not_start_on_a_defending_pokemon_with_mist_energy() {
        const MIST: &str = "TEF-161";
        let s = facing_going_second(&[LASTING_POKEMON], 0, &[MAKUHITA, MIST], 0);
        let mut s = with_on_active(&s, 1, &[MIST]);
        use_attack(&mut s, TANGLE);
        assert_eq!(s.pause(), &Pause::Commands(1));
        assert_eq!(retreat_cost(&s, 1), 2);
        assert_checks(&s);
    }
}
