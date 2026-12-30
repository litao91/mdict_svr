<script lang="ts">
  import { onMount } from 'svelte'

  let { connected }: { connected: () => void } = $props()
  let token = $state('')
  let reveal = $state(false)
  let remember = $state(true)
  let busy = $state(false)
  let message = $state('')
  let input: HTMLInputElement
  onMount(() => input.focus())

  async function login(event: SubmitEvent) {
    event.preventDefault()
    if (busy) return
    busy = true
    message = ''
    try {
      const response = await fetch('/session?remember=' + remember, {
        method: 'POST',
        headers: { Authorization: 'Bearer ' + token.trim() },
      })
      if (response.status === 401) {
        message = 'Invalid token. Check it and try again.'
        input.select()
      } else if (response.ok) {
        token = ''
        if ((await fetch('/health')).ok) connected()
        else message = 'Allow cookies for this site and try again.'
      } else {
        message = 'Sign-in is unavailable. Please try again.'
      }
    } catch {
      message = 'Could not sign in. Check your token and connection.'
    } finally {
      busy = false
    }
  }
</script>

<div class="entrance">
  <main>
    <form id="login" onsubmit={login}>
      <img alt="" src="/_mdict/books.svg">
      <h1>Connect to Dictionary</h1>
      <p>Use your server address and access token.</p>
      <label for="address">Server address</label>
      <div class="field">
        <svg viewBox="0 0 24 24"><path d="M2 12h20M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0Zm-9-9q-8 9 0 18 8-9 0-18Z"/></svg>
        <input id="address" readonly value={location.origin + '/'}>
      </div>
      <label for="token">Access token</label>
      <div class="field">
        <svg viewBox="0 0 24 24"><path d="M21 8a5 5 0 1 1-10 0 5 5 0 1 1 10 0ZM12 12 3 21m5-5 3 3m-6 0 2 2"/></svg>
        <input id="token" type={reveal ? 'text' : 'password'} placeholder="Paste your access token"
          required autocomplete="off" spellcheck="false" autocapitalize="none" aria-describedby="message"
          bind:this={input} bind:value={token} aria-invalid={!!message} oninput={() => message = ''}>
        <button id="reveal" type="button" aria-label="Show access token" aria-pressed={reveal}
          title={reveal ? 'Hide access token' : 'Show access token'} onclick={() => reveal = !reveal}>
          <svg viewBox="0 0 24 24" aria-hidden="true">
            <path d="M2 12s3-7 10-7 10 7 10 7-3 7-10 7S2 12 2 12Z"/>
            <circle cx="12" cy="12" r="3"/>
            {#if reveal}<path d="m3 3 18 18"/>{/if}
          </svg>
        </button>
      </div>
      <div id="message" role="alert">{message}</div>
      <label class="check">
        <input type="checkbox" id="remember" bind:checked={remember} disabled={busy}>
        Keep me signed in for 30 days
      </label>
      {#if location.protocol === 'http:'}<small>HTTP sends your token without encryption.</small>{/if}
      <button type="submit" disabled={busy}>Connect</button>
    </form>
  </main>
</div>
