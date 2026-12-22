// Run: node --test tools/queue/ticket-check.test.mjs
import assert from 'node:assert/strict'
import test from 'node:test'
import { checkTicket } from './ticket-check.mjs'

const names = ['Megaton Blower', 'Switch', 'Tool Scrapper']

const body = (rule, build) =>
  [
    '**Blocked by:** none',
    '',
    rule === null ? '' : `**General rule:** ${rule}`,
    '',
    `**What to build:** ${build}`,
    '',
    '**Seams:**',
    '- solver: Megaton Blower takes a Stadium that raises the cost, then retreat.',
    '',
    '**Acceptance criteria:**',
    '- [ ] it works',
  ].join('\n')

test('a solver ticket without a general rule is refused', () => {
  const errors = checkTicket('M6c 28: x', body(null, 'a discard is read'), names)
  assert.equal(errors.length, 1)
  assert.match(errors[0], /General rule/)
})

test('a card named in the title, the rule or what to build is refused; in the seams it is fine', () => {
  const errors = checkTicket(
    'M6c 28: Megaton Blower pays the cost',
    body('a discard from Tool Scrapper', 'Switch and more'),
    names,
  )
  assert.deepEqual(
    errors.map((e) => e.split(' is ')[0]),
    ['"Megaton Blower"', '"Tool Scrapper"', '"Switch"'],
  )
})

test('a general ticket passes', () => {
  const b = body(
    'a discard is read for every place it can take a card from',
    'the discard word read from its fields',
  )
  assert.deepEqual(checkTicket('M6c 28: A discard is read for every place', b, names), [])
})

test('card names match whole words, case-sensitively', () => {
  const b = body('a switch or Switching is not the card', 'nothing')
  assert.deepEqual(checkTicket('M6c 28: x', b, names), [])
})

test('--special-case skips the card check but not the rule line', () => {
  assert.deepEqual(
    checkTicket('M6c 28: Switch', body('Switch', 'Switch'), names, { specialCase: true }),
    [],
  )
  assert.equal(
    checkTicket('M6c 28: Switch', body(null, 'x'), names, { specialCase: true }).length,
    1,
  )
})

test('a ticket that states a general rule is checked however its seams are written', () => {
  const b = body('a discard from Tool Scrapper', 'nothing').replace('- solver: ', '- ')
  assert.equal(checkTicket('M6d 01: x', b, names).length, 1)
})

test('owner tickets, and tickets with no solver seam and no general rule, are not checked', () => {
  assert.deepEqual(checkTicket('[owner] M6c 28: Switch', body(null, 'Switch'), names), [])
  assert.deepEqual(checkTicket('M6c 28: Switch', 'no seams here', names), [])
})
