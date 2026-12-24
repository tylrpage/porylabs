// The Analysis tab on imported Live games (docs/replay-viewer.md, The Analysis tab, A result),
// with the solver's runs stubbed (a fake Worker; the test answers). Real card data, support
// data listing no cards. A file of its own, since the card data loads once per file.
import { fireEvent, screen, within } from '@testing-library/react'
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import { fixtureFetch } from '../cards/fixture.ts'
import { answer, FakeWorker, running } from '../game/fakeAnalysisWorker.ts'
import { loadSolver, type GameRecord } from '../game/solver.ts'
import wasmDataUrl from '../game/wasm/porylabs_solver_bg.wasm?inline'
import cardsJson from '../../public/data/cards.json?raw'
import { finished, forgetSaved, openReplay } from './replayTestPage.tsx'

beforeAll(async () => {
  const bytes = Uint8Array.from(atob(wasmDataUrl.slice(wasmDataUrl.indexOf(',') + 1)), (c) =>
    c.charCodeAt(0),
  )
  await loadSolver(bytes)
})

beforeEach(() => {
  FakeWorker.all = []
  forgetSaved()
  vi.stubGlobal('fetch', vi.fn(fixtureFetch(cardsJson)))
})

afterEach(() => {
  vi.unstubAllGlobals()
})

const pickSample = (zone: HTMLElement, name: RegExp) => {
  const select = within(zone).getByRole('combobox', { name: 'Sample' }) as HTMLSelectElement
  const option = within(select).getByRole('option', { name }) as HTMLOptionElement
  fireEvent.change(select, { target: { value: option.value } })
}

const banner = () => screen.getByRole('region', { name: 'Import question' })

/** Festival Lead, as played: fill in the sixth prize as Switch. */
/** Past the intro, to the first question. */
const startQuestions = async () =>
  fireEvent.click(await screen.findByRole('button', { name: 'Start' }))

async function importFestivalLead() {
  openReplay()
  const live = await screen.findByRole('region', { name: 'Import from PTCG Live' })
  pickSample(live, /Festival Lead/)
  fireEvent.click(within(live).getByRole('button', { name: 'Import' }))
  await startQuestions()
  await screen.findByRole('region', { name: 'Import question' })
  fireEvent.click(screen.getByRole('button', { name: 'Unknown prize. Fill it in' }))
  const choose = screen.getByRole('region', { name: 'What was this prize?' })
  fireEvent.click(within(choose).getByRole('button', { name: /^Switch/ }))
  fireEvent.click(screen.getByRole('button', { name: 'Confirm' }))
  fireEvent.click(within(banner()).getByRole('button', { name: 'Finish' }))
  await finished()
  // The import ran on the main thread (no Worker); analysis runs go to the fake one.
  vi.stubGlobal('Worker', FakeWorker)
}

/** Mega Lucario vs Ceruledge, the prize question skipped: the log never names 2 of your
 *  prizes. */
async function importMegaLucarioSkipped() {
  openReplay()
  const live = await screen.findByRole('region', { name: 'Import from PTCG Live' })
  pickSample(live, /Mega Lucario/)
  fireEvent.click(within(live).getByRole('button', { name: 'Import' }))
  await startQuestions()
  await screen.findByRole('region', { name: 'Import question' })
  const charcadet = 'Which Charcadet prints did the opponent play?'
  fireEvent.click(
    within(screen.getByRole('region', { name: charcadet })).getByRole('button', {
      name: /^Charcadet \(SSP 32\)/,
    }),
  )
  fireEvent.click(screen.getByRole('button', { name: 'Add' }))
  fireEvent.click(within(banner()).getByRole('button', { name: 'Next' }))
  while (!banner().textContent!.includes('What were your prize cards?'))
    fireEvent.click(within(banner()).getByRole('button', { name: 'Skip' }))
  fireEvent.click(within(banner()).getByRole('button', { name: 'Finish' }))
  await finished()
  // The import ran on the main thread (no Worker); analysis runs go to the fake one.
  vi.stubGlobal('Worker', FakeWorker)
}

const caption = () => document.querySelector('.caption')!.textContent!
/** Steps forward from the start to the first action whose caption matches. */
function goTo(match: (caption: string) => boolean) {
  fireEvent.keyDown(window, { key: 'Home' })
  while (!match(caption())) fireEvent.keyDown(window, { key: 'ArrowRight' })
}
const yours = (text: string) => (c: string) => c.startsWith('You') && c.includes(text)

