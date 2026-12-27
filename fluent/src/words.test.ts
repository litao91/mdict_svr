import { describe, expect, it } from 'vitest'
import { readSaved, recentLookups, toggleWord } from './words'

describe('saved and recent words', () => {
  const apple = { word: 'apple', dictionary: 'CALD4' }
  const oxford = { word: 'apple', dictionary: 'OALD9' }
  const all = { word: 'café', dictionary: '' }

  it('keeps the same word in two dictionaries and removes only the chosen one', () => {
    const both = toggleWord([apple], oxford)
    expect(both).toEqual([oxford, apple])
    expect(toggleWord(both, { ...apple })).toEqual([oxford])
    expect(both).toHaveLength(2)
  })

  it('reads only the fields required to reopen a saved word', () => {
    expect(readSaved(null)).toEqual([])
    expect(readSaved('{')).toEqual([])
    expect(readSaved('{}')).toEqual([])
    expect(readSaved(JSON.stringify([null, 4, {}, { word: ' ', dictionary: '' },
      { ...all, ignored: true }, apple]))).toEqual([all, apple])
  })

  it('deduplicates recent lookups within their dictionary and keeps the last 50', () => {
    expect(recentLookups([oxford, apple], apple)).toEqual([apple, oxford])
    const many = Array.from({ length: 50 }, (_, i) => ({ word: String(i), dictionary: '' }))
    expect(recentLookups(many, all)).toEqual([all, ...many.slice(0, 49)])
  })
})
