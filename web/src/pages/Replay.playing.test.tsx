// Playing an attack or the end of the turn with the engine, through the page and the real WASM solver
// (docs/adding-plays.md, "Playing"): what is offered, each question, and what the Replay keeps. Expected
// values are the cards' texts' and the rulebook's.
import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react'
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import { fixtureFetch } from '../cards/fixture.ts'
import { lineThrough } from '../game/replay.ts'
import { loadSolver } from '../game/solver.ts'
import wasmDataUrl from '../game/wasm/porylabs_solver_bg.wasm?inline'
import cardsJson from '../../public/data/cards.json?raw'
import {
  exportReplay,
  forgetSaved,
  goHome,
  openFile,
  openReplay,
  openSample,
  pickMenuItem,
  reloadReplay,
  savedReplay,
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
afterEach(() => vi.unstubAllGlobals())

// Abra 50 HP, Teleportation Attack {P} 10: "Switch this Pokémon with 1 of your Benched Pokémon."
// Kadabra 80 HP. Budew 30 HP, Itchy Pollen, no cost, 10: "During your opponent's next turn, they can't play
// any Item cards from their hand." Klefki SSP-128, Stick 'n' Draw: not supported.
// Poké Pad, an Item: "Search your deck for a Pokémon that doesn't have a Rule Box, reveal it, and put it into
// your hand."
const LIST = `Pokémon: 12
4 Abra MEG 54
4 Kadabra MEG 55
4 Klefki SSP 128

Trainer: 4
4 Poké Pad 30C 126

Energy: 44
44 Psychic Energy MEE 5`

const press = (name: string | RegExp) => fireEvent.click(screen.getByRole('button', { name }))
const side = (player: string) => within(screen.getByRole('region', { name: player }))
const tap = (name: RegExp, player = 'You') =>
  fireEvent.click(side(player).getAllByRole('button', { name })[0])
const has = (name: RegExp, player = 'You') => side(player).queryAllByRole('button', { name }).length
const dialog = () => within(screen.getByRole('dialog'))
const pick = (name: RegExp) => fireEvent.click(dialog().getAllByRole('button', { name })[0])
const place = (at: RegExp, name: RegExp, player = 'You') => {
  tap(at, player)
  const search = screen.queryByRole('searchbox', { name: 'Card name' })
  if (search && dialog().queryAllByRole('button', { name }).length === 0)
    fireEvent.change(search, { target: { value: name.source } })
  pick(name)
  if (screen.queryByRole('dialog')) press('Close')
}
const bar = () => document.querySelector('.by-hand-bar output')!.textContent
const panel = () => within(screen.getByRole('region', { name: 'Play' }))
const act = (name: string | RegExp) => fireEvent.click(panel().getByRole('button', { name }))
const slider = () => screen.getByRole('slider', { name: 'Action' })
const position = () => slider().getAttribute('aria-valuetext')
const goTo = (action: number) => fireEvent.change(slider(), { target: { value: String(action) } })
const nodes = async () => (await savedReplay()).record.nodes

/** Your Abra with a {P} and Kadabra Benched, a Poké Pad in hand, against Budew. */
async function aBoard(active = /Abra/, energy = true) {
  openReplay('/replay/new')
  const zone = within(await screen.findByRole('region', { name: 'Set up a board' }))
  fireEvent.change(zone.getByLabelText('Decklist'), { target: { value: LIST } })
  fireEvent.click(zone.getByRole('button', { name: 'Open' }))
  await screen.findByRole('slider', { name: 'Action' })
  place(/^Active Spot, tap/, active)
  if (energy) place(/^Active: /, /Psychic Energy/)
  place(/^Bench, tap/, /Kadabra/)
  place(/^Hand, tap/, /Poké Pad/)
  place(/^Active: /, /Budew/, 'Opponent')
}

const turnSelect = () => screen.getByRole<HTMLSelectElement>('combobox', { name: 'Whose turn' })
const whoseTurn = () => turnSelect().selectedOptions[0].textContent
/** Makes the board one on the opponent's turn. */
const makeItTheirs = () => fireEvent.change(turnSelect(), { target: { value: 'theirs' } })

/** Shares the Replay shown, forgets it, and opens the link. */
async function openFromAShareLink() {
  let body: ArrayBuffer | null = null
  const cards = fixtureFetch(cardsJson)
  const id = 'aBcDeFgHiJ'
  vi.stubGlobal(
    'fetch',
    vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
      const url = String(input)
      if (url === '/api/share') {
        body = init!.body as ArrayBuffer
        return Response.json({ id, token: 'secret' }, { status: 201 })
      }
      if (url === `/api/share/${id}`) return new Response(body)
      return cards(url)
    }),
  )
  pickMenuItem('File', 'Share link…')
  fireEvent.click(within(shareDialog()).getByRole('button', { name: 'Create link' }))
  await within(shareDialog()).findByRole('textbox', { name: 'Link' })
  cleanup()
  forgetSaved()
  openReplay(`/s/${id}`)
  await screen.findByRole('slider', { name: 'Action' })
}

