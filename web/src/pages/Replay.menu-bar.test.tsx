// The menu bar over an open Replay (docs/replay-viewer.md, "The menu bar (M6.3)"): it replaces
// the site header on /replay/<id>; File holds New | Export, Share link… | Rename, Change answers,
// Delete | Exit; View (all-seeing records only) holds Viewpoint; the ☰ holds the nav and the theme
// picker; the menus work by keyboard.
import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import { fixtureFetch } from '../cards/fixture.ts'
import { loadSolver } from '../game/solver.ts'
import wasmDataUrl from '../game/wasm/porylabs_solver_bg.wasm?inline'
import tinyDeck from '../../../solver/tests/fixtures/solver-tiny-deck.json?raw'
import liveGame from '../../../solver/tests/fixtures/ptcgl-game.json?raw'
import alakazamDeck from '../../../solver/tests/fixtures/live/alakazam-mabomasnow.deck.txt?raw'
import fleadLog from '../../../solver/tests/fixtures/live/flead-nszoro.txt?raw'
import fleadDeck from '../../../solver/tests/fixtures/live/flead-nszoro.deck.txt?raw'
import cardsJson from '../../public/data/cards.json?raw'
import {
  forgetSaved,
  goBack,
  openMenu,
  openReplay,
  pickMenuItem,
  seedImport,
  seedReplay,
} from './replayTestPage.tsx'

// New game from a decklist is off for now (features.ts); these tests keep it working.
vi.mock('../replay/features.ts', () => ({ NEW_FROM_DECKLIST: true }))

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

const opened = () => screen.findByRole('slider', { name: 'Action' })
/** The Replay's name in the bar (a button that renames it). */
const title = () => screen.getByRole('button', { name: / - / })
/** Your Replays' rows, once the list is shown in place of the Replay. */
const rows = async () => {
  await waitFor(() => expect(document.querySelector('.replay-rows')).not.toBeNull())
  return within(document.querySelector<HTMLElement>('.replay-rows')!).getAllByRole('listitem')
}

/** An all-seeing record (the solver's tiny-deck game). */
const allSeeing = () => seedReplay({ record: JSON.parse(tinyDeck) })
/** A player's record (a PTCG Live game). */
const playersRecord = () => seedReplay({ record: JSON.parse(liveGame) })

