<script lang="ts">
  import { onMount, tick } from 'svelte'
  import { bindings, shortcut } from './shortcuts'
  import Entry from './Entry.svelte'
  import { lookupURL, type Definition, type Section } from './reader'

  type DictInfo = { name: string; title: string; entries: number }
  const primary = /Mac|iPhone|iPad/.test(navigator.platform) ? '⌘' : 'Ctrl'
  const defaultSize = 17
  let help: HTMLDialogElement
  let { onLogout }: { onLogout: (clear?: boolean) => void } = $props()

  let dictionaries = $state.raw<DictInfo[]>([])
  let dictionary = $state('')
  let hover = $state(localStorage.getItem('hover') === 'true')
  let original = $state(false)
  let fontSize = $state(defaultSize)
  let menu = $state<'catalog' | 'settings' | null>(null)
  let input: HTMLInputElement
  let article: HTMLElement
  let entry = $state<Entry>()
  let prefix = $state('')
  let current = $state('')
  let snapback = $state('')
  let suggestions = $state<string[]>([])
  let recent = $state<string[]>([])
  let result = $state.raw<Definition>()
  let status = $state('Opening dictionary…')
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
  const words = $derived(!prefix.trim() ? recent :
    result && !suggestions.includes(current) ? [current, ...suggestions] : suggestions)

  async function request<T>(route: string, signal: AbortSignal, params?: Record<string, string>): Promise<T> {
    if (params && dictionary) params = { ...params, dict: dictionary }
    const response = await fetch(params ? route + '?' + new URLSearchParams(params) : route, { signal })
    if (response.status === 401) {
      onLogout()
      throw new Error('Sign in again to continue.')
    }
    if (response.status === 404) throw new Error('No entry found. Try another dictionary.')
    if (!response.ok) throw new Error('Unable to load the dictionary. Please try again.')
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
    const url = lookupURL(word, dictionary)
    if (replace || url === location.pathname + location.search) {
      history.replaceState({ position, prefix, snapback }, '', url)
    } else {
      last = ++position
      history.pushState({ position, prefix, snapback }, '', url)
    }
  }

  function restore(initial = false) {
    const params = new URLSearchParams(location.search)
    const word = params.get('word')?.trim() || ''
    const name = params.get('dict') ?? (initial && !word ? localStorage.getItem('dictionary') : '')
    dictionary = dictionaries.find(d => d.name === name)?.name ?? ''
    localStorage.setItem('dictionary', dictionary)
    menu = null
    prefix = history.state?.prefix ?? word
    snapback = history.state?.snapback ?? ''
    position = history.state?.position ?? 0
    last = Math.max(position, last)
    saveRoute(word, true)
    void reveal('sources')
    search(false, word)
  }

  onMount(() => {
    const controller = new AbortController()
    const { signal } = controller
    request<{ dictionaries: DictInfo[] }>('/dicts', signal).then(info => {
      if (signal.aborted) return
      dictionaries = info.dictionaries
      restore(true)
      void tick().then(() => input.focus())
    }).catch(error => {
      if (!signal.aborted) status = error.message
    })
    return () => {
      controller.abort()
      pending?.abort()
      suggesting?.abort()
      clearTimeout(suggestTimer)
      clearTimeout(noticeTimer)
    }
  })

  function selectDictionary(name: string) {
    menu = null
    dictionary = name
    localStorage.setItem('dictionary', name)
    void reveal('sources')
    search(false, current || prefix.trim())
  }

  async function lookup(label: string) {
    pending?.abort()
    pending = new AbortController()
    const { signal } = pending
    current = label
    result = undefined
    status = 'Searching…'
    article.scrollTop = 0
    saveRoute(label)
    void reveal('words')
    try {
      let data: Definition = original ? [] : await preview(label, signal)
      if (signal.aborted) return
      if (!data.length) {
        data = await request<{ html: string }>('/lookup', signal, { word: label, format: 'json' })
      }
      if (signal.aborted) return
      result = data
      status = ''
      recent = [label, ...recent.filter(word => word !== label)].slice(0, 50)
      void reveal('words')
    } catch (error) {
      if (!signal.aborted) status = (error as Error).message
    }
  }

  function search(live: boolean, exact = prefix.trim()) {
    clearTimeout(suggestTimer)
    suggesting?.abort()
    pending?.abort()
    const typed = prefix.trim()
    suggestions = []
    current = ''
    result = undefined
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
        const data = await request<{ words: string[] }>('/suggest', signal, { prefix: typed })
        if (!signal.aborted) suggestions = data.words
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
    if (!label) input.focus()
  }

  function choose(label: string) {
    snapback = ''
    if (!prefix.trim()) openWord(label)
    else void lookup(label)
  }

  function type(event: Event) {
    prefix = input.value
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
      // Let the browser navigate outside the app at the ends of its history.
      if ((action === 'back' && !position) || (action === 'forward' && position >= last)) return
      event.preventDefault()
      if (event.repeat && ['hover', 'help', 'copy'].includes(action)) return
      menu = null
      switch (action) {
        case 'search':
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
      } else openWord('')
    } else if (event.target === input && ['ArrowUp', 'ArrowDown'].includes(event.key)) {
      const i = suggestions.indexOf(current)
      const label = suggestions[Math.max(0, i + (event.key === 'ArrowUp' ? -1 : 1))]
      if (label) choose(label)
    } else return
    event.preventDefault()
  }
