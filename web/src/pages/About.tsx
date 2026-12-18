export default function About() {
  return (
    <>
      <h1>About</h1>
      <p>
        porytools is a free suite of Pokémon TCG deck-analysis tools. Everything runs in your
        browser: there are no accounts, and your Studies stay in your browser until you save them as
        a file.
      </p>
      <h2>Privacy</h2>
      <p>
        Nothing you do here leaves your browser unless you press Send report in the Report dialog. A
        report holds what you write and what the dialog lists (the game, its goals and the
        site&apos;s version; for an import, its log with both usernames replaced, your decklist and
        your answers), and it is kept in porytools&apos; reports database so the site&apos;s owner
        can fix the problem. No account, name or IP address is kept with a report: your IP address
        is used, scrambled, only to limit reports to a few a minute, and forgotten after that
        minute. The site counts visits with Cloudflare Web Analytics, which uses no cookies.
      </p>
      <h2>What's planned</h2>
      <ul>
        <li>
          Probability calculators: opening hand, mulligans, prizes, and seeing a card by turn N
        </li>
        <li>Setup simulation: how often your deck gets set up when played solo</li>
        <li>
          A solver that reads your decklist and finds lines that reach a chosen goal by turn 1–2,
          with odds and example lines
        </li>
        <li>Mid-game analysis from a recorded game state</li>
      </ul>
      <h2>Source</h2>
      <p>
        The project is open source on <a href="https://github.com/tylrpage/porytools">GitHub</a>,
        under the GNU AGPL v3.0. Ideas and contributions are welcome. This site hosts card text
        only, never card images.
      </p>
    </>
  )
}
