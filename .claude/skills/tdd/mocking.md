# What to fake

porylabs has few system boundaries. The site computes client-side; its only backend is the
Pages Functions in `web/functions/` (reports and share links, stored in D1), tested in
`web/scripts/reports/reportFunction.test.ts` and `web/scripts/shares/shareFunction.test.ts`.
So:

**Don't mock** the engine, fold, queries, card files or any other code in the repo. Build
real boards and records instead (builders, fixtures under `solver/tests/fixtures/`).

**Randomness**: never mock it. Use the engine's seeded randomness, or a **called** chance
outcome (the test names the result of the shuffle, flip or draw), per `docs/engine.md`.

**Card data**: use the real `cards.json`; a test-only card is fine for a rule no real card
shows yet, kept next to the test.

**The browser** (Web Workers, localStorage, the WASM module): keep logic in pure TS modules
tested directly; test through the browser only what can't be tested otherwise.

**Build-time fetches** (pokemon-tcg-data, TCGdex, Limitless): test the parsing and
filtering on saved inputs, not the fetch.
