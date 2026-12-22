// The accuracy test for reading the opponent's deck (ADR 0016): hide part of newer real lists
// and predict it from older ones. Run fetch.mjs first.
//   node tools/deck-reading/accuracy.mjs [--sample 250]
// Settings are tuned on the validation days, then scored once on later test days.
// The cards seen are a random draw from the 60, so this doesn't model which cards players
// tend to show first. Cards count as the same by name.
import { readdirSync, readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { countsByName, isCurrentForm } from '../../web/scripts/decklists/standings.ts'

const DIR = fileURLToPath(new URL('../../data/.cache/limitless-api/', import.meta.url))
const i = process.argv.indexOf('--sample')
const SAMPLE = i < 0 ? 250 : Number(process.argv[i + 1])
const SEEN = [5, 10, 20]

let state = 20261221
const random = () => {
  state = (state + 0x6d2b79f5) | 0
  let t = Math.imul(state ^ (state >>> 15), 1 | state)
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296
}
const shuffled = (xs) => {
  const a = [...xs]
  for (let n = a.length - 1; n > 0; n--) {
    const j = Math.floor(random() * (n + 1))
    ;[a[n], a[j]] = [a[j], a[n]]
  }
  return a
}

const names = new Map()
const idOf = (n) => names.get(n) ?? (names.set(n, names.size), names.size - 1)
const files = readdirSync(DIR)
  .filter((f) => f.endsWith('.json'))
  .map((f) => JSON.parse(readFileSync(DIR + f, 'utf8')))
const current = files.filter(isCurrentForm)
if (current.length < files.length)
  console.log(`${files.length - current.length} tournaments left out: saved in an older form, run fetch.mjs`)
const lists = current.flatMap((t) => {
  return t.lists.map((l) => {
    const cards = Object.entries(countsByName(l.cards)).map(([n, c]) => [idOf(n), c]).sort((a, b) => a[0] - b[0])
    const finish = l.placing > 0 ? 1 - (l.placing - 1) / t.players : 0
    return { day: Date.parse(t.date) / 864e5, finish, cards, key: cards.join('|') }
  })
})
const K = names.size
const day = (s) => Date.parse(s) / 864e5

const lnFact = [0]
for (let n = 1; n <= 60; n++) lnFact[n] = lnFact[n - 1] + Math.log(n)
const lnChoose = (n, k) => lnFact[n] - lnFact[k] - lnFact[n - k]

// Candidates: distinct lists from before `cutoff`, with every entry that played them.
function candidates(cutoff) {
  const by = new Map()
  for (const l of lists) {
    if (l.day >= cutoff) continue
    const c = by.get(l.key) ?? { cards: l.cards, counts: new Uint8Array(K), plays: [] }
    if (!c.plays.length) for (const [k, n] of l.cards) c.counts[k] = n
    c.plays.push({ age: cutoff - l.day, finish: l.finish })
    by.set(l.key, c)
  }
  return by
}

const startWeights = (cands, { halfLife, finish, copies }) =>
  cands.map((c) => {
    const w = c.plays.reduce((a, p) => a + 2 ** (-p.age / halfLife) * Math.exp(finish * p.finish), 0)
    return copies ? w : w / c.plays.length
  })

// The model: how likely each candidate is to show exactly these cards in a random draw. A copy
// it doesn't play costs `miss` (natural log) instead of ruling it out; `sharp` tempers the rest.
function modelWeights(cands, start, seen, { miss, sharp }) {
  const ln = cands.map((c, j) => {
    let s = 0
    for (const [k, n] of seen) {
      const have = Math.min(n, c.counts[k])
      s += lnChoose(c.counts[k], have) + (n - have) * miss
    }
    return Math.log(start[j]) + sharp * s
  })
  const top = ln.reduce((a, b) => Math.max(a, b))
  return ln.map((x) => Math.exp(x - top))
}

// Simple counting: the lists that contain every card seen, all equal. With fewer than 10
// entries, lists missing one seen card join in, then two, and so on.
function countingWeights(cands, seen) {
  const missing = cands.map((c) => seen.reduce((a, [k, n]) => a + (c.counts[k] < n), 0))
  for (let allow = 0; ; allow++) {
    const w = cands.map((c, j) => (missing[j] <= allow ? c.plays.length : 0))
    if (allow >= seen.length || w.reduce((a, b) => a + b) >= 10) return w
  }
}

const allWeights = (cands) => cands.map((c) => c.plays.length)

// atLeast[k * 61 + n]: the weight of the candidates playing n or more copies of card k.
function score(cands, weights, seen, truth) {
  const atLeast = new Float64Array(K * 61)
  let total = 0
  cands.forEach((c, j) => {
    const w = weights[j]
    if (w < 1e-9) return
    total += w
    for (const [k, n] of c.cards) for (let m = 1; m <= n; m++) atLeast[k * 61 + m] += w
  })
  const seenOf = new Map(seen)
  const hidden = 60 - seen.reduce((a, [, n]) => a + n, 0)
  const guesses = []
  let brier = 0
  for (let k = 0; k < K; k++) {
    const had = seenOf.get(k) ?? 0
    if (!had) brier += (atLeast[k * 61 + 1] / total - (truth.counts[k] > 0 ? 1 : 0)) ** 2
    for (let m = had + 1; m <= 60 && atLeast[k * 61 + m] > 0; m++) guesses.push([atLeast[k * 61 + m], k, m])
  }
  guesses.sort((a, b) => b[0] - a[0])
  const right = guesses.slice(0, hidden).filter(([, k, m]) => truth.counts[k] >= m).length
  // Calibration: single-card claims ("plays it at all") that are neither near-certain nor near-zero.
  const claims = []
  for (let k = 0; k < K; k++) {
    const p = atLeast[k * 61 + 1] / total
    if (!seenOf.has(k) && p >= 0.05 && p <= 0.95) claims.push([p, truth.counts[k] > 0])
  }
  return { right: right / hidden, brier, claims }
}

function cases(from, to, known) {
  return shuffled(lists.filter((l) => l.day >= from && l.day < to))
    .slice(0, SAMPLE)
    .map((l) => {
      const counts = new Uint8Array(K)
      for (const [k, n] of l.cards) counts[k] = n
      const deck = shuffled(l.cards.flatMap(([k, n]) => Array(n).fill(k)))
      const seenAt = SEEN.map((m) => {
        const s = new Map()
        for (const k of deck.slice(0, m)) s.set(k, (s.get(k) ?? 0) + 1)
        return [...s]
      })
      return { counts, seenAt, copied: known.has(l.key) }
    })
}

const mean = (xs) => xs.reduce((a, b) => a + b, 0) / xs.length
const run = (cands, tests, weigh) =>
  SEEN.map((_, s) => tests.map((t) => score(cands, weigh(t.seenAt[s]), t.seenAt[s], t)))
const pct = (x) => `${(100 * x).toFixed(1)}%`.padStart(6)
const row = (label, r) =>
  console.log(label.padEnd(34), r.map((x) => `${pct(mean(x.map((y) => y.right)))} ${mean(x.map((y) => y.brier)).toFixed(2)}`).join('   '))

const started = Date.now()
console.log(`${lists.length} lists, ${K} card names. Columns: ${SEEN.join(', ')} cards seen; hidden cards guessed right, then Brier (lower is better)`)

// Tune, one setting at a time, on the validation week.
const valCut = day('2026-12-08')
const valBy = candidates(valCut)
const val = [...valBy.values()]
const valTests = cases(valCut, day('2026-12-15'), valBy)
let best = { halfLife: 14, finish: 0, copies: true, miss: -4, sharp: 1 }
const loss = (r) => mean(r.map((x) => mean(x.map((y) => y.brier))))
const options = {
  miss: [-2, -3, -4, -6, -9],
  sharp: [0.5, 0.75, 1, 1.5],
  halfLife: [3, 7, 14, 1e9],
  finish: [0, 1, 2, 4],
  copies: [true, false],
}
console.log(`\nValidation, 2026-12-08 to 14: ${valTests.length} lists, ${val.length} candidates`)
for (const [key, values] of Object.entries(options)) {
  const tried = values.map((v) => {
    const set = { ...best, [key]: v }
    const start = startWeights(val, set)
    const r = run(val, valTests, (seen) => modelWeights(val, start, seen, set))
    row(`  ${key} ${v}`, r)
    return [loss(r), v]
  })
  best = { ...best, [key]: tried.sort((a, b) => a[0] - b[0])[0][1] }
}
console.log('chosen', JSON.stringify(best))

// Score once on the later days.
const cut = day('2026-12-17')
const by = candidates(cut)
const cands = [...by.values()]
const tests = cases(cut, day('2026-12-23'), by)
const start = startWeights(cands, best)
const model = run(cands, tests, (seen) => modelWeights(cands, start, seen, best))
const counting = run(cands, tests, (seen) => countingWeights(cands, seen))
const nothing = run(cands, tests, () => allWeights(cands))
console.log(`\nTest, 2026-12-17 to 22: ${tests.length} lists, ${cands.length} candidates, ${tests.filter((t) => t.copied).length} are exact copies of an older list`)
row('ignore the cards seen', nothing)
row('simple counting', counting)
row('model', model)
for (const copied of [true, false]) {
  const pick = (r) => r.map((x) => x.filter((_, j) => tests[j].copied === copied))
  row(`counting, ${copied ? 'copied' : 'new'} lists`, pick(counting))
  row(`model, ${copied ? 'copied' : 'new'} lists`, pick(model))
}
SEEN.forEach((m, s) => {
  const d = tests.map((_, j) => model[s][j].right - counting[s][j].right)
  const boots = Array.from({ length: 1000 }, () => mean(d.map(() => d[Math.floor(random() * d.length)]))).sort((a, b) => a - b)
  console.log(`${m} seen: model minus counting ${pct(mean(d))} (95% interval ${pct(boots[25])} to ${pct(boots[974])})`)
})
console.log('\nCalibration at 10 seen: claimed odds -> how often true (claims)')
for (const [label, r] of [['model', model], ['counting', counting]]) {
  const claims = r[1].flatMap((x) => x.claims)
  console.log(label.padEnd(9), [0.05, 0.2, 0.4, 0.6, 0.8].map((lo, b, all) => {
    const c = claims.filter(([p]) => p >= lo && p < (all[b + 1] ?? 1))
    return c.length ? `${pct(mean(c.map(([p]) => p)))} -> ${pct(mean(c.map(([, y]) => +y)))} (${c.length})` : '-'
  }).join('  '))
}
console.log(`${((Date.now() - started) / 1000).toFixed(0)} s`)
