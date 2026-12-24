//! The list of how every card word is read (ADR 0009, "One list of how every word is read";
//! ADR 0017): `solver/src/solver/words.md`, by DSL word as card files write it (the `card!` keys
//! and every `pub fn` of `cards/dsl.rs`), then the game's own actions. Each row is a value of the
//! word's fields: the word is built with it and described (`describe.rs`), and the row is that
//! description in words, so nothing here says how a word is read. A field that no description
//! reads makes no difference to it: its row says "nothing", with the reason written here.
//!
//! The test writes the file and fails when it was stale, or when a public word has no row.

use std::collections::BTreeSet;
use std::fmt::Write;
use std::path::PathBuf;

use super::*;
use crate::cards::Review;
use crate::cards::dsl::put_onto_bench;
use crate::cards::dsl::{self, *};

// ---- a description in words ----------------------------------------------------------------

/// How a value of a word is read.
#[derive(Clone, Debug, PartialEq)]
enum Row {
    Read(String),
    Nothing(&'static str),
    NotKnown(NotKnown),
    /// What it says is read, and this is what it may bring besides.
    ReadBut(String, NotKnown),
}

fn all_of(parts: &[String]) -> String {
    parts.join("; ")
}

/// The cards that pass, by the properties the card file gives.
fn which(filter: &Filter) -> String {
    let Filter { all, or } = filter;
    let mut out = match all.is_empty() {
        true => "any card".to_string(),
        false => {
            let all: Vec<String> = all.iter().map(|p| format!("`{p:?}`")).collect();
            format!("a card that is {}", all.join(" and "))
        }
    };
    if let Some(or) = or {
        write!(out, ", or {}", which(or)).unwrap();
    }
    out
}

fn whose(side: Side) -> &'static str {
    match side {
        Side::Yours => "yours",
        Side::Opponents => "the opponent's",
        Side::Both => "either player's",
    }
}

fn place(at: At) -> &'static str {
    match at {
        At::Hand => "the hand",
        At::Deck => "the deck",
        At::PlaceInDeck(End::Top) => "the top of the deck",
        At::PlaceInDeck(End::Bottom) => "the bottom of the deck",
        At::PlaceInDeck(End::Either) => "a known place in the deck",
        At::Discard => "the discard pile",
        At::Prizes => "the prizes",
        At::Active => "the Active Spot",
        At::Bench => "the Bench",
        At::InPlay => "in play",
        At::Stack => "under or on a Pokémon, in its stack",
        At::Evolving(Onto::EvolvesFrom) => "on top of the Pokémon it evolves from",
        At::Evolving(Onto::EvolvesFromAnyTurn) => {
            "on top of the Pokémon it evolves from, whatever the timing rule says"
        }
        At::Evolving(Onto::SkippingStage1) => "on top of a Basic Pokémon two stages below",
        At::Attached(On::Active) => "attached to the Active",
        At::Attached(On::Benched) => "attached to a Benched Pokémon",
        At::Attached(On::Any) => "attached to a Pokémon",
        At::Stadium => "the Stadium's place",
    }
}

fn moved(m: &Move) -> String {
    let Move {
        whose: side,
        cards,
        from,
        to,
        how,
        most,
    } = m;
    let how = match how {
        How::This if *from == At::Hand => "the card whose text it is",
        How::Chosen => "chosen",
        How::Drawn => "whichever come off the deck",
        How::Found => "chosen among those that come off the deck",
        How::All => "every one",
        How::This => "of the Pokémon whose text it is",
    };
    let most = match *most {
        u32::MAX => String::new(),
        n => format!(", at most {n}"),
    };
    let (side, from, to) = (whose(*side), place(*from), place(*to));
    format!("moves {} ({side}), {how}{most}: {from} → {to}", which(cards))
}

fn changes(change: Change) -> &'static str {
    match change {
        Change::RetreatLess => "makes a Retreat Cost less",
        Change::RetreatMore => "makes a Retreat Cost more",
        Change::AttackCost => "changes an attack's cost",
        Change::NoAbilities => "takes Abilities away",
        Change::NoAceSpec => "stops ACE SPEC cards",
        Change::EvolveEarly => "lets a Pokémon evolve when the timing rule says it can't",
        Change::SpecialConditions => "changes the Active's Special Conditions",
    }
}

fn needed(needs: &Needs) -> String {
    let where_ = |bench: bool| if bench { "on the Bench" } else { "in play" };
    match needs {
        Needs::Stadium(name) => format!("needs the Stadium {name} in play"),
        Needs::TheirActive(filter) => format!("needs the opponent's Active to be {}", which(filter)),
        Needs::ThisActive => "needs its Pokémon Active".into(),
        Needs::ThisHas(filter) => format!("needs on its Pokémon {}", which(filter)),
        Needs::Passing { filter, bench, most } => {
            let more = match *most {
                1 => String::new(),
                u32::MAX => ", as many as there are".into(),
                n => format!(", up to {n} of them"),
            };
            format!("needs {} {}{more}", which(filter), where_(*bench))
        }
        Needs::HandSize => "reads the hand's size".into(),
        Needs::Bench(side) => format!("reads how many are on the Bench ({})", whose(*side)),
        Needs::Room(at) => format!("needs room: {}", place(*at)),
        Needs::Judged(change) => format!("needs what this lets, asked of the engine: {}", changes(*change)),
        Needs::Prizes => {
            "needs a number of Prize cards left, which only a Knock Out changes this turn".into()
        }
        Needs::Fixed(condition) => {
            format!("needs what an earlier turn decided, asked of the engine: `{condition:?}`")
        }
        Needs::Earlier(from, to) => {
            let (from, to) = (from.map_or("anywhere", place), place(*to));
            format!("needs an earlier step of the play to have moved a card: {from} → {to}")
        }
    }
}

fn limited(limit: Limit) -> String {
    match limit {
        Limit::Supporter => "one Supporter a turn".into(),
        Limit::NotTurn1 => "not on the first turn of the player going first".into(),
        Limit::ItemsLockedOut => "not while Items are locked out".into(),
        Limit::Attachment => "one Energy from the hand a turn".into(),
        Limit::StadiumCard => "one Stadium card a turn".into(),
        Limit::StadiumUse => "the Stadium in play once a turn".into(),
        Limit::Retreat => "one retreat a turn".into(),
        Limit::EachPokemon => "once a turn for each Pokémon".into(),
        Limit::Named(part) => format!("one Ability a turn with {part} in its name"),
    }
}

/// Where a play is used from, what fires it, its limits and what must hold.
fn header(play: &Play) -> String {
    let Play {
        at,
        fires,
        spends_its_card,
        limits,
        needs,
        steps: _,
        ways: _,
    } = play;
    let mut out = vec![match fires {
        None => format!("used from: {}", place(*at)),
        Some(Fires::Moved { from, to }) => {
            let from = from.map_or("anywhere", place);
            format!("runs when its card moves: {from} → {}", place(*to))
        }
        Some(Fires::Benched(filter)) => format!("runs when {} is put onto a Bench", which(filter)),
    }];
    out.extend(spends_its_card.then(|| "takes its card from the hand".into()));
    out.extend(limits.iter().map(|l| format!("limit: {}", limited(*l))));
    out.extend(needs.iter().map(needed));
    all_of(&out)
}

fn done(does: &Does) -> Vec<String> {
    let Does {
        moves,
        changes: changed,
        needs,
        not_known: _,
        why: _,
    } = does;
    let mut out: Vec<String> = moves.iter().map(moved).collect();
    out.extend(changed.iter().map(|c| changes(*c).to_string()));
    out.extend(needs.iter().map(needed));
    out
}

/// A part's kind, for a list of them: which cards and how many are left out.
pub(super) fn kind_of(part: &Part) -> String {
    match part {
        Part::Move(m) => format!("moves {:?} → {:?} ({:?}, {:?})", m.from, m.to, m.whose, m.how),
        Part::Change(change) => format!("changes {change:?}"),
        Part::Need(needs) => match needs {
            Needs::Stadium(_) => "needs a Stadium".into(),
            Needs::TheirActive(_) => "needs the opponent's Active".into(),
            Needs::ThisHas(_) => "needs a card on this Pokémon".into(),
            Needs::Passing { filter, bench, most } => {
                let any = filter.is_any() || **filter == crate::cards::dsl::pokemon();
                let which = if any {
                    "any Pokémon"
                } else {
                    "a Pokémon that passes"
                };
                let place = if *bench { "on the Bench" } else { "in play" };
                let several = if *most > 1 { ", several" } else { "" };
                format!("needs {which} {place}{several}")
            }
            Needs::Fixed(_) => "needs what an earlier turn decided".into(),
            Needs::ThisActive
            | Needs::HandSize
            | Needs::Bench(_)
            | Needs::Room(_)
            | Needs::Judged(_)
            | Needs::Prizes
            | Needs::Earlier(..) => format!("needs {needs:?}"),
        },
    }
}

