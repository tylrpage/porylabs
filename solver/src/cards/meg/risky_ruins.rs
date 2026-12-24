// Risky Ruins (MEG-127): "Whenever any player puts a Basic non-Darkness Pokémon onto their
// Bench during their turn, place 2 damage counters on that Pokémon."
// The "put onto a Bench" trigger (`docs/engine.md`, "Triggers"), either player's Bench, by any
// route, during that player's turn (owner, 2026-12-17). Rulings: any route counts, a search
// (Nest Ball, Buddy-Buddy Poffin) too (compendium 2233, Mega Evolution FAQ, 2025-09-25,
// https://compendium.pokegym.net/ruling/2233/); retreating to the Bench isn't putting it there
// (2329, TPCi Rules Team, 2026-04-09, https://compendium.pokegym.net/ruling/2329/); nor is
// devolving on the Bench (2328, same date, https://compendium.pokegym.net/ruling/2328/).

card! {
    name: "Risky Ruins",
    print: "MEG-127",
    review: Draft,
    stadium: [],
    whenever_put_onto_bench: (
        put_onto_bench(basic_pokemon().not_of_type(Darkness))
            .any_players()
            .during_their_turn(),
        damage_counters(2, on_that_pokemon()),
    ),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Outcome, Pause, Pick, Session};
    use crate::game::Id;
    use crate::game::action::{Action, ActionKind, Change, ChangeKind, Loc, Note, Zone};
    use crate::game::record::{Contents, Node};

    const RISKY_RUINS: &str = "MEG-127";
    const MAKUHITA: &str = "MEG-72"; // Basic Fighting, 80 HP
    const PAWNIARD: &str = "PR-SV-111"; // Basic Darkness, 70 HP
    const DREEPY: &str = "TWM-128"; // Basic Dragon, 70 HP
    const BUDEW: &str = "PRE-4"; // Basic Grass, 30 HP
    const POFFIN: &str = "TEF-144";
    const RIOLU: &str = "SCR-81"; // Basic Fighting, Retreat Cost 1
    const FIGHTING: &str = "MEE-14";

    fn deck() -> Contents {
        vec![
            (RISKY_RUINS.into(), 1),
            (MAKUHITA.into(), 8),
            (PAWNIARD.into(), 2),
            (DREEPY.into(), 2),
            (BUDEW.into(), 2),
            (POFFIN.into(), 2),
            (FIGHTING.into(), 42),
        ]
    }

    /// Going first, your turn 1 with `hand` (Makuhita Active), Risky Ruins played from it.
    fn ruins_in_play(hand: &[&str]) -> (Session<'static>, Id) {
        let mut h = vec![MAKUHITA, RISKY_RUINS];
        h.extend_from_slice(hand);
        h.resize(7, FIGHTING);
        let mut s = your_turn_1(deck(), &h, 0, &[FIGHTING; 6], FIGHTING);
        let ruins = in_hand(&s, RISKY_RUINS)[0];
        s.submit(Command::PlayCard { card: ruins }).unwrap();
        (s, ruins)
    }

    fn trigger(player: u8, card: Id) -> ActionKind {
        ActionKind::Trigger {
            player,
            card,
            affected: vec![],
        }
    }

    fn counters(pokemon: Id) -> Vec<ChangeKind> {
        vec![ChangeKind::Counters { pokemon, count: 2 }]
    }

    fn benched_counters(s: &Session, player: usize) -> Vec<u32> {
        s.state().players[player]
            .bench
            .iter()
            .map(|pk| pk.counters)
            .collect()
    }

    #[test]
    fn a_basic_non_darkness_pokemon_played_from_the_hand_gets_2_damage_counters() {
        let (mut s, ruins) = ruins_in_play(&[MAKUHITA]);
        let makuhita = in_hand(&s, MAKUHITA)[0];
        s.submit(Command::PlayBasic { card: makuhita }).unwrap();

        assert_eq!(s.pause(), &Pause::Commands(0));
        let node = s.record().nodes.last().unwrap();
        assert_eq!(node.action.kind, trigger(0, ruins));
        assert_eq!(last_changes(&s), counters(makuhita));
        assert_eq!(benched_counters(&s, 0), [2]);
        assert_checks(&s);
    }

    #[test]
    fn each_one_buddy_buddy_poffin_puts_onto_the_bench_gets_them() {
        let (mut s, ruins) = ruins_in_play(&[POFFIN]);
        let poffin = in_hand(&s, POFFIN)[0];
        s.submit(Command::PlayCard { card: poffin }).unwrap();
        s.answer(&[Pick::Print(DREEPY.into()), Pick::Print(BUDEW.into())])
            .unwrap();

        assert_eq!(s.pause(), &Pause::Commands(0));
        let bench: Vec<Id> = s.state().players[0].bench.iter().map(|pk| pk.stack[0]).collect();
        let nodes = &s.record().nodes;
        let last = nodes.len() - 1;
        for (i, &pokemon) in bench.iter().enumerate() {
            let node = &nodes[last - 1 + i];
            assert_eq!(node.action.kind, trigger(0, ruins));
            let changes: Vec<ChangeKind> = node.action.changes.iter().map(|c| c.kind.clone()).collect();
            assert_eq!(changes, counters(pokemon));
        }
        assert!(matches!(nodes[last - 2].action.kind, ActionKind::PlayCard { .. }));
        assert_eq!(benched_counters(&s, 0), [2, 2]);
        assert_checks(&s);
    }

    #[test]
    fn a_darkness_pokemon_does_not() {
        let (mut s, _) = ruins_in_play(&[PAWNIARD]);
        let pawniard = in_hand(&s, PAWNIARD)[0];
        s.submit(Command::PlayBasic { card: pawniard }).unwrap();

        assert_eq!(s.pause(), &Pause::Commands(0));
        let node = s.record().nodes.last().unwrap();
        assert_eq!(
            node.action.kind,
            ActionKind::PlayBasic {
                player: 0,
                card: pawniard
            }
        );
        assert_eq!(benched_counters(&s, 0), [0]);
    }

    #[test]
    fn the_opponents_pokemon_put_onto_their_bench_on_their_turn_gets_them() {
        let mut s = facing(&[MAKUHITA, RISKY_RUINS], 0, &[MAKUHITA, MAKUHITA], 0);
        let ruins = in_hand(&s, RISKY_RUINS)[0];
        s.submit(Command::PlayCard { card: ruins }).unwrap();
        s.submit(Command::EndTurn).unwrap();
        answer_only_choices(&mut s);
        s.call(Outcome::Cards(prints(&[MAKUHITA]))).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(1));

        let theirs = s.state().players[1].hand[0];
        s.submit(Command::PlayBasic { card: theirs }).unwrap();

        assert_eq!(s.pause(), &Pause::Commands(1));
        let node = s.record().nodes.last().unwrap();
        assert_eq!(node.action.kind, trigger(1, ruins));
        assert_eq!(last_changes(&s), counters(theirs));
        assert_eq!(benched_counters(&s, 1), [2]);
        assert_checks(&s);
    }

    #[test]
    fn a_pokemon_put_onto_a_players_bench_during_the_other_players_turn_does_not_get_them() {
        // No card puts a Pokémon onto the opponent's Bench yet: a stand-in action, written by
        // hand, puts one of yours and one of theirs onto each owner's Bench on your turn.
        let s = facing(&[MAKUHITA, RISKY_RUINS, MAKUHITA], 0, &[MAKUHITA, MAKUHITA], 0);
        let mut s = s;
        let ruins = in_hand(&s, RISKY_RUINS)[0];
        s.submit(Command::PlayCard { card: ruins }).unwrap();
        let mine = in_hand(&s, MAKUHITA)[0];
        let theirs = s.state().players[1].hand[0];
        let to_bench = |card| Change {
            kind: ChangeKind::Move {
                cards: vec![card],
                to: Loc {
                    zone: Zone::Bench,
                    player: None,
                },
            },
            note: Note::default(),
        };
        let mut record = s.record().clone();
        record.nodes.push(Node {
            set_up_from: None,
            starts_play: false,
            parent: None,
            label: None,
            called: false,
            action: std::sync::Arc::new(Action {
                kind: ActionKind::PlayBasic {
                    player: 0,
                    card: mine,
                },
                changes: vec![to_bench(mine), to_bench(theirs)],
                note: Note::default(),
            }),
        });
        let last = record.nodes.len() - 1;
        let mut s = Session::at(cards(), record, Some(last), s.passive(), 1).unwrap();
        answer_only_choices(&mut s);

        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(s.record().nodes.len(), last + 2);
        assert_eq!(s.record().nodes.last().unwrap().action.kind, trigger(0, ruins));
        assert_eq!(benched_counters(&s, 0), [2]);
        assert_eq!(benched_counters(&s, 1), [0]);
    }

    #[test]
    fn a_pokemon_retreated_to_the_bench_does_not_get_them() {
        // Retreating moves a Pokémon to the Bench; it isn't put onto it (compendium 2329).
        let hand = [
            RIOLU,
            RISKY_RUINS,
            MAKUHITA,
            FIGHTING,
            FIGHTING,
            FIGHTING,
            FIGHTING,
        ];
        let mut deck = deck();
        deck.push((RIOLU.into(), 1));
        let mut s = your_turn_1(deck, &hand, 0, &[FIGHTING; 6], FIGHTING);
        let ruins = in_hand(&s, RISKY_RUINS)[0];
        s.submit(Command::PlayCard { card: ruins }).unwrap();
        let makuhita = in_hand(&s, MAKUHITA)[0];
        s.submit(Command::PlayBasic { card: makuhita }).unwrap();
        let energy = in_hand(&s, FIGHTING)[0];
        let riolu = s.state().players[0].active.as_ref().unwrap().stack[0];
        s.submit(Command::AttachEnergy {
            card: energy,
            onto: riolu,
        })
        .unwrap();
        s.submit(Command::Retreat { to: makuhita }).unwrap();
        answer_only_choices(&mut s);

        assert_eq!(s.pause(), &Pause::Commands(0));
        assert!(matches!(
            s.record().nodes.last().unwrap().action.kind,
            ActionKind::Retreat { .. }
        ));
        assert_eq!(s.state().players[0].bench[0].stack[0], riolu);
        assert_eq!(benched_counters(&s, 0), [0]);
    }
}
