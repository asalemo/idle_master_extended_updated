// Compare the same synthetic session between builds. No network traffic or user profile.
import { chromium } from 'playwright-core'
import { preview } from 'vite'
import assert from 'node:assert/strict'
import { resolve } from 'node:path'

const builds = process.argv.slice(2)
const browser = await chromium.launch({
  channel: process.env.BROWSER_CHANNEL || 'msedge',
  headless: true,
})
const names = builds.length ? builds : ['dist']
const stats = names.map(() => [])
async function measure(dir) {
  const server = await preview({
    build: { outDir: resolve(dir) },
    preview: { host: '127.0.0.1', port: 0 },
  })
  const page = await browser.newPage({ locale: 'fr-FR', reducedMotion: 'reduce' })
  const errors = []
  page.setDefaultTimeout(15000)
  try {
    page.on('pageerror', (e) => errors.push(e.message))
    await page.route('**/*', (route) => {
      if (new URL(route.request().url()).hostname === '127.0.0.1') return route.continue()
      errors.push('Unexpected request')
      return route.abort()
    })
    await page.addInitScript(() => {
      localStorage.preferences = JSON.stringify({ artwork: false })
      window.__TAURI_INTERNALS__ = {
        transformCallback: () => 1,
        unregisterCallback: () => {},
        invoke: async (cmd, args) => {
          if (cmd === 'check_files') return []
          if (cmd === 'clear_memory') return
          if (cmd === 'stop') return window.finish()
          if (cmd !== 'execute') throw Error('Unexpected request')
          const games = Array.from({ length: 2500 }, (_, i) => ({
            id: 900000 + i,
            name: 'The Adventures of the River · Game ' + i,
            installed: i % 2 === 0,
            count: 4,
          }))
          const emit = (window.emit = (e) => args.events.onmessage(e))
          emit({ type: 'plan', games, private: 0, unknown: 0, running: 0 })
          if (args.action === 'run') {
            window.selected = args.selection[0].length
            emit({ type: 'started', id: 900000, count: 4 })
            await new Promise((resolve) => (window.finish = resolve))
          }
        },
      }
    })
    const session = await page.context().newCDPSession(page)
    await session.send('Performance.enable')
    async function metrics() {
      const { metrics } = await session.send('Performance.getMetrics')
      return Object.fromEntries(metrics.map((m) => [m.name, m.value]))
    }
    await page.goto(server.resolvedUrls.local[0])
    await page.getByLabel('Session Steam').selectOption('rust')
    await page.getByRole('button', { name: 'Lire les badges' }).click()
    await page.locator('.book').first().waitFor()
    await page.getByRole('button', { name: 'Démarrer' }).click()
    await page.locator('.current').waitFor()
    assert.equal(await page.evaluate(() => window.selected), 2500)
    await session.send('HeapProfiler.collectGarbage')
    const before = await metrics()
    await page.evaluate(() => {
      // Jump forward as if the program had already processed the preceding games.
      window.emit({ type: 'transition' })
      window.emit({ type: 'started', id: 902499, count: 4 })
    })
    await page.locator('.book.selected').filter({ hasText: 'Game 2499' }).waitFor()
    await page.evaluate(async () => {
      for (let n = 1; n <= 30; n++) {
        window.emit({
          type: 'reading',
          id: 902499,
          count: 4,
          idle: n * 60,
          drops: 0,
          earned: 0,
          rate: 0,
          gameRate: 0,
        })
        await new Promise((resolve) => setTimeout(resolve, 0))
        document.querySelector('.book.selected').getBoundingClientRect()
      }
    })
    const after = await metrics()
    await session.send('HeapProfiler.collectGarbage')
    const heap = await metrics()
    const covers = await page.locator('.book').count()
    const nodes = await page.locator('*').count()
    assert.equal(
      await page.locator('.inspector h2').innerText(),
      'The Adventures of the River · Game 2499',
    )
    if (dir === 'dist' && !process.env.BASELINE) {
      const previous = page.getByRole('button', { name: 'Page précédente' })
      const next = page.getByRole('button', { name: 'Page suivante' })
      assert.ok(await next.isDisabled())
      await previous.click()
      await page.locator('.book.selected').filter({ hasText: 'Game 2300' }).waitFor()
      await next.click()
      await page.locator('.book.selected').filter({ hasText: 'Game 2400' }).waitFor()
    }
    await page.getByRole('searchbox').fill('900241')
    assert.equal(await page.locator('.book').count(), 1)
    await page.locator('.current').click()
    await page.locator('.book.selected').filter({ hasText: 'Game 2499' }).waitFor()
    if (Number(process.env.SOAK_MINUTES) > 0) {
      // Keep the same document, listeners and JS heap alive across repeated queue changes.
      const duration = Number(process.env.SOAK_MINUTES) * 60_000
      const start = Date.now()
      let readings = 0,
        rotations = 0,
        lastSample = -60_000
      while (Date.now() - start < duration) {
        const elapsed = Date.now() - start
        if (elapsed - lastSample >= 60_000) {
          await session.send('HeapProfiler.collectGarbage')
          const state = await metrics()
          console.log(
            JSON.stringify({
              seconds: Math.round(elapsed / 1000),
              readings,
              rotations,
              heapMiB: state.JSHeapUsedSize / 1048576,
              nodes: state.Nodes,
              listeners: state.JSEventListeners,
              taskSeconds: state.TaskDuration - after.TaskDuration,
            }),
          )
          lastSample = elapsed
        }
        const id = 900000 + ((rotations * 101) % 2500)
        await page.evaluate(async (id) => {
          window.emit({ type: 'transition' })
          window.emit({ type: 'started', id, count: 4 })
          for (let index = 1; index <= 6; index++) {
            window.emit({
              type: 'reading',
              id,
              count: 4,
              idle: index * 30,
              drops: 0,
              earned: 0,
              rate: 0,
              gameRate: 0,
            })
            await new Promise((resolve) => setTimeout(resolve, 500))
          }
          window.emit({ type: 'stalled', id, count: 4 })
        }, id)
        readings += 6
        rotations++
        assert.equal(await page.locator('.book').count(), 100)
        assert.equal(
          await page.locator('.inspector h2').innerText(),
          'The Adventures of the River · Game ' + (id - 900000),
        )
        assert.deepEqual(errors, [])
      }
      await page.getByRole('button', { name: 'Diagnostics', exact: true }).first().click()
      const events = await page.getByRole('log').locator('time').count()
      assert.equal(events, 100)
      console.log(
        'Soak completed',
        JSON.stringify({ readings, rotations, events, seconds: (Date.now() - start) / 1000 }),
      )
    }
    await page.getByRole('button', { name: 'Arrêter' }).click()
    assert.deepEqual(errors, [])
    return {
      covers,
      nodes,
      taskMs: 1000 * (after.TaskDuration - before.TaskDuration),
      scriptMs: 1000 * (after.ScriptDuration - before.ScriptDuration),
      heapMiB: heap.JSHeapUsedSize / 1048576,
    }
  } finally {
    await page.close()
    await server.close()
  }
}
try {
  const rounds = Number(process.env.SOAK_MINUTES) > 0 ? 1 : Number(process.env.BENCH_RUNS || 3)
  for (let n = 0; n < rounds; n++) {
    for (let i = 0; i < names.length; i++) {
      const index = n % 2 ? names.length - 1 - i : i
      const result = await measure(names[index])
      stats[index].push(result)
      console.log(names[index], JSON.stringify(result))
    }
  }
  for (const [i, set] of stats.entries()) {
    const median = Object.fromEntries(
      Object.keys(set[0]).map((key) => [
        key,
        set.map((r) => r[key]).sort((a, b) => a - b)[Math.floor(rounds / 2)],
      ]),
    )
    console.log(names[i], 'median', JSON.stringify(median))
    if (names[i] === 'dist' && !process.env.BASELINE) assert.ok(median.covers <= 100)
  }
} finally {
  await browser.close()
}
