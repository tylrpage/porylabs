// By hand in the replay view (docs/adding-plays.md, "By hand"): only on a set-up board, where it sets the
// board up. A Replay from when a game could be changed by hand still opens, and an unknown card is named
// from the card itself.
import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react'
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import { fixtureFetch } from '../cards/fixture.ts'
import { lineThrough } from '../game/replay.ts'
import { loadSolver, type GameRecord, type Solver } from '../game/solver.ts'
import wasmDataUrl from '../game/wasm/porylabs_solver_bg.wasm?inline'
import cardsJson from '../../public/data/cards.json?raw'
import {
  allSaved,
  exportReplay,
  finished,
  forgetSaved,
  goHome,
  openFile,
  openReplay,
  openSample,
  pickMenuItem,
  reloadReplay,
  reopenWithByHand,
  savedReplay,
  savedSession,
  shareDialog,
  writeNote,
} from './replayTestPage.tsx'

let solver: Solver
beforeAll(async () => {
  const bytes = Uint8Array.from(atob(wasmDataUrl.slice(wasmDataUrl.indexOf(',') + 1)), (c) =>
    c.charCodeAt(0),
  )
  solver = await loadSolver(bytes)
})

beforeEach(() => {
  forgetSaved()
  vi.stubGlobal('fetch', vi.fn(fixtureFetch(cardsJson)))
})
afterEach(() => {
  vi.unstubAllGlobals()
})

const caption = () => document.querySelector('.caption')!.textContent
const slider = () => screen.getByRole('slider', { name: 'Action' })
const position = () => slider().getAttribute('aria-valuetext')
const goTo = (action: number) => fireEvent.change(slider(), { target: { value: String(action) } })
const active = (player = 'You') =>
  within(screen.getByRole('region', { name: player })).getByRole('button', { name: /^Active: / })
const press = (name: string) => fireEvent.click(screen.getByRole('button', { name }))
const panel = () => screen.getByRole('region', { name: 'By hand' })
const playPanel = () => within(screen.getByRole('region', { name: 'Play' }))
const undo = () => playPanel().getByRole('button', { name: 'Undo' })
const offered = (name: string | RegExp) => screen.queryByRole('button', { name }) !== null
/** Damage counters put on your Active Pokémon by hand after `node`, or taken off it. */
const hurt = (record: GameRecord, node: number, count: number, player = record.viewpoint) => {
  const pokemon = solver.fold(record, node).players[player as 0 | 1].active!.stack[0]
  return solver.addByHand(record, node, [
    count > 0
      ? { type: 'counters', pokemon, count }
      : { type: 'heal', pokemon, amount: -10 * count },
  ])
}
const log = () => {
  press('Log')
  return screen.getByRole('dialog', { name: 'Log' })
}
const closeLog = () =>
  fireEvent.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Close' }))
const byLog = (name: RegExp) => {
  fireEvent.click(within(log()).getByRole('button', { name }))
  closeLog()
}

/** The sample Live game just after the opponent's first attack: 10 damage on your Active. */
async function atTheFirstAttack() {
  openReplay()
  await openSample(/PTCG Live game/)
  goTo(20)
  expect(active()).toHaveAccessibleName(/, 10 damage/)
}

/** The sample game from before, with 50 damage added by hand after the first attack and 10 taken off again,
 *  on a branch, which is shown. Returns the game without them. */
async function aBranchByHand() {
  await atTheFirstAttack()
  const { record } = await savedReplay()
  const n = record.nodes.length
  await reopenWithByHand((game) => hurt(hurt(game, 19, 5), n, -1))
  goTo(20)
  byLog(/↳ Branch/)
  fireEvent.keyDown(window, { key: 'End' })
  return record
}

