//! The holes list as a file (ADR 0009, pillar 8, "The holes list"): `holes.md` beside
//! `holes.rs`, a folding tree by DSL word as card files write it (the `card!` keys and every
//! `pub fn` of `cards/dsl.rs`), then every zone and every rule of the game that moves cards
//! without a play. Each row is a value of the word's fields with its sort, worked out by the
//! sorting functions of `holes.rs` from the value the word builds. The test writes the file and
//! fails when it was stale, or when a public word of the DSL has no row.

use std::collections::BTreeSet;
use std::fmt::Write;
use std::path::PathBuf;

use super as h;
use super::{As, Named, Sort};
use crate::cards::dsl::*;
use crate::cards::{CardEffect, EnergyEffect, PokemonEffect};
use crate::engine::{Effect, Prizes};
use crate::game::action::{ConditionKind, Zone};

/// The groups of the list, in order.
const GROUPS: [(&str, &str); 8] = [
    (
        "The card (<code>card!</code>)",
        "The keys of a card file: what kind of play each part of the card is.",
    ),
    (
        "Scripts and Abilities",
        "The shape of a script or an Ability: its conditions, costs, steps, limits and triggers.",
    ),
    ("Moves of cards", "The effects that move cards, or would."),
    (
        "Amounts",
        "How many cards a step takes, or what an amount counts.",
    ),
    (
        "Conditions",
        "What a `provided`, a `when`, an `instead` or a continuous effect's `.when` checks.",
    ),
    ("Filters", "Which cards a step takes or a piece counts."),
    (
        "Damage, Special Conditions and the next turn",
        "What an attack or an effect does to Pokémon rather than to where cards are.",
    ),
    (
        "Continuous effects",
        "Modifiers and restrictions of a card in play, or of a play \"during this turn\".",
    ),
];

struct Word {
    name: &'static str,
    group: usize,
    /// Each value of the word's fields, by its label, and its sort.
    rows: Vec<(String, Sort)>,
}

fn word(name: &'static str, group: usize, rows: Vec<(String, Sort)>) -> Word {
    Word { name, group, rows }
}

/// One row with no label: the word has one value.
fn one(sort: Sort) -> Vec<(String, Sort)> {
    vec![(String::new(), sort)]
}

fn rows<'a>(it: impl IntoIterator<Item = (&'a str, Sort)>) -> Vec<(String, Sort)> {
    it.into_iter().map(|(l, s)| (l.to_string(), s)).collect()
}

fn effect(e: Effect) -> Sort {
    h::effect(&e)
}

/// The zones a card file writes (`dsl.rs` exports these).
const DSL_ZONES: [(&str, Zone); 4] = [
    ("Hand", Zone::Hand),
    ("Deck", Zone::Deck),
    ("Discard", Zone::Discard),
    ("Bench", Zone::Bench),
];

/// Every zone of the engine.
fn every_zone() -> Vec<(&'static str, Zone)> {
    let all = [
        ("Hand", Zone::Hand),
        ("Deck", Zone::Deck),
        ("DeckTop", Zone::DeckTop),
        ("DeckBottom", Zone::DeckBottom),
        ("Active", Zone::Active),
        ("Bench", Zone::Bench),
        ("Discard", Zone::Discard),
        ("Prizes", Zone::Prizes),
        ("LostZone", Zone::LostZone),
        ("Stadium", Zone::Stadium),
        ("Pending", Zone::Pending),
        ("Stack", Zone::Stack { on: 0 }),
        ("Attached", Zone::Attached { on: 0 }),
    ];
    // Each variant once: a new zone fails to compile here until it is listed above.
    for (_, z) in &all {
        match z {
            Zone::Hand
            | Zone::Deck
            | Zone::DeckTop
            | Zone::DeckBottom
            | Zone::Active
            | Zone::Bench
            | Zone::Discard
            | Zone::Prizes
            | Zone::LostZone
            | Zone::Stadium
            | Zone::Pending
            | Zone::Stack { .. }
            | Zone::Attached { .. } => {}
        }
    }
    all.to_vec()
}

const CONDITION_KINDS: [(&str, ConditionKind); 5] = [
    ("Asleep", ConditionKind::Asleep),
    ("Confused", ConditionKind::Confused),
    ("Paralyzed", ConditionKind::Paralyzed),
    ("Poisoned", ConditionKind::Poisoned),
    ("Burned", ConditionKind::Burned),
];

const TYPES: [(&str, Type); 10] = [
    ("Grass", Grass),
    ("Fire", Fire),
    ("Water", Water),
    ("Lightning", Lightning),
    ("Psychic", Psychic),
    ("Fighting", Fighting),
    ("Darkness", Darkness),
    ("Metal", Metal),
    ("Dragon", Dragon),
    ("Colorless", Colorless),
];

