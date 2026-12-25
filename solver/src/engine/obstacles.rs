//! What stands in the way of analysing a position, from the position alone (`docs/adding-plays.md`, "When
//! analysis is off"): what the player whose goals are asked can't be said to hold, the deck rules, and the
//! engine's own limits. A limit that a card in play nobody has read might change isn't known, so the card is
//! named instead. Which line of the record the position is on is never asked.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::card_data::{Card, Cards, HP_READS, MAX_ACE_SPECS, MAX_COPIES, mentions};
use crate::cards;
use crate::game::action::ActionKind;
use crate::game::queries::{bench_limit, tool_limit};
use crate::game::state::{Phase, Pokemon};
use crate::game::{Id, Player, Record, RecordError, fold};

use super::Session;
use super::continuous::hp;

/// One thing in the way of analysing a position.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Obstacle {
    pub what: ObstacleKind,
    /// Whose cards it is about.
    pub player: Player,
    /// The cards behind it that are on the table: never a Prize card or one in a deck.
    pub cards: Vec<Id>,
    /// The cards in play with a text nobody has read that might change the limit.
    pub might_change: Vec<Id>,
    /// Whether the position can't be analysed. If not, it is only said.
    pub stops: bool,
}

#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase", tag = "kind")]
#[ts(export)]
pub enum ObstacleKind {
    /// Cards in the hand nobody has named.
    HandNotKnown,
    /// No decklist, and no typed deck.
    DeckNotKnown,
    /// More cards of one name than a deck may have.
    TooManyCopies {
        name: String,
        count: u32,
        limit: u32,
    },
    TooManyAceSpecs {
        count: u32,
        limit: u32,
    },
    /// More Benched Pokémon than fit.
    BenchTooBig {
        count: u32,
        limit: u32,
    },
    /// More Pokémon Tools on a Pokémon than fit.
    TooManyTools {
        count: u32,
        limit: u32,
    },
    /// A Pokémon in play with as much damage as its HP, or more.
    NoHpLeft {
        hp: u32,
        damage: u32,
    },
    /// No Pokémon in play: the game is over.
    NoPokemon,
}

/// Everything in the way of analysing the position at `node` for `asker`'s goals, what stops it first. The table
/// is read as the record has it: the engine doesn't play on from it.
pub fn obstacles(
    cards: &Cards,
    record: &Record,
    node: Option<usize>,
    asker: Player,
) -> Result<Vec<Obstacle>, RecordError> {
    let table = |node| -> Result<Session, RecordError> {
        Ok(Session::on_table(
            cards,
            record.viewpoint,
            fold(record, node)?,
            asker,
        ))
    };
    let here = table(node)?;
    // The Knock Outs the game itself brought: due after its last action, before any changes by hand since.
    let mut actions = here.state.history.iter().rev();
    let last = actions.find(|step| !matches!(step.action.kind, ActionKind::ByHand));
    let due = match last {
        Some(step) if !matches!(step.action.kind, ActionKind::SetUp { .. }) => {
            table(Some(step.node))?.no_hp()
        }
        _ => Vec::new(),
    };
    Ok(here.obstacles(asker, &due))
}

