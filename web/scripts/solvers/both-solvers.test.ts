// @vitest-environment node
import { readFileSync } from 'node:fs'
import { beforeAll, expect, test } from 'vitest'
import { CardDb } from '../../src/cards/db.ts'
import type { CardData } from '../../src/cards/types.ts'
import { analysisCards } from '../../src/game/analysis.ts'
import type { GameRecord } from '../../src/game/solver.ts'
import { initSync } from '../../src/game/wasm/porylabs_solver.js'
import { ask, type Solver } from './ask.ts'
import { aboveKnown, summary, table, verdict, type Answer, type Question } from './compare.ts'

const json = (path: string) => JSON.parse(readFileSync(path, 'utf8')) as unknown

let db: CardDb
beforeAll(() => {
  initSync({ module: readFileSync('src/game/wasm/porylabs_solver_bg.wasm') })
  db = new CardDb(json('public/data/cards.json') as CardData)
})

const lines = json('../solver/tests/fixtures/test-lines.json') as Question[]
const line = (label: string) => lines.find((l) => l.label.startsWith(`test line: ${label}`))!

function both(question: Question) {
  const of = (solver: Solver) =>
    ask({
      solver,
      record: JSON.stringify(question.record),
      node: question.node ?? undefined,
      goal: JSON.stringify(question.goal),
      cards: analysisCards(db, question.record as GameRecord),
      thinning: 'none',
      seconds: 20,
    })
  return { question, site: of('site'), forward: of('forward') }
}

// docs/test-lines.md, line 1: 234/2365, where the line rules say 0%; with no Lunatone, 0%.
test('two test lines asked of both solvers in the WASM', () => {
  const retreat = both(line('1, retreat'))
  expect(retreat.forward).toMatchObject({ whole: true, toldApart: [] })
  expect((retreat.forward as { odds: number }).odds).toBeCloseTo(234 / 2365, 9)
  expect(retreat.site).toMatchObject({ odds: 0 })
  expect(verdict(retreat)).toBe('ahead')

  const noLunatone = both(line('1, with no Lunatone'))
  expect(noLunatone.forward).toMatchObject({ odds: 0, whole: true })
  expect(verdict(noLunatone)).toBe('level')

  const text = summary([retreat, noLunatone])
  expect(text).toContain('ahead: 1')
  expect(text).toContain('level: 1')
  expect(text).not.toContain('ABOVE')
  expect(table([noLunatone, retreat]).split('\n')[2]).toContain('9.8943% | 0.0000%')
})

const odds = (odds: number, whole = true): Answer => ({ odds, whole, seconds: 1 })
const none: Answer = { why: 'none in 60 s', seconds: 60 }

test('a solver with no answer is neither ahead nor behind', () => {
  expect(verdict({ site: none, forward: odds(0.1) })).toBe("no answer from the site's solver")
  expect(verdict({ site: odds(0.1), forward: none })).toBe('no answer from the forward search')
  expect(verdict({ site: none, forward: none })).toBe('no answer from either')
  expect(verdict({ site: odds(0.2), forward: odds(0.1, false) })).toBe('behind')
})

test('stale known odds are named, never compared with', () => {
  const question = { label: 'a node', record: {}, node: 1, goal: {} }
  const row = (stale: string | null) => ({
    question: { ...question, known: { odds: 0.3, stale } },
    site: odds(0.3),
    forward: odds(0.4),
  })
  expect(aboveKnown(row(null))).toEqual(['the forward search'])
  expect(summary([row(null)])).toContain('ABOVE THE KNOWN ODDS: a node: the forward search')

  const stale = row('its card files changed')
  expect(aboveKnown(stale)).toEqual([])
  expect(summary([stale])).toContain('1 known odds are stale, not compared with: its card files')
  expect(summary([stale])).not.toContain('ABOVE')
  expect(table([stale])).toContain('| stale |')
})
