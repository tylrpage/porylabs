// The check `queue.mjs create` and `edit` run on a solver ticket before it reaches the owner
// (ADR 0009): it must state its general rule, and no card is named where the rule is stated.
// Cards belong in the seams, as examples.
import fs from 'node:fs'

// A solver ticket has a seam on the solver ("- solver: ...") or states a general rule.
export function isSolverTicket(title, body) {
  if (/^\[owner/i.test(title)) return false
  return /^\s*-\s*solver\b/im.test(body) || generalRule(body) !== null
}

function whatToBuild(body) {
  const m = body.match(
    /\*\*What to build:\*\*([\s\S]*?)(?=^\*\*Seams|^Spec:|^\*\*Acceptance|$(?![\s\S]))/m,
  )
  return m ? m[1] : ''
}

function generalRule(body) {
  const m = body.match(/^\*\*General rule:\*\*[ \t]*(.*)$/m)
  return m ? m[1].trim() : null
}

const escape = (s) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')

function cardsNamed(text, names) {
  return names.filter((n) =>
    new RegExp(`(^|[^\\p{L}\\p{N}])${escape(n)}(?![\\p{L}\\p{N}])`, 'u').test(text),
  )
}

// Returns the reasons a ticket is refused (empty when it passes).
export function checkTicket(title, body, names, { specialCase = false } = {}) {
  if (!isSolverTicket(title, body)) return []
  const errors = []
  const rule = generalRule(body)
  if (!rule) {
    errors.push(
      'A solver ticket needs a "**General rule:**" line: the kind of fact and what is read, for every value it can hold (ADR 0009).',
    )
  }
  if (!specialCase) {
    const where = [
      ['the title', title],
      ['the general rule', rule ?? ''],
      ['"What to build"', whatToBuild(body)],
    ]
    for (const [place, text] of where) {
      for (const n of cardsNamed(text, names)) {
        errors.push(`"${n}" is a card name in ${place}. Name cards only in the seams, as examples.`)
      }
    }
  }
  return errors
}

export function cardNames(file) {
  const d = JSON.parse(fs.readFileSync(file, 'utf8'))
  const cards = d.cards ?? d
  const list = Array.isArray(cards) ? cards : Object.values(cards)
  return [...new Set(list.map((c) => c.name).filter(Boolean))]
}