impl Session<'_> {
    /// `due`: the Pokémon (by bottom card) the game left with no HP, which the engine Knocks Out next.
    fn obstacles(&self, asker: Player, due: &[Id]) -> Vec<Obstacle> {
        let mut out = self.not_known(asker);
        for player in [asker, 1 - asker] {
            out.extend(self.deck_rules_broken(player));
            out.extend(self.limits_broken(player, due));
        }
        out.sort_by_key(|one| !one.stops);
        out
    }

    /// What isn't known of the cards `asker` holds.
    fn not_known(&self, asker: Player) -> Vec<Obstacle> {
        let mut out = Vec::new();
        let hand = self.state.players[asker as usize].hand.iter().copied();
        let unnamed: Vec<Id> = hand.filter(|&id| self.state.print_of(id).is_none()).collect();
        if !unnamed.is_empty() {
            // The odds hold with such cards: they are weighed as cards nobody has seen.
            out.push(Obstacle {
                stops: false,
                ..stopping(ObstacleKind::HandNotKnown, asker, unnamed)
            });
        }
        let deck = &self.state.start_deck(asker);
        if deck.contents.as_ref().is_none_or(Vec::is_empty) {
            out.push(stopping(ObstacleKind::DeckNotKnown, asker, Vec::new()));
        }
        out
    }

    /// The deck rules (`Card::copies_are_limited`, `MAX_COPIES`, `MAX_ACE_SPECS`) `player`'s cards break: those
    /// of the deck the position's line started with, or where nobody knows it, their cards the position names.
    fn deck_rules_broken(&self, player: Player) -> Vec<Obstacle> {
        let state = &self.state;
        let deck = &self.state.start_deck(player);
        let named: Vec<(&str, u32)> = match &deck.contents {
            Some(list) => list.iter().map(|(print, n)| (print.as_str(), *n)).collect(),
            None => {
                let theirs = state.cards.values().filter(|c| c.owner == player);
                theirs.filter_map(|c| Some((c.card.as_deref()?, 1))).collect()
            }
        };
        let mut by_name: std::collections::BTreeMap<&str, u32> = Default::default();
        let mut ace_specs = 0;
        for (print, n) in named {
            let Some(card) = self.cards.of_print(print) else {
                continue;
            };
            if card.copies_are_limited() {
                *by_name.entry(&card.name).or_default() += n;
            }
            if card.ace_spec {
                ace_specs += n;
            }
        }
        let mut out: Vec<Obstacle> = Vec::new();
        for (name, count) in by_name.into_iter().filter(|(_, n)| *n > MAX_COPIES) {
            let kind = ObstacleKind::TooManyCopies {
                name: name.to_string(),
                count,
                limit: MAX_COPIES,
            };
            let cards = self.on_the_table(player, |card| card.name == name);
            out.push(stopping(kind, player, cards));
        }
        if ace_specs > MAX_ACE_SPECS {
            let kind = ObstacleKind::TooManyAceSpecs {
                count: ace_specs,
                limit: MAX_ACE_SPECS,
            };
            out.push(stopping(
                kind,
                player,
                self.on_the_table(player, |card| card.ace_spec),
            ));
        }
        out
    }

    /// `player`'s cards that `is` holds for, wherever the page can point at them.
    fn on_the_table(&self, player: Player, is: impl Fn(&Card) -> bool) -> Vec<Id> {
        let state = &self.state;
        let piles = state.players.iter().flat_map(|p| {
            let pokemon = p.active.iter().chain(&p.bench);
            let in_play = pokemon.flat_map(|pk| pk.stack.iter().chain(&pk.attached));
            in_play.chain(&p.hand).chain(&p.discard).chain(&p.lost_zone)
        });
        let all = piles.chain(&state.stadium).copied();
        all.filter(|id| state.cards.get(id).is_some_and(|c| c.owner == player))
            .filter(|&id| self.card(id).is_some_and(&is))
            .collect()
    }

    /// The engine's limits `player`'s side of the table is over.
    fn limits_broken(&self, player: Player, due: &[Id]) -> Vec<Obstacle> {
        let state = &self.state;
        let side = &state.players[player as usize];
        let mut out = Vec::new();
        // The limits of a number: over one an unread card might raise, the engine plays on as it stands.
        let mut over = |kind, cards, might_change: Vec<Id>| {
            out.push(Obstacle {
                stops: might_change.is_empty(),
                might_change,
                ..stopping(kind, player, cards)
            });
        };
        let limit = bench_limit(state, player);
        if side.bench.len() > limit {
            let kind = ObstacleKind::BenchTooBig {
                count: side.bench.len() as u32,
                limit: limit as u32,
            };
            let benched = side.bench.iter().map(|pk| pk.stack[0]).collect();
            over(kind, benched, self.unread_in_play(raises_bench));
        }
        let pokemon = || side.active.iter().chain(&side.bench);
        for pk in pokemon() {
            let is_tool = |id: &Id| self.card(*id).is_some_and(Card::is_tool);
            let tools = pk.attached.iter().filter(|id| is_tool(id)).count();
            let limit = tool_limit(state, pk.stack[0]);
            if tools > limit {
                let kind = ObstacleKind::TooManyTools {
                    count: tools as u32,
                    limit: limit as u32,
                };
                over(kind, vec![pk.stack[0]], self.unread_in_play(raises_tools));
            }
        }
        if state.phase == Phase::Play && pokemon().next().is_none() {
            out.push(stopping(ObstacleKind::NoPokemon, player, Vec::new()));
        }
        out.extend(pokemon().filter_map(|pk| self.no_hp_left(player, pk, due)));
        out
    }

    /// The Pokémon in play with no HP left, by bottom card.
    fn no_hp(&self) -> Vec<Id> {
        let players = self.state.players.iter();
        let pokemon = players.flat_map(|p| p.active.iter().chain(&p.bench));
        let out = pokemon.filter(|pk| hp(self, pk.stack[0]).is_some_and(|hp| pk.counters * 10 >= hp));
        out.map(|pk| pk.stack[0]).collect()
    }

    /// Whether the Pokémon has no HP left, which the engine never waits at: it Knocks it Out first. When the
    /// game brought that (`due`), it is what happens next, so it is only said, and only when an unread card might
    /// change the HP. Else the engine can't hold the table asked about, whatever that card does: it stops.
    fn no_hp_left(&self, player: Player, pk: &Pokemon, due: &[Id]) -> Option<Obstacle> {
        let hp = hp(self, pk.stack[0])?;
        let damage = pk.counters * 10;
        if damage < hp {
            return None;
        }
        let stops = !due.contains(&pk.stack[0]);
        let might_change = self.unread_in_play(changes_hp);
        if !stops && might_change.is_empty() {
            return None;
        }
        Some(Obstacle {
            stops,
            might_change,
            ..stopping(ObstacleKind::NoHpLeft { hp, damage }, player, vec![pk.stack[0]])
        })
    }

    /// The cards in play, on either side, with a text the engine doesn't apply that `is` holds for (in
    /// lowercase): the whole text of a card with no card file, or a part its card file leaves out.
    fn unread_in_play(&self, is: impl Fn(&str) -> bool) -> Vec<Id> {
        let state = &self.state;
        let pokemon = state.players.iter().flat_map(|p| p.active.iter().chain(&p.bench));
        let on_them = pokemon.flat_map(|pk| pk.stack.last().into_iter().chain(&pk.attached));
        let in_play = on_them.chain(&state.stadium).copied();
        in_play
            .filter(|&id| self.card(id).is_some_and(|card| is(&unread_text(card))))
            .collect()
    }
}

