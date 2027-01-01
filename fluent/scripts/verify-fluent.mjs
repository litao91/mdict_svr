/**
 * Exercise the embedded Svelte reader against a running mdict_svr with
 * CALD4 and OALD9. Use a fresh browser context and the real sign-in form.
 */
import assert from 'node:assert/strict'
import { mkdtemp, rm } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { chromium } from 'playwright'

const base = process.env.BASE ?? 'http://127.0.0.1:8080'
const token = process.env.MDICT_TOKEN
if (!token) throw new Error('Set MDICT_TOKEN to a CLI-issued token for the test server.')

const launch = { executablePath: process.env.CHROMIUM_PATH }
const signIn = async page => {
  await page.fill('#token', token)
  await page.click('#login button[type=submit]')
}

async function sessionCookie(page) {
  const cookies = await page.context().cookies(base)
  return cookies.find(c => c.name === 'mdict-http' || c.name === '__Host-mdict')
}

// A new process with the same profile exercises real cookie persistence.
const profile = await mkdtemp(join(tmpdir(), 'mdict-profile-'))
async function withProfile(run) {
  const context = await chromium.launchPersistentContext(profile, launch)
  try {
    await run(await context.newPage())
  } finally {
    await context.close()
  }
}

try {
  await withProfile(async page => {
    await page.goto(new URL('/login', base).href)
    assert.equal(await page.isChecked('#remember'), true)
    await page.fill('#token', 'invalid')
    await page.click('#reveal')
    assert.equal(await page.getAttribute('#token', 'type'), 'text')
    await page.click('#reveal')
    assert.equal(await page.getAttribute('#token', 'type'), 'password')
    await page.press('#token', 'Enter')
    await page.waitForSelector('#message:not(:empty)')
    assert.ok(!await sessionCookie(page))
    await signIn(page)
    await page.waitForSelector('#word')
    const cookie = await sessionCookie(page)
    assert.ok(cookie?.httpOnly && cookie.sameSite === 'Strict')
    assert.ok(cookie.expires > Date.now() / 1000 + 29 * 86400)
    assert.ok(!cookie.value.includes(token))
    assert.equal(await page.evaluate(secret => [localStorage, sessionStorage]
      .some(store => JSON.stringify(store).includes(secret)), token), false)
  })
  await withProfile(async page => {
    await page.goto(new URL('/login?word=apple&dict=CALD4', base).href)
    await page.waitForFunction(() => document.getElementById('headword')?.textContent === 'apple')
    assert.equal(new URL(page.url()).searchParams.get('dict'), 'CALD4')
    await page.click('#options')
    await page.click('#logout')
    await page.waitForSelector('#token')
    assert.ok(!await sessionCookie(page))
    await page.uncheck('#remember')
    await signIn(page)
    await page.waitForSelector('#word')
    assert.equal((await sessionCookie(page)).expires, -1)
  })
  await withProfile(async page => {
    await page.goto(new URL('/', base).href)
    assert.equal(await page.inputValue('#token'), '')
  })
  console.log('Fluent passed remembered sign-in, sign-out and session-only access across restarts')
} finally {
  await rm(profile, { recursive: true, force: true })
}

