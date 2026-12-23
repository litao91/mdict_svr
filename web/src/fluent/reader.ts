export interface Media {
  path: string
  label: string
}

export interface Section {
  name: string
  pronunciation: string
  part: string
  images: Media[]
  audio: Media[]
  runs: { text: string; italic: boolean; bold: boolean; link: string | null }[]
}

export type Definition = Section[] | { html: string }

export function lookupURL(word: string, dictionary: string) {
  const params = new URLSearchParams()
  if (word) params.set('word', word)
  if (dictionary) params.set('dict', dictionary)
  return params.size ? '/?' + params : '/'
}

export function resourceURL(section: Section, item: Media) {
  const path = item.path.split('/').map(encodeURIComponent).join('/')
  return '/res/' + encodeURIComponent(section.name) + '/' + path
}

export function recordingLabel(section: Section, item: Media, index: number) {
  const file = item.path.toLowerCase()
  if (/(^|[/_])(uk|gb)([/_.]|$)/.test(file) || /^uk.*\.spx$/.test(file)) return 'UK'
  if (/(^|[/_])us([/_.]|$)/.test(file) || (section.name === 'CALD4' && file.endsWith('.spx'))) return 'US'
  if (item.label && item.label !== 'audio') return item.label
  return section.audio.length === 1 ? '' : String(index + 1)
}

// Hover previews and clipboard text exclude the image and audio controls.
export function plainText(sections: Section[]) {
  return sections.map(section => {
    const heading = sections.length > 1
      ? [section.name, [section.pronunciation && '/' + section.pronunciation + '/', section.part]
          .filter(Boolean).join('  ')].filter(Boolean).join('\n') + '\n'
      : ''
    return heading + section.runs.map(run => run.text).join('')
  }).join('\n\n')
}

// A caret can snap to the nearest word even in a blank margin. Check the
// segment's actual rectangles before following it.
export function wordAt(definition: HTMLElement, x: number, y: number) {
  if (!Intl.Segmenter) return
  const caret = document.caretPositionFromPoint?.(x, y)
  const range = caret ? null : document.caretRangeFromPoint?.(x, y)
  const node = caret?.offsetNode ?? range?.startContainer
  const offset = caret?.offset ?? range?.startOffset
  if (!(node instanceof Text) || !definition.contains(node) || offset === undefined) return
  const bounds = document.createRange()
  const segments = new Intl.Segmenter(undefined, { granularity: 'word' }).segment(node.data)
  for (const pos of [offset, offset - 1]) {
    if (pos < 0 || pos >= node.length) continue
    const segment = segments.containing(pos)
    if (!segment?.isWordLike) continue
    bounds.setStart(node, segment.index)
    bounds.setEnd(node, segment.index + segment.segment.length)
    if ([...bounds.getClientRects()].some(r => x >= r.left && x <= r.right && y >= r.top && y <= r.bottom)) {
      return segment.segment
    }
  }
}
