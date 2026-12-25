// The drill questions from the server (functions/api/drill/; docs/decklist-drilling.md, "The server").

import type { ServedDaily } from './daily.ts'
import type { EndlessAsk, EndlessBatch } from './endless.ts'

const OFFLINE = "Couldn't reach porylabs: you may be offline."
const TOO_MANY = 'Too many questions asked for in the last minute. Try again shortly.'
const FAILED = "The questions couldn't be loaded. Try again shortly."

/** The answer, or undefined where the server has nothing. Throws what to tell the player. */
async function ask<T>(url: string, init?: RequestInit): Promise<T | undefined> {
  let response: Response
  try {
    response = await fetch(url, init)
  } catch {
    throw new Error(OFFLINE)
  }
  if (response.status === 404) return undefined
  if (response.status === 429) throw new Error(TOO_MANY)
  try {
    if (response.ok) return (await response.json()) as T
  } catch {
    // An answer that isn't the server's.
  }
  throw new Error(FAILED)
}

/** The daily of a date, or null when there is none. */
export const fetchDaily = async (day: string): Promise<ServedDaily | null> =>
  (await ask<ServedDaily>(`/api/drill/daily?day=${day}`)) ?? null

export async function fetchEndless(what: EndlessAsk): Promise<EndlessBatch> {
  const batch = await ask<EndlessBatch>('/api/drill/endless', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(what),
  })
  if (!batch) throw new Error(FAILED)
  return batch
}
