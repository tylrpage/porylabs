//! Triggered effects (`docs/engine.md`, "Effect kinds", "Trigger points"): Abilities that
//! fire by themselves on what an action did, rather than by a command, the "is damaged by an
//! attack" triggers of Tools and Special Energy (`DamagedTrigger`), and a Stadium's "put onto
//! a Bench" trigger (`BenchTrigger`).
//!
//! Which triggers are waiting is worked out from the history, as the rest of the turn is:
//! the ones the latest action fired, less those resolved since (their `useAbility`, or a
//! card's `trigger`) or declined ("you may", which leaves no action), and less those that
//! can't be used now (a limit reached by an earlier one, or a script that would do nothing). They resolve before the check ladder. A player with
//! several at once chooses the order (a `TriggerOrder` choice); the turn player's resolve
//! first.

use crate::game::action::{ActionKind, ChangeKind, Zone};
use crate::game::queries::{moves_away, pokemon_now};
use crate::game::state::Step as HistoryStep;
use crate::game::{Id, Player};

use crate::cards::{self, BenchTrigger, DamagedTrigger, Script};
use crate::game::state::State;

use super::Filter;
use super::playing::{ability, ability_steps, check_use, script_does_nothing};
use super::{Choice, ChoiceKind, EngineError, Input, Pause, Pick, Session, Step};

/// What makes a triggered effect fire.
#[derive(Clone, Debug, PartialEq)]
pub enum Trigger {
    /// "When … a Pokémon is put onto a Bench" (`PutOntoBench`): the one trigger for a Pokémon
    /// put onto a Bench, whatever card watches it (a Pokémon's Ability, a Stadium).
    PutOntoBench(PutOntoBench),
    /// "When you play this Pokémon from your hand to evolve 1 of your Pokémon": an `evolve`
    /// of it, or a card effect putting it from the hand onto a Pokémon (Rare Candy, owner
    /// 2026-12-04).
    PlayedFromHandToEvolve,
}

/// "When a Pokémon is put onto a Bench": what the watching card watches for. It fires once for
/// each Pokémon an action puts onto a Bench during a turn (never in the setup) that passes all
/// four fields; a Pokémon that was already in play and moves to the Bench (a switch) isn't put
/// onto it. The watching card's script acts on that Pokémon (`on_that_pokemon()`).
#[derive(Clone, Debug, PartialEq)]
pub struct PutOntoBench {
    /// Whose Bench: the watching card's owner's, or either player's.
    pub whose: BenchOf,
    /// Which Pokémon: the watching Pokémon itself, or any whose card passes a filter.
    pub which: BenchedPokemon,
    /// From where: played from the hand (a `playBasic`), or put there from any zone.
    pub from: BenchedFrom,
    /// When: any time, or only during the turn of the player whose Bench it is.
    pub when: BenchedWhen,
}

/// Whose Bench a `PutOntoBench` watches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BenchOf {
    /// "onto your Bench": the watching card's owner's.
    Yours,
    /// "any player … onto their Bench": either player's.
    Either,
}

/// Which Pokémon a `PutOntoBench` watches.
#[derive(Clone, Debug, PartialEq)]
pub enum BenchedPokemon {
    /// "this Pokémon": the watching Pokémon itself.
    This,
    /// "a Basic non-Darkness Pokémon": one whose card passes the filter.
    Passing(Filter),
}

/// From where a `PutOntoBench` watches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BenchedFrom {
    /// "play … from your hand onto your Bench": moved to the Bench by a `playBasic`. An effect
    /// that puts it onto the Bench (Precious Trolley, Buddy-Buddy Poffin) doesn't play it
    /// (owner, 2026-11-29).
    PlayedFromHand,
    /// "puts … onto their Bench": by any route, played or put there by an effect.
    AnyZone,
}

/// When a `PutOntoBench` watches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BenchedWhen {
    AnyTime,
    /// "during their turn": only during the turn of the player whose Bench it is (owner,
    /// 2026-12-17).
    TheirTurn,
}

/// A trigger waiting to resolve: its controller, the watching card (a Pokémon by its bottom
/// card; for a card's trigger, the card), the node of the action that fired it, and the
/// Pokémon it fired for (its owner and bottom card), when it fired for one (put onto a Bench).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Pending {
    player: Player,
    pokemon: Id,
    source: usize,
    target: Option<(Player, Id)>,
}