/// Every pair of zones a card file writes, with the effect's sort for each.
fn zone_pairs(make: impl Fn(Zone, Zone) -> Effect) -> Vec<(String, Sort)> {
    let mut out = Vec::new();
    for (f, from) in DSL_ZONES {
        for (t, to) in DSL_ZONES {
            out.push((format!("`{f}` to `{t}`"), h::effect(&make(from, to))));
        }
    }
    out
}

/// The continuous effects a card file builds, one of each kind.
fn continuous_kinds() -> Vec<(&'static str, ContinuousEffect)> {
    vec![
        ("attack_cost", attack_cost(more(&[Colorless]))),
        ("retreat_cost", retreat_cost(less(&[Colorless]))),
        ("damage_done", damage_done(30)),
        ("damage_taken", damage_taken(-30)),
        ("prevent_damage_from_attacks", prevent_damage_from_attacks()),
        (
            "prevent_all_damage_from_attacks",
            prevent_all_damage_from_attacks(),
        ),
        ("prevent_effects_of_attacks", prevent_effects_of_attacks()),
        ("attack_twice", attack_twice()),
        ("hp", hp(30)),
        ("weakness", weakness(None)),
        ("resistance", resistance(None)),
        ("prize_cards", prize_cards(1)),
        ("no_abilities", no_abilities()),
        ("no_abilities_except", no_abilities_except("X")),
        ("no_knock_out_itself_abilities", no_knock_out_itself_abilities()),
        ("cant_play_ace_spec", cant_play_ace_spec()),
        ("no_special_conditions", no_special_conditions()),
    ]
}

fn first_of(sorts: Vec<Sort>) -> Sort {
    sorts[0]
}

fn rules_of(script: Script) -> Sort {
    first_of(h::attack_rules(&script.rules))
}

/// The sort of a field of a continuous effect, by `continuous_fields`: the last it gives.
fn continuous_field(effect: ContinuousEffect) -> Sort {
    let mut out = Vec::new();
    h::continuous_fields(&effect, &mut out);
    *out.last().unwrap()
}