const openAnalysis = () => {
  fireEvent.click(screen.getByRole('button', { name: 'Calculate' }))
  return screen.getByRole('dialog', { name: 'Calculate' })
}

function findOdds(sheet: HTMLElement, card: string) {
  const select = within(sheet).getByRole('combobox', { name: 'Card or group' })
  const option = within(select).getByRole('option', { name: card }) as HTMLOptionElement
  fireEvent.change(select, { target: { value: option.value } })
  fireEvent.click(within(sheet).getByRole('button', { name: 'Find odds' }))
}

describe('the Analysis tab on an import', () => {
  it('takes no goals while the import is still at its questions', async () => {
    openReplay()
    const live = await screen.findByRole('region', { name: 'Import from PTCG Live' })
    pickSample(live, /Festival Lead/)
    fireEvent.click(within(live).getByRole('button', { name: 'Import' }))
    await startQuestions()
    await screen.findByRole('region', { name: 'Import question' })
    const sheet = openAnalysis()
    expect(sheet).toHaveTextContent('Calculate opens once the import is finished')
    expect(within(sheet).queryByRole('button', { name: 'Find odds' })).toBeNull()
  })

  it("says it runs on your turns at the opponent's, with a button to your nearest turn", async () => {
    await importFestivalLead()
    goTo((c) => c.startsWith('Opponent') && c.includes('Start turn'))
    const sheet = openAnalysis()
    expect(sheet).toHaveTextContent('Calculate works on your turns')
    expect(within(sheet).queryByRole('button', { name: 'Find odds' })).toBeNull()
    const jump = within(sheet).getByRole('button', { name: /^Go to your turn \d+$/ })
    fireEvent.click(jump)
    expect(caption()).not.toMatch(/^Opponent/)
    expect(within(sheet).getByRole('button', { name: 'Find odds' })).toBeInTheDocument()
  })

  it('runs an In hand goal set mid-turn from that node, with your knowledge', async () => {
    await importFestivalLead()
    goTo(yours('Play Ultra Ball'))
    const sheet = openAnalysis()
    findOdds(sheet, 'Switch')
    const [{ job }] = running()
    const record = JSON.parse(job.record) as GameRecord
    expect(record.viewpoint).toBe(0)
    const action = record.nodes[job.node!].action
    expect(action).toMatchObject({ type: 'playCard', player: 0 })
    answer({ kind: 'odds', odds: 0.374 })
    const [card] = within(sheet).getAllByRole('article')
    expect(card).toHaveTextContent('At least 1 Switch in hand')
    expect(card).toHaveTextContent('37%')
    // Every card is supported and reviewed, and the log names your prizes.
    expect(card).not.toHaveTextContent(/Unsupported|reviewed|the log doesn't name/)
  })

  it('at "End turn" it is off, with a button to that turn', async () => {
    await importFestivalLead()
    goTo(yours('End turn'))
    const sheet = openAnalysis()
    expect(sheet).toHaveTextContent('Calculate works on your turns')
    expect(within(sheet).queryByRole('button', { name: 'Find odds' })).toBeNull()
    // One action before the end it isn't.
    fireEvent.keyDown(window, { key: 'ArrowLeft' })
    expect(within(sheet).getByRole('button', { name: 'Find odds' })).toBeInTheDocument()
    fireEvent.keyDown(window, { key: 'ArrowRight' })
    fireEvent.click(within(sheet).getByRole('button', { name: /^Go to your turn \d+$/ }))
    expect(caption()).toMatch(/^You.*Start turn/)
    expect(within(sheet).getByRole('button', { name: 'Find odds' })).toBeInTheDocument()
  })

  it("says when the odds count prizes the log doesn't name as in your deck", async () => {
    await importMegaLucarioSkipped()
    goTo(yours('Cosmic Beam'))
    const sheet = openAnalysis()
    findOdds(sheet, 'Riolu')
    answer({ kind: 'odds', odds: 0.5 })
    expect(within(sheet).getAllByRole('article')[0]).toHaveTextContent(
      "Includes 2 prizes the log doesn't name: the odds count them as in your deck.",
    )
  })
})
