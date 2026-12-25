import { datesText, type Source } from './source.ts'

/** Where the questions come from, at the bottom of the page, with the credit to Limitless (owner, 2026-12-24).
 *  Nothing is loaded from their servers. */
export default function Credit({ source }: { source: Source }) {
  return (
    <p className="muted small drill-source">
      Based on {source.lists.toLocaleString('en-US')} decklists from {source.tournaments} online
      tournaments on <a href="https://play.limitlesstcg.com">Limitless</a>, {datesText(source)}.
      porylabs isn&apos;t affiliated with or endorsed by Limitless.
    </p>
  )
}
