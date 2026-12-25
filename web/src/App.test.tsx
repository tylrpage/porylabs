import { fireEvent, render, screen, within } from '@testing-library/react'
import { MemoryRouter } from 'react-router'
import { afterEach, describe, expect, it, vi } from 'vitest'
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
  afterEach(() => vi.unstubAllEnvs())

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

  it("About's privacy note: only a report you send or a link you create leaves your browser", () => {
    renderAt('/about')
    const privacy = screen.getByRole('heading', { level: 2, name: 'Privacy' }).nextElementSibling
    expect(privacy).toHaveTextContent(
      'Nothing you do here leaves your browser unless you send a report or create a replay share link.',
    )
    expect(privacy?.nextElementSibling).toHaveTextContent(
      'Create link uploads a copy of the Replay that anyone with the link can open. It is kept until you stop sharing it; no account, name, or IP address is kept with it.',
    )
  })

  it("the header's Report opens the Report dialog, which sends only what you write", async () => {
    renderAt('/')
    const header = screen.getByRole('banner')
    fireEvent.click(within(header).getByRole('button', { name: 'Report' }))
    const dialog = await screen.findByRole('dialog', { name: 'Report a problem or share feedback' })
    expect(
      within(dialog)
        .getAllByRole('listitem')
        .map((li) => li.textContent),
    ).toEqual(["The site's version"])
  })

  it("Report says on hover it's for feedback too; a suggestion or other asks what's on your mind", async () => {
    renderAt('/')
    const button = within(screen.getByRole('banner')).getByRole('button', { name: 'Report' })
    expect(button).toHaveAccessibleDescription('Report a problem or share feedback')
    expect(button).not.toHaveAttribute('title')
    fireEvent.click(button)
    const dialog = await screen.findByRole('dialog', { name: 'Report a problem or share feedback' })
    const kind = within(dialog).getByRole('combobox', { name: 'What kind?' })
    expect(within(dialog).getByRole('textbox', { name: 'What went wrong?' })).toBeInTheDocument()
    for (const other of ['suggestion', 'other']) {
      fireEvent.change(kind, { target: { value: other } })
      expect(within(dialog).getByRole('textbox', { name: "What's on your mind?" })).toHaveAttribute(
        'placeholder',
        "What's on your mind?",
      )
    }
  })

  it("About's Report button, in its text, opens the same dialog", async () => {
    renderAt('/about')
    const feedback = screen.getByRole('heading', {
      level: 2,
      name: 'Feedback, Reports, and Community',
    }).nextElementSibling as HTMLElement
    fireEvent.click(within(feedback).getByRole('button', { name: 'Report' }))
    expect(
      await screen.findByRole('dialog', { name: 'Report a problem or share feedback' }),
    ).toBeInTheDocument()
  })

  it('links the Discord from the header, the footer and About', () => {
    renderAt('/about')
    const invite = 'https://discord.gg/rW6bq4uwzd'
    for (const place of ['banner', 'contentinfo'])
      expect(
        within(screen.getByRole(place)).getByRole('link', { name: 'Join our Discord' }),
      ).toHaveAttribute('href', invite)
    expect(
      within(screen.getByRole('main')).getByRole('link', { name: 'our Discord' }),
    ).toHaveAttribute('href', invite)
  })

  it('has Replays and About in the nav, and nothing else', () => {
    renderAt('/about')
    const nav = screen.getByRole('navigation', { name: 'Main' })
    expect(
      within(nav)
        .getAllByRole('link')
        .map((a) => a.textContent),
    ).toEqual(['Replays', 'About'])
  })

  it('opens Decklist drilling by its address', async () => {
    renderAt('/decklist-drilling')
    // The page is split off, so it loads first.
    expect(
      await screen.findByRole('heading', { level: 1, name: 'Decklist drilling' }),
    ).toBeInTheDocument()
  })

  it('has Decklist drilling on the live site, but not the page to try any daily', async () => {
    vi.stubEnv('DEV', false)
    // Which pages there are is settled when the app loads.
    vi.resetModules()
    const { default: Live } = await import('./App.tsx')
    const at = (path: string) =>
      render(
        <MemoryRouter initialEntries={[path]}>
          <Live />
        </MemoryRouter>,
      )
    const dev = at('/dev/decklist-drilling')
    expect(screen.getByRole('heading', { name: /not found/i })).toBeInTheDocument()
    dev.unmount()
    for (const path of ['/decklist-drilling', '/decklist-drilling/endless']) {
      const page = at(path)
      expect(
        await screen.findByRole('heading', { level: 1, name: 'Decklist drilling' }),
        path,
      ).toBeInTheDocument()
      page.unmount()
    }
  })

  it('links to Decklist drilling from no other page', () => {
    for (const path of ['/', '/about', '/deck', '/odds', '/no-such-page']) {
      const { container, unmount } = renderAt(path)
      expect(container.innerHTML, path).not.toContain('decklist-drilling')
      unmount()
    }
  })

  it('sends /replay home, and still opens /deck and /odds by address', async () => {
    vi.stubGlobal('fetch', vi.fn(fixtureFetch()))
    const replay = renderAt('/replay')
    expect(await screen.findByRole('heading', { name: 'Your Replays' })).toBeInTheDocument()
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
