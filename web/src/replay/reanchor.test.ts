// Notes and goals follow their action when a finished import's answers change and the record
// is rebuilt (docs/replay-viewer.md, Goals and notes). Records here are bare action lists.
import { describe, expect, it } from 'vitest'
import { parentOf } from '../game/replay.ts'
import type { GameRecord } from '../game/solver.ts'
import { anchorsOf, moveAdded, moveToRebuilt, namesIn, type Anchor } from './reanchor.ts'

type A = Record<string, unknown>
const turn = (player: number): A => ({ type: 'startTurn', player, changes: [] })
const play = (card: number): A => ({
  type: 'playCard',
  player: 0,
  card,
  changes: [{ type: 'reveal', cards: { [card]: `P-${card}` }, to: 'all' }],
})
const end: A = { type: 'endTurn', player: 0, changes: [] }
const reveal: A = { type: 'revealStart', changes: [] }
const recordOf = (...actions: A[]) =>
  ({ nodes: actions.map((action) => ({ action })) }) as unknown as GameRecord

// Setup (turn 0): node 0. Turn 1: nodes 1-4. Turn 2: nodes 5-6.
const old = recordOf(reveal, turn(0), play(10), play(11), end, turn(1), play(20))

const note = (node: number | null, text = 'n') => ({ node, text })
const anchored = (nodes: (number | null)[]): (Anchor | null)[] => {
  const at = anchorsOf(old)
  return nodes.map((n) => (n === null ? null : at[n]))
}

// Everything fits, and a name is written where it's given.
const fits = {
  check: () => [],
  nameCard: (record: GameRecord, node: number | undefined, [id]: number[], card: string) => ({
    ...record,
    nodes: record.nodes.map((n, i) =>
      i === node
        ? {
            ...n,
            action: { ...n.action, changes: [...n.action.changes, { type: 'nameCard', id, card }] },
          }
        : n,
    ) as GameRecord['nodes'],
  }),
}

describe('moving notes to a rebuilt record', () => {
  it('keeps a note on its action when earlier turns grew', () => {
    const rebuilt = recordOf(
      reveal,
      { type: 'mulligan', player: 0, changes: [] },
      turn(0),
      play(10),
      play(11),
      end,
      turn(1),
      play(20),
    )
    const out = moveToRebuilt([note(3), note(6), note(null)], anchored([3, 6, null]), rebuilt)
    expect(out.moved.map((n) => n.node)).toEqual([4, 7, null])
    expect(out.lost).toEqual([])
  })

  it('moves a note when actions are added before it in its turn', () => {
    const rebuilt = recordOf(reveal, turn(0), play(9), play(10), play(11), end)
    // Same turn, same action (play 11), one place later.
    const out = moveToRebuilt([note(3)], anchored([3]), rebuilt)
    expect(out.moved.map((n) => n.node)).toEqual([4])
  })

  it('keeps each of two identical actions apart', () => {
    const twice = recordOf(turn(0), play(5), play(5), end)
    const at = anchorsOf(twice)
    const out = moveToRebuilt([note(2)], [at[2]], recordOf(turn(0), play(5), play(5), end))
    expect(out.moved.map((n) => n.node)).toEqual([2])
  })

  it('loses a note whose action is gone, or is now in another turn', () => {
    const rebuilt = recordOf(reveal, turn(0), play(10), end, turn(1))
    const out = moveToRebuilt(
      [note(3, 'gone'), note(2, 'kept'), note(6, 'other turn')],
      anchored([3, 2, 6]),
      rebuilt,
    )
    expect(out.moved.map((n) => n.text)).toEqual(['kept'])
    expect(out.lost.map((n) => n.text)).toEqual(['gone', 'other turn'])
  })

  it('goes by what the action was, not what it changed', () => {
    const rebuilt = recordOf(reveal, turn(0), {
      ...play(10),
      changes: [...(play(10).changes as unknown[]), { type: 'other' }],
    })
    const out = moveToRebuilt([note(2)], anchored([2]), rebuilt)
    expect(out.moved.map((n) => n.node)).toEqual([2])
  })

  it('follows an action whose card ids were renumbered, by its print', () => {
    const drew = (id: number, card: string): A => ({
      type: 'startTurn',
      player: 0,
      changes: [{ type: 'draw', player: 0, cards: [{ id, card }] }],
    })
    const bare = (card: number): A => ({ type: 'playCard', player: 0, card, changes: [] })
    const before = recordOf(reveal, drew(30, 'MEG-77'), bare(30), bare(31), end)
    const after = recordOf(reveal, drew(44, 'MEG-77'), bare(44), bare(45), end)
    const at = anchorsOf(before)
    const out = moveToRebuilt([note(2)], [at[2]], after)
    expect(out.moved.map((n) => n.node)).toEqual([2])
    expect(out.lost).toEqual([])
  })
})

