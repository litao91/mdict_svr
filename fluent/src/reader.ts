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

export type Definition = Section[] | { html: string; dictionaries: string[] }

export function lookupURL(word: string, dictionary: string, linked: string[] = []) {
  const params = new URLSearchParams()
  if (word) params.set('word', word)
  for (const name of dictionary ? [dictionary] : linked) params.append('dict', name)
  return params.size ? '/?' + params : '/'
}

export function resourceURL(section: Section, item: Media) {
  const path = item.path.split('/').map(encodeURIComponent).join('/')
  return '/res/' + encodeURIComponent(section.name) + '/' + path
}

export function recordingLabels({ name, audio }: Pick<Section, 'name' | 'audio'>) {
  const counts = { UK: 0, US: 0 }
  return audio.map((item, index) => {
    const file = item.path.toLowerCase()
    const parts = file.split(/[/_.]/)
    const cambridge = name === 'CALD4' && file.endsWith('.spx')
    const british = parts.includes('uk') || parts.includes('gb') || (cambridge && file.startsWith('uk'))
    const region = british ? 'UK' : parts.includes('us') || cambridge ? 'US' : undefined
    if (region) {
      const count = ++counts[region]
      return count === 1 ? region : region + ' ' + count
    }
    const label = item.label.trim()
    if (label && label.toLowerCase() !== 'audio') return label
    return audio.length === 1 ? 'Play' : 'Clip ' + (index + 1)
  })
}

// Hover previews and clipboard text exclude the image and audio controls.
export function plainText(sections: Section[]) {
  return sections.filter(section => section.runs.some(run => run.text.trim())).map(section => {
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