describe('The menu bar', () => {
  it('replaces the site header and the toolbar on an open Replay', async () => {
    allSeeing()
    openReplay()
    await opened()
    const bar = screen.getByRole('banner')
    expect(bar).toHaveClass('menu-bar')
    expect(within(bar).getByRole('link', { name: 'porylabs' })).toHaveAttribute('href', '/')
    expect(within(bar).getByText(/^Replay - /)).toBeInTheDocument()
    expect(within(bar).getByRole('button', { name: 'File' })).toBeInTheDocument()
    // The nav and the theme only under the ☰; no stand-in link, no Copy Replay button.
    expect(screen.queryByRole('navigation', { name: 'Main' })).toBeNull()
    expect(screen.queryByRole('combobox', { name: 'Theme' })).toBeNull()
    expect(screen.queryByRole('link', { name: 'Your Replays' })).toBeNull()
    expect(screen.queryByRole('button', { name: 'Copy Replay' })).toBeNull()
    // The board keeps the whole window.
    expect(document.querySelector('.shell')).toHaveClass('wide')
  })

  it('keeps the site header where no Replay is open', async () => {
    openReplay('/')
    expect(await screen.findByRole('navigation', { name: 'Main' })).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'File' })).toBeNull()
  })

  it('opens the ☰ on the nav and the theme toggle; Escape closes it back to the ☰', async () => {
    allSeeing()
    openReplay()
    await opened()
    const burger = screen.getByRole('button', { name: 'Site menu' })
    expect(burger).toHaveAttribute('aria-expanded', 'false')
    fireEvent.click(burger)
    expect(burger).toHaveAttribute('aria-expanded', 'true')
    const nav = screen.getByRole('navigation', { name: 'Main' })
    expect(within(nav).getByRole('link', { name: 'About' })).toBeInTheDocument()
    expect(screen.getByRole('switch', { name: 'Dark theme' })).toBeInTheDocument()
    expect(
      within(burger.parentElement!).getByRole('link', { name: 'Join our Discord' }),
    ).toHaveAttribute('href', 'https://discord.gg/rW6bq4uwzd')
    expect(within(nav).getByRole('link', { name: 'Replays' })).toHaveFocus()
    fireEvent.keyDown(document.activeElement!, { key: 'Escape' })
    expect(screen.queryByRole('navigation', { name: 'Main' })).toBeNull()
    expect(burger).toHaveFocus()
  })

  it('goes home from the logo', async () => {
    allSeeing()
    openReplay()
    await opened()
    fireEvent.click(screen.getByRole('link', { name: 'porylabs' }))
    expect(await rows()).toHaveLength(1)
  })

  describe('File', () => {
    it('holds New | Export, Share link… | Rename, Delete | Exit, in groups; Change answers only on an import', async () => {
      allSeeing()
      openReplay()
      await opened()
      const menu = openMenu('File')
      const entries = [...menu.querySelectorAll('[role=menuitem], hr')].map((i) =>
        i.tagName === 'HR' ? '|' : i.textContent,
      )
      expect(entries).toEqual([
        'New…',
        '|',
        'Export',
        'Share link…',
        '|',
        'Rename',
        'Delete…',
        '|',
        'Exit',
      ])
      expect(entries).not.toContain('Copy Replay')
    })

    it('Exit goes to the list, the Replay still in it', async () => {
      allSeeing()
      playersRecord()
      openReplay()
      await opened()
      pickMenuItem('File', 'Exit')
      expect(await rows()).toHaveLength(2)
      expect(screen.queryByRole('slider', { name: 'Action' })).toBeNull()
    })

    it('New opens the New dialog; what opens there is a new Replay, and the open one stays listed', async () => {
      allSeeing()
      openReplay()
      await opened()
      const old = title().textContent
      pickMenuItem('File', 'New…')
      const dialog = await screen.findByRole('dialog', { name: 'New' })
      expect(
        await within(dialog).findByRole('region', { name: 'Import from PTCG Live' }),
      ).toBeVisible()
      expect(within(dialog).getByRole('region', { name: 'New game from a decklist' })).toBeVisible()
      expect(within(dialog).getByRole('region', { name: 'Set up a board' })).toBeVisible()
      expect(within(dialog).getAllByRole('region')).toHaveLength(3)
      const zone = within(dialog).getByRole('region', { name: 'New game from a decklist' })
      fireEvent.change(within(zone).getByRole('textbox', { name: 'Decklist' }), {
        target: { value: alakazamDeck },
      })
      fireEvent.click(within(zone).getByRole('button', { name: 'Open' }))
      // The new Replay, at its own address: Back returns to the one that was open.
      await waitFor(() => expect(title().textContent).not.toBe(old))
      goBack()
      await waitFor(() => expect(title().textContent).toBe(old))
      fireEvent.click(screen.getByRole('link', { name: 'porylabs' }))
      expect(await rows()).toHaveLength(2)
    })

    it('Rename edits the name in place: Enter saves, Escape cancels, empty keeps it', async () => {
      allSeeing()
      openReplay()
      await opened()
      const old = title().textContent!
      pickMenuItem('File', 'Rename')
      let field = screen.getByRole('textbox', { name: 'Replay name' })
      expect(field).toHaveFocus()
      fireEvent.change(field, { target: { value: 'Not this' } })
      fireEvent.keyDown(field, { key: 'Escape' })
      expect(title()).toHaveTextContent(old)

      // A click on the name edits it too.
      fireEvent.click(title())
      field = screen.getByRole('textbox', { name: 'Replay name' })
      fireEvent.change(field, { target: { value: '   ' } })
      fireEvent.keyDown(field, { key: 'Enter' })
      expect(title()).toHaveTextContent(old)

      fireEvent.click(title())
      field = screen.getByRole('textbox', { name: 'Replay name' })
      fireEvent.change(field, { target: { value: 'My opening - test' } })
      fireEvent.keyDown(field, { key: 'Enter' })
      expect(title()).toHaveTextContent('My opening - test')
      fireEvent.click(screen.getByRole('link', { name: 'porylabs' }))
      const [row] = await rows()
      expect(within(row).getByRole('link')).toHaveTextContent('My opening - test')
    })

    it('Delete asks first; Cancel keeps the Replay, Delete goes to the list without it', async () => {
      allSeeing()
      playersRecord()
      openReplay()
      await opened()
      pickMenuItem('File', 'Delete…')
      let ask = screen.getByRole('dialog', { name: 'Delete this Replay?' })
      fireEvent.click(within(ask).getByRole('button', { name: 'Cancel' }))
      expect(screen.queryByRole('dialog')).toBeNull()

      pickMenuItem('File', 'Delete…')
      ask = screen.getByRole('dialog', { name: 'Delete this Replay?' })
      fireEvent.click(within(ask).getByRole('button', { name: 'Delete' }))
      expect(await rows()).toHaveLength(1)
      expect(screen.queryByRole('slider', { name: 'Action' })).toBeNull()
    })
  })

  describe('View', () => {
    it('holds Viewpoint on an all-seeing record', async () => {
      allSeeing()
      openReplay()
      await opened()
      expect(screen.getByRole('region', { name: 'Player 1' })).toBeInTheDocument()
      pickMenuItem('View', 'Player 2')
      expect(screen.getByRole('region', { name: 'You' })).toBeInTheDocument()
      const view = openMenu('View')
      expect(within(view).getByRole('menuitemradio', { name: /Player 2/ })).toHaveAttribute(
        'aria-checked',
        'true',
      )
    })

    it("isn't there on a player's record", async () => {
      playersRecord()
      openReplay()
      await opened()
      expect(screen.getByRole('button', { name: 'File' })).toBeInTheDocument()
      expect(screen.queryByRole('button', { name: 'View' })).toBeNull()
    })
  })

  it('opens and closes its menus by keyboard', async () => {
    allSeeing()
    openReplay()
    await opened()
    const file = screen.getByRole('button', { name: 'File' })
    expect(file).toHaveAttribute('aria-haspopup', 'menu')
    // The board's keys (the arrows, Home, End) don't move it while a menu has them.
    const slider = screen.getByRole('slider', { name: 'Action' })
    const at = slider.getAttribute('value')

    // Down opens on the first item; the arrows, Home and End move, wrapping round.
    fireEvent.keyDown(file, { key: 'ArrowDown' })
    const menu = screen.getByRole('menu', { name: 'File' })
    expect(file).toHaveAttribute('aria-expanded', 'true')
    const items = within(menu).getAllByRole('menuitem')
    expect(items[0]).toHaveFocus()
    fireEvent.keyDown(items[0], { key: 'ArrowDown' })
    expect(items[1]).toHaveFocus()
    fireEvent.keyDown(items[1], { key: 'End' })
    expect(items[items.length - 1]).toHaveFocus()
    fireEvent.keyDown(items[items.length - 1], { key: 'ArrowDown' })
    expect(items[0]).toHaveFocus()
    fireEvent.keyDown(items[0], { key: 'ArrowUp' })
    expect(items[items.length - 1]).toHaveFocus()
    fireEvent.keyDown(items[items.length - 1], { key: 'Home' })
    expect(items[0]).toHaveFocus()

    // Escape closes it back to its button.
    fireEvent.keyDown(items[0], { key: 'Escape' })
    expect(screen.queryByRole('menu')).toBeNull()
    expect(file).toHaveFocus()
    expect(file).toHaveAttribute('aria-expanded', 'false')
    expect(slider.getAttribute('value')).toBe(at)

    // Up opens on the last item.
    fireEvent.keyDown(file, { key: 'ArrowUp' })
    const again = within(screen.getByRole('menu', { name: 'File' })).getAllByRole('menuitem')
    expect(again[again.length - 1]).toHaveFocus()
    // Tab closes it.
    fireEvent.keyDown(again[again.length - 1], { key: 'Tab' })
    expect(screen.queryByRole('menu')).toBeNull()
  })

  it("shows during an import's questions, with Report", async () => {
    seedImport({
      kind: 'import',
      log: fleadLog,
      deck: fleadDeck,
      prizes: [],
      played: [],
      answers: [],
      stage: 'prizes',
      at: 0,
    })
    openReplay()
    const banner = await screen.findByRole('region', { name: 'Import question' })
    expect(within(banner).queryByRole('button', { name: 'Report a problem' })).toBeNull()
    expect(screen.getByRole('link', { name: 'porylabs' })).toBeInTheDocument()
    // No Change answers while answering; Export and Share link, of the import as it stands.
    const items = within(openMenu('File'))
      .getAllByRole('menuitem')
      .map((i) => i.textContent)
    expect(items).not.toContain('Change answers')
    expect(items).toContain('Export')
    expect(items).toContain('Share link…')
    fireEvent.keyDown(screen.getByRole('menu', { name: 'File' }), { key: 'Escape' })
    fireEvent.click(screen.getByRole('button', { name: 'Report' }))
    expect(
      screen.getByRole('dialog', { name: 'Report a problem or share feedback' }),
    ).toBeInTheDocument()
  })

  it('opens the same New dialog from the list', async () => {
    allSeeing()
    openReplay('/')
    fireEvent.click(await screen.findByRole('button', { name: 'New' }))
    const dialog = await screen.findByRole('dialog', { name: 'New' })
    expect(
      await within(dialog).findByRole('region', { name: 'Import from PTCG Live' }),
    ).toBeVisible()
    expect(within(dialog).getByRole('region', { name: 'New game from a decklist' })).toBeVisible()
    const zone = within(dialog).getByRole('region', { name: 'New game from a decklist' })
    fireEvent.change(within(zone).getByRole('textbox', { name: 'Decklist' }), {
      target: { value: alakazamDeck },
    })
    fireEvent.click(within(zone).getByRole('button', { name: 'Open' }))
    await opened()
    goBack()
    expect(await rows()).toHaveLength(2)
  })
})
