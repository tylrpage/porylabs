//! What the card texts of a command really did (`Session::carried_out`), for the tests that ask which
//! card words were played (`solver/tests/every_pair.rs`). Coming to a step isn't enough: a condition may
//! fail, a coin come up tails, a choice be left, or there may be nothing for it to do.

use crate::game::action::{ChangeKind, Zone};
use crate::game::{Id, Print};

use super::effect::running_card;
use super::{Condition, Effect, Session, Step};

/// The card whose text it is. Its print as its step ran: a card that goes into the deck is known no more.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Whose {
    pub(crate) id: Id,
    pub(crate) print: Option<Print>,
}

/// What the command being played, or the last one played, did, in order.
#[derive(Clone, Debug, Default)]
pub(crate) struct CarriedOut {
    /// Each effect it came to, whatever came of it: a chosen mode's steps, not another mode's.
    pub(crate) came: Vec<(Whose, Effect)>,
    /// Those it carried out.
    pub(crate) effects: Vec<(Whose, Effect)>,
    /// The conditions that held as their step ran.
    pub(crate) conditions: Vec<(Whose, Condition)>,
    /// The step that runs, with the later steps and draws it set off.
    running: Option<(Whose, Effect)>,
}

/// How it is seen that an effect was carried out.
pub(crate) enum Shown {
    /// By a change of this kind, made by its step or the later ones it set off.
    Change(fn(&ChangeKind) -> bool),
    /// Its file says so (`carried_out`) as it goes on to the steps inside it.
    GoesOn,
    /// Its continuous effect applies to something (`continuous::in_force`).
    InForce,
    /// It does nothing at all, so its step is all there is to see.
    Step,
    /// Nothing reports it.
    NotReported,
}

/// Each effect names how, so one added doesn't compile until it is looked at.
pub(crate) fn shown(effect: &Effect) -> Shown {
    use ChangeKind as C;
    fn into(zone: Zone, kind: &ChangeKind) -> bool {
        match kind {
            C::Move { cards, to } => !cards.is_empty() && to.zone == zone,
            C::FromDeck { cards, to, .. } => !cards.is_empty() && to.zone == zone,
            _ => false,
        }
    }
    fn onto_pokemon(kind: &ChangeKind, fits: fn(Zone) -> bool) -> bool {
        match kind {
            C::Move { cards, to } => !cards.is_empty() && fits(to.zone),
            C::FromDeck { cards, to, .. } => !cards.is_empty() && fits(to.zone),
            _ => false,
        }
    }
    fn attached(kind: &ChangeKind) -> bool {
        onto_pokemon(kind, |zone| matches!(zone, Zone::Attached { .. }))
    }
    fn evolved(kind: &ChangeKind) -> bool {
        onto_pokemon(kind, |zone| matches!(zone, Zone::Stack { .. }))
    }
    fn into_deck(kind: &ChangeKind) -> bool {
        matches!(kind, C::ToDeck { cards, .. } if !cards.is_empty())
    }
    fn drew(kind: &ChangeKind) -> bool {
        matches!(kind, C::Draw { cards, .. } if !cards.is_empty())
    }
    fn moved(kind: &ChangeKind) -> bool {
        onto_pokemon(kind, |_| true) || into_deck(kind)
    }
    Shown::Change(match effect {
        Effect::Discard { .. } => |c| into(Zone::Discard, c),
        Effect::Search { .. } | Effect::Leave { .. } => moved,
        Effect::ShuffleDeck => |c| matches!(c, C::Shuffle { .. }),
        Effect::BenchThis => |c| into(Zone::Bench, c),
        // The cards it took: where the others go isn't it.
        Effect::Look { .. } => |c| into(Zone::Hand, c) || attached(c),
        Effect::SwitchActive { .. } => |c| matches!(c, C::Switch { .. }),
        Effect::ShuffleHandIntoDeck { .. } | Effect::HandToDeckBottom { .. } => into_deck,
        Effect::EvolveSkippingStage1 | Effect::EvolveFromDeck { .. } => evolved,
        Effect::Draw { .. }
        | Effect::DrawUntil { .. }
        | Effect::DrawFor { .. }
        | Effect::OpponentDraws { .. } => drew,
        Effect::SpecialCondition { .. } => |c| matches!(c, C::Condition { add: Some(_), .. }),
        Effect::FlipCoin { .. } => |c| matches!(c, C::CoinFlip { .. }),
        Effect::Attach { .. } => attached,
        Effect::Devolve { .. } => |c| into(Zone::Hand, c),
        Effect::Counters { .. } => |c| matches!(c, C::Counters { count: 1.., .. }),
        Effect::MoveCounters { .. } => |c| matches!(c, C::Heal { amount: 1.., .. }),
        Effect::When { .. } | Effect::Modes { .. } => return Shown::GoesOn,
        Effect::ThisTurn(_) => return Shown::InForce,
        Effect::Unclassified => return Shown::Step,
        // Of attacks only: the goal is checked before one.
        Effect::Lockout(_)
        | Effect::Lasting(_)
        | Effect::SelfDamage { .. }
        | Effect::AttackDamage { .. }
        | Effect::Damage { .. } => return Shown::NotReported,
    })
}

impl Session<'_> {
    pub(crate) fn carried_out(&self) -> &CarriedOut {
        &self.carried_out
    }

    /// A step is about to run. What a draw or a later step does is still the text's step before it.
    pub(super) fn step_runs(&mut self, step: &Step) {
        match step {
            Step::Effect { effect, .. } => {
                let id = running_card(self);
                let print = self.state.print_of(id).map(Into::into);
                let now = (Whose { id, print }, effect.clone());
                self.carried_out.came.push(now.clone());
                if let Shown::Step = shown(effect) {
                    self.carried_out.effects.push(now.clone());
                }
                self.carried_out.running = Some(now);
            }
            Step::Next(_) | Step::Cards { .. } | Step::DeckCards { .. } => {}
            _ => self.carried_out.running = None,
        }
    }

    pub(super) fn change_made(&mut self, kind: &ChangeKind) {
        let done = &mut self.carried_out;
        if let Some(now) = &done.running
            && let Shown::Change(fits) = shown(&now.1)
            && fits(kind)
        {
            done.effects.push(now.clone());
        }
    }

    /// The effect that runs goes on to the steps inside it.
    pub(super) fn goes_on(&mut self) {
        let done = &mut self.carried_out;
        done.effects.extend(done.running.clone());
    }

    /// A condition the text asks as its step runs held.
    pub(super) fn condition_held(&mut self, condition: &Condition) {
        let done = &mut self.carried_out;
        let whose = done.running.iter().map(|(whose, _)| whose.clone());
        done.conditions
            .extend(whose.map(|whose| (whose, condition.clone())));
    }
}
