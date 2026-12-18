import { act, cleanup, fireEvent, screen, within } from '@testing-library/react'
import { beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import { fixtureFetch } from '../cards/fixture.ts'
import { lineThrough } from '../game/replay.ts'
import { loadSolver } from '../game/solver.ts'
import wasmDataUrl from '../game/wasm/porytools_solver_bg.wasm?inline'
import {
  dropFile,
  exportStudy,
  forgetSaved,
  goHome,
  noteBar,
  noteBox,
  noteStrip,
  openFile,
  openMenu,
  openReplay,
  openSample,
  pickMenuItem,
  reloadReplay,
  savedSession,
  savedStudy,
  writeNote,
} from './replayTestPage.tsx'

// The page loads the solver without bytes; loading it here first makes that a cache hit.
beforeAll(async () => {
  const bytes = Uint8Array.from(atob(wasmDataUrl.slice(wasmDataUrl.indexOf(',') + 1)), (c) =>
    c.charCodeAt(0),
  )
  await loadSolver(bytes)
})

beforeEach(() => {
  forgetSaved()
  vi.stubGlobal('fetch', vi.fn(fixtureFetch()))
})

const renderReplay = () => openReplay()

const caption = () => document.querySelector('.caption')!.textContent

describe('replay page', () => {
  it('plays an engine record with a Knock Out', async () => {
    renderReplay()
    await openSample(/A Knock Out/)
    await screen.findByRole('slider', { name: 'Action' })
    fireEvent.keyDown(window, { key: 'End' })
    const last: string[] = []
    for (let i = 0; i < 4; i++) {
      last.unshift(caption() ?? '')
      fireEvent.keyDown(window, { key: 'ArrowLeft' })
    }
    expect(last[0]).toMatch(/is Knocked Out/)
    expect(last[1]).toMatch(/Take 2 Prize cards/)
    expect(last[2]).toMatch(/Promote .* to the Active Spot/)
    expect(last[3]).toMatch(/End turn/)
  })

  it('steps through the sample game', async () => {
    renderReplay()
    await openSample(/PTCG Live game/)
    const slider = await screen.findByRole('slider', { name: 'Action' })
    expect(caption()).toMatch(/Start of the game/)
    const last = Number(slider.getAttribute('max'))
    expect(last).toBeGreaterThan(40)

    fireEvent.click(screen.getByRole('button', { name: 'Next action' }))
    expect(caption()).toMatch(/coin flip/)
    expect(slider).toHaveAttribute('aria-valuetext', expect.stringMatching(/^Action 1 of/))

    // Keys step and jump turns.
    fireEvent.keyDown(window, { key: 'End' })
    expect(caption()).toMatch(/Game over: Opponent wins/)
    const you = screen.getByRole('region', { name: 'You' })
    expect(within(you).getByRole('button', { name: 'Prizes: 6 cards' })).toBeInTheDocument()
    fireEvent.keyDown(window, { key: 'Home' })
    fireEvent.keyDown(window, { key: 'ArrowRight', shiftKey: true })
    expect(slider).toHaveAttribute('aria-valuetext', expect.stringMatching(/Your turn 1$/))
  })

  it('draws the board: Pokémon with damage and Energy, piles, a revealed card', async () => {
    renderReplay()
    await openSample(/PTCG Live game/)
    const slider = await screen.findByRole('slider', { name: 'Action' })
    // Just after the opponent's first attack (action 20 of the Live sample).
    fireEvent.change(slider, { target: { value: '20' } })
    expect(caption()).toMatch(/attacks/)
    const you = screen.getByRole('region', { name: 'You' })
    expect(
      within(you).getByRole('button', { name: /^Active: .*10 damage.*changed by this action/ }),
    ).toBeInTheDocument()
    const opponent = screen.getByRole('region', { name: 'Opponent' })
    expect(
      within(opponent).getByRole('button', { name: 'Bench: ASC 158, MEE 2' }),
    ).toBeInTheDocument()
    expect(
      within(opponent).getByRole('button', { name: /^Discard pile: 2 cards/ }),
    ).toBeInTheDocument()

    // Tapping a pile lists its cards; a card there opens a close-up on top.
    fireEvent.click(within(opponent).getByRole('button', { name: /^Discard pile/ }))
    const list = screen.getByRole('dialog', { name: 'Discard pile (2)' })
    fireEvent.click(within(list).getByRole('button', { name: 'ASC 184' }))
    expect(screen.getByRole('dialog', { name: 'ASC 184' })).toBeInTheDocument()
    fireEvent.click(within(list).getByRole('button', { name: 'Close' }))
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()

    // Revealing the starters highlights them on the board, with no strip of them in the
    // caption.
    fireEvent.change(slider, { target: { value: '9' } })
    expect(caption()).toMatch(/Reveal starting Pokémon/)
    expect(screen.queryByRole('list', { name: 'Looked at or revealed' })).not.toBeInTheDocument()
    expect(
      within(opponent).getByRole('button', { name: /^Active: ASC 16.*changed by this action/ }),
    ).toBeInTheDocument()

    // The opponent's hand strip opens the list.
    fireEvent.click(within(opponent).getByRole('button', { name: /^Hand: \d+ cards/ }))
    expect(screen.getByRole('dialog', { name: /^Hand \(\d+\)$/ })).toBeInTheDocument()
  })

  it('switches to a branch and shows an all-seeing record as one player', async () => {
    renderReplay()
    await openSample(/Solver turn 1/)
    fireEvent.click(await screen.findByRole('button', { name: 'Log' }))
    const log = screen.getByRole('dialog', { name: 'Log' })
    fireEvent.click(within(log).getByRole('button', { name: /Lillie/ }))
    expect(within(log).getByRole('button', { name: /Back to the main line/ })).toBeInTheDocument()

    expect(screen.getByRole('region', { name: 'Player 1' })).toBeInTheDocument()
    pickMenuItem('View', 'Player 2')
    expect(screen.getByRole('region', { name: 'You' })).toBeInTheDocument()
  })

  it('shows an all-seeing record as Both players: hands face up, each side as its owner knew it', async () => {
    renderReplay()
    await openSample(/Solver turn 1/)
    const slider = await screen.findByRole('slider', { name: 'Action' })
    const view = openMenu('View')
    expect(
      within(view)
        .getAllByRole('menuitemradio')
        .map((o) => [o.textContent!.replace('●', ''), o.getAttribute('aria-checked')]),
    ).toEqual([
      ['Both players', 'true'],
      ['Player 1', 'false'],
      ['Player 2', 'false'],
    ])
    fireEvent.keyDown(view, { key: 'Escape' })
    // After Player 1's first draw (action 6). No one has searched a deck: Player 1's six
    // prizes are face down although the record names them, and the hand is face up.
    fireEvent.change(slider, { target: { value: '6' } })
    const p1 = screen.getByRole('region', { name: 'Player 1' })
    const hand = within(within(p1).getByRole('list', { name: 'Hand' })).getAllByRole('button')
    expect(hand).toHaveLength(7)
    expect(hand.filter((c) => /unknown card/.test(c.getAttribute('aria-label')!))).toEqual([])
    fireEvent.click(within(p1).getByRole('button', { name: 'Prizes: 6 cards' }))
    // Before their first search, the prize list is Not seen yet (7 opening cards and the draw
    // seen): none known in the prizes.
    const prizes = screen.getByRole('dialog', { name: 'Not seen yet' })
    expect(prizes).toHaveTextContent('52 cards: 46 in your deck, 6 in your prizes')
    expect(within(prizes).queryByText(/Known in your prizes/)).not.toBeInTheDocument()
    fireEvent.click(within(prizes).getByRole('button', { name: 'Close' }))
    // Nor does the log name them when they're set out (action 4).
    fireEvent.change(slider, { target: { value: '4' } })
    fireEvent.click(screen.getByRole('button', { name: 'Log' }))
    const log = screen.getByRole('dialog', { name: 'Log' })
    expect(log.querySelector('[aria-current="step"] .log-changes')!.textContent).toMatch(
      /^From the deck to Prizes: [^A-Z]*$/,
    )
    fireEvent.click(within(log).getByRole('button', { name: 'Close' }))
    fireEvent.change(slider, { target: { value: '6' } })

    // Each side's deck and prize lists match that side's own viewpoint.
    const lists = (side: string) => {
      const area = screen.getByRole('region', { name: side })
      return [/^Deck:/, /^Prizes:/].map((pile) => {
        fireEvent.click(within(area).getByRole('button', { name: pile }))
        const dialog = screen.getByRole('dialog')
        const text = dialog.textContent
        fireEvent.click(within(dialog).getByRole('button', { name: 'Close' }))
        return text
      })
    }
    const both = [lists('Player 1'), lists('Player 2')]
    pickMenuItem('View', 'Player 1')
    expect(lists('You')).toEqual(both[0])
    pickMenuItem('View', 'Player 2')
    expect(lists('You')).toEqual(both[1])
  })

  it('opens the engine sample: setup against the placeholder, evolving, retreating, attacking', async () => {
    renderReplay()
    await openSample(/Passive opponent: evolve, retreat, attack/)
    await screen.findByRole('slider', { name: 'Action' })
    fireEvent.click(screen.getByRole('button', { name: 'Next action' }))
    expect(caption()).toMatch(/coin flip/)
    fireEvent.keyDown(window, { key: 'End' })
    expect(caption()).toMatch(/End turn/)
    // Makuhita's Corkscrew Punch: 10 damage on the placeholder, which is never Knocked Out.
    const opponent = screen.getByRole('region', { name: 'Player 2' })
    expect(
      within(opponent).getByRole('button', { name: /^Active: Opponent's Pokémon, 10 damage/ }),
    ).toBeInTheDocument()
    expect(within(opponent).getByRole('button', { name: 'Prizes: 6 cards' })).toBeInTheDocument()
    const you = screen.getByRole('region', { name: 'Player 1' })
    expect(within(you).getByRole('button', { name: 'Prizes: 6 cards' })).toBeInTheDocument()
    // Back past the opponent's turn and the end of yours: the attack.
    for (let i = 0; i < 3; i++) fireEvent.keyDown(window, { key: 'ArrowLeft' })
    // The test card data has no Makuhita (MEG 72), so the caption names the print.
    expect(caption()).toMatch(/^Player 1: MEG 72 attacks/)
    // Before it: Riolu evolved into Mega Lucario ex, and Solrock retreated for Makuhita.
    fireEvent.click(screen.getByRole('button', { name: 'Log' }))
    const log = screen.getByRole('dialog', { name: 'Log' })
    expect(
      within(log).getByRole('button', { name: /Evolve MEG 76 into MEG 77/ }),
    ).toBeInTheDocument()
    expect(
      within(log).getByRole('button', { name: /Retreat MEG 75; MEG 72 goes Active/ }),
    ).toBeInTheDocument()
  })

  it('refuses a file that is not a Study file, saying why, and opens nothing', async () => {
    openReplay('/')
    await screen.findByRole('button', { name: 'Open a file' })
    openFile({ fileName: 'notes.txt', text: 'hello' })
    expect(await screen.findByRole('alert')).toHaveTextContent(
      'Couldn’t open notes.txt. This isn’t a porytools Study file.',
    )
    expect(await savedSession()).toBeNull()
  })

  it('refuses a dropped Study file from a newer version, and opens nothing', async () => {
    openReplay('/')
    await screen.findByRole('button', { name: 'Open a file' })
    const text = JSON.stringify({ format: 'porytools-study', version: 99, name: 'Later' })
    dropFile({ fileName: 'Later.porytools.json', text })
    expect(await screen.findByRole('alert')).toHaveTextContent(
      'This Study file is from a newer version of porytools and can’t be opened here.',
    )
    expect(screen.queryByRole('slider', { name: 'Action' })).toBeNull()
    expect(await savedSession()).toBeNull()
  })

  it('says a game record pasted as a log opens with Open a file', async () => {
    renderReplay()
    const live = await screen.findByRole('region', { name: 'Import from PTCG Live' })
    fireEvent.change(within(live).getByLabelText('PTCG Live log'), {
      target: { value: '{"format": "porytools-game"}' },
    })
    fireEvent.click(within(live).getByRole('button', { name: 'Import' }))
    expect(within(live).getByText(/open it with Open a file/)).toBeInTheDocument()
  })

  it('exports the Study, and the file opens as a new Saved Study of the same name', async () => {
    renderReplay()
    await openSample(/PTCG Live game/)
    await screen.findByRole('slider', { name: 'Action' })
    const name = screen.getByRole('button', { name: /^Study - / }).textContent!
    const first = caption()
    const file = await exportStudy()
    expect(file.fileName).toBe(`${name}.porytools.json`)
    expect(JSON.parse(file.text)).toMatchObject({ format: 'porytools-study', version: 2, name })

    // Opened from Your Studies: a second Saved Study, the same game, the same name.
    goHome()
    await screen.findByRole('button', { name: 'Open a file' })
    openFile(file)
    await screen.findByRole('slider', { name: 'Action' })
    expect(caption()).toBe(first)
    expect(screen.getByRole('button', { name })).toBeInTheDocument()
    goHome()
    expect(await screen.findAllByRole('listitem', { name })).toHaveLength(2)
  })

  describe('several files at once', () => {
    /** The sample's Study exported, as files of these names. */
    async function exportedAs(...names: string[]) {
      await openSample(/PTCG Live game/)
      await screen.findByRole('slider', { name: 'Action' })
      const file = await exportStudy()
      goHome()
      await screen.findByRole('button', { name: 'Open a file' })
      return names.map((name) => ({
        fileName: `${name}.porytools.json`,
        text: JSON.stringify({ ...JSON.parse(file.text), name }),
      }))
    }

    it('saves each file dropped on the list as a new Saved Study, and the list stays', async () => {
      const files = await exportedAs('First', 'Second', 'Third')
      dropFile(...files)
      for (const name of ['First', 'Second', 'Third'])
        expect(await screen.findByRole('listitem', { name })).toBeInTheDocument()
      // The list stays: the sample's own row and the three.
      expect(screen.getByRole('region', { name: 'Your Studies' })).toBeInTheDocument()
      expect(screen.queryByRole('slider', { name: 'Action' })).toBeNull()
      expect(screen.getAllByRole('listitem')).toHaveLength(4)
      expect(screen.queryByRole('alert')).toBeNull()
    })

    it('saves several files picked with Open a file the same way', async () => {
      const files = await exportedAs('First', 'Second')
      openFile(...files)
      expect(await screen.findByRole('listitem', { name: 'Second' })).toBeInTheDocument()
      expect(screen.getByRole('listitem', { name: 'First' })).toBeInTheDocument()
      expect(screen.queryByRole('slider', { name: 'Action' })).toBeNull()
    })

    it('names a file in the batch that can’t be read, with its reason; the others are saved', async () => {
      const [first, third] = await exportedAs('First', 'Third')
      dropFile(first, { fileName: 'notes.txt', text: 'hello' }, third)
      expect(await screen.findByRole('alert')).toHaveTextContent(
        'Couldn’t open notes.txt. This isn’t a porytools Study file.',
      )
      expect(await screen.findByRole('listitem', { name: 'Third' })).toBeInTheDocument()
      expect(screen.getByRole('listitem', { name: 'First' })).toBeInTheDocument()
      expect(screen.getAllByRole('listitem')).toHaveLength(3)
    })
  })

  it('keeps the open Study across visits, and reopens it from Your Studies', async () => {
    await openSample(/PTCG Live game/)
    cleanup()

    // A reload of its page reopens it.
    await reloadReplay()
    await screen.findByRole('slider', { name: 'Action' })
    // Your Studies lists it; its row opens it again.
    goHome()
    const row = await screen.findByRole('listitem', { name: /^Study - / })
    expect(screen.queryByRole('slider', { name: 'Action' })).toBeNull()
    fireEvent.click(within(row).getByRole('link'))
    await screen.findByRole('slider', { name: 'Action' })
  })
})

describe('notes', () => {
  /** The log is a sheet over the board in the narrow test window. */
  const openLog = () => {
    fireEvent.click(screen.getByRole('button', { name: 'Log' }))
    return screen.getByRole('dialog', { name: 'Log' })
  }
  const closeLog = () =>
    fireEvent.click(
      within(screen.getByRole('dialog', { name: 'Log' })).getByRole('button', { name: 'Close' }),
    )
  const marks = () => document.querySelectorAll('.tl-mark.note').length

  /** Opens the Live sample at action 1 and writes a note there in the note bar. */
  async function addNote(text: string) {
    renderReplay()
    await openSample(/PTCG Live game/)
    await screen.findByRole('slider', { name: 'Action' })
    fireEvent.click(screen.getByRole('button', { name: 'Next action' }))
    writeNote(text)
  }

  it('is one box: written unfolded, folded when the focus leaves, read folded', async () => {
    renderReplay()
    await openSample(/PTCG Live game/)
    await screen.findByRole('slider', { name: 'Action' })
    // Folded, with nothing written: a muted "Add a note".
    expect(noteStrip()).toHaveAccessibleName('Add a note')
    expect(noteStrip()).toHaveAttribute('aria-expanded', 'false')
    expect(noteBox()).toBeNull()

    fireEvent.click(screen.getByRole('button', { name: 'Next action' }))
    writeNote('Should have gone second\nThe hand was weak')
    expect(marks()).toBe(1)
    expect((await savedStudy()).notes).toEqual([
      expect.objectContaining({ text: 'Should have gone second\nThe hand was weak' }),
    ])

    // Unfolded, its box has the focus; clicking anything else folds it, and folded it shows
    // the first line (with "…" for the rest).
    expect(noteBox()).toHaveFocus()
    const next = screen.getByRole('button', { name: 'Next action' })
    act(() => next.focus())
    fireEvent.click(next)
    expect(noteBox()).toBeNull()
    expect(noteStrip()).toHaveAccessibleName('Add a note')
    fireEvent.click(screen.getByRole('button', { name: 'Previous action' }))
    expect(noteStrip()).toHaveAccessibleName('Note: Should have gone second')
    expect(noteStrip()).toHaveTextContent('Should have gone second…')
    expect(noteStrip()).toHaveAttribute('aria-expanded', 'false')

    // A tap unfolds the same text; Esc folds it and leaves the focus on the strip.
    fireEvent.click(noteStrip())
    expect(noteBox()).toHaveValue('Should have gone second\nThe hand was weak')
    expect(noteBox()).toHaveFocus()
    // The cursor at the end, to carry on writing.
    const end = 'Should have gone second\nThe hand was weak'.length
    const box = noteBox() as HTMLTextAreaElement
    expect([box.selectionStart, box.selectionEnd]).toEqual([end, end])
    fireEvent.keyDown(noteBox()!, { key: 'Escape' })
    expect(noteBox()).toBeNull()
    expect(noteStrip()).toHaveFocus()
    // The ▴ folds it too.
    fireEvent.click(noteStrip())
    fireEvent.click(screen.getByRole('button', { name: 'Fold the note' }))
    expect(noteBox()).toBeNull()
    expect(noteStrip()).toHaveFocus()
  })

  it('removes the note and its marker when emptied', async () => {
    await addNote('Should have gone second')
    expect(marks()).toBe(1)
    fireEvent.change(noteBox()!, { target: { value: '  ' } })
    expect(marks()).toBe(0)
    expect((await savedStudy()).notes).toEqual([])
    expect(noteStrip()).toHaveAccessibleName('Add a note')
  })

  it("shows no text in the log but its Note button's tip; the button jumps there and unfolds the bar", async () => {
    await addNote('Should have gone second')
    fireEvent.keyDown(noteBox()!, { key: 'Escape' })
    fireEvent.keyDown(window, { key: 'End' })
    const log = openLog()
    // Only the Note button's hover tip has a glimpse of it.
    expect(within(log).queryByText(/Should have gone second/)).toBeNull()
    expect(within(log).queryByRole('button', { name: 'Add note' })).toBeNull()
    const note = within(log).getByRole('button', { name: 'Note' })
    // Its hover tip is the timeline's: the note in a glimpse.
    expect(note).toHaveTextContent('Note: Should have gone…')
    fireEvent.click(note)
    // The log sheet closes to show the board.
    expect(screen.queryByRole('dialog', { name: 'Log' })).toBeNull()
    expect(screen.getByRole('slider', { name: 'Action' })).toHaveAttribute(
      'aria-valuetext',
      expect.stringMatching(/^Action 1 of/),
    )
    expect(noteBox()).toHaveValue('Should have gone second')
  })

  it('takes up to 2,000 characters and always shows the count against the limit', async () => {
    await addNote('x')
    const box = noteBox()!
    expect(box).toHaveAttribute('maxlength', '2000')
    expect(within(noteBar()).getByText('1/2000')).toBeInTheDocument()
    fireEvent.change(box, { target: { value: 'x'.repeat(1850) } })
    expect(screen.getByText('1850/2000')).toBeInTheDocument()
  })

  it('survives Export then a drop on the list, and a reload', async () => {
    await addNote('Keep this')
    const file = await exportStudy()

    // A reload keeps it.
    cleanup()
    await reloadReplay()
    await screen.findByRole('slider', { name: 'Action' })
    fireEvent.click(screen.getByRole('button', { name: 'Next action' }))
    expect(noteStrip()).toHaveAccessibleName('Note: Keep this')

    // Dropped on the list: a new Study.
    goHome()
    await screen.findByRole('button', { name: 'Open a file' })
    dropFile(file)
    await screen.findByRole('slider', { name: 'Action' })
    fireEvent.click(screen.getByRole('button', { name: 'Next action' }))
    expect(noteStrip()).toHaveAccessibleName('Note: Keep this')
  })

  it('takes a note on a branch node, kept in the saved Study', async () => {
    renderReplay()
    await openSample(/Solver turn 1/)
    await screen.findByRole('slider', { name: 'Action' })
    const log = openLog()
    fireEvent.click(within(log).getByRole('button', { name: /Lillie/ }))
    closeLog()
    fireEvent.keyDown(window, { key: 'End' })
    writeNote('Off the main line')
    const [note] = (await savedStudy()).notes
    expect(note.text).toBe('Off the main line')
    const record = (await savedStudy()).record
    expect(lineThrough(record)).not.toContain(note.node)
    expect(marks()).toBe(1)

    // A reload keeps it at its branch node.
    cleanup()
    await reloadReplay()
    await screen.findByRole('slider', { name: 'Action' })
    fireEvent.click(within(openLog()).getByRole('button', { name: /Lillie/ }))
    closeLog()
    fireEvent.keyDown(window, { key: 'End' })
    expect(noteStrip()).toHaveAccessibleName('Note: Off the main line')
  })
})
