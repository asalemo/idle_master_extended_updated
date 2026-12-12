import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { createInterface } from 'node:readline'
import { chromium } from 'playwright-core'
import { preview } from 'vite'
import assert from 'node:assert/strict'
import { existsSync } from 'node:fs'
import { texts } from './src/i18n.js'

assert.equal(Object.keys(texts).length, 10)
for (const [lang, copy] of Object.entries(texts)) {
  assert.deepEqual(Object.keys(copy).sort(), Object.keys(texts.en).sort(), lang)
  for (const [key, text] of Object.entries(copy))
    assert.ok(typeof text === 'string' && text.trim(), lang + '.' + key)
}

// Keep stdin open until the simulated worker has rotated and observed a drop.
async function rotationEvents(binary) {
  const child = spawn(binary, ['__desktop', 'run', '3', 'demo'], { windowsHide: true, timeout: 20000 })
  const done = once(child, 'exit')
  const events = []
  child.stdin.write(JSON.stringify([[101, 102, 103, 107, 108, 109, 110, 111], true]) + '\n')
  try {
    for await (const line of createInterface({ input: child.stdout })) {
      if (!line.startsWith('{')) continue
      const event = JSON.parse(line)
      events.push(event)
      if (event.type === 'reading' && event.id === 102 && event.drops > 0) child.stdin.end()
    }
    const [code] = await done
    assert.equal(code, 0)
    assert.deepEqual(
      events.filter((e) => e.type === 'started').map((e) => e.id),
      [101, 102],
    )
    const stalled = events.findIndex((e) => e.type === 'stalled' && e.id === 101)
    assert.equal(events[stalled - 1]?.idle, 180)
    assert.equal(events[stalled - 1]?.count, 4)
    assert.equal(events.at(-1).drops, 2)
    return events
  } finally {
    if (child.exitCode === null && child.signalCode === null) child.kill()
  }
}
const browser = await chromium.launch({
  headless: true,
  channel: process.env.BROWSER_CHANNEL || 'msedge',
})
const server = await preview({ preview: { host: '127.0.0.1', port: 0 } })
try {
  const page = await browser.newPage({ locale: 'fr-FR', viewport: { width: 1200, height: 820 } })
  const errors = [],
    external = []
  page.on('pageerror', (e) => errors.push(e.message))
  await page.route('**/*', (route) => {
    const url = new URL(route.request().url())
    if (url.hostname === '127.0.0.1' || url.protocol === 'data:') return route.continue()
    external.push(url.hostname)
    return route.abort()
  })
  page.setDefaultTimeout(5000)
  await page.addInitScript(() => {
    let finish, approve
    window.__TAURI_INTERNALS__ = {
      transformCallback: () => 1,
      unregisterCallback: () => {},
      invoke: async (cmd, args) => {
        if (cmd === 'check_files') return window.missing || []
        if (cmd === 'check_update') {
          window.checked = (window.checked || 0) + 1
          if (window.failCheck) throw new Error('test failure')
          return window.release || null
        }
        if (cmd === 'open_releases') {
          window.opened = true
          return
        }
        if (cmd === 'install_update') {
          window.installed = args.version
          return
        }
        if (cmd === 'skip') {
          window.skipped = args.id
          return
        }
        if (cmd === 'stop') {
          finish(false)
          return
        }
        if (cmd === 'confirm_qr') {
          approve(true)
          return
        }
        if (cmd === 'clear_memory') {
          window.cleared = true
          return
        }
        window.lastRecovery = args.recovery
        if (args.action === 'discard') {
          window.discardSource = args.session
          return
        }
        if (args.action === 'forget') {
          window.forgotten = args.session
          return
        }
        window.lastSource = args.session
        window.selection = args.selection
        window.saved = args.remember
        window.hasToken = !!args.token
        const send = (e) => args.events.onmessage(e)
        if (window.nextError) {
          send({ type: 'error', code: window.nextError })
          delete window.nextError
          throw new Error('test error')
        }
        if (args.session === 'qr') {
          if (args.token || args.action !== 'preview') throw new Error('Bad QR request')
          send({ type: 'qr_ready' })
          if (
            !(await new Promise((resolve) => {
              approve = finish = resolve
            }))
          )
            throw new Error('Annulée')
        }
        if (args.action === 'diagnose')
          send({ type: 'diagnosis', id: 9876, detail: 'missing', count: null })
        const ids = [101, 102, 103, 107, 108, 109, 110, 111]
        const plan = [
          'Solar Drift',
          'Skyline Valley',
          'Paper Trails',
          'Midnight Express',
          'Blue Hour',
          'Northwind',
          'The Silent Islands',
          'Last Light',
        ].map((name, i) => ({
          id: ids[i],
          name,
          installed: [101, 107, 109, 111].includes(ids[i]),
          count: [4, 5, 6, 6, 7, 8, 9, 10][i],
        }))
        const games =
          args.action === 'run' ? args.selection[0].map((id) => plan.find((g) => g.id === id)) : plan
        send({ type: 'plan', games, unknown: 1, private: 1, excluded: 0, running: 0 })
        if (args.action === 'preview' && args.recovery === 'save')
          send({ type: 'recovery', ids: [110, 101] })
        if (args.action === 'run') {
          if (window.replay) {
            if (args.session !== 'demo' || args.minutes !== 3) throw new Error('Invalid simulation')
            for (const e of window.replay) send(e)
            await new Promise((resolve) => (finish = resolve))
            return
          }
          const { id, count } = games[0]
          window.emit = send
          send({ type: 'started', id, count })
          send({
            type: 'reading',
            id,
            count: count - 1,
            rate: 2,
            gameRate: 2,
            earned: 1,
            drops: 1,
            idle: 60,
          })
          await new Promise((resolve) => (finish = resolve))
        }
      },
    }
  })
  await page.goto(server.resolvedUrls.local[0])
  const changeSession = page.getByRole('button', { name: /Changer de session$/ })
  const button = (name) => page.getByRole('button', { name, exact: true })
  const click = (name) => button(name).click()
  const tab = (name) => page.locator('nav').getByRole('button', { name, exact: true }).click()
  const source = page.getByLabel('Session Steam', { exact: true })
  const shelf = page.locator('.shelf .book')
  const cover = (name) => shelf.filter({ hasText: name }).click()
  const violations = []
  async function audit(name) {
    if (!(await page.evaluate(() => !!window.axe)))
      await page.addScriptTag({ path: 'node_modules/axe-core/axe.min.js' })
    const issues = await page.evaluate(async () => {
      const result = await window.axe.run(document, {
        runOnly: { type: 'tag', values: ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa'] },
      })
      return result.violations.map((v) => [
        v.id,
        v.nodes.map((n) => n.target),
        v.nodes[0].failureSummary,
      ])
    })
    for (const issue of issues) violations.push([name, ...issue])
  }
  const capture = async (name) => {
    await audit(name)
    if (!existsSync('../target')) return
    await page.evaluate(() =>
      Promise.all(Array.from(document.images, (img) => img.decode().catch(() => {}))),
    )
    await page.screenshot({ path: '../target/ui-' + name + '.png', animations: 'disabled' })
  }
  async function fits(width, height) {
    await page.setViewportSize({ width, height })
    const overflow = await page.evaluate(() =>
      Array.from(
        document.querySelectorAll('html,header,footer,.catalog,.entry,.prefs,.page,.inspector'),
      )
        .filter((el) => el.scrollWidth > el.clientWidth + 1)
        .map((el) => el.className || el.tagName),
    )
    assert.deepEqual(
      overflow,
      [],
      width + 'px ' + (await page.locator('html').getAttribute('lang')) + ' ' + overflow,
    )
  }
  await button('Essayer sans compte').waitFor()
  await capture('welcome')
  const fr = texts.fr
  await click(fr.settings)
  const auto = page.getByLabel(fr.autoUpdates, { exact: true })
  assert.equal(await auto.isChecked(), false)
  assert.equal(await page.evaluate(() => window.checked), undefined)
  await click(fr.checkUpdates)
  await page.getByText(fr.noUpdates).waitFor()
  await page.evaluate(() => (window.failCheck = true))
  await click(fr.checkUpdates)
  await page.getByText(fr.updateFailed).waitFor()
  await page.evaluate(() => {
    window.failCheck = false
    window.release = { version: '2.0.0', installable: false }
  })
  await click(fr.checkUpdates)
  await page.getByText(fr.available + ' · 2.0.0').waitFor()
  assert.equal(await button(fr.applyUpdate + ' 2.0.0').count(), 0)
  await click(fr.viewRelease)
  assert.ok(await page.evaluate(() => window.opened))
  await page.evaluate(() => (window.release.installable = true))
  await click(fr.checkUpdates)
  const install = fr.applyUpdate + ' 2.0.0'
  await click(install)
  await page.getByText(fr.installConfirm).waitFor()
  await audit('update confirmation')
  await click(fr.cancelAction)
  assert.equal(await page.evaluate(() => window.installed), undefined)
  await click(install)
  await click(install)
  assert.equal(await page.evaluate(() => window.installed), '2.0.0')
  await page.getByLabel(fr.artwork).uncheck()
  await auto.check()
  await page.reload()
  await click(fr.tryDemo)
  await click(fr.settings)
  assert.ok(await button(fr.checkUpdates).isDisabled())
  assert.equal(await page.evaluate(() => window.checked), undefined)
  await changeSession.click()
  await source.selectOption('rust')
  await click(fr.read)
  await shelf.first().waitFor()
  await click(fr.refresh)
  assert.equal(await page.evaluate(() => window.checked), 1)
  await click(fr.settings)
  await auto.uncheck()
  await page.getByLabel(fr.artwork).check()
  await changeSession.click()
  await page.reload()
  await button(fr.tryDemo).waitFor()
  console.log('Update checks passed with isolated fixtures')
  await fits(780, 550)
  await capture('welcome-small')
  await fits(1200, 820)
  await click('Essayer sans compte')
  await shelf.first().waitFor()
  assert.equal(await shelf.count(), 8)
  assert.equal(await page.evaluate(() => window.lastSource), 'demo')
  await capture('library')
  await cover('Paper Trails')
  assert.equal(await page.locator('.inspector h2').innerText(), 'Paper Trails')
  await click('Sélectionner ce jeu seul')
  await tab('File de jeux')
  assert.equal(await page.locator('tbody tr.muted').count(), 7)
  await click('Tout inclure')
  await tab('Bibliothèque')
  await page.keyboard.press('Control+f')
  await page.locator('input[type=search]:focus').waitFor()
  await page.getByRole('searchbox').fill('zzzz')
  await click('Effacer les filtres')
  await page.getByLabel('Délai de rotation').selectOption({ label: '3 min' })
  await click('Simuler')
  await page.locator('footer .current').waitFor()
  await cover('Skyline Valley')
  assert.equal(await page.locator('.inspector h2').innerText(), 'Skyline Valley')
  assert.equal(await page.locator('footer .current strong').innerText(), 'Solar Drift')
  await page.locator('footer .current').click()
  assert.equal(await page.locator('.inspector h2').innerText(), 'Solar Drift')
  assert.equal(await page.locator('footer .earned strong').innerText(), '1')
  assert.ok(await changeSession.isDisabled())
  await capture('playing')
  await fits(780, 550)
  await capture('small')
  await tab('File de jeux')
  await fits(780, 550)
  await capture('queue')
  assert.equal(await page.locator('tr.live td:last-child').textContent(), '3')
  await click('Sauter')
  assert.equal(await page.evaluate(() => window.skipped), 101)
  await page.evaluate(() => {
    window.emit({ type: 'skip', id: 101, reason: 'manual' })
    window.emit({ type: 'started', id: 102, count: 5 })
    window.emit({
      type: 'reading',
      id: 102,
      count: 5,
      rate: 2,
      gameRate: 0,
      earned: 0,
      drops: 1,
      idle: 180,
    })
    window.emit({ type: 'stalled', id: 102 })
    window.emit({ type: 'transition' })
    window.emit({ type: 'started', id: 103, count: 6 })
  })
  await page.getByText(/Délai atteint/).waitFor()
  await tab('Diagnostics')
  await page
    .getByRole('log')
    .getByText(/Skyline Valley.*Bloqué/)
    .waitFor()
  await page.evaluate(() => {
    window.emit({ type: 'skip', id: 103, reason: 'paused' })
    window.emit({ type: 'paused' })
    window.emit({ type: 'resumed' })
    window.emit({ type: 'started', id: 103, count: 6, idle: 60 })
  })
  assert.match(await page.locator('.timer').innerText(), /1 min sans changement/)
  await page.evaluate(() => window.emit({ type: 'skip', id: 103, reason: 'private' }))
  assert.doesNotMatch(await page.getByRole('log').innerText(), /Paper Trails/)
  await click('Arrêter')
  await page.getByRole('log').getByText('Arrêt demandé').waitFor()
  await tab('Statistiques')
  await page.getByText(/Estimation indicative/).waitFor()
  await audit('statistics')
  await fits(1200, 820)
  assert.deepEqual(external, [])
  await changeSession.click()
  assert.equal(await page.evaluate(() => window.cleared), true)
  await source.selectOption('rust')
  await page.evaluate(() => (window.nextError = 'noSession'))
  await click('Lire les badges')
  await page
    .getByRole('alert')
    .getByText(/Aucune session/)
    .waitFor()
  await click('QR code Steam')
  await source.selectOption('new')
  assert.ok(await button('Lire les badges').isDisabled())
  await page.getByLabel('steamLoginSecure').fill('synthetic')
  assert.equal(await shelf.count(), 0)
  assert.equal(await button('Démarrer').count(), 0)
  await click('Lire les badges')
  await shelf.first().waitFor()
  await page.locator('.book .fallback').first().waitFor()
  await audit('artwork unavailable')
  assert.deepEqual(await page.evaluate(() => [window.lastSource, window.saved, window.hasToken]), [
    'new',
    false,
    true,
  ])
  await page.getByRole('searchbox').fill('102')
  assert.equal(await shelf.count(), 1)
  await page.getByRole('searchbox').fill('')
  await tab('Diagnostics')
  await click('Vérifier les compteurs')
  await page.getByText(/9876/).waitFor()
  assert.deepEqual(await page.evaluate(() => [window.lastSource, window.hasToken]), ['memory', false])
  await click('Réglages')
  assert.equal(await source.inputValue(), 'memory')
  await source.selectOption('new')
  await page.getByLabel('steamLoginSecure').fill('synthetic')
  await page.getByRole('checkbox').check()
  await click('Lire les badges')
  await shelf.first().waitFor()
  await click('Réglages')
  assert.equal(await source.inputValue(), 'rust')
  assert.equal(await page.evaluate(() => window.saved), true)
  await click('Oublier la session')
  await click('Annuler')
  assert.equal(await page.evaluate(() => window.forgotten), undefined)
  await click('Oublier la session')
  await click('Oublier la session')
  assert.equal(await page.evaluate(() => window.forgotten), 'rust')
  assert.equal(await page.getByRole('checkbox').isChecked(), false)
  await click('Se connecter à Steam')
  await page.getByRole('heading', { name: 'Validez sur votre téléphone' }).waitFor()
  await capture('qr')
  await click('Arrêter')
  await page.getByText('Connexion annulée').waitFor()
  assert.equal(await shelf.count(), 0)
  for (const remember of [false, true]) {
    if (remember) await page.getByRole('checkbox').check()
    await click('Se connecter à Steam')
    await click('Utiliser cette connexion')
    await shelf.first().waitFor()
    await click('Réglages')
    assert.equal(await source.inputValue(), remember ? 'rust' : 'memory')
    assert.deepEqual(await page.evaluate(() => [window.lastSource, window.saved, window.hasToken]), [
      'qr',
      remember,
      false,
    ])
    await changeSession.click()
  }
  await source.selectOption('demo')
  await click('Simulation hors ligne')
  await page.getByLabel('Installation', { exact: true }).selectOption('absent')
  assert.equal(await shelf.count(), 4)
  await click('Sélectionner les résultats')
  await tab('File de jeux')
  await click('Placer en tête Blue Hour')
  await click('Simuler')
  await page.locator('tr.live').waitFor()
  assert.match(await page.locator('tr.live').textContent(), /Blue Hour/)
  assert.deepEqual(await page.evaluate(() => window.selection), [[108, 102, 103, 110], true])
  await click('Arrêter')
  await click('Réglages')
  await page.getByLabel('Suspendre si un autre jeu est détecté').uncheck()
  const resumeSetting = page.getByLabel('Conserver la file en cas d’interruption')
  assert.equal(await resumeSetting.isChecked(), false)
  await audit('settings')
  await resumeSetting.check()
  await page.getByLabel('Afficher les pochettes Steam').uncheck()
  await page.reload()
  external.length = 0
  await source.selectOption('rust')
  await click('Lire les badges')
  await shelf.first().waitFor()
  assert.equal(await page.evaluate(() => window.lastRecovery), null)
  assert.equal(await page.locator('.shelf img').count(), 0)
  assert.deepEqual(external, [])
  await changeSession.click()
  await click('Essayer sans compte')
  await page.getByRole('button', { name: /Restaurer la file/ }).click()
  assert.equal(await page.locator('tbody tr').count(), 2)
  assert.match(await page.locator('tbody tr').first().textContent(), /The Silent Islands/)
  assert.equal(await page.locator('tr.live').count(), 0)
  await click('Reprendre')
  await page.locator('tr.live').waitFor()
  assert.deepEqual(await page.evaluate(() => [window.lastRecovery, window.selection]), [
    'resume',
    [[110, 101], false],
  ])
  await click('Arrêter')
  await tab('Diagnostics')
  await page
    .getByRole('log')
    .getByText(/Actualisez pour/)
    .waitFor()
  await click('Réglages')
  await click('Effacer la file sauvegardée')
  await page.getByText(/File sauvegardée effacée/).waitFor()
  assert.equal(await page.evaluate(() => window.discardSource), 'demo')
  await resumeSetting.uncheck()
  await page.waitForFunction(() => JSON.parse(localStorage.preferences).saveDemo === false)
  for (const lang of [...Object.keys(texts).filter((lang) => lang !== 'fr'), 'fr']) {
    await page.locator('.prefs .locale select').selectOption(lang)
    assert.equal(await page.locator('html').getAttribute('lang'), lang)
    await fits(780, 550)
    await tab(texts[lang].library)
    await fits(780, 550)
    await fits(1024, 680)
    await click(texts[lang].settings)
  }
  assert.deepEqual(
    await page.evaluate(() => Object.keys(JSON.parse(localStorage.preferences)).sort()),
    ['artwork', 'autoUpdates', 'language', 'minutes', 'pause', 'saveDemo', 'saveSteam', 'sort'],
  )
  await page.evaluate(() => (window.missing = ['steam_api64.dll']))
  await click('Vérifier les fichiers')
  await page
    .getByRole('alert')
    .getByText(/steam_api64.dll/)
    .waitFor()
  await tab('Bibliothèque')
  assert.ok(await button('Actualiser').isDisabled())
  await page.evaluate(() => (window.missing = []))
  await click('Vérifier les fichiers')
  await page.getByRole('alert').waitFor({ state: 'hidden' })
  assert.ok(await button('Actualiser').isEnabled())
  if (process.argv[2]) {
    const events = await rotationEvents(process.argv[2])
    await fits(1200, 820)
    await changeSession.click()
    await click('Essayer sans compte')
    await page.evaluate((trace) => (window.replay = trace), events)
    await click('Simuler')
    await page.getByText(/Solar Drift · 3 min · Délai atteint/).waitFor()
    assert.equal(await page.locator('.current strong').innerText(), 'Skyline Valley')
    assert.equal(await page.locator('.earned strong').innerText(), '2')
    assert.equal(await page.locator('.inspector h2').innerText(), 'Skyline Valley')
    await capture('rotation')
    await tab('Diagnostics')
    await page
      .getByRole('log')
      .getByText(/Solar Drift.*Bloqué.*3 min/)
      .waitFor()
    await capture('diagnostics')
    await click('Arrêter')
    console.log('CLI replay passed: 4 remaining at 180s, rotation, 2 observed drops')
  }
  assert.deepEqual(errors, [])
  assert.deepEqual(violations, [])
  console.log('Automated WCAG A/AA checks passed')
  console.log('Offline library, sign-in, privacy, queue and recovery interactions passed')
} finally {
  await browser.close()
  await server.close()
}
