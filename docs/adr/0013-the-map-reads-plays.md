---
status: proposed
---

# The map reads plays, word by word

**The map it was for is replaced** ([ADR 0017](0017-the-forward-search.md), 2026-12-21). Its reading of plays, word by
word, goes on as the one description relevance reads.

**Proposed, not decided.** Grilled by Claude without the owner on 2026-12-13 (#179), at the
owner's request, with a fresh agent answering as the owner from the recorded decisions. The
owner reviews it; "For the owner" at the end lists what only the owner can settle. Tickets
built from it say so.

[ADR 0009](0009-solver-pillars.md), pillar 8, says every DSL word is read once, from its own
fields. The catalogue ([ADR 0010](0010-the-map-of-ways.md)) doesn't yet: its unit is one
effect of a script, so a play's conditions are read nowhere and a cost is a way of its own,
never something the play needs (Lunar Cycle's condition and cost: the map answered "0%,
explored" where the reference search gives 11.31%); a word that moves cards is read for a
list of combinations of its fields (an attachment only from the discard pile to the Bench, a
discard only from the hand); and the words the map can't read are named by strings written
beside each effect.

Proposed:

- **The unit is the play.** A catalogue entry is one play: one source (a Trainer played, an
  Ability used, the Stadium in play used, an action of the game) with everything that happens
  when it is made, in order: the play's own first move by the rulebook (a card played from
  the hand leaves the hand), its conditions, its costs, its steps (per mode of a "Choose 1"),
  and the effect of anything the play fires. A way is a play and the piece it serves by one of
  its moves. A coin flip inside a play stays a chance step on the way.
- **What a way needs**, each read from the word's own fields:
  - its source's needs, as before;
  - every condition on the play, as a piece;
  - what each cost takes: the cards its move takes, where it takes them from, at least its
    minimum count (a cost is paid in full or the play can't be made);
  - what the serving move takes, narrowed by the piece served, as before, and what it needs
    where it puts them: a Pokémon passing the word's "onto" filter there, room where the
    place has a limit (a Bench spot);
  - for a move inside a `when`, that `when`'s condition;
  - what an earlier step takes, when the serving step reads that step's result.
  A step the serving move doesn't depend on adds no need (a step is done as far as it can
  be). That is safe only because a play that can't be made on a way whose needs all hold is
  not judged yet, never dropped (#198).
- **Pieces count.** A piece of cards is "cards passing a filter, at a place of a player's,
  how many": at least, at most or exactly a number. Needs on the hand are counted after the
  play's own first move, so "2 other cards" needs no rule of its own.
- **A condition is read once into a piece**, by one function, wherever it is written (a
  script, a `when`, a draw's "instead" amount, an attack's rules, a continuous effect's
  `when`). One that reads cards at a place is that place's piece (a Pokémon of that name in
  play, this Pokémon in the Active Spot, a Stadium of that name in play, exactly 6 Prize
  cards remaining), with whatever ways the map finds: the moves into or out of the place. One
  that reads no place (a Knock Out during the opponent's last turn) is a piece judged by the
  engine, by its own check of the condition on this board; its ways are proposed by the words
  that can change it, and when the sorting finds no such word it has no way, like any piece. No kind of
  condition is declared to have no way.
- **A condition on an amount is a second way.** A draw with an "instead" amount is the draw,
  and the draw needing the condition's piece: the second only proposes making the condition
  hold first. The engine gives the amount; the map never judges which is more.
- **Words that read an earlier step** get one rule for both kinds that exist (an amount
  counted from an earlier step's result, a condition on it): the later step is a way only
  with the earlier step done, so what the earlier step takes is a need of that way. How many
  it takes, when the player chooses, is a choice ([ADR 0014](0014-choices-and-needs-in-the-ranking.md)).
- **A word that moves cards gives its move from its fields**, for every value of them the
  engine runs (pillar 8), by one function with no list of combinations and no catch-all:
  whose cards, from where, to where, which cards, how many (chosen between a minimum and a
  maximum, every card there, or whichever come off the deck). Places are read from the
  engine's zones by one exhaustive match: every zone is a place with its owner (the Prize
  cards, the Lost Zone and under an evolved Pokémon are added), or a row of the holes list
  with its reason (a known top or bottom of the deck, a card being played). A side's moves
  are read, and serve nothing while no piece in the map is about that side. A value the
  engine doesn't run is a row of the holes list, and a card file that holds one fails a test;
  widening a word's values is an engine change, read by the same function. Room at a place
  that has a limit (a Bench spot) is the piece the map already holds, judged by the engine.
- **A change to something the engine judges.** Each word that changes one says once what it
  changes; the table "piece judged by the engine ← words that can change it" is derived from
  that (it was hand-written, #171, #183). A play whose effect has such a word with no card
  put into play ("during this turn, …") is a way to the piece, judged on a copy of the
  position with the play made.
- **Each action of the game states its card moves once** (no ticket yet: it waits for the
  owner's answers 1 and 2 below): a Stadium played also moves the
  Stadium in play to its owner's discard pile; evolving moves the covered card under the new
  one; a move of the Active out of play carries the rulebook's promotion, stated once for the
  Active Spot. What follows that is not a card move (Special Conditions gone, the covered
  card's Ability gone) is the engine's, on the copy: a piece the engine judges is served by
  any move of a card into or out of the place it reads. Rules of the game that move cards
  without being a play (a Knock Out, Prize cards taken) are stated the same way, or named as
  holes until they are.
- **An effect fired by a move is part of the play that makes the move.** A trigger states the
  move that fires it (this card attached from the hand, played from the hand onto the Bench,
  put from the hand onto a Pokémon to evolve it), and any play that makes that move fires it,
  an action or a card's effect alike. A "you may" is a choice with one way per answer. The
  case "an Ability that fires on its own" goes.
- **The holes list** is one module that sorts every type the DSL builds by exhaustive match:
  read (as what), not read yet (what is missing, for which values), or nothing the map needs
  (why). A test writes it to a file beside it, by DSL word, and fails when a word is missing
  or the file is stale. A word is sorted for what it does wherever it is written; that an
  attack ends the turn is a fact of the source (an attack's script), not of the word. An
  amount that reads the size of a place ("draw until you have N cards", "for each of your
  opponent's Benched Pokémon") is sorted not read yet: the plays that change that size for a
  bigger amount are the plays that serve no way (#160).

**Considered options:** one ticket per row of the hole list (each fills one combination of a
word's fields, which ADR 0009 says breaks pillar 8); keeping one entry per effect and adding
the play's conditions and costs to each (the play's moves still not together, so a fired
effect, a replaced Stadium and the promotion each stay a case); a condition that reads a turn
already over declared "fixed for the turn" (a kind of condition with no way by declaration;
the sorting gives the same answer with no rule).

**Consequences:** amends ADR 0010's "a way is one effect of a card file" (a way is a play and
the piece it serves) and its catalogue. Built in this order: the holes list; the places and
counts; moves by one function; the hand's every card moved, and a card onto a Pokémon it
evolves from at any distance (the holes that keep the most real nodes open); the entry
becomes a play with every board unchanged; costs become needs; conditions become pieces;
steps that read an earlier step; fired effects; a play judged on a copy and the derived
table. The actions' full moves wait for the owner. Needs
made lazily (ADR 0014) land before conditions and costs become needs: a need like "2 other
cards in the hand" has every draw and search as a way.

**For the owner:**
1. The actions' moves: the owner's note on #179 says each action states its full moves, "the
   rulebook's included" (the covered card's Ability gone, Special Conditions lost). This ADR
   states only card moves and leaves the rest to the engine on the copy.
2. The promotion as a rule of the Active Spot stated once (#184 asked: folded in, or a
   special case under pillar 7).
3. A Knock Out during the opponent's last turn as an ordinary piece judged by the engine with
   no word that changes it.
4. Places get an owner now (the opponent's side is read, and serves nothing until a piece
   reads it).
5. "A piece already above it" once pieces count and their cards overlap (the cost "2 cards
   in the hand" under the goal "Riolu in the hand"): the rule is left as it is; whether only
   the same piece should stop a way is open.
6. #168 (Energy Switch as an attachment from in play) was held as "expected to be absorbed".
   Its engine change (one attach word) is not in these tickets; the move between a player's
   Pokémon is read from its fields as the word stands. Widening an attachment, a discard or
   a search to zones the engine doesn't run today is engine work with no ticket yet.
7. The actions' full moves also need card files for the real cards #184 found (Megaton
   Blower, Scoop Up Cyclone, Chien-Pao), and #181's seams 2, 3 and 5 close with them.
