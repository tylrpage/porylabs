import { useState } from 'react'
import type { Card } from '../cards/types.ts'

/**
 * The image URL to show for a card: its TCGdex scan, then its backup on pokemontcg.io once
 * that fails to load, then undefined (draw the card without an image). Call `onError` from
 * the img. Mount it per card (keyed), so one card's failures don't carry over to the next.
 */
export default function useCardImage(card: Card | undefined): {
  src: string | undefined
  onError: () => void
} {
  const [failures, setFailures] = useState(0)
  const urls = card ? [card.image, card.imageBackup].filter((u) => u !== undefined) : []
  return { src: urls[failures], onError: () => setFailures((n) => n + 1) }
}

/**
 * The same CDN's high-resolution version of a small card image URL (TCGdex `low.webp` →
 * `high.webp`, pokemontcg.io `N.png` → `N_hires.png`), or undefined for any other URL.
 */
export function highResImage(url: string): string | undefined {
  if (url.startsWith('https://assets.tcgdex.net/') && url.endsWith('/low.webp')) {
    return `${url.slice(0, -'low.webp'.length)}high.webp`
  }
  if (url.startsWith('https://images.pokemontcg.io/') && /\/[^/_]+\.png$/.test(url)) {
    return `${url.slice(0, -'.png'.length)}_hires.png`
  }
  return undefined
}
