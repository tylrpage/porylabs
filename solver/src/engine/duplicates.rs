//! Duplicate options in a choice (`docs/engine.md`, "Duplicate options"): two options that lead
//! to the same game are one. Every choice goes through `merge` when the session pauses at it,
//! whatever its kind.

use crate::game::action::{ActionKind, ChangeKind, Seen};
use crate::game::queries::{abilities_used_this_turn, devolved_this_turn, paralysis_ends, play_turns};
use crate::game::{Id, Player, Viewer};

use super::{Choice, Pick, Session, Step};

/// Where a card is, for telling duplicates apart: only places where the cards in them have no
/// order a rule reads. Anything else (the deck, the prizes, the Active, a card under the top
/// of a stack, the Stadium) is never a duplicate's place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    Hand(Player),
    Discard(Player),
    LostZone(Player),
    Pending(Player),
    /// Attached to the Pokémon with this bottom card.
    Attached(Id),
    /// A Benched Pokémon, picked by its bottom card.
    Bench(Player),
}

/// How a card came to where it is, as far as a rule can read it: the turn of the last change
/// that moved it there (`None`: it was there from the start), who saw it taken from the deck,
/// the reveals that named it since, and the actions that named it since (the one that moved
/// it included) by turn and role: played, attacked, used an Ability, …
#[derive(Clone, Debug, PartialEq)]
struct Arrival {
    turn: Option<u32>,
    seen: Option<Seen>,
    reveals: Vec<Viewer>,
    actions: Vec<(u32, &'static str)>,
}

impl Session<'_> {
    /// The choice with its duplicate options merged: each set of duplicates is its first
    /// option, listed once per copy up to `max` (so a multi-pick can still take several), with
    /// the cards it stands for in `alike`. A card the choice lists more than once already (a
    /// Benched Pokémon once per damage counter) is never merged: there its repeats are picks
    /// of the same card.
    pub(super) fn merge(&self, mut choice: Choice) -> Choice {
        let listed = |id: Id| choice.options.iter().filter(|p| **p == Pick::Card(id)).count();
        let mut classes: Vec<(Id, Vec<Id>)> = Vec::new();
        for pick in &choice.options {
            let Pick::Card(id) = *pick else { continue };
            if classes
                .iter()
                .any(|(first, rest)| *first == id || rest.contains(&id))
            {
                continue;
            }
            let found = (listed(id) == 1)
                .then(|| {
                    classes
                        .iter_mut()
                        .find(|(first, _)| listed(*first) == 1 && self.duplicates(*first, id))
                })
                .flatten();
            match found {
                Some((_, rest)) => rest.push(id),
                None => classes.push((id, Vec::new())),
            }
        }
        if classes.iter().all(|(_, rest)| rest.is_empty()) {
            return choice;
        }
        let first_of = |pick: &Pick| match pick {
            Pick::Card(id) => classes
                .iter()
                .find(|(first, rest)| first == id || rest.contains(id))
                .map_or(pick.clone(), |(first, _)| Pick::Card(*first)),
            _ => pick.clone(),
        };
        let mut options = Vec::new();
        for pick in &choice.options {
            match pick {
                Pick::Card(id) => {
                    if let Some((first, rest)) = classes.iter().find(|(first, _)| first == id) {
                        let copies = (rest.len() as u32 + 1).min(choice.max).max(1);
                        options.extend(std::iter::repeat_n(Pick::Card(*first), copies as usize));
                    } else if !classes.iter().any(|(_, rest)| rest.contains(id)) {
                        options.push(pick.clone());
                    }
                }
                _ => options.push(pick.clone()),
            }
        }
        let mut only: Vec<Vec<Pick>> = Vec::new();
        for set in &choice.only {
            let set: Vec<Pick> = set.iter().map(first_of).collect();
            if !only.iter().any(|o| same_picks(o, &set)) {
                only.push(set);
            }
        }
        choice.options = options;
        choice.only = only;
        choice.alike = classes.into_iter().filter(|(_, rest)| !rest.is_empty()).collect();
        choice
    }

