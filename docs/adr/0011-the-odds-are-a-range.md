# The odds are a range that narrows

ADR 0004 promised one number per line: sound (never above what the line really gets), not
complete, with "no estimates, no sampling". A goal too large for the position budget gets no
number at all ("Too big for now"). The map of ways ([ADR 0010](0010-the-map-of-ways.md))
reaches further than the line rules did (every place, cards still in the deck), so more goals
would be too big, and most of that size is in ways and draws that barely move the answer.

Decided (owner grill, 2026-12-11, #129): the answer is a **range**, from a **floor** to a
**ceiling**, that narrows as the solver works.

- **The floor** is the best odds over what was explored: never above the truth. **The
  ceiling** is never below it (`ceiling.rs` already gives one from where the goal's cards may
  be). They meet when everything was explored.
- **An open draw group has its own ceiling** (owner, 2026-12-12, #178; it overturned counting
  each open group as 1): the goal's ceiling at the group's own position, after its outcome,
  from `ceiling.rs` as it is. A read's ceiling is still never more than the goal's ceiling at
  the read. A group whose own ceiling is 0 is closed without being valued. Each group's
  ceiling costs one position, counted toward the budget and reported apart.
- **A hole counts toward the ceiling** (owner, 2026-12-12, #180; it overturned listing a hole
  without moving the range): a card of the player's decklist with a word the map can't read
  yet (ADR 0009, "The holes list") may be the line, so the answer's ceiling is the goal's
  ceiling at the node. The floor and every line found are untouched; valuing can't narrow
  it, so it spends no positions.
- **Easing is only by leaving work out**: a way not followed, a draw group not valued. A way
  not followed is never played, so the cards only it reads count as harmless and the odds stay
  exact for the lines tried. **No sampling**, as before.
- **One ranking.** Ways and draw groups still open are ranked together by how much they could
  still move the answer: the chance of reaching them times the gap between floor and ceiling
  there (for an open group, its own ceiling). A 90% group comes before a 10% one; the most likely path to the goal comes first, a
  path with no draw on it having chance 1. The solver always works on the top one.
- **The read joins the ranking** (owner, 2026-12-12, #154; the trial's first node, "Lunatone
  is Active" with the retreat alive, ran for minutes in a read that made every line before
  valuing any, and never answered). A way the read hasn't followed yet is an **open way**:
  nothing in the floor, the ceiling at its read in the ceiling, ranked with the open groups.
  Ties go to what is quickest to check: a way with no draw on it before one with a draw, then
  a way whose needs all hold before an unmet one, then the fewest unmet needs, then the map's
  order. A way followed to a chance step has its own ceiling, the goal's ceiling at the
  position before the draw (one position). So a read stops proposing once a line it made
  reaches the ceiling there. Amended by [ADR 0014](0014-choices-and-needs-in-the-ranking.md)
  (built for needs, #200): open ways are at any depth. A way followed whose needs don't all
  hold makes no line; each way to its first need not holding is an open way under it, ranked
  by the same rule, and the way followed is the best of what it grew, as a read is. A need a
  later need's line undid is made again, and the way's next order of its needs is an item of
  the ranking (nothing in the floor, the ceiling at its read in the ceiling) once an end in
  the orders listed met one. Amended again by ADR 0014 (built for choices among cards not in
  play, #201): a choice the way doesn't settle on such a play is a node of answers. Its first
  answer (the one the way's pieces ask for) is played on; its other answers are one item of
  the ranking under the way followed (nothing in the floor, the ceiling there in the
  ceiling, ranked after the ways on a tie), listed one at a time, each a line, and never
  taken once a line above reaches the ceiling there.
- **A draw's groups are listed when the ranking reaches its chance step**, likeliest first, one
  at a time (owner, 2026-12-12, #154; a batch of 4 at first, #187, then one, #189: listing the groups of Lillie's Determination drawing
  8 took minutes before anything was valued). Until then the chance step counts the goal's
  ceiling at its position. The groups not listed yet are the **unlisted draw groups**,
  counted together: nothing in the floor, their chance times that ceiling in the ceiling.
  Each group listed is one position, toward the budget like all other work, so a big draw
  can't stall the range unseen. Nothing is sampled: a group listed is exact.
- **It stops** when the range is narrower than a set width, 1 percentage point to start with,
  or at the position budget. Later the page may show the number at that width and keep
  refining in the background.
- **The thinning levels stay.** They are the player's choice of what to give up for the best
  odds, not a size control; the range is "the best odds within what you allowed".
- **The page** shows the range when the two differ, and what was left out. Internally always;
  how much of it a player sees can change.

**Considered options:** sampling big chance steps (M6 20, removed by ADR 0004: an "About"
number on most real goals, and nothing sound to say about it); following ways nearest the goal
first with the budget as the cut (no account of how likely a draw group is); a rule that
estimates each way's worth and drops the smallest (hard to get right, and the ranking does it
from numbers the solver already has).

**Consequences:** amends ADR 0004's "what the number promises": the floor keeps the old
promise, the ceiling is new, and a missed line is still a line the map doesn't hold. Late in a
game, with fewer ways and smaller draws, the range closes fully. The width is a number to
tune once real runs exist. Built as step 2 of M6c, early, so results can be tested from the
start.
