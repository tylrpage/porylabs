# Decklist drilling

The page where a player practises reading a deck from a few of its cards (M10). Why it is built
this way, and the model behind it: [ADR 0016](adr/0016-decklist-drilling-from-real-lists.md). Status:
designed 2026-12-21; the model, the archetype, mulligan and count questions, the deck facts with their questions, the tech questions, the drill sheet, and the day's set (as a file) are built
(`web/scripts/drill/`), and the page has its daily and endless, served from D1 and linked from nowhere (owner, 2026-12-24). The daily job isn't built. **(owner)** marks what the owner decided; the rest is proposed.

## The page

- "Decklist drilling" (owner) at `/decklist-drilling`, in the site nav once Limitless agrees. Until then it is live for
  anyone with the address, but linked from nowhere, and search engines are asked to leave it out (owner, 2026-12-24). It opens on the daily (below), with endless
  always one click away at `/decklist-drilling/endless`, never locked behind the daily (owner, 2026-12-24). Endless: one drill question at a time, with a streak (owner).
- **Shows** some cards of a real deck as card pictures: as many as the question needs (below), each
  once (owner, 2026-12-24).
- **Asks** one of:

| Kind | Asks | Answered by |
|---|---|---|
| Archetype, easy | Which deck is this? | Four choices, the wrong ones similar decks (owner) |
| Archetype, medium or hard | Which deck is this? | Typing, then picking from every archetype (owner) |
| Mulligan (owner) | Which deck is this?, from an opponent's mulligan | As an archetype question of its difficulty |
| Staple count | How many copies of this card? | 0 to 4 (owner) |
| Energy count | How many basic Metal Energy? or: how many Energy in total? (owner) | A number |
| Tech (owner) | Which of these is this deck likely to play? | Four choices, one right |
| Count from a fact | The same, where a card shown changes the usual answer | 0 to 4 |

  The page never says that a count question rests on a fact: spotting that is the skill.
- **After an answer:** right or wrong, the right answer, and **why** (owner), then Next. How well the cards fit each
  archetype is a percentage on the answers themselves, so the why is only the clue (owner, 2026-12-22): "Mega Lucario is
  nearly the only deck that plays both Dunsparce and Premium Power Pro (62% of its lists)." For a
  count from a fact, the why is the deck fact: "Blaziken ex decks rarely play Crushing Hammer:
  4% do. Without Blaziken ex, 72% play Crushing Hammer." It compares with the lists without the card, not with all of them (owner, 2026-12-22).
  For a staple: "94% of Dragapult decks play exactly 1."
  For Energy, the usual count and the range: "87% of Mega Excadrill decks play 15 or 16."
  After a wrong pick for "Which deck is this?", one more line says which cards shown don't fit that deck (owner; "What the
  first questions settle", below).
- **Score:** right, answered and streak (below).
- **Filter** (endless): all decks, or one archetype, which then asks only the questions that name it: counts and tech.
  With all decks, also a difficulty. It is remembered, and another one leaves the open question unanswered.
