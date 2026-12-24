//! Playing a Trainer, using an Ability or the Stadium, and an attach trigger: whether the player can,
//! and the steps of the card's script (`effect.rs` runs each).
//!
//! Playing an Item or Supporter: `playCard`, the card moves to pending, its script's costs
//! and steps run (pausing at choices and chance), then it moves to the discard pile and the
//! action ends. A Supporter is one per turn, and not on the first player's turn 1.
//!
//! Using an activated Ability: `useAbility` names the Pokémon, and its script's steps run.

use crate::card_data::{Card, Kind, has_in_name};
use crate::cards::dsl::UsedFrom;
use crate::cards::{self, Ability, CardEffect, PokemonEffect, Script};
use crate::game::action::{ActionKind, ChangeKind, Zone};
use crate::game::queries::{
    abilities_used_this_turn, ability_named_used_this_turn, going_firsts_first_turn,
    stadium_played_this_turn, stadium_used_this_turn, supporter_played_this_turn, tool_limit,
    used_from_the_hand_this_turn,
};
use crate::game::{Id, Player};

use super::effect::{Effect, can_pay, condition_met, does_nothing, one_card};
use super::setup::at;
use super::{Choice, ChoiceKind, EngineError, Input, Pause, Pick, Reason, Session, Step};

/// The effect of a card from the hand, if it has a card file.
fn effect(s: &Session, card: Id) -> Option<&'static CardEffect> {
    let data = s.card(card)?;
    Some(&cards::of(&data.id)?.effect)
}

/// An Item's or Supporter's script: its card file's, or none (blank) for one without a card
/// file (`docs/engine.md`, "Unsupported cards").
fn script(s: &Session, card: Id) -> &'static Script {
    static BLANK: Script = Script {
        conditions: Vec::new(),
        costs: Vec::new(),
        steps: Vec::new(),
        rules: crate::cards::dsl::AttackRules {
            unless: None,
            no_weakness_or_resistance: false,
            no_effects_on_defending: false,
        },
        first_turn_going_first: false,
    };
    effect(s, card).and_then(CardEffect::script).unwrap_or(&BLANK)
}

/// Whether the player can play this Trainer now. Reads only what the player can see.
pub(super) fn check_play(s: &Session, player: Player, card: Id) -> Result<(), Reason> {
    let me = &s.state.players[player as usize];
    if !me.hand.contains(&card) {
        return Err(Reason::NotInHand);
    }
    let Some(data) = s.card(card).filter(|c| c.kind == Kind::Trainer) else {
        return Err(Reason::NotATrainer);
    };
    if data.ace_spec
        && let Some(reason) = crate::engine::continuous::ace_spec_restricted(s, player)
    {
        return Err(reason);
    }
    if data.trainer.as_deref() == Some("Item") && crate::engine::lockout::lockouts(s, player).items {
        return Err(Reason::ItemsLockedOut);
    }
    if data.is_stadium() {
        return check_stadium(s, player, data);
    }
    if data.is_tool() {
        if tool_targets(s, player).is_empty() {
            return Err(Reason::NoRoomForTool);
        }
        return Ok(());
    }
    if data.is_supporter() {
        if going_firsts_first_turn(&s.state) && !script(s, card).first_turn_going_first {
            return Err(Reason::FirstTurnGoingFirst);
        }
        if supporter_played_this_turn(&s.state, s.cards, player) {
            return Err(Reason::SupporterAlreadyPlayed);
        }
    }
    check_script(s, player, card, script(s, card))
}

/// A Stadium (none has an effect yet): one per turn, and not while a Stadium with the same
/// name is in play.
fn check_stadium(s: &Session, player: Player, card: &Card) -> Result<(), Reason> {
    if stadium_played_this_turn(&s.state, s.cards, player) {
        return Err(Reason::StadiumAlreadyPlayed);
    }
    if s.state
        .stadium
        .iter()
        .any(|&id| s.card(id).is_some_and(|c| c.name == card.name))
    {
        return Err(Reason::SameStadiumInPlay);
    }
    Ok(())
}

