import { describe, expect, it } from 'vitest'
import type { CardDb } from '../cards/db.ts'
import type { State } from '../game/solver.ts'
import type { Obstacle } from '../game/types/Obstacle'
import { obstacleView } from './obstacles.ts'

// Just what the words read: Riolu (10) on the Bench, a Stadium (40) nobody has read.
const names: Record<string, string> = { 'A-1': 'Riolu', 'A-2': 'Area Zero Underdepths' }
const db = {
  cardOfPrint: (print: string) => names[print] && { name: names[print] },
  printLabel: (print: string) => print,
} as unknown as CardDb
const state = {
  stadium: [40],
  cards: { 10: { owner: 0, card: 'A-1' }, 40: { owner: 1, card: 'A-2' } },
  players: [
    { active: null, bench: [{ stack: [10], attached: [] }] },
    { active: null, bench: [] },
  ],
} as unknown as State
const view = (obstacle: Obstacle) =>
  obstacleView(db, state, (p) => (p === 0 ? 'You' : 'Opponent'), obstacle)

describe('obstacleView', () => {
  it('a limit a card nobody has read might change names that card, with a jump to each', () => {
    const { text, places } = view({
      what: { kind: 'benchTooBig', count: 6, limit: 5 },
      player: 0,
      cards: [10],
      mightChange: [40],
      stops: false,
    })
    expect(text).toBe(
      '6 Pokémon on your Bench; only 5 fit. Area Zero Underdepths might allow more, but porylabs doesn’t read it yet.',
    )
    expect(places).toEqual([
      { label: 'Show on the board', place: { cards: [10] } },
      { label: 'Show Area Zero Underdepths', place: { cards: [40] } },
    ])
  })

  it('a side with no Pokémon points at its empty Active Spot', () => {
    const none = { cards: [], mightChange: [], stops: true }
    const { text, places } = view({ what: { kind: 'noPokemon' }, player: 1, ...none })
    expect(text).toBe('Opponent has no Pokémon in play, so the game is over.')
    expect(places).toEqual([{ label: 'Show on the board', place: { cards: [], active: 1 } }])
  })
})
