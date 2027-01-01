<script lang="ts">
  import { onMount, tick } from 'svelte'
  import { MediaQuery } from 'svelte/reactivity'
  import { bindings, shortcut } from './shortcuts'
  import DictionaryOrder from './DictionaryOrder.svelte'
  import { lookupOrder, readOrder, reconcile, searchParams, type Choice } from './dictionaries'
  import Entry from './Entry.svelte'
  import { lookupURL, type Definition, type Section } from './reader'
  import { readSaved, recentLookups, sameLookup, toggleWord, type Lookup } from './words'

  type DictInfo = { name: string; title: string; entries: number }
  type Meaning = { dictionary: string; text: string }
  type Suggestions = { words: string[]; previews?: Record<string, Meaning> }
  class ReaderError extends Error {}
  class MissingEntry extends ReaderError {}
  const primary = /Mac|iPhone|iPad/.test(navigator.platform) ? '⌘' : 'Ctrl'
  const defaultSize = 17
  const savedKey = 'mdict.savedWords'
  const orderKey = 'mdict.dictionaryOrder'
  const savedSize = Number(localStorage.getItem('mdict.fontSize'))
  let help: HTMLDialogElement
  let { onLogout }: { onLogout: (clear?: boolean) => void } = $props()

  let dictionaries = $state.raw<DictInfo[]>([])
  let preferences = $state.raw<Choice[]>(readOrder(localStorage.getItem(orderKey)))
  // A link with repeated dict parameters temporarily overrides the saved All.
  let linked = $state.raw<string[]>([])
  let customizing = $state(false)
  let dictionary = $state('')
  let hover = $state(localStorage.getItem('hover') === 'true')
  let original = $state(false)
  let fontSize = $state(Number.isInteger(savedSize) && savedSize >= 12 && savedSize <= 32 ? savedSize : defaultSize)
  let menu = $state<'catalog' | 'settings' | null>(null)
  let input: HTMLInputElement
  let article: HTMLElement
  let entry = $state<Entry>()
  let prefix = $state('')
  let current = $state('')
  let snapback = $state('')
  let suggestions = $state<string[]>([])
  const mobile = new MediaQuery('(max-width: 700px), (max-width: 1024px) and (pointer: coarse)')
  let meanings = $state.raw(new Map<string, Meaning>())
  let recent = $state.raw<Lookup[]>([])
  let saved = $state.raw<Lookup[]>(readSaved(localStorage.getItem(savedKey)))
  let showingSaved = $state(false)
  let result = $state.raw<Definition>()
  let status = $state('Opening dictionary…')
  let failure = $state<'catalog' | 'lookup' | 'missing'>()
  let notice = $state('')
  let position = $state(0)
  let last = $state(0)
  let pending: AbortController | undefined
  let suggesting: AbortController | undefined
  let suggestTimer: number | undefined
  let noticeTimer: number | undefined

  const sources = $derived(dictionaries.map(d => ({
    name: d.name, entries: d.entries,
    label: d.title?.trim() && d.title !== 'Title (No HTML code allowed)' ? d.title : d.name,
  })))
  const names = $derived(dictionaries.map(d => d.name))
  const choices = $derived(linked.length
    ? [...linked, ...names.filter(name => !linked.includes(name))].map(name => ({ name, enabled: linked.includes(name) }))
    : reconcile(names, preferences))
  const order = $derived(lookupOrder(names, choices))
  const subset = $derived(order.length > 0 && order.length < names.length)
  const words = $derived(result && !suggestions.includes(current) ? [current, ...suggestions] : suggestions)
  const selection = $derived({ word: current, dictionary })
  const savedIndex = $derived(saved.findIndex(item => sameLookup(item, selection)))
  const collection = $derived(showingSaved ? saved : !prefix.trim() ? recent : null)
  const completing = $derived(mobile.current && !collection && meanings.size > 0)

  async function request<T>(route: string, signal: AbortSignal, params?: Record<string, string>): Promise<T> {
    const response = await fetch(params ? route + '?' + searchParams(params, dictionary, order) : route, { signal })
    if (response.status === 401) {
      onLogout()
      throw new Error('Sign in again to continue.')
    }
    if (response.status === 404 && route === '/lookup') {
      throw new MissingEntry('No entry found. Try another word or dictionary.')
    }
    if (response.status === 429) throw new ReaderError('Too many requests. Try again in a moment.')
    if (response.status === 408 || response.status >= 500) {
      throw new ReaderError(`Server temporarily unavailable (HTTP ${response.status}).`)
    }
    if (!response.ok) throw new ReaderError('Unable to load the dictionary. Please try again.')
    return response.json()
  }

  function preview(word: string, signal: AbortSignal) {
    return request<Section[]>('/lookup', signal, { word, format: 'reader' })
  }

  function notify(message: string) {
    notice = message
    clearTimeout(noticeTimer)
    noticeTimer = window.setTimeout(() => notice = '', 3000)
  }

  async function logout() {
    menu = null
    try {
      const response = await fetch('/session', { method: 'DELETE' })
      if (response.ok || response.status === 401) onLogout(true)
      else notify('Could not sign out. Please try again.')
    } catch {
      notify('Could not sign out. Please try again.')
    }
  }

  async function copy() {
    menu = null
    if (!entry) return
    try {
      const text = entry.text()
      if (!text.trim()) {
        notify('This entry has no text to copy.')
        return
      }
      if (navigator.clipboard) {
        await navigator.clipboard.writeText(text)
      } else {
        // Browsers may omit the Clipboard API on a remote HTTP connection.
        const field = document.createElement('textarea')
        field.value = text
        field.style.position = 'fixed'
        field.style.opacity = '0'
        const focused = document.activeElement
        document.body.append(field)
        try {
          field.select()
          if (!document.execCommand('copy')) throw new Error('Clipboard unavailable')
        } finally {
          field.remove()
          if (focused instanceof HTMLElement) focused.focus()
        }
      }
      notify('Definition copied')
    } catch {
      notify('Could not copy the definition.')
    }
  }

  async function reveal(id: string) {
    await tick()
    document.querySelector('#' + id + ' [aria-current=true]')?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
  }

  // The URL identifies the displayed entry. Keep the typed prefix and return
  // arrow in history state so revisiting a suggestion restores its siblings.
  function saveRoute(word: string, replace = false) {
    const url = lookupURL(word, dictionary, linked)
    if (replace || url === location.pathname + location.search) {
      history.replaceState({ position, prefix, snapback }, '', url)
    } else {
      last = ++position
      history.pushState({ position, prefix, snapback }, '', url)
    }
  }

  function restore(initial = false) {
    if (!dictionaries.length) return
    const params = new URLSearchParams(location.search)
    const word = params.get('word')?.trim() || ''
    const selected = [...new Set(params.getAll('dict').filter(name => names.includes(name)))]
    linked = selected.length > 1 ? selected : []
    dictionary = selected.length === 1 ? selected[0] : ''
    if (initial && !word && !params.has('dict')) {
      const saved = localStorage.getItem('dictionary')
      if (saved && names.includes(saved)) dictionary = saved
    }
    if (!linked.length) localStorage.setItem('dictionary', dictionary)
    menu = null
    prefix = history.state?.prefix ?? word
    snapback = history.state?.snapback ?? ''
    position = history.state?.position ?? 0
    last = Math.max(position, last)
    saveRoute(word, true)
    void reveal('sources')
    search(false, word)
  }

  async function openCatalog() {
    pending?.abort()
    pending = new AbortController()
    const { signal } = pending
    status = 'Opening dictionary…'
    failure = undefined
    try {
      const info = await request<{ dictionaries: DictInfo[] }>('/dicts', signal)
      if (signal.aborted) return
      if (!info.dictionaries.length) throw new ReaderError('This server has no dictionaries.')
      dictionaries = info.dictionaries
      restore(true)
      void tick().then(() => input.focus())
    } catch (error) {
      if (signal.aborted) return
      status = error instanceof ReaderError ? error.message : 'Could not load the dictionary list. Check your connection.'
      failure = 'catalog'
    }
  }

  onMount(() => {
    void openCatalog()
    return () => {
      pending?.abort()
      suggesting?.abort()
      clearTimeout(suggestTimer)
      clearTimeout(noticeTimer)
    }
  })

  function selectDictionary(name: string) {
    menu = null
    if (!dictionaries.length) return
    linked = []
    dictionary = name
    localStorage.setItem('dictionary', name)
    void reveal('sources')
    search(false, current || prefix.trim())
  }

  function customize() {
    menu = null
    entry?.hidePreview()
    customizing = true
  }

  function closeOrder() {
    customizing = false
    input.focus()
  }

  function applyOrder(draft: Choice[]) {
    const custom = lookupOrder(names, draft)
    if (!draft.some(item => item.enabled)) return
    preferences = custom.length ? draft : []
    closeOrder()
    selectDictionary('')
    try {
      if (custom.length) localStorage.setItem(orderKey, JSON.stringify(draft))
      else localStorage.removeItem(orderKey)
    } catch {
      notify('Dictionary order changed for this session only.')
    }
  }

  function storageChanged(event: StorageEvent) {
    if (event.key === savedKey || event.key === null) saved = readSaved(event.newValue)
    if (event.key === orderKey || event.key === null) {
      preferences = readOrder(event.newValue)
      if (!dictionary && !linked.length) search(false, current || prefix.trim())
    }
  }

  function reopen(item: Lookup) {
    if (item.dictionary && !sources.some(source => source.name === item.dictionary)) {
      notify('This dictionary is unavailable on the server.')
      return
    }
    linked = []
    dictionary = item.dictionary
    localStorage.setItem('dictionary', dictionary)
    void reveal('sources')
    openWord(item.word)
  }

  function toggleSavedList() {
    menu = null
    entry?.hidePreview()
    showingSaved = !showingSaved
    void reveal('words')
  }

  function saveWord(item: Lookup) {
    const updated = toggleWord(saved, item)
    try {
      if (updated.length) localStorage.setItem(savedKey, JSON.stringify(updated))
      else localStorage.removeItem(savedKey)
      saved = updated
      if (showingSaved) void reveal('words')
    } catch {
      notify('Could not update saved words in this browser.')
    }
  }

  async function lookup(label: string) {
    pending?.abort()
    pending = new AbortController()
    const { signal } = pending
    current = label
    result = undefined
    notice = ''
    failure = undefined
    status = 'Searching…'
    article.scrollTop = 0
    saveRoute(label)
    void reveal('words')
    try {
      let data: Definition = original ? [] : await preview(label, signal)
      if (signal.aborted) return
      if (!data.length) {
        data = await request<Definition>('/lookup', signal, { word: label, format: 'json' })
      }
      if (signal.aborted) return
      result = data
      status = ''
      recent = recentLookups(recent, { word: label, dictionary })
      void reveal('words')
    } catch (error) {
      if (signal.aborted) return
      failure = error instanceof MissingEntry ? 'missing' : 'lookup'
      status = error instanceof ReaderError ? error.message : 'Could not load this entry. Check your connection.'
    }
  }

  function search(live: boolean, exact = prefix.trim()) {
    if (!dictionaries.length) return
    clearTimeout(suggestTimer)
    suggesting?.abort()
    pending?.abort()
    const typed = prefix.trim()
    suggestions = []
    meanings = new Map()
    current = ''
    result = undefined
    failure = undefined
    if (!typed) {
      status = ''
      saveRoute('')
      return
    }
    if (live) status = 'Searching…'
    else void lookup(exact)
    suggesting = new AbortController()
    const { signal } = suggesting
    suggestTimer = window.setTimeout(async () => {
      try {
        const params: Record<string, string> = { prefix: typed }
        if (live && mobile.current) params.preview = 'true'
        const data = await request<Suggestions>('/suggest', signal, params)
        if (!signal.aborted) {
          suggestions = data.words
          if (data.previews) meanings = new Map(Object.entries(data.previews))
        }
      } catch {
        // Exact lookup still works if suggestions are unavailable.
      }
      if (signal.aborted) return
      if (live) void lookup(suggestions[0] || typed)
      else void reveal('words')
    }, live ? 220 : 0)
  }

  function openWord(label: string, back = '') {
    snapback = back
    prefix = label
    search(false)
    if (!label) {
      showingSaved = false
      input.focus()
    }
  }

  function choose(label: string) {
    snapback = ''
    if (!prefix.trim()) openWord(label)
    else void lookup(label)
  }

  function acceptSuggestion(label: string) {
    if (mobile.current) {
      meanings = new Map()
      input.blur()
    }
    if (current === label && result) {
      article.scrollTop = 0
      void reveal('words')
    } else choose(label)
  }

  function submit(event: SubmitEvent) {
    event.preventDefault()
    if (mobile.current) input.blur()
    search(false)
  }

  function type(event: Event) {
    prefix = input.value
    showingSaved = false
    snapback = ''
    if (!(event instanceof InputEvent && event.isComposing)) search(true)
  }

  async function toggleMenu(id: 'settings' | 'catalog', trigger: HTMLButtonElement) {
    entry?.hidePreview()
    menu = menu === id ? null : id
    if (!menu) return
    await reveal(id)
    if (trigger.matches(':focus-visible')) {
      const panel = document.getElementById(id)!
      const focus = panel.querySelector<HTMLButtonElement>('[aria-current=true]') ?? panel.querySelector('button')
      focus?.focus()
    }
  }

  function toggleHover() {
    menu = null
    entry?.hidePreview()
    hover = !hover
    localStorage.setItem('hover', String(hover))
  }

  function zoom(delta: number) {
    fontSize = delta ? Math.max(12, Math.min(32, fontSize + delta)) : defaultSize
    try {
      localStorage.setItem('mdict.fontSize', String(fontSize))
    } catch {
      notify('Text size changed for this session only.')
    }
  }

  function showHelp() {
    menu = null
    entry?.hidePreview()
    help.showModal()
  }

  function keydown(event: KeyboardEvent) {
    if (event.defaultPrevented || event.isComposing || event.altKey) return
    if (event.repeat && (event.key === '/' || event.key === 'Escape')) return
    const action = shortcut(event)
    if (help.open && action === 'help') {
      event.preventDefault()
      help.close()
      return
    }
    if (document.querySelector('dialog[open]')) return
    if (action) {
      if (action === 'saveWord' && !result) return
      // Let the browser navigate outside the app at the ends of its history.
      if ((action === 'back' && !position) || (action === 'forward' && position >= last)) return
      event.preventDefault()
      if (event.repeat && ['hover', 'help', 'copy', 'saveWord', 'savedWords', 'firstRecording', 'secondRecording'].includes(action)) return
      menu = null
      switch (action) {
        case 'search':
          showingSaved = false
          input.focus()
          input.select()
          break
        case 'previous':
        case 'next': {
          const names = ['', ...sources.map(d => d.name)]
          const index = names.indexOf(dictionary) + (action === 'next' ? 1 : -1)
          selectDictionary(names[(index + names.length) % names.length])
          break
        }
        case 'back': history.back(); break
        case 'forward': history.forward(); break
        case 'copy': void copy(); break
        case 'saveWord': saveWord(selection); break
        case 'savedWords': toggleSavedList(); break
        case 'firstRecording': entry?.pronounce(0); break
        case 'secondRecording': entry?.pronounce(1); break
        case 'hover': toggleHover(); break
        case 'larger': zoom(1); break
        case 'smaller': zoom(-1); break
        case 'reset': zoom(0); break
        case 'help': showHelp(); break
      }
      return
    }
    if (event.ctrlKey || event.metaKey || event.shiftKey) return
    if (event.key === 'Escape') {
      if (menu) {
        document.querySelector<HTMLButtonElement>('[aria-expanded=true]')?.focus()
        menu = null
      } else if (!entry?.dismissMedia()) {
        if (showingSaved) toggleSavedList()
        else openWord('')
      }
    } else if (showingSaved && ['ArrowUp', 'ArrowDown'].includes(event.key)) {
      const item = saved[Math.max(0, savedIndex + (event.key === 'ArrowUp' ? -1 : 1))]
      if (item) reopen(item)
    } else if (event.target === input && ['ArrowUp', 'ArrowDown'].includes(event.key)) {
      const i = suggestions.indexOf(current)
      const label = suggestions[Math.max(0, i + (event.key === 'ArrowUp' ? -1 : 1))]
      if (label) choose(label)
    } else return
    event.preventDefault()
  }