/** The board after you end your turn and they use Itchy Pollen, at your next turn. */
async function afterItchyPollen() {
  await aBoard()
  press('Play')
  act('End turn')
  tap(/^Active: Budew/, 'Opponent')
  act('Itchy Pollen')
  pick(/Psychic Energy/)
}

describe('playing on a set-up board', () => {
  it('your Active Pokémon shows its attacks, and the opponent’s none on your turn', async () => {
    await aBoard()
    press('Play')
    expect(bar()).toBe('Play Tap your Active Pokémon to attack, or end the turn')
    tap(/^Active: Budew/, 'Opponent')
    expect(panel().queryByRole('button', { name: 'Itchy Pollen' })).toBeNull()
    expect(bar()).toBe('Play It’s your turn')
    tap(/^Bench: Kadabra/)
    expect(bar()).toBe('Play Only the Active Pokémon attacks')
    tap(/^Active: Abra/)
    expect(panel().getByRole('button', { name: 'Teleportation Attack' })).toBeEnabled()
  })

  it('an attack asks for a card on the table, and Cancel leaves the record as it was', async () => {
    await aBoard()
    press('Play')
    tap(/^Active: Abra/)
    act('Teleportation Attack')
    expect(bar()).toBe('Play You: pick a Benched Pokémon')
    expect(panel().getByRole('button', { name: 'End turn' })).toBeDisabled()
    press('Cancel')
    expect(await nodes()).toHaveLength(1)
    tap(/^Active: Abra/)
    act('Teleportation Attack')
    tap(/^Bench: Kadabra/)
    // The turn ended, and the opponent's started with a card nobody has named.
    expect(has(/^Active: Kadabra/)).toBe(1)
    expect(has(/^Active: Budew, 10 damage/, 'Opponent')).toBe(1)
    expect(has(/^Hand: 1 card \(1 unknown card\)/, 'Opponent')).toBe(1)
    expect((await nodes()).map((n) => n.action.type)).toEqual([
      'setUp',
      'attack',
      'endTurn',
      'startTurn',
    ])
    expect(bar()).toBe('Play Tap Opponent’s Active Pokémon to attack, or end the turn')
    // The caption and the log say in words that it was played here.
    expect(document.querySelector('.caption')!.textContent).toMatch(/Play Opponent|: Play /)
    press('Log')
    expect(
      dialog().getByRole('button', { name: /You: Play: .*Teleportation Attack/ }),
    ).toBeVisible()
    press('Close')
  })

  it('the opponent attacks on their turn, and your draw is named from the cards you haven’t seen', async () => {
    await aBoard()
    press('Play')
    act('End turn')
    tap(/^Active: Abra/)
    expect(bar()).toBe('Play It’s Opponent’s turn')
    tap(/^Active: Budew/, 'Opponent')
    act('Itchy Pollen')
    expect(screen.getByRole('dialog', { name: 'You drew: which card?' })).toBeInTheDocument()
    // 4 less the one in your hand.
    expect(dialog().getByRole('button', { name: /^3 × Poké Pad/ })).toBeInTheDocument()
    // Closed without picking, the panel opens it again.
    press('Close')
    act('Pick from the list')
    pick(/Psychic Energy/)
    expect(has(/^Active: Abra, 10 damage/)).toBe(1)
    expect(has(/^Basic Psychic Energy/)).toBe(1)
    expect(position()).toMatch(/Your turn/)
  })

  it('Undo takes the whole play back, with the notes on it', async () => {
    await aBoard()
    const before = await nodes()
    press('Play')
    act('End turn')
    writeNote('Their turn')
    act('Undo')
    expect(await nodes()).toEqual(before)
    expect((await savedReplay()).notes).toEqual([])
    expect(panel().getByRole('button', { name: 'Undo' })).toBeDisabled()
  })

  it('stays after a reload, in an exported file, and is undone there too', async () => {
    await afterItchyPollen()
    const kept = await nodes()
    expect(kept.filter((n) => n.startsPlay)).toHaveLength(2)
    cleanup()
    await reloadReplay()
    await screen.findByRole('slider', { name: 'Action' })
    expect(has(/^Active: Abra, 10 damage/)).toBe(1)
    const file = await exportReplay()
    goHome()
    await screen.findByRole('heading', { name: 'Your Replays' })
    openFile(file)
    await screen.findByRole('slider', { name: 'Action' })
    expect(await nodes()).toEqual(kept)
    fireEvent.keyDown(window, { key: 'End' })
    if (!screen.queryByRole('region', { name: 'Play' })) press('Play')
    act('Undo')
    expect(await nodes()).toHaveLength(kept.length - 3)
  })

  it('opens from a share link', async () => {
    await afterItchyPollen()
    const { record } = await savedReplay()
    await openFromAShareLink()
    fireEvent.keyDown(window, { key: 'End' })
    expect(has(/^Active: Abra, 10 damage/)).toBe(1)
    expect((await savedReplay()).record).toEqual(record)
  })

  it('an attack whose text isn’t supported says so, and Set up from here starts a board', async () => {
    await aBoard(/Klefki/)
    press('Play')
    act('End turn')
    act('End turn')
    pick(/Psychic Energy/)
    tap(/^Active: Klefki/)
    expect(panel().getByRole('button', { name: /Stick/ })).toBeDisabled()
    expect(panel().getByText(/Stick.*: its text isn’t supported yet/)).toBeInTheDocument()
    act('Set up from here')
    expect(screen.getByRole('region', { name: 'By hand' })).toBeInTheDocument()
    expect((await nodes()).at(-1)!.action.type).toBe('setUp')
  })

  it('an attack without its Energy can’t be picked and says why', async () => {
    await aBoard(/Abra/, false)
    press('Play')
    tap(/^Active: Abra/)
    expect(panel().getByRole('button', { name: 'Teleportation Attack' })).toBeDisabled()
    expect(panel().getByText('Teleportation Attack: not enough Energy')).toBeInTheDocument()
  })

  it('a board with no Pokémon of yours says what it needs', async () => {
    openReplay('/replay/new')
    const zone = within(await screen.findByRole('region', { name: 'Set up a board' }))
    fireEvent.change(zone.getByLabelText('Decklist'), { target: { value: LIST } })
    fireEvent.click(zone.getByRole('button', { name: 'Open' }))
    await screen.findByRole('slider', { name: 'Action' })
    press('Play')
    expect(bar()).toBe('Play You need a Pokémon in play first')
    expect(panel().getByRole('button', { name: 'End turn' })).toBeDisabled()
  })
})

