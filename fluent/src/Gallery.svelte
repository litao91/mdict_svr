<script lang="ts">
  type Picture = { src: string; alt: string; source: string }
  type Point = { x: number; y: number }
  let { word }: { word: string } = $props()
  let dialog: HTMLDialogElement
  let surface: HTMLDivElement
  let pictures = $state.raw<Picture[]>([])
  let index = $state(0)
  let picture = $derived(pictures[index])
  let failed = $state(false)
  let frameWidth = $state(0)
  let frameHeight = $state(0)
  let naturalWidth = $state(0)
  let naturalHeight = $state(0)
  let fit = $derived(naturalWidth && naturalHeight
    ? Math.min(frameWidth / naturalWidth, frameHeight / naturalHeight, Math.max(2.5, 300 / Math.max(naturalWidth, naturalHeight)))
    : 0)
  let compact = $derived(pictures.length === 1 && naturalWidth > 0)
  let zoom = $state(1)
  let x = $state(0)
  let y = $state(0)
  let dragging = $state(false)
  const pointers = new Map<number, PointerEvent>()

  export function open(items: Picture[], start: number) {
    pictures = items
    select(start)
    dialog.showModal()
  }

  function select(next: number) {
    index = (next + pictures.length) % pictures.length
    naturalWidth = naturalHeight = x = y = 0
    zoom = 1
    failed = dragging = false
    pointers.clear()
  }

  function limit(value: number, size: number, frame: number) {
    const edge = Math.max(0, (size * zoom - frame) / 2)
    return Math.max(-edge, Math.min(edge, value))
  }

  function move(dx: number, dy: number) {
    x = limit(x + dx, naturalWidth * fit, frameWidth)
    y = limit(y + dy, naturalHeight * fit, frameHeight)
  }

  // Keep the point under the cursor stationary as the picture scales.
  function scale(value: number, pivot?: Point, shift: Point = { x: 0, y: 0 }) {
    const rect = surface.getBoundingClientRect()
    const next = Math.min(4, Math.max(1, value))
    const delta = next / zoom - 1
    zoom = next
    const dx = pivot ? pivot.x - rect.left - rect.width / 2 : 0
    const dy = pivot ? pivot.y - rect.top - rect.height / 2 : 0
    move((x - dx) * delta + shift.x, (y - dy) * delta + shift.y)
  }

  function wheel(event: WheelEvent) {
    event.preventDefault()
    const unit = event.deltaMode === WheelEvent.DOM_DELTA_PIXEL ? 1 : 24
    scale(zoom * Math.exp(-event.deltaY * unit / 200), event)
  }

  function press(event: PointerEvent) {
    if (event.button !== 0 || pointers.size >= 2) return
    surface.setPointerCapture(event.pointerId)
    pointers.set(event.pointerId, event)
    dragging = zoom > 1
  }

  function drag(event: PointerEvent) {
    const previous = pointers.get(event.pointerId)
    if (!previous) return
    pointers.set(event.pointerId, event)
    if (pointers.size === 2) {
      const [a, b] = pointers.values()
      const fixed = event === a ? b : a
      const distance = (p: PointerEvent) => Math.hypot(p.clientX - fixed.clientX, p.clientY - fixed.clientY)
      const before = distance(previous)
      // Each event moves one finger. Scale around the old midpoint and
      // carry that point with both fingers, including during a parallel pan.
      const pivot = { x: (previous.x + fixed.x) / 2, y: (previous.y + fixed.y) / 2 }
      const shift = { x: (event.x - previous.x) / 2, y: (event.y - previous.y) / 2 }
      scale(before > 0 ? zoom * distance(event) / before : zoom, pivot, shift)
      dragging = true
    } else if (zoom > 1) {
      move(event.clientX - previous.clientX, event.clientY - previous.clientY)
    }
  }

  function release(event: PointerEvent) {
    pointers.delete(event.pointerId)
    if (!pointers.size) dragging = false
  }

  function keydown(event: KeyboardEvent) {
    if (!dialog?.open || event.defaultPrevented || event.isComposing || event.altKey) return
    switch (event.key) {
      case 'ArrowLeft': if (pictures.length > 1) select(index - 1); break
      case 'ArrowRight': if (pictures.length > 1) select(index + 1); break
      case '+':
      case '=': scale(zoom + 0.5); break
      case '-': scale(zoom - 0.5); break
      case '0': scale(1); break
      default: return
    }
    event.preventDefault()
  }
</script>

<svelte:window onkeydown={keydown} onresize={() => { if (dialog?.open) scale(1) }} />

<!-- The close button and Escape duplicate the backdrop shortcut. -->
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<dialog id="lightbox" bind:this={dialog} aria-label="Enlarged dictionary image"
  style:max-width={compact ? Math.max(420, naturalWidth * 2 + 48) + 'px' : undefined}
  style:max-height={compact ? Math.max(360, naturalHeight * 2 + 88) + 'px' : undefined}
  onclick={event => { if (event.target === dialog) dialog.close() }}
  onclose={() => { pictures = []; pointers.clear() }}>
  <div class="gallery-bar">
    <div class="gallery-title"><strong>{word}</strong><span>{picture?.source}</span></div>
    <div class="gallery-zoom">
      <button aria-label="Zoom out" title="Zoom out (−)" disabled={zoom <= 1} onclick={() => scale(zoom - 0.5)}>−</button>
      <button aria-label="Fit image" title="Fit image (0)" onclick={() => scale(1)}>{zoom === 1 ? 'Fit' : Math.round(zoom * 100) + '%'}</button>
      <button aria-label="Zoom in" title="Zoom in (+)" disabled={zoom >= 4} onclick={() => scale(zoom + 0.5)}>+</button>
    </div>
    {#if pictures.length > 1}
      <div class="gallery-nav">
        <button aria-label="Previous image" title="Previous image (←)" onclick={() => select(index - 1)}>
          <svg viewBox="0 0 24 24"><path d="M20 12H4m7-7-7 7 7 7"/></svg>
        </button>
        <span aria-live="polite">{index + 1} / {pictures.length}</span>
        <button aria-label="Next image" title="Next image (→)" onclick={() => select(index + 1)}>
          <svg viewBox="0 0 24 24"><path d="M4 12h16m-7-7 7 7-7 7"/></svg>
        </button>
      </div>
    {/if}
    <button class="gallery-close" aria-label="Close image" title="Close image (Esc)" onclick={() => dialog.close()}>
      <svg viewBox="0 0 24 24"><path d="M6 18 18 6M6 6l12 12"/></svg>
    </button>
  </div>
  <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
  <div class="gallery-image" bind:this={surface} bind:clientWidth={frameWidth} bind:clientHeight={frameHeight}
    class:zoomed={zoom > 1} class:dragging
    onpointerdown={press} onpointermove={drag} onlostpointercapture={release} onwheel={wheel}
    onclick={() => { if (zoom === 1) dialog.close() }}>
    {#if picture && !failed}
      {#key picture}
        <img src={picture.src} alt={picture.alt} draggable="false" bind:naturalWidth bind:naturalHeight
          style:width={naturalWidth * fit + 'px'}
          style:transform={'translate(' + x + 'px,' + y + 'px) scale(' + zoom + ')'} onerror={() => failed = true}>
      {/key}
    {:else if failed}
      <span role="status">This image is unavailable.</span>
    {/if}
  </div>
</dialog>
