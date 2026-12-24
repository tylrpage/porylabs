# porylabs: instructions for a queued issue

Read by every unattended session the work queue starts (`tools/queue/`, config in
`queue.config.json`), after the generic rules in `tools/queue/queue-session-rules.md` and `tools/queue/ticket-rules.md`. `CLAUDE.md`
applies as always; this file says what changes when nobody is watching.

- **Building:** an issue is a ticket. Build it with the `tdd` skill at the seams the issue
  names, expected values from card text, rulings and real logs, never from the code. Card
  issues use the `card-file` skill; write the card files yourself (no `card-writer` agent).
- **Solver work is on the forward search** (M6d, `docs/adr/0017-the-forward-search.md`). Read
  `docs/forward-search.md`; it says which few parts of `docs/solver.md` still apply. Don't build on
  the line rules or the map of ways, or bring their designs over: relevance only says what can
  still matter, and never builds a line, orders plays or gives odds. The site runs the line
  rules until the switch, so their kept odds stay as they are. A ticket that asks for a new
  line rule or a new part of the map is parked as out of date.
- **Solver changes follow the pillars** (`docs/adr/0009-solver-pillars.md`; read it before
  building). If the ticket asks for a special case that a general rule would cover, build the
  general rule when it stays in the ticket's scope, else park and say so. A gap you find
  that breaks a pillar (a play judged by zone, route, name or kind; something not read that
  nothing names) is parked as a question, never a default or a "known limit" (ADR
  0009, "How a session checks itself").
- **The engine half of a card word** (a ticket with `**Areas:** words`): build the word, its rules tests and its card
  files. In the solver, make it not known everywhere words are read: the description is
  `not_known` with what is missing, the facts are `EffectFacts::UNKNOWN`, and the word gets its rows in the list of
  words. The compiler doesn't ask for all of these: a new value of a field that exists, or a new field behind a `..` or `_`,
  compiles and is read as something it isn't, so look at every place that reads the effect or field, and test it.
  Change no other solver code. A new value of an effect that is already described is not known
  for that value only; the values described stay as they are. If kept odds would change
  for a card that has a card file today, park it: that ticket can't be split. No pillar review and no full
  small-board run: those belong to the solver half.
- **Odds that differ are findings.** The forward search is never above the exhaustive search,
  finished or cut off, and a change never lowers odds that weren't too high. When a check
  differs, find the play or the card behind it and fix it, or say exactly what it is. Never
  record new expected odds to make a check pass, skip the board, or call it thinning without
  showing that nothing later in the line read a card the left-out play moved. The exception is a
  card file added or changed: odds it moves are recorded again when what the card does explains
  them (`docs/solver.md`, "A card that changes moves the tests that hold it"); your summary
  gives each fall and its reason.
- **A pillar review of what you built** (owner, 2026-12-21). When a ticket changes the solver
  (relevance, the search, a card word's description) and its checks pass, before you write the
  result file: commit, then spawn one fresh `general-purpose` agent (model unset: it judges)
  with the prompt "Read `tools/queue/pillar-review.md` and follow it. The draft is what was built
  for this ticket: <the ticket's title, general rule and acceptance criteria>, commits
  <first>..<last>. You are in a queued session: skip the open issues." Wait for its report; don't
  end your turn without it. Check each finding in the code, fix the ones that hold, and run the
  checks again. One review, not a loop. Your summary says how many findings there were and what
  you did; a finding you think is wrong goes there with why, and one that needs the owner is
  a question. A ticket that only measures, or only adds a card file with words that exist,
  needs no review.
- **The "read from" line:** for every condition a solver change adds, your summary says how
  the code decides it (applied by the engine on this board, read from the card file by DSL
  word, or read by kind) and which existing rules answer the same question.
- **Say what the code decides, exactly** (owner, 2026-12-11): the owner reads the summary
  and defaults to spot rules that don't generalize. Describe the condition the code checks,
  not one case's result ("never when a way left can't be done this turn after it", not
  "Nighttime Mine with a Tera way is never"), and say plainly where a card is read from its
  card file or by kind rather than applied by the engine.
- **Rulings:** follow `docs/rulings.md` (owner rulings, then the rulebook, then the
  compendium). A ruling one of them settles is not a question: cite the source in the card
  file. Park only when none settles it, quoting what each says. **This includes your
  defaults** (owner, 2026-12-11): a default about how a card or rule works in play is a
  rules question. Search the compendium for the card and its wording before listing it,
  and cite the ruling (URL and date) beside the default, or say which searches found
  nothing. Never write "rulings may…" unchecked; the unblock session doesn't do this for you.
- **Cards for tests come from the card data** (owner, 2026-12-12): before saying a seam needs
  an effect the engine doesn't have, or adding a test-only card, search
  `web/public/data/cards.json` by the effect's wording for a real Standard card that does it.
  If one exists, it's the card to write (a card file, in scope or as a follow-up you propose).
  A test-only card is for an effect no real card has: say which searches found nothing.
  Also for a test that needs a card with *no* card file (owner, 2026-12-17): a real card
  would break the test once it gets one.
  A test-only card made for either reason, or a draft card file for a real card a test needed, goes in your
  summary with why, never in `defaults` (owner, 2026-12-23).
- **Checks:** the stop hooks run `tsc`, `oxlint` and `clippy`. After changing Rust types run
  `cargo test` from `solver/` and `npm run wasm`. After `npm run cards`, run `cargo test`.
- **The small boards:** which runs a change needs, and with which filter, is in `docs/forward-search.md`,
  "When to run what". A full run is never part of a queued ticket: your summary says when one is left to do,
  and how long each run and the suite took.
- **After a card file changes:** run
  `cargo test --test solver_speed_ups stale -- --ignored --nocapture` and list the stale
  wide-run games in your summary. Don't rerun them.
- **Long runs:** anything the specs say needs the owner's OK (an expectimax run over a
  minute, a bigger wide run) is a question, not a step: park with a time estimate.
  The session has a hard time limit (`timeoutMinutes` in `queue.config.json`, 120) and dies
  at it (#203 and #204 did, with nothing committed). Note the time when
  you start. Commit each part that is sound on its own as you go. With a quarter of the limit
  left and the end not in sight, stop: commit what is sound, revert the rest, and park with
  what is done, what is left, and how you would split it. Time a slow test on a small sample
  first, with a cap per item. If the full run would take over about 15 minutes, don't start
  it or wait on it: park with the sample's times and an estimate.
- **Docs:** keep `GLOSSARY.md`, the specs and `docs/rulings.md` current as the
  issue's work lands, in the same commits (`ROADMAP.md` only if a milestone's status or plan
  changes). Don't edit the issue: the queue ticks its
  acceptance checkboxes when you report it built.
- **Public text:** your summary and question are posted on a public issue. Describe PTCG Live
  only by its observable behaviour and its logs.
- **Where you work:** in your lane's worktree (your working directory), on its branch. The
  runner rebases it onto `main` before you start and lands your commits after you finish;
  never touch `main` or the main folder, never make another worktree, and run no `queue.mjs`
  command that starts a run.
- **Not in a queued run:** `/code-review`, pushing, `/grill-me` (park a question instead).
