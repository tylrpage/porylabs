import Wordmark from '../components/Wordmark.tsx'

export default function About() {
  return (
    <>
      <h1>About</h1>
      <p>
        <span className="brand inline">
          <Wordmark />
        </span>{' '}
        is a free set of tools for reviewing your own Pokémon TCG games. Import a game from PTCG
        Live and step through it as a Replay: at every point you see what you could have known (the
        board, the cards you haven&apos;t seen, the opponent&apos;s known cards), you can leave
        notes, and you can set a goal for the turn to see your odds of reaching it and the lines
        that get there.
      </p>
      <p>
        Everything runs in your browser: there are no accounts, and your Replays stay in your
        browser unless you export them as a file. Odds analysis is a work in progress: it covers a
        few kinds of goal, and only the cards the site supports so far.
      </p>
      <h2>What&apos;s planned</h2>
      <ul>
        <li>More goals, more of the cards played in Standard, and faster, more complete odds</li>
        <li>For each play you made, your odds after it beside the best line found</li>
        <li>Recording a game by hand, for games played outside PTCG Live</li>
      </ul>
      <h2>Source</h2>
      <p>
        The project is open source on <a href="https://github.com/tylrpage/porylabs">GitHub</a>,
        under the GNU AGPL v3.0. Ideas and contributions are welcome.
      </p>
      <h2>Privacy</h2>
      <p>
        Nothing you do here leaves your browser unless you press Send report in the Report dialog. A
        report holds what you write and what the dialog lists (the game and the point you&apos;re
        on, its goals and the site&apos;s version; for an import, its log with both usernames
        replaced, your decklist and your answers), and it is kept in porylabs&apos; reports database
        so the site&apos;s owner can fix the problem. No account, name or IP address is kept with a
        report: your IP address is used, scrambled, only to limit reports to a few a minute, and
        deleted when the next report comes in after that minute. The site counts visits with
        Cloudflare Web Analytics, which uses no cookies.
      </p>
    </>
  )
}
