# Share links on the server

Players share a Replay with a **share link**: the Replay file is uploaded to a Pages Function
and stored in D1 under a short random id, and `porylabs.com/s/<id>` opens a copy of it (owner,
2026-12-20). This is the first time players' own data is kept by porylabs beyond reports they
choose to send. Each link is a frozen snapshot; a secret token kept in the sharer's browser
stops it. Spec: `docs/replay-viewer.md`, "Share links (M6.5)".

**Why:** a Replay file is 10 to 50 KB of JSON, about 7 to 9 KB gzipped, so a link carrying it
would be 10,000 characters or more. Discord cuts messages at 2,000, and chat apps and SMS
mangle long links. The decklist link stays in the URL; it is small. D1 and Pages Functions
are already used for reports and cost nothing at this scale.

**Considered options:** the Replay in the URL (lz-string or gzip + base64; no server, but too
long to paste where players talk); a live link that follows the sharer's edits (needs accounts
or edit tokens, and a shared review would change under its readers); edge caching of shares
(fewer reads, but Stop sharing would lag and last-opened dates would be wrong; D1's free reads
are far more than needed).

**Consequences:** the Replay file format is now kept forever on the server, so
`readReplayFile` reads every older version through a chain of migration steps, one per version.
Links are kept until stopped; a clear-out of links not opened for a long time is run by hand.
About's privacy note says what Share link uploads. A token lost with the browser's data can't
be recovered: there are no accounts.
