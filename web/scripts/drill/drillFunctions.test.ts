// @vitest-environment node
// The drill server (functions/api/drill/; docs/decklist-drilling.md, "The server") against an in-memory D1 with
// the real migrations, filled by the upload's own statements (upload.ts).
import type { Miniflare } from 'miniflare'
import { afterAll, beforeAll, beforeEach, describe, expect, it } from 'vitest'
import type { D1Database } from '../../functions/_lib/server.ts'
import { RATE_LIMIT, RATE_WINDOW_MS } from '../../functions/_lib/drill.ts'
import { handleDaily } from '../../functions/api/drill/daily.ts'
import { handleEndless, MAX_ASK_BYTES } from '../../functions/api/drill/endless.ts'
import type { ServedDaily } from '../../src/drill/daily.ts'
import { type EndlessAsk, type EndlessBatch, keyOf } from '../../src/drill/endless.ts'
import type { Drill } from '../../src/drill/question.ts'
import { memoryD1, type MemoryD1 } from '../memoryD1.ts'
import type { DrillSet, SetQuestion } from './set.ts'
import { type Upload, uploadStatements } from './upload.ts'

const SECRET = 'how it was made'
const question = (over: Partial<Drill>, print: string): SetQuestion => ({
  type: 'count',
  archetype: 'Crustle',
  card: 'Judge',
  otherCard: null,
  difficulty: 'very hard',
  question: {
    cards: [{ print, count: 1 }],
    answers: [2],
    why: "Most of Crustle's lists; do -- so",
  },
  made: { odds: [{ archetype: SECRET, odds: 1 }] },
  ...over,
})
const which = (archetype: string, print: string, difficulty: Drill['difficulty'] = 'easy') =>
  question({ type: 'archetype', archetype, card: null, difficulty }, print)

const questions = [
  question({}, 'A-1'),
  question({}, 'A-2'),
  question({ card: 'Switch' }, 'A-3'),
  question({ archetype: 'Dragapult', card: 'Poffin' }, 'A-4'),
  which('Crustle', 'A-5'),
  which("N's Zoroark", 'A-6', 'medium'),
  question({ type: 'fact', otherCard: 'Eri' }, 'A-7'),
]
const source = { lists: 9, tournaments: 1, from: '2026-12-01', to: '2026-12-02' }
const set: DrillSet = {
  day: '2026-12-24',
  decks: ['Crustle', 'Dragapult', "N's Zoroark"],
  source,
  questions,
  batches: [
    [3, 0, 4],
    [5, 2, 4],
  ],
}
const sent = (q: SetQuestion) => JSON.parse(JSON.stringify({ ...q, made: undefined })) as Drill

const HOUR = 3_600_000
const today = (hours = 0) => new Date(Date.now() + hours * HOUR).toISOString().slice(0, 10)
const plus = (day: string, days: number) =>
  new Date(Date.parse(day) + days * 24 * HOUR).toISOString().slice(0, 10)
const dailyOf = (day: string, print = 'A-1'): Upload['dailies'][0] => ({
  daily: { day, questions: [question({}, print)], decks: set.decks, source },
  lessons: [{ deck: SECRET, lesson: SECRET }],
})

let mf: Miniflare
let db: MemoryD1
// One for all the tests, emptied before each: starting one takes long.
beforeAll(async () => {
  ;({ mf, db } = await memoryD1('DRILLS', new URL('../../migrations-drills/', import.meta.url)))
}, 60_000)
beforeEach(() =>
  run(['dailies', 'sets', 'questions', 'batches', 'sends'].map((table) => `DELETE FROM ${table}`)),
)
afterAll(() => mf.dispose())

const run = (statements: string[]) => db.batch(statements.map((s) => db.prepare(s)))
const upload = (dailies: Upload['dailies'] = [], id = 1, of = set) =>
  run(uploadStatements({ id, set: of, dailies }))
const env = () => ({ DRILLS: db as unknown as D1Database })
const NOW = Date.parse('2026-12-24T12:00:00Z')

