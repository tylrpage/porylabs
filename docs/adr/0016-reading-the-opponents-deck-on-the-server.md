# Reading the opponent's deck, on the server

A page where the player adds the opponent's cards as they see them, and porylabs says what else
is likely in that deck and in how many copies (owner, 2026-12-21). It is worked out from recent
tournament decklists, kept in a D1 database; a Pages Function does the math and returns only
the results. The lists never reach the browser and no page shows one.

**The model:** every real list is a candidate. A list starts with a weight (recency, placement,
how many players copied it), and each card seen, and how many cards have been seen without a
card the list plays, raises or lowers it. A list a card or two off loses weight but is not ruled
out. A card's odds are the sum over the candidates; an archetype name is whatever the surviving
candidates share. The weights are settled by a test that predicts newer lists from older ones.
The first version does not read "they would have played it by now": a card held in hand is not
evidence.

**Why:** players copy recent lists. In 751 Dragapult lists from 30 online tournaments
(2026-12-06 to 2026-12-22), only 342 were distinct. Counting which cards appear together misses
what has *not* been seen, often the stronger clue. On the server, the lists can be refreshed
without a deploy and are not handed out.

**Considered options:** co-occurrence counts (no evidence from absence, can't recognise a
copied list); archetypes and variants as separate rules (the candidates already give them); the
lists in a static file (small enough, about 230 KB for 3,000 lists, and works offline, but it
redistributes them and needs a deploy per refresh); summarised builds in a static file (loses
which cards go together).

**Consequences:**
- The scope rule loosens: archetype names and card odds from tournament lists may be shown.
  Showing decklists, placements or meta shares is still not what the site is for, though a hint
  of them in the results is fine. Player names are never stored.
- An exception to "all compute client-side": each card added is a request, and the page needs a
  connection.
- Results are estimates and say so. They never enter a game record (ADR 0001).
- Free limits shape the storage: lists are packed into few rows, since one row per list would
  spend D1's 5 million daily row reads after about 1,600 lookups at 3,000 lists. A request has
  10 ms of CPU; the first one after a quiet spell is the tight case, to be measured on
  Cloudflare. The 100,000 daily requests are shared with reports and share links, so the
  endpoint is rate limited.
- The source is Limitless's public tournament API. No published terms were found on using
  results derived from it, so porylabs asks Limitless before launch and credits them.

**First accuracy test** (2026-12-21, `tools/deck-reading/`: `fetch.mjs`, then `accuracy.mjs`):
500 lists from 2026-12-17 to 22, predicted from 4,913 distinct older lists, with the cards seen
drawn at random. Share of the hidden cards guessed right, by cards seen:

| | 5 seen | 10 seen | 20 seen |
|---|---|---|---|
| Overall popularity | 39.8% | 38.3% | 35.5% |
| Simple counting | 83.5% | 87.7% | 87.7% |
| The model | 85.1% | 89.0% | 89.9% |

The model's lead is small but clear (every 95% interval is above zero). 34% of the lists were
exact copies of an older one. Placement didn't help, and recency and copying barely mattered,
over these six weeks. The model is overconfident on likely cards (at 10 seen, claims averaging
89% came true 82% of the time). Not tested: the order players really show cards in.