/// Every public word of the DSL, by group.
fn words() -> Vec<Word> {
    let card = 0;
    let scripts = 1;
    let moves = 2;
    let amounts = 3;
    let conditions = 4;
    let filters = 5;
    let damage = 6;
    let cont = 7;
    let pokemon_effect = || {
        CardEffect::Pokemon(PokemonEffect {
            ability: None,
            attacks: Vec::new(),
        })
    };
    let mut out = vec![
        // ---- the card ----
        word("name", card, one(IDENTITY)),
        word("print", card, one(IDENTITY)),
        word("review", card, one(IDENTITY)),
        word(
            "item",
            card,
            one(h::card_effect(&CardEffect::Item(Script::default()))),
        ),
        word(
            "supporter",
            card,
            one(h::card_effect(&CardEffect::Supporter(Script::default()))),
        ),
        word("ability", card, one(h::card_effect(&pokemon_effect()))),
        word("attack", card, one(h::ATTACK)),
        word("continuous", card, one(h::CONTINUOUS)),
        word(
            "energy",
            card,
            one(h::card_effect(&CardEffect::Energy(EnergyEffect::from(provides(
                Colorless,
            ))))),
        ),
        word("when_attached_from_hand", card, {
            let mut out = Vec::new();
            h::attach_trigger(&AttachTrigger::from(draw(1)), &mut out);
            one(out[0])
        }),
        word(
            "when_damaged_by_an_attack",
            card,
            one(h::damaged_trigger(&DamagedTrigger::from(draw(1)))),
        ),
        word("tool", card, one(h::card_effect(&CardEffect::Tool))),
        word("stadium", card, one(h::card_effect(&CardEffect::Stadium))),
        word("once_during_each_players_turn", card, one(h::STADIUM_USE)),
        word("onto", card, {
            let mut out = Vec::new();
            h::attach_trigger(&onto(pokemon(), draw(1)), &mut out);
            one(out[0])
        }),
        word(
            "whenever_put_onto_bench",
            card,
            one(h::bench_trigger(&BenchTrigger::from((
                put_onto_bench(pokemon()),
                draw(1),
            )))),
        ),
        word(
            "put_onto_bench",
            card,
            one(h::bench_trigger(&BenchTrigger::from((
                put_onto_bench(pokemon()),
                draw(1),
            )))),
        ),
        word(
            "any_players",
            card,
            one(h::bench_trigger(&BenchTrigger::from((
                put_onto_bench(pokemon()).any_players(),
                draw(1),
            )))),
        ),
        word(
            "during_their_turn",
            card,
            one(h::bench_trigger(&BenchTrigger::from((
                put_onto_bench(pokemon()).during_their_turn(),
                draw(1),
            )))),
        ),
        word(
            "if_holder",
            card,
            one(h::damaged_trigger(&if_holder(pokemon(), draw(1)))),
        ),
        // ---- scripts and Abilities ----
        word("then", scripts, rows([("on an effect or a script", h::STEPS)])),
        word("only_if", scripts, one(h::COST)),
        word("provided", scripts, one(h::PROVIDED)),
        word(
            "usable_on_your_first_turn_going_first",
            scripts,
            one(h::FIRST_TURN),
        ),
        word(
            "once_per_turn",
            scripts,
            rows([("once a turn", h::ONCE), ("an Ability without it", h::ACTIVATED)]),
        ),
        word(
            "when_played_from_hand_to_bench",
            scripts,
            one(h::trigger(
                &once_per_turn(draw(1))
                    .when_played_from_hand_to_bench()
                    .trigger
                    .unwrap(),
            )),
        ),
        word(
            "when_played_from_hand_to_evolve",
            scripts,
            one(h::trigger(&Trigger::PlayedFromHandToEvolve)),
        ),
        word("may", scripts, one(h::MAY)),
        word("only_one_per_turn_named", scripts, one(h::NAMED_LIMIT)),
        word("knocks_out_itself", scripts, one(h::KNOCKS_OUT_ITSELF)),
        word("choose_one", scripts, one(effect(choose_one([draw(1), draw(2)])))),
        word("flip_a_coin", scripts, one(effect(flip_a_coin()))),
        word("if_heads", scripts, one(effect(flip_a_coin().if_heads(draw(1))))),
        word(
            "when",
            scripts,
            rows([
                (
                    "`when(condition, effect)`, the effect read or a hole",
                    effect(when(drew_any(), draw(1))),
                ),
                (
                    "`when(condition, effect)`, the effect nothing the map needs",
                    effect(when(put_any_in_deck(), opponent_draws(3))),
                ),
                (
                    "`.when(condition)` on a continuous effect",
                    continuous_field(attack_twice().when(stadium_in_play("X"))),
                ),
                (
                    "`.when(filter)` on what an Energy provides",
                    h::provides(&provides(Fighting).when(basic_pokemon())),
                ),
            ]),
        ),
        word(
            "does_nothing_unless",
            scripts,
            one(rules_of(does_nothing_unless(drew_any()))),
        ),
        word(
            "not_affected_by_weakness_or_resistance",
            scripts,
            one(rules_of(not_affected_by_weakness_or_resistance())),
        ),
        word(
            "not_affected_by_effects_on_opponents_active",
            scripts,
            one(rules_of(not_affected_by_effects_on_opponents_active())),
        ),
        // ---- moves of cards ----
        word("discard", moves, {
            every_zone()
                .into_iter()
                .map(|(l, z)| (format!("from `{l}`"), effect(discard(z, 1))))
                .collect()
        }),
        word("discard_your_hand", moves, one(effect(discard_your_hand()))),
        word(
            "search",
            moves,
            zone_pairs(|from, to| search(from, any_card(), up_to(1), to)),
        ),
        word("reveal", moves, one(h::REVEAL)),
        word("of", moves, one(first_of(h::filter(&pokemon())))),
        word("of_active", moves, one(h::ACTIVE_NEED)),
        word("switch_active", moves, one(effect(switch_active()))),
        word(
            "switch_in_opponents_benched",
            moves,
            one(effect(switch_in_opponents_benched())),
        ),
        word(
            "evolve_skipping_stage_1",
            moves,
            one(effect(evolve_skipping_stage_1())),
        ),
        word(
            "discard_tools_in_play",
            moves,
            one(effect(discard_tools_in_play(up_to(2)))),
        ),
        word("shuffle_deck", moves, one(effect(shuffle_deck()))),
        word(
            "shuffle_hand_into_deck",
            moves,
            one(effect(shuffle_hand_into_deck())),
        ),
        word("draw", moves, one(effect(draw(2)))),
        word(
            "instead",
            moves,
            one(effect(draw(6).instead(8, prizes_remaining(6)))),
        ),
        word(
            "for_each",
            moves,
            rows([
                (
                    "`opponents_benched_pokemon()`",
                    effect(draw(1).for_each(opponents_benched_pokemon())),
                ),
                ("`card_discarded()`", effect(draw(1).for_each(card_discarded()))),
            ]),
        ),
        word(
            "each_player",
            moves,
            rows([
                ("on a draw", effect(draw(4).each_player())),
                (
                    "on a shuffle of the hand",
                    effect(shuffle_hand_into_deck().each_player()),
                ),
            ]),
        ),
        word("draw_until", moves, one(effect(draw_until(6)))),
        word("opponent_draws", moves, one(effect(opponent_draws(3)))),
        word(
            "hand_to_bottom_of_deck",
            moves,
            rows([
                ("`Yours`", effect(hand_to_bottom_of_deck(Yours))),
                ("`Opponents`", effect(hand_to_bottom_of_deck(Opponents))),
            ]),
        ),
        word(
            "attach",
            moves,
            zone_pairs(|from, to| attach(from, energy(), to, pokemon())),
        ),
        word(
            "move_between_your_pokemon",
            moves,
            one(effect(move_between_your_pokemon(energy()))),
        ),
        word("devolve", moves, one(effect(devolve(pokemon())))),
        word(
            "shuffle_this_pokemon_into_deck",
            moves,
            one(effect(shuffle_this_pokemon_into_deck())),
        ),
        word("during_this_turn", moves, {
            let mut out = Vec::new();
            for (name, c) in continuous_kinds() {
                out.push((
                    format!("`{name}(…)` on the player's side"),
                    effect(during_this_turn(c.clone())),
                ));
                out.push((
                    format!("`{name}(…)` on the opponent's"),
                    effect(during_this_turn(c.to(opponents_active()))),
                ));
            }
            out
        }),
        word("unclassified", moves, one(effect(unclassified()))),
        // ---- amounts ----
        word("up_to", amounts, one(h::count(up_to(2)))),
        word("exactly", amounts, one(h::count(exactly(2)))),
        word("any_number", amounts, one(h::count(any_number()))),
        word(
            "opponents_benched_pokemon",
            amounts,
            one(h::each(opponents_benched_pokemon())),
        ),
        word("card_discarded", amounts, one(h::each(card_discarded()))),
        word("coin_heads", amounts, one(h::damage_count(coin_heads(2)))),
        word(
            "heads_until_tails",
            amounts,
            one(h::damage_count(heads_until_tails())),
        ),
        word(
            "prize_cards_your_opponent_took",
            amounts,
            one(h::damage_count(prize_cards_your_opponent_took())),
        ),
        word(
            "cards_in_your_hand",
            amounts,
            one(h::damage_count(cards_in_your_hand())),
        ),
        // ---- conditions ----
        word("in_play_named", conditions, one(h::condition(in_play_named("X")))),
        word(
            "on_bench",
            conditions,
            one(h::condition(in_play_named("X").on_bench())),
        ),
        word(
            "stadium_in_play",
            conditions,
            one(h::condition(stadium_in_play("X"))),
        ),
        word(
            "put_any_in_deck",
            conditions,
            one(h::condition(put_any_in_deck())),
        ),
        word(
            "opponent_has_prizes_at_most",
            conditions,
            one(h::condition(opponent_has_prizes_at_most(3))),
        ),
        word("drew_any", conditions, one(h::condition(drew_any()))),
        word("you_switched", conditions, one(h::condition(you_switched()))),
        word(
            "this_pokemon_is_active",
            conditions,
            one(h::condition(this_pokemon_is_active())),
        ),
        word(
            "this_pokemon_has_energy",
            conditions,
            one(h::condition(this_pokemon_has_energy(Darkness))),
        ),
        word(
            "prizes_remaining",
            conditions,
            one(h::condition(prizes_remaining(6))),
        ),
        word(
            "opponent_has_prizes",
            conditions,
            one(h::condition(opponent_has_prizes(2))),
        ),
        word(
            "knocked_out_during_opponents_last_turn",
            conditions,
            one(h::condition(knocked_out_during_opponents_last_turn())),
        ),
        // ---- damage, Special Conditions, the next turn ----
        word(
            "more_damage_this_turn",
            damage,
            one(effect(more_damage_this_turn(30))),
        ),
        word("self_damage", damage, one(effect(self_damage(30)))),
        word(
            "damage_counters",
            damage,
            one(effect(damage_counters(2, on_opponents_active()))),
        ),
        word(
            "damage_counters_for_each",
            damage,
            one(effect(damage_counters_for_each(
                2,
                cards_in_your_hand(),
                on_opponents_active(),
            ))),
        ),
        word(
            "on_opponents_active",
            damage,
            one(h::counters_on(on_opponents_active())),
        ),
        word(
            "on_attacking_pokemon",
            damage,
            one(h::counters_on(on_attacking_pokemon())),
        ),
        word("on_that_pokemon", damage, one(h::counters_on(on_that_pokemon()))),
        word(
            "on_opponents_benched_in_any_way",
            damage,
            one(h::counters_on(on_opponents_benched_in_any_way())),
        ),
        word(
            "move_damage_counters",
            damage,
            one(effect(move_damage_counters(
                up_to(3),
                pokemon_in_play(Yours),
                pokemon_in_play(Opponents),
            ))),
        ),
        word(
            "from_1_pokemon",
            damage,
            one(effect(
                move_damage_counters(up_to(3), pokemon_in_play(Yours), pokemon_in_play(Opponents))
                    .from_1_pokemon(),
            )),
        ),
        word(
            "pokemon_in_play",
            damage,
            one(effect(move_damage_counters(
                up_to(3),
                pokemon_in_play(Yours),
                pokemon_in_play(Opponents),
            ))),
        ),
        word(
            "benched_pokemon",
            damage,
            one(effect(move_damage_counters(
                any_number(),
                benched_pokemon(Opponents),
                active_pokemon(Opponents),
            ))),
        ),
        word(
            "active_pokemon",
            damage,
            one(effect(move_damage_counters(
                any_number(),
                benched_pokemon(Opponents),
                active_pokemon(Opponents),
            ))),
        ),
        word(
            "damage_for_each",
            damage,
            one(effect(damage_for_each(20, coin_heads(2)))),
        ),
        word(
            "this_pokemon_cant_use_next_turn",
            damage,
            one(effect(this_pokemon_cant_use_next_turn("X"))),
        ),
        word(
            "this_pokemon_cant_attack_next_turn",
            damage,
            one(effect(this_pokemon_cant_attack_next_turn())),
        ),
        word(
            "defending_cant_attack_next_turn",
            damage,
            one(effect(defending_cant_attack_next_turn())),
        ),
        word(
            "defending_cant_retreat_next_turn",
            damage,
            one(effect(defending_cant_retreat_next_turn())),
        ),
        word(
            "opponent_cant_play_items_next_turn",
            damage,
            one(effect(opponent_cant_play_items_next_turn())),
        ),
        word(
            "during_opponents_next_turn",
            damage,
            one(effect(during_opponents_next_turn(damage_taken(-30)))),
        ),
        word(
            "during_your_next_turn",
            damage,
            one(effect(during_your_next_turn(damage_done(30)))),
        ),
        word(
            "on_the_defending_pokemon",
            damage,
            one(effect(
                during_opponents_next_turn(retreat_cost(more(&[Colorless]))).on_the_defending_pokemon(),
            )),
        ),
        word(
            "opponents_active_is_now",
            damage,
            CONDITION_KINDS
                .iter()
                .map(|(l, k)| (format!("`{l}`"), effect(opponents_active_is_now(*k))))
                .collect(),
        ),
        word(
            "your_active_is_now",
            damage,
            CONDITION_KINDS
                .iter()
                .map(|(l, k)| (format!("`{l}`"), effect(your_active_is_now(*k))))
                .collect(),
        ),
        // ---- continuous effects ----
        word("more", cont, one(h::cost_change(&more(&[Colorless])))),
        word("less", cont, one(h::cost_change(&less(&[Colorless])))),
        word("set", cont, one(h::cost_change(&set(&[])))),
        word(
            "attack_damage",
            cont,
            one(h::prizes(&Prizes {
                amount: Amount::By(1),
                when: attack_damage(),
            })),
        ),
        word(
            "used_by",
            cont,
            one(h::prizes(&Prizes {
                amount: Amount::By(1),
                when: attack_damage().used_by(pokemon().tera()),
            })),
        ),
        word("holder", cont, one(h::target(&holder()))),
        word("your_pokemon", cont, one(h::target(&your_pokemon()))),
        word("opponents_active", cont, one(h::target(&opponents_active()))),
        word(
            "each_pokemon_in_play",
            cont,
            one(h::target(&each_pokemon_in_play())),
        ),
        word("your_opponent", cont, one(h::target(&your_opponent()))),
        word("in_the_active_spot", cont, one(h::in_play(in_the_active_spot()))),
        word(
            "has_a_tool_attached",
            cont,
            one(h::in_play(has_a_tool_attached())),
        ),
        word(
            "has_energy_attached",
            cont,
            one(h::in_play(has_energy_attached())),
        ),
        word("that", cont, one(h::target(&your_pokemon().that(pokemon())))),
        word(
            "that_is",
            cont,
            one(h::target(&your_pokemon().that_is(has_energy_attached()))),
        ),
        word("to", cont, one(continuous_field(hp(30).to(your_pokemon())))),
        word(
            "when_holder",
            cont,
            one({
                let mut out = Vec::new();
                h::continuous_fields(&hp(30).when_holder(pokemon()), &mut out);
                out[1]
            }),
        ),
        word(
            "while_holder",
            cont,
            one(continuous_field(hp(30).while_holder(in_the_active_spot()))),
        ),
        word(
            "if_knocked_out_by",
            cont,
            one(h::continuous(&prize_cards(-1).if_knocked_out_by(attack_damage()))),
        ),
        word(
            "of_attack",
            cont,
            one(h::continuous(&attack_cost(less(&[Colorless])).of_attack("X"))),
        ),
        word("provides", cont, one(h::provides(&provides(Grass)))),
        word("and", cont, one(h::provides(&provides(Colorless).and(Colorless)))),
    ];
    // Each continuous effect's own word, as a card's (a Tool's, a Stadium's, an Ability's).
    for (name, c) in continuous_kinds() {
        out.push(word(name, cont, one(h::continuous(&c))));
    }
    // The filters.
    let filter_rows = |f: Filter| -> Vec<(String, Sort)> {
        let mut sorts = h::filter(&f);
        sorts.dedup();
        sorts.into_iter().map(|s| (String::new(), s)).collect()
    };
    for (name, f) in [
        ("pokemon", pokemon()),
        ("supporter", supporter()),
        ("any_card", any_card()),
        ("item", item()),
        ("pokemon_tool", pokemon_tool()),
        ("stadium_card", stadium_card()),
        ("basic_pokemon", basic_pokemon()),
        ("evolution_pokemon", evolution_pokemon()),
        ("basic_energy", basic_energy()),
        ("energy", energy()),
        ("hp_at_most", pokemon().hp_at_most(70)),
        ("without_rule_box", pokemon().without_rule_box()),
        ("of_trainer", pokemon().of_trainer("Lillie's")),
        ("except_named", pokemon().except_named("X")),
        ("not_of_type", pokemon().not_of_type(Darkness)),
        ("tera", pokemon().tera()),
        ("ancient", pokemon().ancient()),
        ("ex", pokemon().ex()),
    ] {
        let w = word(name, filters, filter_rows(f));
        // A filter word that is also a key of `card!` (`item`, `supporter`, `energy`): one word,
        // its rows labelled.
        match out.iter_mut().find(|o| o.name == name) {
            Some(key) => {
                for row in &mut key.rows {
                    row.0 = format!("`{name}:` in `card!`");
                }
                key.rows.extend(
                    w.rows
                        .into_iter()
                        .map(|(_, s)| (format!("`{name}()`, a filter"), s)),
                );
            }
            None => out.push(w),
        }
    }
    out.push(word(
        "or",
        filters,
        rows([("", h::filter(&pokemon().or(energy()))[1])]),
    ));
    out.push(word(
        "of_type",
        filters,
        TYPES
            .iter()
            .map(|(l, t)| {
                (
                    format!("`{l}`"),
                    *h::filter(&any_card().of_type(*t)).last().unwrap(),
                )
            })
            .collect(),
    ));
    out.push(word(
        "of_stage",
        filters,
        [("Stage1", Stage1), ("Stage2", Stage2)]
            .iter()
            .map(|(l, s)| {
                (
                    format!("`{l}`"),
                    *h::filter(&any_card().of_stage(*s)).last().unwrap(),
                )
            })
            .collect(),
    ));
    out
}

