<script lang="ts">
  import { onMount, tick, untrack } from 'svelte'
  import { reconcile, type Choice } from './dictionaries'

  let { names, choices, apply, dismiss }: {
    names: string[]
    choices: Choice[]
    apply: (draft: Choice[]) => void
    dismiss: () => void
  } = $props()

  let dialog: HTMLDialogElement
  let list: HTMLOListElement
  let draft = $state(untrack(() => choices.map(item => ({ ...item }))))
  const count = $derived(draft.filter(item => item.enabled).length)
  onMount(() => dialog.showModal())

  async function move(index: number, step: number) {
    const to = index + step
    if (to < 0 || to >= draft.length) return
    const focused = document.activeElement
    const [item] = draft.splice(index, 1)
    draft.splice(to, 0, item)
    await tick()
    if (focused instanceof HTMLInputElement) focused.focus({ preventScroll: true })
    list.children[to]?.scrollIntoView({ block: 'nearest' })
  }

  function reset() {
    draft = reconcile(names, [])
    list.scrollTop = 0
  }

  function toggleAll() {
    const enabled = count !== draft.length
    for (const item of draft) item.enabled = enabled
  }
</script>

<dialog id="dictionary-order" bind:this={dialog} aria-labelledby="order-title" aria-describedby="order-description" onclose={dismiss}>
  <div class="title">
    <h2 id="order-title">Customize All</h2>
    <button aria-label="Close" onclick={() => dialog.close()}>
      <svg viewBox="0 0 24 24"><path d="M6 6l12 12M6 18 18 6"/></svg>
    </button>
  </div>
  <p id="order-description">Choose dictionaries and arrange their results from top to bottom.</p>
  <div class="actions">
    <span role="status">{count} of {draft.length} selected</span>
    <button onclick={toggleAll}>{count === draft.length ? 'Clear all' : 'Select all'}</button>
    <button onclick={reset}>Reset</button>
  </div>
  <ol bind:this={list} aria-label="Dictionary order">
    {#each draft as item, index (item.name)}
      <li class:included={item.enabled}>
        <label title={item.name}>
          <input type="checkbox" bind:checked={item.enabled}
            onkeydown={event => {
              if (event.altKey && ['ArrowUp', 'ArrowDown'].includes(event.key)) {
                event.preventDefault()
                void move(index, event.key === 'ArrowUp' ? -1 : 1)
              }
            }}>
          <span>{item.name}</span>
        </label>
        <button disabled={index === 0} aria-label={'Move ' + item.name + ' up'} title="Move up"
          onclick={() => move(index, -1)}>
          <svg viewBox="0 0 24 24"><path d="M12 20V4m-7 7 7-7 7 7"/></svg>
        </button>
        <button disabled={index === draft.length - 1} aria-label={'Move ' + item.name + ' down'} title="Move down"
          onclick={() => move(index, 1)}>
          <svg viewBox="0 0 24 24"><path d="M12 4v16m-7-7 7 7 7-7"/></svg>
        </button>
      </li>
    {/each}
  </ol>
  <footer>
    {#if !count}<small>Choose at least one.</small>{/if}
    <button onclick={() => dialog.close()}>Cancel</button>
    <button class="apply" disabled={!count} onclick={() => apply($state.snapshot(draft))}>Apply</button>
  </footer>
</dialog>