</script>

<svelte:window onpopstate={() => restore()} onkeydown={keydown}
  onpointerdown={event => { if (!(event.target as Element).closest('.menu, [aria-controls]')) menu = null }} />

{#snippet dictionaryList(catalog: boolean)}
  <button value="" title="All" aria-current={!dictionary} onclick={() => selectDictionary('')}><span>All</span></button>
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
    <div class="divider"></div>
    <button id="smaller" title="Decrease text size" aria-label="Decrease text size" onclick={() => zoom(-1)}>A</button>
    <button id="larger" title="Increase text size" aria-label="Increase text size" onclick={() => zoom(1)}>A</button>
    <div class="divider"></div>
    <button id="options" title="Options" aria-label="Options" aria-controls="settings" aria-expanded={menu === 'settings'}
      onclick={event => toggleMenu('settings', event.currentTarget)}>
      <svg viewBox="0 0 24 24"><path d="M3 7h5m4 0h9M3 17h10m4 0h4M12 7a2.5 2.5 0 1 1-5 0 2.5 2.5 0 1 1 5 0Zm5 10a2.5 2.5 0 1 1-5 0 2.5 2.5 0 1 1 5 0Z"/></svg>
    </button>
    <form id="search" role="search" class="field" onsubmit={event => { event.preventDefault(); search(false) }}>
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
    <aside aria-label="Suggested words">
      {#if !prefix.trim() && words.length}<div id="recent">Recent Searches</div>{/if}
      <div id="words">
        {#each words as label}
          <button aria-current={current === label} onclick={() => choose(label)}><span>{label}</span></button>
        {/each}
      </div>
    </aside>
    <article aria-label="Dictionary entry" bind:this={article} onscroll={() => entry?.hidePreview()}>
      {#if result}
        <Entry bind:this={entry} data={result} {current} {dictionary} {fontSize} {hover} {notify} {preview} {keydown}
          follow={word => openWord(word, snapback || current)} />
      {:else if status}
        <div id="status" role="status">{status}</div>
      {:else}
        <div id="empty">
          <svg viewBox="0 0 24 24"><path d="M12 6Q8 3 2 4v15q6-1 10 2 4-3 10-2V4Q16 3 12 6Zm0 0v15M5 8l4 1m-4 3 4 1"/></svg>
          <h1>Look up a word</h1>
          Search for a word or phrase above.
        </div>
      {/if}
    </article>
  </main>
  <div id="catalog" class="menu" hidden={menu !== 'catalog'}>{@render dictionaryList(true)}</div>
  <div id="settings" class="menu" hidden={menu !== 'settings'}>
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
      <dt>Browse suggestions</dt><dd><kbd>↑ / ↓</kbd></dd>
      <dt>Exact lookup</dt><dd><kbd>Enter</kbd></dd>
      <dt>Close or clear</dt><dd><kbd>Esc</kbd></dd>
    </dl>
  </dialog>
  <div id="notice" role="status">{notice}</div>
</div>