describe('moving changes by hand to a rebuilt record', () => {
  const counters = (pokemon: number): A => ({
    type: 'byHand',
    changes: [{ type: 'counters', pokemon, count: 1 }],
  })
  const drew = (id: number, card: string): A => ({
    type: 'startTurn',
    player: 0,
    changes: [{ type: 'draw', player: 0, cards: [{ id, card }] }],
  })
  // Imported: nodes 0-3. By hand: 4 and 5 on a branch after node 1, 6 at the end of the game.
  const imported = [drew(1, 'MEG-77'), play(10), play(11), end]
  const added = {
    imported: 4,
    record: {
      nodes: [
        ...imported.map((action) => ({ action })),
        { parent: 1, action: counters(1) },
        { action: counters(1) },
        { parent: 3, action: counters(2) },
      ],
    } as unknown as GameRecord,
  }
  const parents = (record: GameRecord, from: number) =>
    record.nodes.slice(from).map((n) => n.parent)

  it('keeps every one when the answers are the same, or only name other prints', () => {
    for (const card of ['MEG-77', 'MEG-78']) {
      const rebuilt = recordOf(drew(1, card), ...imported.slice(1))
      const out = moveAdded(added, rebuilt, fits)
      expect(out.lost).toBe(0)
      expect(out.record.nodes.slice(0, 4)).toEqual(rebuilt.nodes)
      expect(parents(out.record, 4)).toEqual([1, 4, 3])
    }
  })

  it('leaves out what comes after an action that changed, counting it', () => {
    // Another card played third: the end of the game isn't the same table; node 1 is.
    const out = moveAdded(added, recordOf(imported[0], imported[1], play(12), end), fits)
    expect(out.lost).toBe(1)
    expect(parents(out.record, 4)).toEqual([1, 4])
    // A changed first action: the branch goes whole.
    const none = moveAdded(added, recordOf(drew(7, 'MEG-77'), ...imported.slice(1)), fits)
    expect(none.lost).toBe(3)
    expect(none.record.nodes).toHaveLength(4)
  })

  it('keeps every board set up from a position, saying from where while that node is there', () => {
    const board = (setUpFrom: number) => ({
      parent: null,
      setUpFrom,
      action: { type: 'setUp', player: 0, changes: [] },
    })
    const nodes = [...added.record.nodes, board(0), board(3), board(5)]
    const withBoards = { ...added, record: { ...added.record, nodes } as GameRecord }
    // Another card played third: node 0 and the branch (5, now 6) are there, node 3 isn't the same.
    const out = moveAdded(
      withBoards,
      recordOf(imported[0], imported[1], play(12), end, turn(1)),
      fits,
    )
    expect(out.lost).toBe(1)
    const boards = out.record.nodes.filter((n) => n.action.type === 'setUp')
    expect(boards.map((n) => [n.parent, n.setUpFrom])).toEqual([
      [null, 0],
      [null, undefined],
      [null, 6],
    ])
  })

  it('counts a play that goes as one, whatever its actions, apart from changes by hand', () => {
    // At the end of the game: a play of two actions, then a change by hand on it.
    const nodes = [
      ...imported.map((action) => ({ action })),
      { parent: 3, startsPlay: true, action: play(20) },
      { action: end },
      { action: counters(1) },
    ]
    const played = { imported: 4, record: { nodes } as unknown as GameRecord }
    const same = moveAdded(played, recordOf(...imported), fits)
    expect([same.lost, same.lostPlays]).toEqual([0, 0])
    expect(same.record.nodes.map((n) => n.startsPlay ?? false).indexOf(true)).toBe(4)
    const out = moveAdded(played, recordOf(imported[0], imported[1], play(12), end), fits)
    expect([out.lost, out.lostPlays]).toEqual([1, 1])
  })

  it('takes a note on one along, to its new node, or loses it with the change', () => {
    const rebuilt = recordOf(imported[0], imported[1], play(12), end, turn(1))
    const { nodes } = moveAdded(added, rebuilt, fits)
    const out = moveToRebuilt([note(5, 'kept'), note(6, 'gone')], [null, null], rebuilt, {
      imported: 4,
      nodes,
    })
    expect(out.moved).toEqual([{ node: 6, text: 'kept' }])
    expect(out.lost.map((n) => n.text)).toEqual(['gone'])
  })

  it("leaves out one the rebuilt table can't hold, and what hangs from it", () => {
    // Node 4 of the rebuilt record (the player's first) is refused until it's gone.
    const check = (record: GameRecord) =>
      record.nodes.flatMap(({ action }, node) =>
        JSON.stringify(action) === JSON.stringify(added.record.nodes[4].action) &&
        parentOf(record, node) === 1
          ? [{ node, change: 0, message: 'no such card in the deck' }]
          : [],
      )
    const out = moveAdded(added, recordOf(...imported), { ...fits, check })
    expect(out.lost).toBe(2)
    expect(parents(out.record, 4)).toEqual([3])
    expect([...out.nodes]).toEqual([[6, 4]])
  })

  it('gives the names of unknown cards again where the game is the same so far, and counts the rest', () => {
    const named = fits.nameCard(fits.nameCard(added.record, 1, [30], 'MEG-54'), 2, [31], 'MEG-55')
    const namedIn = { imported: 4, record: named }
    const same = moveAdded(namedIn, recordOf(...imported), fits)
    expect([same.lost, same.lostNames]).toEqual([0, 0])
    expect(namesIn(same.record)).toEqual(namesIn(named))
    // Another card played third: its name goes, the one before it stays.
    const other = recordOf(imported[0], imported[1], play(12), end)
    const some = moveAdded(namedIn, other, fits)
    expect(some.lostNames).toBe(1)
    expect(namesIn(some.record)).toEqual([{ node: 1, id: 30, card: 'MEG-54' }])
    // One the rebuilt game refuses is lost, unless the answers now name it so themselves.
    const refuses = {
      ...fits,
      nameCard: () => {
        throw new Error('no')
      },
    }
    expect(moveAdded(namedIn, recordOf(...imported), refuses).lostNames).toBe(2)
    const answered = recordOf(imported[0], imported[1], imported[2], {
      ...end,
      changes: [{ type: 'reveal', cards: { 30: 'MEG-54' }, to: 'all' }],
    })
    expect(moveAdded(namedIn, answered, refuses).lostNames).toBe(1)
  })
})
