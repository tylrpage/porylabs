// The drill sheet: drill questions on one local page for the owner to judge, as pictures of the
// cards shown, the choices, the right answers with their odds or the spread of counts, and the why. A question can be marked as bad
// with a note. Marks are saved to a file as they are made, each with its whole question, so they
// outlive a rebuild, new lists and new rules. A page opened from disk can't save a file, so the
// sheet is served on this computer only (drill-sheet.ts); it is no part of the site.

import { existsSync, readFileSync, renameSync, writeFileSync } from 'node:fs'
import { createServer, type IncomingMessage, type Server } from 'node:http'
import type { CardDb } from '../../src/cards/db.ts'
import type { ArchetypeIcons } from '../decklists/standings.ts'
import type { DeckFact, Evidence, FactLink } from './facts.ts'
import type { ArchetypeOdds } from './model.ts'
import { ALL_ENERGY, type CountShare, countsText } from './counts.ts'
import {
  type ArchetypeQuestion,
  type CountQuestion,
  type Difficulty,
  type DrillQuestion,
  questionKey,
  type ShownCard,
  type Sort,
  sortOf,
  SORTS,
  type TechQuestion,
} from './questions.ts'

type SheetArchetypeQuestion = Omit<ArchetypeQuestion, 'difficulty'> & { difficulty?: Difficulty }
type SheetQuestion = SheetArchetypeQuestion | CountQuestion | TechQuestion

export interface BadMark {
  markedAt: string
  note: string
  /** One marked before questions had a difficulty has none. */
  question: SheetQuestion
}

/** The marks saved so far. Throws on a file it can't read, rather than start over and lose them. */
export function readMarks(file: string): BadMark[] {
  if (!existsSync(file)) return []
  try {
    return JSON.parse(readFileSync(file, 'utf8')) as BadMark[]
  } catch (e) {
    throw new Error(`Can't read the marks in ${file}`, { cause: e })
  }
}

/** Writes beside the file first, so a crash midway leaves the old marks. */
function saveMarks(file: string, marks: BadMark[]) {
  writeFileSync(`${file}.tmp`, `${JSON.stringify(marks, null, 2)}\n`)
  renameSync(`${file}.tmp`, file)
}