/// What a play does whatever the player picks, then what each option of its choices adds.
fn all_done(play: &Play) -> Vec<String> {
    let mut out = Vec::new();
    for (at, steps) in play.steps.iter().enumerate() {
        let said = done(&steps.does);
        let Some(option) = steps.option else {
            out.extend(said);
            continue;
        };
        let within = match option.within {
            0 => String::new(),
            other => format!(" in {other}"),
        };
        let kind = match option.must {
            true => "one of a choice",
            false => "may be left",
        };
        let said = match said.is_empty() {
            true => "nothing that matters this turn".into(),
            false => all_of(&said),
        };
        out.push(format!("option {at}{within} ({kind}): [{said}]"));
    }
    out
}

/// The row of one description: what isn't known, else what it says, else why it says nothing.
fn row(said: &[String], not_known: Option<NotKnown>, why: Option<&'static str>) -> Row {
    match (not_known, said.is_empty()) {
        (Some(not_known), false) if !not_known.wholly => Row::ReadBut(all_of(said), not_known),
        (Some(not_known), _) => Row::NotKnown(not_known),
        (None, false) => Row::Read(all_of(said)),
        (None, true) => Row::Nothing(why.expect("a word that does nothing says why")),
    }
}

/// An effect's own description, not that of the effects inside it.
fn effect(e: Effect) -> Row {
    let does = Reader::default().own(&e);
    row(&done(&does), does.not_known, does.why)
}

fn lasting(l: &Lasting) -> Row {
    let Lasting {
        at,
        changes: changed,
        not_known,
        why,
        needs,
        evolves,
        on_their_active,
        own_attack: _,
    } = l;
    // What it needs matters only for what it changes.
    if changed.is_empty() {
        return row(&[], *not_known, *why);
    }
    let mut said: Vec<String> = changed.iter().map(|c| changes(*c).to_string()).collect();
    said.extend(evolves.map(|early| {
        let Early {
            this,
            from,
            into,
            lifts,
        } = early;
        let from = match this {
            true => "its own Pokémon".to_string(),
            false => which(from),
        };
        let lifts = match lifts {
            Lifts::TurnPlayed => "the turn it came into play or evolved, not on a player's first turn",
            Lifts::FirstTurnToo => {
                "a player's first turn, and the turn it came into play, evolved or was devolved"
            }
        };
        format!("evolves: {from} → {}: {lifts}", which(into))
    }));
    said.extend(on_their_active.then(|| "for the opponent's Active".to_string()));
    said.push(format!("in force while its card is: {}", place(*at)));
    said.extend(needs.iter().map(needed));
    row(&said, *not_known, *why)
}

fn continuous(e: ContinuousEffect) -> Row {
    lasting(&Reader::default().continuous(&e))
}

fn condition(c: Condition) -> Row {
    match Reader::default().condition(&c) {
        Ok(needs) => Row::Read(needed(&needs)),
        Err(not_known) => Row::NotKnown(not_known),
    }
}

/// A script's costs, conditions and steps as one play.
fn script(s: Script) -> Row {
    let play = Reader::default().play(At::Hand, &s);
    let mut said: Vec<String> = play.needs.iter().map(needed).collect();
    said.extend(all_done(&play));
    row(&said, play.not_known(), None)
}

/// A card file with this effect and nothing else.
fn file(effect: CardEffect) -> CardDef {
    CardDef {
        name: "",
        print: "",
        review: Review::Draft,
        effect,
        continuous: Vec::new(),
        when_damaged: None,
        stadium_use: None,
        when_benched: None,
    }
}

fn pokemon_file(ability: Option<Ability>, attacks: Vec<(&'static str, Script)>) -> CardDef {
    file(CardEffect::Pokemon(PokemonEffect { ability, attacks }))
}

fn energy_file(provides: crate::cards::Provides) -> CardDef {
    file(CardEffect::Energy(EnergyEffect::from(provides)))
}

fn described(def: CardDef) -> CardText<'static> {
    Reader::default().card(Box::leak(Box::new(def)))
}

/// All a card file's text is described as, what its scripts do and what isn't known of it too.
fn whole(def: CardDef) -> String {
    let CardText {
        plays,
        lasting: in_force,
        later: _,
        attack_costs: _,
    } = described(def);
    let plays = plays
        .iter()
        .map(|p| format!("{} {:?} {:?}", header(p), all_done(p), p.not_known()));
    let in_force = in_force.iter().map(|l| format!("{:?}", lasting(l)));
    all_of(&plays.chain(in_force).collect::<Vec<_>>())
}

/// The one play a card file's text gives, without what its script does (a word of its own).
fn play(def: CardDef) -> Row {
    let text = described(def);
    assert_eq!(text.plays.len(), 1);
    match text.plays[0].watching_not_known() {
        Some(not_known) => Row::NotKnown(not_known),
        None => Row::Read(header(&text.plays[0])),
    }
}

/// The one continuous effect of a card file.
fn in_force(def: CardDef) -> Row {
    let text = described(def);
    assert_eq!(text.lasting.len(), 1);
    lasting(&text.lasting[0])
}

/// A field no description reads: the same with it as without, and why that is right.
fn unread<T: PartialEq + std::fmt::Debug>(with: T, without: T, why: &'static str) -> Row {
    assert_eq!(with, without, "it is read, so its row is its description");
    Row::Nothing(why)
}

// ---- the words -----------------------------------------------------------------------------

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
    ("Moves of cards", "The effects that move cards."),
    (
        "Amounts",
        "How many cards a step takes, or what an amount counts.",
    ),
    (
        "Conditions",
        "What a `provided`, a `when`, an `instead` or a continuous effect's `.when` checks.",
    ),
    (
        "Filters",
        "Which cards a step takes or a need asks for: passed on as written, and whether a card passes is the engine's.",
    ),
    (
        "Damage, Special Conditions and the next turn",
        "What an attack or an effect does to Pokémon rather than to where cards are.",
    ),
    (
        "Continuous effects",
        "Modifiers and restrictions of a card in play, or of a play \"during this turn\".",
    ),
];

struct Listed {
    name: &'static str,
    group: usize,
    /// Each value of the word's fields, by its label.
    rows: Vec<(String, Row)>,
}

fn word(name: &'static str, group: usize, rows: Vec<(String, Row)>) -> Listed {
    Listed { name, group, rows }
}

/// One row with no label: the word has one value.
fn one<R>(row: R) -> Vec<(String, R)> {
    vec![(String::new(), row)]
}

fn rows<'a>(it: impl IntoIterator<Item = (&'a str, Row)>) -> Vec<(String, Row)> {
    it.into_iter().map(|(l, r)| (l.to_string(), r)).collect()
}

/// A row for each value.
fn each_of<R, T: Copy>(values: &[(&str, T)], row: impl Fn(T) -> R) -> Vec<(String, R)> {
    values.iter().map(|(l, v)| (format!("`{l}`"), row(*v))).collect()
}

/// Lists every value of an enum, and doesn't compile when one is missing.
macro_rules! every {
    ($name:ident: $of:ty { $($label:literal: $value:expr => $pattern:pat),* $(,)? }) => {
        fn $name() -> Vec<(&'static str, $of)> {
            let _named = |v: $of| match v { $($pattern => {}),* };
            vec![$(($label, $value)),*]
        }
    };
}