/// The card file's identity: its print is a way's card, its name and review are the card
/// data's and the owner's.
const IDENTITY: Sort =
    Sort::Nothing("the card's identity: a way's card is read by its print from the card data");

fn as_name(a: As) -> &'static str {
    match a {
        As::Move => "a move",
        As::Need => "a need",
        As::Limit => "a limit",
        As::Judged => "a change to a piece the engine judges",
        As::Amount => "an amount",
        As::Filter => "a filter",
        As::Steps => "steps",
        As::Place => "a place",
    }
}

fn named(n: Named) -> &'static str {
    match n {
        Named::Decklist => "named for the decklist",
        Named::WhereMet => "named where a line meets it",
        Named::ByWord => "named by the word it is in",
    }
}

fn show(sort: Sort) -> String {
    match sort {
        Sort::Read(a, what) => format!("read as {}: {what}", as_name(a)),
        Sort::Hole(n, what) => format!("**not read yet** ({}): {what}", named(n)),
        Sort::Nothing(why) => format!("nothing the map needs: {why}"),
    }
}

#[derive(Default)]
struct Counts {
    read: usize,
    holes: usize,
    nothing: usize,
}

impl Counts {
    fn add(&mut self, sorts: &[Sort]) {
        if sorts.iter().any(|s| matches!(s, Sort::Hole(..))) {
            self.holes += 1;
        } else if sorts.iter().any(|s| matches!(s, Sort::Read(..))) {
            self.read += 1;
        } else {
            self.nothing += 1;
        }
    }