</script>

<svelte:window onpopstate={() => restore()} onkeydown={keydown}
  onstorage={storageChanged}
  onresize={() => { void reveal('sources'); void reveal('words') }}
  onclick={event => { if (completing && (event.target as Element).closest('article')) meanings = new Map() }}
  onpointerdown={event => { if (!(event.target as Element).closest('.menu, [aria-controls]')) menu = null }} />

{#snippet dictionaryList(catalog: boolean)}
  <button value="" title={subset ? order.length + ' of ' + names.length + ' dictionaries' : 'All'}
    aria-current={!dictionary} onclick={() => selectDictionary('')}>
    <span>All</span>
    {#if subset}<small class="source-count">{order.length}/{names.length}</small>{/if}
  </button>
  {#each sources as source}
    <button value={source.name} title={source.label} aria-current={dictionary === source.name} onclick={() => selectDictionary(source.name)}>
      <span>{!catalog && [...source.name].length <= 12 ? source.name : source.label}</span>
      {#if catalog}<small>{source.entries}</small>{/if}
    </button>
  {/each}
{/snippet}

<div class="reader" style:--size={fontSize + 'px'}>
  <header>
    <div class="brand"><img alt="" src="/_mdict/books.svg">Dictionary</div>
    <div class="divider"></div>
    <button id="back" title="Back" aria-label="Back" disabled={position <= 0} onclick={() => history.back()}>
      <svg viewBox="0 0 24 24"><path d="M20 12H4m7-7-7 7 7 7"/></svg>
    </button>
    <button id="next" title="Forward" aria-label="Forward" disabled={position >= last} onclick={() => history.forward()}>
      <svg viewBox="0 0 24 24"><path d="M4 12h16m-7-7 7 7-7 7"/></svg>
    </button>
    <button id="saved" aria-pressed={showingSaved} aria-label="Saved words"
      title={'Saved words in this browser (' + primary + '+B)'} onclick={toggleSavedList}>
      <svg viewBox="0 0 24 24"><path d="M4 6q0-2 2-2h10M8 9q0-2 2-2h8q2 0 2 2v12l-6-4-6 4Z"/></svg>
      <span>Saved</span>
      {#if saved.length}<small>{saved.length}</small>{/if}
    </button>
    <button id="smaller" title="Decrease text size" aria-label="Decrease text size" onclick={() => zoom(-1)}>A</button>
    <button id="larger" title="Increase text size" aria-label="Increase text size" onclick={() => zoom(1)}>A</button>
    <div class="divider"></div>
    <button id="options" title="Options" aria-label="Options" aria-controls="settings" aria-expanded={menu === 'settings'}
      onclick={event => toggleMenu('settings', event.currentTarget)}>
      <svg viewBox="0 0 24 24"><path d="M3 7h5m4 0h9M3 17h10m4 0h4M12 7a2.5 2.5 0 1 1-5 0 2.5 2.5 0 1 1 5 0Zm5 10a2.5 2.5 0 1 1-5 0 2.5 2.5 0 1 1 5 0Z"/></svg>
    </button>
    <form id="search" role="search" class="field" onsubmit={submit}>
      <svg viewBox="0 0 24 24"><path d="M17 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0Zm-2 5 6 6"/></svg>
      <input id="word" aria-label="Search" autocomplete="off" autocapitalize="none" spellcheck="false"
        enterkeyhint="search" placeholder="Search" disabled={!dictionaries.length} bind:this={input} value={prefix} oninput={type} oncompositionend={type}>
      <button type="button" id="return" aria-label="Return to search" title="Return to search" hidden={!snapback}
        onclick={() => openWord(snapback)}><svg viewBox="0 0 24 24"><path d="M20 18v-4q0-6-6-6H4m5-5L4 8l5 5"/></svg></button>
      <button type="button" id="clear" aria-label="Clear search" title="Clear search" hidden={!prefix}
        onclick={() => openWord('')}><svg viewBox="0 0 24 24"><path d="M6 6l12 12M6 18 18 6"/></svg></button>
    </form>
  </header>
  <nav aria-label="Dictionaries">
    <div id="sources">{@render dictionaryList(false)}</div>
    <button id="more" title="All dictionaries" aria-label="All dictionaries" aria-controls="catalog" aria-expanded={menu === 'catalog'}
      onclick={event => toggleMenu('catalog', event.currentTarget)}>
      <svg viewBox="0 0 24 24"><path d="m5 6 6 6-6 6m8-12 6 6-6 6"/></svg>
    </button>
  </nav>
  <main>
    <aside class:reviewing={showingSaved} class:completing aria-label={showingSaved ? 'Saved words' : collection ? 'Recent searches' : 'Suggested words'}>
      {#if collection && (showingSaved || collection.length)}
        <div class="collection-title">
          <span>{showingSaved ? 'Saved words' : 'Recent searches'}</span>
          {#if showingSaved}
            <button aria-label="Close saved words" title="Close (Esc)" onclick={toggleSavedList}>
              <svg viewBox="0 0 24 24" aria-hidden="true">
                <path class="dismiss" d="M6 6l12 12M6 18 18 6"/>
                <path class="return" d="M20 12H4m7-7-7 7 7 7"/>
              </svg>
            </button>
          {/if}
        </div>
      {/if}
      {#if showingSaved && !saved.length}
        <div class="empty-saved">
          <svg viewBox="0 0 24 24"><path d="M5 5q0-2 2-2h10q2 0 2 2v16l-7-5-7 5Z"/></svg>
          Choose Save beside a word to review it here.
        </div>
      {/if}
      <div id="words">
        {#if collection}
          {#each collection as item}
            {@const source = item.dictionary || 'All'}
            <div class="word-row" class:selected={sameLookup(selection, item)}>
              <button class="reopen" title={item.word + ' · ' + source} aria-current={sameLookup(selection, item)}
                onclick={() => reopen(item)}>
                <span>{item.word}</span><small>{source}</small>
              </button>
              {#if showingSaved}
                <button class="remove-saved" aria-label={'Remove ' + item.word + ' from ' + source}
                  title="Remove from saved words" onclick={() => saveWord(item)}>
                  <svg viewBox="0 0 24 24"><path d="M6 6l12 12M6 18 18 6"/></svg>
                </button>
              {/if}
            </div>
          {/each}
        {:else}
          {#each words as label, index}
            {@const meaning = completing ? meanings.get(label) : undefined}
            <button aria-current={current === label} aria-label={label}
              aria-describedby={meaning?.text ? 'meaning-' + index : undefined} onclick={() => acceptSuggestion(label)}>
              <span>{label}</span>
              {#if meaning?.text}
                {#if !dictionary}<small title={meaning.dictionary}>{meaning.dictionary}</small>{/if}
                <span class="suggestion-meaning" id={'meaning-' + index}>{meaning.text}</span>
              {/if}
            </button>
          {/each}
        {/if}
      </div>
    </aside>
    <article aria-label="Dictionary entry" bind:this={article} onscroll={() => entry?.hidePreview()}>
      {#if result}
        <Entry bind:this={entry} data={result} {current} {dictionary} {linked} {fontSize} {hover} {notify} {preview} {keydown}
          saved={savedIndex >= 0} onSave={() => saveWord(selection)}
          searchAll={() => selectDictionary('')} follow={word => openWord(word, snapback || current)} />
      {:else if status}
        <div id="status" role="status">
          {#if failure && current}<h1>{current}</h1>{/if}
          {status}
          {#if failure === 'catalog'}
            <button onclick={openCatalog}>Retry</button>
          {:else if failure === 'lookup'}
            <button onclick={() => lookup(current)}>Retry</button>
          {:else if failure === 'missing' && dictionary}
            <button onclick={() => selectDictionary('')}>Look up in All</button>
          {/if}
        </div>
      {:else}
        <div id="empty">
          <svg viewBox="0 0 24 24"><path d="M12 6Q8 3 2 4v15q6-1 10 2 4-3 10-2V4Q16 3 12 6Zm0 0v15M5 8l4 1m-4 3 4 1"/></svg>
          <h1>Look up a word</h1>
          Search for a word or phrase above.
        </div>
      {/if}
    </article>
  </main>
  <div id="catalog" class="menu" hidden={menu !== 'catalog'}>
    <button id="customize-all" disabled={!names.length} onclick={customize}>
      Customize All<svg viewBox="0 0 24 24"><path d="M6 20V4m-4 4 4-4 4 4M18 4v16m-4-4 4 4 4-4"/></svg>
    </button>
    <hr>
    {@render dictionaryList(true)}
  </div>
  <div id="settings" class="menu" hidden={menu !== 'settings'}>
    <button disabled={!names.length} onclick={customize}>Customize All</button>
    <button id="hover" aria-pressed={hover} onclick={toggleHover}>Hover lookup</button>
    <button id="original" aria-pressed={original} onclick={() => {
      original = !original
      menu = null
      if (current) void lookup(current)
    }}>Original entry</button>
    <hr>
    <button id="copy" hidden={!result} onclick={copy}>Copy definition<svg viewBox="0 0 24 24"><path d="M8 10a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2h-9a2 2 0 0 1-2-2V10ZM4 16a2 2 0 0 1-1-2V5a2 2 0 0 1 2-2h9a2 2 0 0 1 2 1"/></svg></button>
    <button id="show-shortcuts" onclick={showHelp}>Keyboard shortcuts<kbd>{primary} + /</kbd></button>
    <button id="logout" onclick={logout}>Sign out</button>
  </div>
  {#if customizing}
    <DictionaryOrder {names} {choices} apply={applyOrder} dismiss={closeOrder} />
  {/if}
  <dialog id="shortcuts" bind:this={help} aria-labelledby="shortcut-title" onclose={() => input.focus()}>
    <div class="head">
      <h2 id="shortcut-title">Keyboard shortcuts</h2>
      <button aria-label="Close shortcuts" onclick={() => help.close()}>
        <svg viewBox="0 0 24 24"><path d="M6 6l12 12M6 18 18 6"/></svg>
      </button>
    </div>
    <dl>
      {#each bindings as [label, keys]}
        <dt>{label}</dt><dd><kbd>{primary} + {keys}</kbd></dd>
      {/each}
      <dt>First / second recording</dt><dd><kbd>F8 / Shift + F8</kbd></dd>
      <dt>Browse suggestions</dt><dd><kbd>↑ / ↓</kbd></dd>
      <dt>Exact lookup</dt><dd><kbd>Enter</kbd></dd>
      <dt>Close or clear</dt><dd><kbd>Esc</kbd></dd>
    </dl>
  </dialog>
  <div id="notice" role="status">{notice}</div>
</div>