    /// Whether choosing `a` or `b` leads to the same game: the same known card, in the same
    /// place, come there alike, and told apart by no step waiting to run; for a Benched Pokémon,
    /// its whole description alike too.
    fn duplicates(&self, a: Id, b: Id) -> bool {
        // Reprints with the same text are one card in the card data.
        let card = |id: Id| self.card(id).map(|c| c.id.as_str());
        if card(a).is_none() || card(a) != card(b) {
            return false;
        }
        let Some(place) = self.place(a) else {
            return false;
        };
        if self.place(b) != Some(place) {
            return false;
        }
        // A step to run later naming one would tell them apart; the step that asked may name
        // them both alike (the Pokémon whose triggers wait to be ordered).
        let queued = |id: Id| self.queue.iter().any(|step| step_names(step, id));
        let asking = |id: Id| self.waiting.as_ref().is_some_and(|step| step_names(step, id));
        if queued(a) || queued(b) || asking(a) != asking(b) || self.arrival(a) != self.arrival(b) {
            return false;
        }
        match place {
            Place::Bench(_) => self.pokemon_alike(a, b),
            _ => true,
        }
    }

    fn place(&self, id: Id) -> Option<Place> {
        for (p, me) in self.state.players.iter().enumerate() {
            let p = p as Player;
            if me.hand.contains(&id) {
                return Some(Place::Hand(p));
            }
            if me.discard.contains(&id) {
                return Some(Place::Discard(p));
            }
            if me.lost_zone.contains(&id) {
                return Some(Place::LostZone(p));
            }
            if me.pending.contains(&id) {
                return Some(Place::Pending(p));
            }
            for pk in me.active.iter().chain(&me.bench) {
                if pk.attached.contains(&id) {
                    return Some(Place::Attached(pk.stack[0]));
                }
            }
            if me.bench.iter().any(|pk| pk.stack[0] == id) {
                return Some(Place::Bench(p));
            }
        }
        None
    }

    /// The card's `Arrival`, from the action being built and then the history, newest first.
    fn arrival(&self, id: Id) -> Arrival {
        let building = self.building.iter().map(|b| (self.state.turn, &b.action));
        let history = self
            .state
            .history
            .iter()
            .rev()
            .map(|step| (step.turn, &*step.action));
        let mut reveals = Vec::new();
        let mut actions = Vec::new();
        for (turn, action) in building.chain(history) {
            if let Some(role) = action_names(&action.kind, id) {
                actions.push((turn, role));
            }
            for change in action.changes.iter().rev() {
                let (moved, seen) = match &change.kind {
                    ChangeKind::Draw { cards, .. } => (cards.iter().any(|c| c.id == id), None),
                    ChangeKind::FromDeck { cards, seen, .. } => (cards.iter().any(|c| c.id == id), *seen),
                    ChangeKind::Move { cards, .. } | ChangeKind::ToDeck { cards, .. } => {
                        (cards.contains(&id), None)
                    }
                    ChangeKind::Reveal { cards, to } => {
                        if cards.contains_key(&id) {
                            reveals.push(*to);
                        }
                        continue;
                    }
                    _ => continue,
                };
                if moved {
                    return Arrival {
                        turn: Some(turn),
                        seen,
                        reveals,
                        actions,
                    };
                }
            }
        }
        Arrival {
            turn: None,
            seen: None,
            reveals,
            actions,
        }
    }

