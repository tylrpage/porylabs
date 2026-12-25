// The files the drill commands write for the dev server, in `data/.cache` (not committed).

import { renameSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import type { Daily, DailyFile, ServedDaily } from '../../src/drill/daily.ts'
import type { Source } from '../../src/drill/source.ts'

/** The repo's. */
export const ROOT = fileURLToPath(new URL('../../../', import.meta.url))
export const DAILIES_FILE = join(ROOT, 'data/.cache/dailies.json')
export const SET_FILE = join(ROOT, 'data/.cache/drill-set.json')

/** Beside the file first, so a crash midway leaves the last one. */
export function saveFile(file: string, text: string): void {
  writeFileSync(`${file}.tmp`, text)
  renameSync(`${file}.tmp`, file)
}

export const saveDailies = (made: DailyFile): void =>
  saveFile(DAILIES_FILE, `${JSON.stringify(made)}\n`)

/** A daily as the page gets it. Fields are copied one by one, so nothing else the writer knows gets in. */
export const servedDaily = (
  { day, questions }: Daily,
  decks: string[],
  source: Source,
): ServedDaily => ({ day, questions, decks, source })