/// The player's Pokémon in play (by bottom card) with room for another Tool (none has an
/// effect yet), the Active first.
fn tool_targets(s: &Session, player: Player) -> Vec<Id> {
    let me = &s.state.players[player as usize];
    me.active
        .iter()
        .chain(&me.bench)
        .filter(|pk| {
            let tools = pk
                .attached
                .iter()
                .filter(|&&id| s.card(id).is_some_and(Card::is_tool))
                .count();
            tools < tool_limit(&s.state, pk.stack[0])
        })
        .map(|pk| pk.stack[0])
        .collect()
}

/// The Ability of the player's Pokémon that `pokemon` is part of (its top card's), if it has
/// a card file, is used in play and no restriction removed it (the Has Ability query); or that of the
/// card `pokemon` in their hand, if it is used from there (no restriction reaches it: they read Pokémon
/// in play).
pub(super) fn ability(s: &Session, player: Player, pokemon: Id) -> Result<&'static Ability, Reason> {
    let me = &s.state.players[player as usize];
    let pk = me
        .active
        .iter()
        .chain(&me.bench)
        .find(|pk| pk.stack.contains(&pokemon));
    let Some(pk) = pk else {
        return ability_from_hand(s, player, pokemon).ok_or(Reason::NotInPlay);
    };
    let top = pk
        .stack
        .last()
        .and_then(|&id| s.card(id))
        .ok_or(Reason::NoAbility)?;
    if top.abilities.is_empty() {
        return Err(Reason::NoAbility);
    }
    if let Some(reason) = crate::engine::continuous::ability_removed(s, pk.stack[0]) {
        return Err(reason);
    }
    let ability = ability_of(top).ok_or(Reason::AbilityUnsupported)?;
    match ability.used_from {
        UsedFrom::InPlay => Ok(ability),
        UsedFrom::Hand => Err(Reason::NotInHand),
    }
}

/// The Ability this card's file gives it, wherever it is used from.
fn ability_of(card: &Card) -> Option<&'static Ability> {
    match &cards::of(&card.id)?.effect {
        CardEffect::Pokemon(PokemonEffect { ability, .. }) => ability.as_ref(),
        _ => None,
    }
}

/// The Ability of a card in the player's hand, if its card file says it is used from there.
pub(super) fn ability_from_hand(s: &Session, player: Player, card: Id) -> Option<&'static Ability> {
    if !s.state.players[player as usize].hand.contains(&card) {
        return None;
    }
    ability_of(s.card(card)?).filter(|ability| ability.used_from == UsedFrom::Hand)
}

/// Whether anything on the table still reads that the player's Pokémon `pokemon` is part of
/// used its Ability this turn: its once-a-turn limit, unless a limit on the player ("You
/// can't use more than 1 Lunar Cycle Ability each turn") covers the Ability itself, which
/// already stops every use the mark would. `None` when the Ability has no card file.
pub(super) fn use_mark_read(s: &Session, player: Player, pokemon: Id) -> Option<bool> {
    let ability = ability(s, player, pokemon).ok()?;
    let me = &s.state.players[player as usize];
    let name = me
        .active
        .iter()
        .chain(&me.bench)
        .find(|pk| pk.stack.contains(&pokemon))
        .and_then(|pk| pk.stack.last())
        .and_then(|&top| s.card(top))
        .and_then(|c| c.abilities.first())
        .map(|a| a.name.as_str())
        .unwrap_or_default();
    let covered = ability
        .one_per_turn_named
        .is_some_and(|part| has_in_name(name, part));
    Some(ability.once_per_turn && !covered)
}

/// Whether the player can use the Ability of their Pokémon that `pokemon` is part of now, or of the card
/// `pokemon` in their hand.
/// Reads only what the player can see.
pub(super) fn check_ability(s: &Session, player: Player, pokemon: Id) -> Result<(), Reason> {
    let ability = ability(s, player, pokemon)?;
    if ability.trigger.is_some() {
        return Err(Reason::TriggeredAbility);
    }
    check_use(s, player, pokemon, ability)
}

/// Whether the player's Pokémon that `pokemon` is part of can use its Ability now, whether
/// by a command or as it fires: its limits, then its script's conditions.
pub(super) fn check_use(s: &Session, player: Player, pokemon: Id, ability: &Ability) -> Result<(), Reason> {
    let bottom = crate::engine::turn::bottom(s, player, pokemon);
    let used = || match ability.used_from {
        UsedFrom::InPlay => abilities_used_this_turn(&s.state),
        UsedFrom::Hand => used_from_the_hand_this_turn(&s.state),
    };
    if ability.once_per_turn && used().contains(&bottom) {
        return Err(Reason::AbilityAlreadyUsed);
    }
    if let Some(part) = ability.one_per_turn_named
        && ability_named_used_this_turn(&s.state, s.cards, player, part)
    {
        return Err(Reason::NamedAbilityUsed);
    }
    check_script(s, player, bottom, &ability.script)
}