/// The next trigger step, if any trigger is waiting.
pub(super) fn next(s: &Session) -> Option<Step> {
    let pending = pending(s);
    let turn_player = s.state.turn_player()?;
    for player in [turn_player, 1 - turn_player] {
        // One card firing for several Pokémon at once resolves them in the order they were
        // put onto the Bench: the order choice is among cards.
        let mut cards: Vec<Id> = Vec::new();
        let mut source = None;
        for t in pending.iter().filter(|t| t.player == player) {
            source.get_or_insert(t.source);
            if !cards.contains(&t.pokemon) {
                cards.push(t.pokemon);
            }
        }
        let Some(source) = source else { continue };
        return Some(match cards[..] {
            [pokemon] => Step::Trigger {
                player,
                pokemon,
                source,
            },
            _ => Step::OrderTriggers {
                player,
                pokemon: cards,
                source,
            },
        });
    }
    None
}

/// The triggers the latest action that isn't a trigger's fired, less one for each use of the
/// same card since (`useAbility`, `trigger`) and each decline, in the order they fired. A change by
/// hand fires none and is passed over: it only edits the table (`docs/adding-plays.md`), and what waited
/// before it still waits, but for a card it moved.
fn unresolved(s: &Session) -> Vec<Pending> {
    let mut resolved = Vec::new();
    for (index, step) in s.state.history.iter().enumerate().rev() {
        match step.action.kind {
            ActionKind::UseAbility { pokemon, .. } => {
                resolved.push(pokemon);
                continue;
            }
            ActionKind::Trigger { card, .. } => {
                resolved.push(card);
                continue;
            }
            ActionKind::ByHand => continue,
            _ => {}
        }
        let mut out = fired(s, index);
        out.retain(|t| still_there(s, index, t));
        let declined = s
            .declined_triggers
            .iter()
            .filter(|(source, _)| *source == step.node)
            .map(|&(_, card)| card);
        for card in resolved.into_iter().chain(declined) {
            if let Some(i) = out.iter().position(|t| t.pokemon == card) {
                out.remove(i);
            }
        }
        return out;
    }
    Vec::new()
}

/// Whether what a trigger of the history's action at `index` is about is still on the table as it was:
/// no change by hand since moved its card, or the top card of the Pokémon it is on or fired for, and that
/// Pokémon is still in play.
fn still_there(s: &Session, index: usize, t: &Pending) -> bool {
    let top = |id: Id| {
        let players = s.state.players.iter();
        let mut in_play = players.flat_map(|p| p.active.iter().chain(&p.bench));
        in_play
            .find(|pk| pk.stack.contains(&id))
            .and_then(|pk| pk.stack.last().copied())
    };
    let mut about = vec![t.pokemon];
    about.extend(top(t.pokemon));
    if let Some((_, target)) = t.target {
        if pokemon_now(&s.state, target, index).is_none() {
            return false;
        }
        about.extend(top(target));
    }
    let mut since = s.state.history.iter().skip(index + 1);
    !since.any(|step| {
        step.action.kind == ActionKind::ByHand && about.iter().any(|&id| moves_away(&step.action, id))
    })
}

fn pending(s: &Session) -> Vec<Pending> {
    unresolved(s)
        .into_iter()
        .filter(|t| match card_script(s, t.pokemon) {
            Some(script) => !script_does_nothing(s, t.player, t.pokemon, script),
            None => {
                ability(s, t.player, t.pokemon).is_ok_and(|a| check_use(s, t.player, t.pokemon, a).is_ok())
            }
        })
        .collect()
}

/// "That Pokémon" for the trigger of `card` resolving now: the Pokémon (its owner and bottom
/// card) the card's first trigger not yet resolved fired for, while it's still in play.
pub(super) fn that_pokemon(s: &Session, card: Id) -> Option<(Player, Id)> {
    let (owner, pokemon) = unresolved(s).into_iter().find(|t| t.pokemon == card)?.target?;
    let theirs = &s.state.players[owner as usize];
    theirs
        .active
        .iter()
        .chain(&theirs.bench)
        .any(|pk| pk.stack[0] == pokemon)
        .then_some((owner, pokemon))
}

