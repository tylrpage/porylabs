# The forward search

The solver being built (M6d). Its rules are the pillars
([ADR 0009](adr/0009-solver-pillars.md)); why it replaces the older solvers is
[ADR 0017](adr/0017-the-forward-search.md); how a chance step's groups are to split is
[ADR 0012](adr/0012-draw-groups-split-on-demand.md).

**What else to read.** From `docs/solver.md` (370 KB, nearly all of it about the line rules and the map
of ways, which this replaces) only "From where, knowing what" and "Goals"; its "Reference search (tests
only)" is the exhaustive search the tests compare with. Don't read the rest for this work, and don't
bring its designs over: no line is built, ordered or given odds outside the search.

`forward.rs` and `relevance.rs`; this turn's goals only so far. Decided on 2026-12-21 to replace the
line rules and the map of ways ([ADR 0017](adr/0017-the-forward-search.md)); the site runs the line rules
until the owner approves the switch.

**Two parts.** **Relevance** walks a graph back from the goal and answers one question: can
this card, or this play, matter to the goal for the rest of this turn? The **forward search**
then tries every relevant play the engine allows, in any order, and averages over every draw.
No rule proposes a line, so there is no line rule to miss one.

**Relevance.** The goal's cards are wanted. A play that can bring something wanted helps, and
what it needs (the Pokémon with the Ability, "if you have Solrock in play", the Energy a cost
discards) is wanted in turn, until nothing more joins. A condition that already holds wants
nothing. It errs towards relevant: a card wrongly relevant costs time, one wrongly ignored makes the
odds too low, never too high.

**What an effect does is described once** (`describe.rs`), from its own fields: the cards it
**moves** (which, whose, from where, to where, chosen or drawn, how many), what it **changes** that
the engine judges a play by (a Retreat Cost, an attack's cost, Abilities taken away, ACE SPECs
stopped, the Active's Special Conditions), and what its fields **need** (a condition, the hand's
size, the Bench's). There is no catch-all: a new word, or a new field of one, doesn't compile until
it is described. Relevance matches on no effect word, only on these moves, changes and needs; the
map of ways' moves come from here too. Conditions are still matched by name in `relevance.rs`.

- A move **helps** when it brings a wanted card to the hand or into play, changes who is Active or
  where Energy is when that matters, takes something in the way out of play, or makes room.
- A move into the deck or the discard pile helps when other moves that help take a wanted card on
  from there, to somewhere it couldn't go from where it was. A shuffle moves the deck's known
  top and bottom cards in among the others, so it helps a draw while there are any.
- A change helps when what it changes is wanted, or when an Ability it takes away is in the way.
- Evolving a Pokémon takes away its Special Conditions and gives it the new card's Retreat Cost,
  by an effect or by the game's own evolving. So when who is Active matters, a card that would
  free a stuck Active or make it cheaper to retreat is wanted in play.

**Not known.** A value nobody has read, or that the engine can't run, says what is missing. The
part of a card that uses it (an Ability, an attack, a Trainer's or Energy's text) isn't supported:
relevance leaves it out, the rest of the card counts, and the answer names it
(`Odds::not_supported`; `this_turn` is false for an attack or a trigger of the opponent's turn, which
no goal of this turn could see). When such a part runs by itself on another play (an attach
trigger), or a Stadium in play does, no two cards are counted as alike.

**Known but for a Knock Out.** Damage counters placed or moved, and a change of HP (as it starts or
ends), may Knock Out a Pokémon, and Prize cards are taken for it. That isn't read as a gain:
it is named the same way, but the rest of the part still counts. While one could happen to an
opponent's Pokémon, cards in the prizes are told apart as they would be in the hand. A Stadium
that acts when a Pokémon is put onto a Bench is named too: what it does isn't read as a gain.

**Merging.** Every other card is **ignored**, and a draw counts ignored cards by **kind**:
cards of a kind are alike for the rest of the turn. A play that makes more than one search
(Hilda) may have room for ignored cards beside a wanted one, so the kinds are split by which of
those searches find them, and only those searches take ignored cards. In the deck and the prizes
more is alike: with no draw left that can help, a card there matters only if a search still
finds it, so which Items are prized no longer splits anything. The search checks the claim
itself: `Work::told_apart` lists cards a draw took as alike that a later position told
apart. It must be empty.

**The likeliest hands first.** A line goes through another draw only while it is likely enough to
get there. Past that it is valued by the plays that need no draw, where a card that only draws
can't matter and is ignored. Each pass lets less likely lines through, so every pass's odds are
a floor, and the pass where no draw was cut off is the answer. A search that is out of time
keeps what its last pass found and takes the earlier passes' odds for the rest, so its number is
a floor too (`tests/forward.rs` cuts real questions off partway and checks it).

**Left out**, all of which can only lower the odds: a play whose only gain is a thinner deck,
and what isn't known (above).

**Checks** (`tests/forward.rs`): against the exhaustive search, wherever both finish. On every
node of the wide run both finish (569, 2026-12-22) it was never above, and equal but at up to
three known nodes, where thinning the deck before Lillie's Determination does better. "X is
Active" goals on real nodes have their own test. Every card file's card on a small board, with each
of its words' descriptions hidden in turn, is checked against a search that reads no
description (`solver/src/solver/tests/described.rs`).

**The speed report** (`tests/speed.rs`, by hand): which questions are over the target time, which
search more than when last kept, whose positions cost more than usual, and which plays and draws
make the positions. The target is 20 s; it is a target, not a cap.

**Test lines.** `docs/test-lines.md` holds complicated lines from the owner with their exact odds,
worked out apart from the solver. The ones whose cards all have card files are tests
(`solver/src/solver/tests/real_lines.rs`); the others wait for their cards.
