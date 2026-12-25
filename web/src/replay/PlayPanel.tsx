// The Play side of the panel under the board (docs/adding-plays.md, "The layout"): the tapped Pokémon's
// attacks, the end of the turn, and what a play asks. Three rows, as tall as the by-hand panel's.
import type { ReactNode } from 'react'
import type { CardDb } from '../cards/db.ts'
import { findPokemon } from '../game/replay.ts'
import type { State } from '../game/solver.ts'
import type { FlipWhy } from '../game/types/FlipWhy'
import {
  cardsText,
  notHereText,
  ON_WORDS,
  oneTap,
  optionNames,
  pickText,
  refusedText,
} from './playing.ts'
import { cardName } from './steps.ts'
import { canAnswer, type Playing } from './usePlaying.ts'

const SET_UP = 'Set up from here'

const topCard = (state: State, pokemon: number) => {
  const mon = findPokemon(state, pokemon)
  return mon ? (state.cards[mon.stack[mon.stack.length - 1]]?.card ?? null) : null
}

const FLIPS: Record<FlipWhy, (who: string) => string> = {
  confused: (who) => `${who} is Confused: heads to attack`,
  asleep: (who) => `${who} is Asleep: heads to wake up`,
  burned: (who) => `${who} is Burned: heads to recover`,
  text: () => 'The coin flip',
}

/** What the play waits for, over the board, with Cancel once it has begun. */
export function PlayBar({
  playing: p,
  db,
  state,
  name,
  blocked,
}: {
  playing: Playing
  db: CardDb
  state: State
  name(player: number): string
  /** Why nothing can be played as the board is shown. */
  blocked: string | null
}) {
  const waits = p.played?.waits
  const next = (): string => {
    if (blocked !== null) return blocked
    if (!waits) return ''
    if (!p.begun && p.played!.stage !== 'open')
      return p.played!.stage === 'over'
        ? 'The turn has ended'
        : 'The attack is done: go on to the end of the turn'
    switch (waits.for) {
      case 'turn': {
        const { player, pokemon } = waits.value
        const whose = name(player) === 'You' ? 'your' : `${name(player)}’s`
        return p.going.tapped === pokemon
          ? `${cardName(db, topCard(state, pokemon))}: pick an attack`
          : `Tap ${whose} Active Pokémon to attack, or end the turn`
      }
      case 'pick':
        return pickText(waits.value, name)
      case 'yesNo':
        return `${name(waits.value.player)} may do what the card says. Do it?`
      case 'flip': {
        const { why, pokemon } = waits.value
        return FLIPS[why](pokemon === undefined ? '' : cardName(db, topCard(state, pokemon)))
      }
      case 'cards':
        return cardsText(waits.value, p.going.got.length, name)
      case 'notHere':
        return notHereText(waits.value.why, name)
      case 'notNamed':
        return 'It asks what a card is that nobody has named'
      default:
        return 'This play can’t be made here yet'
    }
  }
  return (
    <div className="by-hand-bar">
      <output>
        <PlayTag /> {p.going.said ?? next()}
      </output>
      {p.begun && (
        <button type="button" onClick={p.cancel}>
          Cancel
        </button>
      )}
    </div>
  )
}

/** Marks a play made here with the engine: solid where a change by hand is dashed. */
export function PlayTag() {
  return <span className="play-tag">Play</span>
}