/// Queues every waiting trigger of `card` (a card's, or a triggered Ability's by the
/// Pokémon's bottom card) to resolve next, in the order they fired, as their `Trigger` steps
/// would; `false` when none is waiting. A "you may" Ability is used: the log shows it was.
pub(super) fn resolve(s: &mut Session, card: Id) -> bool {
    let waiting: Vec<Pending> = pending(s).into_iter().filter(|t| t.pokemon == card).collect();
    for t in waiting.iter().rev() {
        if card_script(s, card).is_some() {
            use_card(s, t.player, card);
        } else {
            use_it(s, t.player, card);
        }
    }
    !waiting.is_empty()
}

/// The cards and Pokémon (by bottom card) of the triggers waiting to resolve.
pub(super) fn pending_cards(s: &Session) -> Vec<Id> {
    pending(s).into_iter().map(|t| t.pokemon).collect()
}

/// Whether the card's card file gives it a trigger of its own (not an Ability's).
pub(super) fn has_trigger(s: &Session, card: Id) -> bool {
    card_script(s, card).is_some()
}

/// The card's "is damaged by an attack" trigger, if its card file has one.
fn damaged_trigger(s: &Session, card: Id) -> Option<&'static DamagedTrigger> {
    cards::of(&s.card(card)?.id)?.when_damaged.as_ref()
}

/// The card's "put onto a Bench" trigger, if its card file has one (a Stadium's).
fn bench_trigger(s: &Session, card: Id) -> Option<&'static BenchTrigger> {
    cards::of(&s.card(card)?.id)?.when_benched.as_ref()
}

/// The script of the card's own trigger, if its card file has one.
fn card_script(s: &Session, card: Id) -> Option<&'static Script> {
    let def = cards::of(&s.card(card)?.id)?;
    def.when_damaged
        .as_ref()
        .map(|t| &t.script)
        .or(def.when_benched.as_ref().map(|t| &t.script))
}

/// The triggers an action (the history's `index`) fired.
fn fired(s: &Session, index: usize) -> Vec<Pending> {
    let step = &s.state.history[index];
    // Nothing waits from an earlier turn: a turn's start comes after all of it.
    if step.turn != s.state.turn {
        return Vec::new();
    }
    let mut out = match step.action.kind {
        ActionKind::Attack { player, .. } => damaged(s, index, player),
        _ => Vec::new(),
    };
    out.extend(evolved(s, step));
    out.extend(benched(s, index));
    out
}

/// The "is damaged by an attack" triggers an attack by `attacker` fired: each card attached to
/// a Pokémon of the opponent's that a `damage` change of the attack hit (more than 0) while it
/// was their Active, whose trigger's holder filter passes. Its controller is the card's owner.
fn damaged(s: &Session, index: usize, attacker: Player) -> Vec<Pending> {
    let step = &s.state.history[index];
    let owner = 1 - attacker;
    let theirs = &s.state.players[owner as usize];
    let mut out = Vec::new();
    let mut active_then: Option<Option<Id>> = None;
    for change in &step.action.changes {
        let ChangeKind::Damage { pokemon, amount } = change.kind else {
            continue;
        };
        let Some(hit) = pokemon_now(&s.state, pokemon, index) else {
            continue;
        };
        let mut in_play = theirs.active.iter().chain(&theirs.bench);
        let Some(pk) = in_play.find(|pk| pk.stack[0] == hit) else {
            continue;
        };
        let top = pk.stack.last().and_then(|&id| s.card(id));
        let firing: Vec<Id> = pk
            .attached
            .iter()
            .copied()
            .filter(|&card| {
                damaged_trigger(s, card)
                    .is_some_and(|t| t.holder.as_ref().is_none_or(|f| top.is_some_and(|c| f.passes(c))))
            })
            .collect();
        if amount == 0 || firing.is_empty() {
            continue;
        }
        // Only a Pokémon that was the Active as the attack hit it (the Defending Pokémon).
        let was_active = *active_then.get_or_insert_with(|| {
            active_before(s, owner, index).and_then(|then| pokemon_now(&s.state, then, index))
        }) == Some(hit);
        if !was_active {
            continue;
        }
        for card in firing {
            if !out.iter().any(|t: &Pending| t.pokemon == card) {
                out.push(Pending {
                    player: owner,
                    pokemon: card,
                    source: step.node,
                    target: None,
                });
            }
        }
    }
    out
}