fn stopping(what: ObstacleKind, player: Player, cards: Vec<Id>) -> Obstacle {
    Obstacle {
        what,
        player,
        cards,
        might_change: Vec::new(),
        stops: true,
    }
}

// What a text (in lowercase) might change. `the_texts_that_change_a_limit_are_the_ones_known` reads them on every
// card, so a wording they miss fails there.

fn raises_bench(text: &str) -> bool {
    text.contains("have up to") && text.contains("bench")
}

fn raises_tools(text: &str) -> bool {
    text.contains("have up to") && text.contains("tool")
}

fn changes_hp(text: &str) -> bool {
    /// Besides `HP_READS`, which the importer reads Knock Outs by: "has full HP and would be Knocked Out" changes
    /// those, and no HP.
    const ONLY_READ: [&str; 3] = ["full hp", "least hp", "'s hp"];
    mentions(text, " hp", &[HP_READS, &ONLY_READ].concat())
}

/// The card's text the engine doesn't apply, in lowercase.
fn unread_text(card: &Card) -> String {
    if cards::of(&card.id).is_none() {
        return card.all_text().to_string();
    }
    let parts = cards::support::parts(card);
    let left_out = parts.iter().filter(|part| !part.applied);
    let texts: Vec<String> = left_out.map(|part| card.effect_text(part.name)).collect();
    texts.join(" ").to_lowercase()
}

#[cfg(test)]
mod tests {
    //! Record → what is in the way. Expected values are the rulebook's (a deck has at most 4 cards of one name
    //! but Basic Energy, a Bench 5 Pokémon, a Pokémon one Tool) and the cards' texts'.
    use super::*;
    use crate::cards::testing;
    use crate::game::record::{BLANK, Contents};
    use crate::game::{
        ChangeKind, Placed, Zone, add_by_hand, new_board, place_cards, placed_cards, type_deck,
    };

