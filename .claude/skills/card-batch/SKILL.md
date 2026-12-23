---
name: card-batch
description: Support the next batch of Standard cards - rank the most played unsupported cards, have the ones existing words can say written, and draft tickets for the words the rest need. Use when the owner says "card batch", "next batch of cards" or asks to support many cards at once. For one card, use card-file.
---

# A card batch

Each batch takes the most played unsupported cards, writes those that existing DSL words can say, and
drafts tickets for the words the others need, each naming the cards it completes (owner,
2026-12-23). A new word costs the solver a lot, so the aim is as few as possible. How to write a
card or a word is in the `card-file` skill; how to write tickets is in
`.claude/skills/to-tickets/SKILL.md` and `tools/queue/ticket-rules.md`. Read those; this is only the order of work.

## 1. Rank and sort

- `python .claude/skills/card-batch/rank.py [first] [last]` prints the unsupported cards of the test
  decklists with their text, most played first. When none are left there, ask the owner what "most played in the meta"
  should be read from. Never commit the output.
- Read `docs/card-gaps.md` (what is already known to be missing, and what the owner postponed), the
  open M8 tickets, and what the queue is doing (`queue.mjs status`).
- Sort each card into one of: **ready** (every part has a word), **ticketed** (an open ticket names it or builds
  its word), **postponed**, or **needs a word**. A batch is about 40 cards
  that are ready or need a word: skip past the ticketed and postponed ones.

## 2. Write the ready cards

- Make a git worktree on its own branch, whatever else is running (`docs/parallel-sessions.md`).
- Give the ready cards to the `card-writer` agent, about 10 at a time, naming the worktree, the word you
  expect for each card, and the cards other tickets are writing. While the queue runs, it tests
  each card alone and runs the full suite once, at the end. Two cards of one name in a set: the second file is
  `<name>_<number>.rs` (`applin_126.rs`).
- **Check its work yourself**, on the rebased branch:
  - fmt, clippy and the full `cargo test`, in parts that run side by side; the timing tests on their own;
  - the kept-node test the suite skips: `cargo test --test solver_missed_lines -- --ignored`. It found
    nine falls the suite didn't.
- **A fall in kept odds needs a reason, not the owner's OK** (owner, 2026-12-23). Accept it when you are confident
  it makes sense given what the new card does. For each: the goal, before and after, and the reason, shown from
  the game's record or log. Take the card out and rerun to be sure it is the cause. Ask the owner only about a
  fall you can't explain. Tell them the accepted ones when you finish, and record only those entries in
  `positions.json`; `PORYLABS_REWRITE_POSITIONS=1` rewrites others too, so put those back. Cards with no fall
  don't wait for the ones that have one.
- Land on `main` without pushing, rebuild the WASM, remove the worktree, and name the wide-run games that
  went stale. Rerun those only when the owner says.

## 3. Draft the words

- For each card that needs something, first look for a value, field, filter or target on a word there is. Group
  the cards by what they need. A word that serves one or two cards is a candidate to postpone.
- Read each card's whole text for a second need the group's word doesn't cover.
- Write the draft to a file in the scratchpad: for each ticket its general rule, what it extends or adds, its
  blockers, seams and cards.

Then two reviews, each a fresh `general-purpose` agent (model unset), read-only, before the owner sees the draft:

1. **Pillars:** "Read `tools/queue/pillar-review.md` and follow it. The draft: …". Fix the draft.
2. **Redundancy**, on the fixed draft. Ask it to find: what an existing word, or one more value of it, can already
   say; two tickets that are one word; what an open or built ticket already adds (the earlier batches' too); words that
   serve too few cards; and needs the draft misses. It reads the full text of every card named, counts the
   Standard cards each word would help, says which merges it rejected and why, and totals the new effects,
   continuous kinds and conditions before and after. Fix the draft again.

## 4. Ask, then create

- Show the owner one table: the ticket, whether it extends a word or adds one, its cards, its blockers. Say what is
  postponed and why. State any ruling the tickets lean on with its source; ask only about one that
  `docs/rulings.md`'s sources don't settle.
- Once approved, create them in M8 with `queue.mjs create`, blockers first, and **don't queue them**. Check every
  body with `tools/queue/ticket-check.mjs` before creating the first, so a refusal can't leave half of them made.
- Record rulings in `docs/rulings.md`, and the postponed cards and closed gaps in `docs/card-gaps.md`.
- Finish by saying which tickets are best to queue first and how many unsupported cards are left in the test lists.