/// The player's Active (by bottom card) before the history's `index`, from the record folded
/// up to it. Read only when a damaged Pokémon holds a card with a trigger.
fn active_before(s: &Session, player: Player, index: usize) -> Option<Id> {
    let mut then = State::new_game(&s.record.start);
    for step in &s.state.history[..index] {
        crate::game::fold::apply_action(&mut then, step.node, &step.action).ok()?;
    }
    then.players[player as usize]
        .active
        .as_ref()
        .map(|pk| pk.stack[0])
}

/// The "played from the hand to evolve" Abilities an action fired: each Pokémon it put from
/// the hand onto a stack whose Ability has that trigger.
fn evolved(s: &Session, step: &HistoryStep) -> Vec<Pending> {
    // Cards put onto a stack come from the hand: an evolve, or Rare Candy in a `playCard`.
    let (ActionKind::Evolve { player, .. } | ActionKind::PlayCard { player, .. }) = step.action.kind else {
        return Vec::new();
    };
    step.action
        .changes
        .iter()
        .filter_map(|c| match &c.kind {
            ChangeKind::Move { cards, to } if matches!(to.zone, Zone::Stack { .. }) => Some(cards),
            _ => None,
        })
        .flatten()
        .filter(|&&pokemon| {
            ability(s, player, pokemon).is_ok_and(|a| a.trigger == Some(Trigger::PlayedFromHandToEvolve))
        })
        .map(|&pokemon| Pending {
            player,
            pokemon: super::turn::bottom(s, player, pokemon),
            source: step.node,
            target: None,
        })
        .collect()
}

/// A Pokémon an action put onto a Bench: the Bench's owner, its bottom card, and its top card.
struct Benched {
    owner: Player,
    pokemon: Id,
    top: Id,
}

/// The "put onto a Bench" triggers an action (the history's `index`) fired, during a turn: for
/// each Pokémon it put onto a Bench, in order, each watching card's trigger whose fields all
/// pass (the Stadium in play, then each Pokémon in play with such an Ability, the turn
/// player's first). A Stadium's trigger is controlled by the player whose Bench it is; an
/// Ability's, by the Pokémon's owner.
fn benched(s: &Session, index: usize) -> Vec<Pending> {
    let Some(turn_player) = s.state.turn_player() else {
        return Vec::new();
    };
    let step = &s.state.history[index];
    let played = matches!(step.action.kind, ActionKind::PlayBasic { .. });
    let mut moved = Vec::new();
    let mut put = Vec::new();
    for change in &step.action.changes {
        match &change.kind {
            ChangeKind::Move { cards, to } if to.zone == Zone::Bench => moved.extend(cards.iter().copied()),
            ChangeKind::FromDeck { cards, to, .. } if to.zone == Zone::Bench => {
                put.extend(cards.iter().map(|c| c.id))
            }
            _ => {}
        }
    }
    if moved.is_empty() && put.is_empty() {
        return Vec::new();
    }
    // The watching cards: the Stadium in play (owner of the card), and each Pokémon in play
    // with a "put onto a Bench" Ability (its owner).
    let mut watchers: Vec<(Player, Id, &PutOntoBench, bool)> = Vec::new();
    if let Some(&stadium) = s.state.stadium.last()
        && let Some(t) = bench_trigger(s, stadium)
        && let Some(owner) = s.state.cards.get(&stadium).map(|c| c.owner)
    {
        watchers.push((owner, stadium, &t.on, true));
    }
    for side in [turn_player, 1 - turn_player] {
        let mine = &s.state.players[side as usize];
        for pk in mine.active.iter().chain(&mine.bench) {
            if let Ok(a) = ability(s, side, pk.stack[0])
                && let Some(Trigger::PutOntoBench(on)) = &a.trigger
            {
                watchers.push((side, pk.stack[0], on, false));
            }
        }
    }
    if watchers.is_empty() {
        return Vec::new();
    }
    // A card moved to the Bench by anything but a `playBasic` may have been in play already
    // (a switch): that isn't putting it onto the Bench.
    if !played && !moved.is_empty() {
        let before = in_play_before(s, index);
        moved.retain(|id| !before.contains(id));
    }
    let benched: Vec<Benched> = moved
        .into_iter()
        .chain(put)
        .filter_map(|id| {
            (0..2).find_map(|owner: Player| {
                let pk = s.state.players[owner as usize]
                    .bench
                    .iter()
                    .find(|pk| pk.stack.contains(&id))?;
                Some(Benched {
                    owner,
                    pokemon: pk.stack[0],
                    top: *pk.stack.last()?,
                })
            })
        })
        .collect();
    let mut out = Vec::new();
    for b in &benched {
        for &(owner, watcher, on, card) in &watchers {
            let whose = match on.whose {
                BenchOf::Yours => b.owner == owner,
                BenchOf::Either => true,
            };
            let which = match &on.which {
                BenchedPokemon::This => !card && b.pokemon == watcher,
                BenchedPokemon::Passing(filter) => s.card(b.top).is_some_and(|c| filter.passes(c)),
            };
            let from = match on.from {
                BenchedFrom::PlayedFromHand => played,
                BenchedFrom::AnyZone => true,
            };
            let when = match on.when {
                BenchedWhen::AnyTime => true,
                BenchedWhen::TheirTurn => turn_player == b.owner,
            };
            if whose && which && from && when {
                out.push(Pending {
                    player: if card { b.owner } else { owner },
                    pokemon: watcher,
                    source: step.node,
                    target: Some((b.owner, b.pokemon)),
                });
            }
        }
    }
    out
}

