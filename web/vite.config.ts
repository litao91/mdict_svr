import { readFile } from 'node:fs/promises'
import { defineConfig, type Plugin } from 'vitest/config'
import { svelte } from '@sveltejs/vite-plugin-svelte'

const API = process.env.MDICT_API ?? 'http://127.0.0.1:8080'

/**
 * Paths the dev server must keep for itself. Everything else is a dictionary
 * asset — definitions reference files at arbitrary root paths
 * (`/media/english/thumb/…/fruit.jpg`, `/txbapple.jpg`, `/snd_uk.png`) that only
 * the Rust server can serve, so the proxy has to be a catch-all. Forwarding just
 * the four API routes would 404 every asset in dev and silently diverge from
 * production, where the SPA and the API share an origin.
 */
const OWNED = /^\/(?:src|@vite|@id|@fs|node_modules|assets)(?:[/?]|$)/

/**
 * Vite's `server.proxy` needs a known path prefix per entry, and there is no
 * such prefix here, so the catch-all is a middleware plugin instead.
 */
function api_proxy(): Plugin {
  return {
    name: 'mdict-api-proxy',
    configureServer(server) {
      server.middlewares.use(async (req, res, next) => {
        const url = req.url ?? '/'
        if (OWNED.test(url)) return next()
        const target = new URL(url, API)
        if (target.origin !== new URL(API).origin) return next()
        const login = target.pathname === '/session'
        if (!login && req.method !== 'GET') return next()
        const shell = target.pathname === '/' || target.pathname === '/index.html'
        const cookie = req.headers.cookie?.split(/; */)
          .filter(c => c.startsWith('__Host-mdict=') || c.startsWith('mdict-http=')).join('; ')
        try {
          // Vite renders the dev shell only after the API validates the session.
          const upstream = await fetch(shell ? new URL('/health', API) : target, {
            method: req.method,
            // Never forward Sec-Fetch-Dest: the server 302s a "document"
            // navigation into the SPA, which would bounce the dev proxy.
            headers: {
              accept: '*/*',
              ...(cookie && { cookie }),
              ...(login && req.headers.origin && { origin: req.headers.origin }),
              ...(login && req.headers.authorization && { authorization: req.headers.authorization }),
            },
            redirect: 'manual',
          })
          if (server.config.mode === 'fluent' && (shell || target.pathname === '/login') && upstream.ok) {
            const template = await readFile(new URL('../src/web/index.html', import.meta.url), 'utf8')
            const html = template.replace('/_mdict/login.js', '/src/fluent/main.ts')
            res.writeHead(200, { 'content-type': 'text/html', 'cache-control': 'no-store' })
            res.end(await server.transformIndexHtml(url, html))
            return
          }
          if (shell && upstream.ok) return next()
          if (shell && upstream.status === 401) {
            const query = new URLSearchParams()
            for (const key of ['word', 'dict']) {
              const value = target.searchParams.get(key)
              if (value) query.set(key, value)
            }
            res.writeHead(303, { location: query.size ? '/login?' + query : '/login' })
            return res.end()
          }
          res.statusCode = upstream.status
          upstream.headers.forEach((value, key) => {
            if (!['content-encoding', 'content-length', 'transfer-encoding'].includes(key)) res.setHeader(key, value)
          })
          if (target.pathname === '/login' && upstream.ok) {
            // After login the alternate UI needs its own Vite HTML shell.
            res.end((await upstream.text()).replace('<body>', '<body data-external>'))
          } else {
            res.end(Buffer.from(await upstream.arrayBuffer()))
          }
        } catch (err) {
          res.statusCode = 502
          res.setHeader('content-type', 'application/json')
          res.end(JSON.stringify({ error: 'api unreachable', detail: String(err) }))
        }
      })
    },
  }
}

export default defineConfig({
  plugins: [svelte(), api_proxy()],
  server: { port: 5173 },
  build: {
    // Dictionary entries run to 237 KB of HTML; keep the runtime lean.
    target: 'es2022',
  },
  test: {
    environment: 'jsdom',
    include: ['src/**/*.test.ts'],
  },
})
