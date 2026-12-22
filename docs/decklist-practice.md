# Decklist practice

The page where a player practises reading a deck from a few of its cards (M10). Why it is built
this way, and the model behind it: [ADR 0016](adr/0016-decklist-practice-from-real-lists.md). Status:
designed 2026-12-21, not built. **(owner)** marks what the owner decided; the rest is proposed.

## The page

- "Decklist practice" (owner) at `/decklist-practice`, in the site nav. Endless: one practice question at a time, with a streak (owner).
- **Shows** some cards of a real deck as card pictures, with ×N for copies seen: as many as the
  question needs (below).
- **Asks** one of:

| Kind | Asks | Answered by |
|---|---|---|
| Archetype, easy | Which deck is this? | Four choices, the wrong ones similar decks (owner) |
| Archetype, hard | Which deck is this? | Typing, then picking from every archetype (owner) |
| Staple count | How many copies of this card? | 0 to 4 (owner) |
| Energy count | How many basic Metal Energy? or: how many Energy in all? (owner) | A number |
| Count from a fact | The same, where a card shown changes the usual answer | 0 to 4 |

  The page never says that a count question rests on a fact: spotting that is the skill.
- **After an answer:** right or wrong, the right answer, and **why** (owner), then Next. For a
  count from a fact, the why is the deck fact: "Blaziken ex decks rarely play Crushing Hammer:
  6%, against 48% of all Dragapult decks." For a staple: "94% of Dragapult decks play exactly 1."
  For Energy, the usual count and the range: "87% of Mega Excadrill decks play 15 or 16."
- **Streak:** right answers in a row, and the best one, kept in this browser. No accounts.
- **Filter:** all decks, or one archetype (which then asks only count questions); and difficulty.
- Says where the questions come from ("Based on recent online tournament decks from Limitless"),
  and when they were last refreshed.
- States: loading, can't connect (with Try again), no questions for this archetype.

## Which cards are shown (owner: like what is seen first in a game)

The cards look like what an opponent has shown by about their second turn. In 28 real games (the
importer's test logs, 2026-12-21), opponents had shown a median of 6 different cards by the end of
their first turn, 9 by their second and 12 by their third. By their first turn those were Basic
Pokémon 35%, Items 24%, Energy 19%, Supporters 10%, Stage 1 4%, Stadiums 4%, Stage 2 3%, Tools 2%.

- Drawn from the list with roughly that mix of kinds.
- **As many as the question needs** (owner): cards are added one at a time until the model is
  confident of the answer, so every question can be worked out from what it shows. An easy one
  then gets a couple more. At most 10; a list still unclear by then makes no question.
- Always at least one Basic Pokémon: a game can't start without one.
- An evolved Pokémon only with the Pokémon it evolves from (or its Basic and Rare Candy).

Tried on 300 later lists (a Basic first, then different cards in that mix; confident is 95%): half
needed 5 cards or fewer, 80% needed 10 or fewer, and the model was right 99% of the time once
confident. Three were enough for Snover, Kyogre and Water Energy (Mega Abomasnow).

The mix is for all decks together: 28 games are too few to say what each deck shows first, and
most are one player's opponents. Finished replays could sharpen it later.

## Difficulty (owner: rate questions by the kinds of cards shown)

An archetype question is made to a difficulty, by choosing which cards to show:

| | Shows | Answered by |
|---|---|---|
| Easy | Pokémon, one of them in the archetype's name where there is one, and its basic Energy types | Four choices |
| Medium | Pokémon and Trainers, none named in the archetype | Typing |
| Hard | Trainers, and one Basic Pokémon that many archetypes play | Typing |

Hard was first only Trainers (owner); the Basic keeps it like a real game (proposed).

Checked on 250 later lists (2026-12-21), by how often the model named the archetype: 7 Pokémon
92%, any 7 cards 87%, 7 Trainers 76%, 5 Trainers 70%, and 5 Trainers with the basic Energy types
82%. So the Energy types are a real hint. The model must still be confident for a question to be
asked; that happens for 40% of hands of 7 Trainers, enough to write hard ones.

A staple or Energy count is easy, a count from a deck fact is hard. Once the page is in use, how
often players get a question right could rate it better, but that needs answers sent to the
server, so not in the first version.

## Which archetypes come up (owner: weight towards the popular ones)

With no archetype filter, an archetype comes up as often as it is played in recent
tournaments, among archetypes with enough lists to ask about. No damping: the most played,
Dragapult, was 9.5% of entries (2026-12-08 to 22), and the top five 38%. The page doesn't show the
weights or any share of the field. Someone preparing for a rarer deck uses the filter.

## Which counts are right (owner: the more a count varies, the more wiggle room)

The **right counts** are the narrowest run of counts that 80% of the archetype's lists play (for a
count from a deck fact, of its lists with that card). Dragapult's Ultra Ball: 3 only. Mega
Rayquaza's Boss's Orders: 2 or 3, which 98% play. The why shows the run and its share.

- **Not asked when the run is too wide to teach anything:** more than 2 counts for a card, more
  than 3 for basic Energy (first cut). Mega Excadrill's Judge runs from 0 to 3.
- Not asked when the run holds both 0 and more: "none or one" is a card some builds skip.
- The count in the list shown must be among the right counts.

In archetypes with 60 or more entries, for cards at least half the lists play (2026-12-21): of 647
counts, 300 have one right count, 262 two, 85 more. Of 38 basic Energy counts: 15, 15 and 8.
Basic Energy goes well above 4 (Mega Excadrill plays 15 or 16 Metal), so it is answered with a
number, not 0 to 4.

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
   agrees with the list, and its why is clear: a count has right counts narrow enough
   to ask (above), with or without a deck fact behind it.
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

A daily set of 10 for everyone; a page of deck facts per archetype; what each archetype shows
first, learned from replays.
