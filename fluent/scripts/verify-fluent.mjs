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
    await page.context().grantPermissions(['clipboard-read', 'clipboard-write'])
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
    await page.keyboard.press('Control+/')
    await page.waitForSelector('#shortcuts[open]')
    await page.keyboard.press('Escape')
    await page.waitForSelector('#shortcuts', { state: 'hidden' })
    // The original entry renders in its own document. Focus inside the
    // loaded frame to ensure the parent still receives reader shortcuts.
    await page.click('#options')
    await page.click('#original')
    await page.waitForFunction(() => document.querySelector('#definition iframe')?.style.height)
    await page.frameLocator('#definition iframe').locator('body').click({ position: { x: 4, y: 4 } })
    await page.keyboard.press('Control+/')
    await page.waitForSelector('#shortcuts[open]')
    await page.keyboard.press('Escape')
    await page.click('#options')
    await page.click('#original')
    await page.waitForSelector('#ipa .phonetics')
    await page.keyboard.press('Control+Shift+h')
    assert.equal(await page.getAttribute('#hover', 'aria-pressed'), 'true')
    await page.keyboard.press('Control+ArrowUp')
    await page.waitForSelector('#definition strong')
    await entry('apple', null)
    await page.keyboard.press('Control+ArrowDown')
    await page.waitForSelector('#ipa .phonetics')
    await entry('apple', 'CALD4')
    await page.keyboard.press('Control+Enter')
    await page.waitForFunction(() => document.querySelector('#notice')?.textContent === 'Definition copied')
    assert.match(await page.evaluate(() => navigator.clipboard.readText()), /round fruit/)
    const size = () => page.locator('#result').evaluate(el => getComputedStyle(el).fontSize)
    await page.keyboard.press('Control+=')
    assert.equal(await size(), '18px')
    await page.keyboard.press('Control+0')
    assert.equal(await size(), '17px')
    await page.keyboard.press('Control+k')
    assert.equal(await page.evaluate(() => document.activeElement.id), 'word')
    assert.equal(await page.locator('#word').evaluate(el => el.selectionEnd - el.selectionStart), 5)
    await page.waitForSelector('#words button:nth-child(2)')
    await page.press('#word', 'ArrowDown')
    await entry('apple juice', 'CALD4')
    await page.keyboard.press('Control+[')
    await entry('apple', 'CALD4')
    await page.keyboard.press('Control+]')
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
