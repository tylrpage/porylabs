// Run: node --test tools/queue/lanes.test.mjs
import assert from 'node:assert/strict'
import path from 'node:path'
import test from 'node:test'
import { areasFor, lanesOf, mutex, parseAreas, pick } from './lanes.mjs'

const AREAS = { solver: 's', engine: 'e', replay: 'r', drill: 'd' }
const ALL = Object.keys(AREAS)
const t = (number, areas, blockers = []) => ({ number, areas, blockers })
const number = (o) => pick({ lane: 'queue', running: [], ...o })?.number ?? null

test('lanes: the first is the configured worktree and shares the main target; others have their own', () => {
  const root = path.resolve('/r/main')
  const [a, b] = lanesOf({ root, worktree: { dir: '../q', branch: 'queue' }, count: 2 })
  assert.equal(a.dir, path.resolve('/r/q'))
  assert.equal(a.target, path.join(root, 'solver', 'target'))
  assert.equal(b.dir, path.resolve('/r/q-2'))
  assert.equal(b.branch, 'queue-2')
  assert.equal(b.target, path.join(b.dir, 'solver', 'target'))
})

test('areas: names from the last line that has any', () => {
  assert.deepEqual(parseAreas('It edits the solver.\n\nengine, replay', ALL), ['engine', 'replay'])
  assert.equal(parseAreas('no idea', ALL), null)
})

test('areas that cannot be told are all of them', () => {
  const fails = () => {
    throw new Error('offline')
  }
  assert.deepEqual(areasFor({ title: 't' }, AREAS, fails).areas, ALL)
  assert.deepEqual(areasFor({ title: 't' }, AREAS, () => 'hmm').areas, ALL)
  assert.deepEqual(areasFor({ title: 't' }, AREAS, () => 'drill').areas, ['drill'])
})

test('a free lane takes the first ticket that shares no area with a running one', () => {
  const candidates = [t(1, ['solver', 'engine']), t(2, ['drill'])]
  assert.equal(number({ candidates }), 1)
  assert.equal(number({ candidates, running: [{ areas: ['engine'] }] }), 2)
  assert.equal(number({ candidates, running: [{ areas: ['engine'] }, { areas: ['drill'] }] }), null)
})

test('a later ticket never overtakes a waiting one in its area', () => {
  const candidates = [t(1, ALL), t(2, ['drill'])]
  assert.equal(number({ candidates, running: [{ areas: ['solver'] }] }), null)
})

test('unlanded work holds its areas against other lanes, not its own', () => {
  const held = { 'queue-2': { issues: [5], areas: ['drill'] } }
  assert.equal(number({ candidates: [t(6, ['drill'])], held }), null)
  assert.equal(number({ lane: 'queue-2', candidates: [t(6, ['drill'])], held }), 6)
})

test('a ticket goes to the lane that has its own or its blocker’s unlanded work', () => {
  const held = { 'queue-2': { issues: [5], areas: ['drill'] } }
  assert.equal(number({ candidates: [t(5, ['replay'])], held }), null)
  assert.equal(number({ candidates: [t(7, ['replay'], [5])], held }), null)
  assert.equal(number({ lane: 'queue-2', candidates: [t(7, ['replay'], [5])], held }), 7)
})

test('mutex: one at a time, and a failure does not block the next', async () => {
  const lock = mutex()
  const log = []
  const job = (n, fail) => async () => {
    log.push(`start ${n}`)
    await new Promise((r) => setTimeout(r, 5))
    log.push(`end ${n}`)
    if (fail) throw new Error('x')
  }
  await Promise.allSettled([lock(job(1, true)), lock(job(2))])
  assert.deepEqual(log, ['start 1', 'end 1', 'start 2', 'end 2'])
})
