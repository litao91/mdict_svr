/**
 * Exercise the embedded Svelte reader against a running mdict_svr with
 * CALD4 and OALD9. Use a fresh browser context and the real sign-in form.
 */
import assert from 'node:assert/strict'
import { chromium } from 'playwright'

const base = process.env.BASE ?? 'http://127.0.0.1:8080'
const token = process.env.MDICT_TOKEN
if (!token) throw new Error('Set MDICT_TOKEN to a CLI-issued token for the test server.')

const browser = await chromium.launch({ executablePath: process.env.CHROMIUM_PATH })
try {
  for (const width of [980, 390]) {
    const page = await browser.newPage({ viewport: { width, height: 800 } })
    const errors = []
    const documents = []
    page.on('pageerror', error => errors.push(error.message))
    page.on('request', req => {
      if (req.isNavigationRequest() && req.frame() === page.mainFrame()) documents.push(req.url())
    })
    const login = async () => {
      await page.fill('#token', token)
      await page.click('#login button[type=submit]')
    }
    const entry = async (word, dict) => {
      await page.waitForFunction(expected => document.getElementById('headword')?.textContent === expected, word)
      const url = new URL(page.url())
      assert.equal(url.pathname, '/')
      assert.equal(url.searchParams.get('dict'), dict)
      assert.equal(url.searchParams.get('word'), word)
      assert.equal(await page.locator('#sources [aria-current=true]').getAttribute('value'), dict ?? '')
      assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), width)
    }

    // Sign-in must resume this exact lookup, including its dictionary.
    await page.goto(new URL('/?word=apple&dict=CALD4', base).href)
    await page.waitForSelector('#login')
    assert.equal(new URL(page.url()).pathname, '/login')
    documents.length = 0
    await login()
    await entry('apple', 'CALD4')
    await page.waitForFunction(() => document.querySelector('.illustrations img')?.naturalWidth > 0)
    await page.click('.illustrations button')
    await page.waitForSelector('#lightbox[open] img')
    await page.keyboard.press('Escape')
    assert.equal(await page.locator('.recording').count(), 2)
    await page.waitForSelector('#words button:nth-child(2)')
    await page.press('#word', 'ArrowDown')
    await entry('apple juice', 'CALD4')
    await page.goBack()
    await entry('apple', 'CALD4')
    await page.goForward()
    await entry('apple juice', 'CALD4')
    await page.click('#back')
    await entry('apple', 'CALD4')
    await page.click('#more')
    await page.click('#catalog button[value=OALD9]')
    await entry('apple', 'OALD9')
    await page.click('#more')
    await page.click('#catalog button[value=""]')
    await entry('apple', null)
    await page.waitForSelector('#definition strong')
    await page.goBack()
    await entry('apple', 'OALD9')
    assert.deepEqual(documents, [], 'Navigating in Fluent should not reload the page')

    await page.reload()
    await entry('apple', 'OALD9')
    documents.length = 0
    await page.click('#options')
    await page.click('#logout')
    await page.waitForSelector('#token')
    assert.equal(new URL(page.url()).pathname, '/login')
    assert.equal((await page.request.get(new URL('/dicts', base).href)).status(), 401)
    await login()
    await page.fill('#word', 'ice cream')
    await entry('ice cream', 'OALD9')
    assert.deepEqual(documents, [], 'Sign-out and sign-in should stay in the app')
    assert.deepEqual(errors, [])
    console.log('Fluent passed at width', width)
    await page.close()
  }
} finally {
  await browser.close()
}
