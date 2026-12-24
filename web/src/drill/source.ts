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

/** "November 7 to December 22, 2026" */
export const datesText = ({ from, to }: Source): string =>
  `${dateText(from, from.slice(0, 4) !== to.slice(0, 4))} to ${dateText(to, true)}`
