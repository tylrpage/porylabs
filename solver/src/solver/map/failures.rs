//! Why a play the map proposed can't be made (M6c 37, #198), and the sort of each reason. A
//! way's play is proposed once every need of the way holds (`Lines::needs_or_play`), so a play
//! that then fails meets something the way's needs don't hold. Each reason is sorted once,
//! with no catch-all (a new reason doesn't compile until it is sorted here):
//!
//! - **A need of the play** (its own text, or the rulebook) that the map doesn't read yet: the
//!   line may exist past a play the map doesn't propose, so the way is a case not judged yet
//!   (ADR 0009, "No silent dead ends"), counted toward the ceiling of its read (ADR 0011).
//! - **Another card's effect or a lockout**: the map is told not to hold it (pillar 3), and
//!   the line is dropped (ADR 0007).
//! - **One no play the map proposes can meet**: a fact of the turn no play undoes, whatever
//!   the play takes (a limit of the turn spent, the first turn), so no line passes it and the
//!   line is dropped.

use crate::engine::Reason;

/// Why a play the map proposed can't be made: the engine's refusal, or the map's own reason
/// when it gives up before the engine is asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Failure {
    /// The engine refused the play's command.
    Command(Reason),
    /// The engine refused the map's answer to a choice of the play.
    Answer(Reason),
    /// The engine refused an outcome of the play's chance step (a draw group's).
    Outcome(Reason),
    /// A retreat with no Benched Pokémon to go into. A Benched Pokémon is a piece of the way
    /// only when the way moves one to the Active Spot: then the need holds and this isn't
    /// reached; for the retreat's other ways (the Active to the Bench, the Energy discarded)
    /// it is a rulebook need the map doesn't read.
    NoBenchedPokemon,
    /// The card the play moves from the hand isn't there. Never reached with every need
    /// holding: the card in the hand is the way's moved piece (the turn's attachment, a Basic
    /// benched, an Evolution card, a Tool, a Stadium) or its own need (a Trainer played, a
    /// card attached for its trigger).
    NotInHand,
    /// No Pokémon in play for the card to attach to: not a piece of the way (the rulebook's
    /// need of a Pokémon at the place the attachment goes).
    NoPokemonToAttachTo,
    /// No Pokémon in play that the Evolution card evolves from. Never reached with every need
    /// holding: that Pokémon is the way's `onto` piece.
    NoPokemonToEvolve,
    /// No Pokémon of the Ability's print in play. Never reached with every need holding: it is
    /// the entry's own need.
    NotInPlay,
    /// The Stadium isn't the one in play. Never reached with every need holding: it is the
    /// entry's own need.
    NotTheStadium,
    /// The attach trigger wouldn't fire, by the engine on this board
    /// (`Session::attach_trigger_fires`): its text doesn't take the Pokémon the map attaches
    /// to, or it would do nothing. The engine never refuses the attachment for it, so the map
    /// asks before proposing it. Its condition isn't a piece of the way.
    TriggerSkipped,
    /// An Ability that fires on its own isn't proposed. Never reached: such a way is not
    /// judged yet whatever the position (`Unjudged::Triggered`).
    FiresOnItsOwn,
    /// The entry's mode isn't offered by the card's "Choose 1" (a mode's own condition).
    ModeNotOffered,
    /// A chance step on the play that the map doesn't value (`chance::coarse_groups`).
    ChanceNotValued,
    /// The engine stopped at a pause the map doesn't answer (another player's choice).
    Stopped(String),
}

/// How a reason a play can't be made for is taken (see the module's notes).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sort {
    /// A need of the play the map doesn't read yet: the way is not judged yet.
    NeedOfPlay,
    /// Another card's effect or a lockout: the line is dropped.
    OtherEffect,
    /// No play the map proposes can meet it: the line is dropped.
    NoPlayMeets,
}

impl Failure {
    pub(crate) fn sort(&self) -> Sort {
        match self {
            Failure::Command(r) | Failure::Answer(r) | Failure::Outcome(r) => sort(*r),
            Failure::NoBenchedPokemon
            | Failure::NotInHand
            | Failure::NoPokemonToAttachTo
            | Failure::NoPokemonToEvolve
            | Failure::NotInPlay
            | Failure::NotTheStadium
            | Failure::TriggerSkipped
            | Failure::FiresOnItsOwn
            | Failure::ModeNotOffered
            | Failure::ChanceNotValued
            | Failure::Stopped(_) => Sort::NeedOfPlay,
        }
    }

