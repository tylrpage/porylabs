import { render, screen, within } from '@testing-library/react'
import { MemoryRouter } from 'react-router'
import { describe, expect, it, vi } from 'vitest'
import { fixtureFetch } from './cards/fixture.ts'
import App from './App.tsx'

function renderAt(path: string) {
  return render(
    <MemoryRouter initialEntries={[path]}>
      <App />
    </MemoryRouter>,
  )
}

describe('site shell', () => {
  it('shows the disclaimer on every page', () => {
    for (const path of ['/', '/about', '/no-such-page']) {
      const { unmount } = renderAt(path)
      expect(screen.getByText(/not affiliated with/i)).toBeInTheDocument()
      unmount()
    }
  })

  it('renders the about page', () => {
    renderAt('/about')
    expect(screen.getByRole('heading', { level: 1, name: 'About' })).toBeInTheDocument()
  })

  it("About's privacy note: only a report you send leaves your browser, and what it keeps", () => {
    renderAt('/about')
    const privacy = screen.getByRole('heading', { level: 2, name: 'Privacy' }).nextElementSibling
    expect(privacy).toHaveTextContent(
      'Nothing you do here leaves your browser unless you press Send report',
    )
    expect(privacy).toHaveTextContent('No account, name or IP address is kept with a report')
  })

  it('has Studies and About in the nav, and nothing else', () => {
    renderAt('/about')
    const nav = screen.getByRole('navigation', { name: 'Main' })
    expect(
      within(nav)
        .getAllByRole('link')
        .map((a) => a.textContent),
    ).toEqual(['Studies', 'About'])
  })

  it('sends /replay home, and still opens /deck and /odds by address', async () => {
    vi.stubGlobal('fetch', vi.fn(fixtureFetch()))
    const replay = renderAt('/replay')
    expect(await screen.findByRole('heading', { name: 'Your Studies' })).toBeInTheDocument()
    replay.unmount()
    const deck = renderAt('/deck')
    expect(await screen.findByLabelText('Decklist')).toBeInTheDocument()
    deck.unmount()
    renderAt('/odds')
    expect(await screen.findByLabelText('Decklist')).toBeInTheDocument()
  })

  it('renders a 404 for unknown routes', () => {
    renderAt('/no-such-page')
    expect(screen.getByRole('heading', { name: /not found/i })).toBeInTheDocument()
  })
})
