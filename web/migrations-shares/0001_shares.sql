-- The shares database (docs/replay-viewer.md, "Share links (M6.5)", "The server"), separate
-- from the reports database. Apply with
-- `npx wrangler d1 migrations apply porylabs-shares --remote` (or `--local` for the copy
-- `wrangler pages dev` uses).

-- Each share link: its id, the Replay's name (for the link's preview), the Replay file as
-- sent (gzipped), the SHA-256 of its token (never the token), and the days it was made and
-- last opened (YYYY-MM-DD, UTC).
CREATE TABLE shares (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  file BLOB NOT NULL,
  token_hash TEXT NOT NULL,
  created TEXT NOT NULL,
  last_opened TEXT NOT NULL
);

-- Recent shares, for the rate limit: a visitor is a hash of their IP address, and a row
-- is deleted once it is older than the limit's window.
CREATE TABLE sends (
  visitor TEXT NOT NULL,
  at INTEGER NOT NULL
);
CREATE INDEX sends_by_visitor ON sends (visitor, at);