describe('a Replay whose game was changed by hand', () => {
  it('on a branch: the changes show and are undone one by one, and none can be added', async () => {
    const before = await aBranchByHand()
    const n = before.nodes.length
    expect(active()).toHaveAccessibleName(/, 50 damage/)
    expect(caption()).toMatch(/^By hand 1 damage counter removed from /)
    const { record } = await savedReplay()
    expect(record.nodes.slice(0, n)).toEqual(before.nodes)
    expect(lineThrough(record)).toEqual(lineThrough(before))
    expect(lineThrough(record, n + 1).slice(-3)).toEqual([19, n, n + 1])
    const entries = within(log())
    expect(
      entries.getByRole('button', { name: /By hand: 5 damage counters added to / }),
    ).toBeInTheDocument()
    closeLog()
    expect(offered('By hand')).toBe(false)

    writeNote('What if')
    press('Play')
    fireEvent.click(undo())
    expect(active()).toHaveAccessibleName(/, 60 damage/)
    expect((await savedReplay()).notes).toEqual([])
    fireEvent.click(undo())
    expect(active()).toHaveAccessibleName(/, 10 damage/)
    expect(position()).toMatch(/^Action 20 of/)
    expect(undo()).toBeDisabled()
    expect((await savedReplay()).record).toEqual(before)
    expect(within(log()).queryByRole('button', { name: /Branch/ })).toBeNull()
  })

  it('past the end of the game: they extend it, and are undone', async () => {
    openReplay()
    await openSample(/A Knock Out/)
    const before = (await savedReplay()).record
    const n = before.nodes.length
    await reopenWithByHand((game) => hurt(game, n - 1, 10, 1))
    fireEvent.keyDown(window, { key: 'End' })
    expect(active('Player 2')).toHaveAccessibleName(/, 100 damage/)
    expect(position()).toMatch(new RegExp(`^Action ${n + 1} of ${n + 1},`))
    expect(within(log()).queryByRole('button', { name: /Branch|main line/ })).toBeNull()
    closeLog()
    expect(offered('By hand')).toBe(false)
    press('Play')
    fireEvent.click(undo())
    expect((await savedReplay()).record).toEqual(before)
  })

  it('Undo is off while the last change is on a line not shown', async () => {
    await aBranchByHand()
    byLog(/Back to the main line/)
    press('Play')
    expect(undo()).toBeDisabled()
  })

  it('is there after a reload, and an export and import', async () => {
    await aBranchByHand()
    const { record } = await savedReplay()
    cleanup()
    await reloadReplay()
    await screen.findByRole('slider', { name: 'Action' })
    // Where it was left: on the branch.
    expect(active()).toHaveAccessibleName(/, 50 damage/)

    const file = await exportReplay()
    forgetSaved()
    goHome()
    await screen.findByRole('button', { name: 'Open a file' })
    openFile(file)
    await screen.findByRole('slider', { name: 'Action' })
    expect((await savedReplay()).record).toEqual(record)
    goTo(20)
    byLog(/↳ Branch/)
    expect(active()).toHaveAccessibleName(/, 60 damage/)
  })
})

describe('what is offered', () => {
  const buttons = () => ({ byHand: offered('By hand'), setUp: offered('Set up from here') })
  const setUp = () => screen.getByRole('button', { name: 'Set up from here' })

  it('in a game and on a branch of one: Set up from here at every position, and not By hand', async () => {
    await atTheFirstAttack()
    for (const at of [1, 10, 20]) {
      goTo(at)
      expect(buttons(), `action ${at}`).toEqual({ byHand: false, setUp: true })
      expect(setUp()).toBeEnabled()
    }
    // Before anything happened there is no table to copy.
    goTo(0)
    expect(setUp()).toBeDisabled()
    await aBranchByHand()
    expect(buttons()).toEqual({ byHand: false, setUp: true })
    press('Set up from here')
    // On the board, ready to set up; nothing was played on it, so it changes itself.
    expect(buttons()).toEqual({ byHand: true, setUp: false })
    expect(panel()).toBeInTheDocument()
    expect(active()).toHaveAccessibleName(/, 50 damage/)
  })

  it('after a play on a board: By hand goes back to the board, and a board can be set up from there', async () => {
    await atTheFirstAttack()
    press('Set up from here')
    press('Play')
    fireEvent.click(playPanel().getByRole('button', { name: 'End turn' }))
    const [at] = position()!.match(/\d+/)!
    expect(Number(at)).toBeGreaterThan(1)
    expect(buttons()).toEqual({ byHand: true, setUp: true })
    expect(screen.queryByRole('region', { name: 'By hand' })).toBeNull()
    press('By hand')
    expect(position()).toMatch(/^Action 1 of/)
    expect(document.querySelector('.by-hand-bar output')!.textContent).toBe(
      'By hand Set up: tap a place to put cards there',
    )
    // Scrubbing on keeps the panel, so the board keeps its size; a tool goes back to the board.
    goTo(2)
    expect(panel()).toBeInTheDocument()
    expect(document.querySelector('.by-hand-bar output')!.textContent).toBe(
      'By hand Pick a tool to go back to the board',
    )
    press('Damage')
    expect(position()).toMatch(/^Action 1 of/)
    fireEvent.click(active())
    expect(screen.getByRole('dialog', { name: 'Change this board?' })).toBeInTheDocument()
  })
})