    const RIOLU: &str = "MEG-76"; // 80 HP
    const ABRA: &str = "MEG-54";
    const FIGHTING: &str = "MEE-14";
    // Copies of real texts under a name no card file will ever have, so what reads them stays unread.
    /// Area Zero Underdepths'.
    const ROOMY_STADIUM: &str = "TEST-ROOMY";
    /// Rotom ex's.
    const TOOLED_POKEMON: &str = "TEST-TOOLED";
    /// Lively Stadium's.
    const HARDY_STADIUM: &str = "TEST-HARDY";
    const UNREAD: &str = r#"{"cards": [
        {"kind": "trainer", "trainer": "Stadium", "name": "Roomy Test Stadium", "id": "TEST-ROOMY",
         "prints": ["TEST-ROOMY"], "rules": ["Each player who has any Tera Pokémon in play can have up to 8 Pokémon on their Bench."]},
        {"kind": "trainer", "trainer": "Stadium", "name": "Hardy Test Stadium", "id": "TEST-HARDY",
         "prints": ["TEST-HARDY"], "rules": ["Each Basic Pokémon in play (both yours and your opponent's) gets +30 HP."]},
        {"kind": "pokemon", "stage": "Basic", "name": "Tooled Test Pokémon", "id": "TEST-TOOLED", "hp": 90,
         "prints": ["TEST-TOOLED"], "abilities": [{"name": "Test Tools",
         "text": "Each of your Pokémon that has \"Rotom\" in its name may have up to 2 Pokémon Tool cards attached."}]}
    ]}"#;
    const RESCUE_BOARD: &str = "PRE-126";
    const PRIME_CATCHER: &str = "TEF-157"; // ACE SPEC
    const HEROS_CAPE: &str = "TEF-152"; // ACE SPEC

    fn cards() -> &'static Cards {
        let extra = Cards::from_json(UNREAD).unwrap();
        let all = testing::cards().iter().chain(extra.iter()).cloned().collect();
        Box::leak(Box::new(Cards::new(all)))
    }

    fn board(deck: &[(&str, u32)]) -> Record {
        let deck: Contents = deck.iter().map(|&(print, n)| (print.into(), n)).collect();
        let game = Session::new_game_from_your_view(cards(), deck, 1);
        new_board(game.record(), 0).unwrap()
    }

    /// A board with no decklist, with these cards placed besides your Active Riolu (number 100).
    fn with(more: &[(Id, Player, &str, Zone)]) -> Record {
        placing(&board(&[]), more)
    }

    fn placing(record: &Record, more: &[(Id, Player, &str, Zone)]) -> Record {
        let mut placed = placed_cards(record, 0).unwrap();
        let active = [(100, 0, RIOLU, Zone::Active)];
        let all = active.iter().chain(more);
        placed.extend(all.map(|&(id, player, card, to)| Placed::new(id, player, Some(card.into()), to)));
        place_cards(record, 0, placed).unwrap()
    }

    fn found(record: &Record) -> Vec<Obstacle> {
        obstacles(cards(), record, Some(record.nodes.len() - 1), 0).unwrap()
    }

    fn benched(n: Id, player: Player) -> Vec<(Id, Player, &'static str, Zone)> {
        // Four of each name at most.
        let names = [RIOLU, ABRA, "ASC-16", "MEG-72"];
        (0..n)
            .map(|i| (200 + i, player, names[i as usize % 4], Zone::Bench))
            .collect()
    }

    fn damaged(record: &Record, count: u32) -> Record {
        add_by_hand(
            record,
            Some(0),
            vec![ChangeKind::Counters { pokemon: 100, count }],
        )
        .unwrap()
    }

    #[test]
    fn a_board_within_the_rules_has_nothing_in_the_way() {
        assert_eq!(found(&with(&benched(5, 0))), []);
        assert_eq!(found(&with(&benched(5, 1))), []);
    }

    #[test]
    fn an_unnamed_card_in_your_hand_is_said_and_one_in_theirs_is_not() {
        let record = board(&[(RIOLU, 4), (FIGHTING, 56)]);
        let mut placed = placed_cards(&record, 0).unwrap();
        placed.push(Placed::new(100, 0, Some(RIOLU.into()), Zone::Active));
        placed.push(Placed::new(101, 0, None, Zone::Hand));
        placed.push(Placed::new(102, 1, None, Zone::Hand));
        let record = place_cards(&record, 0, placed).unwrap();
        let hand = Obstacle {
            stops: false,
            ..stopping(ObstacleKind::HandNotKnown, 0, vec![101])
        };
        assert_eq!(found(&record), [hand]);
    }

    #[test]
    fn a_deck_nobody_gave_stops_it_and_a_typed_one_does_not() {
        let game = Session::new_game_from_your_view(cards(), vec![(RIOLU.into(), 60)], 1);
        let of_the_opponent = obstacles(cards(), game.record(), None, 1).unwrap();
        assert_eq!(
            of_the_opponent[0],
            stopping(ObstacleKind::DeckNotKnown, 1, vec![])
        );
        assert_eq!(found(&with(&[])), []);
    }

    #[test]
    fn five_of_one_name_are_too_many_but_not_five_basic_energy_or_blank_cards() {
        let copies = |count| ObstacleKind::TooManyCopies {
            name: "Riolu".into(),
            count,
            limit: 4,
        };
        // Another print of the same name counts. Four in the deck, one on the board.
        let typed = |n| {
            type_deck(
                &with(&[]),
                0,
                vec![("ASC-112".into(), n), (FIGHTING.into(), 9)],
                Some(40),
            )
            .unwrap()
        };
        assert_eq!(found(&typed(3)), []);
        assert_eq!(found(&typed(4)), [stopping(copies(5), 0, vec![100])]);
        let blanks = fold(&typed(3), Some(0))
            .unwrap()
            .start_deck(0)
            .contents
            .clone()
            .unwrap();
        assert!(blanks.iter().any(|(print, n)| print == BLANK && *n > 4));
        // The opponent's, from the cards the position names.
        let theirs: Vec<_> = (0..5).map(|i| (300 + i, 1, ABRA, Zone::Discard)).collect();
        let kind = ObstacleKind::TooManyCopies {
            name: "Abra".into(),
            count: 5,
            limit: 4,
        };
        assert_eq!(found(&with(&theirs)), [stopping(kind, 1, (300..305).collect())]);
    }

    #[test]
    fn two_ace_specs_are_too_many() {
        let record = with(&[
            (101, 0, PRIME_CATCHER, Zone::Hand),
            (102, 0, HEROS_CAPE, Zone::Discard),
        ]);
        let kind = ObstacleKind::TooManyAceSpecs { count: 2, limit: 1 };
        assert_eq!(found(&record), [stopping(kind, 0, vec![101, 102])]);
    }

    #[test]
    fn a_sixth_benched_pokemon_is_too_many_unless_a_card_in_play_could_allow_it() {
        let too_big = ObstacleKind::BenchTooBig { count: 6, limit: 5 };
        for player in [0, 1] {
            let bench = benched(6, player);
            let cards = (200..206).collect::<Vec<_>>();
            let stops = stopping(too_big.clone(), player, cards);
            assert_eq!(
                found(&with(&bench)),
                std::slice::from_ref(&stops),
                "player {player}"
            );
            // A Stadium that says nothing of the Bench changes nothing.
            let mut other = bench.clone();
            other.push((400, 0, HARDY_STADIUM, Zone::Stadium));
            assert_eq!(
                found(&with(&other)),
                std::slice::from_ref(&stops),
                "player {player}"
            );
            let mut allowed = bench;
            allowed.push((400, 0, ROOMY_STADIUM, Zone::Stadium));
            let named = Obstacle {
                stops: false,
                might_change: vec![400],
                ..stops
            };
            assert_eq!(found(&with(&allowed)), [named], "player {player}");
        }
    }

    #[test]
    fn a_second_tool_is_too_many_unless_a_card_in_play_could_allow_it() {
        let on = 100;
        let tools = [
            (101, 0, RESCUE_BOARD, Zone::Attached { on }),
            (102, 0, "ASC-181", Zone::Attached { on }),
        ];
        assert!(cards().of_print("ASC-181").unwrap().is_tool());
        assert_eq!(found(&with(&tools[..1])), []);
        let kind = ObstacleKind::TooManyTools { count: 2, limit: 1 };
        let stops = stopping(kind, 0, vec![100]);
        assert_eq!(found(&with(&tools)), std::slice::from_ref(&stops));
        let rotom = [tools[0], tools[1], (200, 0, TOOLED_POKEMON, Zone::Bench)];
        let named = Obstacle {
            stops: false,
            might_change: vec![200],
            ..stops
        };
        assert_eq!(found(&with(&rotom)), [named]);
    }

    #[test]
    fn a_pokemon_with_no_hp_left_stops_it_naming_a_card_that_might_give_it_more() {
        assert_eq!(found(&damaged(&with(&[]), 7)), []);
        let none_left = stopping(ObstacleKind::NoHpLeft { hp: 80, damage: 80 }, 0, vec![100]);
        assert_eq!(found(&damaged(&with(&[]), 8)), std::slice::from_ref(&none_left));
        let hardy = damaged(&with(&[(400, 1, HARDY_STADIUM, Zone::Stadium)]), 8);
        let named = Obstacle {
            might_change: vec![400],
            ..none_left
        };
        assert_eq!(found(&hardy), [named]);
    }

    /// Hero's Cape has a card file: "The Pokémon this card is attached to gets +100 HP."
    #[test]
    fn hp_is_the_engines_with_what_a_card_file_gives() {
        assert!(cards::of(HEROS_CAPE).is_some());
        let record = with(&[(101, 0, HEROS_CAPE, Zone::Attached { on: 100 })]);
        assert_eq!(found(&damaged(&record, 17)), []);
        let kind = ObstacleKind::NoHpLeft { hp: 180, damage: 180 };
        assert_eq!(found(&damaged(&record, 18)), [stopping(kind, 0, vec![100])]);
    }

    #[test]
    fn a_side_with_no_pokemon_has_lost() {
        let mut record = with(&[]);
        let active = crate::game::Taken::Pokemon { card: 100 };
        record = crate::game::move_by_hand(&record, Some(0), &active, Zone::Discard).unwrap();
        assert_eq!(found(&record), [stopping(ObstacleKind::NoPokemon, 0, vec![])]);
    }

    /// A Knock Out due after an attack is the game's own, and stays so after a change by hand to something else.
    #[test]
    fn a_knock_out_the_game_brought_is_not_in_the_way() {
        let json = include_str!("../../tests/fixtures/engine-knock-out.json");
        let game = Record::from_json(json).unwrap();
        let attack = |n: &usize| matches!(game.nodes[*n].action.kind, ActionKind::Attack { .. });
        let node = (0..game.nodes.len()).rev().find(attack).unwrap();
        let state = fold(&game, Some(node)).unwrap();
        let out = state.players[1].active.as_ref().unwrap().stack[0];
        let mine = state.players[0].active.as_ref().unwrap().stack[0];
        let at = |record: &Record, node| obstacles(cards(), record, Some(node), 0).unwrap();
        assert_eq!(at(&game, node), []);
        let on = |pokemon, count| {
            let change = vec![ChangeKind::Counters { pokemon, count }];
            add_by_hand(&game, Some(node), change).unwrap()
        };
        assert_eq!(at(&on(mine, 1), game.nodes.len()), []);
        // One of yours left with none by hand is.
        let found = at(&on(mine, 99), game.nodes.len());
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].stops && found[0].cards == [mine] && mine != out);
    }

    /// Every Standard card, so a new set's wording is noticed. HP is changed by "gets +30 HP"; a number of Benched
    /// Pokémon or Tools by "can have" or "may have".
    #[test]
    fn the_texts_that_change_a_limit_are_the_ones_known() {
        let (mut wrong, mut bench, mut tools) = (Vec::new(), Vec::new(), Vec::new());
        for card in testing::real_cards().iter() {
            let text = card.all_text();
            let words: Vec<&str> = text.split([' ', '.', ',']).collect();
            let gets = words
                .windows(3)
                .any(|w| w[0].starts_with("get") && w[1].starts_with(['+', '-']) && w[2] == "hp");
            if changes_hp(text) != gets {
                wrong.push(format!("{} {}: HP: {text}", card.id, card.name));
            }
            let says = |phrases: &[&str]| phrases.iter().any(|phrase| text.contains(phrase));
            let number = says(&["can have", "may have", "can't have"]);
            // "you may have your opponent reveal their hand"
            if number && !text.contains("may have your opponent") {
                if text.contains("bench") {
                    bench.push((card.name.as_str(), raises_bench(text)));
                }
                if text.contains("pokémon tool") {
                    tools.push((card.name.as_str(), raises_tools(text)));
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
        assert_eq!(bench, [("Area Zero Underdepths", true)]);
        assert_eq!(tools, [("Rotom ex", true)]);
    }
}