/// Every card in play (either side's stacks) before the history's `index`, from the record
/// folded up to it. Read only when a watched action moved a card to a Bench.
fn in_play_before(s: &Session, index: usize) -> Vec<Id> {
    let mut then = State::new_game(&s.record.start);
    for step in &s.state.history[..index] {
        if crate::game::fold::apply_action(&mut then, step.node, &step.action).is_err() {
            return Vec::new();
        }
    }
    then.players
        .iter()
        .flat_map(|p| p.active.iter().chain(&p.bench))
        .flat_map(|pk| pk.stack.iter().copied())
        .collect()
}

pub(super) fn exec(s: &mut Session, step: Step) -> Result<Option<Pause>, EngineError> {
    match step {
        Step::OrderTriggers {
            player, ref pokemon, ..
        } => {
            let choice = Choice {
                player,
                kind: ChoiceKind::TriggerOrder,
                options: pokemon.iter().copied().map(Pick::Card).collect(),
                min: 1,
                max: 1,
                only: Vec::new(),
                alike: Vec::new(),
            };
            s.wait(step, Pause::Choice(choice))
        }
        Step::TriggerCard { player, card } => {
            s.begin(ActionKind::Trigger {
                player,
                card,
                affected: Vec::new(),
            })?;
            Ok(None)
        }
        Step::Trigger { player, pokemon, .. } if card_script(s, pokemon).is_some() => {
            use_card(s, player, pokemon);
            Ok(None)
        }
        Step::Trigger { player, pokemon, .. } => {
            let may = ability(s, player, pokemon).is_ok_and(|a| a.may);
            if !may {
                use_it(s, player, pokemon);
                return Ok(None);
            }
            let choice = Choice {
                player,
                kind: ChoiceKind::May,
                options: vec![Pick::Card(pokemon)],
                min: 0,
                max: 1,
                only: Vec::new(),
                alike: Vec::new(),
            };
            s.wait(step, Pause::Choice(choice))
        }
        step => unreachable!("{step:?} isn't a trigger step"),
    }
}

pub(super) fn resume(s: &mut Session, step: Step, input: Input) -> Result<(), EngineError> {
    let Input::Picks(picks) = input else {
        unreachable!("a trigger step waits for a choice");
    };
    match step {
        Step::OrderTriggers { player, source, .. } => {
            let [Pick::Card(pokemon)] = picks[..] else {
                unreachable!("an order choice picks 1 Pokémon");
            };
            s.queue.push_front(Step::Trigger {
                player,
                pokemon,
                source,
            });
        }
        Step::Trigger {
            player,
            pokemon,
            source,
        } => {
            if picks.is_empty() {
                s.declined_triggers.push((source, pokemon));
            } else {
                use_it(s, player, pokemon);
            }
        }
        step => unreachable!("{step:?} doesn't wait for a choice"),
    }
    Ok(())
}