    /// The reason, for the dump.
    pub(crate) fn describe(&self) -> String {
        match self {
            Failure::Command(r) => format!("refused by the engine: {r:?}"),
            Failure::Answer(r) => format!("answer refused by the engine: {r:?}"),
            Failure::Outcome(r) => format!("outcome refused: {r:?}"),
            Failure::NoBenchedPokemon => "no Benched Pokémon to retreat into".into(),
            Failure::NotInHand => "no such card in the hand".into(),
            Failure::NoPokemonToAttachTo => "no Pokémon to attach to".into(),
            Failure::NoPokemonToEvolve => "no Pokémon to evolve".into(),
            Failure::NotInPlay => "not in play".into(),
            Failure::NotTheStadium => "not the Stadium in play".into(),
            Failure::TriggerSkipped => "its attach trigger wouldn't fire there".into(),
            Failure::FiresOnItsOwn => "an Ability that fires on its own isn't proposed".into(),
            Failure::ModeNotOffered => "its mode isn't offered".into(),
            Failure::ChanceNotValued => "a chance step the map doesn't value".into(),
            Failure::Stopped(at) => format!("the engine stopped at {at}"),
        }
    }
}

/// The sort of each reason the engine refuses a command, an answer or an outcome for.
pub(crate) fn sort(reason: Reason) -> Sort {
    use Reason::*;
    match reason {
        // The map's answer, count or call isn't one the engine takes: another may be.
        NotNow | NotAnOption | TooFew | TooMany => Sort::NeedOfPlay,
        // The rulebook's needs of a play: the card played from the hand, a Basic to the
        // Bench, room on the Bench or for a Tool, an Energy attached, a Pokémon in play or on
        // the Bench, the Retreat Cost (the engine's, with what other cards do to it, is the
        // map's piece: refused with it holding, the map misread it), a Stadium in play to use
        // or one of another name to play, an attack's cost, the Evolution card's Pokémon, a
        // Trainer played, an Ability on the Pokémon used.
        NotInHand | NotBasic | BenchFull | NotEnergy | NotInPlay | NotOnBench | RetreatCostNotMet
        | NoStadium | SameStadiumInPlay | NoRoomForTool | AttackCostNotMet | DoesNotEvolveFrom
        | NotATrainer | NoAbility => Sort::NeedOfPlay,
        // The rulebook's needs of the Pokémon a play takes, which another Pokémon may meet:
        // evolving one in play since the turn began, not evolved or devolved this turn; an
        // Ability of one that hasn't used it.
        PutIntoPlayThisTurn | EvolvedThisTurn | DevolvedThisTurn | AbilityAlreadyUsed => Sort::NeedOfPlay,
        // The card's own text: its condition, or what it would do on the board.
        ConditionNotMet | NotStated | WouldHaveNoEffect => Sort::NeedOfPlay,
        // The card file gives no effect for it, or the Ability fires on its own: a play the
        // map can't propose yet.
        StadiumUnsupported | AttackUnsupported | AbilityUnsupported | TriggeredAbility => Sort::NeedOfPlay,
        // Another card's effect: a Special Condition from an attack, a restriction of a card in
        // play, a lockout from last turn's attack.
        Asleep | Paralyzed | AbilitiesRemoved | KnockOutAbilityLost | AceSpecRestricted | AttackLockedOut
        | RetreatLockedOut | ItemsLockedOut => Sort::OtherEffect,
        // Facts of the turn no play undoes, whatever it takes: a limit of the turn spent (each
        // a piece of the ways it limits, so never met with their needs holding), the first
        // turn and going first, an attack made; no Active in a turn; an outcome the deck can't
        // give.
        EnergyAlreadyAttached
        | AlreadyRetreated
        | SupporterAlreadyPlayed
        | StadiumAlreadyPlayed
        | StadiumAlreadyUsed
        | NamedAbilityUsed
        | FirstTurn
        | FirstTurnGoingFirst
        | AlreadyAttacked
        | NoActive
        | NotPossible => Sort::NoPlayMeets,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Reason::*;

    /// Every reason the engine refuses for, with its sort. The match has no catch-all: a new
    /// `Reason` fails to compile here (and in `sort`) until it is sorted.
    fn listed(reason: Reason) -> Sort {
        match reason {
            NotNow | NotAnOption | TooFew | TooMany => Sort::NeedOfPlay,
            NotInHand | NotBasic | BenchFull | NotEnergy | NotInPlay | NotOnBench => Sort::NeedOfPlay,
            RetreatCostNotMet | NoStadium | SameStadiumInPlay | NoRoomForTool => Sort::NeedOfPlay,
            AttackCostNotMet | DoesNotEvolveFrom | NotATrainer | NoAbility => Sort::NeedOfPlay,
            PutIntoPlayThisTurn | EvolvedThisTurn | DevolvedThisTurn | AbilityAlreadyUsed => Sort::NeedOfPlay,
            ConditionNotMet | NotStated | WouldHaveNoEffect => Sort::NeedOfPlay,
            StadiumUnsupported | AttackUnsupported | AbilityUnsupported | TriggeredAbility => {
                Sort::NeedOfPlay
            }
            Asleep | Paralyzed | AbilitiesRemoved | KnockOutAbilityLost | AceSpecRestricted => {
                Sort::OtherEffect
            }
            AttackLockedOut | RetreatLockedOut | ItemsLockedOut => Sort::OtherEffect,
            EnergyAlreadyAttached | AlreadyRetreated | SupporterAlreadyPlayed => Sort::NoPlayMeets,
            StadiumAlreadyPlayed | StadiumAlreadyUsed | NamedAbilityUsed => Sort::NoPlayMeets,
            FirstTurn | FirstTurnGoingFirst | AlreadyAttacked | NoActive | NotPossible => Sort::NoPlayMeets,
        }
    }

    /// Every `Reason`, in its declaration order.
    const ALL: [Reason; 48] = [
        NotNow,
        NotAnOption,
        TooFew,
        TooMany,
        NotPossible,
        NotInHand,
        NotBasic,
        NoActive,
        BenchFull,
        NotEnergy,
        NotInPlay,
        EnergyAlreadyAttached,
        NotOnBench,
        AlreadyRetreated,
        RetreatCostNotMet,
        FirstTurnGoingFirst,
        SupporterAlreadyPlayed,
        StadiumAlreadyPlayed,
        SameStadiumInPlay,
        NoStadium,
        StadiumUnsupported,
        StadiumAlreadyUsed,
        NoRoomForTool,
        AttackCostNotMet,
        DoesNotEvolveFrom,
        FirstTurn,
        PutIntoPlayThisTurn,
        EvolvedThisTurn,
        DevolvedThisTurn,
        Asleep,
        Paralyzed,
        AttackUnsupported,
        AbilityUnsupported,
        NotATrainer,
        ConditionNotMet,
        NotStated,
        WouldHaveNoEffect,
        NoAbility,
        AbilityAlreadyUsed,
        NamedAbilityUsed,
        TriggeredAbility,
        AbilitiesRemoved,
        KnockOutAbilityLost,
        AceSpecRestricted,
        AttackLockedOut,
        RetreatLockedOut,
        ItemsLockedOut,
        AlreadyAttacked,
    ];

    #[test]
    fn every_reason_the_engine_refuses_for_is_sorted() {
        for (i, r) in ALL.iter().enumerate() {
            assert!(!ALL[..i].contains(r), "{r:?} listed twice");
            assert_eq!(sort(*r), listed(*r), "{r:?}");
            for failure in [Failure::Command(*r), Failure::Answer(*r), Failure::Outcome(*r)] {
                assert_eq!(failure.sort(), listed(*r), "{failure:?}");
            }
        }
    }

    #[test]
    fn every_reason_the_map_gives_up_for_is_a_need_of_the_play() {
        for failure in [
            Failure::NoBenchedPokemon,
            Failure::NotInHand,
            Failure::NoPokemonToAttachTo,
            Failure::NoPokemonToEvolve,
            Failure::NotInPlay,
            Failure::NotTheStadium,
            Failure::TriggerSkipped,
            Failure::FiresOnItsOwn,
            Failure::ModeNotOffered,
            Failure::ChanceNotValued,
            Failure::Stopped(String::new()),
        ] {
            assert_eq!(failure.sort(), Sort::NeedOfPlay, "{failure:?}");
        }
    }
}
