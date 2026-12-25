-- The drills database (docs/decklist-drilling.md, "The server"), separate from the others. Apply with
-- `npx wrangler d1 migrations apply porylabs-drills --remote`. `npm run drill-upload` fills it.

-- Each daily: its date, what the page gets of it (JSON: day, questions, decks, source), and what the next
-- ones must not ask again (JSON), which is never sent.
CREATE TABLE dailies (
  day TEXT PRIMARY KEY,
  body TEXT NOT NULL,
  lessons TEXT NOT NULL
) WITHOUT ROWID;

-- Each set of drill questions. The newest is the one served: its row is written after its questions. The
-- one before stays until the next upload, for a request that had already begun.
CREATE TABLE sets (
  id INTEGER PRIMARY KEY,
  day TEXT NOT NULL,
  -- JSON: every name that can be picked, the decks one can keep to, and where the questions come from.
  decks TEXT NOT NULL,
  to_ask TEXT NOT NULL,
  source TEXT NOT NULL,
  batches INTEGER NOT NULL
);

-- A set's questions, by their places in it. `card` and `other_card` are '' for none. `seen_key` is how
-- the page remembers one it asked lately, and `body` what it gets (JSON).
CREATE TABLE questions (
  set_id INTEGER NOT NULL,
  place INTEGER NOT NULL,
  type TEXT NOT NULL,
  archetype TEXT NOT NULL,
  card TEXT NOT NULL,
  other_card TEXT NOT NULL,
  difficulty TEXT NOT NULL,
  seen_key TEXT NOT NULL,
  body TEXT NOT NULL,
  PRIMARY KEY (set_id, place)
) WITHOUT ROWID;
CREATE INDEX questions_by_thing ON questions (set_id, archetype, type, card, other_card);

-- A set's mixed batches: the places of the questions, in order (JSON), numbered from 0.
CREATE TABLE batches (
  set_id INTEGER NOT NULL,
  n INTEGER NOT NULL,
  places TEXT NOT NULL,
  PRIMARY KEY (set_id, n)
) WITHOUT ROWID;

-- Recent requests, for the rate limit: a visitor is a hash of their IP address, and a row
-- is deleted once it is older than the limit's window.
CREATE TABLE sends (
  visitor TEXT NOT NULL,
  at INTEGER NOT NULL
);
CREATE INDEX sends_by_visitor ON sends (visitor, at);
