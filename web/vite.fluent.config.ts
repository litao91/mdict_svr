import { defineConfig } from 'vite'
import { svelte } from '@sveltejs/vite-plugin-svelte'

// Rust embeds both modules. The public entry loads the protected reader only
// after sign-in. Keep their names stable so Cargo can include them by path.
export default defineConfig({
  plugins: [svelte()],
  base: '/_mdict/',
  build: {
    target: 'es2022',
    outDir: '../src/web/dist',
    emptyOutDir: true,
    modulePreload: false,
    rolldownOptions: {
      input: 'src/fluent/main.ts',
      output: {
        entryFileNames: 'login.js',
        chunkFileNames: 'search.js',
      },
    },
  },
})
