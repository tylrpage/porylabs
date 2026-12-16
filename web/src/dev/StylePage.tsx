// The style tile, /dev/style (M6.1): the site's look tried side by side in light and dark
// before any page changes, and afterwards the tokens' reference. The choices live in the
// address, so a pick can be shared as a link. Card images come from the card data's CDN,
// as everywhere on the site.
import type { CSSProperties } from 'react'
import { useSearchParams } from 'react-router'
import '@fontsource/chakra-petch/latin-500.css'
import '@fontsource/chakra-petch/latin-700.css'
import '@fontsource-variable/oxanium/wght.css'
import '@fontsource/saira-semi-condensed/latin-500.css'
import '@fontsource/saira-semi-condensed/latin-700.css'
import '@fontsource-variable/space-grotesk/wght.css'
import './style.css'
import {
  choices,
  defaults,
  labels,
  optionLabels,
  tokens,
  type Choices,
  type Theme,
} from './styleTokens.ts'

const images = {
  dragapult: 'https://assets.tcgdex.net/en/me/me02.5/160/low.webp',
  drakloak: 'https://assets.tcgdex.net/en/me/me02.5/159/low.webp',
  dreepy: 'https://assets.tcgdex.net/en/me/me02.5/158/low.webp',
  budew: 'https://assets.tcgdex.net/en/me/me02.5/016/low.webp',
}

function useChoices(): [Choices, (key: keyof Choices, value: string) => void] {
  const [params, setParams] = useSearchParams()
  const pick = { ...defaults }
  for (const key of Object.keys(choices) as (keyof Choices)[]) {
    const value = params.get(key)
    if (value && (choices[key] as readonly string[]).includes(value))
      (pick as Record<string, string>)[key] = value
  }
  const set = (key: keyof Choices, value: string) => {
    const next = new URLSearchParams(params)
    next.set(key, value)
    setParams(next, { replace: true })
  }
  return [pick, set]
}

export default function StylePage() {
  const [pick, set] = useChoices()
  return (
    <div className="style-page">
      <h1>Style tile</h1>
      <p className="muted">
        The site&apos;s look, tried here before any page changes (M6.1). The picks are in the
        address: send the link once it looks right.
      </p>
      <form className="style-picks" onSubmit={(e) => e.preventDefault()}>
        {(Object.keys(choices) as (keyof Choices)[]).map((key) => (
          <label key={key}>
            <span>{labels[key]}</span>
            <select value={pick[key]} onChange={(e) => set(key, e.target.value)}>
              {choices[key].map((value) => (
                <option key={value} value={value}>
                  {optionLabels[value]}
                </option>
              ))}
            </select>
          </label>
        ))}
      </form>
      <div className="style-tiles">
        <Tile theme="light" pick={pick} />
        <Tile theme="dark" pick={pick} />
      </div>
    </div>
  )
}

