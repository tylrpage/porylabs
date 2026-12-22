// Which solver is ahead on each question, and the table of them (`both-solvers.ts`).

/** What one solver said: odds (a floor when not `whole`), or why it has none. */
export type Answer = { seconds: number } & (
  | {
      odds: number
      whole: boolean
      /** Cards the forward search merged at a draw and told apart later: none is right. */
      toldApart?: string[]
    }
  | { why: string }
)

/** A question as `solver/tests/both_solvers.rs` and the test lines' file write it. */
export interface Question {
  label: string
  record: unknown
  node: number | null
  goal: unknown
  /** The odds known for it, and why they are stale when they are. */
  known: { odds: number; stale?: string | null } | null
}

export interface Row {
  question: Question
  site: Answer
  forward: Answer
}

/** The forward search beside the site's solver. */
export const VERDICTS = [
  'behind',
  'ahead',
  'level',
  'no answer from the forward search',
  "no answer from the site's solver",
  'no answer from either',
] as const
export type Verdict = (typeof VERDICTS)[number]

/** Odds this close are level: the two add up the same draws in a different order. */
export const NEAR = 1e-6

export function verdict({ site, forward }: Pick<Row, 'site' | 'forward'>): Verdict {
  if ('why' in site)
    return 'why' in forward ? 'no answer from either' : "no answer from the site's solver"
  if ('why' in forward) return 'no answer from the forward search'
  if (Math.abs(forward.odds - site.odds) <= NEAR) return 'level'
  return forward.odds > site.odds ? 'ahead' : 'behind'
}

/** Which solvers say more than the odds known. Stale odds are never compared with. */
export function aboveKnown({ question: { known }, site, forward }: Row): string[] {
  if (!known || known.stale) return []
  const above = (a: Answer) => 'odds' in a && a.odds > known.odds + NEAR
  return [
    ...(above(site) ? ["the site's solver"] : []),
    ...(above(forward) ? ['the forward search'] : []),
  ]
}

const percent = (odds: number) => `${(odds * 100).toFixed(4)}%`
export const said = (a: Answer) =>
  'why' in a ? a.why : a.whole ? percent(a.odds) : `at least ${percent(a.odds)}`
const known = ({ known }: Question) => (!known ? '' : known.stale ? 'stale' : percent(known.odds))

/** How many questions each verdict has, then what needs a look. */
export function summary(rows: Row[]): string {
  const lines = [`${rows.length} questions. The forward search beside the site's solver:`]
  for (const v of VERDICTS) {
    const n = rows.filter((r) => verdict(r) === v).length
    if (n) lines.push(`- ${v}: ${n}`)
  }
  const cutOff = rows.filter((r) => 'odds' in r.forward && !r.forward.whole).length
  lines.push(`- the forward search ran out of time on ${cutOff} (its odds are a floor there)`)
  for (const r of rows) {
    const above = aboveKnown(r)
    if (above.length)
      lines.push(`- ABOVE THE KNOWN ODDS: ${r.question.label}: ${above.join(' and ')}`)
    if ('odds' in r.forward && r.forward.toldApart?.length)
      lines.push(
        `- MERGED, TOLD APART LATER: ${r.question.label}: ${r.forward.toldApart.join(', ')}`,
      )
  }
  const stale = new Map<string, number>()
  for (const { question } of rows)
    if (question.known?.stale)
      stale.set(question.known.stale, (stale.get(question.known.stale) ?? 0) + 1)
  for (const [why, n] of stale) lines.push(`- ${n} known odds are stale, not compared with: ${why}`)
  return lines.join('\n')
}

/** Every question in a Markdown table, the ones to look at first. */
export function table(rows: Row[]): string {
  const order = (r: Row) => VERDICTS.indexOf(verdict(r))
  const sorted = [...rows].sort((a, b) => order(a) - order(b))
  return [
    "| Question | Forward search | Site's solver | Forward, s | Site, s | Forward is | Known odds |",
    '|---|---|---|---|---|---|---|',
    ...sorted.map((r) =>
      [
        '',
        r.question.label,
        said(r.forward),
        said(r.site),
        r.forward.seconds.toFixed(1),
        r.site.seconds.toFixed(1),
        verdict(r),
        known(r.question),
        '',
      ]
        .join(' | ')
        .trim(),
    ),
  ].join('\n')
}
