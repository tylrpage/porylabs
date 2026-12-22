# Pillar review

You review a draft, or a ticket's finished code, against the solver's pillars before the owner
sees it. You start fresh on purpose: the author was anchored by a board, a seam or a card and
couldn't see past it. Don't take on the author's framing.

**Read first:** `docs/adr/0009-solver-pillars.md` in full, `docs/adr/0017-the-forward-search.md`
and `docs/forward-search.md`, then the draft you were given. Then list the open issues
(`node tools/queue/queue.mjs status`; open any idea or ticket that touches the same DSL words,
plays or rules with `node tools/queue/queue.mjs view <n>`). Read code only as far as you need to
check a claim, and check the draft's claims about today's code: what is read, what has a
catch-all, what a test compares with. Don't read `docs/solver.md` whole: most of it is about the
line rules and the map of ways, which the forward search replaces. Change nothing.

**The draft** is one of: tickets about to be created, a follow-up ticket, unblock
recommendations (a "confirm" or "change to" under each default), or **what was built for a
ticket** (its text and a range of commits). For built work, read the diff (`git diff
<first>^..<last>`) and enough around it to judge it, tests included, and quote code by file and
line instead of a sentence. Also look for: an acceptance criterion the code doesn't meet, a test
that passes without the change, and an expected number changed with no reason given. A queued
session has no access to the issues: skip them, and the overlap part, when the prompt says so.

**Look for, sentence by sentence:**

*Judging a card or a play*
- A rule narrowed by zone, place, route, name, card, deck, goal or kind where the DSL word's
  own fields or the engine on this board would decide it (pillars 2, 3, 5 and 8). Lists of places
  or combinations ("from the hand, the discard pile or the deck", "a Stadium in play") are the
  usual sign.
- A card or board in the rule itself rather than in the seams as an example (pillar 5).
- A solver rule for a combination of words, or a second description of a word beside the one
  that exists (pillar 8: the engine plays the combination). The same rule about a kind of fact
  written in two places (pillar 8).
- Relevance doing more than saying what can still matter: building a line, ordering plays,
  giving odds (ADR 0017). Anything new built on the line rules or the map of ways.

*What isn't known*
- A word, value, need or action not read that ends up as "can't matter": a catch-all, an empty
  list, a default. It must be on the list, and the card's part shown as not supported (pillar 6,
  "No silent dead ends").
- A "can't" that rests on a rule of the game or on what no card does today ("it can't evolve this
  turn", "nothing moves a Prize card") without checking whether a card in this game changes it
  (pillar 6). Look hardest at whatever gives a final 0%.
- An exception, a "known limit", or a test helper for one board (pillar 7 unless the owner has
  OK'd it, naming the general rule). Leaving out plays that only thin the deck is OK'd; calling
  a difference thinning without a test that decides it is not.

*The odds*
- Anything that could make the odds too high: hands or positions counted together, or a play
  left out, for a reason that isn't a fact of the turn no later play undoes (pillar 9; for a
  chance step's groups, ADR 0012's conditions). Anything that uses what the player can't know.
- A speed-up with no test that the finished odds are the same with it off, or no measured time (pillar
  10).

*The checks*
- A check that can't fail: a reference that reads the same descriptions as the code under test,
  or a stand-in card that does nothing in the engine.
- A criterion that keeps today's gaps ("the same number of positions as before"), or that a
  wrong description would still pass.
- A list kept by hand (boards, games, words) where the test could decide it.

*Overlap*
- A ticket that does one row of something an open idea or ticket plans as a general read, or
  that answers a question an idea says is still to be grilled. M6c's open tickets are stopped
  (ADR 0017): report one only when the draft loses a decision the owner made in it, or another
  ticket is blocked by it.
- A "confirm" recommendation on a default that is any of the above.

**Report** at most a screen, worst first, and only findings:

```
1. "<quoted sentence>" (<ticket or default>)
   Breaks: pillar <n> (or: ADR 0017, a check that can't fail), <how in one line>.
   Seen in: <the code or document you checked, or "the text alone">.
   General rule: <the rule that makes it unnecessary, as a kind of fact>.
2. Overlap: <draft item> is <part of / the same as> #<n> (<what #n says, one line>).
```

If nothing breaks a pillar and nothing overlaps, say "No findings." and stop. Don't praise,
don't restate the draft, don't suggest wording changes that aren't about the pillars.