every!(zones: Zone {
    "Hand": Zone::Hand => Zone::Hand,
    "Deck": Zone::Deck => Zone::Deck,
    "DeckTop": Zone::DeckTop => Zone::DeckTop,
    "DeckBottom": Zone::DeckBottom => Zone::DeckBottom,
    "Active": Zone::Active => Zone::Active,
    "Bench": Zone::Bench => Zone::Bench,
    "Discard": Zone::Discard => Zone::Discard,
    "Prizes": Zone::Prizes => Zone::Prizes,
    "LostZone": Zone::LostZone => Zone::LostZone,
    "Stadium": Zone::Stadium => Zone::Stadium,
    "Pending": Zone::Pending => Zone::Pending,
    "Stack": Zone::Stack { on: 0 } => Zone::Stack { .. },
    "Attached": Zone::Attached { on: 0 } => Zone::Attached { .. },
});
every!(special_conditions: ConditionKind {
    "Asleep": ConditionKind::Asleep => ConditionKind::Asleep,
    "Confused": ConditionKind::Confused => ConditionKind::Confused,
    "Paralyzed": ConditionKind::Paralyzed => ConditionKind::Paralyzed,
    "Poisoned": ConditionKind::Poisoned => ConditionKind::Poisoned,
    "Burned": ConditionKind::Burned => ConditionKind::Burned,
});
every!(types: Type {
    "Grass": Grass => Type::Grass,
    "Fire": Fire => Type::Fire,
    "Water": Water => Type::Water,
    "Lightning": Lightning => Type::Lightning,
    "Psychic": Psychic => Type::Psychic,
    "Fighting": Fighting => Type::Fighting,
    "Darkness": Darkness => Type::Darkness,
    "Metal": Metal => Type::Metal,
    "Dragon": Dragon => Type::Dragon,
    "Colorless": Colorless => Type::Colorless,
});
every!(stages: Stage {
    "Basic": Stage::Basic => Stage::Basic,
    "Stage1": Stage1 => Stage::Stage1,
    "Stage2": Stage2 => Stage::Stage2,
});
every!(sides: Whose {
    "Yours": Yours => Whose::Yours,
    "Opponents": Opponents => Whose::Opponents,
});
every!(counters_on: CountersOn {
    "on_opponents_active": on_opponents_active() => CountersOn::OpponentsActive,
    "on_opponents_benched_in_any_way": on_opponents_benched_in_any_way() => CountersOn::OpponentsBenched,
    "on_attacking_pokemon": on_attacking_pokemon() => CountersOn::AttackingPokemon,
    "on_that_pokemon": on_that_pokemon() => CountersOn::ThatPokemon,
});
every!(damage_counts: DamageCount {
    "coin_heads": coin_heads(2) => DamageCount::Heads(Flips::Coins(_)),
    "heads_until_tails": heads_until_tails() => DamageCount::Heads(Flips::UntilTails),
    "prize_cards_your_opponent_took": prize_cards_your_opponent_took() => DamageCount::PrizesTaken(_),
    "cards_in_your_hand": cards_in_your_hand() => DamageCount::CardsInHand(_),
    "energy_attached": energy_attached(&[Fire, Lightning], pokemon_in_play(Yours)) => DamageCount::EnergyOn { .. },
});

/// Every pair of zones, by where from: the places it goes to that are read the same as most are
/// together, "anywhere (else)".
fn zone_pairs(make: impl Fn(Zone, Zone) -> Effect) -> Vec<(String, Row)> {
    let mut out = Vec::new();
    for (f, from) in zones() {
        let to: Vec<(&str, Row)> = zones()
            .into_iter()
            .map(|(t, to)| (t, effect(make(from, to))))
            .collect();
        let same = |row: &Row| to.iter().filter(|(_, r)| r == row).count();
        let most = to.iter().map(|(_, r)| r).max_by_key(|r| same(r)).unwrap().clone();
        for (t, row) in to.iter().filter(|(_, r)| *r != most) {
            out.push((format!("`{f}` to `{t}`"), row.clone()));
        }
        let rest = if same(&most) == to.len() {
            "anywhere"
        } else {
            "anywhere else"
        };
        out.push((format!("`{f}` to {rest}"), most));
    }
    out
}

/// An attach of up to 2 Energy shared this way, by which of the player's Pokémon may get them.
fn given(share: impl Fn(crate::engine::Pokemons) -> AttachTo) -> Vec<(String, Row)> {
    let to = |among| effect(attach(Discard, energy(), up_to(2), share(among)));
    rows([
        ("`benched_pokemon(Yours)`", to(benched_pokemon(Yours))),
        ("`active_pokemon(Yours)`", to(active_pokemon(Yours))),
        ("`pokemon_in_play(Yours)`", to(pokemon_in_play(Yours))),
    ])
}

/// The continuous effects a card file builds, each value of each kind.
fn continuous_kinds() -> Vec<(&'static str, &'static str, ContinuousEffect)> {
    vec![
        ("attack_cost", "more", attack_cost(more(&[Colorless]))),
        ("attack_cost", "less", attack_cost(less(&[Colorless]))),
        ("attack_cost", "set", attack_cost(set(&[]))),
        ("retreat_cost", "more", retreat_cost(more(&[Colorless]))),
        ("retreat_cost", "less", retreat_cost(less(&[Colorless]))),
        ("retreat_cost", "set", retreat_cost(set(&[]))),
        ("damage_done", "", damage_done(30)),
        ("damage_taken", "", damage_taken(-30)),
        ("prevent_damage_from_attacks", "", prevent_damage_from_attacks()),
        (
            "prevent_all_damage_from_attacks",
            "",
            prevent_all_damage_from_attacks(),
        ),
        ("prevent_effects_of_attacks", "", prevent_effects_of_attacks()),
        ("attack_twice", "", attack_twice()),
        (
            "can_evolve_the_turn_played",
            "",
            can_evolve_the_turn_played(pokemon().of_type(Grass))
                .to(each_pokemon_in_play().that(pokemon().of_type(Grass))),
        ),
        (
            "can_evolve_on_your_first_turn_or_the_turn_played",
            "",
            can_evolve_on_your_first_turn_or_the_turn_played(),
        ),
        ("hp", "more", hp(30)),
        ("hp", "less", hp(-30)),
        ("weakness", "none", weakness(None)),
        ("weakness", "a type", weakness(Some(Fire))),
        ("resistance", "none", resistance(None)),
        ("resistance", "a type", resistance(Some(Fire))),
        ("prize_cards", "", prize_cards(1)),
        ("no_abilities", "", no_abilities()),
        ("no_abilities_except", "", no_abilities_except("X")),
        (
            "no_knock_out_itself_abilities",
            "",
            no_knock_out_itself_abilities(),
        ),
        ("cant_play_ace_spec", "", cant_play_ace_spec()),
        ("no_special_conditions", "", no_special_conditions()),
        ("keeps_when_evolving", "Confused", keeps_when_evolving(Confused)),
        ("keeps_when_evolving", "Poisoned", keeps_when_evolving(Poisoned)),
        ("keeps_when_evolving", "Burned", keeps_when_evolving(Burned)),
        ("keeps_when_evolving", "Asleep", keeps_when_evolving(Asleep)),
        ("keeps_when_evolving", "Paralyzed", keeps_when_evolving(Paralyzed)),
    ]
}

/// Every filter word of the DSL, with each value its field can hold (`""`: it has none).
fn every_filter() -> Vec<(&'static str, Vec<(String, Filter)>)> {
    let of_types = |f: fn(Type) -> Filter| each_of(&types(), f);
    let mut out: Vec<(&str, Vec<(String, Filter)>)> = [
        ("pokemon", pokemon()),
        ("trainer_card", trainer_card()),
        ("supporter", supporter()),
        ("any_card", any_card()),
        ("item", item()),
        ("pokemon_tool", pokemon_tool()),
        ("stadium_card", stadium_card()),
        ("basic_pokemon", basic_pokemon()),
        ("evolution_pokemon", evolution_pokemon()),
        ("basic_energy", basic_energy()),
        ("energy", energy()),
        ("special_energy", special_energy()),
        ("or", pokemon().or(energy())),
        ("hp_at_most", any_card().hp_at_most(70)),
        ("without_rule_box", any_card().without_rule_box()),
        ("without_abilities", any_card().without_abilities()),
        ("with_in_name", any_card().with_in_name("X")),
        ("of_trainer", any_card().of_trainer("X")),
        ("named", any_card().named("X")),
        ("except_named", any_card().except_named("X")),
        ("tera", any_card().tera()),
        ("ancient", any_card().ancient()),
        ("future", any_card().future()),
        ("ex", any_card().ex()),
        ("mega_evolution_ex", any_card().mega_evolution_ex()),
    ]
    .into_iter()
    .map(|(name, f)| (name, one(f)))
    .collect();
    out.push(("of_type", of_types(|t| any_card().of_type(t))));
    out.push(("not_of_type", of_types(|t| any_card().not_of_type(t))));
    out.push(("of_stage", each_of(&stages(), |s| any_card().of_stage(s))));
    out
}

