import { describe, expect, it } from 'vitest'
import { shortcut } from './shortcuts'

const ctrl = { ctrlKey: true, metaKey: false, altKey: false, shiftKey: false, isComposing: false, defaultPrevented: false }

describe('reader shortcuts', () => {
  it.each([
    ['f', 'search'], ['k', 'search'], ['ArrowUp', 'previous'], ['ArrowDown', 'next'],
    ['[', 'back'], [']', 'forward'], ['Enter', 'copy'], ['/', 'help'],
    ['d', 'saveWord'], ['b', 'savedWords'],
    ['=', 'larger'], ['-', 'smaller'], ['0', 'reset'],
  ])('handles Ctrl or Command with %s', (key, action) => {
    expect(shortcut({ ...ctrl, key })).toBe(action)
    expect(shortcut({ ...ctrl, key, metaKey: true, ctrlKey: false })).toBe(action)
    expect(shortcut({ ...ctrl, key, ctrlKey: false })).toBeUndefined()
  })

  it('handles shifted characters', () => {
    expect(shortcut({ ...ctrl, key: '+', shiftKey: true })).toBe('larger')
    expect(shortcut({ ...ctrl, key: 'H', shiftKey: true })).toBe('hover')
    expect(shortcut({ ...ctrl, key: 'h' })).toBeUndefined()
  })

  it('chooses recordings without taking over print or IME shortcuts', () => {
    const play = { ...ctrl, ctrlKey: false, key: 'F8' }
    expect(shortcut(play)).toBe('firstRecording')
    expect(shortcut({ ...play, shiftKey: true })).toBe('secondRecording')
    expect(shortcut({ ...play, isComposing: true })).toBeUndefined()
    expect(shortcut({ ...play, ctrlKey: true })).toBeUndefined()
    expect(shortcut({ ...play, altKey: true })).toBeUndefined()
    expect(shortcut({ ...ctrl, key: 'p' })).toBeUndefined()
  })

  it('leaves text editing, composition and AltGr alone', () => {
    for (const key of ['c', 'v', 'x', 'a', 'z']) expect(shortcut({ ...ctrl, key })).toBeUndefined()
    expect(shortcut({ ...ctrl, key: 'Enter', isComposing: true })).toBeUndefined()
    expect(shortcut({ ...ctrl, key: '[', altKey: true })).toBeUndefined()
    expect(shortcut({ ...ctrl, key: 'f', defaultPrevented: true })).toBeUndefined()
  })
})