function Tile({ theme, pick }: { theme: Theme; pick: Choices }) {
  const vars = tokens(theme, pick) as CSSProperties
  return (
    <section
      className="tile"
      aria-label={theme === 'light' ? 'Light' : 'Dark'}
      data-theme={theme}
      data-corners={pick.corners}
      data-highlight={pick.highlight}
      style={vars}
    >
      <header className="tile-header">
        <span className="tile-brand">porytools</span>
        <nav className="tile-tabs" aria-label={`Tabs, ${theme}`}>
          <span className="tab sh">Deck</span>
          <span className="tab sh">Odds</span>
          <span className="tab sh active">Replay</span>
          <span className="tab sh">About</span>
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
        <button type="button" className="sh">
          Copy code
        </button>
        <button type="button" className="sh primary">
          Find odds
        </button>
        <button type="button" className="sh" disabled>
          Next
        </button>
        <span className="sh sh-field">
          <select aria-label={`Thinning, ${theme}`} defaultValue="none">
            <option value="all">All thinning</option>
            <option value="searches">No thinning searches</option>
            <option value="none">No thinning</option>
          </select>
        </span>
        <span className="sh sh-field">
          <input aria-label={`Text box, ${theme}`} placeholder="Pokémon: 12" />
        </span>
      </div>

      <h2>Panel and goal card</h2>
      <div className="tile-cards">
        <div className="panel sh">
          <p className="panel-title">What was this prize?</p>
          <p className="small">Pick the card you took, or Skip to fill in a valid one.</p>
          <p className="status-row small">
            <span className="good">Filled in</span> · <span className="bad">Taken</span> ·{' '}
            <span className="warn">Unknown</span>
          </p>
        </div>
        <article className="goal sh" aria-label={`Goal card, ${theme}`}>
          <p className="goal-words">Dragapult ex in play</p>
          <p className="muted small">This turn</p>
          <p className="muted small goal-label">Best line porytools found</p>
          <p className="goal-odds">63%</p>
          <p className="goal-picked small">With your choices: 58%</p>
          <p className="muted small">Outs (9, 1 unsupported)</p>
          <div className="picker play">
            <span className="picker-label small">Your play</span>
            <span className="sh sh-field">
              <select aria-label={`Your play, ${theme}`}>
                <option>Play Rare Candy · 63%</option>
                <option>Play Ultra Ball · 51%</option>
              </select>
            </span>
          </div>
          <div className="picker draw">
            <span className="picker-label small">If you draw</span>
            <span className="sh sh-field">
              <select aria-label={`If you draw, ${theme}`}>
                <option>Dragapult ex · 22% · then 100%</option>
                <option>No way to the goal · 31%</option>
              </select>
            </span>
          </div>
        </article>
      </div>

      <h2>Card backs</h2>
      <BackSamples />

      <h2>Board</h2>
      <div className="tile-board">
        <div className="area opp">
          <span className="seat seat-opp">Opponent</span>
          <div className="row">
            <CardBack back={pick.back} label="Face-down card" />
            <img className="rc" src={images.budew} alt="Budew" />
          </div>
        </div>
        <div className="caption sh">
          <span className="seat-you-text">You</span> played Rare Candy
        </div>
        <div className="area you">
          <span className="seat seat-you">You</span>
          <div className="row">
            <span className="hit" aria-label="Highlighted">
              <img className="rc" src={images.dragapult} alt="Dragapult ex" />
            </span>
            <img className="rc" src={images.drakloak} alt="Drakloak" />
            <span className="hit" aria-label="Highlighted">
              <img className="rc" src={images.dreepy} alt="Dreepy" />
            </span>
            <CardBack back={pick.back} label="Face-down card" />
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
  ['--you', 'You'],
  ['--you-text', 'You text'],
  ['--opp', 'Opponent'],
  ['--opp-text', 'Opponent text'],
  ['--good', 'Good'],
  ['--bad', 'Bad'],
  ['--warn', 'Warning'],
]

function Swatches() {
  return (
    <ul className="swatches">
      {swatches.map(([name, label]) => (
        <li key={name}>
          <span className="chip" style={{ background: `var(${name})` }} />
          <span className="small">{label}</span>
        </li>
      ))}
    </ul>
  )
}

const backs: [Choices['back'], string][] = [
  ['monogram', 'Monogram'],
  ['split', 'Split'],
  ['seat-plain', 'Seat, plain'],
  ['seat-stripes', 'Seat, stripes'],
  ['seat-frame', 'Seat, framed'],
]

/** Every card back side by side, yours and the opponent's, whatever the picker says. */
function BackSamples() {
  return (
    <ul className="back-samples">
      {backs.map(([back, label]) => (
        <li key={back}>
          <span className="back-pair">
            <span className="you">
              <CardBack back={back} label={`${label}, yours`} />
            </span>
            <span className="opp">
              <CardBack back={back} label={`${label}, the opponent's`} />
            </span>
          </span>
          <span className="small muted">{label}</span>
        </li>
      ))}
    </ul>
  )
}

/**
 * Our own card back. The monogram is a polygonal p in the seat colours (the owner's rough,
 * traced at 378 x 528, the card's 63:88), with a white quad in its counter; the other backs
 * are drawn by CSS alone and hide it.
 */
function CardBack({ back, label }: { back: Choices['back']; label: string }) {
  return (
    <span className={`cardback back-${back}`} aria-label={label}>
      {back === 'monogram' && (
        <svg className="monogram" viewBox="0 0 378 528" aria-hidden="true">
          {/* 85% of the rough, about the p's centre. */}
          <g transform="translate(190 276) scale(0.85) translate(-190 -276)">
            <polygon
              className="mono-cyan"
              points="257,192 261,300 233,322 153,322 146,296 222,288"
            />
            <polygon
              className="mono-pink"
              points="118,393 135,190 160,160 232,160 257,192 151,214 145,393"
            />
            <polygon className="mono-light" points="178,240 218,238 205,266 178,266" />
          </g>
        </svg>
      )}
    </span>
  )
}