    /// Two Benched Pokémon (by bottom card) alike in everything a rule reads of a Pokémon: the
    /// cards of their stacks in order and their attached cards (each card's print and
    /// `Arrival`), damage counters, Special Conditions, when they came into play and last
    /// evolved, whether they used an Ability or devolved this turn, when a Paralysis ends, and
    /// the lockouts on them.
    fn pokemon_alike(&self, a: Id, b: Id) -> bool {
        let state = &self.state;
        let find = |bottom: Id| {
            state
                .players
                .iter()
                .flat_map(|p| p.active.iter().chain(&p.bench))
                .find(|pk| pk.stack[0] == bottom)
        };
        let (Some(x), Some(y)) = (find(a), find(b)) else {
            return false;
        };
        let card = |id: Id| (self.card(id).map(|c| c.id.as_str()), self.arrival(id));
        let stacks =
            x.stack.len() == y.stack.len() && x.stack.iter().zip(&y.stack).all(|(&i, &j)| card(i) == card(j));
        let mut left: Vec<_> = y.attached.iter().map(|&id| card(id)).collect();
        let attached = x.attached.len() == y.attached.len()
            && x.attached.iter().all(|&id| {
                let mine = card(id);
                match left.iter().position(|c| *c == mine) {
                    Some(i) => {
                        left.swap_remove(i);
                        true
                    }
                    None => false,
                }
            });
        if !stacks || !attached || x.counters != y.counters || x.conditions != y.conditions {
            return false;
        }
        if x.face_down != y.face_down || play_turns(state, a) != play_turns(state, b) {
            return false;
        }
        let used = abilities_used_this_turn(state);
        if used.contains(&a) != used.contains(&b)
            || devolved_this_turn(state, a) != devolved_this_turn(state, b)
            || paralysis_ends(state, a) != paralysis_ends(state, b)
        {
            return false;
        }
        let locks = |bottom: Id| {
            let mut on: Vec<_> = [0, 1]
                .iter()
                .flat_map(|&p| self.lockouts(p).pokemon)
                .filter(|(id, _)| *id == bottom)
                .map(|(_, locked)| locked)
                .collect();
            on.sort();
            on
        };
        locks(a) == locks(b)
    }
}

impl Choice {
    /// The option that stands for `pick`: itself when the choice lists it, or the first of
    /// the duplicates it was merged into (`alike`).
    pub fn option_for(&self, pick: &Pick) -> Option<Pick> {
        if self.options.contains(pick) {
            return Some(pick.clone());
        }
        let Pick::Card(id) = pick else { return None };
        self.alike
            .iter()
            .find(|(_, rest)| rest.contains(id))
            .map(|(first, _)| Pick::Card(*first))
    }

    /// Whether the choice offers `pick`, itself or by a duplicate.
    pub fn offers(&self, pick: &Pick) -> bool {
        self.option_for(pick).is_some()
    }

    /// The picks as the choice's options (`option_for`); a pick it doesn't offer stays as is.
    pub(super) fn as_options(&self, picks: &[Pick]) -> Vec<Pick> {
        picks
            .iter()
            .map(|p| self.option_for(p).unwrap_or_else(|| p.clone()))
            .collect()
    }

    /// The picks as cards, for the step: a pick naming a card keeps it the first time; each
    /// further pick of a merged option takes the next of its duplicates not taken yet.
    pub(super) fn as_cards(&self, picks: &[Pick]) -> Vec<Pick> {
        let mut taken: Vec<Id> = Vec::new();
        picks
            .iter()
            .map(|pick| {
                let Pick::Card(id) = *pick else {
                    return pick.clone();
                };
                let class = self
                    .alike
                    .iter()
                    .find(|(first, rest)| *first == id || rest.contains(&id));
                let Some((first, rest)) = class else {
                    return pick.clone();
                };
                let next = if taken.contains(&id) {
                    std::iter::once(first)
                        .chain(rest)
                        .copied()
                        .find(|c| !taken.contains(c))
                        .unwrap_or(id)
                } else {
                    id
                };
                taken.push(next);
                Pick::Card(next)
            })
            .collect()
    }

    /// The one answer the choice allows, if it allows only one (`docs/engine.md`, "Choices
    /// with one allowed answer"): every driver answers such a choice with it. Read from the
    /// choice as offered, its duplicates already merged: its one `only` set; all its options
    /// when `min` is their number; or `min` of them when every option is the same pick (a
    /// merged option listed once per copy). It tells cards apart only as the choice lists them.
    pub fn only_answer(&self) -> Option<Vec<Pick>> {
        if !self.only.is_empty() {
            return (self.only.len() == 1).then(|| self.only[0].clone());
        }
        let n = self.options.len() as u32;
        let first = self.options.first();
        let one_kind = first.is_some_and(|f| self.options.iter().all(|o| o == f));
        if self.min == n && n <= self.max {
            Some(self.options.clone())
        } else if one_kind && self.min == self.max && self.min <= n {
            Some(self.options[..self.min as usize].to_vec())
        } else {
            None
        }
    }
}