    fn show(&self, what: &str) -> String {
        format!(
            "{} {what}: {} with a hole, {} read, {} nothing the map needs",
            self.holes + self.read + self.nothing,
            self.holes,
            self.read,
            self.nothing
        )
    }
}

/// A word's overall sort, for its summary.
fn status(sorts: &[Sort]) -> &'static str {
    let holes = sorts.iter().filter(|s| matches!(s, Sort::Hole(..))).count();
    let read = sorts.iter().filter(|s| matches!(s, Sort::Read(..))).count();
    match (holes, read) {
        (0, 0) => "nothing the map needs",
        (0, _) if read == sorts.len() => "read",
        (0, _) => "read, or nothing the map needs",
        (h, _) if h == sorts.len() => "not read yet",
        _ => "not read yet for some values",
    }
}

/// One folded section of rows: identical sorts together, their labels joined.
fn section(out: &mut String, summary: &str, rows: &[(String, Sort)]) {
    let mut by_sort: Vec<(Sort, Vec<&str>)> = Vec::new();
    for (label, sort) in rows {
        match by_sort.iter_mut().find(|(s, _)| s == sort) {
            Some((_, labels)) => labels.push(label),
            None => by_sort.push((*sort, vec![label])),
        }
    }
    writeln!(out, "<details>\n<summary>{summary}</summary>\n").unwrap();
    for (sort, labels) in by_sort {
        let labels: Vec<&str> = labels.into_iter().filter(|l| !l.is_empty()).collect();
        if labels.is_empty() {
            writeln!(out, "- {}", show(sort)).unwrap();
        } else {
            writeln!(out, "- {}: {}", labels.join(", "), show(sort)).unwrap();
        }
    }
    writeln!(out, "\n</details>\n").unwrap();
}

