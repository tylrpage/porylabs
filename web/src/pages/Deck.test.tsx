import { fireEvent, render, screen } from '@testing-library/react'
import { MemoryRouter } from 'react-router'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import App from '../App.tsx'
import { fixtureFetch } from '../cards/fixture.ts'

beforeEach(() => {
  localStorage.clear()
  vi.stubGlobal('fetch', vi.fn(fixtureFetch()))
})

const renderAt = (path: string) =>
  render(
    <MemoryRouter initialEntries={[path]}>
      <App />
    </MemoryRouter>,
  )

describe('deck page', () => {
  it('parses a pasted list and shows sections and problems', async () => {
    renderAt('/deck')
    const box = await screen.findByLabelText('Decklist')
    fireEvent.change(box, {
      target: { value: '4 Dreepy TWM 128\n4 Ultra Ball SVI 196\n4 Mystery Card' },
    })
    expect(screen.getByText('8 cards')).toBeInTheDocument()
    expect(screen.getByRole('heading', { name: /Pokémon \(4\)/ })).toBeInTheDocument()
    expect(screen.getByRole('heading', { name: /Trainer \(4\)/ })).toBeInTheDocument()
    expect(screen.getByText(/Mystery Card isn't a known Standard-legal card/)).toBeInTheDocument()
    expect(screen.getByText(/needs exactly 60/)).toBeInTheDocument()
  })

  it('loads a deck from a share link', async () => {
    renderAt('/deck?d=2.4_TWM-128.56_SVE-5')
    expect(await screen.findByText('60 cards')).toBeInTheDocument()
    expect(screen.getByText('Valid Standard deck')).toBeInTheDocument()
    expect(screen.getByLabelText<HTMLTextAreaElement>('Decklist').value).toContain(
      '4 Dreepy TWM 128',
    )
  })

  it('Copy share link copies the address', async () => {
    const copied: string[] = []
    Object.defineProperty(navigator, 'clipboard', {
      configurable: true,
      value: { writeText: async (text: string) => void copied.push(text) },
    })
    renderAt('/deck?d=2.4_TWM-128.56_SVE-5')
    fireEvent.click(await screen.findByRole('button', { name: 'Copy share link' }))
    expect(await screen.findByRole('button', { name: 'Link copied' })).toBeVisible()
    expect(copied).toEqual([window.location.href])
  })

  it('a browser that refuses the clipboard: Copy share link says so and shows the link selected', async () => {
    Object.defineProperty(navigator, 'clipboard', {
      configurable: true,
      value: { writeText: () => Promise.reject(new DOMException('denied', 'NotAllowedError')) },
    })
    renderAt('/deck?d=2.4_TWM-128.56_SVE-5')
    fireEvent.click(await screen.findByRole('button', { name: 'Copy share link' }))
    expect(await screen.findByRole('alert')).toHaveTextContent(
      "Your browser didn't let porylabs copy the link. It's selected, so you can copy it yourself.",
    )
    const field = screen.getByRole<HTMLInputElement>('textbox', { name: 'Share link' })
    expect(field).toHaveValue(window.location.href)
    expect([field.selectionStart, field.selectionEnd]).toEqual([0, field.value.length])
  })

  it('keeps the list when leaving and coming back, and shares it with the odds page', async () => {
    const view = renderAt('/deck')
    fireEvent.change(await screen.findByLabelText('Decklist'), {
      target: { value: '4 Dreepy TWM 128' },
    })
    fireEvent.click(screen.getByRole('link', { name: 'About' }))
    await screen.findByRole('heading', { level: 1, name: 'About' })
    view.unmount()
    // The odds page isn't in the nav (M6.3): opened by address.
    const odds = renderAt('/odds')
    expect((await screen.findByLabelText<HTMLTextAreaElement>('Decklist')).value).toBe(
      '4 Dreepy TWM 128',
    )
    odds.unmount()

    // A fresh visit (reload) restores it too.
    renderAt('/deck')
    expect((await screen.findByLabelText<HTMLTextAreaElement>('Decklist')).value).toBe(
      '4 Dreepy TWM 128',
    )
  })
})