/// A script's costs and conditions, and whether it would do anything. `source` is the
/// played card (pending, so not one of the hand's "other" cards) or the Pokémon using it.
fn check_script(s: &Session, player: Player, source: Id, script: &Script) -> Result<(), Reason> {
    if !super::unstated::is_stated(s, player, script) {
        return Err(Reason::NotStated);
    }
    if !script.conditions.iter().all(|c| c.holds(s, player, source)) {
        return Err(Reason::ConditionNotMet);
    }
    for cost in &script.costs {
        if !can_pay(s, player, source, cost) {
            return Err(Reason::ConditionNotMet);
        }
    }
    if !script.steps.iter().all(|e| condition_met(s, player, e)) {
        return Err(Reason::ConditionNotMet);
    }
    if script_does_nothing(s, player, source, script) {
        return Err(Reason::WouldHaveNoEffect);
    }
    Ok(())
}

/// Whether what both players can see shows every step of a script would do nothing.
pub(super) fn script_does_nothing(s: &Session, player: Player, source: Id, script: &Script) -> bool {
    let nothing = |(i, e): (usize, &Effect)| does_nothing(s, player, source, &script.steps[..i], e);
    !script.steps.is_empty() && script.steps.iter().enumerate().all(nothing)
}

/// The steps of a checked `PlayCard`.
pub(super) fn play_steps(s: &Session, player: Player, card: Id) -> Vec<Step> {
    if s.card(card).is_some_and(Card::is_stadium) {
        return vec![Step::PlayStadium { player, card }];
    }
    if s.card(card).is_some_and(Card::is_tool) {
        return vec![Step::PlayTool { player, card }];
    }
    let script = script(s, card);
    let mut steps = vec![Step::PlayTrainer { player, card }];
    steps.extend(
        script
            .costs
            .iter()
            .chain(&script.steps)
            .map(|effect| Step::Effect {
                player,
                effect: effect.clone(),
            }),
    );
    steps.push(Step::TrainerDone { card });
    steps
}

/// The script a player runs by using the Stadium in play, and the Stadium's card.
pub(super) fn stadium_use(s: &Session) -> Result<(Id, &'static Script), Reason> {
    let &card = s.state.stadium.last().ok_or(Reason::NoStadium)?;
    let script = s
        .card(card)
        .and_then(|c| cards::of(&c.id))
        .and_then(|def| def.stadium_use.as_ref())
        .ok_or(Reason::StadiumUnsupported)?;
    Ok((card, script))
}

/// Whether the player can use the Stadium in play now: once during each player's turn (that
/// Stadium; a Stadium played after it is another card), then its script's conditions. Not an
/// Ability: what stops Abilities doesn't stop it.
pub(super) fn check_stadium_use(s: &Session, player: Player) -> Result<(), Reason> {
    let (card, script) = stadium_use(s)?;
    if stadium_used_this_turn(&s.state, player, card) {
        return Err(Reason::StadiumAlreadyUsed);
    }
    check_script(s, player, card, script)
}

/// The steps of a checked `UseStadium`.
pub(super) fn stadium_steps(s: &Session, player: Player) -> Vec<Step> {
    let (card, script) = stadium_use(s).expect("checked");
    let mut steps = vec![Step::UseStadium { player, card }];
    steps.extend(
        script
            .costs
            .iter()
            .chain(&script.steps)
            .map(|effect| Step::Effect {
                player,
                effect: effect.clone(),
            }),
    );
    steps.push(Step::Finish);
    steps
}

/// The steps of a checked `UseAbility`.
pub(super) fn ability_steps(s: &Session, player: Player, pokemon: Id) -> Vec<Step> {
    let script = &ability(s, player, pokemon).expect("checked").script;
    let pokemon = crate::engine::turn::bottom(s, player, pokemon);
    let mut steps = vec![Step::UseAbility { player, pokemon }];
    steps.extend(
        script
            .costs
            .iter()
            .chain(&script.steps)
            .map(|effect| Step::Effect {
                player,
                effect: effect.clone(),
            }),
    );
    steps.push(Step::Finish);
    steps
}