/// The filters a word of the DSL builds or narrows one to.
fn filters() -> Vec<(&'static str, Vec<(String, Row)>)> {
    // Seen where a search passes it on.
    let read = |f: Filter| {
        let searched = search(Deck, f.clone(), up_to(1), Hand);
        assert_eq!(*describe(&searched).moves[0].cards, f);
        Row::Read(which(&f))
    };
    let rows = |all: Vec<(String, Filter)>| all.into_iter().map(|(v, f)| (v, read(f))).collect();
    every_filter()
        .into_iter()
        .map(|(name, all)| (name, rows(all)))
        .collect()
}

const IDENTITY: &str = "which card it is: a card's text is described the same whatever its name";
const AFTER_THE_GOAL: &str = "an attack's own text, run after this turn's goal is checked; a word in it that isn't \
                              known is still named, as the attack's";
const HOW_MUCH: &str = "how much damage or how many counters, and on which Pokémon: the Knock Out they may bring is \
                        named by the word this is written in";

const WHOSE: &str = "whose Pokémon or play it is for: a change counts whenever what it changes is wanted, and the \
                     engine says for whom it holds";

/// A draw for each card discarded: as many as the deck holds, the same as any draw.
fn from_discards() -> Row {
    unread(
        effect(draw(1).for_each(card_discarded())),
        effect(draw(u32::MAX)),
        "how many cards were discarded: that is the move of the step that discards them; the draw is read as one \
         of any size",
    )
}