export default function PlayPanel({
  playing: p,
  db,
  blocked,
  onLook,
  onUndo,
  onSetUp,
  remove,
}: {
  playing: Playing
  db: CardDb
  /** Nothing can be played as the board is shown; the bar says why. */
  blocked: boolean
  /** Opens the tapped Pokémon's close-up. */
  onLook(pokemon: number): void
  onUndo?: () => void
  /** Starts a set-up board from the position shown; none where there is none to start. */
  onSetUp?: () => void
  /** Removes the branch or board shown (`RemoveButton`). */
  remove?: ReactNode
}) {
  const { played, going, begun } = p
  const waits = blocked ? undefined : played?.waits
  const stage = played?.stage ?? 'open'
  const resting = !begun && stage !== 'open'
  const tapped = waits?.for === 'turn' && !begun ? going.tapped : null
  const attacks = waits?.for === 'turn' && tapped === waits.value.pokemon ? waits.value.attacks : []
  const refused = attacks.flatMap(({ name, refused: why }) => (why ? [{ name, why }] : []))
  const cant =
    !resting && (waits?.for === 'cantAsk' || waits?.for === 'notNamed' || waits?.for === 'stuck')
  const button = (
    label: string,
    onClick: () => void,
    more: { pressed?: boolean; key?: number } = {},
  ) => (
    <button
      key={more.key ?? label}
      type="button"
      className="play"
      aria-pressed={more.pressed}
      onClick={onClick}
    >
      {label}
    </button>
  )
  const setUp = onSetUp && (
    <button type="button" onClick={onSetUp}>
      {SET_UP}
    </button>
  )
  let options: ReactNode = null
  let more: ReactNode = null
  if (cant) {
    options = <span className="play-why">Rearrange the table on a board of its own instead:</span>
    more = setUp
  } else if (resting || !waits) {
    options = null
  } else if (waits.for === 'turn') {
    options =
      attacks.length > 0 ? (
        attacks.map(({ attack, name, refused: why }) => (
          <button
            key={attack}
            type="button"
            className="play"
            disabled={why !== undefined}
            onClick={() => p.attack(attack)}
          >
            {name}
          </button>
        ))
      ) : tapped === waits.value.pokemon ? (
        <span className="play-why">It has no attacks</span>
      ) : null
    more = tapped !== null && (
      <>
        <button type="button" onClick={() => onLook(tapped)}>
          Look
        </button>
        {refused.some(({ why }) => why === 'attackUnsupported') && setUp}
        {refused.length > 0 && (
          <span className="play-why">
            {refused.map(({ name, why }) => `${name}: ${refusedText(why)}`).join('. ')}
          </span>
        )}
      </>
    )
  } else if (waits.for === 'pick') {
    const asked = waits.value
    const one = oneTap(asked)
    options = optionNames(db, asked.options).map(({ id, label }) =>
      button(label, () => p.pick(id), {
        key: id,
        pressed: one ? undefined : going.picked.includes(id),
      }),
    )
    more = !one && (
      <button type="button" className="primary" disabled={!canAnswer(p)} onClick={p.done}>
        {going.picked.length === 0 && asked.min === 0 ? 'None' : `Done (${going.picked.length})`}
      </button>
    )
  } else if (waits.for === 'yesNo') {
    const { yes } = waits.value
    options = [
      button('Yes', () => p.say({ kind: 'picks', value: yes })),
      button('No', () => p.say({ kind: 'picks', value: [] })),
    ]
  } else if (waits.for === 'flip') {
    const flip = (value: 'heads' | 'tails') =>
      p.say({ kind: 'outcome', value: { kind: 'coin', value } })
    options = [button('Heads', () => flip('heads')), button('Tails', () => flip('tails'))]
  } else if (waits.for === 'cards') {
    options = button('Pick from the list', () => p.nameCards(waits.value))
    more = going.got.length > 0 && (
      <span className="play-why">So far: {going.got.map((g) => cardName(db, g)).join(', ')}</span>
    )
  }
  return (
    <section className="by-hand-panel" aria-label="Play">
      <div className="by-hand-row">
        <button type="button" disabled={!onUndo || begun} onClick={onUndo}>
          Undo
        </button>
        <button
          type="button"
          className="play"
          disabled={begun || !waits || (stage === 'open' && waits.for !== 'turn')}
          onClick={p.goOn}
        >
          {ON_WORDS[stage]}
        </button>
        {!begun && remove}
      </div>
      <fieldset className="by-hand-row" aria-label={waits?.for === 'turn' ? 'Attacks' : 'Answers'}>
        {options}
      </fieldset>
      <div className="by-hand-row">{more}</div>
    </section>
  )
}
