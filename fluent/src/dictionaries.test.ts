import { describe, expect, it } from 'vitest'
import { lookupOrder, readOrder, reconcile, searchParams } from './dictionaries'

const names = ['A', 'B', 'C, & 中文']
const custom = [
  { name: names[2], enabled: true },
  { name: names[1], enabled: false },
  { name: names[0], enabled: true },
]

describe('All dictionaries', () => {
  it('keeps default requests short and explicit dictionaries independent', () => {
    const regular = reconcile(names, [])
    expect(lookupOrder(names, regular)).toEqual([])
    expect(searchParams({ word: 'apple' }, '', []).toString()).toBe('word=apple')
    const order = lookupOrder(names, custom)
    expect(order).toEqual(['C, & 中文', 'A'])
    const query = searchParams({ prefix: 'ap' }, '', order)
    expect(new URLSearchParams(query.toString()).getAll('dict')).toEqual(order)
    expect(searchParams({ word: 'apple' }, 'B', order).getAll('dict')).toEqual(['B'])
  })

  it('restores order by name and appends new dictionaries only to full collections', () => {
    const full = [...names].reverse().map(name => ({ name, enabled: true }))
    expect(lookupOrder(names, full)).toEqual([...names].reverse())
    const changed = ['new', 'C, & 中文', 'B']
    expect(reconcile(changed, full).map(item => item.name)).toEqual(['C, & 中文', 'B', 'new'])
    const saved = readOrder(JSON.stringify(custom))
    expect(lookupOrder(changed, reconcile(changed, saved))).toEqual(['C, & 中文'])
    expect(reconcile(names, [...custom, ...custom])).toEqual(custom)
  })

  it('recovers if preferences are corrupt or every selected dictionary is missing', () => {
    for (const raw of [null, 'not-json', '{}', '[null,{"name":"A"}]']) {
      expect(lookupOrder(names, reconcile(names, readOrder(raw)))).toEqual([])
    }
    expect(reconcile(['B'], custom)).toEqual([{ name: 'B', enabled: true }])
  })
})
