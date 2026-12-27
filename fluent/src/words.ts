export type Lookup = { word: string; dictionary: string }

export function sameLookup(a: Lookup, b: Lookup) {
  return a.word === b.word && a.dictionary === b.dictionary
}

export function recentLookups(items: Lookup[], item: Lookup) {
  return [item, ...items.filter(other => !sameLookup(other, item))].slice(0, 50)
}

export function toggleWord(items: Lookup[], item: Lookup) {
  const rest = items.filter(other => !sameLookup(other, item))
  return rest.length === items.length ? [item, ...items] : rest
}

export function readSaved(raw: string | null): Lookup[] {
  if (!raw) return []
  try {
    const data: unknown = JSON.parse(raw)
    if (!Array.isArray(data)) return []
    return data.flatMap(item =>
      typeof item?.word === 'string' && item.word.trim() && typeof item.dictionary === 'string'
        ? [{ word: item.word, dictionary: item.dictionary }] : [])
  } catch {
    return []
  }
}
