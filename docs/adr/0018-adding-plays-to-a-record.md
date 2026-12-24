# Adding plays to a record

[ADR 0003](0003-analysis-not-explore.md) dropped playing on freely from a node, because a called draw
shows one future the player couldn't count on. That still holds for exploring. It doesn't hold for
three other uses (owner, 2026-12-22): **recording** a real game, where the draws are what happened;
**setting up** a position to ask a question about; and **trying** another play at a position before
asking for its odds. So the replay view lets you add actions to a record from any node: played through
the engine, or By hand. The spec is [`docs/adding-plays.md`](../adding-plays.md).

Analysis stays the purpose. There is no bot, no mode of its own and no practice game: the opponent does
only what's entered.

**Considered options:** a separate sandbox page (a second UI over the same record and engine);
recording only once every card is supported (a long wait for the first recording, when doing an
effect by hand covers the gap); refusing illegal plays (a recorder in a hurry needs shortcuts); an
asterisk on odds after a change by hand (the solver plays from the table as it stands, so the warning
says nothing); mid-game snapshots for set-up boards (the queries read history, so a set-up board is a new
game whose first action places everything).

**Consequences:** replaces the cheats toolbox (the old M9) and the game recorder (the old M12). The
engine is driven from the site, so a card must work in play, not only as far as an analysis reads it.
Odds are off while recording, since the same tool would work at the table.

**Changed (owner, 2026-12-24, on #297):** changes by hand leave games. Two ways to rearrange a table, by hand on the game or on a board set
up from it, were confusing. A game is added to by playing; a table is rearranged on a set-up board only, and "Set up from here" copies what the
game knew (known places in the deck, cards seen going back, the Supporter played, a Knock Out last turn). By hand comes back for
the recorder, where a card with no effect yet can't stop the recording.
