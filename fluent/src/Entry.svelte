<script lang="ts">
  import { onDestroy, tick } from 'svelte'
  import Original from './Original.svelte'
  import { lookupURL, plainText, recordingLabel, resourceURL, wordAt, type Definition, type Section } from './reader'

  let { data, current, dictionary, fontSize, hover, follow, notify, preview, keydown }: {
    data: Definition
    current: string
    dictionary: string
    fontSize: number
    hover: boolean
    follow: (word: string) => void
    notify: (message: string) => void
    keydown: (event: KeyboardEvent) => void
    preview: (word: string, signal: AbortSignal) => Promise<Section[]>
  } = $props()

  let definition: HTMLDivElement
  let original = $state<Original>()
  let single = $derived(Array.isArray(data) && data.length === 1 ? data[0] : undefined)
  let audio: HTMLAudioElement | undefined
  let playing = $state('')
  let dialog: HTMLDialogElement
  let enlarged = $state<{ src: string; alt: string }>()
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
    audio?.pause()
    audio = undefined
  })

  function play(url: string, key = url) {
    audio?.pause()
    const clip = new Audio(url)
    audio = clip
    playing = key
    clip.onpause = clip.onended = () => {
      if (audio === clip) playing = ''
    }
    clip.play().catch(() => {
      if (audio !== clip) return
      playing = ''
      notify('This recording is unavailable.')
    })
  }

  async function enlarge(src: string, alt: string) {
    hidePreview()
    enlarged = { src, alt }
    await tick()
    dialog.showModal()
  }

  function clickWord(event: MouseEvent) {
    const target = event.target as Element
    if (target.closest('button') || !getSelection()?.isCollapsed) return
    if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return
    const label = target.closest('a')?.dataset.word || wordAt(definition, event.clientX, event.clientY)
    if (label) {
      event.preventDefault()
      follow(label)
    }
  }

  function point(event: PointerEvent) {
    hidePreview()
    if (!hover || (event.target as Element).closest('button') || event.buttons || event.pointerType === 'touch') return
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

{#snippet pronunciation(section: Section)}
  <span class="pronunciation">
    {#if section.pronunciation}
      {#if section.audio.length}
        {@const url = resourceURL(section, section.audio[0])}
        <button class="phonetics" class:playing={playing === 'ipa:' + url} title="Play pronunciation"
          onclick={() => play(url, 'ipa:' + url)}>/{section.pronunciation}/</button>
      {:else}
        <span>/{section.pronunciation}/</span>
      {/if}
    {/if}
    {#each section.audio as item, index}
      {@const url = resourceURL(section, item)}
      {@const label = recordingLabel(section, item, index)}
      {@const title = ['Play', label, 'pronunciation'].filter(Boolean).join(' ')}
      <button class="recording" class:playing={playing === url} {title} aria-label={title} onclick={() => play(url)}>
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M11 4 5 9H2v6h3l6 5ZM16 8a6 6 0 0 1 0 8m3-11a10 10 0 0 1 0 14"/></svg>
        <span>{label}</span>
      </button>
    {/each}
  </span>
{/snippet}

<section id="result">
  <div class="head">
    <h1 id="headword">{current}</h1>
    {#if single}<span id="ipa">{@render pronunciation(single)}</span>{/if}
  </div>
  {#if single?.part}<div id="part">{single.part}</div>{/if}
  <!-- Clicking plain text is an additional pointer shortcut. Links and controls are keyboard accessible. -->
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div id="definition" bind:this={definition} onclick={clickWord} onpointermove={point} onpointerleave={hidePreview}>
    {#if Array.isArray(data)}
      {#each data as section}
        <div class="sense">
          {#if !single}
            <div><strong>{section.name}</strong></div>
            {#if section.pronunciation || section.audio.length || section.part}
              <div>{@render pronunciation(section)} {section.part}</div>
            {/if}
          {/if}
          {#if section.images.length}
            <div class="illustrations">
              {#each section.images as item}
                {@const src = resourceURL(section, item)}
                {@const alt = item.label || current}
                <button title="Enlarge image" aria-label={'Enlarge image of ' + alt} onclick={() => enlarge(src, alt)}>
                  <img {src} {alt} loading="lazy" onerror={e => e.currentTarget.parentElement!.hidden = true}>
                </button>
              {/each}
            </div>
          {/if}
          {#each section.runs as run}
            {#if run.link}
              <a href={lookupURL(run.link, dictionary)} data-word={run.link} class:bold={run.bold} class:italic={run.italic}>{run.text}</a>
            {:else if run.bold || run.italic}
              <span class:bold={run.bold} class:italic={run.italic}>{run.text}</span>
            {:else}
              {run.text}
            {/if}
          {/each}
        </div>
      {/each}
    {:else}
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

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<dialog id="lightbox" bind:this={dialog} aria-label="Enlarged dictionary image"
  onclick={() => dialog.close()} onclose={() => enlarged = undefined}>
  <button aria-label="Close image"><svg viewBox="0 0 24 24"><path d="M6 18 18 6M6 6l12 12"/></svg></button>
  {#if enlarged}<img src={enlarged.src} alt={enlarged.alt}>{/if}
</dialog>