const getDaily = (day: string, now = NOW, ip = '203.0.113.7') =>
  handleDaily(
    {
      request: new Request(`https://porylabs.com/api/drill/daily?day=${day}`, {
        headers: { 'CF-Connecting-IP': ip },
      }),
      env: env(),
    },
    now,
  )
const post = (body: string, now = NOW) =>
  handleEndless(
    {
      request: new Request('https://porylabs.com/api/drill/endless', { method: 'POST', body }),
      env: env(),
    },
    now,
    Math.random,
  )
/** As if the one request there was had been made this many more times. */
const repeatRequest = (times: number) =>
  run([
    `WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < ${times}) ` +
      'INSERT INTO sends SELECT visitor, at FROM sends, n',
  ])
const NOTHING: EndlessAsk = { filter: {}, more: true, things: [], skip: [] }
const ask = async (what: Partial<EndlessAsk>, now = NOW) => {
  const res = await post(JSON.stringify({ ...NOTHING, ...what }), now)
  expect(res.status).toBe(200)
  return (await res.json()) as EndlessBatch
}

describe('GET /api/drill/daily', () => {
  it('sends the daily of a date, with nothing of how it was made, kept by no cache or search engine', async () => {
    await upload([dailyOf('2026-12-24')])
    const res = await getDaily('2026-12-24')
    expect(res.status).toBe(200)
    expect(res.headers.get('Cache-Control')).toBe('no-store')
    expect(res.headers.get('X-Robots-Tag')).toBe('noindex')
    const text = await res.text()
    expect(text).not.toContain(SECRET)
    const daily: ServedDaily = {
      day: '2026-12-24',
      questions: [sent(questions[0])],
      decks: set.decks,
      source,
    }
    expect(JSON.parse(text)).toEqual(daily)
  })

  it('sends only the dates it is somewhere in the world, from UTC-12 to UTC+14', async () => {
    // The clean-up of old dailies goes by the real clock, so they are put in without it.
    const days = ['2026-12-22', '2026-12-23', '2026-12-24', '2026-12-25', '2026-12-26']
    await run(
      days.map((d) => `INSERT INTO dailies (day, body, lessons) VALUES ('${d}', '{}', '[]')`),
    )
    const got = async (time: string) => {
      const now = Date.parse(time)
      const statuses = await Promise.all(
        days.map(async (d) => (await getDaily(d, now, `${time} ${d}`)).status),
      )
      return days.filter((_, i) => statuses[i] === 200)
    }
    expect(await got('2026-12-24T09:59:59Z')).toEqual(['2026-12-23', '2026-12-24'])
    expect(await got('2026-12-24T10:00:00Z')).toEqual(['2026-12-23', '2026-12-24', '2026-12-25'])
    expect(await got('2026-12-24T11:59:59Z')).toEqual(['2026-12-23', '2026-12-24', '2026-12-25'])
    expect(await got('2026-12-24T12:00:00Z')).toEqual(['2026-12-24', '2026-12-25'])
  })

  it('answers a daily to come just as one there is none of, and refuses what is no date', async () => {
    const coming = plus(today(14), 3)
    await upload([dailyOf(coming)])
    const [there, none] = await Promise.all([
      getDaily(coming, Date.now()),
      getDaily(today(), Date.now()),
    ])
    expect([there.status, none.status]).toEqual([404, 404])
    expect(await there.text()).toBe(await none.text())
    for (const day of ['', 'today', '2026-12-24x', '2026-12-2'])
      expect((await getDaily(day)).status, day).toBe(400)
  })

  it('refuses a visitor past the rate limit until its window is over, and nobody else', async () => {
    await upload([dailyOf('2026-12-24')])
    await getDaily('2026-12-24')
    await repeatRequest(RATE_LIMIT - 2)
    expect((await getDaily('2026-12-24', NOW + 50)).status).toBe(200)
    const over = await getDaily('2026-12-24', NOW + 100)
    expect(over.status).toBe(429)
    expect(over.headers.get('Retry-After')).toBe('60')
    expect((await getDaily('2026-12-24', NOW + 100, '198.51.100.1')).status).toBe(200)
    expect((await getDaily('2026-12-24', NOW + 100 + RATE_WINDOW_MS)).status).toBe(200)
  })
})

