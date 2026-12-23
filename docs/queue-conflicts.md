# porylabs: resolving a landing conflict

Read by the session the work queue starts when a ticket's branch conflicts with `main`, after
`tools/queue/conflict-rules.md`.

- **Generated files are made again, never merged by hand:** take either side of
  `solver/src/solver/words.md`, `web/public/data/card-support.json` and `web/src/game/types/`. The
  queue writes them again afterwards (`conflict.regenerate` in `queue.config.json`).
- **A new effect or word** is an entry in several lists and matches (the list of effects, its
  description, its facts, its rows in the list of words, the small boards' moves). Two tickets
  adding different ones keep both entries everywhere. Compiling finds a missing one.
- **An entry against a rework:** when one side changed how every entry is written (a field
  renamed, two counts made one), write the other side's entry in the new form.
- **Relevance, the search, a description, or odds:** if both sides changed how the same thing is decided,
  give up and say what each decides (`docs/adr/0009-solver-pillars.md`). Never record new odds.
- **Rust:** `export PATH="$HOME/.cargo/bin:$PATH"`, run from `solver/`. `cargo clippy --all-targets`
  first, then the tests of what conflicted; the queue runs the library tests after you.
