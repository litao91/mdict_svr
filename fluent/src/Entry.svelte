<script lang="ts">
  import { onDestroy } from 'svelte'
  import { MediaQuery } from 'svelte/reactivity'
  import Gallery from './Gallery.svelte'
  import Original from './Original.svelte'
  import { lookupURL, plainText, recordingLabels, resourceURL, wordAt, type Definition, type Section } from './reader'

  let { data, current, dictionary, linked, fontSize, hover, follow, searchAll, notify, preview, keydown, saved, onSave }: {
    data: Definition
    current: string
    dictionary: string
    linked: string[]
    fontSize: number
    hover: boolean
    follow: (word: string) => void
    searchAll: () => void
    saved: boolean
    onSave: () => void
    notify: (message: string) => void
    keydown: (event: KeyboardEvent) => void
    preview: (word: string, signal: AbortSignal) => Promise<Section[]>
  } = $props()

  let definition: HTMLDivElement
  let original = $state<Original>()
  const shortScreen = new MediaQuery('(max-height: 480px)')
  const single = $derived(Array.isArray(data) && data.length === 1 ? data[0] : undefined)
  // In All, even a lone match needs its source label. On short screens keep
  // recordings in the scrollable content so the word leaves room to read.
  const inline = $derived(dictionary && !shortScreen.current ? single : undefined)
  let audio: HTMLAudioElement | undefined
  let playing = $state('')
  let loading = $state(false)
  let failed = $state.raw<{ url: string; section: Section }>()
  let expanded = $state.raw<Section>()
  let gallery: Gallery
  const unavailable = new Set<string>()
  let tooltip = $state<{ word: string; text: string; x: number; y: number }>()
  let timer: number | undefined
  let hovering: AbortController | undefined

  export function text() {
    return Array.isArray(data) ? plainText(data) : original?.text() ?? ''
  }

  export function hidePreview() {
    clearTimeout(timer)
    hovering?.abort()
    tooltip = undefined
  }

  onDestroy(() => {
    hidePreview()
    stop()
  })

  function stop() {
    const clip = audio
    audio = undefined
    playing = ''
    loading = false
    failed = undefined
    if (clip) {
      clip.pause()
      clip.removeAttribute('src')
      clip.load()
    }
  }

  function expand(section?: Section) {
    const previous = expanded
    if (previous && previous.audio.slice(2).some(item => resourceURL(previous, item) === (playing || failed?.url))) stop()
    expanded = section
  }

  export function dismissMedia() {
    if (playing || failed) stop()
    else if (expanded) expand()
    else return false
    return true
  }

  export function pronounce(index: number) {
    if (!Array.isArray(data)) return
    const section = data.find(section => section.audio.length > index)
    if (section) play(resourceURL(section, section.audio[index]), section)
  }

  function play(url: string, section?: Section) {
    const same = playing === url
    stop()
    if (same) return
    const clip = new Audio(url)
    audio = clip
    playing = url
    loading = true
    clip.onplaying = () => {
      if (audio === clip) loading = false
    }
    clip.onpause = clip.onended = () => {
      if (audio === clip) playing = ''
    }
    // A stream may fail after play() resolves. Ignore late events from
    // a cancelled clip, including the error caused by clearing its src.
    const onFailure = () => {
      if (audio !== clip) return
      stop()
      if (section) failed = { url, section }
      else notify('This recording is unavailable.')
    }
    clip.onerror = onFailure
    clip.play().catch(onFailure)
  }

  function enlarge(src: string) {
    hidePreview()
    if (!Array.isArray(data)) return
    const pictures = data.flatMap(section => section.images.map(item => ({
      src: resourceURL(section, item), alt: item.label || current, source: section.name,
    }))).filter(item => !unavailable.has(item.src))
    const index = pictures.findIndex(item => item.src === src)
    if (index >= 0) gallery.open(pictures, index)
  }

  function clickWord(event: MouseEvent) {
    const target = event.target as Element
    if (!target.closest('.entry-text') || !getSelection()?.isCollapsed) return
    if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return
    const label = target.closest('a')?.dataset.word || wordAt(definition, event.clientX, event.clientY)
    if (label) {
      event.preventDefault()
      follow(label)
    }
  }

  function point(event: PointerEvent) {
    hidePreview()
    if (!hover || !(event.target as Element).closest('.entry-text') || event.buttons || event.pointerType === 'touch') return
    const { clientX: x, clientY: y } = event
    timer = window.setTimeout(async () => {
      const word = wordAt(definition, x, y)
      if (!word) return
      hovering = new AbortController()
      const { signal } = hovering
      tooltip = {
        word, text: 'Looking up…',
        x: Math.min(x + 14, innerWidth - Math.min(352, innerWidth - 24) - 12),
        y: y + 206 <= innerHeight ? y + 20 : Math.max(8, y - 196),
      }
      try {
        const sections = await preview(word, signal)
        if (!signal.aborted && tooltip) tooltip.text = plainText(sections) || 'No text available.'
      } catch (error) {
        if (!signal.aborted && tooltip) tooltip.text = (error as Error).message
      }
    }, 450)
  }
</script>

<svelte:window onblur={hidePreview} />