describe('POST /api/drill/endless', () => {
  it('sends a mixed batch in its order, and what the page needs of the set', async () => {
    await upload()
    const { questions: got, ...rest } = await ask({})
    expect(rest).toEqual({
      set: 1,
      decks: set.decks,
      toAsk: ['Crustle', 'Dragapult'],
      source,
      about: [],
    })
    expect(set.batches.map((b) => b.map((place) => sent(questions[place])))).toContainEqual(got)
    expect(JSON.stringify(got)).not.toContain(SECRET)
  })

  it('leaves out those asked lately, and turns to a batch with others', async () => {
    await upload()
    const skip = [3, 0, 4].map((place) => keyOf(questions[place]))
    for (let i = 0; i < 5; i++)
      expect((await ask({ skip })).questions).toEqual([5, 2].map((p) => sent(questions[p])))
    // All of them asked lately: again, rather than none.
    expect((await ask({ skip: questions.map(keyOf) })).questions).toHaveLength(3)
  })

  it('keeps to a deck with questions that name it, one for each thing', async () => {
    await upload()
    const filter = { deck: 'Crustle' }
    const about = (qs: Drill[]) => qs.map((q) => `${q.type} ${q.card}`).sort()
    const things = ['count Judge', 'count Switch', 'fact Judge']
    expect(about((await ask({ filter })).questions)).toEqual(things)
    expect(about((await ask({ filter, skip: questions.map(keyOf) })).questions)).toEqual(things)
    expect(
      about((await ask({ filter, skip: [0, 1, 6].map((p) => keyOf(questions[p])) })).questions),
    ).toEqual(['count Switch'])
    expect((await ask({ filter: { deck: "Nobody's" } })).questions).toEqual([])
  })

  it('keeps to a difficulty, with each question once', async () => {
    await upload()
    const got = (difficulty: Drill['difficulty']) => ask({ filter: { difficulty } })
    expect((await got('easy')).questions).toEqual([sent(questions[4])])
    expect((await got('medium')).questions).toEqual([sent(questions[5])])
    expect((await got('hard')).questions).toEqual([])
  })

  it('sends every question about each thing missed, and no new ones unless asked', async () => {
    await upload()
    const judge = { type: 'count', archetype: 'Crustle', card: 'Judge', otherCard: null } as const
    const got = await ask({
      more: false,
      things: [
        judge,
        { ...judge, card: 'Gone' },
        { ...judge, type: 'archetype', archetype: "N's Zoroark", card: null },
      ],
    })
    expect(got.questions).toEqual([])
    expect(got.about).toEqual([[sent(questions[0]), sent(questions[1])], [], [sent(questions[5])]])
  })

  it('refuses what is not an ask, what is too big, and a visitor past the rate limit', async () => {
    await upload()
    const thing = { type: 'count', archetype: 'A', card: null, otherCard: null }
    const wrong = [
      '',
      'null',
      '[]',
      ...[
        { filter: null },
        { filter: { deck: 1 } },
        { more: 1 },
        { skip: [1] },
        { skip: Array(301).fill('a') },
        { things: Array(11).fill(thing) },
        { things: [{ ...thing, card: undefined }] },
        { things: [{ ...thing, archetype: 'a'.repeat(101) }] },
      ].map((over) => JSON.stringify({ ...NOTHING, ...over })),
    ]
    for (const body of wrong) expect((await post(body)).status, body.slice(0, 80)).toBe(400)
    expect((await post(' '.repeat(MAX_ASK_BYTES + 1))).status).toBe(413)
    await ask({ more: false })
    await repeatRequest(RATE_LIMIT - 1)
    expect((await post(JSON.stringify(NOTHING))).status).toBe(429)
  })

  it('never reads the whole set to find a few questions', async () => {
    await upload()
    const plans: string[] = []
    const real = env().DRILLS
    const watched: D1Database = {
      prepare: (sql) => {
        plans.push(sql)
        return real.prepare(sql)
      },
      batch: (statements) => real.batch(statements),
    }
    const thing = { type: 'count', archetype: 'Crustle', card: 'Judge', otherCard: null }
    for (const filter of [{}, { deck: 'Crustle' }, { difficulty: 'easy' }]) {
      const body = JSON.stringify({ ...NOTHING, filter, things: [thing] })
      const request = new Request('https://porylabs.com/api/drill/endless', {
        method: 'POST',
        body,
      })
      await handleEndless({ request, env: { DRILLS: watched } }, NOW, Math.random)
    }
    const ofQuestions = [...new Set(plans)].filter((sql) => /\bquestions\b/.test(sql))
    expect(ofQuestions).toHaveLength(4)
    for (const sql of ofQuestions) {
      const { results } = await db
        .prepare(`EXPLAIN QUERY PLAN ${sql}`)
        .bind(...Array.from(sql.matchAll(/\?/g), () => '[]'))
        .all<{ detail: string }>()
      const reads = results
        .map((r) => r.detail)
        .filter((d) => /^(SEARCH|SCAN) (q|questions)\b/.test(d))
      expect(reads, sql).toHaveLength(1)
      expect(reads[0], sql).toMatch(/set_id=\? AND (place|archetype)=\?/)
    }
  })

  it('says so when there is no set yet', async () => {
    expect((await post(JSON.stringify(NOTHING))).status).toBe(503)
  })
})