/// Every public word of the DSL, by group.
fn listed() -> Vec<Listed> {
    let [
        card,
        scripts,
        moves,
        amounts,
        conditions,
        filter_words,
        damage,
        cont,
    ] = [0, 1, 2, 3, 4, 5, 6, 7];
    let run = || Script::from(draw(1));
    let ability_file = |a: Ability| pokemon_file(Some(a), Vec::new());
    let ability = |a: Ability| play(ability_file(a));
    let plain = || Ability::from(run());
    let identity = |change: fn(&mut CardDef)| {
        let mut other = file(CardEffect::Item(run()));
        change(&mut other);
        one(unread(
            whole(other),
            whole(file(CardEffect::Item(run()))),
            IDENTITY,
        ))
    };
    // A card that only watches the Bench.
    let watching = |on: PutOntoBench, s: Script| CardDef {
        when_benched: Some(BenchTrigger::from((on, s))),
        ..file(CardEffect::Stadium)
    };
    let any_basic = || put_onto_bench(basic_pokemon());
    let watched = |on: PutOntoBench| header(&described(watching(on, run())).plays[0]);
    let attached = |t: AttachTrigger| {
        let effect = EnergyEffect {
            on_attach: Some(t),
            ..EnergyEffect::from(provides(Colorless))
        };
        play(file(CardEffect::Energy(effect)))
    };
    let damaged = |t: DamagedTrigger| {
        let with = CardDef {
            when_damaged: Some(t),
            ..file(CardEffect::Tool)
        };
        let why = "it runs when the opponent's attack damages its Pokémon, after this turn; a word in it that isn't \
                   known is still named";
        one(unread(whole(with), whole(file(CardEffect::Tool)), why))
    };
    let lasting_file = |effect, source, e: ContinuousEffect| CardDef {
        continuous: crate::cards::sourced(source, e),
        ..file(effect)
    };
    let less_retreat = || retreat_cost(less(&[Colorless]));
    let attack = |s: Script| whole(pokemon_file(None, vec![("X", s)]));
    let attack_words = |s: Script| one(unread(attack(s), attack(run()), AFTER_THE_GOAL));
    let on = |target: Target| continuous(less_retreat().to(target));
    let provided_energy = |p| whole(energy_file(p));
    let pays = "what it provides on a Pokémon is the engine's answer, and any Energy card counts as one that may pay a cost";
    let on_play = |c: CountersOn| {
        unread(
            effect(damage_counters(2, c)),
            effect(damage_counters(2, on_opponents_active())),
            HOW_MUCH,
        )
    };
    let counted = |c: DamageCount| {
        let on_attack = unread(
            effect(damage_for_each(2, c)),
            effect(damage_for_each(2, coin_heads(1))),
            HOW_MUCH,
        );
        let mut out = rows([("in `damage_for_each`", on_attack)]);
        // Damage counters for coin heads aren't a word.
        if !matches!(c, DamageCount::Heads(_)) {
            let on = on_opponents_active;
            let counters = unread(
                effect(damage_counters_for_each(2, c, on())),
                effect(damage_counters(2, on())),
                HOW_MUCH,
            );
            let to = || every(benched_pokemon(Opponents));
            let damage = unread(
                effect(damage_to_for_each(2, c, to())),
                effect(damage_to(2, to())),
                HOW_MUCH,
            );
            out.extend(rows([
                ("in `damage_counters_for_each`", counters),
                ("in `damage_to_for_each`", damage),
            ]));
        }
        out
    };
    let moving = |from, to| move_damage_counters(up_to(3), from, to);
    let theirs = || every(pokemon_in_play(Opponents));
    // Which Pokémon an attack does its damage to.
    let done_to = |to: WhichPokemon| {
        unread(
            effect(damage_to(100, to)),
            effect(damage_to(100, theirs())),
            HOW_MUCH,
        )
    };
    let which_pokemon = |make: fn(Whose) -> Pokemons| {
        each_of(&sides(), |side| {
            let base = || effect(moving(pokemon_in_play(Yours), pokemon_in_play(Opponents)));
            assert_eq!(effect(moving(make(side), pokemon_in_play(Opponents))), base());
            unread(
                effect(moving(pokemon_in_play(Yours), make(side))),
                base(),
                HOW_MUCH,
            )
        })
    };
    let mut out = vec![
        // ---- the card ----
        word("name", card, identity(|c| c.name = "X")),
        word("print", card, identity(|c| c.print = "X")),
        word("review", card, identity(|c| c.review = Review::Verified)),
        word("item", card, one(play(file(CardEffect::Item(run()))))),
        word("supporter", card, one(play(file(CardEffect::Supporter(run()))))),
        word("ability", card, one(ability(plain()))),
        word(
            "attack",
            card,
            one(unread(
                attack(run()),
                whole(pokemon_file(None, Vec::new())),
                AFTER_THE_GOAL,
            )),
        ),
        word(
            "continuous",
            card,
            one(in_force(lasting_file(
                CardEffect::Pokemon(PokemonEffect {
                    ability: None,
                    attacks: Vec::new(),
                }),
                Source::Ability,
                less_retreat(),
            ))),
        ),
        word(
            "energy",
            card,
            one(unread(
                provided_energy(provides(Colorless)),
                whole(file(CardEffect::Tool)),
                pays,
            )),
        ),
        word("when_attached_from_hand", card, one(attached(run().into()))),
        word("onto", card, one(attached(onto(basic_pokemon(), run())))),
        word("when_damaged_by_an_attack", card, damaged(run().into())),
        word("if_holder", card, damaged(if_holder(pokemon(), run()))),
        word(
            "tool",
            card,
            one(in_force(lasting_file(
                CardEffect::Tool,
                Source::Attached,
                less_retreat(),
            ))),
        ),
        word(
            "stadium",
            card,
            one(in_force(lasting_file(
                CardEffect::Stadium,
                Source::Stadium,
                less_retreat().to(your_pokemon()),
            ))),
        ),
        word(
            "once_during_each_players_turn",
            card,
            one(play(CardDef {
                stadium_use: Some(run()),
                ..file(CardEffect::Stadium)
            })),
        ),
        word(
            "whenever_put_onto_bench",
            card,
            rows([
                (
                    "a script that moves or changes something",
                    play(watching(any_basic(), run())),
                ),
                (
                    "a script that does neither",
                    play(watching(
                        any_basic(),
                        damage_counters(2, on_that_pokemon()).into(),
                    )),
                ),
            ]),
        ),
        word("put_onto_bench", card, one(Row::Read(watched(any_basic())))),
        word(
            "any_players",
            card,
            one(unread(
                watched(any_basic().any_players()),
                watched(any_basic()),
                "whose Bench: it is read as one that may run",
            )),
        ),
        word(
            "during_their_turn",
            card,
            one(unread(
                watched(any_basic().during_their_turn()),
                watched(any_basic()),
                "in whose turn: it is read as one that may run",
            )),
        ),
        // ---- scripts and Abilities ----
        word(
            "then",
            scripts,
            rows([(
                "`draw(1).then(shuffle_deck())`",
                script(draw(1).then(shuffle_deck())),
            )]),
        ),
        word(
            "only_if",
            scripts,
            rows([("`only_if(discard(Hand, 2))`", script(only_if(discard(Hand, 2))))]),
        ),
        word(
            "provided",
            scripts,
            rows([(
                "`provided(in_play_named(\"X\"))`",
                script(provided(in_play_named("X"))),
            )]),
        ),
        word(
            "usable_on_your_first_turn_going_first",
            scripts,
            one(play(file(CardEffect::Supporter(
                run().usable_on_your_first_turn_going_first(),
            )))),
        ),
        word("once_per_turn", scripts, one(ability(once_per_turn(run())))),
        word(
            "when_played_from_hand_to_bench",
            scripts,
            one(ability(plain().when_played_from_hand_to_bench())),
        ),
        word(
            "when_played_from_hand_to_evolve",
            scripts,
            one(ability(plain().when_played_from_hand_to_evolve())),
        ),
        word(
            "may",
            scripts,
            one(unread(
                whole(ability_file(plain().may())),
                whole(ability_file(plain())),
                "the player's choice, which the engine asks",
            )),
        ),
        word(
            "only_one_per_turn_named",
            scripts,
            one(ability(plain().only_one_per_turn_named("X"))),
        ),
        word(
            "knocks_out_itself",
            scripts,
            one(unread(
                whole(ability_file(plain().knocks_out_itself())),
                whole(ability_file(plain())),
                "a mark another card's restriction reads: the engine's",
            )),
        ),
        word(
            "used_from_your_hand",
            scripts,
            one(ability(plain().used_from_your_hand())),
        ),
        word(
            "choose_one",
            scripts,
            one(script(choose_one([draw(1), draw(2)]).into())),
        ),
        word(
            "you_may",
            scripts,
            rows([
                ("`you_may(draw(1))`", script(you_may(draw(1)).into())),
                (
                    "`you_may(search(…).then(shuffle_deck()))`",
                    script(you_may(search(Deck, any_card(), up_to(2), Hand).then(shuffle_deck())).into()),
                ),
            ]),
        ),
        word(
            "put_this_pokemon_onto_your_bench",
            scripts,
            one(effect(put_this_pokemon_onto_your_bench())),
        ),
        word(
            "if_you_do",
            scripts,
            rows([
                (
                    "after a `discard` from the hand",
                    script(you_may(discard(Hand, 1)).if_you_do(draw(1)).into()),
                ),
                (
                    "after cards attached to this Pokémon leave play",
                    script(
                        you_may(leaves_play(dsl::attached(energy(), 1, this_pokemon()), Discard))
                            .if_you_do(draw(1))
                            .into(),
                    ),
                ),
            ]),
        ),
        word("flip_a_coin", scripts, one(effect(flip_a_coin()))),
        word("if_heads", scripts, one(effect(flip_a_coin().if_heads(draw(1))))),
        word(
            "when",
            scripts,
            rows([
                (
                    "`when(in_play_named(\"X\"), …)`",
                    effect(when(in_play_named("X"), draw(1))),
                ),
                (
                    "`.when(stadium_in_play(\"X\"))` on a continuous effect",
                    continuous(less_retreat().when(stadium_in_play("X"))),
                ),
                (
                    "`.when(filter)` on what an Energy provides",
                    unread(
                        provided_energy(provides(Fighting).when(basic_pokemon())),
                        provided_energy(provides(Fighting)),
                        pays,
                    ),
                ),
            ]),
        ),
        word(
            "does_nothing_unless",
            scripts,
            attack_words(does_nothing_unless(drew_any()).then(run())),
        ),
        word(
            "not_affected_by_weakness_or_resistance",
            scripts,
            attack_words(run().not_affected_by_weakness_or_resistance()),
        ),
        word(
            "not_affected_by_effects_on_opponents_active",
            scripts,
            attack_words(run().not_affected_by_effects_on_opponents_active()),
        ),
        // ---- moves of cards ----
        word(
            "discard",
            moves,
            zones()
                .into_iter()
                .map(|(l, z)| (format!("from `{l}`"), effect(discard(z, 1))))
                .collect(),
        ),
        word("discard_your_hand", moves, one(effect(discard_your_hand()))),
        word(
            "search",
            moves,
            zone_pairs(|from, to| search(from, any_card(), up_to(1), to)),
        ),
        word("reveal", moves, {
            let seen = "what the opponent sees: nothing the goal or a play reads";
            let attached = || attach(Deck, energy(), up_to(2), all_on_1(pokemon_in_play(Yours)));
            rows([
                (
                    "on a search",
                    unread(
                        effect(search(Deck, any_card(), up_to(1), Hand).reveal()),
                        effect(search(Deck, any_card(), up_to(1), Hand)),
                        seen,
                    ),
                ),
                (
                    "on an attach from the deck",
                    unread(effect(attached().reveal()), effect(attached()), seen),
                ),
            ])
        }),
        word(
            "of",
            moves,
            rows([
                ("on a discard", effect(discard(Hand, 1).of(energy()))),
                ("on a switch", effect(switch_active().of(basic_pokemon()))),
            ]),
        ),
        word(
            "of_active",
            moves,
            one(effect(switch_active().of_active(basic_pokemon()))),
        ),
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
            "evolve_from_deck",
            moves,
            one(effect(evolve_from_deck(any_card()))),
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
                ("`card_discarded()`", from_discards()),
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
            each_of(&sides(), |side| effect(hand_to_bottom_of_deck(side))),
        ),
        word("attach", moves, {
            let to = || all_on_1(benched_pokemon(Yours));
            let from = zones()
                .into_iter()
                .filter(|(name, _)| !["Discard", "Deck"].contains(name));
            let elsewhere = from.map(|(name, from)| {
                let row = effect(attach(from, energy(), exactly(1), to()));
                (format!("from `{name}`"), row)
            });
            let from_discard = |count, to| effect(attach(Discard, energy(), count, to));
            let mut out = rows([
                ("`exactly(1)`", from_discard(exactly(1), to())),
                ("`up_to(2)`", from_discard(up_to(2), to())),
                ("`any_number()`", from_discard(any_number(), to())),
                (
                    "`all()`, `one_on_each`",
                    from_discard(all(), one_on_each(benched_pokemon(Yours))),
                ),
            ]);
            out.extend(elsewhere);
            let from_deck = |count, to| effect(attach(Deck, energy(), count, to));
            out.extend(rows([
                ("from `Deck`, `up_to(1)`", from_deck(up_to(1), to())),
                ("from `Deck`, `up_to(2)`", from_deck(up_to(2), to())),
                (
                    "from `Deck`, `up_to(2)`, `one_on_each`",
                    from_deck(up_to(2), one_on_each(benched_pokemon(Yours))),
                ),
                (
                    "from `Deck`, `up_to(5)`, `in_any_way`",
                    from_deck(up_to(5), in_any_way(benched_pokemon(Yours))),
                ),
            ]));
            let moved = |count| {
                let to = all_on_1(pokemon_in_play(Yours));
                effect(attach(AnotherPokemon, energy(), count, to))
            };
            out.extend(rows([
                ("from `AnotherPokemon`, `exactly(1)`", moved(exactly(1))),
                (
                    "from `AnotherPokemon`, `exactly(1)`, to `benched_pokemon(Yours)`",
                    effect(attach(AnotherPokemon, energy(), exactly(1), to())),
                ),
                ("from `AnotherPokemon`, more than 1", moved(up_to(2))),
            ]));
            out
        }),
        word("of_different_types", moves, {
            let found = |n| attach(Deck, energy(), up_to(n), all_on_1(pokemon_in_play(Yours)));
            rows([
                ("all onto a Pokémon", effect(found(2).of_different_types())),
                (
                    "with `first_into_your_hand(1)`",
                    effect(found(2).of_different_types().first_into_your_hand(1)),
                ),
                (
                    "with `first_into_your_hand(2)`, not known",
                    effect(found(3).of_different_types().first_into_your_hand(2)),
                ),
            ])
        }),
        word("first_into_your_hand", moves, {
            let found = |n| attach(Deck, energy(), up_to(n), all_on_1(pokemon_in_play(Yours)));
            rows([
                ("1 of 2", effect(found(2).first_into_your_hand(1))),
                ("2 of 3", effect(found(3).first_into_your_hand(2))),
            ])
        }),
        word("all_on_1", moves, given(all_on_1)),
        word("one_on_each", moves, given(one_on_each)),
        word("in_any_way", moves, given(in_any_way)),
        word("devolve", moves, one(effect(devolve(pokemon())))),
        word(
            "look_at_top",
            moves,
            rows([
                (
                    "`ShuffledIn`",
                    effect(look_at_top(7, supporter(), up_to(1), Hand, ShuffledIn)),
                ),
                (
                    "`OnTheBottom`",
                    effect(look_at_top(2, any_card(), exactly(1), Hand, OnTheBottom)),
                ),
                (
                    "`Discarded`",
                    effect(look_at_top(6, any_card(), exactly(2), Hand, Discarded)),
                ),
                (
                    "`any_number()`",
                    effect(look_at_top(4, supporter(), any_number(), Hand, ShuffledIn)),
                ),
                (
                    "to `Bench`, not known",
                    effect(look_at_top(6, pokemon(), up_to(1), Bench, OnTheBottom)),
                ),
                (
                    "to `this_pokemon()`",
                    effect(look_at_top(
                        4,
                        basic_energy(),
                        up_to(1),
                        this_pokemon(),
                        OnTheBottom,
                    )),
                ),
                (
                    "`any_number()`, `in_any_way(pokemon_in_play(Yours))`",
                    effect(look_at_top(
                        4,
                        energy(),
                        any_number(),
                        in_any_way(pokemon_in_play(Yours)),
                        ShuffledIn,
                    )),
                ),
                (
                    "`up_to(1)`, `all_on_1(benched_pokemon(Yours))`",
                    effect(look_at_top(
                        7,
                        energy(),
                        up_to(1),
                        all_on_1(benched_pokemon(Yours)),
                        ShuffledIn,
                    )),
                ),
                (
                    "`up_to(2)`, `one_on_each(benched_pokemon(Yours))`",
                    effect(look_at_top(
                        7,
                        energy(),
                        up_to(2),
                        one_on_each(benched_pokemon(Yours)),
                        ShuffledIn,
                    )),
                ),
            ]),
        ),
        word("leaves_play", moves, {
            type What = (&'static str, fn() -> Leaving);
            let whats: [What; 6] = [
                ("whole(this_pokemon())", || dsl::whole(this_pokemon())),
                ("attached(energy(), all(), this_pokemon())", || {
                    dsl::attached(energy(), all(), this_pokemon())
                }),
                (
                    "attached(pokemon_tool(), 1, every(pokemon_in_play(Opponents)))",
                    || dsl::attached(pokemon_tool(), 1, every(pokemon_in_play(Opponents))),
                ),
                (
                    "attached(special_energy(), 1, choose(1, pokemon_in_play(Opponents)))",
                    || dsl::attached(special_energy(), 1, choose(1, pokemon_in_play(Opponents))),
                ),
                (
                    "attached(pokemon_tool().or(special_energy()), all(), every(pokemon_in_play(Opponents)))",
                    || {
                        let either = pokemon_tool().or(special_energy());
                        dsl::attached(either, all(), every(pokemon_in_play(Opponents)))
                    },
                ),
                ("the_stadium()", the_stadium),
            ];
            let to = [("Hand", Hand), ("Discard", Discard), ("Deck", Deck)];
            let row = |(w, what): &(&str, fn() -> Leaving)| {
                let what = *what;
                to.map(|(z, zone)| (format!("`{w}` to `{z}`"), effect(leaves_play(what(), zone))))
            };
            whats.iter().flat_map(row).collect()
        }),
        word(
            "whole",
            moves,
            each_of(&sides(), |side| {
                effect(leaves_play(dsl::whole(choose(1, pokemon_in_play(side))), Hand))
            }),
        ),
        word(
            "attached",
            moves,
            each_of(&sides(), |side| {
                effect(leaves_play(
                    dsl::attached(energy(), 1, choose(1, pokemon_in_play(side))),
                    Discard,
                ))
            }),
        ),
        word(
            "the_stadium",
            moves,
            one(effect(leaves_play(the_stadium(), Discard))),
        ),
        word(
            "this_pokemon",
            moves,
            rows([
                (
                    "as a step",
                    effect(leaves_play(dsl::attached(energy(), 1, this_pokemon()), Discard)),
                ),
                (
                    "as a cost",
                    script(only_if(leaves_play(
                        dsl::attached(energy(), 1, this_pokemon()),
                        Discard,
                    ))),
                ),
            ]),
        ),
        word(
            "any_pokemon_in_play",
            moves,
            one(effect(leaves_play(
                dsl::attached(pokemon_tool(), up_to(2), every(any_pokemon_in_play())),
                Discard,
            ))),
        ),
        word(
            "during_this_turn",
            moves,
            continuous_kinds()
                .into_iter()
                .flat_map(|(name, value, c)| {
                    let value = if value.is_empty() {
                        String::new()
                    } else {
                        format!(" ({value})")
                    };
                    let theirs = c.clone().to(opponents_active());
                    [
                        (format!("`{name}`{value}"), effect(during_this_turn(c))),
                        (
                            format!("`{name}`{value} for the opponent's Active"),
                            effect(during_this_turn(theirs)),
                        ),
                    ]
                })
                .collect(),
        ),
        word("unclassified", moves, one(effect(unclassified()))),
        // ---- amounts, as a discard from the hand takes them ----
        word(
            "up_to",
            amounts,
            rows([("`up_to(2)`", effect(discard(Hand, up_to(2))))]),
        ),
        word(
            "exactly",
            amounts,
            rows([("`exactly(2)`", effect(discard(Hand, exactly(2))))]),
        ),
        word("any_number", amounts, one(effect(discard(Hand, any_number())))),
        word(
            "all",
            amounts,
            one(effect(leaves_play(
                dsl::attached(energy(), all(), this_pokemon()),
                Discard,
            ))),
        ),
        word(
            "opponents_benched_pokemon",
            amounts,
            one(effect(draw(1).for_each(opponents_benched_pokemon()))),
        ),
        word("card_discarded", amounts, one(from_discards())),
        // ---- conditions ----
        word("in_play_named", conditions, one(condition(in_play_named("X")))),
        word("in_play", conditions, one(condition(in_play(pokemon().tera())))),
        word(
            "more_prizes_than_opponent",
            conditions,
            one(condition(more_prizes_than_opponent())),
        ),
        word(
            "on_bench",
            conditions,
            one(condition(in_play_named("X").on_bench())),
        ),
        word(
            "stadium_in_play",
            conditions,
            one(condition(stadium_in_play("X"))),
        ),
        word(
            "opponents_active_is",
            conditions,
            one(condition(opponents_active_is(any_card()))),
        ),
        word("put_any_in_deck", conditions, one(condition(put_any_in_deck()))),
        word(
            "opponent_has_prizes_at_most",
            conditions,
            one(condition(opponent_has_prizes_at_most(3))),
        ),
        word("drew_any", conditions, one(condition(drew_any()))),
        word("you_switched", conditions, one(condition(you_switched()))),
        word(
            "attached_to_your_active",
            conditions,
            one(condition(attached_to_your_active())),
        ),
        word(
            "this_pokemon_is_active",
            conditions,
            one(condition(this_pokemon_is_active())),
        ),
        word(
            "this_pokemon_has_energy",
            conditions,
            each_of(&types(), |t| condition(this_pokemon_has_energy(t))),
        ),
        word(
            "prizes_remaining",
            conditions,
            one(condition(prizes_remaining(6))),
        ),
        word(
            "opponent_has_prizes",
            conditions,
            one(condition(opponent_has_prizes(2))),
        ),
        word(
            "knocked_out_during_opponents_last_turn",
            conditions,
            one(condition(knocked_out_during_opponents_last_turn())),
        ),
        word(
            "knocked_out_during_opponents_last_turn_of",
            conditions,
            one(condition(knocked_out_during_opponents_last_turn_of(pokemon()))),
        ),
        word(
            "you_played_this_turn",
            conditions,
            one(condition(you_played_this_turn(supporter()))),
        ),
        // ---- damage, Special Conditions, the next turn ----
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
            "move_damage_counters",
            damage,
            one(effect(moving(pokemon_in_play(Yours), pokemon_in_play(Opponents)))),
        ),
        word(
            "from_1_pokemon",
            damage,
            one(unread(
                effect(moving(pokemon_in_play(Yours), pokemon_in_play(Opponents)).from_1_pokemon()),
                effect(moving(pokemon_in_play(Yours), pokemon_in_play(Opponents))),
                HOW_MUCH,
            )),
        ),
        word("damage_to", damage, one(effect(damage_to(100, theirs())))),
        word(
            "damage_to_for_each",
            damage,
            one(effect(damage_to_for_each(
                10,
                prize_cards_your_opponent_took(),
                theirs(),
            ))),
        ),
        word(
            "choose",
            damage,
            each_of(&sides(), |side| done_to(choose(1, benched_pokemon(side)))),
        ),
        word(
            "every",
            damage,
            each_of(&sides(), |side| done_to(every(benched_pokemon(side)))),
        ),
        word(
            "with_damage_counters",
            damage,
            one(done_to(theirs().with_damage_counters())),
        ),
        word("pokemon_in_play", damage, which_pokemon(pokemon_in_play)),
        word("benched_pokemon", damage, which_pokemon(benched_pokemon)),
        word("active_pokemon", damage, which_pokemon(active_pokemon)),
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
                during_opponents_next_turn(less_retreat()).on_the_defending_pokemon(),
            )),
        ),
        word(
            "opponents_active_is_now",
            damage,
            each_of(&special_conditions(), |c| effect(opponents_active_is_now(c))),
        ),
        word(
            "your_active_is_now",
            damage,
            each_of(&special_conditions(), |c| effect(your_active_is_now(c))),
        ),
        // ---- continuous effects: a Retreat Cost's, where a word is written on one ----
        word(
            "attack_damage",
            cont,
            one(continuous(prize_cards(1).if_knocked_out_by(attack_damage()))),
        ),
        word(
            "used_by",
            cont,
            one(continuous(
                prize_cards(1).if_knocked_out_by(attack_damage().used_by(pokemon().tera())),
            )),
        ),
        word(
            "if_knocked_out_by",
            cont,
            one(continuous(prize_cards(-1).if_knocked_out_by(attack_damage()))),
        ),
        word("holder", cont, one(on(holder()))),
        word(
            "your_pokemon",
            cont,
            one(unread(on(your_pokemon()), on(holder()), WHOSE)),
        ),
        word(
            "your_benched_pokemon",
            cont,
            rows([
                ("any", on(your_benched_pokemon())),
                (
                    "`.that(filter)`",
                    on(your_benched_pokemon().that(basic_pokemon())),
                ),
            ]),
        ),
        word("opponents_active", cont, one(on(opponents_active()))),
        word(
            "each_pokemon_in_play",
            cont,
            one(unread(on(each_pokemon_in_play()), on(holder()), WHOSE)),
        ),
        word(
            "your_opponent",
            cont,
            one(unread(
                continuous(cant_play_ace_spec().to(your_opponent())),
                continuous(cant_play_ace_spec()),
                WHOSE,
            )),
        ),
        word(
            "that",
            cont,
            rows([
                (
                    "on the player's Pokémon",
                    on(your_pokemon().that(basic_pokemon())),
                ),
                (
                    "on the opponent's Active",
                    on(opponents_active().that(basic_pokemon())),
                ),
                (
                    "on `damage_to`'s Pokémon",
                    done_to(theirs().that(basic_pokemon())),
                ),
            ]),
        ),
        word(
            "that_is",
            cont,
            one(on(your_pokemon().that_is(has_energy_attached()))),
        ),
        word(
            "to",
            cont,
            rows([
                ("the opponent's Active", on(opponents_active())),
                ("any other", unread(on(your_pokemon()), on(holder()), WHOSE)),
            ]),
        ),
        word(
            "when_holder",
            cont,
            one(continuous(less_retreat().when_holder(basic_pokemon()))),
        ),
        word("of_attack", cont, {
            let own = attack_cost(less(&[Colorless])).of_attack("X");
            let mut with = pokemon_file(None, Vec::new());
            with.continuous = crate::cards::sourced(Source::Ability, own);
            one(in_force(with))
        }),
        word(
            "provides",
            cont,
            each_of(&types(), |t| {
                unread(
                    provided_energy(provides(t)),
                    provided_energy(provides(Colorless)),
                    pays,
                )
            }),
        ),
        word(
            "provides_every_type",
            cont,
            each_of(&[("1", 1), ("2", 2)], |n| {
                let one = provided_energy(provides(Colorless));
                unread(provided_energy(provides_every_type(n)), one, pays)
            }),
        ),
        word(
            "and",
            cont,
            one(unread(
                provided_energy(provides(Colorless).and(Colorless)),
                provided_energy(provides(Colorless)),
                pays,
            )),
        ),
    ];
    for (name, is) in [
        ("in_the_active_spot", in_the_active_spot()),
        ("has_a_tool_attached", has_a_tool_attached()),
        ("has_energy_attached", has_energy_attached()),
    ] {
        out.push(word(name, cont, one(continuous(less_retreat().while_holder(is)))));
    }
    out.push(word(
        "while_holder",
        cont,
        one(continuous(less_retreat().while_holder(in_the_active_spot()))),
    ));
    for (name, change) in [
        ("more", more(&[Colorless])),
        ("less", less(&[Colorless])),
        ("set", set(&[])),
    ] {
        out.push(word(
            name,
            cont,
            rows([
                ("in `retreat_cost`", continuous(retreat_cost(change.clone()))),
                ("in `attack_cost`", continuous(attack_cost(change))),
            ]),
        ));
    }
    // Several values of one word (`hp(30)`, `hp(-30)`), one after the other.
    for (name, value, c) in continuous_kinds() {
        let read = (value.to_string(), continuous(c));
        match out.last_mut().filter(|last| last.name == name) {
            Some(last) => last.rows.push(read),
            None => out.push(word(name, cont, vec![read])),
        }
    }
    out.extend(
        counters_on()
            .into_iter()
            .map(|(name, on)| word(name, damage, one(on_play(on)))),
    );
    out.extend(
        damage_counts()
            .into_iter()
            .map(|(name, c)| word(name, amounts, counted(c))),
    );
    for (name, read) in filters() {
        // A filter word that is also a key of `card!` (`item`, `supporter`, `energy`): one word,
        // its rows labelled.
        match out.iter_mut().find(|o| o.name == name) {
            Some(key) => {
                key.rows
                    .iter_mut()
                    .for_each(|row| row.0 = format!("`{name}:` in `card!`"));
                key.rows.extend(
                    read.into_iter()
                        .map(|(_, r)| (format!("`{name}()`, a filter"), r)),
                );
            }
            None => out.push(word(name, filter_words, read)),
        }
    }
    out
}

