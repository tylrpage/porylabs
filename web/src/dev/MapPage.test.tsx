// The map page (/dev/map) end to end through the real WASM solver (no Worker under jsdom, so
// both runs go on the main thread), on the map's Switch board: Makuhita Active with no
// Energy, Riolu and another Makuhita Benched, Switch in the hand. The fixture,
// `map-switch-board.json`, is written by the solver's tests (`map_active.rs`, the dump
// snapshot test). Switch makes Riolu Active for sure: the map explores to 100%, and so does
// the site's solver.
import { fireEvent, render, screen, within } from '@testing-library/react'
import { MemoryRouter } from 'react-router'
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import App from '../App.tsx'
import { fixtureFetch } from '../cards/fixture.ts'
import { loadSolver } from '../game/solver.ts'
import wasmDataUrl from '../game/wasm/porylabs_solver_bg.wasm?inline'
import switchBoard from '../../../solver/tests/fixtures/map-switch-board.json?raw'
import cardsJson from '../../public/data/cards.json?raw'

beforeAll(async () => {
  const bytes = Uint8Array.from(atob(wasmDataUrl.slice(wasmDataUrl.indexOf(',') + 1)), (c) =>
    c.charCodeAt(0),
  )
  await loadSolver(bytes)
})

beforeEach(() => {
  vi.stubGlobal('fetch', vi.fn(fixtureFetch(cardsJson)))
})

afterEach(() => {
  vi.unstubAllEnvs()
})

function renderAt(path: string) {
  render(
    <MemoryRouter initialEntries={[path]}>
      <App />
    </MemoryRouter>,
  )
}

describe('the map page', () => {
  it('shows the map’s range, stop, line and dump beside the site’s odds', async () => {
    renderAt('/dev/map')
    fireEvent.change(await screen.findByLabelText('A Replay file or a game record (JSON)'), {
      target: { value: switchBoard },
    })
    fireEvent.click(screen.getByRole('button', { name: 'Open' }))
    // The last node of the record, in your turn 1.
    fireEvent.change(screen.getByLabelText(/Pokémon X/), { target: { value: 'Riolu' } })
    fireEvent.click(screen.getByRole('button', { name: 'Run' }))

    expect(await screen.findByRole('status', { name: 'Range' })).toHaveTextContent(/^100\.00%$/)
    expect(screen.getByRole('status', { name: 'Stop' })).toHaveTextContent(/^Explored/)
    expect(
      within(screen.getByRole('list', { name: 'Line' })).getByRole('listitem'),
    ).toHaveTextContent('Switch')
    expect(screen.getByLabelText('Dump')).toHaveTextContent('Riolu in the Active Spot')
    expect(await screen.findByRole('status', { name: 'Site odds' })).toHaveTextContent(/^100\.00%$/)
    // Every page carries the footer.
    expect(screen.getByText(/Source code/)).toBeInTheDocument()
  })

  it('is there in a production build too', async () => {
    vi.stubEnv('DEV', false)
    renderAt('/dev/map')
    expect(await screen.findByRole('heading', { name: /The map of ways/ })).toBeInTheDocument()
  })
})