describe('an upload', () => {
  const bodies = async () => {
    const { results } = await db
      .prepare('SELECT day, body FROM dailies ORDER BY day')
      .all<{ day: string; body: string }>()
    return Object.fromEntries(
      results.map((r) => {
        const { questions: qs } = JSON.parse(r.body) as ServedDaily
        return [r.day, qs[0].question.cards[0].print]
      }),
    )
  }

  it('changes only the dailies no one can have been handed yet', async () => {
    const last = today(14)
    const days = [plus(last, -1), last, plus(last, 1), plus(last, 2)]
    await upload(days.slice(0, 3).map((d) => dailyOf(d, 'OLD-1')))
    await upload(
      days.map((d) => dailyOf(d, 'NEW-1')),
      2,
    )
    expect(Object.values(await bodies())).toEqual(['OLD-1', 'OLD-1', 'NEW-1', 'NEW-1'])
  })

  it('serves the new set, and keeps one before it only', async () => {
    for (const id of [1, 2, 3]) await upload([], id, { ...set, batches: [[id]] })
    expect(await ask({})).toMatchObject({ set: 3, questions: [sent(questions[3])] })
    for (const table of ['questions', 'batches']) {
      const { results } = await db
        .prepare(`SELECT DISTINCT set_id FROM ${table} ORDER BY set_id`)
        .all<{ set_id: number }>()
      expect(
        results.map((r) => r.set_id),
        table,
      ).toEqual([2, 3])
    }
  })

  it('that stops before its end leaves the last set served, and is cleared by the next', async () => {
    await upload()
    const statements = uploadStatements({ id: 2, set, dailies: [] })
    await run(statements.slice(0, questions.length + 1))
    expect((await ask({})).set).toBe(1)
    await upload([], 3)
    const left = await db
      .prepare('SELECT COUNT(*) AS n FROM questions WHERE set_id = 2')
      .first<{ n: number }>()
    expect(left?.n).toBe(0)
  })

  it('has nothing of how a question was made, but for what the next dailies must not repeat', () => {
    const statements = uploadStatements({ id: 1, set, dailies: [dailyOf('2026-12-24')] })
    const telling = statements.filter((s) => s.includes(SECRET))
    expect(telling).toHaveLength(1)
    expect(telling[0]).toMatch(/^INSERT INTO dailies \(day, body, lessons\)/)
    const [values] = telling[0].split(' ON CONFLICT ')
    const [, body, lessons] = values.split("', '")
    expect(body).toContain('"questions"')
    expect(body).not.toContain(SECRET)
    expect(lessons).toContain(SECRET)
  })
})