// ---- the file ------------------------------------------------------------------------------

fn show(row: &Row) -> String {
    match row {
        Row::Read(what) => what.clone(),
        Row::Nothing(why) => format!("nothing: {why}"),
        Row::NotKnown(NotKnown {
            what, wholly: true, ..
        }) => format!("**not known**: {what}"),
        Row::NotKnown(NotKnown { what, .. }) => {
            format!("**not known**, though the rest of the part counts: {what}")
        }
        Row::ReadBut(read, NotKnown { what, .. }) => format!("{read}; **not known**: {what}"),
    }
}

/// How a word is read over all its values.
#[derive(Clone, Copy, PartialEq)]
enum Sum {
    Read,
    Nothing,
    /// Of some value nothing is known.
    NotKnown,
    /// Of some value what it may bring besides isn't known.
    Partly,
}

fn sum(rows: &[(String, Row)]) -> Sum {
    let any = |is: fn(&Row) -> bool| rows.iter().any(|(_, r)| is(r));
    if any(|r| matches!(r, Row::NotKnown(n) if n.wholly)) {
        Sum::NotKnown
    } else if any(|r| matches!(r, Row::NotKnown(_) | Row::ReadBut(..))) {
        Sum::Partly
    } else if any(|r| matches!(r, Row::Read(_))) {
        Sum::Read
    } else {
        Sum::Nothing
    }
}

