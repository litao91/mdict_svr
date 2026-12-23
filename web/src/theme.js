// Apply the stored theme before first paint so there is no flash of the
// wrong palette. svelte-widgets/theme stores its choice under the bare key
// `theme` as one of light | dark | system, and writes the resolved value to
// <html data-theme> plus style.colorScheme — mirror that exactly here.
;(() => {
  try {
    const mode = localStorage.getItem('theme') || 'system'
    const dark =
      mode === 'dark' ||
      (mode !== 'light' && matchMedia('(prefers-color-scheme: dark)').matches)
    const el = document.documentElement
    el.dataset.theme = dark ? 'dark' : 'light'
    el.style.colorScheme = el.dataset.theme
  } catch {
    /* private mode or a disabled store: the app still works in memory */
  }
})()