/// The steps of an attach trigger that fires (`docs/engine.md`, "Attach trigger"): the
/// Energy `card` just attached from the hand by `attachEnergy`, whose action is still open,
/// to the Pokémon `onto` (any card of it). Empty when the card has no attach trigger or the
/// Pokémon's top card doesn't pass its `onto`, or when what both players can see shows its
/// script would do nothing (the same check as cards and Abilities: Telepathic Psychic Energy
/// with a full Bench neither searches nor shuffles); else its script, then the end of the
/// action.
pub(super) fn attach_steps(s: &Session, player: Player, card: Id, onto: Id) -> Vec<Step> {
    let trigger = match effect(s, card) {
        Some(CardEffect::Energy(energy)) => energy.on_attach.as_ref(),
        _ => None,
    };
    let Some(trigger) = trigger else {
        return Vec::new();
    };
    let me = &s.state.players[player as usize];
    let top = me
        .active
        .iter()
        .chain(&me.bench)
        .find(|pk| pk.stack.contains(&onto))
        .and_then(|pk| s.card(*pk.stack.last()?));
    if !trigger
        .onto
        .as_ref()
        .is_none_or(|f| top.is_some_and(|c| f.passes(c)))
    {
        return Vec::new();
    }
    let script = &trigger.script;
    if script_does_nothing(s, player, card, script) {
        return Vec::new();
    }
    let mut steps: Vec<Step> = script
        .costs
        .iter()
        .chain(&script.steps)
        .map(|effect| Step::Effect {
            player,
            effect: effect.clone(),
        })
        .collect();
    steps.push(Step::Finish);
    steps
}

pub(super) fn exec(s: &mut Session, step: Step) -> Result<Option<Pause>, EngineError> {
    match step {
        Step::PlayTrainer { player, card } => {
            s.begin(ActionKind::PlayCard { player, card })?;
            s.change(ChangeKind::Move {
                cards: vec![card],
                to: at(Zone::Pending),
            })?;
            Ok(None)
        }
        Step::PlayStadium { player, card } => {
            let old = s.state.stadium.clone();
            s.begin(ActionKind::PlayCard { player, card })?;
            s.change(ChangeKind::Move {
                cards: vec![card],
                to: at(Zone::Stadium),
            })?;
            // The Stadium it replaces goes to its owner's discard pile.
            if !old.is_empty() {
                s.change(ChangeKind::Move {
                    cards: old,
                    to: at(Zone::Discard),
                })?;
            }
            s.finish()?;
            Ok(None)
        }
        Step::PlayTool { player, .. } => {
            let targets = s.listed(|| tool_targets(s, player));
            let choice = Choice {
                player,
                kind: ChoiceKind::InPlay,
                options: targets.into_iter().map(Pick::Card).collect(),
                min: 1,
                max: 1,
                only: Vec::new(),
                alike: Vec::new(),
            };
            s.wait(step, Pause::Choice(choice))
        }
        Step::UseAbility { player, pokemon } => {
            s.begin(ActionKind::UseAbility { player, pokemon })?;
            Ok(None)
        }
        Step::UseStadium { player, card } => {
            s.begin(ActionKind::UseStadium { player, card })?;
            Ok(None)
        }
        Step::TrainerDone { card } => {
            s.change(ChangeKind::Move {
                cards: vec![card],
                to: at(Zone::Discard),
            })?;
            s.finish()?;
            Ok(None)
        }
        step => unreachable!("{step:?} isn't a step of playing a card"),
    }
}

/// A Tool's step, given the Pokémon chosen for it.
pub(super) fn resume(s: &mut Session, step: Step, input: Input) -> Result<(), EngineError> {
    match step {
        Step::PlayTool { player, card } => attach_tool(s, player, card, one_card(input)),
        step => unreachable!("{step:?} doesn't wait for a choice"),
    }
}

/// A Tool played from the hand onto one of the player's Pokémon: one `playCard` action.
fn attach_tool(s: &mut Session, player: Player, card: Id, onto: Id) -> Result<(), EngineError> {
    s.begin(ActionKind::PlayCard { player, card })?;
    s.change(ChangeKind::Move {
        cards: vec![card],
        to: at(Zone::Attached { on: onto }),
    })?;
    s.finish()
}