fn status(rows: &[(String, Row)]) -> &'static str {
    let unknown = rows.iter().filter(|(_, r)| matches!(r, Row::NotKnown(_))).count();
    match sum(rows) {
        Sum::Read => "read",
        Sum::Nothing => "nothing",
        Sum::NotKnown | Sum::Partly if unknown == rows.len() => "not known",
        Sum::Partly if unknown == 0 => "read, but for a Knock Out it may bring",
        Sum::NotKnown | Sum::Partly => "not known for some values",
    }
}

fn counts<'a>(words: impl IntoIterator<Item = &'a Listed>) -> String {
    let sums: Vec<Sum> = words.into_iter().map(|w| sum(&w.rows)).collect();
    let n = |sum: Sum| sums.iter().filter(|s| **s == sum).count();
    format!(
        "{} words: {} read, {} needing nothing, {} not known for some value",
        sums.len(),
        n(Sum::Read),
        n(Sum::Nothing),
        n(Sum::NotKnown) + n(Sum::Partly)
    )
}

/// The rows as list items: the values read the same together, their labels joined.
fn items(rows: &[(String, Row)]) -> Vec<(String, &Row)> {
    let mut out: Vec<(Vec<&str>, &Row)> = Vec::new();
    for (label, row) in rows {
        match out.iter_mut().find(|(_, r)| *r == row) {
            Some((labels, _)) => labels.push(label),
            None => out.push((vec![label], row)),
        }
    }
    let joined = |labels: Vec<&str>| {
        labels
            .into_iter()
            .filter(|l| !l.is_empty())
            .collect::<Vec<_>>()
            .join(", ")
    };
    out.into_iter()
        .map(|(labels, row)| {
            let alike = labels.len() > 1 && matches!(row, Row::Read(_));
            let note = if alike {
                " (read alike: which one isn't read)"
            } else {
                ""
            };
            (format!("{}{note}", joined(labels)), row)
        })
        .collect()
}

