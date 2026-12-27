// Plain text, IME input and ordinary editing shortcuts belong to the field.
type Key = Pick<KeyboardEvent, 'key' | 'ctrlKey' | 'metaKey' | 'altKey' | 'shiftKey' | 'isComposing' | 'defaultPrevented'>

export function shortcut(event: Key) {
  if (event.defaultPrevented || event.isComposing || event.altKey) return
  const key = event.key.toLowerCase()
  if (!event.metaKey && !event.ctrlKey) {
    if (key === 'f8') return event.shiftKey ? 'secondRecording' : 'firstRecording'
    return
  }
  if (key === '+' || key === '=') return 'larger'
  if (event.shiftKey) return key === 'h' ? 'hover' : undefined
  switch (key) {
    case 'k':
    case 'f': return 'search'
    case 'arrowup': return 'previous'
    case 'arrowdown': return 'next'
    case '[': return 'back'
    case ']': return 'forward'
    case 'enter': return 'copy'
    case 'd': return 'saveWord'
    case 'b': return 'savedWords'
    case '-': return 'smaller'
    case '0': return 'reset'
    case '/': return 'help'
  }
}

export const bindings = [
  ['Focus and select search', 'F / K'],
  ['Previous / next dictionary', '↑ / ↓'],
  ['Back / forward', '[ / ]'],
  ['Copy definition', 'Enter'],
  ['Save word / show saved', 'D / B'],
  ['Toggle hover lookup', 'Shift + H'],
  ['Larger / smaller text', '+ / −'],
  ['Reset text size', '0'],
  ['Keyboard shortcuts', '/'],
]
