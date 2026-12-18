-- The reports database (docs/replay-viewer.md, "Report (M6.3)"). Apply with
-- `npx wrangler d1 migrations apply porytools-reports --remote` (or `--local` for the
-- copy `wrangler pages dev` uses).

-- Each report sent, exactly as the Report dialog posted it, and when it came in.
CREATE TABLE reports (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  received TEXT NOT NULL,
  report TEXT NOT NULL
);

-- Recent sends, for the rate limit: a visitor is a hash of their IP address, and a row
-- is deleted once it is older than the limit's window.
CREATE TABLE sends (
  visitor TEXT NOT NULL,
  at INTEGER NOT NULL
);
CREATE INDEX sends_by_visitor ON sends (visitor, at);
