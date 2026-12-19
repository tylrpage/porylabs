// Use a deck from your Replays (docs/replay-viewer.md, "Getting in and out (M6.3)"): the
// import's picker lists only the Saved Replays' decks that fit the pasted log, New game from
// a decklist every one. Real logs and decklists, with the real card data. A file of its own,
// since the card data loads once per file.
import { act, fireEvent, screen, waitFor, within } from '@testing-library/react'
import { beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import { CardDb } from '../cards/db.ts'
import { fixtureFetch } from '../cards/fixture.ts'
import type { CardData } from '../cards/types.ts'
import { parseDecklist } from '../deck/parse.ts'
import { loadSolver, type Solver } from '../game/solver.ts'
import wasmDataUrl from '../game/wasm/porylabs_solver_bg.wasm?inline'
import type { Session } from '../replay/session.ts'
import cardsJson from '../../public/data/cards.json?raw'
import fleadLog from '../../../solver/tests/fixtures/live/flead-nszoro.txt?raw'
import fleadDeck from '../../../solver/tests/fixtures/live/flead-nszoro.deck.txt?raw'
import rayquazaLog from '../../../solver/tests/fixtures/live/alakazam-mrayquaza.txt?raw'
import rayquazaDeck from '../../../solver/tests/fixtures/live/alakazam-mrayquaza.deck.txt?raw'
import { forgetSaved, openReplay, seedSaved } from './replayTestPage.tsx'

// New game from a decklist is off for now (features.ts); these tests keep it working.
vi.mock('../replay/features.ts', () => ({ NEW_FROM_DECKLIST: true }))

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

const imported = (log: string, deck: string): Session => ({
  kind: 'import',
  log,
  deck,
  prizes: [],
  played: [],
  answers: [],
  stage: 'intro',
  at: 0,
})

/** flead-nszoro's deck with one Dipplin short: the log shows three at once. */
const oneDipplinShort = fleadDeck.replace('3 Dipplin PRE 10', '2 Dipplin PRE 10')
/** flead-nszoro's deck without Shaymin, which its log never shows: it still fits. */
const noShaymin = fleadDeck.replace('1 Shaymin DRI 10\n', '')

const day = (d: number) => new Date(2026, 11, d)

/** Four Saved Replays: two of flead-nszoro's decks that fit its log (the newer without
 *  Shaymin), one a Dipplin short, and an Alakazam deck. */
async function seedFour() {
  await seedSaved(imported(fleadLog, fleadDeck), 'Full deck', day(10))
  await seedSaved(imported(fleadLog, oneDipplinShort), 'Dipplin short', day(12))
  await seedSaved(imported(rayquazaLog, rayquazaDeck), 'Alakazam', day(13))
  await seedSaved(imported(fleadLog, noShaymin), 'No Shaymin', day(14))
}

const options = (select: HTMLElement) =>
  within(select)
    .getAllByRole('option')
    .map((o) => o.textContent)

const pick = (select: HTMLElement, name: string) => {
  const option = within(select).getByRole('option', { name }) as HTMLOptionElement
  fireEvent.change(select, { target: { value: option.value } })
}

describe('Import from PTCG Live: Use a deck from your Replays', () => {
  it('lists only the decks that fit the log, most recent first; picking one fills the box', async () => {
    await seedFour()
    openReplay('/replay/new')
    const live = await screen.findByRole('region', { name: 'Import from PTCG Live' })
    // No log yet: nothing to fit.
    expect(
      within(live).queryByRole('combobox', { name: 'Use a deck from your Replays' }),
    ).toBeNull()

    fireEvent.change(within(live).getByLabelText('PTCG Live log'), {
      target: { value: fleadLog },
    })
    const select = await within(live).findByRole('combobox', {
      name: 'Use a deck from your Replays',
    })
    expect(options(select)).toEqual(['Use a deck from your Replays…', 'No Shaymin', 'Full deck'])

    pick(select, 'Full deck')
    const box = within(live).getByLabelText('Your decklist')
    expect(box).toHaveValue(fleadDeck)
    // Still editable.
    fireEvent.change(box, { target: { value: noShaymin } })
    expect(box).toHaveValue(noShaymin)
  })

  it('is hidden when no saved deck fits the log', async () => {
    await seedSaved(imported(fleadLog, fleadDeck), 'Full deck', day(10))
    openReplay('/replay/new')
    const live = await screen.findByRole('region', { name: 'Import from PTCG Live' })
    const paste = (log: string) =>
      fireEvent.change(within(live).getByLabelText('PTCG Live log'), { target: { value: log } })
    const picker = () =>
      within(live).queryByRole('combobox', { name: 'Use a deck from your Replays' })
    // The flead-nszoro deck fits its own log...
    paste(fleadLog)
    await waitFor(() => expect(picker()).not.toBeNull())
    // ...and has none of the Alakazam game's Pokémon.
    paste(rayquazaLog)
    await waitFor(() => expect(picker()).toBeNull())
    await act(async () => {})
    expect(picker()).toBeNull()
  })
})

describe('New game from a decklist: Use a deck from your Replays', () => {
  it('lists every saved deck, most recent first, and nothing fills from the Deck page', async () => {
    localStorage.setItem('porylabs.decklist', fleadDeck)
    await seedFour()
    // A new game's Replay: its deck is the record's, written as PTCG Live writes a list.
    const db = new CardDb(JSON.parse(cardsJson) as CardData)
    const lines = parseDecklist(rayquazaDeck, db).lines
    const record = solver.newGame(
      db,
      lines.map((l) => [l.printId, l.count]),
    )
    await seedSaved(
      { kind: 'replay', replay: { record, notes: [], goals: [] } },
      'Alakazam new game',
      day(15),
    )
    openReplay('/replay/new')
    const zone = await screen.findByRole('region', { name: 'New game from a decklist' })
    const box = within(zone).getByLabelText('Decklist')
    expect(box).toHaveValue('')

    const select = await within(zone).findByRole('combobox', {
      name: 'Use a deck from your Replays',
    })
    // The Alakazam import's deck is the new game's: listed once, under the newer Replay.
    expect(options(select)).toEqual([
      'Use a deck from your Replays…',
      'Alakazam new game',
      'No Shaymin',
      'Dipplin short',
      'Full deck',
    ])

    pick(select, 'Dipplin short')
    expect(box).toHaveValue(oneDipplinShort)
    pick(select, 'Alakazam new game')
    const filled = parseDecklist((box as HTMLTextAreaElement).value, db).lines
    expect(filled.map((l) => [l.printId, l.count]).sort()).toEqual(
      lines.map((l) => [l.printId, l.count]).sort(),
    )
    // Open makes the new game from the box.
    fireEvent.click(within(zone).getByRole('button', { name: 'Open' }))
    expect(await screen.findByRole('slider', { name: 'Action' })).toHaveAttribute('max', '0')
  })

  it('is hidden with no Saved Replays', async () => {
    openReplay('/replay/new')
    const zone = await screen.findByRole('region', { name: 'New game from a decklist' })
    expect(
      within(zone).queryByRole('combobox', { name: 'Use a deck from your Replays' }),
    ).toBeNull()
  })
})
