// The Live log import flow on /replay, with the real card data (the importer needs every
// card the sample log names). A file of its own, since the card data loads once per file.
import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react'
import { beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import { fixtureFetch } from '../cards/fixture.ts'
import { loadSolver } from '../game/solver.ts'
import wasmDataUrl from '../game/wasm/porylabs_solver_bg.wasm?inline'
import cardsJson from '../../public/data/cards.json?raw'
import venusaurLog from '../../../solver/tests/fixtures/live/venusaur-solar-transfer.txt?raw'
import venusaurDeck from '../../../solver/tests/fixtures/live/venusaur-solar-transfer.deck.txt?raw'
import rayquazaLog from '../../../solver/tests/fixtures/live/alakazam-mrayquaza.txt?raw'
import rayquazaDeck from '../../../solver/tests/fixtures/live/alakazam-mrayquaza.deck.txt?raw'
import golisopodLog from '../../../solver/tests/fixtures/live/alakazam-mgolisopod.txt?raw'
import golisopodDeck from '../../../solver/tests/fixtures/live/alakazam-mgolisopod.deck.txt?raw'
import {
  exportReplay,
  finished,
  forgetSaved,
  goHome,
  openFile,
  openReplay,
  pickMenuItem,
  savedSession,
  seedImport,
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

const renderReplay = () => openReplay()

/** Loads a sample from a zone's Sample dropdown. */
const pickSample = (zone: HTMLElement, name: RegExp) => {
  const select = within(zone).getByRole('combobox', { name: 'Sample' }) as HTMLSelectElement
  const option = within(select).getByRole('option', { name }) as HTMLOptionElement
  fireEvent.change(select, { target: { value: option.value } })
}

/** Festival Lead: the log shows you taking five prizes; fill in the sixth as Switch. Your
 *  first deck search is the Ultra Ball on your turn 1. */
/** Past the intro, to the first question. */
const startQuestions = async () =>
  fireEvent.click(await screen.findByRole('button', { name: 'Start' }))

async function importFestivalLead() {
  renderReplay()
  const live = await screen.findByRole('region', { name: 'Import from PTCG Live' })
  pickSample(live, /Festival Lead/)
  fireEvent.click(within(live).getByRole('button', { name: 'Import' }))
  await startQuestions()
  const banner = await screen.findByRole('region', { name: 'Import question' })
  fireEvent.click(screen.getByRole('button', { name: 'Unknown prize. Fill it in' }))
  const choose = screen.getByRole('region', { name: 'What was this prize?' })
  fireEvent.click(within(choose).getByRole('button', { name: /^Switch/ }))
  fireEvent.click(screen.getByRole('button', { name: 'Confirm' }))
  fireEvent.click(within(banner).getByRole('button', { name: 'Finish' }))
  await finished()
}

describe('Live log import', () => {
  it('imports the sample as played: only the prize question, then the record', async () => {
    renderReplay()
    const live = await screen.findByRole('region', { name: 'Import from PTCG Live' })
    pickSample(live, /Festival Lead/)
    fireEvent.click(within(live).getByRole('button', { name: 'Import' }))
    await startQuestions()

    // The prize question: five taken face up, one unknown to fill in.
    const banner = await screen.findByRole('region', { name: 'Import question' })
    expect(banner).toHaveTextContent('What were your prize cards?')
    expect(banner).toHaveTextContent('1 of 1')
    const prizes = screen.getByRole('region', { name: 'Your prize cards' })
    expect(within(prizes).getAllByRole('button', { name: /you took it$/ })).toHaveLength(5)
    fireEvent.click(within(prizes).getByRole('button', { name: 'Unknown prize. Fill it in' }))
    const choose = screen.getByRole('region', { name: 'What was this prize?' })
    expect(within(choose).queryByRole('button', { name: /^Rabsca/ })).not.toBeInTheDocument()
    fireEvent.click(within(choose).getByRole('button', { name: /^Switch/ }))
    fireEvent.click(screen.getByRole('button', { name: 'Confirm' }))
    const filled = screen.getByRole('region', { name: 'Your prize cards' })
    expect(within(filled).getByRole('button', { name: /^Switch.*filled in$/ })).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Unknown prize. Fill it in' })).toBeNull()

    // Folded: the board, with your prizes outlined, and back.
    fireEvent.click(screen.getByRole('button', { name: 'Fold the options' }))
    expect(screen.queryByRole('region', { name: 'Your prize cards' })).toBeNull()
    expect(
      screen.getByRole('button', { name: /^Prizes: 1 card, in question$/ }),
    ).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: /^Show the options/ }))
    expect(screen.getByRole('region', { name: 'Your prize cards' })).toBeInTheDocument()

    // The menu bar's Report is always there.
    fireEvent.click(screen.getByRole('button', { name: 'Report' }))
    const report = screen.getByRole('dialog', { name: 'Report a problem or share feedback' })
    expect(within(report).getByRole('button', { name: 'Download report' })).toBeInTheDocument()
    expect(within(report).queryByRole('link')).toBeNull()
    fireEvent.click(within(report).getByRole('button', { name: 'Close' }))

    fireEvent.click(within(banner).getByRole('button', { name: 'Finish' }))
    await finished()
    expect(screen.queryByRole('region', { name: 'Import question' })).not.toBeInTheDocument()
  })

  it('lists an import at its questions by its title only, and its row continues the questions', async () => {
    renderReplay()
    const live = await screen.findByRole('region', { name: 'Import from PTCG Live' })
    pickSample(live, /Festival Lead/)
    fireEvent.click(within(live).getByRole('button', { name: 'Import' }))
    await startQuestions()
    const banner = await screen.findByRole('region', { name: 'Import question' })
    const [, count] = /(\d+) of (\d+)/.exec(banner.textContent!)!
    const prompt = banner.querySelector('.question-text strong')!.textContent!

    goHome()
    // Named from the decks: 4 Applin, the most of your Pokémon, at its highest evolution in
    // the decklist, Dipplin.
    const row = await screen.findByRole('listitem', { name: /^Dipplin vs .+ - / })
    expect(row).not.toHaveTextContent('Importing')
    fireEvent.click(within(row).getByRole('link'))
    const again = await screen.findByRole('region', { name: 'Import question' })
    expect(again).toHaveTextContent(prompt)
    expect(again).toHaveTextContent(`1 of ${count}`)
  })

  it('exports an import at its questions, anonymized, and the file opens at the same question', async () => {
    renderReplay()
    const live = await screen.findByRole('region', { name: 'Import from PTCG Live' })
    pickSample(live, /Festival Lead/)
    const box = (label: string) => within(live).getByLabelText(label) as HTMLTextAreaElement
    // The log as pasted from PTCG Live, with both usernames; one Applin with different text,
    // so there are print questions.
    fireEvent.change(box('PTCG Live log'), {
      target: {
        value: box('PTCG Live log')
          .value.replaceAll('Opponent', 'MistyW')
          .replaceAll('Player', 'AshK'),
      },
    })
    fireEvent.change(box('Your decklist'), {
      target: {
        value: box('Your decklist').value.replace(
          '4 Applin PRE 9',
          '3 Applin PRE 9\n1 Applin TWM 126',
        ),
      },
    })
    fireEvent.click(within(live).getByRole('button', { name: 'Import' }))
    await startQuestions()
    await screen.findByRole('region', { name: 'Import question' })
    const banner = () => screen.getByRole('region', { name: 'Import question' })
    const panel = () => screen.getByRole('region', { name: 'Which Applin was it?' })
    // The first question answered with the second Applin offered; on to the second.
    fireEvent.click(within(panel()).getAllByRole('button', { name: /^Applin/ })[1])
    fireEvent.click(screen.getByRole('button', { name: 'Confirm' }))
    fireEvent.click(within(banner()).getByRole('button', { name: 'Next' }))
    const at = /\d+ of \d+/.exec(banner().textContent!)![0]
    expect(at).toMatch(/^2 of/)
    const prompt = banner().querySelector('.question-text strong')!.textContent!
    const name = screen.getByRole('button', { name: / - / }).textContent!

    const file = await exportReplay()
    expect(file.fileName).toBe(`${name}.porylabs.json`)
    expect(file.text).not.toMatch(/AshK|MistyW/)
    const stored = (await savedSession()) as { answers: unknown[]; played: unknown[] }

    // Opened: a new Saved Replay at the same question, with the same answers.
    goHome()
    await screen.findByRole('button', { name: 'Open a file' })
    openFile(file)
    await waitFor(() => expect(screen.queryAllByRole('listitem')).toHaveLength(0))
    const again = await screen.findByRole('region', { name: 'Import question' })
    expect(again).toHaveTextContent(prompt)
    expect(again).toHaveTextContent(at)
    expect(screen.getByRole('button', { name })).toBeInTheDocument()
    const opened = await savedSession()
    expect(opened.answers).toEqual(stored.answers)
    expect(opened.played).toEqual(stored.played)
    expect(opened.log).not.toMatch(/AshK|MistyW/)
    goHome()
    expect(await screen.findAllByRole('listitem', { name })).toHaveLength(2)
  })

  it('exports a finished import, and the file opens with Change answers and the same answers', async () => {
    await importFestivalLead()
    fireEvent.keyDown(window, { key: 'End' })
    writeNote('Last prize')
    const stored = await savedSession()
    const name = screen.getByRole('button', { name: / - / }).textContent!
    const caption = document.querySelector('.caption')!.textContent

    const file = await exportReplay()
    goHome()
    await screen.findByRole('button', { name: 'Open a file' })
    openFile(file)
    await finished()
    fireEvent.keyDown(window, { key: 'End' })
    expect(document.querySelector('.caption')!.textContent).toBe(caption)
    const opened = await savedSession()
    expect(opened.kind).toBe('import')
    expect(opened.stage).toBe('done')
    expect(opened.prizes).toEqual(stored.prizes)
    expect(opened.answers).toEqual(stored.answers)
    expect(opened.played).toEqual(stored.played)
    expect(opened.notes).toEqual(stored.notes)

    // Change answers: the prize question, with Switch still filled in.
    pickMenuItem('File', 'Change answers')
    await screen.findByRole('region', { name: 'Import question' })
    const prizes = screen.getByRole('region', { name: 'Your prize cards' })
    expect(within(prizes).getByRole('button', { name: /^Switch.*filled in$/ })).toBeInTheDocument()
    goHome()
    expect(await screen.findAllByRole('listitem', { name })).toHaveLength(2)
  })

  describe('The intro before the questions', () => {
    const intro = () => screen.queryByRole('region', { name: 'A few questions before the replay' })

    it('opens on the intro, counting every question, the prize question included', async () => {
      renderReplay()
      const live = await screen.findByRole('region', { name: 'Import from PTCG Live' })
      pickSample(live, /Mega Lucario/)
      fireEvent.click(within(live).getByRole('button', { name: 'Import' }))

      const shown = await screen.findByRole('region', { name: 'A few questions before the replay' })
      expect(screen.queryByRole('region', { name: 'Import question' })).toBeNull()
      expect(shown).toHaveTextContent(
        "A PTCG Live log leaves some details out, but we've worked out as much about the game as possible.",
      )
      expect(shown).toHaveTextContent('Every option shown is valid and fits the rest of the game.')
      expect(shown).toHaveTextContent(
        'An answer can settle other questions, so the question count may go down.',
      )
      expect(shown).toHaveTextContent('Skip picks one of those valid options for you.')
      const count = Number(/(\d+) questions are left/.exec(shown.textContent!)![1])
      // The Charcadet prints, the card questions, and your prizes last.
      expect(count).toBeGreaterThan(2)
      // No Back on the intro; the menu bar's way home stays.
      expect(within(shown).queryByRole('button', { name: 'Back' })).toBeNull()
      expect(screen.getByRole('link', { name: 'porylabs' })).toBeInTheDocument()

      // Start: question 1 of the same count.
      fireEvent.click(within(shown).getByRole('button', { name: 'Start' }))
      const banner = () => screen.getByRole('region', { name: 'Import question' })
      expect(banner()).toHaveTextContent('Which Charcadet prints did the opponent play?')
      expect(banner()).toHaveTextContent(`1 of ${count}`)
      expect(intro()).toBeNull()

      // Back on the first question: the intro again; Start: the first question again.
      fireEvent.click(within(banner()).getByRole('button', { name: 'Back' }))
      expect(screen.queryByRole('region', { name: 'Import question' })).toBeNull()
      fireEvent.click(within(intro()!).getByRole('button', { name: 'Start' }))
      expect(banner()).toHaveTextContent('Which Charcadet prints did the opponent play?')
    })

    it('says "1 question" when only the prize question is left, and Back returns to it', async () => {
      renderReplay()
      const live = await screen.findByRole('region', { name: 'Import from PTCG Live' })
      pickSample(live, /Festival Lead/)
      fireEvent.click(within(live).getByRole('button', { name: 'Import' }))
      const shown = await screen.findByRole('region', { name: 'A few questions before the replay' })
      expect(shown).toHaveTextContent('1 question is left')
      fireEvent.click(within(shown).getByRole('button', { name: 'Start' }))
      const banner = screen.getByRole('region', { name: 'Import question' })
      expect(banner).toHaveTextContent('What were your prize cards?')
      fireEvent.click(within(banner).getByRole('button', { name: 'Back' }))
      expect(intro()).toBeInTheDocument()
    })

    it('Change answers opens on the first question, not the intro', async () => {
      renderReplay()
      const live = await screen.findByRole('region', { name: 'Import from PTCG Live' })
      pickSample(live, /Mega Lucario/)
      fireEvent.click(within(live).getByRole('button', { name: 'Import' }))
      await startQuestions()
      for (;;) {
        const banner = await screen.findByRole('region', { name: 'Import question' })
        const finish = within(banner).queryByRole('button', { name: 'Finish' })
        if (finish && !finish.hasAttribute('disabled')) {
          fireEvent.click(finish)
          break
        }
        fireEvent.click(within(banner).getByRole('button', { name: 'Skip' }))
      }
      await finished()

      pickMenuItem('File', 'Change answers')
      const banner = await screen.findByRole('region', { name: 'Import question' })
      expect(banner).toHaveTextContent('Which Charcadet prints did the opponent play?')
      expect(banner).toHaveTextContent(/\b1 of \d+/)
      expect(intro()).toBeNull()
    })

    it('has no intro when there is no question: the record opens', async () => {
      // You took all six prizes, and the log settles everything.
      renderReplay()
      const live = await screen.findByRole('region', { name: 'Import from PTCG Live' })
      fireEvent.change(within(live).getByLabelText('PTCG Live log'), {
        target: { value: rayquazaLog },
      })
      fireEvent.change(within(live).getByLabelText('Your decklist'), {
        target: { value: rayquazaDeck },
      })
      fireEvent.click(within(live).getByRole('button', { name: 'Import' }))
      await finished()
      expect(intro()).toBeNull()
      expect(screen.queryByRole('region', { name: 'Import question' })).toBeNull()
    })
  })

  describe('Change answers keeps notes with their actions', () => {
    const saved = savedSession
    /** Finishes the import, takes a note at the end of the game, and presses Change answers. */
    async function noteThenChange() {
      await importFestivalLead()
      fireEvent.keyDown(window, { key: 'End' })
      writeNote('Last prize')
      const last = (await saved()).notes[0].node as number
      pickMenuItem('File', 'Change answers')
      await screen.findByRole('region', { name: 'Import question' })
      return last
    }
    /** Reopens the page on a changed session, as a reload would. */
    const reopen = async (change: (session: any) => void) => {
      const session = await saved()
      change(session)
      seedImport(session)
      cleanup()
      renderReplay()
    }

    it('moves a note to its action, not to its old node number', async () => {
      const last = await noteThenChange()
      expect((await saved()).anchors.notes).toHaveLength(1)
      // As if the rebuilt record numbered its nodes differently: the note sits at 0 now, and
      // only its anchor says which action it belongs to.
      await reopen((s) => (s.notes[0].node = 0))
      fireEvent.click(await screen.findByRole('button', { name: 'Finish' }))
      await finished()
      expect((await saved()).notes).toEqual([{ node: last, text: 'Last prize' }])
      expect((await saved()).anchors).toBeUndefined()
    })

    it('warns before Finish which notes will be deleted, and Finish deletes them', async () => {
      await noteThenChange()
      await reopen((s) => (s.anchors.notes[0] = { turn: 99, sig: 'nothing', nth: 0, same: 0 }))
      await screen.findByRole('region', { name: 'Import question' })
      expect(screen.getByText(/Finishing will delete 1 note: .Last prize./)).toBeInTheDocument()
      fireEvent.click(screen.getByRole('button', { name: 'Finish' }))
      await finished()
      expect((await saved()).notes).toEqual([])
    })

    it('goes back with the warning when the final record loses what was not warned about', async () => {
      await noteThenChange()
      // Finished straight from a record that kept the note, but the final one doesn't.
      await reopen((s) => {
        s.anchors.notes[0] = { turn: 99, sig: 'nothing', nth: 0, same: 0 }
        s.stage = 'done'
      })
      await screen.findByRole('region', { name: 'Import question' })
      expect(screen.getByText(/Finishing will delete 1 note: .Last prize./)).toBeInTheDocument()
      expect((await saved()).notes).toHaveLength(1)
      fireEvent.click(screen.getByRole('button', { name: 'Finish' }))
      await finished()
      expect((await saved()).notes).toEqual([])
    })

    it('has no warning when every note finds its action', async () => {
      await noteThenChange()
      expect(screen.queryByText(/Finishing will delete/)).toBeNull()
    })
  })

  it('shows a run of Battle Cage triggers as one Log entry, the Pokémon it protected under it', async () => {
    renderReplay()
    const live = await screen.findByRole('region', { name: 'Import from PTCG Live' })
    fireEvent.change(within(live).getByLabelText('PTCG Live log'), {
      target: { value: golisopodLog },
    })
    fireEvent.change(within(live).getByLabelText('Your decklist'), {
      target: { value: golisopodDeck },
    })
    fireEvent.click(within(live).getByRole('button', { name: 'Import' }))
    // Every question skipped: the triggers don't depend on the answers.
    await startQuestions()
    for (;;) {
      const banner = await screen.findByRole('region', { name: 'Import question' })
      const finish = within(banner).queryByRole('button', { name: 'Finish' })
      if (finish && !finish.hasAttribute('disabled')) {
        fireEvent.click(finish)
        break
      }
      fireEvent.click(within(banner).getByRole('button', { name: 'Skip' }))
    }
    await finished()
    const openLog = () => {
      fireEvent.click(screen.getByRole('button', { name: 'Log' }))
      return screen.getByRole('dialog', { name: 'Log' })
    }
    const runs = () => within(openLog()).getAllByRole('button', { name: /Battle Cage triggers$/ })
    // The log: four activations after Adrena-Brain, then three (Genesect, Dunsparce, Alakazam,
    // Dudunsparce; Genesect, Dudunsparce, Dudunsparce). A jump closes the log; the entry
    // jumped to shows its changes.
    expect(runs()).toHaveLength(2)
    fireEvent.click(runs()[0])
    expect(
      within(openLog()).getByText('Affected: Genesect, Dunsparce, Alakazam, Dudunsparce'),
    ).toBeInTheDocument()
    fireEvent.click(runs()[1])
    expect(
      within(openLog()).getByText('Affected: Genesect, Dudunsparce, Dudunsparce'),
    ).toBeInTheDocument()
  })

  it('loads each Live sample from the dropdown', async () => {
    renderReplay()
    const live = await screen.findByRole('region', { name: 'Import from PTCG Live' })
    const value = (label: string) =>
      (within(live).getByLabelText(label) as HTMLTextAreaElement).value
    pickSample(live, /Mega Lucario/)
    expect(value('PTCG Live log')).toMatch(/Mega Lucario ex used Mega Brave/)
    expect(value('Your decklist')).toMatch(/Mega Lucario ex MEG 77/)
    expect(within(live).getByRole('combobox', { name: 'Sample' })).toHaveValue('')
    pickSample(live, /Festival Lead/)
    expect(value('Your decklist')).toMatch(/Grookey TWM 14/)
  })

  it('marks the question on the timeline, and Return to question returns to its node', async () => {
    renderReplay()
    const live = await screen.findByRole('region', { name: 'Import from PTCG Live' })
    pickSample(live, /Festival Lead/)
    fireEvent.click(within(live).getByRole('button', { name: 'Import' }))
    await startQuestions()
    const banner = await screen.findByRole('region', { name: 'Import question' })
    const slider = screen.getByRole('slider', { name: 'Action' }) as HTMLInputElement
    const there = slider.value
    expect(document.querySelectorAll('.tl-mark.question')).toHaveLength(1)
    const back = () => within(banner).queryByRole('button', { name: 'Return to question' })
    expect(back()).toBeNull()
    fireEvent.keyDown(window, { key: 'Home' })
    expect(slider.value).toBe('0')
    expect(back()).toHaveAccessibleDescription(/back to the point in the game/)
    fireEvent.click(back()!)
    expect(slider.value).toBe(there)
    expect(there).not.toBe('0')
    expect(back()).toBeNull()
  })

  it('asks each question, then opens the record', async () => {
    renderReplay()
    const live = await screen.findByRole('region', { name: 'Import from PTCG Live' })
    pickSample(live, /Festival Lead/)
    const value = (label: string) =>
      (within(live).getByLabelText(label) as HTMLTextAreaElement).value
    expect(value('PTCG Live log')).toMatch(/^Setup/)
    expect(value('Your decklist')).toMatch(/Grookey TWM 14/)
    // One Applin with different text, so the log can't tell which Applin was which.
    fireEvent.change(within(live).getByLabelText('Your decklist'), {
      target: {
        value: value('Your decklist').replace('4 Applin PRE 9', '3 Applin PRE 9\n1 Applin TWM 126'),
      },
    })
    fireEvent.click(within(live).getByRole('button', { name: 'Import' }))
    await startQuestions()

    // A print question: the banner, and the options folded down over the board.
    // Each question remounts the viewer, so the banner is found again each time.
    await screen.findByRole('region', { name: 'Import question' })
    const banner = () => screen.getByRole('region', { name: 'Import question' })
    expect(banner()).toHaveTextContent('Which Applin was it?')
    expect(screen.getByRole('region', { name: 'Which Applin was it?' })).toBeInTheDocument()
    expect(screen.getByRole('list', { name: 'Hand' })).toBeInTheDocument()
    expect(banner()).toHaveTextContent(/1 of \d/)
    const next = () => within(banner()).getByRole('button', { name: /^(Next|Finish)$/ })
    expect(next()).toBeDisabled()
    const panel = () => screen.getByRole('region', { name: 'Which Applin was it?' })
    fireEvent.click(within(panel()).getAllByRole('button', { name: /^Applin/ })[0])
    fireEvent.click(screen.getByRole('button', { name: 'Confirm' }))
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
    expect(within(panel()).getByRole('button', { name: /, your pick$/ })).toBeInTheDocument()
    expect(next()).toBeEnabled()
    fireEvent.click(next())

    // The board without the options, just after the action in question: the Applin it drew
    // is outlined in the hand, as a question mark (never the print the record uses for now).
    expect(banner()).toHaveTextContent(/2 of \d/)
    fireEvent.click(screen.getByRole('button', { name: 'Fold the options' }))
    expect(screen.queryByRole('region', { name: 'Which Applin was it?' })).toBeNull()
    const asked = within(screen.getByRole('list', { name: 'Hand' })).getAllByRole('button', {
      name: 'Applin, in question',
    })
    expect(asked.length).toBeGreaterThan(0)
    expect(asked[0].querySelector('.rc-question')).not.toBeNull()
    expect(asked[0].querySelector('img')).toBeNull()

    // Back keeps the first answer, and opens on the options again.
    fireEvent.click(within(banner()).getByRole('button', { name: 'Back' }))
    expect(banner()).toHaveTextContent(/1 of \d/)
    expect(panel()).toBeInTheDocument()
    expect(next()).toBeEnabled()
    fireEvent.click(next())

    // The rest.
    while (!banner().textContent!.includes('What were your prize cards?')) {
      fireEvent.click(within(panel()).getAllByRole('button', { name: /^Applin/ })[0])
      fireEvent.click(screen.getByRole('button', { name: 'Confirm' }))
      fireEvent.click(next())
    }

    // The prize question last, on the whole game; skip it.
    expect(within(banner()).getByRole('button', { name: 'Finish' })).toBeEnabled()
    expect(screen.getByRole('region', { name: 'Your prize cards' })).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: 'Fold the options' }))
    expect(document.querySelector('.caption')!.textContent).toMatch(/Game over/)
    fireEvent.click(within(banner()).getByRole('button', { name: 'Finish' }))

    // Finished: the normal viewer.
    expect(screen.queryByRole('region', { name: 'Import question' })).not.toBeInTheDocument()
    await finished()
    fireEvent.keyDown(window, { key: 'End' })
    expect(document.querySelector('.caption')!.textContent).toMatch(/Game over/)
  })

  it("shows a question's log line with You and Opponent, never a username", async () => {
    renderReplay()
    const live = await screen.findByRole('region', { name: 'Import from PTCG Live' })
    pickSample(live, /Festival Lead/)
    const box = (label: string) => within(live).getByLabelText(label) as HTMLTextAreaElement
    fireEvent.change(box('PTCG Live log'), {
      target: {
        value: box('PTCG Live log')
          .value.replaceAll('Opponent', 'MistyW')
          .replaceAll('Player', 'AshK'),
      },
    })
    fireEvent.change(box('Your decklist'), {
      target: {
        value: box('Your decklist').value.replace(
          '4 Applin PRE 9',
          '3 Applin PRE 9\n1 Applin TWM 126',
        ),
      },
    })
    fireEvent.click(within(live).getByRole('button', { name: 'Import' }))
    await startQuestions()
    const banner = await screen.findByRole('region', { name: 'Import question' })
    const line = banner.querySelector('.question-line')!.textContent!
    expect(line).not.toMatch(/AshK|MistyW/)
    expect(line).toMatch(/\b(You|Opponent)\b/)
  })

  it('asks whose Energy moved on the board: only the Pokémon it could have come from', async () => {
    // The log's first Solar Transfer moves all four Grass Energy to Venusaur, so whose each
    // was isn't asked (the board after it is the same): cut it to two, where the rest shows.
    const toVenusaur =
      '- Player attached Basic Grass Energy to Mega Venusaur ex in the Active Spot.\n'
    const log = venusaurLog.replace(/\r\n/g, '\n')
    const at = log.indexOf(toVenusaur.repeat(4))
    expect(at).toBeGreaterThan(0)
    const cutLog = log.slice(0, at) + toVenusaur.repeat(2)
    renderReplay()
    const live = await screen.findByRole('region', { name: 'Import from PTCG Live' })
    fireEvent.change(within(live).getByLabelText('PTCG Live log'), {
      target: { value: cutLog },
    })
    fireEvent.change(within(live).getByLabelText('Your decklist'), {
      target: { value: venusaurDeck },
    })
    fireEvent.click(within(live).getByRole('button', { name: 'Import' }))
    await startQuestions()

    const prompt = 'Which Pokémon was Basic Grass Energy moved from?'
    await screen.findByRole('region', { name: 'Import question' })
    const banner = () => screen.getByRole('region', { name: 'Import question' })
    // Without the rest of the game, which N's Zorua got the opponent's Binding Mochi is
    // asked first: answer it.
    expect(banner()).toHaveTextContent("Which N's Zorua got the Binding Mochi?")
    fireEvent.click(screen.getAllByRole('button', { name: /, an option to pick$/ })[0])
    fireEvent.click(screen.getByRole('button', { name: 'Confirm' }))
    fireEvent.click(within(banner()).getByRole('button', { name: 'Next' }))
    expect(banner()).toHaveTextContent(prompt)
    expect(banner()).toHaveTextContent(/2 of \d/)
    // Asked on the board: no options panel, nothing to fold.
    expect(screen.queryByRole('region', { name: prompt })).toBeNull()
    expect(screen.queryByRole('region', { name: 'Options' })).toBeNull()

    // The options are Teal Mask Ogerpon ex holding the Energy; Mega Venusaur ex isn't one.
    const options = () => screen.getAllByRole('button', { name: /, an option to pick$/ })
    expect(options().length).toBeGreaterThanOrEqual(2)
    for (const o of options()) expect(o).toHaveAccessibleName(/^Bench: Teal Mask Ogerpon ex/)
    const venusaur = screen.getByRole('button', { name: /^Active: Mega Venusaur ex/ })
    expect(venusaur).not.toHaveAccessibleName(/an option to pick|your pick/)
    fireEvent.click(venusaur)
    expect(screen.queryByRole('button', { name: 'Confirm' })).toBeNull()
    fireEvent.click(screen.getByRole('button', { name: 'Close' }))

    // Tapping an option and confirming answers it.
    const next = () => within(banner()).getByRole('button', { name: /^(Next|Finish)$/ })
    expect(next()).toBeDisabled()
    fireEvent.click(options()[0])
    fireEvent.click(screen.getByRole('button', { name: 'Confirm' }))
    expect(screen.getByRole('button', { name: /, your pick$/ })).toHaveAccessibleName(
      /^Bench: Teal Mask Ogerpon ex/,
    )
    expect(next()).toBeEnabled()
  })

  it("asks the opponent's prints first, picking one or more", async () => {
    renderReplay()
    const live = await screen.findByRole('region', { name: 'Import from PTCG Live' })
    pickSample(live, /Mega Lucario/)
    fireEvent.click(within(live).getByRole('button', { name: 'Import' }))
    await startQuestions()

    const prompt = 'Which Charcadet prints did the opponent play?'
    await screen.findByRole('region', { name: 'Import question' })
    const banner = () => screen.getByRole('region', { name: 'Import question' })
    expect(banner()).toHaveTextContent(prompt)
    expect(banner()).toHaveTextContent(/1 of \d/)
    const next = () => within(banner()).getByRole('button', { name: 'Next' })
    expect(next()).toBeDisabled()

    // A tap opens the close-up; its button adds the print, and again removes it.
    const panel = () => screen.getByRole('region', { name: prompt })
    const options = within(panel()).getAllByRole('button', { name: /^Charcadet/ })
    expect(options).toHaveLength(5)
    fireEvent.click(options[0])
    fireEvent.click(screen.getByRole('button', { name: 'Add' }))
    expect(within(panel()).getAllByRole('button', { name: /, picked$/ })).toHaveLength(1)
    expect(next()).toBeEnabled()
    fireEvent.click(within(panel()).getAllByRole('button', { name: /^Charcadet/ })[1])
    fireEvent.click(screen.getByRole('button', { name: 'Add' }))
    fireEvent.click(within(panel()).getAllByRole('button', { name: /^Charcadet/ })[1])
    fireEvent.click(screen.getByRole('button', { name: 'Remove' }))
    expect(within(panel()).getAllByRole('button', { name: /, picked$/ })).toHaveLength(1)

    // One print settles every Charcadet: the next question is about something else.
    fireEvent.click(next())
    expect(banner()).toHaveTextContent(/2 of \d/)
    expect(banner()).not.toHaveTextContent('Charcadet')
  })
  it('checks the prints you pick against the whole game, and lists them newest first', async () => {
    renderReplay()
    const live = await screen.findByRole('region', { name: 'Import from PTCG Live' })
    pickSample(live, /dialogs/)
    fireEvent.click(within(live).getByRole('button', { name: 'Import' }))
    await startQuestions()

    const prompt = 'Which Charcadet prints did the opponent play?'
    const banner = await screen.findByRole('region', { name: 'Import question' })
    expect(banner).toHaveTextContent(prompt)
    const next = () => within(banner).getByRole('button', { name: 'Next' })
    const panel = () => screen.getByRole('region', { name: prompt })
    const option = (label: string) =>
      within(panel()).getByRole('button', { name: new RegExp(`^Charcadet \\(${label}\\)`) })
    const labels = within(panel())
      .getAllByRole('button', { name: /^Charcadet/ })
      .map((b) => /\(([^)]+)\)/.exec(b.getAttribute('aria-label')!)![1])
    // Newest set first (Phantasmal Flames before Surging Sparks before Stellar Crown).
    expect(labels.indexOf('PFL 19')).toBeLessThan(labels.indexOf('SSP 32'))
    expect(labels.indexOf('SSP 32')).toBeLessThan(labels.indexOf('SCR 29'))

    // Cosmic Beam's 70 damage Knocked Out a Charcadet, so an 80 HP print alone can't be it.
    fireEvent.click(option('SSP 33'))
    fireEvent.click(screen.getByRole('button', { name: 'Add' }))
    expect(next()).toBeDisabled()
    expect(panel()).toHaveTextContent("The game doesn't fit with only these")
    fireEvent.click(option('SSP 32'))
    fireEvent.click(screen.getByRole('button', { name: 'Add' }))
    expect(next()).toBeEnabled()
    expect(panel()).not.toHaveTextContent("The game doesn't fit")
  })

  it('skips a question with the first options that make a valid game', async () => {
    renderReplay()
    const live = await screen.findByRole('region', { name: 'Import from PTCG Live' })
    pickSample(live, /dialogs/)
    fireEvent.click(within(live).getByRole('button', { name: 'Import' }))
    await startQuestions()
    const prompt = 'Which Charcadet prints did the opponent play?'
    await screen.findByRole('region', { name: 'Import question' })
    const banner = () => screen.getByRole('region', { name: 'Import question' })
    const skip = () => within(banner()).getByRole('button', { name: 'Skip' })
    expect(skip()).toHaveAccessibleDescription(/first options that make a valid game/)
    const shown = within(screen.getByRole('region', { name: prompt }))
      .getAllByRole('button', { name: /^Charcadet/ })
      .map((b) => b.getAttribute('aria-label')!)

    // Prints: the first one shown, then the next ones until the game fits; then on.
    fireEvent.click(skip())
    expect(banner()).toHaveTextContent(/2 of \d/)
    expect(banner()).not.toHaveTextContent('Charcadet')
    fireEvent.click(within(banner()).getByRole('button', { name: 'Back' }))
    const picked = within(screen.getByRole('region', { name: prompt }))
      .getAllByRole('button', { name: /, picked$/ })
      .map((b) => b.getAttribute('aria-label')!.replace(', picked', ''))
    expect(picked).toEqual(shown.slice(0, picked.length))
    expect(within(banner()).getByRole('button', { name: 'Next' })).toBeEnabled()

    // A card question: its first option, then on.
    fireEvent.click(within(banner()).getByRole('button', { name: 'Next' }))
    const at = Number(/(\d+) of \d+/.exec(banner().textContent!)![1])
    fireEvent.click(skip())
    expect(banner()).toHaveTextContent(new RegExp(`${at + 1} of \\d+|What were your prize cards`))
  })

  it('shows your prizes face down until your first deck search', async () => {
    await importFestivalLead()

    const caption = () => document.querySelector('.caption')!.textContent!
    const you = () => screen.getByRole('region', { name: 'You' })
    const opponent = () => screen.getByRole('region', { name: 'Opponent' })
    /** The names in a player's prize list, and whether it mentions order (prizes have none). */
    const prizeList = (area: HTMLElement) => {
      fireEvent.click(within(area).getByRole('button', { name: /^Prizes: / }))
      const list = screen.getByRole('dialog')
      const names = within(list)
        .getAllByRole('button', { name: /^(\d+ × )?\w/ })
        .map((b) => b.getAttribute('aria-label'))
        .filter((n) => n !== 'Close')
      const orderNotKnown = within(list).queryByText('Order not known') !== null
      fireEvent.click(within(list).getByRole('button', { name: 'Close' }))
      return { names, orderNotKnown }
    }

    // Setting them out names none, in the log either.
    fireEvent.keyDown(window, { key: 'Home' })
    while (!caption().includes('Set out Prize cards'))
      fireEvent.keyDown(window, { key: 'ArrowRight' })
    fireEvent.click(screen.getByRole('button', { name: 'Log' }))
    const log = screen.getByRole('dialog', { name: 'Log' })
    expect(log).toHaveTextContent('Prizes: 6 unknown cards')
    expect(log).not.toHaveTextContent(/Prizes: (Dipplin|Thwackey|Switch|Sacred Ash|Lillie)/)
    fireEvent.click(within(log).getByRole('button', { name: 'Close' }))

    while (!caption().includes('Play Ultra Ball')) fireEvent.keyDown(window, { key: 'ArrowRight' })
    fireEvent.keyDown(window, { key: 'ArrowLeft' })
    // Before it, your prize list is Not seen yet, and the 6 cards themselves, face down.
    expect(prizeList(you()).names).toContain('6 × Unknown')

    fireEvent.keyDown(window, { key: 'ArrowRight' })
    const after = prizeList(you())
    expect(after.orderNotKnown).toBe(false)
    expect([...after.names].sort()).toEqual(
      ['Dipplin', "Lillie's Determination", 'Sacred Ash', 'Switch', '2 × Thwackey'].sort(),
    )
    expect(prizeList(opponent())).toEqual({ names: ['6 × Unknown'], orderNotKnown: false })
  })

  it('lists your deck and prizes as Not seen yet until your first deck search', async () => {
    await importFestivalLead()
    const caption = () => document.querySelector('.caption')!.textContent!
    const you = () => screen.getByRole('region', { name: 'You' })
    /** A pile's list: its title, section headings and lines, and card names. */
    const list = (button: RegExp) => {
      fireEvent.click(within(you()).getByRole('button', { name: button }))
      const dialog = screen.getByRole('dialog')
      const out = {
        title: within(dialog).getByRole('heading', { level: 2 }).textContent,
        headings: within(dialog)
          .queryAllByRole('heading', { level: 3 })
          .map((h) => h.textContent),
        lines: [...dialog.querySelectorAll('.list-line')].map((p) => p.textContent),
        names: within(dialog)
          .getAllByRole('button', { name: /^(\d+ × )?\w/ })
          .map((b) => b.getAttribute('aria-label'))
          .filter((n) => n !== 'Close'),
      }
      fireEvent.click(within(dialog).getByRole('button', { name: 'Close' }))
      return out
    }

    // Just before the Ultra Ball: 8 cards in your opening hand (one for the opponent's
    // mulligan) and Grookey drawn: 51 cards in your deck or prizes.
    fireEvent.keyDown(window, { key: 'Home' })
    while (!caption().includes('Play Ultra Ball')) fireEvent.keyDown(window, { key: 'ArrowRight' })
    fireEvent.keyDown(window, { key: 'ArrowLeft' })
    const deck = list(/^Deck: /)
    expect(deck.title).toBe('Not seen yet')
    expect(deck.headings).toEqual([])
    // No known top or bottom: the order not being known goes without saying.
    expect(deck.lines).toEqual(['51 cards: 45 in your deck, 6 in your prizes'])
    // Your opening hand had 1 of 4 Lillie's Determination; the Switch is a prize, unseen.
    expect(deck.names).toContain("3 × Lillie's Determination")
    expect(deck.names).toContain('Switch')
    // The prize list shows the same group, and the face-down cards, which can be named.
    expect(list(/^Prizes: /)).toEqual({
      ...deck,
      headings: ['Face down'],
      names: [...deck.names, '6 × Unknown'],
    })

    // From the search on, the deck and the prizes are known, each under one title.
    fireEvent.keyDown(window, { key: 'ArrowRight' })
    const known = list(/^Deck: /)
    expect(known.title).toBe('Known in your deck (44)')
    expect(known.headings).toEqual([])
    expect(known.lines).toEqual([])
    expect(known.names).not.toContain('Switch')
    const prized = list(/^Prizes: /)
    expect(prized.title).toBe('Known in your prizes (6)')
    expect(prized.lines).toEqual([])
    expect(prized.names).toContain('Switch')
  })

  it('after your first deck search, counts prizes the log never names as Known in your deck', async () => {
    // Mega Lucario vs Ceruledge, the prize question skipped: the log names the 4 prizes you
    // took (Hariyama, Riolu, Ultra Ball, Basic Fighting Energy), never the other 2.
    renderReplay()
    const live = await screen.findByRole('region', { name: 'Import from PTCG Live' })
    pickSample(live, /Mega Lucario/)
    fireEvent.click(within(live).getByRole('button', { name: 'Import' }))
    await startQuestions()
    await screen.findByRole('region', { name: 'Import question' })
    const banner = () => screen.getByRole('region', { name: 'Import question' })
    const charcadet = 'Which Charcadet prints did the opponent play?'
    expect(banner()).toHaveTextContent(charcadet)
    fireEvent.click(
      within(screen.getByRole('region', { name: charcadet })).getByRole('button', {
        name: /^Charcadet \(SSP 32\)/,
      }),
    )
    fireEvent.click(screen.getByRole('button', { name: 'Add' }))
    fireEvent.click(within(banner()).getByRole('button', { name: 'Next' }))
    // The rest happen after your turn 2: any option that fits.
    while (!banner().textContent!.includes('What were your prize cards?'))
      fireEvent.click(within(banner()).getByRole('button', { name: 'Skip' }))
    fireEvent.click(within(banner()).getByRole('button', { name: 'Finish' }))
    await finished()

    const caption = () => document.querySelector('.caption')!.textContent!
    const you = () => screen.getByRole('region', { name: 'You' })
    /** A pile's list: its title, each section's heading and lines, and card names. */
    const list = (button: RegExp) => {
      fireEvent.click(within(you()).getByRole('button', { name: button }))
      const dialog = screen.getByRole('dialog')
      const out = {
        title: within(dialog).getByRole('heading', { level: 2 }).textContent,
        sections: [...dialog.querySelectorAll('.list-section')].map((s) => ({
          heading: s.querySelector('h3')?.textContent,
          lines: [...s.querySelectorAll('.list-line')].map((l) => l.textContent),
          names: within(s as HTMLElement)
            .queryAllByRole('button')
            .map((b) => b.getAttribute('aria-label')),
        })),
      }
      fireEvent.click(within(dialog).getByRole('button', { name: 'Close' }))
      return out
    }
    const yours = (text: string) => !caption().startsWith('Opponent') && caption().includes(text)

    // Your turn 2: the second Ultra Ball, then Cosmic Beam.
    fireEvent.keyDown(window, { key: 'Home' })
    while (!yours('Play Ultra Ball')) fireEvent.keyDown(window, { key: 'ArrowRight' })
    fireEvent.keyDown(window, { key: 'ArrowRight' })
    while (!yours('Play Ultra Ball')) fireEvent.keyDown(window, { key: 'ArrowRight' })
    while (!yours('Cosmic Beam')) fireEvent.keyDown(window, { key: 'ArrowRight' })

    // 27 cards in your deck and your 2 unnamed prizes, one group: like the solver, the deck
    // counts the prizes the log never names as available.
    const deck = list(/^Deck: /)
    expect(deck.title).toBe('Known in your deck (29)')
    expect(deck.sections).toHaveLength(1)
    const [pool] = deck.sections
    expect(pool.heading).toBeUndefined()
    expect(pool.lines).toEqual(["Includes 2 prizes the log doesn't name"])
    expect(pool.names).toContain('5 × Basic Fighting Energy')
    expect(pool.names).toContain('2 × Mega Lucario ex')
    expect(pool.names).toContain('Hariyama')
    expect(JSON.stringify(deck)).not.toMatch(/Not seen yet|deck or prizes/)

    // Your prizes: one group, the 4 the log names face up and 2 face down.
    const prizes = list(/^Prizes: /)
    expect(prizes.title).toBe('Known in your prizes (6)')
    expect(prizes.sections).toHaveLength(1)
    expect(prizes.sections[0].lines).toEqual([])
    expect([...prizes.sections[0].names].sort()).toEqual(
      ['2 × Unknown', 'Basic Fighting Energy', 'Hariyama', 'Riolu', 'Ultra Ball'].sort(),
    )
  })

  it("lists what you knew of the opponent's deck: In their deck or hand, Seen this game", async () => {
    // Festival Lead: the opponent's mulligan shows Lillie's Determination, three Buddy-Buddy
    // Poffin, Basic Darkness Energy, Cyrano and Poké Pad, shuffled back. On their turn 1
    // they play Lillie's Determination, then Poké Pad finds N's Zorua, played to the Bench.
    await importFestivalLead()
    const caption = () => document.querySelector('.caption')!.textContent!
    const opponent = () => screen.getByRole('region', { name: 'Opponent' })
    const stepTo = (text: string) => {
      while (!caption().includes(text)) fireEvent.keyDown(window, { key: 'ArrowRight' })
    }
    /** The opponent's deck list: its title, and each section's heading, lines and names. */
    const deckList = () => {
      fireEvent.click(within(opponent()).getByRole('button', { name: /^Deck: / }))
      const dialog = screen.getByRole('dialog')
      const title = within(dialog).getByRole('heading', { level: 2 }).textContent
      const sections = [...dialog.querySelectorAll('.list-section')].map((s) => ({
        heading: s.querySelector('h3')?.textContent,
        lines: [...s.querySelectorAll('.list-line')].map((l) => l.textContent),
        names: within(s as HTMLElement)
          .queryAllByRole('button')
          .map((b) => b.getAttribute('aria-label'))
          .sort(),
      }))
      fireEvent.click(within(dialog).getByRole('button', { name: 'Close' }))
      return { title, sections }
    }
    const group = (list: ReturnType<typeof deckList>, heading: string) =>
      list.sections.find((s) => s.heading === heading)?.names ?? []

    // Nothing known yet: only the count.
    fireEvent.keyDown(window, { key: 'Home' })
    expect(deckList()).toEqual({
      title: 'Deck (60)',
      sections: [{ heading: undefined, lines: [], names: [] }],
    })

    stepTo('Mulligan')
    const seven = [
      '3 × Buddy-Buddy Poffin',
      'Basic Darkness Energy',
      'Cyrano',
      "Lillie's Determination",
      'Poké Pad',
    ]
    const mulligan = deckList()
    expect(mulligan.title).toMatch(/^Deck \(\d+\)$/)
    expect(mulligan.sections).toEqual([
      { heading: 'In their deck or hand', lines: [], names: seven },
      { heading: 'Seen this game', lines: [], names: seven },
    ])

    stepTo("Opponent: Play Lillie's Determination")
    const afterLillie = deckList()
    expect(group(afterLillie, 'In their deck or hand')).not.toContain("Lillie's Determination")
    expect(group(afterLillie, 'Seen this game')).toContain("Lillie's Determination")

    // Poké Pad's search: N's Zorua face up in their hand strip and in the list.
    stepTo('Opponent: Play Poké Pad')
    expect(
      within(opponent()).getByRole('button', { name: /^Hand: .*N's Zorua/ }),
    ).toBeInTheDocument()
    expect(group(deckList(), 'In their deck or hand')).toContain("N's Zorua")
    stepTo("Opponent: Bench N's Zorua")
    const played = deckList()
    expect(group(played, 'In their deck or hand')).not.toContain("N's Zorua")
    expect(group(played, 'Seen this game')).toContain("N's Zorua")

    // Their prizes stay face down.
    fireEvent.click(within(opponent()).getByRole('button', { name: /^Prizes: / }))
    const prizes = screen.getByRole('dialog')
    expect(within(prizes).getByRole('button', { name: '6 × Unknown' })).toBeInTheDocument()
    fireEvent.click(within(prizes).getByRole('button', { name: 'Close' }))
  })
})
