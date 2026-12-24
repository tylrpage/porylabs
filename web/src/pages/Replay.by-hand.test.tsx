// Changes by hand in the replay view (docs/adding-plays.md): damage counters on any Pokémon in
// play and moving any card, at any position. Tap, change, then the board, the log and the saved Replay.
import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react'
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import { fixtureFetch } from '../cards/fixture.ts'
import { lineThrough } from '../game/replay.ts'
import { loadSolver } from '../game/solver.ts'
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
  savedReplay,
  savedSession,
  shareDialog,
  writeNote,
} from './replayTestPage.tsx'

beforeAll(async () => {
  const bytes = Uint8Array.from(atob(wasmDataUrl.slice(wasmDataUrl.indexOf(',') + 1)), (c) =>
    c.charCodeAt(0),
  )
  await loadSolver(bytes)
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
const undo = () => within(panel()).getByRole('button', { name: 'Undo' })
/** By hand open, with the Damage tool at this amount. */
const damageTool = (amount: string) => {
  press('By hand')
  press('Damage')
  press(amount)
}
const log = () => {
  press('Log')
  return screen.getByRole('dialog', { name: 'Log' })
}
const closeLog = () =>
  fireEvent.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Close' }))

/** The sample Live game just after the opponent's first attack: 10 damage on your Active. */
async function atTheFirstAttack() {
  openReplay()
  await openSample(/PTCG Live game/)
  goTo(20)
  expect(active()).toHaveAccessibleName(/, 10 damage/)
}

describe('damage counters by hand', () => {
  it('in the middle of a game: a tap adds them on a branch, and the game is unchanged', async () => {
    await atTheFirstAttack()
    const before = (await savedReplay()).record
    damageTool('+50')
    fireEvent.click(active())
    expect(active()).toHaveAccessibleName(/, 60 damage/)
    expect(caption()).toMatch(/^By hand 5 damage counters added to /)
    // No close-up opened: the tap was the tool's.
    expect(screen.queryByRole('dialog')).toBeNull()
    // The next tap goes on along the branch, and −10 takes some off.
    press('−10')
    fireEvent.click(active())
    expect(active()).toHaveAccessibleName(/, 50 damage/)
    expect(caption()).toMatch(/^By hand 1 damage counter removed from /)

    const { record } = await savedReplay()
    const n = before.nodes.length
    expect(record.nodes.slice(0, n)).toEqual(before.nodes)
    expect(record.nodes).toHaveLength(n + 2)
    expect(lineThrough(record)).toEqual(lineThrough(before))
    expect(lineThrough(record, n + 1).slice(-3)).toEqual([19, n, n + 1])

    // The log says By hand and what changed, and leads back to the game.
    const entries = within(log())
    expect(
      entries.getByRole('button', { name: /By hand: 5 damage counters added to / }),
    ).toBeInTheDocument()
    fireEvent.click(entries.getByRole('button', { name: /Back to the main line/ }))
    closeLog()
    goTo(20)
    expect(active()).toHaveAccessibleName(/, 10 damage/)
    expect(slider()).toHaveAttribute('max', String(n))
  })

  it('at the end of a game: they extend it', async () => {
    openReplay()
    await openSample(/A Knock Out/)
    const n = (await savedReplay()).record.nodes.length
    fireEvent.keyDown(window, { key: 'End' })
    damageTool('+100')
    fireEvent.click(active('Player 2'))
    expect(active('Player 2')).toHaveAccessibleName(/, 100 damage/)
    expect(position()).toMatch(new RegExp(`^Action ${n + 1} of ${n + 1},`))
    expect(lineThrough((await savedReplay()).record)).toHaveLength(n + 1)
    expect(within(log()).queryByRole('button', { name: /Branch|main line/ })).toBeNull()
  })

  it('never takes off more than there is, and says so when there is none', async () => {
    await atTheFirstAttack()
    const n = (await savedReplay()).record.nodes.length
    damageTool('−50')
    fireEvent.click(active())
    expect(active()).not.toHaveAccessibleName(/\d damage[^ ]/)
    expect(caption()).toMatch(/^By hand 1 damage counter removed from /)
    fireEvent.click(active())
    expect(screen.getByText(/has no damage to take off/)).toBeInTheDocument()
    expect((await savedReplay()).record.nodes).toHaveLength(n + 1)
  })

  it('Undo takes back the last change each time, and an emptied branch goes', async () => {
    await atTheFirstAttack()
    const before = (await savedReplay()).record
    damageTool('+10')
    expect(undo()).toBeDisabled()
    fireEvent.click(active())
    writeNote('What if')
    fireEvent.click(active())
    expect(active()).toHaveAccessibleName(/, 30 damage/)
    fireEvent.click(undo())
    expect(active()).toHaveAccessibleName(/, 20 damage/)
    expect((await savedReplay()).notes).toHaveLength(1)
    fireEvent.click(undo())
    expect(active()).toHaveAccessibleName(/, 10 damage/)
    expect(position()).toMatch(/^Action 20 of/)
    expect(undo()).toBeDisabled()
    const after = await savedReplay()
    expect(after.record).toEqual(before)
    expect(after.notes).toEqual([])
    expect(within(log()).queryByRole('button', { name: /Branch/ })).toBeNull()
  })

  it('Undo is off while the last change is on a line not shown', async () => {
    await atTheFirstAttack()
    damageTool('+10')
    fireEvent.click(active())
    fireEvent.click(within(log()).getByRole('button', { name: /Back to the main line/ }))
    closeLog()
    expect(undo()).toBeDisabled()
  })

  it('Cancel puts the tool down: a tap opens the close-up again', async () => {
    await atTheFirstAttack()
    damageTool('+10')
    press('Cancel')
    fireEvent.click(active())
    expect(screen.getByRole('dialog')).toBeInTheDocument()
    expect(caption()).toMatch(/attacks/)
  })

  it('a branch is there after a reload, and an export and import', async () => {
    await atTheFirstAttack()
    damageTool('+50')
    fireEvent.click(active())
    const { record } = await savedReplay()
    cleanup()
    await reloadReplay()
    await screen.findByRole('slider', { name: 'Action' })
    // Where it was left: on the branch.
    expect(active()).toHaveAccessibleName(/, 60 damage/)

    const file = await exportReplay()
    forgetSaved()
    goHome()
    await screen.findByRole('button', { name: 'Open a file' })
    openFile(file)
    await screen.findByRole('slider', { name: 'Action' })
    expect((await savedReplay()).record).toEqual(record)
    goTo(20)
    fireEvent.click(within(log()).getByRole('button', { name: /Branch/ }))
    closeLog()
    expect(active()).toHaveAccessibleName(/, 60 damage/)
  })
})

describe('moving cards by hand', () => {
  const side = (player = 'You') => within(screen.getByRole('region', { name: player }))
  const bar = () => document.querySelector('.by-hand-bar output')!.textContent
  const tap = (name: RegExp, player = 'You') =>
    fireEvent.click(side(player).getAllByRole('button', { name })[0])
  const list = () => within(screen.getByRole('dialog', { name: /^Move a card|^Cards on it/ }))

  const has = (name: RegExp, player = 'You') =>
    side(player).queryAllByRole('button', { name }).length
  /** The sample game's first attack, with the Move tool picked. Your Active is Rellor, your Bench
   *  one Applin with a Grass Energy; Budew is theirs. */
  async function moving() {
    await atTheFirstAttack()
    press('By hand')
    press('Move')
  }

  it('a card from the hand to a pile, a spot and a Pokémon, each an action of its own', async () => {
    await moving()
    const n = (await savedReplay()).record.nodes.length
    tap(/^Switch/)
    expect(bar()).toBe('By hand Switch: tap where it goes')
    expect(screen.queryByRole('dialog')).toBeNull()
    tap(/^Discard pile/)
    expect(has(/^Discard pile: 2 cards, top: Switch/)).toBe(1)
    expect(has(/^Switch/)).toBe(0)
    expect(caption()).toBe('By hand Switch → discard pile')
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
    expect((await savedReplay()).record.nodes).toHaveLength(n + 5)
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
    expect(has(/^Prizes: 7 cards/)).toBe(1)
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
    expect((await savedReplay()).record.nodes).toHaveLength(record.nodes.length + 1)
  })

  it('Cancel, Escape, another tap or another position puts the card down; Undo takes a move back', async () => {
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
    goTo(19)
    expect(bar()).toBe(pick)
    goTo(20)
    press('Cancel')
    tap(/^Active: Rellor/)
    press('Look')
    expect(screen.getByRole('dialog', { name: 'Rellor' })).toBeInTheDocument()
    closeLog()
    press('Bench')
    expect(has(/^Active: /)).toBe(0)
    expect(has(/^Bench: Rellor, 10 damage/)).toBe(1)
    fireEvent.click(undo())
    expect(active()).toHaveAccessibleName(/^Active: Rellor, 10 damage/)
    expect(position()).toMatch(/^Action 20 of/)
    expect(bar()).toBe(pick)
  })
})

describe('Special Conditions by hand', () => {
  const tools = () => within(panel())
  const pressed = () =>
    tools()
      .getAllByRole('button', { pressed: true })
      .map((b) => b.textContent)

  it('five toggles show and change what the Active has; the three that replace each other do', async () => {
    await atTheFirstAttack()
    const n = (await savedReplay()).record.nodes.length
    press('By hand')
    press('Conditions')
    const bar = () => document.querySelector('.by-hand-bar output')!.textContent
    expect(bar()).toBe('By hand Special Conditions: Budew (Opponent)')
    press('Asleep')
    press('Poisoned')
    expect(active('Opponent')).toHaveAccessibleName(/Asleep, Poisoned/)
    expect(caption()).toBe('By hand Budew is now Poisoned')
    press('Confused')
    expect(pressed()).toEqual(['Conditions', 'Confused', 'Poisoned'])
    expect(active('Opponent')).toHaveAccessibleName(/Confused, Poisoned/)
    press('Paralyzed')
    press('Burned')
    expect(pressed()).toEqual(['Conditions', 'Burned', 'Paralyzed', 'Poisoned'])
    for (const kind of ['Burned', 'Paralyzed', 'Poisoned']) press(kind)
    expect(pressed()).toEqual(['Conditions'])
    expect(caption()).toBe('By hand Budew is no longer Poisoned')
    // Tapping the other Active switches to it.
    fireEvent.click(active())
    expect(bar()).toBe('By hand Special Conditions: Rellor (You)')
    press('Asleep')
    expect(active()).toHaveAccessibleName(/Asleep/)
    expect((await savedReplay()).record.nodes).toHaveLength(n + 9)
    fireEvent.click(undo())
    expect(active()).not.toHaveAccessibleName(/Asleep/)
  })
})

describe('naming an unknown card', () => {
  const side = (player = 'You') => within(screen.getByRole('region', { name: player }))
  const bar = () => document.querySelector('.by-hand-bar output')!.textContent
  const tap = (name: RegExp, player = 'You') =>
    fireEvent.click(side(player).getAllByRole('button', { name })[0])
  const dialog = () => within(screen.getByRole('dialog'))
  /** An unknown card picked up from that pile, and Name it pressed. */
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
    press('By hand')
    press('Move')
    nameOne(/^Hand/, 'Opponent')
    // Until something is typed: their cards known so far.
    expect(dialog().getByRole('button', { name: 'Budew' })).toBeInTheDocument()
    const pick = (typed: string, name: RegExp) => {
      fireEvent.change(dialog().getByRole('searchbox', { name: 'Card name' }), {
        target: { value: typed },
      })
      fireEvent.click(dialog().getAllByRole('button', { name })[0])
      expect(screen.queryByRole('dialog')).toBeNull()
    }
    // Every card of that hand is shown later in this game, and none is this one: it stays held.
    pick('pokegear', /^Pokégear/)
    expect(bar()).toBe('By hand Not Pokégear 3.0: this game shows it to be another card later')
    press('Name it')
    pick('dudun', /^Dudunsparce$/)
    expect(bar()).toBe('By hand Dudunsparce named')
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
    expect(undo()).toBeDisabled()
    goTo(20)
    fireEvent.click(undo())
    expect((await savedReplay()).record).toEqual(before)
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
  /** Your Active's damage by hand at action 30, on a branch with a note. */
  async function branchAt30() {
    goTo(30)
    damageTool('+50')
    fireEvent.click(active())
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
    press('By hand')
    press('Move')
    const prizes = () =>
      within(screen.getByRole('region', { name: 'You' })).getByRole('button', { name: /^Prizes/ })
    const pick = (name: RegExp) => {
      fireEvent.click(prizes())
      const list = within(screen.getByRole('dialog'))
      fireEvent.click(list.getByRole('button', { name: /Unknown/ }))
      press('Name it')
      fireEvent.click(
        within(screen.getByRole('dialog', { name: /decklist/ })).getAllByRole('button', {
          name,
        })[0],
      )
    }
    const said = () => document.querySelector('.by-hand-bar output')!.textContent
    const named = async () => {
      const { added } = await savedSession()
      return (added?.record.nodes ?? []).flatMap((n: { action: { changes: { type: string }[] } }) =>
        n.action.changes.filter((c) => c.type === 'nameCard'),
      )
    }
    // Named until the decklist has no more of it to give.
    let last = ''
    for (let i = 0; i < 5; i++) {
      pick(/Grass Energy/)
      last = said()!
      if (i === 0) expect(last).toMatch(/Grass Energy named. It stays face down/)
    }
    expect(last).toMatch(/^By hand Not Basic Grass Energy: /)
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