/// The list file's text.
fn render() -> String {
    let words = words();
    let mut out = String::from(HEADER);
    let mut all = Counts::default();
    for w in &words {
        all.add(&w.rows.iter().map(|(_, s)| *s).collect::<Vec<_>>());
    }
    writeln!(out, "Today: {}.\n", all.show("words")).unwrap();
    for (g, (title, about)) in GROUPS.iter().enumerate() {
        let mut in_group: Vec<&Word> = words.iter().filter(|w| w.group == g).collect();
        in_group.sort_by_key(|w| w.name);
        let mut counts = Counts::default();
        for w in &in_group {
            counts.add(&w.rows.iter().map(|(_, s)| *s).collect::<Vec<_>>());
        }
        writeln!(
            out,
            "<details>\n<summary><b>{title}</b> ({})</summary>\n\n{about}\n",
            counts.show("words")
        )
        .unwrap();
        for w in in_group {
            let sorts: Vec<Sort> = w.rows.iter().map(|(_, s)| *s).collect();
            section(
                &mut out,
                &format!("<code>{}</code>: {}", w.name, status(&sorts)),
                &w.rows,
            );
        }
        writeln!(out, "</details>\n").unwrap();
    }
    let zones: Vec<(String, Sort)> = every_zone()
        .into_iter()
        .map(|(l, z)| (format!("`{l}`"), h::place_sort(h::place(z))))
        .collect();
    writeln!(
        out,
        "<details>\n<summary><b>Zones</b> ({} zones of the engine)</summary>\n\nEvery zone the engine has for a card: a place of the map, not a place yet, or no place a piece is about.\n",
        zones.len()
    )
    .unwrap();
    for (label, sort) in &zones {
        let text = match sort {
            Sort::Read(_, what) => format!("a place of the map: {what}"),
            Sort::Hole(_, what) => {
                format!("**not a place yet** (named by the word that moves cards there): {what}")
            }
            Sort::Nothing(why) => format!("no place a piece is about: {why}"),
        };
        writeln!(out, "- {label}: {text}").unwrap();
    }
    writeln!(out, "\n</details>\n").unwrap();
    writeln!(
        out,
        "<details>\n<summary><b>Rules of the game that move cards without a play</b> ({} rules)</summary>\n",
        h::RULES.len()
    )
    .unwrap();
    for r in h::RULES {
        writeln!(out, "- {r:?}: {}", show(h::rule(r))).unwrap();
    }
    writeln!(out, "\n</details>").unwrap();
    out
}