/// The card's `trigger` and its script, ahead of anything else queued.
fn use_card(s: &mut Session, player: Player, card: Id) {
    let script = card_script(s, card).expect("checked");
    let mut steps = vec![Step::TriggerCard { player, card }];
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
    for step in steps.into_iter().rev() {
        s.queue.push_front(step);
    }
}

/// The Ability's `useAbility` and its script, ahead of anything else queued.
fn use_it(s: &mut Session, player: Player, pokemon: Id) {
    for step in ability_steps(s, player, pokemon).into_iter().rev() {
        s.queue.push_front(step);
    }
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Choice, ChoiceKind, Pause, Pick, Session};
    use crate::game::Id;
    use crate::game::action::{Action, ActionKind, Change, ChangeKind, Loc, Note, Zone};
    use crate::game::record::{Contents, Node};

    const MEOWTH_EX: &str = "POR-62";
    const MAKUHITA: &str = "MEG-72";
    const LILLIE: &str = "ASC-192";
    const FIGHTING: &str = "MEE-14";

    fn deck() -> Contents {
        vec![
            (MEOWTH_EX.into(), 4),
            (MAKUHITA.into(), 4),
            (LILLIE.into(), 4),
            (FIGHTING.into(), 48),
        ]
    }

    /// Your turn 1 after one `playBasic` that put both Meowth ex in your hand onto your Bench,
    /// reopened there. No card does that yet: it's a stand-in for an action that fires two of
    /// your triggers at once.
    fn two_fired_at_once() -> (Session<'static>, Id, Id) {
        let hand = [
            MAKUHITA, MEOWTH_EX, MEOWTH_EX, FIGHTING, FIGHTING, FIGHTING, FIGHTING,
        ];
        let s = your_turn_1(deck(), &hand, 0, &[FIGHTING; 6], FIGHTING);
        let [a, b] = in_hand(&s, MEOWTH_EX)[..] else {
            panic!()
        };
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
                kind: ActionKind::PlayBasic { player: 0, card: a },
                changes: vec![to_bench(a), to_bench(b)],
                note: Note::default(),
            }),
        });
        let last = record.nodes.len() - 1;
        let s = Session::at(cards(), record, Some(last), s.passive(), 1).unwrap();
        (s, a, b)
    }

    fn choice(kind: ChoiceKind, options: &[Id], min: u32) -> Pause {
        Pause::Choice(Choice {
            player: 0,
            kind,
            options: options.iter().copied().map(Pick::Card).collect(),
            min,
            max: 1,
            only: Vec::new(),
            alike: Vec::new(),
        })
    }

    #[test]
    fn two_triggers_at_once_give_their_controller_an_order_choice() {
        let (mut s, a, b) = two_fired_at_once();
        assert_eq!(s.pause(), &choice(ChoiceKind::TriggerOrder, &[a, b], 1));

        // The one chosen resolves first: declined, the other is next, with no order to choose.
        s.answer(&[Pick::Card(b)]).unwrap();
        assert_eq!(s.pause(), &choice(ChoiceKind::May, &[b], 0));
        s.answer(&[]).unwrap();
        assert_eq!(s.pause(), &choice(ChoiceKind::May, &[a], 0));
        s.answer(&[Pick::Card(a)]).unwrap();
        s.answer(&[Pick::Print(LILLIE.into())]).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
    }

    #[test]
    fn a_trigger_that_can_no_longer_be_used_when_its_turn_comes_is_skipped() {
        let (mut s, a, _) = two_fired_at_once();
        s.answer(&[Pick::Card(a)]).unwrap();
        s.answer(&[Pick::Card(a)]).unwrap();
        s.answer(&[Pick::Print(LILLIE.into())]).unwrap();

        // Only 1 Last-Ditch Ability a turn: the other Meowth ex isn't offered its own.
        assert_eq!(s.pause(), &Pause::Commands(0));
        let node = s.record().nodes.last().unwrap();
        assert_eq!(
            node.action.kind,
            ActionKind::UseAbility {
                player: 0,
                pokemon: a
            }
        );
    }
}