describe('moving cards on a board', () => {
  const side = (player = 'You') => within(screen.getByRole('region', { name: player }))
  const bar = () => document.querySelector('.by-hand-bar output')!.textContent
  const tap = (name: RegExp, player = 'You') =>
    fireEvent.click(side(player).getAllByRole('button', { name })[0])
  const list = () => within(screen.getByRole('dialog', { name: /^Move a card|^Cards on it/ }))

  const has = (name: RegExp, player = 'You') =>
    side(player).queryAllByRole('button', { name }).length
  /** A board set up from the sample game's first attack, with the Move tool picked. Your Active is Rellor,
   *  your Bench one Applin with a Grass Energy; Budew is theirs. */
  async function moving() {
    await atTheFirstAttack()
    press('Set up from here')
    press('Move')
  }

  it('a card from the hand to a pile, a spot and a Pokémon, all one placing', async () => {
    await moving()
    const n = (await savedReplay()).record.nodes.length
    tap(/^Switch/)
    expect(bar()).toBe('By hand Switch: tap where it goes')
    expect(screen.queryByRole('dialog')).toBeNull()
    tap(/^Discard pile/)
    expect(has(/^Discard pile: 2 cards, top: Switch/)).toBe(1)
    expect(has(/^Switch/)).toBe(0)
    // A Pokémon card onto a Pokémon is its Evolution unless you say otherwise.
    tap(/^Dipplin/)
    tap(/^Bench: Applin/)
    expect(has(/^Bench: Dipplin, Grass Energy, evolved from Applin/)).toBe(1)
    // Into free space on the Bench.
    tap(/^Dipplin/)
    tap(/^Bench, tap/)
    expect(has(/^Bench: Dipplin/)).toBe(2)
    // A Tool is attached.
    tap(/^Brave Bangle/)
    tap(/^Active: Rellor/)
    expect(active()).toHaveAccessibleName(/Tool: Brave Bangle/)
    // The Stadium's empty spot takes a card too.
    tap(/^Lillie's Determination/)
    press("Stadium, tap: move Lillie's Determination here")
    expect(screen.getByRole('button', { name: /^Stadium: Lillie's/ })).toBeInTheDocument()
    expect((await savedReplay()).record.nodes).toHaveLength(n)
    // Cards are still placed after it.
    press('Place')
    tap(/^Discard pile/)
    fireEvent.click(
      within(screen.getByRole('dialog')).getAllByRole('button', { name: /Grass Energy/ })[0],
    )
    closeLog()
    expect(has(/^Discard pile: 3 cards/)).toBe(1)
  })

  it('a whole Pokémon takes everything on it along; Cards on it takes one off', async () => {
    await moving()
    tap(/^Bench: Applin/)
    press('Cards on it')
    fireEvent.click(list().getByRole('button', { name: /Grass Energy/ }))
    expect(bar()).toMatch(/^By hand Basic Grass Energy: |^By hand Grass Energy: /)
    tap(/^Active: Rellor/)
    expect(active()).toHaveAccessibleName(/Grass Energy/)
    expect(has(/^Bench: Applin, Grass/)).toBe(0)
    // The Active and a Benched Pokémon switch, whichever was tapped first.
    tap(/^Active: Rellor/)
    tap(/^Bench: Applin/)
    expect(active()).toHaveAccessibleName(/^Active: Applin/)
    tap(/^Bench: Rellor/)
    tap(/^Active: Applin/)
    expect(active()).toHaveAccessibleName(/^Active: Rellor/)
    tap(/^Active: Rellor/)
    // Nothing in Standard uses the Lost Zone.
    expect(screen.queryByRole('button', { name: /Lost Zone/ })).toBeNull()
    tap(/^Discard pile/)
    expect(has(/^Active: Rellor/)).toBe(0)
    // The empty Active Spot takes the Benched one.
    tap(/^Bench: Applin/)
    tap(/^Active Spot, tap/)
    expect(active()).toHaveAccessibleName(/^Active: Applin/)
  })

  it('a pile lists its cards to pick one, and a deck asks where', async () => {
    await moving()
    tap(/^Deck/)
    fireEvent.click(list().getByRole('button', { name: /^Seaking/ }))
    expect(screen.queryByRole('dialog')).toBeNull()
    tap(/^Lillie's/)
    expect(has(/^Deck: 44 cards/)).toBe(1)
    expect(has(/^Seaking/)).toBe(1)
    tap(/^Seaking/)
    tap(/^Deck/)
    expect(bar()).toBe('By hand Seaking: where in the deck?')
    press('On top')
    expect(has(/^Deck: 45 cards, top: Seaking/)).toBe(1)
    tap(/^Discard pile/)
    fireEvent.click(list().getByRole('button', { name: 'Poké Pad' }))
    // Tapped again, its own pile offers another.
    tap(/^Discard pile/)
    fireEvent.click(list().getByRole('button', { name: 'Poké Pad' }))
    tap(/^Prizes/)
    expect(bar()).toBe('By hand a player has at most 6 Prize cards')
    tap(/^Bench, tap/)
    expect(has(/^Discard pile: 0 cards/)).toBe(1)
    tap(/^Discard pile/)
    expect(bar()).toBe('By hand No card in the discard pile to move')
  })

  it('what the table can’t hold is refused, saying why, and nothing changes', async () => {
    await moving()
    const { record } = await savedReplay()
    tap(/^Switch/)
    tap(/^Prizes/, 'Opponent')
    expect(bar()).toBe('By hand Cards only go to their owner’s side')
    press('Cancel')
    // One of their hand cards, which you never saw.
    tap(/^Hand/, 'Opponent')
    fireEvent.click(list().getByRole('button', { name: /Unknown/ }))
    tap(/^Discard pile/, 'Opponent')
    expect(bar()).toMatch(/isn't known/)
    // It is still held, and goes where nobody sees it.
    expect((await savedReplay()).record).toEqual(record)
    tap(/^Deck/, 'Opponent')
    press('Shuffle in')
    expect((await savedReplay()).record.nodes).toHaveLength(record.nodes.length)
    expect(has(/^Hand: 3 cards/, 'Opponent')).toBe(1)
  })

  it('Cancel, Escape, another tap or another position puts the card down', async () => {
    await moving()
    const pick = 'By hand Move: tap a card or a pile'
    tap(/^Switch/)
    press('Cancel')
    expect(bar()).toBe(pick)
    tap(/^Switch/)
    fireEvent.keyDown(window, { key: 'Escape' })
    expect(bar()).toBe(pick)
    tap(/^Switch/)
    tap(/^Switch/)
    expect(bar()).toBe(pick)
    tap(/^Switch/)
    goTo(0)
    expect(bar()).toBe('By hand Pick a tool to go back to the board')
    goTo(1)
    press('Cancel')
    tap(/^Active: Rellor/)
    press('Look')
    expect(screen.getByRole('dialog', { name: 'Rellor' })).toBeInTheDocument()
    closeLog()
    press('Bench')
    expect(has(/^Active: /)).toBe(0)
    expect(has(/^Bench: Rellor, 10 damage/)).toBe(1)
    expect(bar()).toBe(pick)
  })
})

describe('Special Conditions on a board', () => {
  const tools = () => within(panel())
  const pressed = () =>
    tools()
      .getAllByRole('button', { pressed: true })
      .map((b) => b.textContent)

  it('five toggles show and change what the Active has; the three that replace each other do', async () => {
    await atTheFirstAttack()
    press('Set up from here')
    const n = (await savedReplay()).record.nodes.length
    press('Conditions')
    const bar = () => document.querySelector('.by-hand-bar output')!.textContent
    expect(bar()).toBe('By hand Special Conditions: Budew (Opponent)')
    press('Asleep')
    press('Poisoned')
    expect(active('Opponent')).toHaveAccessibleName(/Asleep, Poisoned/)
    press('Confused')
    expect(pressed()).toEqual(['Conditions', 'Confused', 'Poisoned'])
    expect(active('Opponent')).toHaveAccessibleName(/Confused, Poisoned/)
    press('Paralyzed')
    press('Burned')
    expect(pressed()).toEqual(['Conditions', 'Burned', 'Paralyzed', 'Poisoned'])
    for (const kind of ['Burned', 'Paralyzed', 'Poisoned']) press(kind)
    expect(pressed()).toEqual(['Conditions'])
    // Tapping the other Active switches to it.
    fireEvent.click(active())
    expect(bar()).toBe('By hand Special Conditions: Rellor (You)')
    press('Asleep')
    expect(active()).toHaveAccessibleName(/Asleep/)
    expect((await savedReplay()).record.nodes).toHaveLength(n)
    press('Asleep')
    expect(active()).not.toHaveAccessibleName(/Asleep/)
  })
})

describe('naming an unknown card', () => {
  const side = (player = 'You') => within(screen.getByRole('region', { name: player }))
  const tap = (name: RegExp, player = 'You') =>
    fireEvent.click(side(player).getAllByRole('button', { name })[0])
  /** The one opened last, on top. */
  const dialog = () => within(screen.getAllByRole('dialog').at(-1)!)
  /** An unknown card of that pile, and Name it pressed. */
  const nameOne = (pile: RegExp, player = 'You') => {
    tap(pile, player)
    fireEvent.click(dialog().getByRole('button', { name: /Unknown/ }))
    press('Name it')
  }
  const names = (record: { nodes: { action: { changes: { type: string }[] } }[] }) =>
    record.nodes.flatMap((n, node) =>
      n.action.changes.filter((c) => c.type === 'nameCard').map((c) => ({ node, ...c })),
    )

  it('of the opponent, with no decklist: from every Standard card, on the game itself', async () => {
    await atTheFirstAttack()
    const before = (await savedReplay()).record
    nameOne(/^Hand/, 'Opponent')
    // Until something is typed: their cards known so far.
    expect(dialog().getByRole('button', { name: 'Budew' })).toBeInTheDocument()
    const pick = (typed: string, name: RegExp) => {
      fireEvent.change(dialog().getByRole('searchbox', { name: 'Card name' }), {
        target: { value: typed },
      })
      fireEvent.click(dialog().getAllByRole('button', { name })[0])
    }
    // Every card of that hand is shown later in this game, and none is this one: pick another.
    pick('pokegear', /^Pokégear/)
    expect(
      dialog().getByText('Not Pokégear 3.0: this game shows it to be another card later'),
    ).toBeInTheDocument()
    pick('dudun', /^Dudunsparce$/)
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(has(/^Hand: .*Dudunsparce/)).toBe(1)
    // No action and no branch: the game goes on with the card named, and it wasn't before.
    const { record } = await savedReplay()
    expect(record.nodes).toHaveLength(before.nodes.length)
    expect(names(record)).toEqual([expect.objectContaining({ node: 19 })])
    expect(position()).toMatch(/^Action 20 of/)
    goTo(21)
    expect(has(/^Hand: .*Dudunsparce/)).toBe(1)
    goTo(19)
    expect(has(/^Hand: .*Dudunsparce/)).toBe(0)
    press('Play')
    expect(undo()).toBeDisabled()
    goTo(20)
    fireEvent.click(undo())
    expect((await savedReplay()).record).toEqual(before)
  })

  it('on a branch, on a board you play on from, and after a play on it, but placed while it is set up', async () => {
    const nameADudunsparce = (inHand = /^Hand: .*Dudunsparce/) => {
      nameOne(/^Hand/, 'Opponent')
      fireEvent.change(dialog().getByRole('searchbox', { name: 'Card name' }), {
        target: { value: 'dudun' },
      })
      fireEvent.click(dialog().getAllByRole('button', { name: /^Dudunsparce$/ })[0])
      expect(screen.queryByRole('dialog')).toBeNull()
      expect(has(inHand)).toBe(1)
    }
    const last = async () => names((await savedReplay()).record).at(-1)!.node
    const before = await aBranchByHand()
    const n = before.nodes.length
    nameADudunsparce()
    expect(await last()).toBe(n + 1)
    press('Play')
    fireEvent.click(undo())

    press('Set up from here')
    const board = (await savedReplay()).record.nodes.length - 1
    // Setting it up, a tap says what is there.
    tap(/^Hand/, 'Opponent')
    expect(dialog().getByText('Here: tap one to take it off')).toBeInTheDocument()
    closeLog()
    // Playing on from it, a card is named.
    press('By hand')
    nameADudunsparce()
    expect(await last()).toBe(board)
    // The board can change with the name on it, and nothing asks: nothing was played.
    press('By hand')
    press('Damage')
    press('−50')
    fireEvent.click(active())
    expect(active()).not.toHaveAccessibleName(/, \d+ damage/)
    expect(has(/^Hand: .*Dudunsparce/)).toBe(1)

    press('Play')
    fireEvent.click(playPanel().getByRole('button', { name: 'End turn' }))
    nameADudunsparce(/^Hand: .*2 Dudunsparce/)
    expect(await last()).toBeGreaterThan(board)
  })
  const has = (name: RegExp) => side('Opponent').queryAllByRole('button', { name }).length
})

describe('on a finished Live import', () => {
  async function importFestivalLead() {
    openReplay()
    const live = await screen.findByRole('region', { name: 'Import from PTCG Live' })
    const select = within(live).getByRole('combobox', { name: 'Sample' })
    const option = within(select).getByRole<HTMLOptionElement>('option', { name: /Festival Lead/ })
    fireEvent.change(select, { target: { value: option.value } })
    fireEvent.click(within(live).getByRole('button', { name: 'Import' }))
    fireEvent.click(await screen.findByRole('button', { name: 'Start' }))
    fireEvent.click(await screen.findByRole('button', { name: 'Finish' }))
    await finished()
  }
  /** Your Active's damage by hand at action 30, on a branch with a note, from before. */
  async function branchAt30() {
    await reopenWithByHand((game) => hurt(game, 29, 5))
    await finished()
    goTo(30)
    byLog(/↳ Branch/)
    writeNote('What if')
    return active().getAttribute('aria-label')!
  }

  it('a branch is there after a reload, an export and import, and Change answers', async () => {
    await importFestivalLead()
    const imported = Number(slider().getAttribute('max'))
    const board = await branchAt30()
    expect((await savedSession()).added.imported).toBe(imported)
    cleanup()
    await reloadReplay()
    await finished()
    expect(active()).toHaveAccessibleName(board.replace(/, tap: .*/, ''))
    // A goal there too.
    press('Calculate')
    const sheet = within(screen.getByRole('dialog', { name: 'Calculate' }))
    fireEvent.click(sheet.getByRole('button', { name: 'Find odds' }))
    fireEvent.click(sheet.getByRole('button', { name: 'Close' }))
    const goal = { node: imported, horizon: 'thisTurn' }

    const file = await exportReplay()
    forgetSaved()
    goHome()
    await screen.findByRole('button', { name: 'Open a file' })
    openFile(file)
    await finished()
    const opened = await savedSession()
    expect(opened.goals).toMatchObject([goal])
    expect(opened.added.record.nodes).toHaveLength(imported + 1)
    expect(opened.notes).toEqual([{ node: imported, text: 'What if' }])

    // The same answers again: the branch and its note stay.
    pickMenuItem('File', 'Change answers')
    fireEvent.click(await screen.findByRole('button', { name: 'Finish' }))
    await finished()
    await waitFor(async () => expect((await savedSession()).anchors).toBeUndefined())
    const after = await savedSession()
    expect(after.added.record.nodes).toHaveLength(imported + 1)
    expect(after.added.record.nodes[imported].parent).toBe(29)
    expect(after.notes).toEqual([{ node: imported, text: 'What if' }])
    expect(after.goals).toMatchObject([goal])
  })

  it('a prize is named from your decklist, stays face down, and is kept by Change answers', async () => {
    await importFestivalLead()
    const imported = Number(slider().getAttribute('max'))
    goTo(12)
    const prizes = () =>
      within(screen.getByRole('region', { name: 'You' })).getByRole('button', { name: /^Prizes/ })
    const pick = (name: RegExp) => {
      fireEvent.click(prizes())
      const list = within(screen.getByRole('dialog'))
      fireEvent.click(list.getByRole('button', { name: /Unknown/ }))
      press('Name it')
      const choices = within(screen.getByRole('dialog', { name: /decklist/ }))
      fireEvent.click(choices.getAllByRole('button', { name })[0])
      // What it says: that it's named, or why not.
      const says = screen.getAllByRole('dialog').at(-1)!.textContent!
      for (let open = screen.queryAllByRole('dialog'); open.length > 0;) {
        fireEvent.click(within(open.at(-1)!).getByRole('button', { name: 'Close' }))
        open = screen.queryAllByRole('dialog')
      }
      return says
    }
    const named = async () => {
      const { added } = await savedSession()
      return (added?.record.nodes ?? []).flatMap((n: { action: { changes: { type: string }[] } }) =>
        n.action.changes.filter((c) => c.type === 'nameCard'),
      )
    }
    // Named until the decklist has no more of it to give.
    let last = ''
    for (let i = 0; i < 5; i++) {
      last = pick(/Grass Energy/)
      if (i === 0) expect(last).toMatch(/Named\. It stays face down/)
    }
    expect(last).toMatch(/Not Basic Grass Energy: /)
    const given = await named()
    expect(given.length).toBeGreaterThan(0)
    expect((await savedSession()).added.record.nodes).toHaveLength(imported)

    pickMenuItem('File', 'Change answers')
    fireEvent.click(await screen.findByRole('button', { name: 'Finish' }))
    await finished()
    await waitFor(async () => expect((await savedSession()).anchors).toBeUndefined())
    expect(await named()).toEqual(given)
  })

  it('everything taken back leaves the import as it was', async () => {
    await importFestivalLead()
    await branchAt30()
    press('Play')
    fireEvent.click(undo())
    const session = await savedSession()
    expect(session.added).toBeUndefined()
    expect(session.notes).toEqual([])
  })

  it('a branch is there through a share link', async () => {
    await importFestivalLead()
    const board = await branchAt30()
    const imported = Number((await savedSession()).added.imported)
    // The server: one link, holding what was uploaded.
    let body: ArrayBuffer | null = null
    const cards = fixtureFetch(cardsJson)
    vi.stubGlobal(
      'fetch',
      vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
        const url = String(input)
        if (!url.startsWith('/api/share')) return cards(input as string)
        if (init?.method === 'POST') {
          body = init.body as ArrayBuffer
          return Response.json({ id: 'abcdefghijk', token: 'secret' })
        }
        return new Response(body)
      }),
    )
    pickMenuItem('File', 'Share link…')
    fireEvent.click(within(shareDialog()).getByRole('button', { name: 'Create link' }))
    await within(shareDialog()).findByRole('textbox', { name: 'Link' })
    await waitFor(async () => expect((await allSaved())[0].shares).toHaveLength(1))
    // Another browser: nothing saved. The link opens at the branch.
    forgetSaved()
    cleanup()
    openReplay(`/s/abcdefghijk?at=${imported}`)
    await screen.findByRole('slider', { name: 'Action' }, { timeout: 5000 })
    expect(active()).toHaveAccessibleName(board.replace(/, tap: .*/, ''))
    expect((await savedSession()).added.imported).toBe(imported)
  })
})