const ESCAPES: Record<string, string> = {
  '&': '&amp;',
  '<': '&lt;',
  '>': '&gt;',
  '"': '&quot;',
  "'": '&#39;',
}
const escape = (s: string) => s.replace(/[&<>"']/g, (c) => ESCAPES[c])
const percent = (x: number) => `${Math.round(100 * x)}%`

function picture({ print, name, count }: ShownCard, db: CardDb): string {
  const card = db.cardOfPrint(print)
  const backup = card?.imageBackup
    ? ` onerror="this.onerror=null;this.src='${escape(card.imageBackup)}'"`
    : ''
  const image = card?.image
    ? `<img src="${escape(card.image)}" alt="" width="150" loading="lazy"${backup}>`
    : ''
  const copies = count > 1 ? ` <b>×${count}</b>` : ''
  return `<li>${image}<span>${escape(name)}${copies}</span></li>`
}

/** An archetype as Limitless shows it: its Pokémon's icons, then its name. */
function archetypeLabel(archetype: string, icons: ArchetypeIcons): string {
  const images = (icons[archetype] ?? []).map(
    (icon) =>
      `<img src="https://r2.limitlesstcg.net/pokemon/gen9/${encodeURIComponent(icon)}.png" alt="" height="36">`,
  )
  return `<span class="archetype">${images.join('')}${escape(archetype)}</span>`
}

const oddsLine = (odds: ArchetypeOdds[]) =>
  odds.map(({ archetype, odds }) => `${escape(archetype)} ${percent(odds)}`).join(', ')

const LABEL: Record<Sort, string> = {
  easy: 'Easy',
  medium: 'Medium',
  hard: 'Hard',
  count: 'Card count',
  energy: 'Energy count',
  fact: 'Count from a fact',
  'goes-with': 'What goes with it',
  'might-play': 'What might it play',
}

/** What a question asks, and what it shows under the cards. */
interface Shown {
  asks: string
  /** HTML. */
  right: string
  /** HTML: how the question was made. */
  made: string
}

function archetypeParts(q: SheetArchetypeQuestion, icons: ArchetypeIcons): Shown {
  const right = new Set(q.answers.map((a) => a.archetype))
  const others = q.odds.filter((o) => !right.has(o.archetype))
  const choices = q.choices
    ? `<p>Choices:</p>\n<ul class="choices">${q.choices.map((c) => `<li>${archetypeLabel(c, icons)}</li>`).join('')}</ul>\n`
    : ''
  const answers = q.answers.map(
    ({ archetype, odds }) =>
      `<strong>${archetypeLabel(archetype, icons)}</strong> ${percent(odds)}`,
  )
  return {
    asks: 'Which deck is this?',
    right: `${choices}<p>Right: ${answers.join(', ')}</p>`,
    made: `The cards are from: ${escape(q.archetype)}. Not right: ${oddsLine(others) || 'nothing at 1% or more'}.`,
  }
}

/** A share too small to round to 1% says so, and none at all is 0%. */
const shareText = (share: number) => (share > 0 && share < 0.005 ? 'under 1%' : percent(share))

const spreadLine = (spread: CountShare[]) =>
  spread.map(({ count, share }) => `${count}: ${shareText(share)}`).join(', ')

/** "20 lists, 5% of them against 48% of all 160". */
const evidenceLine = ({ lists, share, of, all }: Evidence) =>
  `${lists} lists, ${percent(share)} of them against ${percent(all)} of all ${of}`

/** What a question's deck fact rests on, after the rest of how it was made. */
const restsOn = (evidence: CountQuestion['evidence']) =>
  evidence
    ? ` The deck fact rests on ${evidenceLine(evidence.older)}; in newer lists: ${evidenceLine(evidence.newer)}.`
    : ''

function techParts(q: TechQuestion, db: CardDb): Shown {
  const other = q.otherCard && (db.cardOfPrint(q.otherCard)?.name ?? q.otherCard)
  const choices = q.choices.map((c) => picture({ ...c, count: 1 }, db)).join('')
  const shares = q.choices.map((c) => `${escape(c.name)} ${shareText(c.share)}`).join(', ')
  return {
    asks: other
      ? `This ${q.archetype} deck shows ${other}. Which of these is it likely to play too?`
      : `Which of these do some ${q.archetype} decks play?`,
    right: `<p>Choices:</p>\n<ul class="cards">${choices}</ul>\n<p>Right: <strong>${escape(q.answer)}</strong></p>`,
    made: `Lists ${other ? `with ${escape(other)} ` : ''}that play each choice: ${shares}.${restsOn(q.evidence)}`,
  }
}

function countParts(q: CountQuestion, db: CardDb): Shown {
  const either = q.oneKind
    ? ' of this kind'
    : q.kinds.length > 2
      ? ', of any kind,'
      : q.kinds.length > 1
        ? ', of either kind,'
        : ''
  const what = q.card === ALL_ENERGY ? 'Energy in all' : `${q.card}${either}`
  const kinds = q.kinds.map((print) => picture({ print, name: q.card, count: 1 }, db)).join('')
  const counted = kinds ? `<p>Counted:</p>\n<ul class="cards">${kinds}</ul>\n` : ''
  const other = q.otherCard && (db.cardOfPrint(q.otherCard)?.name ?? q.otherCard)
  return {
    asks: `How many ${what} does this ${q.archetype} deck play?`,
    right: `${counted}<p>Right: <strong>${countsText(q.answers)}</strong></p>`,
    made: `Lists ${other ? `with ${escape(other)} ` : ''}that play each count: ${spreadLine(q.spread)}.${restsOn(q.evidence)}`,
  }
}

function section(
  q: SheetQuestion,
  title: string,
  mark: BadMark | undefined,
  db: CardDb,
  icons: ArchetypeIcons,
): string {
  const { asks, right, made } =
    q.type === 'archetype'
      ? archetypeParts(q, icons)
      : q.type === 'tech'
        ? techParts(q, db)
        : countParts(q, db)
  const sort = sortOf(q)
  return `<section data-key="${escape(questionKey(q))}">
<h2>${escape(title)}${sort ? ` (${LABEL[sort]})` : ''}: ${escape(asks)}</h2>
<ul class="cards">${q.cards.map((c) => picture(c, db)).join('')}</ul>
${right}
<p>Why: ${escape(q.why)}</p>
<p class="made">${made}</p>
<div class="mark"><label><input type="checkbox"${mark ? ' checked' : ''}> Bad question</label>
<label>Note <textarea rows="2">${escape(mark?.note ?? '')}</textarea></label>
<span role="status"></span></div>
</section>`
}

/** Saves a question's mark when its box or note changes. Typing a note marks it. */
const SCRIPT = `
for (const section of document.querySelectorAll('section')) {
  const box = section.querySelector('input')
  const note = section.querySelector('textarea')
  const status = section.querySelector('[role=status]')
  let last = Promise.resolve()
  const save = () => {
    const body = JSON.stringify({ key: section.dataset.key, bad: box.checked, note: note.value })
    status.textContent = 'Saving…'
    last = last.then(async () => {
      try {
        const res = await fetch('/mark', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body })
        if (!res.ok) throw new Error(await res.text())
        status.textContent = box.checked ? 'Marked as bad, saved' : 'Not marked'
      } catch (e) {
        status.textContent = 'NOT SAVED: is the sheet still running? ' + e.message
      }
    })
  }
  let typing
  box.addEventListener('change', save)
  note.addEventListener('input', () => {
    if (note.value.trim()) box.checked = true
    status.textContent = 'Saving…'
    clearTimeout(typing)
    typing = setTimeout(save, 400)
  })
  note.addEventListener('change', () => { clearTimeout(typing); save() })
}
`

/** What a fact says of two cards, and the lists that say it. */
const factLine = (way: DeckFact['way'], { given, other, older, newer }: FactLink) =>
  `<li>With ${escape(given.label)}, ${way === 'together' ? 'nearly always' : 'rarely'} ${escape(other.label)}. Found in ${evidenceLine(older)}. Newer: ${evidenceLine(newer)}.</li>`

/** Every deck fact by archetype, with the lists it rests on and how it did in the newer ones. */
function factsPage(questions: DrillQuestion[], facts: DeckFact[]): string {
  const sections = [...Map.groupBy(facts, (f) => f.archetype)].map(([archetype, all]) => {
    const items = all.map(({ way, cards, links }) => {
      const names = escape(cards.map((c) => c.label).join(', '))
      const says = way === 'together' ? 'come together' : 'rarely together'
      return `<h3>${names}: ${says}</h3>\n<ul>${links.map((l) => factLine(way, l)).join('\n')}</ul>`
    })
    return `<h2>${escape(archetype)} (${all.length})</h2>\n${items.join('\n')}`
  })
  return document(
    `${facts.length} deck facts`,
    `${filters(questions, facts, 'facts')}
<p>Each share is of the lists with the first card that play the second, against all the archetype's lists. A list played many times counts once, and a newer list is one the older ones don't have.</p>
${sections.join('\n')}`,
  )
}

/** Links to every question, to each sort's, and to the deck facts. */
function filters(
  questions: DrillQuestion[],
  facts: DeckFact[],
  chosen: Sort | 'facts' | undefined,
): string {
  const link = (sort: Sort | undefined) => {
    const count = questions.filter((q) => !sort || sortOf(q) === sort).length
    const href = sort ? `/?sort=${sort}` : '/'
    const current = sort === chosen ? ' aria-current="page"' : ''
    return `<a href="${href}"${current}>${sort ? LABEL[sort] : 'All'} (${count})</a>`
  }
  return `<nav aria-label="Sort of question">${[undefined, ...SORTS].map(link).join(' ')} <a href="/facts"${chosen === 'facts' ? ' aria-current="page"' : ''}>Deck facts (${facts.length})</a></nav>`
}

/** The page: this build's questions, then marked ones from earlier builds, of one sort or of all. */
function page(
  all: DrillQuestion[],
  facts: DeckFact[],
  marks: BadMark[],
  db: CardDb,
  icons: ArchetypeIcons,
  sort: Sort | undefined,
): string {
  const wanted = (q: SheetQuestion) => !sort || sortOf(q) === sort
  const questions = all.filter(wanted)
  const markOf = new Map(marks.map((m) => [questionKey(m.question), m]))
  const here = new Set(all.map(questionKey))
  const earlier = marks.filter((m) => !here.has(questionKey(m.question)) && wanted(m.question))
  const sections = questions.map((q, i) =>
    section(q, String(i + 1), markOf.get(questionKey(q)), db, icons),
  )
  const marked = earlier.map((m) =>
    section(m.question, `Marked ${m.markedAt.slice(0, 10)}`, m, db, icons),
  )
  return document(
    `${questions.length} questions`,
    `${filters(all, facts, sort)}
<p>Would each be a fair question, with the right answers right? Mark the bad ones and say why: marks save as you make them, for the next session to read.</p>
${sections.join('\n')}
${marked.length ? `<h1>Marked in earlier sheets</h1>\n${marked.join('\n')}` : ''}`,
  )
}

/** A page of the sheet around its HTML. */
function document(title: string, body: string): string {
  return `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width">
<title>porylabs drill sheet: ${title}</title>
<style>
body { font: 15px/1.5 system-ui, sans-serif; max-width: 980px; margin: 2rem auto; padding: 0 1rem; color: #222; background: #fff; }
section { border-top: 1px solid #ccc; padding: 1rem 0; }
h2 { font-size: 1.1rem; margin: 0 0 .5rem; }
p { margin: .5rem 0; }
.cards { display: flex; flex-wrap: wrap; gap: .75rem; list-style: none; margin: 0; padding: 0; }
.cards li { width: 150px; } .cards img { display: block; border-radius: 7px; min-height: 209px; }
.choices { display: flex; flex-wrap: wrap; gap: .5rem; list-style: none; margin: 0; padding: 0; }
.choices li { border: 1px solid #ccc; border-radius: 7px; padding: .25rem .75rem; }
.archetype { display: inline-flex; align-items: center; gap: .25rem; vertical-align: middle; }
.made, footer { color: #666; font-size: .85rem; }
.mark { display: flex; flex-wrap: wrap; align-items: center; gap: 1rem; }
.mark textarea { font: inherit; width: 24rem; max-width: 100%; vertical-align: middle; }
section:has(input:checked) { background: #fdeeee; }
h3 { font-size: 1rem; margin: 1rem 0 0; } h3 + ul { margin: 0; }
nav { display: flex; flex-wrap: wrap; gap: .25rem 1rem; } nav a[aria-current] { font-weight: bold; color: inherit; text-decoration: none; }
footer { border-top: 1px solid #ccc; padding-top: 1rem; }
</style>
</head>
<body>
<h1>Drill sheet: ${title}</h1>
${body}
<footer>Not affiliated with Nintendo, The Pokémon Company, Creatures or GAME FREAK. Card images link to TCGdex. Lists and deck icons from Limitless.</footer>
<script>${SCRIPT}</script>
</body>
</html>
`
}

async function readBody(req: IncomingMessage): Promise<string> {
  const chunks: Buffer[] = []
  for await (const chunk of req) chunks.push(chunk as Buffer)
  return Buffer.concat(chunks).toString('utf8')
}

/** Serves the sheet at `/`, its deck facts at `/facts`, and saves marks sent to `/mark` in
 *  `marksFile`. */
export function sheetServer(
  questions: DrillQuestion[],
  facts: DeckFact[],
  db: CardDb,
  marksFile: string,
  icons: ArchetypeIcons = {},
): Server {
  readMarks(marksFile)
  // Every question a page may have open: a mark taken back can be made again.
  const known = new Map<string, SheetQuestion>(questions.map((q) => [questionKey(q), q]))
  const mark = (body: string): boolean => {
    const { key, bad, note } = JSON.parse(body) as { key: string; bad: boolean; note: string }
    const marks = readMarks(marksFile)
    for (const m of marks)
      if (!known.has(questionKey(m.question))) known.set(questionKey(m.question), m.question)
    const question = known.get(key)
    if (!question) return false
    const others = marks.filter((m) => questionKey(m.question) !== key)
    const made: BadMark = { markedAt: new Date().toISOString(), note: String(note), question }
    saveMarks(marksFile, bad ? [...others, made] : others)
    return true
  }
  return createServer(async (req, res) => {
    const send = (status: number, type: string, text: string) =>
      res.writeHead(status, { 'Content-Type': `${type}; charset=utf-8` }).end(text)
    try {
      const { pathname, searchParams } = new URL(req.url ?? '/', 'http://localhost')
      const sort = SORTS.find((s) => s === searchParams.get('sort'))
      if (req.method === 'POST' && req.url === '/mark') {
        // JSON only: a browser lets another site send a plain form here, but not JSON.
        const json = req.headers['content-type'] === 'application/json'
        const body = await readBody(req)
        if (json && mark(body)) send(200, 'text/plain', 'saved')
        else send(400, 'text/plain', 'not a question on this sheet')
      } else if (req.method === 'GET' && pathname === '/') {
        send(200, 'text/html', page(questions, facts, readMarks(marksFile), db, icons, sort))
      } else if (req.method === 'GET' && pathname === '/facts') {
        send(200, 'text/html', factsPage(questions, facts))
      } else send(404, 'text/plain', 'not found')
    } catch (e) {
      send(500, 'text/plain', String(e))
    }
  })
}
