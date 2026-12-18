# porytools: instructions for a queued issue

Read by every unattended session the work queue starts (`tools/queue/`, config in
`queue.config.json`), after the generic rules in `tools/queue/queue-session-rules.md` and `tools/queue/ticket-rules.md`. `CLAUDE.md`
applies as always; this file says what changes when nobody is watching.

- **Building:** an issue is a ticket. Build it with the `tdd` skill at the seams the issue
  names, expected values from card text, rulings and real logs, never from the code. Card
  issues use the `card-file` skill; write the card files yourself (no `card-writer` agent).
- **Solver changes follow the pillars** (`docs/adr/0009-solver-pillars.md`; read it before
  building). If the ticket asks for a special case that a general rule would cover, build the
  general rule when it stays in the ticket's scope, else park and say so. A gap you find
  that breaks a pillar (a way decided by zone, route, name or kind; a case the code leaves
  dead) is parked as a question, never a default or a "known limit" (ADR 0009, "How a
  session checks itself").
- **A seam that waits on an open ticket is not a question** (owner, 2026-12-13): when what
  the ticket's general rule and "What to build" ask for is built, and a seam's check still
  fails only because the answer names cases not judged yet (its floor is never above the
  reference, nothing is a silent 0, nothing crashes), don't park. Read the dump for every
  case it names, and the open tickets (`node tools/queue/queue.mjs status`, then `view`)
  for the one whose general rule covers each. When every case has one, commit the check as
  an ignored test whose comment names each case with its ticket, report built, and list
  under `defaults` the seam as you would reword it and the seam each of those tickets
  should carry for this board; the unblock session makes those edits. Park only when a
  named case has no open ticket whose general rule covers it, or the check fails for
  another reason. A ticket that would cover it only by a special case doesn't count.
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
- **Checks:** the stop hooks run `tsc`, `oxlint` and `clippy`. After changing Rust types run
  `cargo test` from `solver/` and `npm run wasm`. After `npm run cards`, run `cargo test`.
- **After a card file changes:** run
  `cargo test --test solver_speed_ups stale -- --ignored --nocapture` and list the stale
  wide-run games in your summary. Don't rerun them.
- **Long runs:** anything the specs say needs the owner's OK (an expectimax run over a
  minute, a bigger wide run) is a question, not a step: park with a time estimate.
  The session has a hard time limit and dies while waiting. Time a slow test on a small sample
  first, with a cap per item. If the full run would take over about 15 minutes, don't start
  it or wait on it: park with the sample's times and an estimate.
- **Docs:** keep `GLOSSARY.md`, the specs and `docs/rulings.md` current as the
  issue's work lands, in the same commits (`ROADMAP.md` only if a milestone's status or plan
  changes). Don't edit the issue: the queue ticks its
  acceptance checkboxes when you report it built.
- **Public text:** your summary and question are posted on a public issue. Describe PTCG Live
  only by its observable behaviour and its logs.
- **Where you work:** in the queue worktree (your working directory), on branch `queue`. The
  runner rebases it onto `main` before you start and lands your commits after you finish;
  never touch `main` or the main folder, never make another worktree, and run no `queue.mjs`
  command that starts a run.
- **Not in a queued run:** `/code-review`, pushing, `/grill-me` (park a question instead).
