// Share links (docs/replay-viewer.md, "Share links (M6.5)"): the content's fingerprint, and the
// upload of the gzipped Replay file.
import { afterEach, describe, expect, it, vi } from 'vitest'
import keptV2 from './fixtures/replay-v2.porylabs.json?raw'
import tinyDeck from '../../../solver/tests/fixtures/solver-tiny-deck.json?raw'
import { readReplayFile } from './replayFile.ts'
import type { Session } from './session.ts'
import {
  contentFingerprint,
  createShare,
  shareUrl,
  stopMadeLinks,
  stopOffer,
  stopShare,
  turnWords,
} from './share.ts'
import type { Replay } from './replay.ts'

const record = JSON.parse(tinyDeck)
const replay: Replay = {
  record,
  notes: [{ node: 3, text: 'a note' }],
  goals: [
    {
      id: 0,
      node: 9,
      rows: [[{ part: 'inHand', key: 'card:ASC-113', atLeast: 1 }]],
      horizon: 'thisTurn',
    },
  ] as Replay['goals'],
}
const session = (r: Replay): Session => ({ kind: 'replay', replay: r })

describe('the content fingerprint', () => {
  it('is the same for the same content under another name', () => {
    expect(contentFingerprint('Game 1', session(replay))).toBe(
      contentFingerprint('Renamed', session(replay)),
    )
  })

  it('is what version 2 made for the same content, so links shared before still match', () => {
    const read = readReplayFile(keptV2)
    if ('error' in read) throw new Error(read.error)
    // Worked out by the site's code of version 2, before changes by hand.
    const made = JSON.parse(keptV2).record
    expect(contentFingerprint('Any name', read.session, made)).toBe('14ffd1b5b694a2')
  })

  it('changes when a note, a goal or an answer changes', () => {
    const before = contentFingerprint('Game 1', session(replay))
    const note = { ...replay, notes: [{ ...replay.notes[0], text: 'another note' }] }
    const goal = { ...replay, goals: [{ ...replay.goals[0], horizon: 'nextTurn' }] } as Replay
    expect(contentFingerprint('Game 1', session(note))).not.toBe(before)
    expect(contentFingerprint('Game 1', session(goal))).not.toBe(before)
    const imp = (answers: unknown[]): Session =>
      ({
        kind: 'import',
        log: 'log',
        deck: 'deck',
        prizes: [],
        played: [],
        answers,
        stage: 'questions',
        at: 0,
      }) as unknown as Session
    expect(contentFingerprint('x', imp([]))).not.toBe(
      contentFingerprint('x', imp([{ kind: 'pick', cards: [] }])),
    )
  })
})

describe('createShare', () => {
  afterEach(() => vi.unstubAllGlobals())

  const stub = (answer: () => Promise<Response>) => {
    const sent: RequestInit[] = []
    vi.stubGlobal(
      'fetch',
      vi.fn(async (_url: string, init: RequestInit) => {
        sent.push(init)
        return answer()
      }),
    )
    return sent
  }

  it('posts the Replay file gzipped and returns the id and token', async () => {
    const sent = stub(async () => new Response('{"id":"abc","token":"tok"}', { status: 201 }))
    const result = await createShare('{"format":"porylabs-replay"}')
    expect(result).toEqual({ id: 'abc', token: 'tok' })
    expect(sent[0].method).toBe('POST')
    expect(new Headers(sent[0].headers).get('Content-Type')).toBe('application/gzip')
    const unzipped = new Response(sent[0].body as ArrayBuffer).body!.pipeThrough(
      new DecompressionStream('gzip'),
    )
    expect(await new Response(unzipped).text()).toBe('{"format":"porylabs-replay"}')
  })

  it.each([
    [413, 'tooBig'],
    [429, 'tooMany'],
    [500, 'failed'],
  ])('a refusal with %i is %s', async (status, error) => {
    stub(async () => new Response('{}', { status }))
    expect(await createShare('{}')).toEqual({ error })
  })

  it('offline when the request fails', async () => {
    stub(async () => {
      throw new TypeError('Failed to fetch')
    })
    expect(await createShare('{}')).toEqual({ error: 'offline' })
  })
})

describe('stopping a link', () => {
  afterEach(() => vi.unstubAllGlobals())

  const answer = (status: number | 'offline') => {
    const sent: { url: string; init: RequestInit }[] = []
    vi.stubGlobal(
      'fetch',
      vi.fn(async (url: string, init: RequestInit) => {
        sent.push({ url, init })
        if (status === 'offline') throw new TypeError('Failed to fetch')
        return new Response(status === 204 ? null : '{}', { status })
      }),
    )
    return sent
  }
  const link = { id: 'abc', fingerprint: 'f', when: 1, token: 'tok' }

  it('deletes /api/share/<id> with its token', async () => {
    const sent = answer(204)
    expect(await stopShare(link)).toBe('stopped')
    expect(sent[0].url).toBe('/api/share/abc')
    expect(sent[0].init.method).toBe('DELETE')
    expect(new Headers(sent[0].init.headers).get('Authorization')).toBe('Bearer tok')
  })

  it.each([
    [404, 'stopped'],
    [500, { error: 'failed' }],
    [429, { error: 'failed' }],
    ['offline', { error: 'offline' }],
  ] as const)('answered %s is %j', async (status, result) => {
    answer(status)
    expect(await stopShare(link)).toEqual(result)
  })

  it("stops only the links this browser made, keeping those it couldn't stop", async () => {
    const sent: string[] = []
    vi.stubGlobal(
      'fetch',
      vi.fn(async (url: string) => {
        sent.push(url)
        return new Response(null, { status: url.endsWith('/bad') ? 500 : 204 })
      }),
    )
    const opened = { id: 'opened', fingerprint: 'f', when: 1 }
    const bad = { ...link, id: 'bad' }
    expect(await stopMadeLinks([link, opened, bad])).toEqual({
      left: [opened, bad],
      error: 'failed',
    })
    expect(sent).toEqual(['/api/share/abc', '/api/share/bad'])
  })
})

describe('the link', () => {
  it('is /s/<id> on the site, with ?at only past the start', () => {
    expect(shareUrl('https://porylabs.com', 'abc', null)).toBe('https://porylabs.com/s/abc')
    expect(shareUrl('https://porylabs.com', 'abc', 17)).toBe('https://porylabs.com/s/abc?at=17')
  })

  it("names the position in the player's own turn count", () => {
    expect(turnWords('Your turn 3')).toBe('your turn 3')
    expect(turnWords("Opponent's turn 2")).toBe("opponent's turn 2")
    expect(turnWords("Player 1's turn 2")).toBe("Player 1's turn 2")
  })
})

describe("Delete's offer to stop a Replay's links", () => {
  it('says "its link" for one, and counts two or more', () => {
    expect(stopOffer(1)).toBe('Also stop sharing its link?')
    expect(stopOffer(2)).toBe('Also stop sharing its 2 links?')
  })
})