const HEADER: &str = "# The holes list

Every word of the card DSL, as card files write it (the `card!` keys and every `pub fn` of
`solver/src/cards/dsl.rs`), with how the map of ways reads it today ([ADR 0009](../../../../docs/adr/0009-solver-pillars.md),
pillar 8, \"The holes list\"; [ADR 0013](../../../../docs/adr/0013-the-map-reads-plays.md)). Written by the test in
`holes/list.rs` from the sorting in `holes.rs` beside this file: don't edit it by hand. The test
fails when this file is stale or a public word of the DSL has no row.

Each row is a value of the word's fields (none when it has one), and its sort:

- **read**, as what: a move, a need, a limit, a change to a piece the engine judges, an
  amount, a filter, steps (the shape of a script), a place;
- **not read yet**, a hole: what is missing, for those values, and where the answer names it:
  *for the decklist* (the map can't see the line anywhere: a decklist with the word in a part
  played this turn counts a case not judged yet at the root, and the ceiling is the goal's,
  #180), *where a line meets it* (the way is on the map and is not judged yet there, #198), or
  *by the word it is in* (a condition, a rule of the game);
- **nothing the map needs**, and why: it changes nothing a piece or a way is about.

Where a word is played from is its source's: an attack ends the turn and a damaged trigger
fires during the opponent's turn, so the holes in them name nothing for a decklist.

";

/// The `pub fn` words of `dsl.rs`'s text and the keys of the `card!` macro in `cards/mod.rs`'s.
fn public_words(dsl: &str, macro_file: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for line in dsl.lines() {
        if let Some(rest) = line.trim_start().strip_prefix("pub fn ") {
            let end = rest
                .find(|c: char| !(c.is_alphanumeric() || c == '_'))
                .unwrap_or(rest.len());
            out.insert(rest[..end].to_string());
        }
    }
    let start = macro_file.find("macro_rules! card {").expect("the card! macro");
    let mut in_matcher = false;
    for line in macro_file[start..].lines().skip(1) {
        if line == "}" {
            break;
        }
        let t = line.trim();
        if t == "(" || t.starts_with("(@") {
            in_matcher = true;
        }
        if in_matcher {
            if t.contains("attack $attack") {
                out.insert("attack".to_string());
            }
            let mut at = 0;
            while let Some(i) = t[at..].find(": $") {
                let end = at + i;
                let begin = t[..end]
                    .rfind(|c: char| !(c.is_alphanumeric() || c == '_'))
                    .map_or(0, |b| b + 1);
                let before = t[..begin].chars().last();
                if begin < end && !matches!(before, Some('$' | ':')) {
                    out.insert(t[begin..end].to_string());
                }
                at = end + 3;
            }
        }
        if t.contains(") => {") {
            in_matcher = false;
        }
    }
    out
}

/// The public words with no row, and the rows of no public word.
fn missing(dsl: &str, macro_file: &str) -> (Vec<String>, Vec<String>) {
    let public = public_words(dsl, macro_file);
    let listed: BTreeSet<String> = words().iter().map(|w| w.name.to_string()).collect();
    (
        public.difference(&listed).cloned().collect(),
        listed.difference(&public).cloned().collect(),
    )
}

fn source(path: &str) -> String {
    let at = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(path);
    std::fs::read_to_string(&at).unwrap_or_else(|e| panic!("{}: {e}", at.display()))
}

#[test]
fn every_public_word_of_the_dsl_is_sorted_once() {
    let (no_row, no_word) = missing(&source("src/cards/dsl.rs"), &source("src/cards/mod.rs"));
    assert!(
        no_row.is_empty(),
        "public DSL words with no row in the holes list: {no_row:?}"
    );
    assert!(no_word.is_empty(), "rows of no public DSL word: {no_word:?}");
    let mut names: Vec<&str> = words().iter().map(|w| w.name).collect();
    let all = names.len();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), all, "a word listed twice");
}

