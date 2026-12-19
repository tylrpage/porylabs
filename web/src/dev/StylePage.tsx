// The style tile, /dev/style (M6.1): the site's look in light and dark side by side, the
// reference for the tokens in `:root` (index.css). Picked here with the owner; now it shows
// only the picks, drawn with the site's own classes, so it changes when the site does. Card
// images come from the card data's CDN, as everywhere on the site.
import { CardBack } from '../replay/CardFace.tsx'
import Wordmark from '../components/Wordmark.tsx'
import './style.css'
import type { Theme } from './styleTokens.ts'

const images = {
  dragapult: 'https://assets.tcgdex.net/en/me/me02.5/160/low.webp',
  drakloak: 'https://assets.tcgdex.net/en/me/me02.5/159/low.webp',
  dreepy: 'https://assets.tcgdex.net/en/me/me02.5/158/low.webp',
  budew: 'https://assets.tcgdex.net/en/me/me02.5/016/low.webp',
}

export default function StylePage() {
  return (
    <div className="style-page">
      <h1>Style tile</h1>
      <p className="muted">
        The site&apos;s look (M6.1) in both themes, from the tokens in <code>:root</code>. The rules
        are in docs/ux-guidelines.md, &ldquo;Look&rdquo;.
      </p>
      <div className="style-tiles">
        <Tile theme="light" />
        <Tile theme="dark" />
      </div>
    </div>
  )
}

function Tile({ theme }: { theme: Theme }) {
  return (
    // The tokens are light-dark() pairs, so the colour scheme alone picks the theme.
    <section className="tile" aria-label={theme === 'light' ? 'Light' : 'Dark'} data-theme={theme}>
      <header className="site-header tile-header">
        <a href="/" className="brand">
          <Wordmark />
        </a>
        <nav aria-label={`Tabs, ${theme}`}>
          <a href="/deck">Deck</a>
          <a href="/odds">Odds</a>
          <a href="/replay" className="active">
            Replay
          </a>
          <a href="/about">About</a>
        </nav>
      </header>

      <h2>Palette</h2>
      <Swatches />

      <h2>Type</h2>
      <div className="tile-type">
        <p className="display-1">Review your games</p>
        <p className="display-2">Analysis</p>
        <p className="display-3">Dragapult ex in play</p>
        <p>
          Body text stays in the system font. Every number is what&apos;s certain, as a plain
          number. <a href="/about">A link</a> sits in running text.
        </p>
        <p className="muted small">Muted small text: If your opponent does nothing on their turn</p>
      </div>

      <h2>Controls</h2>
      <div className="tile-row">
        <button type="button">Copy code</button>
        <button type="button" className="primary">
          Find odds
        </button>
        <button type="button" disabled>
          Next
        </button>
        <select aria-label={`Thinning, ${theme}`} defaultValue="none">
          <option value="all">All thinning</option>
          <option value="searches">No thinning searches</option>
          <option value="none">No thinning</option>
        </select>
        <input aria-label={`Text box, ${theme}`} placeholder="Pokémon: 12" />
      </div>

      <h2>Panel and goal card</h2>
      <div className="tile-cards">
        <div className="tile-panel cut">
          <p className="tile-panel-title">What was this prize?</p>
          <p className="small">Pick the card you took, or Skip to fill in a valid one.</p>
          <p className="small">
            <span className="ok">Filled in</span> · <span className="problem error">Taken</span> ·{' '}
            <span className="problem warning">Unknown</span>
          </p>
        </div>
        <article className="tile-panel cut" aria-label={`Goal card, ${theme}`}>
          <p className="tile-goal-words">Dragapult ex in play</p>
          <p className="muted small">This turn</p>
          <p className="muted small tile-goal-label">Best line porylabs found</p>
          <p className="tile-goal-odds">63%</p>
          <p className="tile-goal-picked small">With your choices: 58%</p>
          <p className="muted small">Outs (9, 1 unsupported)</p>
          <div className="tile-picker choice">
            <span className="small">Your play</span>
            <select aria-label={`Your play, ${theme}`}>
              <option>Play Rare Candy · 63%</option>
              <option>Play Ultra Ball · 51%</option>
            </select>
          </div>
          <div className="tile-picker outcome">
            <span className="small">If you draw</span>
            <select aria-label={`If you draw, ${theme}`}>
              <option>Dragapult ex · 22% · then 100%</option>
              <option>No way to the goal · 31%</option>
            </select>
          </div>
        </article>
      </div>

      <h2>Card backs</h2>
      <div className="tile-backs">
        {['small', 'large'].map((size) => (
          <span key={size} className={`tile-back-pair ${size}`}>
            <span className="tile-back side-a">
              <CardBack />
            </span>
            <span className="tile-back side-b">
              <CardBack />
            </span>
          </span>
        ))}
      </div>

      <h2>Board</h2>
      <div className="tile-board">
        <div className="tile-area side-b">
          <span className="tile-seat player-b">Opponent</span>
          <div className="tile-cards-row">
            <span className="tile-back">
              <CardBack />
            </span>
            <img className="tile-card" src={images.budew} alt="Budew" />
          </div>
        </div>
        <p className="caption-line cut tile-caption">
          <span className="player player-a">You</span> played Rare Candy
        </p>
        <div className="tile-area side-a">
          <span className="tile-seat player-a">You</span>
          <div className="tile-cards-row">
            <img className="tile-card hit" src={images.dragapult} alt="Dragapult ex, highlighted" />
            <img className="tile-card" src={images.drakloak} alt="Drakloak" />
            <img className="tile-card hit" src={images.dreepy} alt="Dreepy, highlighted" />
            <span className="tile-back">
              <CardBack />
            </span>
          </div>
        </div>
      </div>
    </section>
  )
}

const swatches: [string, string][] = [
  ['--bg', 'Background'],
  ['--surface', 'Surface'],
  ['--mat', 'Mat'],
  ['--border', 'Border'],
  ['--muted', 'Muted'],
  ['--text', 'Text'],
  ['--accent', 'Accent'],
  ['--accent-line', 'Accent line'],
  ['--accent-text', 'Accent text'],
  ['--tertiary', 'Tertiary'],
  ['--tertiary-text', 'Tertiary text'],
  ['--on-tertiary', 'On tertiary'],
  ['--you', 'You'],
  ['--you-text', 'You text'],
  ['--opp', 'Opponent'],
  ['--opp-text', 'Opponent text'],
  ['--good', 'Good'],
  ['--bad', 'Bad'],
  ['--warn', 'Warning'],
  ['--mark', 'Note mark'],
]

function Swatches() {
  return (
    <ul className="tile-swatches">
      {swatches.map(([name, label]) => (
        <li key={name}>
          <span className="tile-chip" style={{ background: `var(${name})` }} />
          <span className="small">{label}</span>
        </li>
      ))}
    </ul>
  )
}
