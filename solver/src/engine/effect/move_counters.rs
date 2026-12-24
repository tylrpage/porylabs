//! `Effect::MoveCounters`: damage counters moved between Pokémon.

use crate::engine::{Choice, ChoiceKind, EngineError, Input, Pause, Pick, Session, Step};
use crate::game::action::ChangeKind;
use crate::game::{Id, Player};

use super::shared::answer::{cards_of, one_card};
use super::shared::damage_counters::place_counters;
use super::shared::pokemon::{Pokemons, owner_in_play};
use super::shared::running::{in_attack, protected_from_attack};
use super::{Effect, Handler, NextStep, another};

/// The engine's side of `Effect::MoveCounters`.
pub(super) struct MoveCounters;

impl Handler for MoveCounters {
    fn does_nothing(
        &self,
        s: &Session,
        player: Player,
        _card: Id,
        _before: &[Effect],
        effect: &Effect,
    ) -> bool {
        let &Effect::MoveCounters { from, to, .. } = effect else {
            another(effect)
        };
        counter_sources(s, player, from, to).is_empty()
    }

    fn run(&self, s: &mut Session, player: Player, effect: &Effect) -> Result<Option<Pause>, EngineError> {
        let &Effect::MoveCounters {
            from, one_source, to, ..
        } = effect
        else {
            another(effect)
        };
        let sources: Vec<Id> = s.listed(|| {
            counter_sources(s, player, from, to)
                .into_iter()
                .map(|(id, _)| id)
                .collect()
        });
        if sources.is_empty() {
            return Ok(None);
        }
        if !one_source {
            s.queue.push_front(Step::next(CountersFrom {
                player,
                effect: effect.clone(),
                sources,
            }));
            return Ok(None);
        }
        let choice = Choice {
            player,
            kind: ChoiceKind::InPlay,
            options: sources.into_iter().map(Pick::Card).collect(),
            min: 1,
            max: 1,
            only: Vec::new(),
            alike: Vec::new(),
        };
        Ok(Some(Pause::Choice(choice)))
    }

    fn resume(
        &self,
        s: &mut Session,
        player: Player,
        effect: &Effect,
        input: Input,
    ) -> Result<(), EngineError> {
        s.queue.push_front(Step::next(CountersFrom {
            player,
            effect: effect.clone(),
            sources: vec![one_card(input)],
        }));
        Ok(())
    }
}

/// A `MoveCounters`, once its sources (by bottom card) are known: how many counters come
/// from each.
#[derive(Debug)]
struct CountersFrom {
    player: Player,
    effect: Effect,
    sources: Vec<Id>,
}

impl NextStep for CountersFrom {
    fn names(&self, id: Id) -> bool {
        self.sources.contains(&id)
    }

    fn exec(&self, s: &mut Session) -> Result<Option<Pause>, EngineError> {
        let &CountersFrom {
            player,
            ref effect,
            ref sources,
        } = self;
        let &Effect::MoveCounters { count, from, to, .. } = effect else {
            another(effect)
        };
        let on: Vec<(Id, u32)> = s.listing(|| {
            counter_sources(s, player, from, to)
                .into_iter()
                .filter(|(id, _)| sources.contains(id))
                .collect()
        });
        // Each source listed once per counter it has (at most the count): an answer is how
        // many come from each.
        let options: Vec<Pick> = on
            .iter()
            .flat_map(|&(id, n)| (0..n.min(count.max)).map(move |_| Pick::Card(id)))
            .collect();
        let most = (options.len() as u32).min(count.max);
        if most == 0 {
            return Ok(None);
        }
        let choice = Choice {
            player,
            kind: ChoiceKind::InPlay,
            options,
            min: count.least(in_attack(s)).min(most),
            max: most,
            only: Vec::new(),
            alike: Vec::new(),
        };
        Ok(Some(Pause::Choice(choice)))
    }

    fn resume(&self, s: &mut Session, input: Input) -> Result<(), EngineError> {
        let moved = cards_of(input);
        if !moved.is_empty() {
            s.queue.push_front(Step::next(CountersOnto {
                player: self.player,
                effect: self.effect.clone(),
                moved,
            }));
        }
        Ok(())
    }
}

/// A `MoveCounters`, once its counters are chosen (each source once per counter): the
/// Pokémon they go to.
#[derive(Debug)]
struct CountersOnto {
    player: Player,
    effect: Effect,
    moved: Vec<Id>,
}

impl NextStep for CountersOnto {
    fn names(&self, id: Id) -> bool {
        self.moved.contains(&id)
    }

    fn exec(&self, s: &mut Session) -> Result<Option<Pause>, EngineError> {
        let &CountersOnto {
            player,
            ref effect,
            ref moved,
        } = self;
        let &Effect::MoveCounters { to, .. } = effect else {
            another(effect)
        };
        let targets: Vec<Id> = s.listed(|| {
            to.list(s, player)
                .into_iter()
                .map(|(id, _)| id)
                .filter(|id| !moved.contains(id))
                .collect()
        });
        if targets.is_empty() {
            return Ok(None);
        }
        let choice = Choice {
            player,
            kind: ChoiceKind::InPlay,
            options: targets.into_iter().map(Pick::Card).collect(),
            min: 1,
            max: 1,
            only: Vec::new(),
            alike: Vec::new(),
        };
        Ok(Some(Pause::Choice(choice)))
    }

    fn resume(&self, s: &mut Session, input: Input) -> Result<(), EngineError> {
        move_counters(s, self.player, &self.moved, one_card(input))
    }
}

/// A `MoveCounters`' sources (by bottom card) with the counters on each: those in `from` with
/// any counters and a Pokémon in `to` other than them. In an attack, not an opponent's Pokémon
/// protected from its effects: "if you try to move damage from something that blocks effects,
/// the damage stays there" (TPCi Rules Team, 2017-05-04,
/// https://compendium.pokegym.net/ruling/79/).
fn counter_sources(s: &Session, player: Player, from: Pokemons, to: Pokemons) -> Vec<(Id, u32)> {
    let targets = to.list(s, player);
    from.list(s, player)
        .into_iter()
        .filter(|&(id, counters)| {
            counters > 0 && targets.iter().any(|&(t, _)| t != id) && !protected_from_attack(s, player, id)
        })
        .collect()
}

/// Damage counters moved onto `onto` (by bottom card), one from each Pokémon in `moved` per
/// time it's named: for each source a `heal` of its counters, then `counters` on `onto`, as
/// the importer writes "moved n damage counters from … to …". Counters an attack moves onto an
/// opponent's Pokémon protected from its effects vanish (`place_counters`).
fn move_counters(s: &mut Session, player: Player, moved: &[Id], onto: Id) -> Result<(), EngineError> {
    let owner = owner_in_play(s, onto);
    let mut sources: Vec<Id> = Vec::new();
    for &id in moved {
        if !sources.contains(&id) {
            sources.push(id);
        }
    }
    for source in sources {
        let count = moved.iter().filter(|&&id| id == source).count() as u32;
        s.change(ChangeKind::Heal {
            pokemon: source,
            amount: count * 10,
        })?;
        place_counters(s, player, owner, onto, count)?;
    }
    Ok(())
}