#[test]
fn a_word_added_without_a_row_fails() {
    let dsl = format!(
        "{}\n/// A test-only word.\npub fn a_test_only_word() -> Effect {{\n    unclassified()\n}}\n",
        source("src/cards/dsl.rs")
    );
    let (no_row, _) = missing(&dsl, &source("src/cards/mod.rs"));
    assert_eq!(no_row, ["a_test_only_word"]);
}

#[test]
fn the_card_macros_keys_are_words() {
    let words = public_words("", &source("src/cards/mod.rs"));
    for key in [
        "name",
        "print",
        "review",
        "item",
        "supporter",
        "ability",
        "attack",
        "continuous",
        "energy",
        "when_attached_from_hand",
        "when_damaged_by_an_attack",
        "tool",
        "stadium",
        "once_during_each_players_turn",
        "whenever_put_onto_bench",
    ] {
        assert!(words.contains(key), "{key}: {words:?}");
    }
    assert_eq!(words.len(), 15, "{words:?}");
}

/// Writes the list; fails when it was stale (run again, and commit the file).
#[test]
fn the_list_file_is_current() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/solver/map/holes.md");
    let now = render();
    let before = std::fs::read_to_string(&path)
        .unwrap_or_default()
        .replace("\r\n", "\n");
    if before != now {
        std::fs::write(&path, &now).unwrap();
    }
    assert!(
        before == now,
        "the holes list was stale: written, check and commit it"
    );
}