/// The same picks in any order.
fn same_picks(a: &[Pick], b: &[Pick]) -> bool {
    a.len() == b.len()
        && a.iter().all(|p| {
            let times = |list: &[Pick]| list.iter().filter(|q| *q == p).count();
            times(a) == times(b)
        })
}

/// The role in which an action names the card, if it does.
fn action_names(kind: &ActionKind, id: Id) -> Option<&'static str> {
    match *kind {
        ActionKind::PlayCard { card, .. } if card == id => Some("played"),
        ActionKind::PlayBasic { card, .. } if card == id => Some("benched"),
        ActionKind::Evolve { card, .. } if card == id => Some("evolved with"),
        ActionKind::Evolve { onto, .. } if onto == id => Some("evolved"),
        ActionKind::AttachEnergy { card, .. } if card == id => Some("attached"),
        ActionKind::AttachEnergy { onto, .. } if onto == id => Some("attached to"),
        ActionKind::Retreat { pokemon, .. } if pokemon == id => Some("retreated"),
        ActionKind::Retreat { to, .. } if to == id => Some("switched in"),
        ActionKind::UseAbility { pokemon, .. } if pokemon == id => Some("ability"),
        ActionKind::UseStadium { card, .. } if card == id => Some("stadium"),
        ActionKind::Trigger { card, .. } if card == id => Some("trigger"),
        ActionKind::Attack { pokemon, .. } if pokemon == id => Some("attacked"),
        ActionKind::Attack { from, .. } if from == Some(id) => Some("attacked from"),
        ActionKind::KnockOut { pokemon } if pokemon == id => Some("knocked out"),
        ActionKind::Promote { pokemon, .. } if pokemon == id => Some("promoted"),
        _ => None,
    }
}

/// Whether a step names the card.
fn step_names(step: &Step, id: Id) -> bool {
    match step {
        Step::Place { active, bench, .. } => *active == id || bench.contains(&id),
        Step::DeckCards { new, .. } => new.iter().any(|(_, c)| *c == id),
        Step::PlayBasic { card, .. }
        | Step::PlayTrainer { card, .. }
        | Step::PlayStadium { card, .. }
        | Step::PlayTool { card, .. }
        | Step::UseStadium { card, .. }
        | Step::TriggerCard { card, .. }
        | Step::TrainerDone { card, .. } => *card == id,
        Step::AttachEnergy { card, onto, .. } | Step::Evolve { card, onto, .. } => *card == id || *onto == id,
        Step::Retreat { to, .. } => *to == id,
        Step::PayRetreat { to, energy, .. } => *to == id || energy.contains(&id),
        Step::CheckupCounters { pokemon, .. }
        | Step::CheckupFlip { pokemon, .. }
        | Step::Recover { pokemon, .. }
        | Step::UseAbility { pokemon, .. }
        | Step::Trigger { pokemon, .. }
        | Step::DevolveTo { pokemon, .. } => *pokemon == id,
        Step::OrderTriggers { pokemon, .. } | Step::LeaveFrom { pokemon, .. } => pokemon.contains(&id),
        Step::Stage2Onto { onto, .. } => *onto == id,
        // Its card is named by its print.
        Step::EvolveFound { .. } => false,
        Step::AttachOnto {
            cards, given: not, ..
        }
        | Step::AttachFound {
            cards, left_out: not, ..
        } => cards.contains(&id) || not.contains(&id),
        Step::SearchDeck { left_out, .. } | Step::SearchFound { left_out, .. } => left_out.contains(&id),
        Step::CountersFrom { sources: ids, .. } | Step::CountersOnto { moved: ids, .. } => ids.contains(&id),
        _ => false,
    }
}