/** The odds of a Kadabra in hand this turn. */
async function kadabraOdds() {
  press('Calculate')
  const sheet = within(screen.getByRole('dialog', { name: 'Calculate' }))
  const select = await sheet.findByRole('combobox', { name: 'Card or group' })
  const option = within(select).getByRole<HTMLOptionElement>('option', { name: /^Kadabra/ })
  fireEvent.change(select, { target: { value: option.value } })
  fireEvent.click(sheet.getByRole('button', { name: 'Find odds' }))
  const found = await sheet.findByText(/^>?\d+(\.\d+)?%$/, {}, { timeout: 20_000 })
  const odds = found.textContent
  press('Close')
  return odds
}

describe('Calculate after a play', () => {
  it('counts on what the opponent’s attack stops: no Item after Itchy Pollen', async () => {
    await afterItchyPollen()
    expect(await kadabraOdds()).toBe('0%')
  })

  it('and on the Item when they only ended their turn', async () => {
    await aBoard()
    press('Play')
    act('End turn')
    act('End turn')
    pick(/Psychic Energy/)
    // 3 Kadabra are left: Poké Pad misses only with all 3 in the prizes.
    expect(await kadabraOdds()).toBe('>99%')
  })
})

describe('a board on the opponent’s turn', () => {
  const said = () => {
    press('Calculate')
    const text = screen.getByRole('dialog', { name: 'Calculate' }).textContent
    press('Close')
    return text
  }

  it('starts as yours; theirs hides what the plays will say, and it can change until something is played', async () => {
    await aBoard()
    const dropdowns = () =>
      ['Supporter already played', 'Knocked Out last turn'].filter((name) =>
        screen.queryByRole('combobox', { name }),
      )
    expect(whoseTurn()).toBe('Your turn')
    expect(dropdowns()).toHaveLength(2)
    const before = await nodes()
    // What was said of your turn goes with it.
    fireEvent.change(screen.getByRole('combobox', { name: 'Supporter already played' }), {
      target: { value: 'yes' },
    })
    makeItTheirs()
    expect(dropdowns()).toEqual([])
    expect(position()).toMatch(/Opponent's turn 2/)
    expect(screen.queryByRole('checkbox', { name: 'This is my first turn' })).toBeNull()
    // Going first they can't attack (the rulebook).
    fireEvent.click(screen.getByRole('checkbox', { name: 'This is their first turn' }))
    fireEvent.change(screen.getByRole('combobox', { name: 'Going' }), {
      target: { value: 'first' },
    })
    expect(position()).toMatch(/Opponent's turn 1/)
    press('Play')
    tap(/^Active: Budew/, 'Opponent')
    expect(panel().getByRole('button', { name: 'Itchy Pollen' })).toBeDisabled()
    press('By hand')
    fireEvent.click(screen.getByRole('checkbox', { name: 'This is their first turn' }))
    // Cards are still placed, and it stays theirs.
    place(/^Bench: Kadabra/, /Psychic Energy/)
    expect(whoseTurn()).toBe('Opponent’s turn')
    press('Play')
    act('End turn')
    pick(/Psychic Energy/)
    press('By hand')
    expect(turnSelect()).toBeDisabled()
    press('Undo')
    fireEvent.change(turnSelect(), { target: { value: 'yours' } })
    expect(dropdowns()).toHaveLength(2)
    expect((await nodes())[0].action).toMatchObject({ type: 'setUp' })
    expect((await nodes())[0].action).not.toHaveProperty('facts')
    expect(before[0].action).not.toHaveProperty('facts')
  })

  it('Calculate is off until your turn starts, then counts on what their attack stops', async () => {
    await aBoard()
    makeItTheirs()
    expect(said()).toMatch(/Calculate works on your turns\. Use Play for the opponent’s attack/)
    press('Play')
    tap(/^Active: Budew/, 'Opponent')
    act('Itchy Pollen')
    expect(screen.getByRole('dialog', { name: 'You drew: which card?' })).toBeInTheDocument()
    pick(/Psychic Energy/)
    expect(position()).toMatch(/Your turn 2/)
    expect(await kadabraOdds()).toBe('0%')
    expect(said()).not.toContain('Itchy Pollen')
    // Back on theirs it is off again, with the way to yours.
    goTo(1)
    expect(said()).toMatch(/Calculate works on your turns\.Go to your turn 2/)
  })

  it('a Knock Out by their attack is asked through to your turn', async () => {
    await aBoard()
    makeItTheirs()
    // Abra has 50 HP: 40 damage, and Itchy Pollen's 10.
    press('Damage')
    for (let i = 0; i < 4; i++) tap(/^Active: Abra/)
    press('Play')
    tap(/^Active: Budew/, 'Opponent')
    act('Itchy Pollen')
    // Kadabra, your only other Pokémon, comes up.
    if (screen.queryByRole('dialog') === null) tap(/^Bench: Kadabra/)
    pick(/Psychic Energy/)
    expect(has(/^Active: Kadabra/)).toBe(1)
    expect(has(/^Discard.*2 cards/)).toBe(1)
    expect((await nodes()).map((n) => n.action.type)).toContain('knockOut')
  })

  it('with no decklist, your draw can be a blank card or one typed into the deck', async () => {
    openReplay('/replay/new')
    const zone = within(await screen.findByRole('region', { name: 'Set up a board' }))
    fireEvent.click(zone.getByRole('button', { name: 'Open' }))
    await screen.findByRole('slider', { name: 'Action' })
    place(/^Active Spot, tap/, /Abra/)
    place(/^Active: /, /Budew/, 'Opponent')
    makeItTheirs()
    press('Play')
    act('End turn')
    pick(/blank card/i)
    expect(position()).toMatch(/Your turn 2/)
    expect(has(/^Blank card/i)).toBe(1)
  })

  it('stays after a reload, in an exported file and from a share link', async () => {
    await aBoard()
    makeItTheirs()
    fireEvent.click(screen.getByRole('checkbox', { name: 'This is their first turn' }))
    const { record } = await savedReplay()
    const expectIt = async (how: string) => {
      expect(whoseTurn(), how).toBe('Opponent’s turn')
      expect(screen.getByRole('checkbox', { name: 'This is their first turn' }), how).toBeChecked()
      expect(position(), how).toMatch(/Opponent's turn 1/)
      expect((await savedReplay()).record, how).toEqual(record)
    }
    cleanup()
    await reloadReplay()
    await screen.findByRole('slider', { name: 'Action' })
    await expectIt('reloaded')
    const file = await exportReplay()
    forgetSaved()
    goHome()
    await screen.findByRole('button', { name: 'Open a file' })
    openFile(file)
    await screen.findByRole('slider', { name: 'Action' })
    await expectIt('from a file')
    await openFromAShareLink()
    await expectIt('from a share link')
  })
})

describe('playing on a game', () => {
  it('a Knock Out asks for the Prize cards and the new Active, and Undo takes it all back', async () => {
    openReplay()
    await openSample(/A Knock Out/)
    const before = await nodes()
    // Just before Mega Brave: "Your opponent's Ceruledge ex was Knocked Out", 2 Prize cards, Moltres.
    goTo(20)
    press('Play')
    tap(/^Active: Mega Lucario ex/, 'Player 1')
    act('Mega Brave')
    expect(screen.getByRole('dialog', { name: 'Player 1 took: Prize card 1 of 2?' })).toBeVisible()
    pick(/Hariyama/)
    pick(/Riolu/)
    expect(bar()).toBe('Play Player 2: pick the new Active Pokémon')
    act('Moltres')
    expect(dialog().getByText(/drew: which card/)).toBeInTheDocument()
    pick(/Fire Energy/)
    expect(has(/^Active: Moltres/, 'Player 2')).toBe(1)
    expect(has(/^Prizes: 4 cards/, 'Player 1')).toBe(1)
    const after = await nodes()
    const types = after.slice(before.length).map((n) => n.action.type)
    expect(types).toEqual(['attack', 'knockOut', 'takePrizes', 'promote', 'endTurn', 'startTurn'])
    act('Undo')
    expect(await nodes()).toEqual(before)
    expect(position()).toMatch(/^Action 20 of /)
  })

  it('from the middle of a game, the end of the turn starts a branch and the game is unchanged', async () => {
    openReplay()
    await openSample(/PTCG Live game/)
    goTo(18)
    const before = (await savedReplay()).record
    press('Play')
    if (panel().queryByRole('button', { name: 'End turn' })) act('End turn')
    if (screen.queryByRole('dialog')) fireEvent.click(dialog().getAllByRole('button')[1])
    await waitFor(async () => expect((await nodes()).length).toBeGreaterThan(before.nodes.length))
    const { record } = await savedReplay()
    expect(record.nodes.slice(0, before.nodes.length)).toEqual(before.nodes)
    expect(lineThrough(record)).toEqual(lineThrough(before))
  })

  it('an all-seeing game seen as one player is played on under Both players', async () => {
    openReplay()
    await openSample(/A Knock Out/)
    press('Play')
    pickMenuItem('View', 'Player 1')
    expect(bar()).toMatch(/Both players first/)
  })
})
