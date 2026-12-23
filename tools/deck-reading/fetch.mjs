// Fetches recent Standard tournament decklists from Limitless's public API into
// data/.cache/limitless-api/ (not committed), for the accuracy test (ADR 0016).
// Keeps each card's print and count, date, placing and archetype name; player names are dropped
// before saving (web/scripts/decklists/standings.ts). Prints cards.json doesn't have are listed.
// Each archetype's icon names go to data/.cache/limitless-icons.json, for the drill sheet.
// The API allows 50 requests per 5 minutes: one run sends at most `--budget` (default 45, never
// over 50), and a run 5 minutes later carries on with the tournaments it doesn't have yet, or
// has in an older form.
//   node tools/deck-reading/fetch.mjs [--budget 45] [--days 42]
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { archetypeIcons, isCurrentForm, readStandings } from '../../web/scripts/decklists/standings.ts'
import { CardDb } from '../../web/src/cards/db.ts'

const API = 'https://play.limitlesstcg.com/api'
const DIR = fileURLToPath(new URL('../../data/.cache/limitless-api/', import.meta.url))
const ICONS = fileURLToPath(new URL('../../data/.cache/limitless-icons.json', import.meta.url))
const arg = (name, fallback) => {
  const i = process.argv.indexOf(`--${name}`)
  return i < 0 ? fallback : Number(process.argv[i + 1])
}
const db = new CardDb(
  JSON.parse(readFileSync(new URL('../../web/public/data/cards.json', import.meta.url), 'utf8')),
)
let budget = Math.min(arg('budget', 45), 50)
const since = Date.now() - arg('days', 42) * 864e5
mkdirSync(DIR, { recursive: true })

async function get(path) {
  if (budget <= 0) return null
  budget--
  const res = await fetch(API + path, {
    headers: { 'User-Agent': 'Mozilla/5.0 (compatible; decklist-check)' },
    signal: AbortSignal.timeout(30_000),
  })
  if (res.status === 429) {
    budget = 0
    console.log('rate limited: run again in 5 minutes')
    return null
  }
  if (!res.ok) throw new Error(`${res.status} ${path}`)
  return res.json()
}

const tournaments = []
for (let page = 1; page <= 6; page++) {
  const batch = await get(`/tournaments?game=PTCG&format=STANDARD&limit=500&page=${page}`)
  if (!batch?.length) break
  tournaments.push(...batch)
  if (Date.parse(batch.at(-1).date) < since) break
}
const onDisk = (id) => existsSync(`${DIR}${id}.json`)
const fetched = (id) => onDisk(id) && isCurrentForm(JSON.parse(readFileSync(`${DIR}${id}.json`, 'utf8')))
// Tournaments saved in an older form first, then the biggest of each day, so any budget covers
// the whole period evenly.
const byDay = new Map()
for (const t of tournaments) {
  const at = Date.parse(t.date)
  if (at < since || at > Date.now()) continue
  const day = t.date.slice(0, 10)
  byDay.set(day, [...(byDay.get(day) ?? []), t])
}
const queue = [...byDay.values()]
  .flatMap((day) => day.sort((a, b) => b.players - a.players).map((t, rank) => ({ t, rank })))
  .sort((a, b) => a.rank - b.rank || b.t.players - a.t.players)
  .map(({ t }) => t)
  .filter((t) => !fetched(t.id))
  .sort((a, b) => onDisk(b.id) - onDisk(a.id))
console.log(`${tournaments.length} tournaments over ${byDay.size} days, ${queue.length} not fetched yet`)

let saved = 0
const unknown = new Set()
const icons = existsSync(ICONS) ? JSON.parse(readFileSync(ICONS, 'utf8')) : {}
async function worker() {
  while (budget > 0 && queue.length) {
    const t = queue.shift()
    const standings = await get(`/tournaments/${t.id}/standings`).catch((e) => console.log(String(e)))
    if (!standings) continue
    Object.assign(icons, archetypeIcons(standings))
    const result = readStandings(t.date, standings, db)
    for (const print of result.unknown) unknown.add(print)
    writeFileSync(`${DIR}${t.id}.json`, JSON.stringify(result.saved))
    saved++
  }
}
await Promise.all([worker(), worker(), worker(), worker()])
writeFileSync(ICONS, JSON.stringify(icons))
console.log(`saved ${saved} tournaments`)
if (unknown.size) console.log(`${unknown.size} prints not in cards.json: ${[...unknown].sort().join(', ')}`)
