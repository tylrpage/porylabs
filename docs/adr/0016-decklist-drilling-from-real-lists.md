# Decklist drilling, from questions written ahead of time

A public page that trains players to read a deck from a few of its cards (owner, 2026-12-21).
It shows some cards and asks which archetype the deck is, or how many copies of a card it plays
("this Dragapult deck shows Risky Ruins and Shaymin: how many Crushing Hammer?"). A scheduled
job writes the questions from recent tournament decklists into a D1 database, replacing the
last set, and a Pages Function hands them out in batches.

**No public lookup:** porylabs offers no page or endpoint that takes the cards seen and returns
the likely deck, since that would help a player cheat during a game (owner). The model may be a
local debugging tool, and may later serve the replay view, which shows finished games; how to
keep that to finished games is open. One exception (owner, 2026-12-23): the model may order the
recorder's card picker, without naming a deck, showing odds or listing what it expects
(`docs/adding-plays.md`, "The card picker").

**The model:** every real list is a candidate. A list starts with a weight (recency,
how many players copied it), and each card seen, and how many cards have been seen without a
card the list plays, raises or lowers it. A list a card or two off loses weight but is not ruled
out. A card's odds are the sum over the candidates; an archetype name is whatever the surviving
candidates share. The weights are settled by a test that predicts newer lists from older ones.
The first version does not read "they would have played it by now": a card held in hand is not
evidence.

**A question** starts from a real list. Every answer that is reasonable from the cards shown is
right (owner: "not being wrong", rather than the exact answer), and a question is asked only when
there are few of those and the list's own answer is one. Lists far from any well-known build are
left out.

**Why:** players copy recent lists. In 751 Dragapult lists from 30 online tournaments
(2026-12-06 to 2026-12-22), only 342 were distinct. Counting which cards appear together misses
what has *not* been seen, often the stronger clue. Questions written ahead need no model on the
server, and refresh without a deploy.

**Considered options:** a public lookup page with the model running per request (decided first,
the same day, then dropped: a cheating aid, and tight against the free 10 ms of CPU);
co-occurrence counts (no evidence from absence, can't recognise a copied list); archetypes and
variants as separate rules (the candidates already give them); questions in a static file (a
deploy per refresh).

**Consequences:**
- The scope rule loosens: archetype names, some of a deck's cards, and card counts from
  tournament lists may be shown. Showing decklists, placements or meta shares is still not what
  the site is for, though a hint of them is fine. Player names are never stored.
- An exception to "compute client-side": the job runs elsewhere, and the page needs a connection
  for each batch.
- Batches stretch the free 100,000 daily function requests, which reports and share links also
  use; the endpoint is rate limited as they are.
- Placement isn't used: it didn't help (below).
- The source is Limitless's public tournament API. No published terms were found on using
  results derived from it, so porylabs asks Limitless before the page is linked anywhere, and credits
  them. It may be live meanwhile, linked from nowhere and out of search results (owner, 2026-12-24).
- The page, the questions and the job are specified in `docs/decklist-drilling.md`. Open: where the
  job runs.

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

**Question check** (same day, a throwaway script): 8 random cards from each of 500 later lists.
When the model was at least 95% sure, it was right on the archetype 99% of the time (292 hands),
on counts typical of the archetype 96%, and on counts the cards shown give away 88%. Agreeing
with the source list, as above, removes those misses from the questions asked.
