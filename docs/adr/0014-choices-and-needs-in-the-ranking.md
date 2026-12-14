---
status: proposed
---

# Choices and needs join the one ranking

**Proposed, not decided.** Grilled by Claude without the owner on 2026-12-13 (#182, and the
speed pass of #188), at the owner's request, with a fresh agent answering as the owner from
the recorded decisions. The owner reviews it; "For the owner" at the end lists what only the
owner can settle. Tickets built from it say so.

[ADR 0011](0011-the-odds-are-a-range.md) put the ways to the goal and the draw groups in one
ranking. Two things stayed outside it. A way's needs are made eagerly, every way to every
unmet need followed before anything is valued. And a choice on a play gets one fixed answer
(the card the way wants, else the cards the lookup knows least), which is a guess wherever
the way doesn't settle the choice: a search that may take more, a discard of two from a hand
of different cards. On node 47 of the Mega Lucario ex game the map reaches a floor of 58.3%
in 100,000 positions where the site's solver finds 97.58% (#188).

Proposed:

- **Needs are made lazily.** Following a way whose needs don't all hold makes no line: it
  opens the ways to its first need not holding, each an open way in the one ranking, at any
  depth. The answer's tree gets a node for "this line so far, and what is still to make", the
  best of its open ways, as a read is. Ties as ADR 0011 says. A need a later need's line
  undid is made again. The order a way's needs are made in is itself a node of answers not
  listed yet: the catalogue's order first, another listed only when an end can't be made in
  the orders listed so far. No end is dropped for its order.
- **A choice the way doesn't settle is a node of answers not listed yet**, whatever kind of
  choice of the player's (a search's cards, a discard, the Energy that pays a Retreat Cost,
  the Pokémon an attachment goes to, a promotion, how many). Each answer listed is a line
  valued like any other, and the node is the best of them. It lists by the rule of every
  node of things not listed yet (#189): one at a time, as the ranking reaches it. A mode and
  a "you may" stay one way per answer. A choice the opponent makes stays the
  case not judged yet that it is today.
- **One answer.** Two options are one answer when the engine merges them as duplicates
  (#169; #193 later). Then, for cards not in play, answers that differ only by cards of one
  lookup class are one answer: the same classes that stop a draw group's splitting. Cards in
  play are instances and stay apart unless the engine merges them. So the answers are how
  many cards are taken from each class, within what the choice allows.
- **Order, and stopping.** The first answer listed takes only what the way's pieces ask for.
  When its line reaches the ceiling there, no other is listed: nothing under a read at its
  ceiling is taken (ADR 0011). Otherwise the others are open items; the order among them
  (cards that are ways first, fewer extra cards first) only breaks ties.
- **A choice a later step reads** (#176: how many to discard for "draw 3 for each") is the
  same node, its answers differing by count. No rule of its own.
- **Under a coarse group** ([ADR 0012](0012-draw-groups-split-on-demand.md)) a choice's
  options are those of the hand valued; an answer only other hands of the group have is
  reached by the group's split, below. One rule for both.
- **A coarse group splits one class at a time.** Today a coarse group whose lines close below
  its own ceiling splits by every lookup class at once, which is where the positions go
  (#188). Instead, a way met under the group whose need a card of a class the group counts
  together could meet asks for that class's split: an open item, as ADR 0012's needs are,
  ranked by the chance the class is there times the gap. The hand valued keeps its valuing in
  the sub-group it belongs to. The group keeps its own ceiling until its parts are each one
  lookup class, so the range is sound at every step and the worst case is still the lookup's
  groups; the classes nothing asked for are split last.
- **A node closed is remembered.** A read, or a need being made, that is fully explored with
  nothing not judged is a fact of what it was asked: the position as the player knows it, the
  pieces still to make and above, the prints wanted, the coarse groups above. Asked again, it
  gives its value and line without being made again. Reuse across different coarse groups
  waits for #193.
- **An item's rank counts what it could still move through every best-of above it.** Under a
  read, an item of one line can't move the answer by more than that line's ceiling less the
  read's floor. That is ADR 0011's "how much it could still move the answer" worked out, not
  a new order.

**Considered options:** one ticket for needs and choices together (the owner's "rewritten
once", #182; it won't fit a queue session, so three tickets designed together: needs, then
choices among cards not in play, then among cards in play, the first with the node kinds all
need); #176's own rule, reading by DSL word whether a later step reads a
choice (not needed once every choice not settled is valued); every order of a way's needs
listed up front (a factorial; another order is listed only when an end can't be made); working first on
the line with the highest ceiling, ties to the highest floor (it brings node 23 back near 124
positions, but a line with thousands of small items starves the rest, and the floor is what
the player sees: to be measured against the rank above before anything is decided); sharing
reads still open (the tree becomes a graph: after the numbers).

**Built so far:** needs made lazily, with the node of orders (#200; `docs/solver.md`, "A way's
needs are made lazily"); a choice among cards not in play as a node of answers, which closes
#176 (#201; `docs/solver.md`, "A choice the way doesn't settle"). Not built: choices among
cards in play, the opponent's choices, the class-at-a-time split, the node remembered and the
rank through every best-of. The ADR stays proposed until the owner's review.

**Consequences:** amends ADR 0011 (open ways at any depth; a node of answers) and ADR 0012
(what a closed coarse group splits by, and its order). #176 closes with the ticket for
choices. Every speed ticket waits for #197's table of today's numbers, so each has a before.

**For the owner:**
1. Three tickets for needs and choices where the owner said one.
2. The ranking: the rank worked out through each best-of (ticketed), against working first
   on the line that can close the read (not ticketed, not measured); #197's table and the
   numbers each ticket reports are the evidence.
3. Whether a coarse group may close at its lines' value once no way asks for a split, without
   splitting by every class. It would save the most positions; it needs an argument that no
   hand of the group has a line the valued hand's ways never asked for. Not proposed here.
4. An opponent's choice: not judged yet as today, or the worst answer in the floor.
7. "One answer" by the lookup's classes goes further than the owner's "same print, same
   answer" (#182), following the idea's own "options with one key are interchangeable", and
   it settles part of what #193 says is still to grill (one alike test, owned by the engine).
5. The speed bar for the takeover (#162).
6. When #193 (copies alike) is grilled: "one answer" and "a node remembered" both lean on it.