{#snippet recordings(section: Section, extra: boolean)}
  {@const labels = recordingLabels(section)}
  {#each extra ? labels.slice(2) : labels.slice(0, 2) as label, index}
    {@const url = resourceURL(section, section.audio[extra ? index + 2 : index])}
    {@const active = playing === url}
    {@const title = [active ? 'Stop' : 'Play', label === 'Play' ? '' : label, 'pronunciation'].filter(Boolean).join(' ')}
    <button class="recording" class:playing={active} {title} aria-label={title} aria-busy={active && loading} onclick={() => play(url, section)}>
      <svg viewBox="0 0 24 24" aria-hidden="true">
        {#if active && loading}
          <circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/>
        {:else if active}
          <rect x="5" y="5" width="14" height="14" rx="2" fill="currentColor"/>
        {:else}
          <path d="M11 4 5 9H2v6h3l6 5ZM16 8a6 6 0 0 1 0 8m3-11a10 10 0 0 1 0 14"/>
        {/if}
      </svg>
      <span>{active && label === 'Play' ? 'Stop' : label}</span>
    </button>
  {/each}
{/snippet}

{#snippet pronunciation(section: Section)}
  {@const more = expanded === section}
  <span class="pronunciation">
    {#if section.pronunciation}
      {#if section.audio.length}
        {@const url = resourceURL(section, section.audio[0])}
        <button class="phonetics" class:playing={playing === url} title={playing === url ? 'Stop pronunciation' : 'Play pronunciation'}
          onclick={() => play(url, section)}>/{section.pronunciation}/</button>
      {:else}
        <span>/{section.pronunciation}/</span>
      {/if}
    {/if}
    {@render recordings(section, false)}
    {#if section.audio.length > 2}
      <button class="more-recordings" aria-expanded={more} onclick={() => expand(more ? undefined : section)}>
        {more ? 'Less' : '+' + (section.audio.length - 2) + ' more'}
      </button>
    {/if}
  </span>
{/snippet}

{#snippet recordingDetails(section: Section)}
  {#if expanded === section}
    <div class="pronunciation additional">{@render recordings(section, true)}</div>
  {/if}
  {#if failed?.section === section}
    {@const url = failed.url}
    <div class="recording-error">
      <span role="alert">This recording is unavailable.</span>
      <button class="retry" onclick={() => play(url, section)}>Retry</button>
      <button aria-label="Dismiss recording error" title="Dismiss (Esc)" onclick={stop}>
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 6l12 12M6 18 18 6"/></svg>
      </button>
    </div>
  {/if}
{/snippet}

<section id="result">
  <div class="entry-heading">
    <div class="head">
      <h1 id="headword">{current}</h1>
      {#if inline}<span id="ipa">{@render pronunciation(inline)}</span>{/if}
    </div>
    <button id="save-word" aria-pressed={saved} aria-label="Save word"
      title={saved ? 'Remove from saved words' : 'Save word in this browser'} onclick={onSave}>
      <svg viewBox="0 0 24 24"><path d="M5 5q0-2 2-2h10q2 0 2 2v16l-7-5-7 5Z"/></svg>
      <span>{saved ? 'Saved' : 'Save'}</span>
    </button>
  </div>
  {#if inline}{@render recordingDetails(inline)}{/if}
  {#if inline?.part}<div id="part" class="part">{inline.part}</div>{/if}
  <!-- Clicking plain text is an additional pointer shortcut. Links and controls are keyboard accessible. -->
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div id="definition" bind:this={definition} onclick={clickWord} onpointermove={point} onpointerleave={hidePreview}>
    {#if Array.isArray(data)}
      {#each data as section}
        <div class="sense">
          {#if !inline}
            <div class="source-name">
              <strong>{section.name}</strong>
              {@render pronunciation(section)}
            </div>
            {@render recordingDetails(section)}
            {#if section.part}<div class="part">{section.part}</div>{/if}
          {/if}
          {#if single?.audio.length && !single.images.length && !single.runs.some(run => run.text.trim())}
            <div class="audio-only">
              This entry has recordings only.
              {#if dictionary}<button onclick={searchAll}>Look up in All</button>{/if}
            </div>
          {/if}
          {#if section.images.length}
            <div class="illustrations">
              {#each section.images as item}
                {@const src = resourceURL(section, item)}
                {@const alt = item.label || current}
                <button title="Enlarge image" aria-label={'Enlarge image of ' + alt} onclick={() => enlarge(src)}>
                  <img {src} {alt} loading="lazy" onerror={e => {
                    unavailable.add(src)
                    e.currentTarget.parentElement!.hidden = true
                  }}>
                </button>
              {/each}
            </div>
          {/if}
          {#if section.runs.length}
            <div class="entry-text">
              {#each section.runs as run}
                {#if run.link}
                  <a href={lookupURL(run.link, dictionary, linked)} data-word={run.link} class:bold={run.bold} class:italic={run.italic}>{run.text}</a>
                {:else if run.bold || run.italic}
                  <span class:bold={run.bold} class:italic={run.italic}>{run.text}</span>
                {:else}
                  {run.text}
                {/if}
              {/each}
            </div>
          {/if}
        </div>
      {/each}
    {:else}
      {#if !dictionary && data.dictionaries.length === 1}
        <div class="source-name"><strong>{data.dictionaries[0]}</strong></div>
      {/if}
      <Original bind:this={original} html={data.html} {fontSize} {follow} {play} {keydown} />
    {/if}
  </div>
</section>

{#if tooltip}
  <div id="preview" style:left={tooltip.x + 'px'} style:top={tooltip.y + 'px'}>
    <div><strong>{tooltip.word}</strong><span>{dictionary || 'All'}</span></div>
    <p>{tooltip.text}</p>
  </div>
{/if}

<Gallery bind:this={gallery} word={current} />
