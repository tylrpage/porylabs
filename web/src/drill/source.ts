// Where the drill questions come from, as the page says it.

/** The lists the questions were written from. */
export interface Source {
  lists: number
  tournaments: number
  /** The dates of the oldest and the newest tournament. */
  from: string
  to: string
}

const dateText = (day: string, withYear: boolean) =>
  new Date(`${day}T00:00:00Z`).toLocaleDateString('en-US', {
    month: 'long',
    day: 'numeric',
    ...(withYear && { year: 'numeric' }),
    timeZone: 'UTC',
  })

/** "Based on 9,429 decklists from 46 online tournaments on Limitless, November 7 to December 22, 2026." */
export function sourceText({ lists, tournaments, from, to }: Source): string {
  const dates = `${dateText(from, from.slice(0, 4) !== to.slice(0, 4))} to ${dateText(to, true)}`
  return `Based on ${lists.toLocaleString('en-US')} decklists from ${tournaments} online tournaments on Limitless, ${dates}.`
}
