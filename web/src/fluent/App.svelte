<script lang="ts">
  import { onMount } from 'svelte'
  import Login from './Login.svelte'

  type ReaderComponent = typeof import('./Reader.svelte').default
  let Reader = $state<ReaderComponent>()
  let signingIn = $state(location.pathname === '/login')
  let failed = $state(false)

  // Keep only lookup parameters across the authentication boundary.
  function route(path: string) {
    const url = new URL(path, location.origin)
    const query = new URLSearchParams(location.search)
    for (const key of ['word', 'dict']) {
      const value = query.get(key)
      if (value) url.searchParams.set(key, value)
    }
    return url
  }

  function showLogin(clear = false) {
    Reader = undefined
    signingIn = true
    history.replaceState(null, '', clear ? '/login' : route('/login'))
  }

  async function openReader() {
    const url = route('/')
    // A custom --web build has its own shell and entry module.
    if (document.body.hasAttribute('data-external')) {
      location.replace(url)
      return
    }
    signingIn = false
    failed = false
    history.replaceState(history.state, '', url)
    try {
      Reader = (await import('./Reader.svelte')).default
    } catch {
      failed = true
    }
  }

  onMount(() => {
    if (!signingIn) void openReader()
  })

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
