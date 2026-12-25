import { DISCORD_INVITE } from '../components/discord.ts'
import { SiteReportButton } from '../components/SiteReport.tsx'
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
        Live and step through it as a Replay: at every point you see what you could have known, you
        can leave notes, and you can have our solver calculate a line towards a goal for the turn.
      </p>
      <p>
        Line calculation is a work in progress: it misses some lines, may run slowly, and many cards
        aren&apos;t supported by the solver yet.
      </p>
      <p>
        Everything runs in your browser: there are no accounts, and your Replays stay in your
        browser unless you export them as a file or create a share link.
      </p>
      <h2>Feedback, Reports, and Community</h2>
      <p>
        Please use the <SiteReportButton className="in-text" /> button for any issues, bugs,
        glitches, friction, feedback, or thoughts you have about the site! I want to make this the
        best tool it can be for the community, and I read all of your feedback.
      </p>
      <p>
        And come join <a href={DISCORD_INVITE}>our Discord</a> to discuss the website or the Pokémon
        TCG.
      </p>
      <h2>What&apos;s planned</h2>
      <ul>
        <li>More of the cards played in Standard, and faster, more complete odds</li>
        <li>Recording a Replay in the viewer, to transcribe games without a PTCG Live log</li>
        <li>Running the solver on just a decklist, without a Replay, to calculate setup odds</li>
      </ul>
      <h2>Source</h2>
      <p>
        The project is open source on <a href="https://github.com/tylrpage/porylabs">GitHub</a>,
        under the GNU AGPL v3.0. Ideas and contributions are welcome.
      </p>
      <p>
        The Pokémon sprites are © Nintendo, Creatures Inc., and GAME FREAK inc., and aren&apos;t
        covered by that license. They come from{' '}
        <a href="https://github.com/PokeAPI/sprites">PokéAPI</a>.
      </p>
      <h2>Privacy</h2>
      <p>
        Nothing you do here leaves your browser unless you send a report or create a replay share
        link. The Report dialog tells you exactly what info is sent, and the report is kept in
        porylabs&apos; reports database so the site&apos;s owners can fix the problem.
      </p>
      <p>
        Create link uploads a copy of the Replay that anyone with the link can open. It is kept
        until you stop sharing it; no account, name, or IP address is kept with it.
      </p>
      <p>The site counts visits with Cloudflare Web Analytics, which uses no cookies.</p>
    </>
  )
}
