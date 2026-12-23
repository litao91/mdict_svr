<script lang="ts">
  import { onDestroy } from 'svelte'

  let { html, fontSize, follow, play, keydown }: {
    html: string
    fontSize: number
    follow: (word: string) => void
    play: (url: string) => void
    keydown: (event: KeyboardEvent) => void
  } = $props()

  let frame: HTMLIFrameElement
  let observer: ResizeObserver | undefined
  let srcdoc = $derived(`<!doctype html><meta charset="utf-8"><style>
    body { margin: 0; display: flow-root; overflow-wrap: anywhere; color: #1f2329; font: 17px/1.53 "Segoe UI", -apple-system, "DejaVu Sans", sans-serif }
    img, video { max-width: 100%; height: auto } a { color: #0f6cbd }
    h3 { font: 600 16px system-ui; color: #0f6cbd } hr { border: 0; border-top: 1px solid #dfe3e9; margin: 1.5em 0 }
  </style>` + html)

  export function text() {
    return frame.contentDocument?.body.innerText ?? ''
  }

  function resize(size: number) {
    const body = frame.contentDocument?.body
    if (body) body.style.fontSize = size + 'px'
  }
  $effect(() => resize(fontSize))
  onDestroy(() => observer?.disconnect())

  function loaded() {
    const doc = frame.contentDocument
    if (!doc?.body) return
    resize(fontSize)
    observer?.disconnect()
    observer = new ResizeObserver(() => {
      frame.style.height = Math.ceil(doc.body.getBoundingClientRect().height) + 24 + 'px'
    })
    observer.observe(doc.body)
    // Keyboard events in the sandboxed document do not bubble to the reader.
    doc.addEventListener('keydown', keydown)
    doc.addEventListener('click', event => {
      const link = (event.target as Element).closest<HTMLAnchorElement>('a[href]')
      if (!link) return
      event.preventDefault()
      const url = new URL(link.href, location.href)
      if (url.origin !== location.origin) return
      const word = url.searchParams.get('word')
      if (url.pathname === '/lookup' && word) follow(word)
      else if (url.pathname.startsWith('/res/')) play(url.href)
      else if (url.hash) doc.getElementById(url.hash.slice(1))?.scrollIntoView()
    })
  }
</script>

<!-- Publisher scripts stay disabled. The parent handles links and audio. -->
<iframe title="Definition" sandbox="allow-same-origin" bind:this={frame} onload={loaded} {srcdoc}></iframe>