const browser = await chromium.launch(launch)
try {
  for (const width of [980, 390]) {
    const page = await browser.newPage({ viewport: { width, height: 800 }, hasTouch: width === 390 })
    await page.context().grantPermissions(['clipboard-read', 'clipboard-write'])
    const errors = []
    const documents = []
    page.on('pageerror', error => errors.push(error.message))
    page.on('request', req => {
      if (req.isNavigationRequest() && req.frame() === page.mainFrame()) documents.push(req.url())
    })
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
    await page.route('**/dicts', route => route.abort(), { times: 1 })
    await signIn(page)
    const status = page.locator('#status')
    const retryLookup = status.getByRole('button', { name: 'Retry', exact: true })
    await retryLookup.click()
    await entry('apple', 'CALD4')
    await page.waitForFunction(() => document.querySelector('.illustrations img')?.naturalWidth > 0)
    await page.click('.illustrations button')
    const gallery = page.locator('#lightbox[open]')
    const picture = gallery.locator('img')
    const zoom = gallery.getByRole('button', { name: 'Fit image' })
    await picture.waitFor()
    assert.equal(await zoom.textContent(), 'Fit')
    await page.keyboard.press('=')
    assert.equal(await zoom.textContent(), '150%')
    await gallery.getByRole('button', { name: 'Zoom in' }).click()
    assert.equal(await zoom.textContent(), '200%')
    const frame = await gallery.locator('.gallery-image').boundingBox()
    const before = await picture.boundingBox()
    await page.mouse.move(frame.x + frame.width / 2, frame.y + frame.height / 2)
    await page.mouse.down()
    await page.mouse.move(frame.x + frame.width / 2 + 32, frame.y + frame.height / 2 + 24, { steps: 4 })
    await page.mouse.up()
    const after = await picture.boundingBox()
    assert.ok(after.x > before.x || after.y > before.y, 'The zoomed picture should move with the pointer')
    await page.keyboard.press('0')
    assert.equal(await zoom.textContent(), 'Fit')
    if (width === 390) {
      const session = await page.context().newCDPSession(page)
      const touch = (type, ...offsets) => session.send('Input.dispatchTouchEvent', {
        type, touchPoints: offsets.map((offset, id) => ({
          id, x: frame.x + frame.width / 2 + offset, y: frame.y + frame.height / 2,
        })),
      })
      await touch('touchStart', -50, 50)
      await touch('touchMove', -100, 100)
      await touch('touchEnd')
      assert.equal(await zoom.textContent(), '200%')
      const start = await picture.boundingBox()
      await touch('touchStart', -70, 70)
      await touch('touchMove', -30, 110)
      await touch('touchEnd')
      const end = await picture.boundingBox()
      assert.ok(Math.abs(end.x - start.x - 40) < 2, 'Two-finger pan should follow the midpoint')
      await zoom.tap()
      await session.detach()
    }
    assert.equal(await gallery.evaluate(el => el.scrollWidth <= el.clientWidth), true)
    await page.keyboard.press('Escape')
    await gallery.waitFor({ state: 'hidden' })
    assert.deepEqual(await page.locator('.recording span').allTextContents(), ['UK', 'US'])
    assert.equal(await page.evaluate(() => document.activeElement.closest('.illustrations') !== null), true)
    // Hold a recording so Escape can cancel it even on a fast local server.
    let release
    const waiting = new Promise(resolve => { release = resolve })
    const pattern = '**/res/CALD4/*.spx'
    await page.route(pattern, async route => {
      await waiting
      await route.abort()
    }, { times: 1 })
    const loading = page.waitForRequest(pattern)
    if (width === 980) await page.keyboard.press('F8')
    else await page.click('#ipa .phonetics')
    await loading
    await page.waitForSelector('.recording.playing')
    assert.equal(await page.locator('.recording.playing span').textContent(), 'UK')
    await page.keyboard.press('Escape')
    release()
    await page.waitForSelector('.recording.playing', { state: 'hidden' })
    await entry('apple', 'CALD4')
    const failOnce = () => page.route(pattern, route => route.fulfill({ status: 503 }), { times: 1 })
    const retry = page.getByRole('button', { name: 'Retry', exact: true })
    await failOnce()
    await page.keyboard.press('F8')
    await retry.waitFor()
    await page.keyboard.press('Escape')
    await retry.waitFor({ state: 'hidden' })
    await entry('apple', 'CALD4')
    if ((await (await page.request.get(new URL('/dicts', base).href)).json()).transcode) {
      await failOnce()
      if (width === 980) await page.keyboard.press('Shift+F8')
      else await page.getByRole('button', { name: 'Play US pronunciation' }).click()
      await retry.waitFor()
      await entry('apple', 'CALD4')
      const recording = page.waitForResponse(pattern)
      await retry.click()
      const response = await recording
      assert.equal(response.url().split('/').pop(), 'apple.spx')
      assert.match(response.headers()['content-type'], /^audio\/wav/)
      await page.waitForSelector('.recording.playing', { state: 'hidden' })
      assert.equal(await page.locator('.recording-error').count(), 0)
      assert.doesNotMatch(await page.locator('#notice').textContent(), /unavailable/)
    }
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
    await failOnce()
    const cambridge = page.locator('.sense').filter({ has: page.locator('.source-name strong', { hasText: 'CALD4' }) })
    await cambridge.locator('.recording').first().click()
    await cambridge.getByRole('button', { name: 'Dismiss recording error' }).click()
    assert.equal(await page.locator('.recording-error').count(), 0)
    await page.locator('.illustrations button').first().click()
    await picture.waitFor()
    const first = await picture.getAttribute('src')
    await page.keyboard.press('=')
    await page.keyboard.press('ArrowRight')
    await picture.waitFor()
    assert.notEqual(await picture.getAttribute('src'), first)
    assert.equal(await zoom.textContent(), 'Fit')
    await gallery.getByRole('button', { name: 'Previous image' }).click()
    assert.equal(await picture.getAttribute('src'), first)
    await gallery.getByRole('button', { name: 'Close image' }).click()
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
    // Retrying a failed suggestion must use its headword, keep the typed
    // prefix and avoid introducing an extra history entry.
    await page.route('**/lookup?*', route => route.fulfill({ status: 503 }), { times: 1 })
    await page.press('#word', 'ArrowDown')
    await retryLookup.waitFor()
    assert.equal(await status.locator('h1').textContent(), 'apple juice')
    await retryLookup.click()
    await entry('apple juice', 'CALD4')
    assert.equal(await page.inputValue('#word'), 'apple')
    await page.keyboard.press('Control+[')
    await entry('apple', 'CALD4')
    await page.keyboard.press('Control+]')
    await entry('apple juice', 'CALD4')
    await page.click('#back')
    await entry('apple', 'CALD4')
    await page.click('#more')
    await page.click('#catalog button[value=OALD9]')
    await entry('apple', 'OALD9')
    await page.route('**/lookup?*', route => route.fulfill({ status: 404 }), { times: 1 })
    await page.click('#more')
    await page.click('#catalog button[value=OALD9]')
    await status.getByRole('button', { name: 'Look up in All' }).click()
    await entry('apple', null)
    await page.waitForSelector('#definition strong')
    await page.goBack()
    await entry('apple', 'OALD9')
    assert.deepEqual(documents, [], 'Navigating in Fluent should not reload the page')

    await page.reload()
    await entry('apple', 'OALD9')
    // The same spelling can be saved separately in two sources. Neither a
    // page reload nor opening a saved entry should change its dictionary.
    await page.keyboard.press('Control+d')
    assert.equal(await page.getAttribute('#save-word', 'aria-pressed'), 'true')
    await page.click('#more')
    await page.click('#catalog button[value=CALD4]')
    await entry('apple', 'CALD4')
    assert.equal(await page.getAttribute('#save-word', 'aria-pressed'), 'false')
    await page.click('#save-word')
    await page.keyboard.press('Control+=')
    await page.reload()
    await entry('apple', 'CALD4')
    assert.equal(await size(), '18px')
    await page.keyboard.press('Control+0')
    await page.keyboard.press('Control+b')
    assert.deepEqual(await page.locator('#words .reopen small').allTextContents(), ['CALD4', 'OALD9'])
    await page.locator('#words .reopen').last().click()
    await entry('apple', 'OALD9')
    await page.keyboard.press('ArrowUp')
    await entry('apple', 'CALD4')
    await page.keyboard.press('ArrowDown')
    await entry('apple', 'OALD9')
    await page.getByRole('button', { name: 'Remove apple from CALD4' }).click()
    await entry('apple', 'OALD9')
    assert.equal(await page.locator('#words .reopen').count(), 1)
    await page.keyboard.press('Control+d')
    await page.waitForSelector('.empty-saved')
    assert.equal(await page.evaluate(() => localStorage.getItem('mdict.savedWords')), null)
    await page.keyboard.press('Escape')
    await entry('apple', 'OALD9')
    assert.equal(await page.getAttribute('#saved', 'aria-pressed'), 'false')
    documents.length = 0
    await page.fill('#word', 'book')
    await entry('book', 'OALD9')
    await page.click('.more-recordings')
    assert.deepEqual((await page.locator('.recording span').allTextContents()).slice(0, 4), ['UK', 'US', 'UK 2', 'US 2'])
    await page.keyboard.press('Escape')
    assert.equal(await page.locator('.recording').count(), 2)
    await entry('book', 'OALD9')
    await page.click('#options')
    await page.click('#logout')
    await page.waitForSelector('#token')
    assert.equal(new URL(page.url()).pathname, '/login')
    assert.equal((await page.request.get(new URL('/dicts', base).href)).status(), 401)
    await signIn(page)
    await page.fill('#word', 'ice cream')
    await entry('ice cream', 'OALD9')
    assert.deepEqual(documents, [], 'Sign-out and sign-in should stay in the app')

    // A customized All applies to the open word, subsequent suggestions and
    // fresh sessions. A single dictionary always remains selectable.
    await page.fill('#word', 'apple')
    await entry('apple', 'OALD9')
    const appleSuggestion = page.locator('#words').getByRole('button', { name: 'apple', exact: true })
    if (width === 390) {
      assert.match(await appleSuggestion.locator('.suggestion-meaning').innerText(), /round fruit with shiny/)
      assert.equal(await appleSuggestion.locator('small').count(), 0)
    } else {
      assert.equal(await page.locator('.suggestion-meaning').count(), 0)
    }
    const dialog = page.locator('#dictionary-order[open]')
    const customize = async () => {
      await page.click('#more')
      await page.click('#customize-all')
      await dialog.waitFor()
    }
    const button = name => dialog.getByRole('button', { name, exact: true })
    const checkbox = name => dialog.getByRole('checkbox', { name, exact: true })
    const names = () => page.locator('#definition .source-name strong').allTextContents()
    const chosen = ['OALD9', 'CALD4']
    await customize()
    await button('Clear all').click()
    assert.ok(await button('Apply').isDisabled())
    for (const name of chosen) await checkbox(name).check()
    const up = button('Move OALD9 up')
    const rowCount = await dialog.locator('li').count()
    for (let i = 1; i < rowCount && await up.isEnabled(); i++) await up.click()
    assert.ok(await up.isDisabled())
    const suggestion = page.waitForRequest(req => new URL(req.url()).pathname === '/suggest')
    await button('Apply').click()
    assert.deepEqual(new URL((await suggestion).url()).searchParams.getAll('dict'), chosen)
    await entry('apple', null)
    assert.deepEqual(await names(), chosen)
    const completionRequest = page.waitForRequest(req => {
      const url = new URL(req.url())
      return url.pathname === '/suggest' && url.searchParams.get('prefix') === 'appl'
    })
    await page.fill('#word', 'appl')
    const completion = new URL((await completionRequest).url()).searchParams
    assert.deepEqual(completion.getAll('dict'), chosen)
    assert.equal(completion.get('preview'), width === 390 ? 'true' : null)
    if (width === 390) {
      assert.equal(await appleSuggestion.locator('small').innerText(), 'OALD9')
      assert.match(await appleSuggestion.locator('.suggestion-meaning').innerText(), /round fruit with shiny/)
      assert.ok(await page.locator('.suggestion-meaning').count() > 1)
      await appleSuggestion.tap()
      assert.equal(await page.locator('.suggestion-meaning').count(), 0)
    } else await appleSuggestion.click()
    await entry('apple', null)
    await page.reload()
    await entry('apple', null)
    assert.deepEqual(await names(), chosen)
    await page.goto(new URL('/word/apple?dict=CALD4&dict=OALD9', base).href)
    await page.waitForSelector('.source-name')
    assert.deepEqual(await names(), ['CALD4', 'OALD9'])
    assert.deepEqual(new URL(page.url()).searchParams.getAll('dict'), ['CALD4', 'OALD9'])
    await page.click('#sources button[value=""]')
    await entry('apple', null)
    assert.deepEqual(await names(), chosen)
    const article = page.locator('article')
    const pinned = async () => {
      const top = (await article.boundingBox()).y
      const heading = page.locator('#headword')
      const before = (await heading.boundingBox()).y
      assert.ok(before >= top && before < top + 32)
      await article.evaluate(el => { el.scrollTop = el.scrollHeight })
      await page.waitForFunction(() => document.querySelector('article').scrollTop > 100)
      const word = await heading.boundingBox()
      assert.equal(word.y, before, 'the word should stay fixed while the article scrolls')
    }
    await pinned()
    await page.click('#options')
    await page.click('#original')
    await page.waitForSelector('iframe[title="Definition"]')
    await page.frameLocator('iframe').locator('section.dict').first().waitFor()
    assert.deepEqual(await page.frameLocator('iframe').locator('section.dict').evaluateAll(
      sections => sections.map(el => el.dataset.dict)), chosen)
    await pinned()
    await page.click('#options')
    await page.click('#original')
    await page.waitForSelector('#definition strong')
    await customize()
    await button('Reset').click()
    await button('Cancel').click()
    assert.deepEqual(await names(), chosen)
    await customize()
    await checkbox('OALD9').uncheck()
    await button('Apply').click()
    await page.waitForSelector('.source-name .phonetics')
    assert.equal(await page.locator('.sense').count(), 1)
    assert.deepEqual(await names(), ['CALD4'])
    await page.click('#more')
    await page.click('#catalog button[value=OALD9]')
    await entry('apple', 'OALD9')
    await page.click('#options')
    await page.getByRole('button', { name: 'Customize All' }).click()
    await button('Reset').click()
    await button('Apply').click()
    await entry('apple', null)
    assert.equal(await page.evaluate(() => localStorage.getItem('mdict.dictionaryOrder')), null)
    const allResults = await names()
    assert.ok(allResults.includes('OALD9'))
    // Move a dictionary to the top using just the keyboard, without
    // excluding any other dictionaries from All.
    await customize()
    await checkbox('OALD9').focus()
    for (let i = 1; i < rowCount && await up.isEnabled(); i++) {
      await page.keyboard.press('Alt+ArrowUp')
      assert.ok(await checkbox('OALD9').evaluate(el => el === document.activeElement))
    }
    assert.ok(await up.isDisabled())
    await button('Apply').click()
    await entry('apple', null)
    assert.deepEqual(await names(), ['OALD9', ...allResults.filter(name => name !== 'OALD9')])
    assert.equal(await page.locator('#sources .source-count').count(), 0)
    assert.deepEqual(errors, [])
    console.log('Fluent passed at width', width)
    await page.close()
  }
} finally {
  await browser.close()
}
