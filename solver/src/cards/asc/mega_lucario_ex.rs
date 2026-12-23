// Mega Lucario ex (ASC-113), Aura Jab {F}, 130: "Attach up to 3 Basic Fighting Energy cards from your
// discard pile to your Benched Pokémon in any way you like." In an attack "up to" may be 0 (TPCi Rules
// Team, 2025-09-25 and 2026-02-19, https://compendium.pokegym.net/ruling/2219/).
// Mega Brave {F}{F}, 270: "During your next turn, this Pokémon can't use Mega Brave." A lockout
// (`docs/engine.md`, "Lockouts"): it ends when the Pokémon moves to the Bench or evolves (rulebook:
// evolving or moving to the Bench ends the effects of attacks).

card! {
    name: "Mega Lucario ex",
    print: "ASC-113",
    review: Draft,
    attack "Aura Jab": attach(
        Discard,
        basic_energy().of_type(Fighting),
        up_to(3),
        in_any_way(benched_pokemon(Yours)),
    ),
    attack "Mega Brave": this_pokemon_cant_use_next_turn("Mega Brave"),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{ChoiceKind, Command, Locked, Outcome, Pause, Pick, Reason, Session};
    use crate::game::Id;
    use crate::game::record::Contents;

    const RIOLU: &str = "ASC-112";
    const MEGA_LUCARIO_EX: &str = "ASC-113";
    const MAKUHITA: &str = "MEG-72"; // Retreat Cost 2
    const SWITCH: &str = "MEG-130";
    const AIR_BALLOON: &str = "ASC-181";
    const FIGHTING: &str = "MEE-14";

    const AURA_JAB: u8 = 0;
    const MEGA_BRAVE: u8 = 1;

    fn deck() -> Contents {
        vec![
            (RIOLU.into(), 4),
            (MEGA_LUCARIO_EX.into(), 4),
            (MAKUHITA.into(), 4),
            (SWITCH.into(), 4),
            (AIR_BALLOON.into(), 4),
            (FIGHTING.into(), 40),
        ]
    }

    fn active(s: &Session) -> Id {
        s.state().players[0].active.as_ref().unwrap().stack[0]
    }

    fn benched(s: &Session) -> Id {
        s.state().players[0].bench[0].stack[0]
    }

    fn verdict(s: &Session, command: Command) -> Result<(), Reason> {
        s.legal_commands()
            .into_iter()
            .find(|(c, _)| *c == command)
            .map(|(_, v)| v)
            .expect("a generated command")
    }

    fn attach_fighting(s: &mut Session, onto: Id) {
        let card = in_hand(s, FIGHTING)[0];
        s.submit(Command::AttachEnergy { card, onto }).unwrap();
    }

    fn play(s: &mut Session, print: &str, pick: Id) {
        let card = in_hand(s, print)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        if let Pause::Choice(_) = s.pause() {
            s.answer(&[Pick::Card(pick)]).unwrap();
        }
        assert_eq!(s.pause(), &Pause::Commands(0));
    }

    /// Going first, Riolu Active and Makuhita on the Bench. Turn 1: {F} on Riolu. Turn 2:
    /// Riolu evolves into Mega Lucario ex, a second {F}, Mega Brave. At your turn 3's commands,
    /// Switch and Air Balloon in hand.
    fn after_mega_brave() -> Session<'static> {
        let hand = [
            RIOLU,
            MAKUHITA,
            MEGA_LUCARIO_EX,
            SWITCH,
            AIR_BALLOON,
            FIGHTING,
            FIGHTING,
        ];
        let mut s = your_turn_1(deck(), &hand, 1, &[FIGHTING; 6], FIGHTING);
        let lucario = active(&s);
        attach_fighting(&mut s, lucario);
        next_turn(&mut s, FIGHTING);
        let card = in_hand(&s, MEGA_LUCARIO_EX)[0];
        s.submit(Command::Evolve { card, onto: lucario }).unwrap();
        attach_fighting(&mut s, lucario);
        let changes = attack(&mut s, MEGA_BRAVE);
        // 270 damage and nothing else: the lockout writes no change.
        assert_eq!(changes.len(), 1, "{changes:?}");
        s.call(Outcome::Cards(prints(&[FIGHTING]))).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        s
    }

    #[test]
    fn during_your_next_turn_it_cant_use_mega_brave_but_aura_jab_isnt_locked() {
        let s = after_mega_brave();
        assert_eq!(
            s.lockouts(0).pokemon,
            [(active(&s), Locked::Attack("Mega Brave"))]
        );
        assert_eq!(
            verdict(&s, Command::Attack { attack: MEGA_BRAVE }),
            Err(Reason::AttackLockedOut)
        );
        assert_eq!(verdict(&s, Command::Attack { attack: AURA_JAB }), Ok(()));
        assert_checks(&s);
    }

    #[test]
    fn after_switching_out_and_retreating_back_it_can_use_mega_brave() {
        let mut s = after_mega_brave();
        let lucario = active(&s);
        let makuhita = benched(&s);
        play(&mut s, SWITCH, makuhita);
        assert_eq!(active(&s), makuhita);
        // Air Balloon on Makuhita: Retreat Cost {C}{C} less, so it retreats for free.
        play(&mut s, AIR_BALLOON, makuhita);
        s.submit(Command::Retreat { to: lucario }).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(active(&s), lucario);
        assert!(s.lockouts(0).pokemon.is_empty());
        assert_eq!(verdict(&s, Command::Attack { attack: MEGA_BRAVE }), Ok(()));
        assert_checks(&s);
    }

    /// Mega Lucario ex Active with {F}, and `bench`.
    fn ready(bench: &[&[&str]], discarded: &[&str]) -> (Session<'static>, Vec<Id>) {
        let (mut s, pile) = with_discard_pile(&[RIOLU, MEGA_LUCARIO_EX], bench, &[FIGHTING], discarded);
        let lucario = active(&s);
        attach_fighting(&mut s, lucario);
        (s, pile)
    }

    #[test]
    fn aura_jab_attaches_up_to_3_fighting_energy_to_the_bench_in_any_way() {
        let bench: [&[&str]; 2] = [&[RIOLU], &[MAKUHITA]];
        let (mut s, _) = ready(&bench, &[FIGHTING, "MEE-2", FIGHTING, FIGHTING, FIGHTING]);
        let on = crate::cards::testing::benched(&s, 0);
        s.submit(Command::Attack { attack: AURA_JAB }).unwrap();
        // The Fighting Energy are one option, listed as often as it can be taken.
        let (options, min, max) = asked(&s, ChoiceKind::Search);
        assert_eq!((options.len(), min, max), (3, 0, 3));
        pick(&mut s, &options);
        for onto in [1, 0, 1] {
            // Not the Active.
            assert_eq!(asked(&s, ChoiceKind::Benched), (on.clone(), 1, 1));
            pick(&mut s, &[on[onto]]);
        }
        assert_eq!(attached_to(&s, on[0]).len(), 1);
        assert_eq!(attached_to(&s, on[1]).len(), 2);
        assert_checks(&s);
    }

    #[test]
    fn aura_jab_may_attach_none() {
        let (mut s, pile) = ready(&[&[MAKUHITA]], &[FIGHTING]);
        s.submit(Command::Attack { attack: AURA_JAB }).unwrap();
        assert_eq!(asked(&s, ChoiceKind::Search), (pile, 0, 1));
        pick(&mut s, &[]);
        assert!(attached_to(&s, crate::cards::testing::benched(&s, 0)[0]).is_empty());
        assert_checks(&s);
    }

    #[test]
    fn with_no_benched_pokemon_or_no_fighting_energy_aura_jab_only_does_its_damage() {
        for (bench, discarded) in [(&[][..], FIGHTING), (&[&[MAKUHITA][..]][..], "MEE-2")] {
            let (mut s, _) = ready(bench, &[discarded]);
            assert_eq!(attack(&mut s, AURA_JAB).len(), 1);
            assert_checks(&s);
        }
    }
}