/// The list's text.
fn render() -> String {
    let words = listed();
    let mut out = String::from(HEADER);
    let partly = words.iter().filter(|w| sum(&w.rows) == Sum::Partly).count();
    writeln!(
        out,
        "**{}** ({partly} of those only for what they may bring besides what is read).\n\n## Not known\n",
        counts(&words)
    )
    .unwrap();
    for w in &words {
        for (labels, row) in items(&w.rows) {
            if matches!(row, Row::NotKnown(_) | Row::ReadBut(..)) {
                let labels = if labels.is_empty() {
                    labels
                } else {
                    format!(" {labels}")
                };
                writeln!(out, "- `{}`{labels}: {}", w.name, show(row)).unwrap();
            }
        }
    }
    writeln!(out, "\n## Every word\n").unwrap();
    for (g, (title, about)) in GROUPS.iter().enumerate() {
        let mut in_group: Vec<&Listed> = words.iter().filter(|w| w.group == g).collect();
        in_group.sort_by_key(|w| w.name);
        let counts = counts(in_group.iter().copied());
        writeln!(
            out,
            "<details>\n<summary><b>{title}</b> ({counts})</summary>\n\n{about}\n"
        )
        .unwrap();
        for w in in_group {
            let status = status(&w.rows);
            writeln!(
                out,
                "<details>\n<summary><code>{}</code>: {status}</summary>\n",
                w.name
            )
            .unwrap();
            for (labels, row) in items(&w.rows) {
                let labels = if labels.is_empty() {
                    labels
                } else {
                    format!("{labels}: ")
                };
                writeln!(out, "- {labels}{}", show(row)).unwrap();
            }
            writeln!(out, "\n</details>\n").unwrap();
        }
        writeln!(out, "</details>\n").unwrap();
    }
    writeln!(
        out,
        "## The game's own actions\n\nPlays in the same form as a card's (`GAME`).\n"
    )
    .unwrap();
    for play in GAME.iter() {
        let mut said = vec![header(play)];
        said.extend(all_done(play));
        writeln!(out, "- {}", all_of(&said)).unwrap();
    }
    out
}

const HEADER: &str = "# How every card word is read

Every word of the card DSL, as card files write it (the `card!` keys and every `pub fn` of
`solver/src/cards/dsl.rs`), as the forward search's relevance reads it
([ADR 0009](../../../docs/adr/0009-solver-pillars.md), \"One list of how every word is read\";
[the forward search](../../../docs/forward-search.md)). Written by the test in `tests/words.rs` from the
descriptions in `describe.rs`: don't edit it by hand. The test fails when this file is stale or a
public word has no row.

Each row is a value of the word's fields, and what its description says:

- the cards it **moves**, what it **changes**, what it **needs** or reads, and, for a play, where it is
  used from, what sets it off and its limits;
- **nothing**, and why;
- **not known**: what is missing. The part of a card that uses it isn't supported: it is left out and the
  answer names it. Where the rest of the part counts, only what it may bring besides is named.

What a card may do now, what it costs and which cards it takes at least are the engine's.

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
    let rows: BTreeSet<String> = listed().iter().map(|w| w.name.to_string()).collect();
    (
        public.difference(&rows).cloned().collect(),
        rows.difference(&public).cloned().collect(),
    )
}

fn source(path: &str) -> String {
    let at = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(path);
    std::fs::read_to_string(&at).unwrap_or_else(|e| panic!("{}: {e}", at.display()))
}

#[test]
fn every_public_word_has_its_rows_once() {
    let (no_row, no_word) = missing(&source("src/cards/dsl.rs"), &source("src/cards/mod.rs"));
    assert!(no_row.is_empty(), "public DSL words with no row: {no_row:?}");
    assert!(no_word.is_empty(), "rows of no public DSL word: {no_word:?}");
    let words = listed();
    assert!(words.iter().all(|w| !w.rows.is_empty()));
    let names: BTreeSet<&str> = words.iter().map(|w| w.name).collect();
    assert_eq!(names.len(), words.len(), "a word listed twice");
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

/// What isn't known of a card file's parts is on the list, in the same words: nothing the player
/// is told isn't known is missing from it. Several words share a text, so this can't tell which of
/// them has it: that the rows are the descriptions is `the_list_is_current`'s.
#[test]
fn what_isnt_known_of_any_card_is_on_the_list() {
    let words = listed();
    let on_the_list = |n: &NotKnown| {
        words.iter().any(|w| {
            w.rows
                .iter()
                .any(|(_, r)| matches!(r, Row::NotKnown(m) | Row::ReadBut(_, m) if m == n))
        })
    };
    let mut some = 0;
    for def in cards::defs() {
        let (name, text) = (def.name, described(def));
        let plays = text
            .plays
            .iter()
            .flat_map(|p| p.not_known().into_iter().chain(p.watching_not_known()));
        let lasting = text.lasting.iter().filter_map(|l| l.not_known);
        for not_known in plays
            .chain(lasting)
            .chain(text.later.iter().map(|(_, n)| *n))
            .chain(text.attack_costs.iter().map(|(_, n)| *n))
        {
            some += 1;
            assert!(on_the_list(&not_known), "{name}: {not_known:?}");
        }
    }
    assert!(some > 0);
}

/// Writes the list; fails when it was stale (run again, and commit the file).
#[test]
fn the_list_is_current() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/solver/words.md");
    let now = render();
    let before = std::fs::read_to_string(&path)
        .unwrap_or_default()
        .replace("\r\n", "\n");
    if before != now {
        std::fs::write(&path, &now).unwrap();
    }
    assert!(before == now, "the list was stale: written, check and commit it");
}

/// Every filter word there is, from the list of words: a blank card passes when nothing the filter requires has to
/// be printed on the card.
#[test]
fn a_blank_card_passes_only_the_filters_that_require_nothing_printed() {
    let passes = [
        "any_card",
        "without_rule_box",
        "without_abilities",
        "except_named",
        "not_of_type",
    ];
    let blank = crate::card_data::Card::blank();
    let mut wrong = Vec::new();
    for (word, values) in every_filter() {
        for (value, filter) in values {
            if filter.passes(blank) != passes.contains(&word) {
                wrong.push(format!("{word} {value}: {}", filter.passes(blank)));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
