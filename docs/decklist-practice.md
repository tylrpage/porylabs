# Decklist practice

The page where a player practises reading a deck from a few of its cards (M10). Why it is built
this way, and the model behind it: [ADR 0016](adr/0016-decklist-practice-from-real-lists.md). Status:
designed 2026-12-21, not built. **(owner)** marks what the owner decided; the rest is proposed.

## The page

- "Decklist practice" (owner) at `/decklist-practice`, in the site nav. Endless: one practice question at a time, with a streak (owner).
- **Shows** about 7 cards of a real deck as card pictures, with ×N for copies seen.
- **Asks** one of:

| Kind | Asks | Answered by |
|---|---|---|
| Archetype, easy | Which deck is this? | Four choices, the wrong ones similar decks (owner) |
| Archetype, hard | Which deck is this? | Typing, then picking from every archetype (owner) |
| Staple count | How many copies of this card? | 0 to 4 (owner) |
| Energy count | How many basic Metal Energy? or: how many Energy in all? (owner) | A number; one off still counts as right |
| Count from a fact | The same, where a card shown changes the usual answer | 0 to 4 |

  The page never says that a count question rests on a fact: spotting that is the skill.
- **After an answer:** right or wrong, the right answer, and **why** (owner), then Next. For a
  count from a fact, the why is the deck fact: "Blaziken ex decks rarely play Crushing Hammer:
  6%, against 48% of all Dragapult decks." For a staple: "94% of Dragapult decks play exactly 1."
  For Energy, the usual count and the range: "Usually 16: 95% of Mega Excadrill decks play 15 to 17."
- **Streak:** right answers in a row, and the best one, kept in this browser. No accounts.
- **Filter:** all decks, or one archetype (which then asks only count questions); and difficulty.
- Says where the questions come from ("Based on recent online tournament decks from Limitless"),
  and when they were last refreshed.
- States: loading, can't connect (with Try again), no questions for this archetype.

## Difficulty (owner: rate questions by the kinds of cards shown)

An archetype question is made to a difficulty, by choosing which cards to show:

| | Shows | Answered by |
|---|---|---|
| Easy | Pokémon, one of them in the archetype's name where there is one, and its basic Energy types | Four choices |
| Medium | Pokémon and Trainers, none named in the archetype | Typing |
| Hard | Only Trainers | Typing |

Checked on 250 later lists (2026-12-21), by how often the model named the archetype: 7 Pokémon
92%, any 7 cards 87%, 7 Trainers 76%, 5 Trainers 70%, and 5 Trainers with the basic Energy types
82%. So the Energy types are a real hint. The model must still be confident for a question to be
asked; that happens for 40% of hands of 7 Trainers, enough to write hard ones.

A staple or Energy count is easy, a count from a deck fact is hard. Once the page is in use, how
often players get a question right could rate it better, but that needs answers sent to the
server, so not in the first version.

## Energy counts

Basic Energy goes well above 4, so 0 to 4 doesn't fit: Mega Excadrill usually plays 16 Metal, Mega
Rayquaza 10 Fire. Exact counts also vary within an archetype. Over the 30 most played archetypes,
the usual count of a basic type was exact in 80% or more of lists for 13 of 39 types, but within
one for 29 of 39 (all Energy together: 7 and 26 of 30). So one off is right, and an Energy
question is asked only where 80% or more of the archetype's lists are within one of the usual
count.

## Deck facts

A deck fact says how one card in a deck changes the odds of another, within one archetype
(Dragapult builds count together). The job finds them by counting distinct lists, so a much-copied
list counts once, and keeps one only if:
- it changes the odds a lot (first cut: by 35 points or more, to 12% or less or 92% or more);
- it rests on enough lists (first cut: 15);
- **it also holds in newer lists** it wasn't found in. 83 of 102 did in the first try;
- it isn't an evolution line, or two ACE SPECs. "One ACE SPEC per deck" is taught as a rule,
  with its own why.

## The daily job

1. Fetch new tournaments from Limitless's API (at most 50 requests per 5 minutes). Names of
   players are dropped before anything is saved.
2. Find the deck facts.
3. Write practice questions from well-known lists (first cut: played 5 times or more, in an
   archetype with 60 or more entries). A question is kept only when the model is confident and
   agrees with the list, and its why is clear: a count is a staple's (80% or more of the
   archetype play that number), an Energy count (above), or backed by a deck fact.
4. Check the new set (enough questions, enough archetypes), then swap it in at once. If anything
   fails, yesterday's set stays.

Proposed home: a scheduled GitHub Action, with a Cloudflare token as a repo secret.

## The server

- `GET /api/decklist-practice?deck=<archetype>` returns a batch of 20 practice questions with their answers
  and whys (batches: owner). The page fetches the next batch before the last one runs out, and
  skips questions it has shown recently.
- D1 database of its own, like shares. A batch is stored as one row, so a request reads one or
  two rows. Rate limited per visitor like the other endpoints.
- It takes an archetype and nothing else. No endpoint takes cards (ADR 0016).

## Needed before building

- `tools/deck-reading/fetch.mjs` keeps card names only; pictures need the set and number, matched
  to `cards.json`. Cards that share a name but differ (two Dunsparce) must also be told apart.
- Limitless calls some decks "Other": never asked as an archetype.
- Ask Limitless before launch.

## Later

A daily set of 10 for everyone; a page of deck facts per archetype; showing cards in the order
players really reveal them, learned from replays.
