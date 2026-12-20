// The first-visit welcome: shown until Sick! or ✕ closes it, then never again.
import { fireEvent, render, screen } from '@testing-library/react'
import { MemoryRouter } from 'react-router'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import WelcomeDialog, { WELCOMED_KEY } from './WelcomeDialog.tsx'

vi.unmock('./WelcomeDialog.tsx')

const show = () =>
  render(
    <MemoryRouter>
      <WelcomeDialog />
    </MemoryRouter>,
  )

beforeEach(() => localStorage.removeItem(WELCOMED_KEY))

describe('the welcome dialog', () => {
  it('shows on a first visit, with links to About, an import and the sample', () => {
    show()
    expect(screen.getByRole('heading', { name: 'Welcome!' })).toBeInTheDocument()
    expect(screen.getByRole('link', { name: 'About' })).toHaveAttribute('href', '/about')
    expect(
      screen.getByRole('link', { name: /import one of your PTCG Live games/ }),
    ).toHaveAttribute('href', '/replay/new')
    expect(screen.getByRole('link', { name: /open the sample Replay/ })).toHaveAttribute(
      'href',
      '/',
    )
  })

  it.each(['Sick!', 'Close'])('closes for good with %s', (name) => {
    const { unmount } = show()
    fireEvent.click(screen.getByRole('button', { name }))
    expect(screen.queryByRole('heading', { name: 'Welcome!' })).not.toBeInTheDocument()
    unmount()
    show()
    expect(screen.queryByRole('heading', { name: 'Welcome!' })).not.toBeInTheDocument()
  })

  it('stays until closed', () => {
    const { unmount } = show()
    unmount()
    show()
    expect(screen.getByRole('heading', { name: 'Welcome!' })).toBeInTheDocument()
  })
})
