//! The damage order (`docs/engine.md`, "Modifiers"; tickets M8 02, #276): an attack's damage to
//! any Pokémon, the opponent's Active, a Benched one or the attacker itself. The steps are worked
//! out from the modifiers in force (`continuous`) and combined by `order`, a plain function of them.

use crate::cards::dsl::AttackRules;
use crate::game::{Id, Player};

use super::{Amount, Session};

/// What the damage order reads besides the base damage (step 1).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Steps {
    /// Step 2: effects on the attacking Pokémon.
    pub attacker: Vec<Amount>,
    /// Step 3: the Defending Pokémon has Weakness to the attacker's type (×2).
    pub weakness: bool,
    /// Step 4: it has Resistance to it (−30).
    pub resistance: bool,
    /// Step 5: effects on the Defending Pokémon.
    pub defender: Vec<Amount>,
    /// Step 6: a prevention stops all of it.
    pub prevented: bool,
}

impl Steps {
    /// These steps less the ones an attack's own rules skip: "isn't affected by Weakness or
    /// Resistance" skips steps 3–4. ("Isn't affected by any effects on your opponent's Active
    /// Pokémon" is read where steps 5–6 are worked out, in `steps`: it leaves out only the
    /// effects on that Pokémon.)
    pub fn under(mut self, rules: &AttackRules) -> Steps {
        if rules.no_weakness_or_resistance {
            self.weakness = false;
            self.resistance = false;
        }
        self
    }
}

/// The damage after steps 2–6, from step 1's `base`. Step 2: sets, then reductions, then
/// boosts; step 5: boosts, then reductions, then sets. Never below 0 at any point; with
/// several sets, the lowest.
pub fn order(base: u32, steps: &Steps) -> u32 {
    let set = |amounts: &[Amount]| {
        amounts
            .iter()
            .filter_map(|a| match a {
                Amount::Set(v) => Some(*v),
                Amount::By(_) => None,
            })
            .min()
    };
    let add = |damage: u32, amounts: &[Amount], boosts: bool| {
        amounts.iter().fold(damage, |d, a| match *a {
            Amount::By(by) if (by > 0) == boosts && by != 0 => (d as i64 + by as i64).max(0) as u32,
            _ => d,
        })
    };
    let mut damage = base;
    // 2. Effects on the attacking Pokémon.
    if let Some(v) = set(&steps.attacker) {
        damage = v;
    }
    damage = add(damage, &steps.attacker, false);
    damage = add(damage, &steps.attacker, true);
    // 3. Weakness, 4. Resistance.
    if steps.weakness {
        damage *= 2;
    }
    if steps.resistance {
        damage = damage.saturating_sub(30);
    }
    // 5. Effects on the Defending Pokémon.
    damage = add(damage, &steps.defender, true);
    damage = add(damage, &steps.defender, false);
    if let Some(v) = set(&steps.defender) {
        damage = v;
    }
    // 6. Prevention.
    if steps.prevented { 0 } else { damage }
}

/// The steps for an attack by `player`'s Active `attacker`, using the attack named `attack`,
/// on `hit`, a Pokémon in play of `whose`: the opponent's Active, a Benched Pokémon, or the
/// attacker itself.
///
/// - Weakness and Resistance count only on the opponent's Active ("Don't apply Weakness and
///   Resistance for Benched Pokémon"; none for self-damage). They read the attacker's top card's
///   types against the Pokémon's Weakness and Resistance after their modifiers.
/// - Effects on the attacker change all its attacks' damage, to a Benched Pokémon and to its own
///   side too, unless they name whom it is done to ("to your opponent's Active Pokémon")
///   (compendium 158, 2019-05-02; 437, 2011-12-15; 1822, 2023-03-30; 2345, 2026-05-21).
/// - "Takes less damage from attacks" counts for an attack of either player (995, 2011-11-17:
///   Eviolite and Bolt Strike's damage to itself; 678, 2008-09-11).
/// - With the attack rule "isn't affected by any effects on your opponent's Active Pokémon"
///   (`rules`), steps 5 and 6 leave out every effect on that Pokémon itself (its Ability, its
///   attached cards: `continuous::on_it`) and keep those from elsewhere (the Stadium, another
///   Pokémon's Ability); Weakness and Resistance stay (compendium 874).
pub(crate) fn steps(
    s: &Session,
    player: Player,
    attacker: Id,
    attack: &str,
    (whose, hit): (Player, Id),
    rules: &AttackRules,
) -> Steps {
    use super::continuous as c;
    let defending = whose != player
        && s.state.players[whose as usize]
            .active
            .as_ref()
            .is_some_and(|pk| pk.stack[0] == hit);
    let on_attacker = c::damage_done(s, player, attacker, attack, (whose, hit));
    let types: Vec<String> = top(s, player, attacker)
        .map(|c| c.types.clone())
        .unwrap_or_default();
    let of_type = |t: Option<String>| defending && t.is_some_and(|t| types.contains(&t));
    let skip_on_it = defending && rules.no_effects_on_defending;
    Steps {
        attacker: on_attacker,
        weakness: of_type(c::weakness(s, whose, hit)),
        resistance: of_type(c::resistance(s, whose, hit)),
        defender: c::damage_taken(s, whose, hit, skip_on_it),
        prevented: c::attack_damage_prevented(s, whose, hit, whose != player, skip_on_it),
    }
    .under(rules)
}

