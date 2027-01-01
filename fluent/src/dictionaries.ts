export type Choice = { name: string; enabled: boolean }

export function readOrder(raw: string | null): Choice[] {
  if (!raw) return []
  try {
    const data: unknown = JSON.parse(raw)
    if (Array.isArray(data)) {
      return data.filter(item => typeof item?.name === 'string' && typeof item.enabled === 'boolean')
    }
  } catch {
    // Invalid preferences must not prevent the reader from opening.
  }
  return []
}

// Names, not catalog positions, identify a dictionary across server updates.
// New titles join a full collection but never silently expand a chosen subset.
export function reconcile(names: string[], saved: Choice[]): Choice[] {
  const remaining = new Set(names)
  const ordered = saved.filter(item => remaining.delete(item.name))
  const includeNew = saved.every(item => item.enabled)
  for (const name of remaining) ordered.push({ name, enabled: includeNew })
  return ordered.some(item => item.enabled) ? ordered : names.map(name => ({ name, enabled: true }))
}

// An empty array keeps the ordinary All request short and in server order.
export function lookupOrder(names: string[], choices: Choice[]): string[] {
  const selected = choices.filter(item => item.enabled).map(item => item.name)
  return selected.length === names.length && selected.every((name, i) => name === names[i]) ? [] : selected
}

export function searchParams(params: Record<string, string>, dictionary: string, order: string[]) {
  const query = new URLSearchParams(params)
  for (const name of dictionary ? [dictionary] : order) query.append('dict', name)
  return query
}
