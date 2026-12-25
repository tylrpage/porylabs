// The first-visit welcome: shown until Sick or ✕ closes it, then never again.
import { fireEvent, render, screen } from '@testing-library/react'
import { Link, MemoryRouter } from 'react-router'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import WelcomeDialog, { WELCOMED_KEY } from './WelcomeDialog.tsx'

vi.unmock('./WelcomeDialog.tsx')

const show = (path = '/') =>
  render(
    <MemoryRouter initialEntries={[path]}>
      <WelcomeDialog />
      <Link to="/">Home</Link>
    </MemoryRouter>,
  )

beforeEach(() => localStorage.removeItem(WELCOMED_KEY))

describe('the welcome dialog', () => {
  it('shows on a first visit, with a link to About', () => {
    show()
    expect(screen.getByRole('heading', { name: 'Welcome!' })).toBeInTheDocument()
    expect(screen.getByRole('link', { name: 'About' })).toHaveAttribute('href', '/about')
  })

  it.each(['Sick', 'Close'])('closes for good with %s', (name) => {
    const { unmount } = show()
    fireEvent.click(screen.getByRole('button', { name }))
    expect(screen.queryByRole('heading', { name: 'Welcome!' })).not.toBeInTheDocument()
    unmount()
    show()
    expect(screen.queryByRole('heading', { name: 'Welcome!' })).not.toBeInTheDocument()
  })

  it('links the Discord, which closes it for good', () => {
    const { unmount } = show()
    const discord = screen.getByRole('link', { name: 'Join our Discord' })
    expect(discord).toHaveAttribute('href', 'https://discord.gg/rW6bq4uwzd')
    fireEvent.click(discord)
    unmount()
    show()
    expect(screen.queryByRole('heading', { name: 'Welcome!' })).not.toBeInTheDocument()
  })

  it.each(['/decklist-drilling', '/decklist-drilling/endless', '/dev/decklist-drilling'])(
    'waits on %s for the first other page (owner, 2026-12-24)',
    (path) => {
      show(path)
      expect(screen.queryByRole('heading', { name: 'Welcome!' })).not.toBeInTheDocument()
      fireEvent.click(screen.getByRole('link', { name: 'Home' }))
      expect(screen.getByRole('heading', { name: 'Welcome!' })).toBeInTheDocument()
    },
  )

  it('stays until closed', () => {
    const { unmount } = show()
    unmount()
    show()
    expect(screen.getByRole('heading', { name: 'Welcome!' })).toBeInTheDocument()
  })
})
