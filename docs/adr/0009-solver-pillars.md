# The solver's pillars

The one-model redesign (ADR 0008) was meant to make the solver general: a new card or a new
goal should need no new solver rule. It got part of the way. Rules kept arriving one Analysis
report at a time (#118 to #128, all from one Lucario node), and several judged a card by its
kind or by a feature of its card file: a Stadium refused as a thin because its card file
"raises a cost" though no Pokémon it applies to was in the decklist (#120); a switch counted
as a way to the Active Spot only when a Trainer gave it (#133). The owner caught each in
review. With 103 card files of some 2,200 cards in Standard, that doesn't scale for one owner
and Claude.

Decided (owner grill, 2026-12-11, #129): the pillars below are the solver's design rules, and
**all solver work follows them strictly**.

1. **One map.** Everything that asks "what can still get me there" (the lines proposed, what
   the draw groups keep apart, the outs shown, "no way", what a play costs) reads the same
   map of ways ([ADR 0010](0010-the-map-of-ways.md)).
2. **A piece is a fact; a way is anything that makes it true**, whatever it comes from: a
   Trainer, an Ability, an attach trigger, or an action of the game (bench, evolve, the turn's
   attachment, the retreat).
3. **A card is judged by what its effect does on this board**, never by its kind, a feature of
   its card file, or a test over the whole decklist. **The map proposes, the engine decides:**
   the map holds what each effect's own text asks for and does (Night Stretcher needs a card
   in the discard pile; a retreat needs its cost paid, by the rulebook). It holds nothing
   about what other cards or rules do to that play (an effect that prevents evolving, a cost
   another card raises). Those are the engine's: the play is proposed, the engine is asked,
   and a refused play drops the line ([ADR 0007](0007-refused-line-skipped.md)).
4. **Rules belong to kinds of fact**, never to a goal, a card or a deck, and are written once.
5. **Card knowledge lives only in card files.** The solver grows by DSL word and by kind of
   fact, never by card.
6. **Propose freely, value exactly.** The map decides what is tried; the odds come only from
   the engine and the draw groups, and nothing is merged or pruned except by a fact of the
   turn that no later play undoes.
7. **A special case needs the owner's OK**, with the general rule it stands in for named.
8. **Every DSL word is read once, from its own fields** (owner, 2026-12-12). A card file
   says everything a card does in DSL words, and the map reads each word for what it says,
   whatever that is: cards moved from one place to another (a search, an attachment, a
   discard, a draw), something the play needs (a cost, a condition), a limit (once a turn),
   a change to something the engine judges (a Retreat Cost), an amount taken from another
   step. The reading comes from the word's own fields, the ones the engine runs, for every
   value they can hold, never from a list of the combinations met so far ("an attachment
   from the discard pile to the Bench"). Words that only mean something together (a draw
   that counts the cards a discard took) get one rule per kind of combination, never per
   card. A word the map can't read yet is a **hole**: named, and listed with every other
   hole in one place.

**How a session checks itself.**
- **The "read from" line.** For every condition a solver change adds, the ticket and the built
  comment say how the code decides it: applied by the engine on this board, read from the
  card file by DSL word, or read by kind; and which existing rules answer the same question.
  The owner and the unblock session read it to spot a rule that breaks a pillar.
- **No silent dead ends** (owner, 2026-12-11). Code that proposes or judges ways handles every
  kind of piece, zone and move, or says so: a case it doesn't handle yet gives "not judged
  yet" in the dump, which the tests refuse like an unvalued chance step, never a dead way or
  an empty list. A dead way never over-claims, so the odds checks can't catch a missing line;
  only a loud gap can. (Found in M6c 05–06: the engine's copy check took candidates only from
  the hand, the discard pile and play, and a card in the deck fell to a catch-all and was
  dead, so Nest Ball benching Latias ex was never a way.)
- **The holes list** (owner, 2026-12-12). Every DSL word is sorted, with no catch-all: read,
  not read yet, or nothing the map needs (it changes nothing a piece or a way is about). A
  word not read yet gives "not judged yet" in the answer wherever a decklist holds it, and
  the answer's ceiling is then the goal's ceiling at the node (ADR 0011, #180). That is
  for the solver and its tests: the player sees the floor and the decklist's unsupported
  cards, not a range a hole raised (owner, unblock of #187). A piece's trace line may still
  say "no way" when a hole could reach it; the answer never names it as having no way. A
  session that adds a DSL word sorts it and reads it in the same change, or says in its
  summary that it left a hole. A word read only for some of its values ("a discard, from
  the hand") is a hole for the others, and filling it one combination at a time breaks
  pillar 8. The list is `solver/src/solver/map/holes.md`, written by the test beside the
  sorting module `holes.rs` (#199): a folding tree, group → DSL word as card files write it
  → one row per value of the word's fields, each read (as what), not read yet (what is
  missing, and whether the answer names it for the decklist, where a line meets it, or by
  the word it is in), or nothing the map needs (why); then every zone of the engine and the
  rules of the game that move cards without a play. The test fails when the file is stale
  or a public word of the DSL has no row.
- **The same card by every route.** A new kind of way is tested from every zone its card can
  come from and by every kind of move that can take it there (a search, a draw, a search
  straight to the Bench, a recovery): the same card reaching the same place gets the same
  judgment.
- **A gap that breaks a pillar is a question, not a default.** A way decided by a card's zone,
  route, name or kind instead of what its effect does, or a rule narrowed to the cases a
  ticket's boards hold, is parked for the owner (or built general), never listed as a default
  or a "known limit". The unblock session checks every default against the pillars before
  recommending it.
- **The by-kind count.** A test lists every place the solver rules ask what kind a card is
  (`is_tool()`, `is_stadium()`, `Kind::`, a Trainer's subtype) against a list with a reason
  for each ("the turn's Stadium play is a limit of the game"). A new one fails the test until
  it is justified in the list or the card is judged by its effect. Claude sorts the list into
  those that are plainly a limit of the game and those that need the owner's judgment; the
  list shrinks as the map lands. The test is `solver/tests/by_kind_count.rs` and the list
  `solver/tests/by_kind_reads.md` beside it: a folding tree, group → file → function, with
  each read's count and reason under its function. It counts `solver/src/solver/` but its tests, and the card file's
  kind-only variants (`CardEffect::Tool`, `CardEffect::Stadium`, `CardEffect::Item(_)`) as
  reads too; the engine and the card DSL are not counted.

**Considered options:** keeping the rule as a paragraph in `CLAUDE.md` and the queue
instructions (two copies since 2026-12-10, already worded differently, and nothing a session
could check its work against).

**Consequences:** this file is the pillars' one home. `CLAUDE.md`, `docs/solver.md`,
`docs/queue-instructions.md` and the `tdd`, `ticket`, `card-file` and `to-tickets` skills
point here and don't restate them.