fn top<'s>(s: &'s Session, player: Player, bottom: Id) -> Option<&'s crate::card_data::Card> {
    let me = &s.state.players[player as usize];
    let pk = me
        .active
        .iter()
        .chain(&me.bench)
        .find(|pk| pk.stack[0] == bottom)?;
    s.card(*pk.stack.last()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn by(n: i32) -> Amount {
        Amount::By(n)
    }

    #[test]
    fn with_no_modifiers_it_is_the_base_damage() {
        assert_eq!(order(120, &Steps::default()), 120);
    }

    #[test]
    fn step_2_sets_then_reduces_then_boosts_never_below_0() {
        // Set to 10, −30 (not below 0), +30: 30. Boosting before the reduction would give 10.
        let steps = Steps {
            attacker: vec![by(30), by(-30), Amount::Set(10)],
            ..Steps::default()
        };
        assert_eq!(order(100, &steps), 30);
    }

    #[test]
    fn step_2_comes_before_weakness_and_resistance() {
        let weak = Steps {
            attacker: vec![by(30)],
            weakness: true,
            ..Steps::default()
        };
        assert_eq!(order(20, &weak), 100);
        let resisted = Steps {
            attacker: vec![by(30)],
            resistance: true,
            ..Steps::default()
        };
        assert_eq!(order(10, &resisted), 10);
    }

    #[test]
    fn weakness_doubles_before_resistance_takes_30() {
        let both = Steps {
            weakness: true,
            resistance: true,
            ..Steps::default()
        };
        assert_eq!(order(20, &both), 10);
        let resisted = Steps {
            resistance: true,
            ..Steps::default()
        };
        assert_eq!(order(20, &resisted), 0);
    }

    #[test]
    fn step_5_comes_after_weakness_and_boosts_then_reduces_then_sets() {
        // 20 × 2 = 40, +10 = 50, −30 = 20.
        let steps = Steps {
            weakness: true,
            defender: vec![by(-30), by(10)],
            ..Steps::default()
        };
        assert_eq!(order(20, &steps), 20);
        // 30 −30 = 0 after Resistance; +40 then −50: 0 (boost first). Reducing first would
        // leave 40.
        let steps = Steps {
            resistance: true,
            defender: vec![by(-50), by(40)],
            ..Steps::default()
        };
        assert_eq!(order(30, &steps), 0);
        // A set comes last: it wins over the changes.
        let steps = Steps {
            defender: vec![Amount::Set(60), by(-30), by(100)],
            ..Steps::default()
        };
        assert_eq!(order(30, &steps), 60);
    }

    #[test]
    fn prevention_comes_last_and_stops_all_of_it() {
        let steps = Steps {
            attacker: vec![by(30)],
            weakness: true,
            defender: vec![Amount::Set(200)],
            prevented: true,
            ..Steps::default()
        };
        assert_eq!(order(100, &steps), 0);
    }

    #[test]
    fn reductions_never_take_it_below_0() {
        let steps = Steps {
            attacker: vec![by(-100)],
            defender: vec![by(-100)],
            ..Steps::default()
        };
        assert_eq!(order(30, &steps), 0);
    }

    #[test]
    fn skipping_weakness_and_resistance_still_applies_step_5() {
        let rules = AttackRules {
            no_weakness_or_resistance: true,
            ..AttackRules::default()
        };
        let weak = Steps {
            weakness: true,
            defender: vec![by(-10)],
            ..Steps::default()
        };
        assert_eq!(order(70, &weak.under(&rules)), 60);
        let resisted = Steps {
            resistance: true,
            ..Steps::default()
        };
        assert_eq!(order(70, &resisted.under(&rules)), 70);
    }

    /// Through the engine: an attack's `damage` change with the modifiers in force.
    mod engine {
        use crate::cards::testing::*;
        use crate::engine::{Command, Session};
        use crate::game::action::ChangeKind;

        const MAKUHITA: &str = "MEG-72"; // Fighting; Corkscrew Punch {F}: 10
        const MEDITITE: &str = "SCR-77"; // Fighting; Beat {F}: 10
        const PIKACHU_EX: &str = "PRE-28"; // Weakness Fighting
        const MEWTWO: &str = "SCR-59"; // Resistance Fighting
        const BRAVE_BANGLE: &str = "WHT-80";
        const FIGHTING: &str = "MEE-14";

        /// Going second, `attacker` Active with {F} and `yours` attached against `defender`
        /// with `theirs` attached; each Stadium in `stadiums` played from your hand.
        fn duel(
            attacker: &str,
            yours: &[&str],
            defender: &str,
            theirs: &[&str],
            stadiums: &[&str],
        ) -> Session<'static> {
            let mut mine = vec![attacker, FIGHTING];
            mine.extend_from_slice(yours);
            mine.extend_from_slice(stadiums);
            let mut their_hand = vec![defender];
            their_hand.extend_from_slice(theirs);
            let s = facing_going_second(&mine, 0, &their_hand, 0);
            let mut on_yours = vec![FIGHTING];
            on_yours.extend_from_slice(yours);
            let s = with_on_active(&s, 0, &on_yours);
            let mut s = with_on_active(&s, 1, theirs);
            for stadium in stadiums {
                let card = in_hand(&s, stadium)[0];
                s.submit(Command::PlayCard { card }).unwrap();
            }
            s
        }

        /// The attack's damage to the opponent's Active, none when it writes no `damage`.
        fn damage_done(s: &mut Session) -> Option<u32> {
            let target = opponents_active(s);
            let changes = attack(s, 0);
            assert_checks(s);
            changes.into_iter().find_map(|c| match c {
                ChangeKind::Damage { pokemon, amount } if pokemon == target => Some(amount),
                _ => None,
            })
        }

        #[test]
        fn step_2_from_a_tool_comes_before_weakness() {
            assert_eq!(
                damage_done(&mut duel(MAKUHITA, &[], PIKACHU_EX, &[], &[])),
                Some(20)
            );
            // (10 + 30) × 2.
            let mut s = duel(MAKUHITA, &[BRAVE_BANGLE], PIKACHU_EX, &[], &[]);
            assert_eq!(damage_done(&mut s), Some(80));
        }

        #[test]
        fn step_5_from_a_stadium_comes_after_weakness() {
            // 10 × 2 − 10; with Brave Bangle (10 + 30) × 2 − 10.
            let mut s = duel(MAKUHITA, &[], PIKACHU_EX, &[], &[SOFT_STADIUM]);
            assert_eq!(damage_done(&mut s), Some(10));
            let mut s = duel(MAKUHITA, &[BRAVE_BANGLE], PIKACHU_EX, &[], &[SOFT_STADIUM]);
            assert_eq!(damage_done(&mut s), Some(70));
        }

        #[test]
        fn after_resistance_a_reduction_leaves_0_and_no_damage_counters() {
            // 10 − 30 for Resistance: 0, then − 10: still 0.
            let mut s = duel(MEDITITE, &[], MEWTWO, &[], &[SOFT_STADIUM]);
            assert_eq!(damage_done(&mut s), None);
            assert_eq!(s.state().players[1].active.as_ref().unwrap().counters, 0);
        }

        #[test]
        fn weakness_and_resistance_modifiers_change_steps_3_and_4() {
            // No Weakness: 10, not 20. No Resistance: 10, not 0.
            let mut s = duel(MAKUHITA, &[], PIKACHU_EX, &[], &[PLAIN_STADIUM]);
            assert_eq!(damage_done(&mut s), Some(10));
            let mut s = duel(MEDITITE, &[], MEWTWO, &[], &[PLAIN_STADIUM]);
            assert_eq!(damage_done(&mut s), Some(10));
        }

        /// As `duel`, with `bench` on the opponent's Bench.
        fn duel_with_bench(attacker: &str, defender: &str, bench: &[&str]) -> Session<'static> {
            let mut their_hand = vec![defender];
            their_hand.extend_from_slice(bench);
            let s = facing_going_second(&[attacker, FIGHTING], 0, &their_hand, bench.len());
            with_on_active(&s, 0, &[FIGHTING])
        }

        #[test]
        fn more_damage_to_the_opponents_active_is_not_more_to_a_benched_pokemon() {
            const FEZANDIPITI_EX: &str = "ASC-142"; // Cruel Arrow {C}{C}{C}: 100 to 1 of their Pokémon
            for on_active in [true, false] {
                let yours = [FEZANDIPITI_EX, FIGHTING, FIGHTING, FIGHTING, DAMAGE_ITEM];
                let s = facing_going_second(&yours, 0, &[PIKACHU_EX, PIKACHU_EX], 1);
                let mut s = with_on_active(&s, 0, &yours[1..4]);
                let card = in_hand(&s, DAMAGE_ITEM)[0];
                s.submit(Command::PlayCard { card }).unwrap();
                let (on, amount) = match on_active {
                    true => (opponents_active(&s), 130),
                    false => (benched(&s, 1)[0], 100),
                };
                let hit = ChangeKind::Damage { pokemon: on, amount };
                assert_eq!(attack_choosing(&mut s, 0, &[on]), [hit]);
            }
        }

        // "This attack's damage isn't affected by any effects on your opponent's Active
        // Pokémon" ignores every effect on that Pokémon, prevention included: Safeguard on the
        // Active doesn't stop Demolish (compendium 2095, TPCi Rules Team, 2025-01-16,
        // https://compendium.pokegym.net/ruling/2095/), nor does an earlier attack's +90 on it
        // count for G-Max Pulverization (compendium 1877, 2023-08-31). Effects from elsewhere
        // still apply (compendium 2214, 2025-09-25: Intimidating Fang is on the attacker).
        // Weakness and Resistance stay (compendium 874).

        #[test]
        fn an_attack_not_affected_by_effects_on_the_defending_pokemon_ignores_its_prevention() {
            // Pierce: 10 × 2, the Guard Test Tool or Shield Test Tool attached to it ignored.
            for tool in [GUARD_TOOL, SHIELD_TOOL] {
                let mut s = duel(PIERCING_POKEMON, &[], PIKACHU_EX, &[tool], &[]);
                assert_eq!(damage_done(&mut s), Some(20), "{tool}");
            }
            // Its own Ability protecting its side is an effect on it too.
            let mut s = duel_with_bench(PIERCING_POKEMON, SHELTERING_POKEMON, &[]);
            assert_eq!(damage_done(&mut s), Some(10));
            // Another attack is still prevented.
            let mut s = duel_with_bench(MAKUHITA, SHELTERING_POKEMON, &[]);
            assert_eq!(damage_done(&mut s), None);
        }

        #[test]
        fn an_attack_not_affected_by_effects_on_the_defending_pokemon_ignores_its_step_5() {
            // Sturdy's −30 on itself: Pierce does 10, Corkscrew Punch nothing.
            let mut s = duel_with_bench(PIERCING_POKEMON, STURDY_POKEMON, &[]);
            assert_eq!(damage_done(&mut s), Some(10));
            let mut s = duel_with_bench(MAKUHITA, STURDY_POKEMON, &[]);
            assert_eq!(damage_done(&mut s), None);
        }

        #[test]
        fn an_attack_not_affected_by_effects_on_the_defending_pokemon_keeps_those_from_elsewhere() {
            // A Benched Pokémon's Ability that protects its side prevents Pierce.
            let mut s = duel_with_bench(PIERCING_POKEMON, PIKACHU_EX, &[SHELTERING_POKEMON]);
            assert_eq!(damage_done(&mut s), None);
            // The Stadium's −10 is on no Pokémon: 10 × 2 − 10.
            let mut s = duel(PIERCING_POKEMON, &[], PIKACHU_EX, &[], &[SOFT_STADIUM]);
            assert_eq!(damage_done(&mut s), Some(10));
            // Weakness and Resistance stay as the attack's text says: 10 × 2, and 10 − 30.
            let mut s = duel(PIERCING_POKEMON, &[], PIKACHU_EX, &[], &[]);
            assert_eq!(damage_done(&mut s), Some(20));
            let mut s = duel(PIERCING_POKEMON, &[], MEWTWO, &[], &[]);
            assert_eq!(damage_done(&mut s), None);
        }

        #[test]
        fn prevention_on_the_defending_pokemon_comes_last() {
            for tool in [GUARD_TOOL, SHIELD_TOOL] {
                let mut s = duel(MAKUHITA, &[BRAVE_BANGLE], PIKACHU_EX, &[tool], &[]);
                assert_eq!(damage_done(&mut s), None, "{tool}");
                assert_eq!(s.state().players[1].active.as_ref().unwrap().counters, 0);
            }
        }
    }
}
