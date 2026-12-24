import { expect, it } from 'vitest'
import { datesText } from './source.ts'

it('says the dates the lists are from, with both years where they differ', () => {
  const source = { lists: 9429, tournaments: 46, from: '2026-11-07', to: '2026-12-22' }
  expect(datesText(source)).toBe('November 7 to December 22, 2026')
  expect(datesText({ ...source, to: '2027-01-04' })).toBe('November 7, 2026 to January 4, 2027')
})
