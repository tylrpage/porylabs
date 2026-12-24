import { describe, expect, it } from 'vitest'
import type { CardDb } from '../cards/db.ts'
import type { GameRecord, State } from '../game/solver.ts'
import { type Held, pickList } from './moving.ts'

/** Three unknown cards in player 0's hand: two drawn together, then one. */
const draw = (...ids: number[]) => ({
  action: { changes: [{ type: 'draw', player: 0, cards: ids.map((id) => ({ id, card: null })) }] },
})
const recordSeenBy = (viewpoint: 'all' | number) =>
  ({ viewpoint, nodes: [draw(1, 2), draw(3)] }) as unknown as GameRecord
const state = {
  cards: Object.fromEntries([1, 2, 3].map((id) => [id, { owner: 0, card: null }])),
  players: [{ hand: [1, 2, 3] }],
} as unknown as State

const listed = (record: GameRecord) => {
  const held: Held[] = []
  const list = pickList({} as CardDb, record, state, null, 'hand', 0, (h) => held.push(h))
  for (const item of list.sections[0].items) item.pick?.()
  return held.map((h) => h.alike)
}

describe('the unknown cards of a hand', () => {
  it('their own player’s are listed apart by when they came off the deck', () => {
    expect(listed(recordSeenBy(0))).toEqual([[1, 2], [3]])
    expect(listed(recordSeenBy('all'))).toEqual([[1, 2], [3]])
  })

  it('the opponent’s are one entry: nothing tells them apart', () => {
    expect(listed(recordSeenBy(1))).toEqual([[1, 2, 3]])
  })
})