- Says where the questions come from, with how many lists and their dates, at the bottom of the page ("Based on 9,429
  decklists from 46 online tournaments on Limitless, November 7 to December 22, 2026. porylabs isn't affiliated with or endorsed by Limitless." Owner, 2026-12-24), Limitless linked.
- States: loading, can't connect (with Try again), no questions for this archetype.

## The daily (owner, 2026-12-24)

The same few questions for everyone on a date, in the same order, so players can compare. The date is the
player's own: the next one starts at their midnight.

**The shape** is fixed and gets harder. Six questions to try first; the length and shape are one list in the code
(`SHAPE` in `web/scripts/drill/daily.ts`), to try others:

| Place | Asks | About |
|---|---|---|
| 1 | "Which of these do some of these decks play?", the easiest (owner) | Any deck |
| 2 | Easy "Which deck is this?" | Any deck |
| 3 and 4 | Two medium or hard "Which deck is this?", mulligans among them | One popular deck, one less popular |
| 5 and 6 | Two counts of different sorts: a card, Energy, or a count from a fact | One popular deck, one less popular |

- **Popular** is the 8 most played decks, and **less popular** the 9th to 20th, all Dragapult builds as one deck. In
  2026-12-24's lists that was 60% and 35% of play, and the last 5 decks 5%.
- **Any deck** is as likely as it is played. Open (owner): whether a niche deck is too hard for the first two
  places, to be judged on the samples (below).
- **Six different decks.** In a pair the popular one can come first or second, or the second would be a hint. Of two
  decks the easier question is first, by its hardness.
- **At most one mulligan**, in about half of the dailies.
- **Counts only of cards that matter to the other player** (owner, 2026-12-24): those that change what an opponent can do
  by surprise. They get to an attack sooner, bring up a Benched Pokémon, get the Active out, recover cards, disrupt the
  hand or Energy, add damage or heal, and any Stadium. The list is `web/scripts/drill/important.ts`; look through it when a
  set comes out. Not plain search and draw, or ACE SPECs. How many of a Pokémon and Energy counts are asked as before (owner).
- **No repeats within two weeks:** no count or tech twice, and no deck by the same clue. A deck isn't in the same place
  again within 3 days, where another can be asked (proposed).

**Playing it:**
- One try each, then right or wrong and the why, as in endless. No "Don't know": forcing a guess is good, since
  the why says what is wrong with the answer given.
- **Enter** picks the first deck found while typing, and once answered goes on to the next question. The keys 0 to 4 pick that count,
  and 1 to 4 one of four choices, which show their number except on a touch screen (owner, 2026-12-24).
- Left midway, it goes on where it was until the player's midnight. One being played as midnight passes can be finished,
  and counts for the day it was started. After that it is gone: past dailies can't be played.
- **The result** is how many were right, with no timer or points. It has the squares, days in a row, Copy result, Keep
  drilling (once there is an endless) and the wait for the next one. A square shows that question again.
- **Days in a row** counts dailies finished, whatever the score. It is apart from endless's streak of right answers.
- **Copy result** gives the date, a green or red square for each question and the score, with no spoilers.
- **In endless**, a daily's misses come back like any other, and its answers don't count in the totals or the streak.
- Kept in this browser only: today's answers, and each finished day's score.

**Written** by `npm run drill-upload` ("The server"). To try others out, `npm run drill-dailies` (from `web/`) writes 14
days from today to `data/.cache/dailies.json` (not committed), for the dev server only. `/dev/decklist-drilling`,
on the dev server only (owner, 2026-12-24), plays any day, starts it over, lists the deck behind every question, and has
**samples**: for each place, one question about every deck, the most played first. It keeps no answers, and can reset what
the real page has saved.

## The score

Three numbers on the page while drilling (owner), and no other view of them: **right answers**,
**questions answered**, and the **current streak**. The first two are all-time. An answer counts
once, when it is given; a question skipped or left open doesn't count.

Kept in this browser only: no accounts, and none of it is stored on the server, which is only told what to ask next. The two totals are also saved
by day, unseen, since that can't be worked out later.

## Missed answers come back (owner: drill what was wrong until it is consistently right)

This is spaced repetition: what was missed is asked again after growing gaps, until it sticks.

- **What comes back is the knowledge, not the question.** Every drill question names the one thing it
  teaches: recognising an archetype, a card's count in an archetype, or a deck fact. A miss brings
  back that thing with other cards shown, so the player learns the deck and not the picture.
- **The gaps** (first cut): again about 5 questions later, then after 1, 3, 7 and 21 days. Right
  moves it to the next gap; wrong starts it over. Right after the last gap, it is learned and
  leaves the list.
- Only missed things are tracked. Something right the first time isn't.
- Things due are mixed in with new questions, at most about one in three, so drilling stays varied. With
  a filter on, only those that match it.
- **Players aren't told** a question is a repeat, or how many are due (owner): it looks like any
  other, before and after the answer. The developer view shows it (below).
- **Still relevant** (owner): old questions are never kept or asked. A miss saves only what
  the question was about (type, archetype, card), and today's set supplies a new question about it, so the answer follows the latest lists.
  - If none of the answers right at the miss still are, its gaps start over. They differ a little with the cards shown.
  - If today's set has nothing on it (the deck left the field, or its count now varies too much),
    it waits. After 30 days of that it is dropped.
- Right before it is due changes nothing; wrong starts it over.
- Kept in this browser with the score: the thing's fields, its gap, when it is due, and the right
  answers when last asked.

Why fixed gaps (the Leitner system) and not a fitted scheduler such as FSRS, which Anki offers:
FSRS predicts each player's memory from their many past reviews, and here a right answer can be a
lucky pick from four. The gaps are one short list, easy to change. Studies of relearning over
spaced sessions found that repeats spread over days matter, with less and less gained from more
right answers in one sitting.

## Developer view (owner: see which questions appear, and why)

Not built for endless; `/dev/decklist-drilling` has the dailies so far ("The daily", above).

`/dev/decklist-drilling`: the same page with a panel beside each question. It is on the
dev server only (owner, 2026-12-24). It is to show:

- **Why this question now:** new (and the archetype's weight), or a repeat: when it was missed, which
  gap it is at, when it was due, and its right answers at the time if they have changed.
- **How it was made:** its type, difficulty and the thing it is about; every archetype's odds from the cards shown,
  or the spread of counts; the deck fact behind it, with how many lists it rests on and how it
  held in newer lists; the day of the set.
- **The repeat list:** everything tracked, with its gap and next date, and a way to make one due now
  or move the clock on, so 21 days can be tested in a minute.

It has no whole lists, and no box to type cards into (that would be the lookup ADR 0016 rules out). How a question
was made is only in the file on this computer, never sent to the site.

## Which cards are shown (owner: like what is seen first in a game)

The cards look like what an opponent has shown by about their second turn. In 28 real games (the
importer's test logs, 2026-12-21), opponents had shown a median of 6 different cards by the end of
their first turn, 9 by their second and 12 by their third. By their first turn those were Basic
Pokémon 35%, Items 24%, Energy 19%, Supporters 10%, Stage 1 4%, Stadiums 4%, Stage 2 3%, Tools 2%.

- Drawn from the list with roughly that mix of kinds.
- **As many as the question needs** (owner): from 3 cards, one is added at a time until the
  question has the right answers it may have (below), so it can be worked out from what it
  shows. An easy one then gets a couple more. At most 10.
- Always at least one Basic Pokémon: a game can't start without one. Only mulligan questions (below) have none.
- An evolved Pokémon only with the Pokémon it evolves from (or its Basic and Rare Candy).

Tried on 300 later lists (a Basic first, then different cards in that mix), counting a list as
askable by the rule for archetypes below:

| Cards shown | Askable | With one, two, three right answers | The real deck is among them |
|---|---|---|---|
| 3 | 78% | 133, 67, 35 | 95% |
| 5 | 94% | 198, 58, 26 | 95% |
| 7 | 98% | 223, 55, 16 | 96% |

The mix is for all decks together: 28 games are too few to say what each deck shows first, and
most are one player's opponents. Finished replays could sharpen it later.

## Difficulty (owner)

An archetype question is made to a difficulty:

| | Shows | Answered by |
|---|---|---|
| Easy | Pokémon and Trainers, none that give the archetype away, and its basic Energy types | Four choices |
| Medium | Pokémon and Trainers, none that give the archetype away | Typing |
| Hard | The same, but fewer cards beyond the ones that settle it | Typing |

**What makes a typed question hard** (owner, 2026-12-22; it was the kinds of cards shown, which made hard no harder than
medium). Each is 0 to 1, and their average is the question's hardness:
- **How few cards are shown beyond the clue**, counted twice, since it matters most: Kyurem says Slowking, which is easy
  beside nine more of Slowking's cards and not so easy alone.
- **How many cards the clue takes together**, one to three.
- **How little one card swings it**: what the card that says the most leaves unsettled by itself.
- **How niche the archetype is**: the share of the other archetypes that come up more.

Medium is 50% or less and hard 60% or more (proposed). Those between are neither, so the two feel different. The drill
sheet shows each one's hardness.

A Basic is always shown, as in a real game (owner), except in a mulligan question (below).

**A Pokémon shown never gives the answer away** (owner, 2026-12-22): a question shows no Pokémon that
is in the archetype's name or its icons, nor anything it evolves from. So no Dreepy for a Dragapult deck, no Riolu for
Mega Lucario, and no Shuppet for Dhelmise, whose icons have Banette. Victini for Ethan's Typhlosion is what a
question should be like.

**An owner's name is an easy hint** (owner, 2026-12-22): N's PP Up for N's Zoroark, or a Team Rocket's card for Rocket's
Honchkrow, is fine in an easy question. Medium and hard ones don't show a card with the archetype's owner in its name.

**Mulligan questions** (owner, 2026-12-23): "Which deck is this?" from an opponent's mulligan, so no Basic
is shown. They are their own section, and each is easy, medium or hard by the same rules and the same
hardness as above. Count questions always show a Basic: they are what a player asks during the game,
with the opponent's Pokémon in play.

They show as many cards as the question needs, then extra ones that make it easier, like the other archetype
questions (owner, 2026-12-23), not the 7 or 14 of a real mulligan.

Energy can be shown at every difficulty, but it tends to give the deck away sooner, so it must make a question easier
(owner, 2026-12-23). The hardness already counts Energy like any card shown: one that says a lot alone lowers it. Whether that is
enough is judged on the drill sheet.

What the first mulligan questions settle (proposed):
- **All the Energy of a clue counts as one card** in the hardness, and what it says alone is what it says together. Of the
  clues that settle a question, the one that counts as the fewest cards is used. So two Energy types that settle it
  are no harder than one, and no Energy shown makes a question harder.
- **An easy one shows its Energy like any easy question:** every basic type, once each. A medium or hard one draws basic and
  special Energy with the other cards, in the mix of a real game without its Basics.
- **An owner's name** on an Energy is a hint too: no Team Rocket's Energy in a medium or hard one for Rocket's Honchkrow.
- **Only Basic Pokémon are left out.** A Fossil can be shown: in the hand it is an Item, so it can't start the game
  ([TPCi Rules Team, 2026-04-02](https://compendium.pokegym.net/?s=fossil+setup)). So can Cinderace, whose player may mulligan all the same
  ([Mega Evolution FAQ, 2025-09-25](https://compendium.pokegym.net/?s=Explosiveness)).
- **It is a type of its own** in the day's set, so a missed one comes back as another mulligan.

On the lists up to 2026-12-22, 25 archetypes could be asked about at easy, 26 at medium and 27 at hard.

An evolved Pokémon can be shown without what it evolves from, since nothing is in play. The rules on giving the
archetype away are those of the other archetype questions (owner, 2026-12-23).

A mixed batch of 20 has 2 for now, in place of 2 of its 8 other archetype questions (owner, 2026-12-23). The mix of
all the sorts gets a tuning pass later.

What the first questions of each difficulty settle (proposed):
- **In the archetype's name:** the name has the Pokémon's own name in it, whatever form or owner either gives: Greninja
  ex in "Mega Greninja", Teal Mask Ogerpon ex in "Ogerpon Meganium Hydrapple", but not N's Zekrom in "N's Zoroark".
- **An easy question** shows Pokémon and Trainers, then every basic Energy type the list plays, once each. The Energy
  counts towards the 10 cards. It is asked once the cards leave one right answer, so something shown tells it from
  the decks most like it, such as Crushing Hammer for Dragapult. Two more cards than it needs are added, or as many as
  the list has.
- **Energy** is in easy questions only, except in mulligan questions (above).
- **Similar decks:** the wrong choices are the archetypes, of those with 60 or more entries, whose average
  list shares the most cards with the right one's, copy for copy, leaving out every right answer.
  Dragapult's nearest are the other Dragapult decks. The four are listed by name.

Checked on 250 later lists (2026-12-21), by how often the model named the archetype: 7 Pokémon
92%, any 7 cards 87%, 7 Trainers 76%, 5 Trainers 70%, and 5 Trainers with the basic Energy types
82%. So the Energy types are a real hint.

**Every count question is very hard** (owner, 2026-12-22): a card count, an Energy count or a count from a deck fact is a cut
above a hard "Which deck is this?". Once the page is in use, how
often players get a question right could rate it better, but that needs answers sent to the
server, so not in the first version.

## Which archetypes come up (owner: weight towards the popular ones)

With no archetype filter, an archetype comes up as often as it is played in recent
tournaments, among archetypes with enough lists to ask about. No damping: the most played,
Dragapult, was 9.5% of entries (2026-12-08 to 22), and the top five 38%. The page doesn't show the
weights or any share of the field. Someone preparing for a rarer deck uses the filter.

## Prints and kinds (owner: count kinds together)

Prints with the same text (Boss's Orders, basic Energy) are one card, as in the rest of the site.
Pokémon that share a name but differ, such as the two Dunsparce, are **kinds** of that name.

- **Counts are of the name, all kinds together.** The question shows every kind the archetype plays
  (in 10% or more of its lists with that name) and asks how many "of either kind", so no answer
  is wrong over which one. The model's odds use names too.
- **No question asks which kind** (owner): knowing the deck plays Shaymin is knowing which Shaymin.
- **Tech kinds go in the why:** a kind that 3% or more of the archetype's lists add is named
  with its share: "100% of Alakazam decks play exactly 4. 30% of lists play 1 of them as the
  Teleporter Abra." To add it is to play it beside the usual kind, the one most lists play.
- **Deck facts may be about a kind**, on either side: "with this card, the deck plays the other
  Annihilape".

Seen in 8,271 lists (2026-11-10 to 12-22), over archetypes with 60 or more entries. 80 Pokémon names
were played in more than one kind. For the 76 pairs of archetype and name played enough to judge:

| Pattern | Pairs | Example |
|---|---|---|
| Nearly always one kind | 56 | Alakazam Dudunsparce: the Powerful Hand Alakazam in all; 4% add one Strange Hacking |
| One or the other | 9 | Mega Excadrill's Beldum: 81% all of one kind, 17% all of the other |
| Some lists mix in the other | 8 | Greninja ex in Greninja: 35% add one Stealthy Slash to two Shinobi Blade |
| Most lists play both | 3 | Alakazam Dusknoir's Abra: 78% both, 4 in all |

Totals stay steady while the kinds vary (Mega Lucario's Dunsparce: 2 or 3 in all, split many ways),
which is why the count is of the name.

**Saved lists** keep the print each card was played as, with its name and count
(`web/scripts/decklists/standings.ts`, used by `tools/deck-reading/`). A print finds its card in
`cards.json` only when the names agree too, since two sets can share a code. One that finds none
is listed by the fetch, and its list is kept.

## Tech questions (owner: both)

A **tech** is a card that 5 to 40% of an archetype's distinct lists play. Two questions, both with four
choices:

- **What goes with it?** The cards shown include a tech, and the player picks the card that usually
  comes with it: "Which of these is this Mega Rayquaza deck likely to play?" beside Glass Trumpet and others.
  Which card shown points to it is never said, and it can be anywhere among them (owner, 2026-12-22). Terapagos ex; the other choices are techs of the same archetype that rarely come with it. The
  link is a deck fact, checked in newer lists like the rest.
- **What might it play?** "Which of these do some Dragapult decks play?" Dudunsparce ex (37%); the
  other choices are cards popular in other decks that this one almost never plays. It teaches
  what to watch for when nothing has given it away.

Tried on the 22 archetypes with 60 or more distinct lists before 2026-12-10: 312 techs, 217 of them
nearly always one copy. 63 links between a tech and another card at least doubled its odds, to half
or more; 40 held in later lists.
Many are groups that come together: Terapagos ex, Glass Trumpet and Area Zero Underdepths in Mega
Rayquaza; Piplup, Empoleon ex and Rare Candy in Mega Excadrill. A group is one deck fact, and the
why names all of it.

What the first tech questions settle (proposed; `web/scripts/drill/techs.ts`):
- **The right choice goes with the tech** when a deck fact says they come together, and 80% or more of every
  list played with the tech has it. It needn't be a tech itself.
- **Rarely** is in 12% or less of the lists with the tech shown, as in deck facts. A tech between
  that and the right one is never a choice.
- **The archetype's own Pokémon is never a wrong choice** (owner, 2026-12-22): one in its name or icons, or that
  evolves into one. Mega Greninja ex for Greninja looks like a trick.
- **Almost never** is in 1% or less of the archetype's lists.
- Both cuts must hold among distinct lists and among every list played, so a much-copied list can't
  make a wrong choice right.
- **Popular in other decks** is in half or more of the distinct lists of at least two archetypes with 60 or more
  entries, so no choice is a card one deck is known by.
- **The list shown** plays the right choice and none of the wrong ones.
- **Wrong choices** are Pokémon beside a Pokémon, Trainers beside a Trainer and Energy beside Energy, while there are
  enough. A question with fewer than three to offer isn't asked. The four are listed by name.
- **Cards shown** are 5 usual ones, in more than 40% of the distinct lists, so no other tech hints at a
  choice. "What goes with it?" always has the tech, and what it evolves from, in any place. The right choice's evolution line and
  the rest of its group are never shown.
- **An evolution line** is told by its last Pokémon, and Dragapult builds count together, as in deck facts.
- **The why's share** is of every list played, as in the other whys, so it can fall a little outside 5 to 40%.
- **Difficulty:** "What goes with it?" is hard, and "What might it play?"
  easy (owner, 2026-12-22): its wrong choices stand out.
- **Nothing said twice** (owner, 2026-12-22): the choices show how many lists play each, so the why doesn't. "What might it
  play?" has a why only where a deck fact says what the card comes with, both ways: how many lists with Dudunsparce ex
  play Dudunsparce, and how many with Dudunsparce play Dudunsparce ex.

On 2026-12-21's lists, 9 archetypes could ask "What goes with it?" and nearly all "What might it play?".

## Which answers are right (owner: an answer is right when it isn't wrong)

A question can have several **right answers**: every one that is reasonable from the cards shown.
Any of them scores, and the why names them all with their odds.

**Only the cards count, not how popular a deck is** (owner, 2026-12-22): drilling teaches the cards that tell
decks apart, and a tier list already says what is popular. So before a card is shown every archetype with 60 or more
entries is as likely as any other, and a rarer one less, by its entries out of 60. The odds on the page are how well
the cards fit each deck, not the chance of facing it. How often an archetype is asked about still follows its play.

**Archetypes:** the fewest archetypes that together hold 80% of the model's odds, plus any other
at 10% or more. **An easy question has one right answer** (owner, 2026-12-22), so there is one deck to learn: while
there are more, another card is shown. **A typed one can have up to three, when they are variants of one deck**
(owner, 2026-12-22): Dragapult and Dragapult Dudunsparce, but not N's Zoroark and Mega Malamar. Variants are told by name:
the names start with the same Pokémon, whatever form or owner they give it, or one has the other's whole name in it.

**A deck with fewer than 20 entries is not an option** (owner): it can't be picked, offered as a choice, or be a right
answer. Its lists still count in the odds. Where the cards shown would make one a right answer, the question isn't
asked with those cards: another is drawn (proposed). On the lists up to 2026-12-22, 56 of the 129 named archetypes can be picked.

**Counts** (owner: the more a count varies, the more wiggle room): the right
counts are the narrowest run of counts that 80% of the archetype's lists play (for a count from a
deck fact, of its lists with that card). Dragapult's Ultra Ball: 3 only. Mega
Rayquaza's Boss's Orders: 2 or 3, which 98% play. The why shows the run and its share.

- **Not asked when the run is too wide to teach anything:** more than 2 counts for a card, more
  than 3 for basic Energy (first cut). Mega Excadrill's Judge runs from 0 to 3.
- **The count next to the run is right too** when enough lists play it (owner, 2026-12-24): 15% of them, or 5% where the
  usual count is 6 or more, since one off matters less there. Mega Excadrill's Metal: 15 to 17, though 80% play 15 or 16.
  Never past the widths above, and never 0 beside more.
- **Nor is a count right that fewer play than that**, even to make up the 80% (owner, 2026-12-24). 78% of Mega Venusaur lists
  play 2 Night Stretcher and 12% play 1: only 2 is right.
- Not asked when the run holds both 0 and more: "none or one" is a card some builds skip.
- The count in the list shown must be among the right counts.

In archetypes with 60 or more entries, for cards at least half the lists play (2026-12-21): of 647
counts, 300 have one right count, 262 two, 85 more. Of 38 basic Energy counts: 15, 15 and 8.
Basic Energy goes well above 4 (Mega Excadrill plays 15 or 16 Metal), so it is answered with a
number, not 0 to 4.

What the first count questions settle (proposed):
- **The question names the deck:** "How many Ultra Ball does this Dragapult deck play?" The right
  counts are of that archetype's lists, and its close relatives often play other counts.
- **Cards shown** are drawn in the mix of a real game, 5 different ones: the 3 it needs, and the couple more of an
  easy question. What is counted is never among them, since copies seen would give the count away.
- **Every list played counts**, so a list many players copied counts each time. The two-week window
  is only for how often an archetype comes up.
- **Only cards the list shown plays** are asked about, so 0 is never right until deck facts are.
- **Stadiums** (owner, 2026-12-24) are asked about by name where a deck keeps to one: 80% or more of its lists with any play
  that one only. Else it is "How many Stadiums does this deck play?", all kinds together, with none shown and the
  usual ones in the why.
- **"Energy in total"** is basic and special Energy together, with the wiggle room of basic Energy.
  It isn't asked of a list with a single Energy card. One special Energy is a card, 0 to 4.

## The drill sheet

`npm run drill-sheet` (from `web/`) writes questions from the downloaded lists and serves them on
a page on this computer only, for the owner to judge: the cards, the right answers with their
odds, the why, and the other archetypes' odds, the spread of counts or how many lists play each choice. It isn't part of the site. `-- --seed 2` gives
other questions, `-- --count 40` more (of each sort; 20 if not given). Links at the top
show one sort at a time: easy, medium and hard archetype questions, mulligan questions (each with its difficulty, in turn), card counts, Energy counts, counts from a fact, and
the two tech questions. Another link (`/facts`) lists every deck fact, with the lists it
rests on and how it did in the newer ones. The build prints how many questions each archetype gave, of the times it was
picked. The lists come from `node tools/deck-reading/fetch.mjs`.

On the sheet, archetypes among the choices and right answers show Limitless's icons beside the name (owner, 2026-12-22:
names alone confuse, such as Lucario Hariyama beside Mega Lucario), loaded from Limitless. Only the owner opens it. The
site's page has its own ("Deck icons").

Each question is answered first, as on the site: click a choice, type a deck or a number. The answer turns green or
red, and then the right answers, the why and how the question was made show (owner, 2026-12-22).

**A count's answer shows the spread of counts as a distribution chart** (owner, 2026-12-22): a smooth curve through the share of
lists that play each count, the right counts in green: shaded from the first right count to the last and only a
little past them, so the green clearly belongs to those counts. A dashed line marks the player's own answer (owner, 2026-12-23), at the edge with an arrow when it is off the chart. A dot marks each count, since only those are real; the curve
between them never passes the dots beside it. A share under 5% shows its number while its count is hovered. An Energy chart leaves out counts under 1% play, far from the rest;
the line below it still lists them.

A bad question is marked with a note. Marks are saved at once in `drill-marks.json` at the repo's
root (not committed), each with its whole question, so they stay when the questions are rebuilt; one the
new build doesn't have is shown at the end.

What the first questions settle, where the rules above leave it open (proposed):
- **3 to 10 different cards, each shown once** (owner, 2026-12-24: no second copy unless it decides something). None does:
  what a question turns on, and its why, are which cards are shown, not how many. A card with more copies comes up sooner.
- **"Other" and unnamed lists are left out of the model**, so the odds are among named archetypes.
- **Recent** is the 14 days before the newest tournament, for how often an archetype comes up.
- **An archetype question's why** (owner, 2026-12-22) is the fewest cards shown, up to three, that rule out the other decks:
  the right archetypes hold 90% or more of the lists that play them all, each archetype counting the same, and each
  right one plays them in 5% or more of its lists. An easy question rules out only its other choices. Of two or three
  cards it also says which other decks they could be, for those that play a card of the clue that one to three decks play. Each
  is named by the cards shown that point to it most, in the clue or not (owner, 2026-12-24): "Genesect alone could be
  Toucannon. Pecharunt ex and Gravity Mountain together could be Sharpedo Toxtricity." Fewer cards will do when they point to it
  at least 70% as much, so a card every deck plays doesn't pad them.
- **A mulligan question doesn't say it is one** (owner, 2026-12-24): with fewer than 7 cards shown, that only confuses.
- **Why the deck picked is wrong** (owner; `web/scripts/drill/misfits.ts`): after a wrong answer to any archetype or mulligan
  question, a line under the why names the cards shown that don't fit the deck picked, against the right one, or the
  likeliest of several: "Not Dragapult Dudunsparce: 18% of its lists play Crushing Hammer (92% of Dragapult lists do)." It
  is the same whatever deck was picked, a variant too. A right answer, or showing the answer without one, has no line.
  The shares are of every list of each deck.
  - **The fewest cards that say it**, up to three. The first of these that some cards meet, by the fewest cards and then the
    biggest gap between the two decks (proposed): one to three cards that the picked deck plays, each alone, at most a quarter
    as often as the right one, and all together at most a ninth as often; one card at a quarter; then two or three together
    at a ninth, or at a quarter ("4% of its lists play both"). Each is in 25% or more of the right deck's lists.
  - **Where nothing meets that**, a card fewer of the right deck's lists play will do, then whatever the two differ
    most in. A question that would leave a wrong pick with nothing to say isn't asked.
  - On the lists up to 2026-12-22 all 29,527 wrong picks of a day's set had a line, all but 111 of them of one card.
- **A count question shows no unusual card** (owner, 2026-12-22): none that under 10% of the archetype's lists play. Such a
  card looks like a hint and is only that list's own choice: Chien-Pao in Dhelmise.
- **What shifts the count is a fun fact** (owner, 2026-12-24), under the answer and apart from the why, since the answer
  doesn't rest on it: "Fun fact: Decks with Terapagos ex play more: 86% play 2 or more. Without Terapagos ex, 55% play 2 or
  more." It names the card that shifts it most, which is never shown. A card shifts a count
  (proposed) when it moves the share of lists that play some number or more by 25 points, with 15 different older lists
  with it and 15 without, and by 15 points the same way in newer lists, with 5 of each. A card
  in over 80% of the lists is what the deck usually plays, so it isn't named. Not said for all Energy together.
- **No card shown makes the right count wrong** (owner, 2026-12-24). A plain count question shows no card that shifts its count.
  And in the lists with each card shown, and with all of them, the right counts must hold for two thirds or more, where 15 or
  more lists play them (proposed). A card that does change the count is for a deck fact's question, which shows it.
- **Each lesson is asked once** in a sort on the drill sheet (owner, 2026-12-22): a clue, a deck fact, or a card's count in
  a deck. A thing's 5 questions in the day's set have
  different clues while there are enough. No card shown gives away any right answer, not only the deck it is from.
- **A question no three cards settle isn't asked** (proposed), at any difficulty: another card is drawn, up to 10.

## The day's set, as a file

`npm run drill-set` (from `web/`) writes a day's set to `data/.cache/drill-set.json` (not committed), for the dev
server; `npm run drill-upload` ("The server") writes it there and to the site. It says
how many questions of each type and archetype it wrote, which things have fewer than 5, and how big the
set is. If the set is refused it says why, and the last file stays. The same day gives the same set;
`-- --seed 2` gives another.

What it settles (proposed; `web/scripts/drill/set.ts`):
- **5 questions for each thing**, no two showing the same cards. An archetype has 5 of each
  difficulty, and 5 more of each from a mulligan, so the difficulty filter has enough to ask.
- **Not asked:** a thing no well-known list can show.
- **How a question was made** (every archetype's odds, what the fact rests on) is kept apart from what the
  page needs, for the developer view. The spread of counts and the choices' shares are in the question, since they show once it is answered. It leaves out how many lists an archetype has in all, which would hint
  at its share of the field.
- **Why each wrong pick is wrong** is in the question, so the page needs no request for it: for each of its choices, or
  each of the set's `decks` (every name that can be picked) where it has none, the places of the cards that don't fit
  among those shown, and the shares in percent. Not the sentence: `misfitLine` writes it. Only cards shown are in it.
- **100 mixed batches of 20**, each with 6 archetype questions (2 of each difficulty), 2 mulligan questions, 4 card
  counts, 2 Energy counts, 3 counts from a fact and 3 tech questions, in a mixed order. A batch asks about a thing
  once where it can.
- **Archetypes in the batches:** over all of them, each has its share of recent entries. Few archetypes
  have deck facts, so those get fewer of the other questions. The Dragapult builds share one part, since
  some questions are about them all.
- **Refused** with fewer than 2,000 questions or 15 archetypes, or without a type of question.

On 2026-12-21's lists: 4,267 questions about 801 things over 27 archetypes, 2.5 MB. On those up to 2026-12-22: 4,727
about 843 things, 3.3 MB, of which 0.4 MB is why each wrong pick is wrong.

## Deck facts

A deck fact says how one card in a deck changes the odds of another, within one archetype
(Dragapult builds count together). The job finds them by counting distinct lists, so a much-copied
list counts once, and keeps one only if:
- it changes the odds a lot (first cut: by 35 points or more, to 12% or less or 92% or more);
- it rests on enough lists (first cut: 15);
- **it also holds in newer lists** it wasn't found in. 83 of 102 did in the first try;
- it isn't an evolution line, or two ACE SPECs. That a deck plays only one is too obvious to ask about
  (owner, 2026-12-22), so no question does and no why says it.

On 2026-12-21, 46 tournaments gave 79 facts over 11 archetypes, 76 of which a count question can ask about;
75 more links didn't hold in the newer lists.

What the first facts settle (proposed; `web/scripts/drill/facts.ts`):
- **Newer lists** are those of the last 14 days that no older list is a copy of. A link holds in them
  when at least 5 have the card, the odds still move 20 points the same way, and they end at 20% or
  less, or 80% or more.
- **Which archetypes:** those with 60 or more entries. "Dragapult" and every "Dragapult ..." count as one, and
  the question says "this Dragapult deck".
- **An evolution line** is two Pokémon where one evolves into the other, at any distance. Two that evolve from the
  same one (Dudunsparce and Dudunsparce ex) can make a fact.
- **One fact from many links:** cards that nearly always come with each other are a group, evolution lines
  too. All that a group brings is one fact, and so is a group and another it is rarely with. An evolution
  line is told by its last Pokémon: "with Blaziken ex", not "with Torchic". A fact about a kind is
  left out where its name says the same.
- **The why's shares** are of every list played, like the right counts, so they differ a little from
  the sheet's list of facts, which counts a copied list once.
- **Asked only when the card changes the right counts**, and when they are few enough. 0 can be right.
  Basic Energy keeps its wider run.
- **Cards shown:** the fact's card with all it evolves from (or its Basic and Rare Candy), then others up to 5. The
  fact's other cards, and the evolution line of what is counted, aren't shown unless the card needs them.
- **A fact about a kind** asks how many "of this kind", with its picture.
- **Which variation** (owner, 2026-12-24; `web/scripts/drill/variations.ts`): how many of a card that one variation of the deck
  plays, where a card shown says it is another, so the answer is 0. It compares the lists with the card shown to those
  without it: at most 12% of the first play the other card, at least half of the second, and 10% of them all. 5% of Mega
  Rayquaza lists with Ethan's Ho-Oh ex play Area Zero Underdepths, and 62% of those without. 15 different older lists on each
  side, and newer ones must bear it out.
  - **Named variants are variations too:** each is compared with the other one's lists, and the question names only what both
    are, so the cards say which it is. "How many Buddy-Buddy Poffin does this Lucario deck play?" with Hariyama shown.
  - In a daily any card can be asked about so, and a deck gives an answer of 0 as often as another (proposed).
- **Never one ACE SPEC beside another** (owner, 2026-12-24), in any question: with one shown, no other is asked about or
  offered, and at most one is among a tech question's choices.
- **A card that only shifts a count is asked about too** (owner, 2026-12-22; `web/scripts/drill/shifts.ts`), as the same sort
  of question: most Dragapult decks play 3 Dragapult ex, but 97% of those with Blaziken ex play 2. It must shift the count
  as a count question's why requires (above), decks must play the counted card with it and without it, and the count most lists
  play must be wrong beside it, so there is something to spot (proposed). Of cards in nearly the same lists (80% of
  those with either have both), only the one that shifts it most is asked about. On 2026-12-22: 35 pairs, about 20
  counts, in 9 archetypes.

## The daily job

1. Fetch new tournaments from Limitless's API (at most 50 requests per 5 minutes). Names of
   players are dropped before anything is saved.
2. Find the deck facts.
3. Write drill questions from well-known lists (first cut: played 5 times or more, in an
   archetype with 60 or more entries). A question is kept only when it has few enough right
   answers and the list's own answer is one of them (above).
4. Check the new set (enough questions, enough archetypes), then swap it in at once. If anything
   fails, yesterday's set stays.

Proposed home: a scheduled GitHub Action, with a Cloudflare token as a repo secret.

## The server

A D1 database of its own, `porylabs-drills`, bound as `DRILLS` in `web/wrangler.toml` for production and preview
alike, with its migrations in `web/migrations-drills/`. Two Pages Functions (`web/functions/api/drill/`) read it, rate
limited per visitor like the other endpoints: 40 requests a minute, both together.

- **`GET /api/drill/daily?day=YYYY-MM-DD`**: one daily, with the names that can be picked and where its questions
  come from as they were when it was written. Only a date that it is somewhere in the world at that moment, from UTC-12
  to UTC+14. Any other gets the same 404 as a date without a daily, so nothing says what is coming.
- **`POST /api/drill/endless`**: up to 20 new questions for the filter, and every question about each of up to 10
  things missed. The body says which questions were asked lately, so they are left out. Nothing of it is kept.
- **Never sent:** later dailies, the samples, and how a question was made. The last two aren't in the database at
  all. A daily's row does say what the next ones must not repeat (`lessons`), which no function reads.

**`npm run drill-upload`** (from `web/`, signed in to wrangler) writes a new set and the dailies from the lists on this
computer, and uploads both. Until the daily job is built it is run by hand; fetch the lists first
(`node tools/deck-reading/fetch.mjs`).
- **A refused set uploads nothing**, the dailies neither, and the site keeps what it has. The new set is served only once
  all of it is there. The one before it stays until the next upload, for requests that had begun.
- **A daily already handed out never changes**, nor one it could be anywhere by the database's own clock. Later ones are
  written anew from the newer lists, repeating nothing of the two weeks before them.
- **It writes 14 days ahead** (`-- --days 21` for more) and says until when. After that the page has no daily.
- It writes the dev server's files too, with the same questions, so `/dev/decklist-drilling` shows what is coming.
- `-- --local` fills wrangler's local copy instead.
- It took 10 to 13 minutes on a busy computer (2026-12-24), nearly all of it writing the questions. One upload is about
  5 MB and an estimated 25,000 of the 100,000 rows a day D1 lets one write for free.

**On the dev server** the page runs the same two functions, over the files last written on this computer
(`web/scripts/drill/devServer.ts`).

**Drill questions are found by what they are about** (owner: fields, not ids). One row each:

| Field | Holds |
|---|---|
| type | archetype, mulligan, count, Energy count, tech, or count from a deck fact |
| archetype | the deck it is about |
| card | the card counted, or a tech question's right choice; empty for an archetype or mulligan question |
| other card | the deck fact's other card, else empty: it tells the two tech questions apart |
| difficulty | easy, medium, hard, very hard |
| question | the cards shown, the choices, the right answers, the why, and why each wrong pick is wrong |

- **A thing** is type + archetype + card + other card. New questions, cards or archetypes are more
  rows; nothing is numbered, so nothing has to be fitted in between or renumbered. A new sort of
  question is a new type.
- **One set at a time:** each day's set holds about 5 questions for every thing it can ask, so any
  miss still relevant can come back with other cards. On 2026-12-21 that was about 800 things and
  4,300 questions. The set replaces the last; nothing older stays.
- **The card fields hold names**, or a kind's print where a deck fact is about one. The cards shown are saved by print, for their pictures, and looked
  up by any print, since a card's id in `cards.json` moves to its newest reprint
  (`data/README.md`). An archetype is Limitless's name for
  it: if they rename one, misses about it wait and are dropped like any other (above).
- **Mixed drilling** (no filter) reads a ready-made batch of 20, the places of its questions in one row, written with
  the popular archetypes weighted. With only a difficulty, those of the batches at that difficulty. Picking at random from all 4,300 on each request would read them
  all, and spend D1's free 5 million daily reads in about 1,200 requests.

The page asks for one of (batches: owner):
- the next mixed batch;
- a batch by field: an archetype, a difficulty, a type, a card, or any of them together;
- the questions about each of a list of things: those missed that are due, and one just missed, since it is back
  about 5 questions later. The page picks the one with other cards than lately.

It fetches the next batch when 5 questions are left, and skips questions it has shown recently. No
request takes the cards seen in a game (ADR 0016).

## Deck icons

A deck's name has its Pokémon's sprites before it wherever a deck is picked (owner, 2026-12-24). porylabs hosts
them: PokéAPI's 96 px sprites, about 1.5 KB each.

- `web/src/drill/deckIcons.json` lists each deck's sprites by PokéAPI's numbers. `npm run deck-icons` writes it, from
  Limitless's icon names in the lists last fetched, and says which it has no sprite for.
- The sprites aren't ours to license, so they are never committed: `npm run build` downloads those listed from one
  commit of PokeAPI/sprites, and fails without them. `npm run dev` does too, but goes on without them.
- A new deck shows its name alone until the list is written again, committed and deployed. `npm run drill-upload` names
  such decks.

## Needed before building

- Limitless calls some decks "Other": never asked as an archetype.
- Ask Limitless before the page is linked anywhere (it is live unlinked meanwhile, owner, 2026-12-24).
  The page has a linked credit and loads nothing from their servers (owner, 2026-12-24).

## Later

A page of deck facts per archetype; what each archetype shows
first, learned from replays.
