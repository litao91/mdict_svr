<script lang="ts">
  import { onMount } from 'svelte'
  import Login from './Login.svelte'

  type ReaderComponent = typeof import('./Reader.svelte').default
  let Reader = $state<ReaderComponent>()
  let signingIn = $state(false)
  let failed = $state(false)

  // Keep only lookup parameters across the authentication boundary.
  function route(path: string) {
    const url = new URL(path, location.origin)
    const query = new URLSearchParams(location.search)
    const word = query.get('word')
    if (word) url.searchParams.set('word', word)
    for (const name of query.getAll('dict')) if (name) url.searchParams.append('dict', name)
    return url
  }

  function showLogin(clear = false) {
    Reader = undefined
    signingIn = true
    history.replaceState(null, '', clear ? '/login' : route('/login'))
  }

  async function openReader() {
    const url = route('/')
    signingIn = false
    failed = false
    history.replaceState(history.state, '', url)
    try {
      Reader = (await import('./Reader.svelte')).default
    } catch {
      failed = true
    }
  }

  async function start() {
    // A bookmark can point at /login, and a cross-site link can arrive
    // without the Strict cookie. Check again from this origin.
    if (location.pathname === '/login') {
      const active = await fetch('/health', { signal: AbortSignal.timeout?.(5000) })
        .then(response => response.ok, () => false)
      if (!active) return showLogin()
    }
    await openReader()
  }

  onMount(() => { void start() })

  // Revalidate the session before showing a restored document.
  function restored(event: PageTransitionEvent) {
    if (event.persisted) location.reload()
  }
</script>

<svelte:window onpageshow={restored} />
<svelte:head><title>{signingIn ? 'Connect to Dictionary' : 'Dictionary'}</title></svelte:head>

{#if signingIn}
  <Login connected={openReader} />
{:else if Reader}
  <Reader onLogout={showLogin} />
{:else if failed}
  <div class="entrance">
    <main role="alert">
      Could not load the dictionary.
      <button onclick={() => location.reload()}>Reload</button>
    </main>
  </div>
{:else}
  <div class="entrance" role="status">Opening dictionary…</div>
{/if}
