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

**Reworded for the forward search** (owner, 2026-12-21, [ADR 0017](0017-the-forward-search.md)):
pillars 1, 2, 3, 6 and 8 named the map of ways; their earlier wording is in git history. Work on
the line rules or the map, while the site still runs them, reads "relevance" as "the map".

1. **One relevance.** Everything that asks "what can still matter" (the plays tried, the cards
   counted together, the outs shown) reads the same relevance
   ([ADR 0017](0017-the-forward-search.md)).
2. **A play matters by what it brings about**, whatever it comes from: a Trainer, an Ability,
   an attach trigger, or an action of the game (bench, evolve, the turn's attachment, the
   retreat).
3. **A card is judged by what its effect does on this board**, never by its kind, a feature of
   its card file, or a test over the whole decklist. **Relevance proposes, the engine decides:**
   relevance reads what each effect's own text asks for and does (Night Stretcher needs a card
   in the discard pile; a retreat needs its cost paid, by the rulebook). It holds nothing
   about what other cards or rules do to that play (an effect that prevents evolving, a cost
   another card raises). Those are the engine's: the play is proposed, the engine is asked,
   and a refused play isn't made.
4. **Rules belong to kinds of fact**, never to a goal, a card or a deck, and are written once.
5. **Card knowledge lives only in card files.** The solver grows by DSL word and by kind of
   fact, never by card.
6. **When in doubt, try it; value exactly.** Relevance decides what is tried, and doubt counts
   as relevant. The odds come only from the engine and the chance steps, and nothing is merged
   or left out except by a fact of the turn that no later play undoes. One exception (owner,
   2026-12-21): plays that only thin the deck are left out until they are built.
7. **A special case needs the owner's OK**, with the general rule it stands in for named.
8. **Every DSL word is described once, from its own fields** (owner, 2026-12-12; reworded
   2026-12-21). A card file says everything a card does in DSL words, and each word's
   description says what that is: cards moved from one place to another (a search, an
   attachment, a discard, a draw), something the play needs (a cost, a condition), a limit
   (once a turn), a change to something the engine judges (a Retreat Cost), an amount taken
   from another step. It comes from the word's own fields, the ones the engine runs, for
   every value they can hold, never from a list of the combinations met so far ("an
   attachment from the discard pile to the Bench"). The solver has no rule for a combination
   of words: the engine plays it. A word, or a value of one, that isn't read is **not known**:
   it counts as one that may matter, and is on the one list of how every word is read.

**How a session checks itself.**
- **The "read from" line.** For every condition a solver change adds, the ticket and the built
  comment say how the code decides it: applied by the engine on this board, read from the
  card file by DSL word, or read by kind; and which existing rules answer the same question.
  The owner and the unblock session read it to spot a rule that breaks a pillar.
- **No silent dead ends** (owner, 2026-12-11). What isn't read is "not known", never "can't
  matter" and never an empty list or a catch-all. A card wrongly ignored never over-claims, so
  a check that the odds aren't too high can't catch it; only a loud gap, or an equal answer
  from a search that reads no descriptions, can. (Found in M6c 05–06: a card in the deck fell
  to a catch-all and was dead, so Nest Ball benching Latias ex was never a way.)
- **One list of how every word is read** (owner, 2026-12-12, as the holes list; ADR 0017). Every
  DSL word has a row for each value its fields can hold: what it moves, what it changes, what
  it needs, nothing (and why), or not known. A test writes the list and fails when it is stale
  or a public word has no row. A session that adds a DSL word describes it in the same change,
  or says in its summary that it left it not known. A word read for only some of its values
  ("a discard, from the hand") is not known for the others. Until M6d builds this list, the
  map's own, `solver/src/solver/map/holes.md` (#199), is still kept by its test.
- **Checked against a search that reads no descriptions** (owner, 2026-12-21). The exhaustive
  search's usual speed-ups read the descriptions too, so one wrong description could mislead
  both searches. The checks of single words and of pairs run with those speed-ups off.
- **The same card by every route.** A new kind of play is tested from every zone its card can
  come from and by every kind of move that can take it there (a search, a draw, a search
  straight to the Bench, a recovery): the same card reaching the same place gets the same
  judgment.
- **A gap that breaks a pillar is a question, not a default.** A play judged by a card's zone,
  route, name or kind instead of what its effect does, or a rule narrowed to the cases a
  ticket's boards hold, is parked for the owner (or built general), never listed as a default
  or a "known limit". The unblock session checks every default against the pillars before
  recommending it.
- **The by-kind count.** A test lists every place the solver rules ask what kind a card is
  (`is_tool()`, `is_stadium()`, `Kind::`, a Trainer's subtype) against a list with a reason
  for each ("the turn's Stadium play is a limit of the game"). A new one fails the test until
  it is justified in the list or the card is judged by its effect. Claude sorts the list into
  those that are plainly a limit of the game and those that need the owner's judgment; the
  list shrinks as the old solver goes. The test is `solver/tests/by_kind_count.rs` and the list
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
