<script>
  import { onMount, tick } from 'svelte'
  import { Channel, invoke } from '@tauri-apps/api/core'
  import {
    Play,
    Square,
    RefreshCw,
    Search,
    Activity,
    ListOrdered,
    CircleCheck,
    CircleAlert,
    ArrowUpToLine,
    SkipForward,
    Settings,
    ChartColumn,
    Trash2,
    Library,
    Globe,
    Plus,
    Minus,
    GalleryVerticalEnd,
    ArrowLeft,
    ChevronRight,
    QrCode,
    Clock3,
    Gamepad2,
    ArrowRight,
    ChevronLeft,
  } from '@lucide/svelte'
  import Art from './Art.svelte'
  import Mark from './Mark.svelte'
  import sky from './art/sky.webp'
  import { languages, texts } from './i18n.js'
  const windows = navigator.userAgent.includes('Windows')
  let checking = true,
    missing = []
  async function checkFiles(manual = false) {
    checking = true
    try {
      missing = await invoke('check_files')
      if (manual && !missing.length) log(t.filesOk)
    } catch {
      missing = ['?']
    } finally {
      checking = false
    }
  }
  onMount(() => {
    void checkFiles()
  })
  $: unavailable = checking || missing.length > 0
  let saveDemo = false,
    saveSteam = false,
    offer = [],
    restored = false
  let artwork = true
  let autoUpdates = false,
    autoChecked = false,
    updateChecking = false,
    release = null,
    updateStatus = '',
    confirmInstall = false
  async function checkUpdates() {
    if (session === 'demo' || updateChecking || job === 'install') return
    updateChecking = true
    confirmInstall = false
    release = null
    updateStatus = 'checkingUpdates'
    try {
      release = await invoke('check_update')
      updateStatus = release ? '' : 'noUpdates'
    } catch {
      updateStatus = 'updateFailed'
    } finally {
      updateChecking = false
    }
  }
  async function openReleases() {
    if (session === 'demo') return
    try {
      await invoke('open_releases')
    } catch {
      updateStatus = 'updateFailed'
    }
  }
  async function installUpdate() {
    if (job || session === 'demo' || !confirmInstall || !release?.installable) return
    confirmInstall = false
    job = 'install'
    updateStatus = 'installing'
    try {
      await invoke('install_update', { version: release.version })
      release = null
      updateStatus = 'installedUpdate'
    } catch {
      updateStatus = 'updateFailed'
    } finally {
      job = ''
    }
  }
  let language = 'fr',
    minutes = 120,
    pause = true,
    sort = 'few'
  try {
    const saved = JSON.parse(localStorage.getItem('preferences') || '{}')
    artwork = saved.artwork !== false
    autoUpdates = saved.autoUpdates === true
    saveDemo = saved.saveDemo === true
    saveSteam = saved.saveSteam === true
    language = Object.hasOwn(languages, saved.language)
      ? saved.language
      : Object.hasOwn(languages, navigator.language.slice(0, 2))
        ? navigator.language.slice(0, 2)
        : 'en'
    if ([3, 15, 30, 60, 120, 240].includes(saved.minutes)) minutes = saved.minutes
    if (typeof saved.pause === 'boolean') pause = saved.pause
    if (['few', 'most', 'smart'].includes(saved.sort)) sort = saved.sort
  } catch {}
  $: t = texts[language]
  $: document.documentElement.lang = language
  $: {
    try {
      localStorage.setItem(
        'preferences',
        JSON.stringify({ language, minutes, pause, sort, saveDemo, saveSteam, artwork, autoUpdates }),
      )
    } catch {}
  }
  let session = 'qr',
    token = '',
    remember = false,
    qrReady = false
  const pageSize = 100
  let plan = null,
    games = [],
    history = [],
    query = '',
    filter = 'all',
    pageIndex = 0,
    view = 'library'
  let job = '',
    stopping = false,
    fault = '',
    active = null,
    idle = 0,
    paused = false,
    skipping = false
  let drops = 0,
    rate = null,
    results = {},
    excluded = new Set(),
    pin = null
  let focused = null,
    confirmForget = false,
    scan = null,
    finished = false,
    lastIssue = '',
    lastCheck = '',
    errorCode = ''
  let searchInput,
    collection,
    notice = ''
  const sections = [
    ['library', Library],
    ['queue', ListOrdered],
    ['stats', ChartColumn],
    ['diag', Activity],
  ]
  function duration(s, locale) {
    if (s == null) return '—'
    const h = Math.floor(s / 3600),
      m = Math.floor(s / 60) % 60
    return [
      h && h + ' ' + locale.hour,
      m && m + ' ' + locale.minute,
      ((!h && !m) || s % 60) && (s % 60) + ' ' + locale.second,
    ]
      .filter(Boolean)
      .join(' ')
  }
  const num = (n, locale = language) =>
    n == null ? '—' : n.toLocaleString(locale, { maximumFractionDigits: 2 })
  const reasons = {
    manual: 'skipped',
    private: 'hidden',
    complete: 'done',
    active: 'active',
    unknown: 'unknown',
    license: 'license',
    paused: 'paused',
  }
  function rank(list, mode, first, stats) {
    function score(g) {
      if (mode === 'most') return -g.count
      if (mode === 'smart') return stats[g.id]?.stalled ? 1e6 : -(stats[g.id]?.rate || 0)
      return g.count
    }
    return [...list].sort(
      (a, b) =>
        Number(b.id === first) - Number(a.id === first) ||
        score(a) - score(b) ||
        a.count - b.count ||
        a.id - b.id,
    )
  }
  $: ordered = restored || job === 'run' ? games : rank(games, sort, pin, results)
  $: inspected = pageGames.find((g) => g.id === (focused ?? active)) || pageGames[0]
  $: positions = new Map(selected.map((g, i) => [g.id, i + 1]))
  $: selected = ordered.filter((g) => g.count > 0 && !excluded.has(g.id))
  $: searchTerm = query.trim().toLowerCase()
  $: visible =
    filter === 'all' && !searchTerm
      ? ordered
      : ordered.filter(
          (g) =>
            (filter === 'all' || g.installed === (filter === 'installed')) &&
            (!searchTerm || (g.name + ' ' + g.id).toLowerCase().includes(searchTerm)),
        )
  $: lastPage = Math.max(0, Math.ceil(visible.length / pageSize) - 1)
  $: pageNumber = Math.min(pageIndex, lastPage)
  $: pageGames = visible.slice(pageNumber * pageSize, (pageNumber + 1) * pageSize)
  function changePage(page) {
    pageIndex = Math.max(0, Math.min(lastPage, page))
    focused = visible[pageIndex * pageSize]?.id ?? null
    if (collection) collection.scrollTop = 0
  }
  function prioritize(id) {
    pin = pin === id ? null : id
    focused = id
    const list = rank(visible, sort, pin, results)
    pageIndex = Math.max(0, Math.floor(list.findIndex((g) => g.id === id) / pageSize))
    if (collection) collection.scrollTop = 0
  }
  $: total = selected.reduce((sum, g) => sum + g.count, 0)
  $: issue = fault || (paused ? t.pausedReason : lastIssue)
  $: busy = job === 'run'
  $: current = games.find((g) => g.id === active)
  $: demo = session === 'demo'
  $: canRecover = demo || session === 'rust'
  $: enabled = demo ? saveDemo : session === 'rust' && saveSteam
  function browse(name) {
    if (job === 'install') return
    confirmInstall = false
    view = name
    confirmForget = false
    notice = ''
  }
  function choose(source) {
    if (job) return
    resetSession()
    session = source
  }
  function clearFilters() {
    filter = 'all'
    query = ''
    pageIndex = 0
    if (collection) collection.scrollTop = 0
  }
  function only(id) {
    excluded = new Set(games.filter((g) => g.id !== id).map((g) => g.id))
  }
  function focusLive() {
    clearFilters()
    focused = null
    view = 'library'
    const index = ordered.findIndex((g) => g.id === active)
    pageIndex = Math.max(0, Math.floor(index / pageSize))
    requestAnimationFrame(() =>
      document.querySelector('.shelf .selected, .queue .live')?.scrollIntoView({ block: 'nearest' }),
    )
  }
  function keys(e) {
    if (job === 'install') return
    if (e.key === 'Escape') {
      if (confirmInstall) confirmInstall = false
      else if (confirmForget) confirmForget = false
      else if (query) clearFilters()
      else if (view !== 'library') browse('library')
    }
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'f' && plan) {
      e.preventDefault()
      if (!['library', 'queue'].includes(view)) browse('library')
      requestAnimationFrame(() => searchInput?.focus())
    }
  }
  async function forget() {
    if (job || !confirmForget || session !== 'rust') return
    job = 'forget'
    try {
      await invoke('execute', {
        action: 'forget',
        minutes,
        session,
        events: new Channel(),
        token: '',
        remember: false,
        selection: [[], pause],
        recovery: null,
      })
      saveSteam = false
      resetSession()
      session = 'qr'
    } catch {
      notice = t.vault
    } finally {
      job = ''
      confirmForget = false
    }
  }
  function restoreQueue() {
    if (job || !enabled || !offer.length) return
    const byId = new Map(games.map((g) => [g.id, g]))
    const pending = offer.map((id) => byId.get(id)).filter((g) => g && g.count > 0)
    if (!pending.length) {
      log(t.recoveryFailed, true)
      return
    }
    games = pending
    filter = 'all'
    query = ''
    pageIndex = 0
    excluded = new Set()
    pin = null
    focused = pending[0].id
    offer = []
    restored = true
    view = 'queue'
    log(t.review)
  }
  async function discard(disable) {
    if (job || !canRecover) return
    job = 'discard'
    try {
      await invoke('execute', {
        action: 'discard',
        minutes,
        session,
        events: new Channel(),
        token: '',
        remember: false,
        selection: [[], pause],
        recovery: 'save',
      })
      if (disable) {
        if (demo) saveDemo = false
        else saveSteam = false
      }
      offer = []
      restored = false
      log(t.cleared)
    } catch {
      log(t.recoveryFailed, true)
    } finally {
      job = ''
    }
  }
  function toggleRecovery(e) {
    if (enabled) {
      e.currentTarget.checked = true
      void discard(true)
    } else if (demo) saveDemo = true
    else saveSteam = true
  }
  function log(message, warn = false) {
    if (view === 'settings' && !['run', 'preview', 'diagnose'].includes(job)) notice = message
    history = [
      {
        time: new Date().toLocaleTimeString(language, {
          hourCycle: 'h23',
          hour: '2-digit',
          minute: '2-digit',
          second: '2-digit',
        }),
        message,
        warn,
      },
      ...history,
    ].slice(0, 100)
  }
  function resetSession() {
    confirmInstall = false
    errorCode = ''
    offer = []
    restored = false
    focused = null
    confirmForget = false
    finished = false
    scan = null
    notice = ''
    lastIssue = ''
    lastCheck = ''
    token = ''
    remember = false
    qrReady = false
    plan = null
    games = []
    history = []
    query = ''
    filter = 'all'
    fault = ''
    active = null
    idle = 0
    drops = 0
    rate = null
    results = {}
    pin = null
    excluded = new Set()
    view = 'library'
    pageIndex = 0
    invoke('clear_memory').catch(() => log(t.failed, true))
  }
  function toggle(id) {
    if (excluded.has(id)) excluded.delete(id)
    else excluded.add(id)
    excluded = new Set(excluded)
  }
  function update(e) {
    if (e.type === 'scan') {
      scan = e
      return
    }
    if (e.type === 'verified') {
      log(t.mismatch + ' · AppID ' + e.id + ' · ' + e.expected + ' → ' + (e.count ?? t.unknown), true)
      return
    }
    if (e.type === 'recovery' && job === 'preview' && enabled) {
      offer = e.ids
      return
    }
    if (e.type === 'recovery_unavailable') {
      log(t.recoveryFailed, true)
      return
    }
    if (e.type === 'qr_ready') {
      qrReady = true
      log(t.scan)
      return
    }
    if (e.type === 'plan') {
      const included = new Set(e.games.map((g) => String(g.id)))
      if (games.some((g) => !included.has(String(g.id)))) {
        history = []
        results = Object.fromEntries(Object.entries(results).filter(([id]) => included.has(id)))
      }
      if (job === 'run') excluded = new Set()
      plan = e
      games = e.games
      scan = null
      log(t.games + ' · ' + games.length + ' / ' + t.hidden + ' · ' + e.private)
      if (e.unknown) log(t.unknown + ' · ' + e.unknown, true)
      if (e.running == null) log(t.active + ' · ?', true)
    }
    if (e.type === 'error') {
      errorCode = e.code
      fault = t[e.code] || t.failed
      log(fault, true)
    }
    if (e.type === 'retry') log(t.retry + ' · ' + e.seconds + ' ' + t.second, true)
    if (e.type === 'paused') {
      paused = true
      log(t.pausedReason, true)
    }
    if (e.type === 'resumed') {
      paused = false
      log(t.playing)
    }
    if (e.type === 'diagnosis') {
      log('AppID ' + e.id + ' · ' + (e.count ?? t.unknown), e.count == null)
      return
    }
    if (e.type === 'transition') {
      active = null
      log(t.wait)
    }
    if (!e.id) return
    const game = games.find((g) => g.id === e.id)
    if (!game) return
    if (e.type === 'mismatch')
      log(t.mismatch + ' · ' + game.name + ' · ' + e.expected + ' → ' + e.count, true)
    if (e.type === 'started') {
      if (focused === null && !query && filter === 'all') {
        pageIndex = Math.floor(games.indexOf(game) / pageSize)
        requestAnimationFrame(() =>
          document
            .querySelector('.shelf .selected, .queue .live')
            ?.scrollIntoView({ block: 'nearest' }),
        )
      }
      active = e.id
      idle = e.idle ?? 0
      lastCheck = ''
      game.status = 'playing'
      skipping = false
      log(t.playing + ' · ' + game.name)
    }
    if (e.type === 'reading') {
      lastCheck = new Date().toLocaleTimeString(language, {
        hourCycle: 'h23',
        hour: '2-digit',
        minute: '2-digit',
        second: '2-digit',
      })
      idle = e.idle
      drops = e.drops
      rate = e.rate
      results[e.id] = { rate: e.gameRate, earned: e.earned ?? 0, name: game.name, stalled: false }
      const reading =
        game.count === e.count
          ? e.count + ' · ' + duration(idle, t) + ' ' + t.idle
          : game.count + ' → ' + e.count
      log(game.name + ' · ' + reading)
      if (!e.count) game.status = 'done'
    }
    if (e.count != null) game.count = e.count
    if (e.type === 'stalled') {
      lastIssue = game.name + ' · ' + duration(idle, t) + ' · ' + t.stale
      game.status = 'stalled'
      results[e.id] = { ...results[e.id], stalled: true }
      log(game.name + ' · ' + t.stalled + ' · ' + duration(idle, t), true)
    }
    if (e.type === 'skip') {
      game.status = reasons[e.reason] || 'skipped'
      if (e.reason === 'private') {
        games = games.filter((g) => g.id !== e.id)
        delete results[e.id]
        results = { ...results }
      }
      if (e.reason === 'complete') game.count = 0
      if (e.reason === 'private') {
        lastIssue = ''
        notice = ''
        history = []
        plan = { ...plan, private: plan.private + 1 }
      }
      if (['license', 'unknown'].includes(e.reason)) lastIssue = game.name + ' · ' + t[game.status]
      active = null
      log(e.reason === 'private' ? t.hidden : t[game.status] + ' · ' + game.name, true)
    }
    games = [...games]
  }
  async function run(action) {
    if (job || unavailable) return
    const selection = [selected.map((g) => g.id), pause]
    const recovery =
      enabled && action !== 'diagnose' ? (restored && action === 'run' ? 'resume' : 'save') : null
    offer = []
    restored = false
    job = action
    confirmInstall = false
    fault = ''
    stopping = false
    active = null
    paused = false
    lastIssue = ''
    notice = ''
    scan = null
    errorCode = ''
    finished = false
    if (action === 'run') {
      clearFilters()
      focused = null
    }
    if (action === 'diagnose') view = 'diag'
    else if (!plan || !['library', 'queue'].includes(view)) view = 'library'
    if (action === 'run') {
      drops = 0
      rate = null
      results = {}
    }
    log(demo ? t.demoHint : t.loading)
    const events = new Channel()
    events.onmessage = update
    try {
      const pending = invoke('execute', {
        action,
        minutes,
        events,
        session,
        token,
        remember,
        selection,
        recovery,
      })
      token = ''
      await pending
      if (
        action === 'preview' &&
        plan &&
        session !== 'demo' &&
        autoUpdates &&
        !autoChecked &&
        !stopping &&
        !fault
      ) {
        autoChecked = true
        void checkUpdates()
      }
      if ((session === 'new' || session === 'qr') && !stopping) {
        session = remember ? 'rust' : 'memory'
        remember = false
      }
      if (stopping && (session === 'new' || session === 'qr')) {
        plan = null
        games = []
      }
      if (stopping) offer = []
      finished = action === 'run' && !stopping
      log(stopping ? t.stopped : t.done)
    } catch (error) {
      offer = []
      if (session === 'qr' || session === 'new') {
        games = []
        plan = null
      }
      if (stopping) log(t.cancel)
      else if (!fault) {
        const detail = String(error)
        fault = detail.includes('expirée après')
          ? t.expiredQr
          : detail.includes('non confirmée')
            ? t.recheck
            : detail.includes('annulée')
              ? t.cancel
              : t.failed
        log(fault, true)
      }
    } finally {
      games = games.map((g) => (g.status === 'playing' ? { ...g, status: 'stopped' } : g))
      if (action === 'run' && recovery && (fault || stopping)) log(t.recoverHint)
      active = null
      job = ''
      stopping = false
      qrReady = false
      paused = false
      scan = null
      skipping = false
    }
  }
  async function stop() {
    stopping = true
    try {
      await invoke('stop')
    } catch {
      stopping = false
      lastIssue = t.failed
      log(t.failed, true)
    }
  }
  async function skip() {
    skipping = true
    try {
      await invoke('skip', { id: active })
    } catch {
      skipping = false
      lastIssue = t.failed
      log(t.failed, true)
    }
  }
  async function confirmQr() {
    qrReady = false
    try {
      await invoke('confirm_qr')
      log(t.loading)
    } catch {
      qrReady = true
      log(t.failed, true)
    }
  }
</script>

<svelte:window on:keydown={keys} />
{#snippet languageChoice()}
  <label class="locale"
    ><Globe size={16} /><select aria-label={t.language} bind:value={language}>
      {#each Object.entries(languages) as [id, title]}<option value={id}>{title}</option>{/each}
    </select></label
  >
{/snippet}
{#snippet sourceChoice()}
  <select
    aria-label={t.session}
    value={session}
    disabled={!!job}
    on:change={(e) => choose(e.currentTarget.value)}
  >
    <option value="qr">{t.qr}</option>
    <option value="rust">{t.saved}</option>
    <option value="new">{t.manual}</option>
    {#if session === 'memory'}<option value="memory">{t.temp}</option>{/if}
    {#if windows}<option value="desktop">C# 1.12</option>{/if}
    <option value="demo">{t.demo}</option>
  </select>
{/snippet}
{#snippet rotate()}
  <label class="rotation" title={t.rotationHelp}
    ><Clock3 size={16} />
    <select aria-label={t.rotation} bind:value={minutes} disabled={!!job}>
      {#each [3, 15, 30, 60, 120, 240] as n}<option value={n}>{duration(n * 60, t)}</option>{/each}
    </select></label
  >
{/snippet}
{#snippet warning()}
  {#if missing.length}
    <section class="warning" role="alert">
      <CircleAlert size={18} /><span>{t.incomplete} {missing.join(', ')}</span><button
        disabled={checking || !!job}
        on:click={() => checkFiles(true)}>{t.files}</button
      >
    </section>
  {/if}
{/snippet}
{#snippet settingsView()}
  <section class="prefs">
    <h2>{t.settings}</h2>
    <div class="setting"><span>{t.language}</span>{@render languageChoice()}</div>
    <div class="setting">
      <div>
        {t.rotation}
        <p>{t.rotationHelp}</p>
      </div>
      {@render rotate()}
    </div>
    <label class="setting"
      >{t.pause}<input class="switch" type="checkbox" disabled={!!job} bind:checked={pause} /></label
    >
    <label class="setting"
      ><span>{t.artwork}<small>{t.artInfo}</small></span><input
        aria-label={t.artwork}
        class="switch"
        type="checkbox"
        bind:checked={artwork}
      /></label
    >
    {#if canRecover}
      <label class="setting"
        ><span>{t.checkpoint}<small>{demo ? t.checkpointDemo : t.checkpointInfo}</small></span><input
          aria-label={t.checkpoint}
          class="switch"
          type="checkbox"
          disabled={!!job}
          checked={enabled}
          on:change={toggleRecovery}
        /></label
      >
      {#if enabled}<button disabled={!!job} on:click={() => discard(false)}>{t.discard}</button>{/if}
    {/if}
    <div class="setting">
      <span>{t.session}</span>
      {@render sourceChoice()}
    </div>
    {#if session === 'rust'}
      {#if confirmForget}
        <div class="warning">
          <span>{t.forgetAsk}</span><button on:click={() => (confirmForget = false)}
            >{t.cancelAction}</button
          ><button class="stop" disabled={!!job} on:click={forget}>{t.forget}</button>
        </div>
      {:else}
        <button disabled={!!job} on:click={() => (confirmForget = true)}><Trash2 />{t.forget}</button>
      {/if}
    {/if}
    <div class="setting">
      <span>Idle Master · 2.0.0-beta.2</span>
      {#if !missing.length}<button disabled={checking || !!job} on:click={() => checkFiles(true)}
          >{t.files}</button
        >{/if}
    </div>
    {#if notice}<p role="status">{notice}</p>{/if}
    <h3 class="update-title">{t.updates}</h3>
    <label class="setting">
      <span>{t.autoUpdates}<small>{t.updateHint}</small></span>
      <input type="checkbox" class="switch" aria-label={t.autoUpdates} bind:checked={autoUpdates} />
    </label>
    <div class="update-actions">
      <button disabled={demo || updateChecking || job === 'install'} on:click={checkUpdates}
        >{t.checkUpdates}</button
      >
      {#if !demo && (release || updateStatus === 'updateFailed')}
        <button disabled={job === 'install'} on:click={openReleases}>{t.viewRelease}</button>
      {/if}
    </div>
    <div role="status" class="update-result">
      {#if demo}{t.updateOffline}
      {:else}
        {#if release}<strong>{t.available} · {release.version}</strong>{/if}
        {#if updateStatus}<p>{t[updateStatus]}</p>{/if}
      {/if}
    </div>
    {#if !demo && release?.installable && job !== 'install'}
      {#if confirmInstall}
        <div class="update-actions">
          <span>{t.installConfirm}</span>
          <button on:click={() => (confirmInstall = false)}>{t.cancelAction}</button>
          <button class="primary" disabled={!!job} on:click={installUpdate}
            >{t.applyUpdate} {release.version}</button
          >
        </div>
      {:else}
        <button disabled={!!job} on:click={() => (confirmInstall = true)}
          >{t.applyUpdate} {release.version}</button
        >
      {/if}
    {/if}
  </section>
{/snippet}

{#if !plan && view !== 'settings'}
  <main class="welcome">
    <section class="poster" style:background-image={'url(' + sky + ')'}><Mark /></section>
    <div class="entry">
      <div class="entryTools">
        {@render languageChoice()}<button
          class="quiet"
          title={t.settings}
          aria-label={t.settings}
          disabled={!!job}
          on:click={() => browse('settings')}><Settings /></button
        >
      </div>
      <div class="sign">
        {@render warning()}
        {#if job}
          <h1>{qrReady ? t.scan : t.loading}</h1>
          {#if qrReady}
            <p>{t.qrHint}</p>
            <button class="primary" disabled={stopping} on:click={confirmQr}
              ><CircleCheck />{t.confirm}</button
            >
          {:else}
            <progress aria-label={t.loading} max={scan?.pages || 1} value={scan?.index}></progress>
            {#if scan}<p role="status">{scan.index} / {scan.pages}</p>{/if}
          {/if}
          <button class="quiet" disabled={stopping} on:click={stop}
            >{stopping ? t.stopping : t.stop}</button
          >
        {:else}
          <h1>{t.welcome}</h1>
          <p>{t.intro}</p>
          <div class="method"><span>{t.how}</span>{@render sourceChoice()}</div>
          {#if session === 'new'}
            <label class="manual"
              >steamLoginSecure<input
                type="password"
                maxlength="16384"
                aria-label="steamLoginSecure"
                autocomplete="off"
                spellcheck="false"
                bind:value={token}
              /></label
            >
            <small>{t.secret}</small>
          {:else if session === 'qr'}
            <small>{t.qrStart}</small>
          {:else}<small>{demo ? t.demoHint : t.safe}</small>{/if}
          {#if ['qr', 'new'].includes(session)}
            <label class="remember"><input type="checkbox" bind:checked={remember} />{t.remember}</label
            >
          {/if}
          {#if fault}<div role="alert" class="warning"><CircleAlert />{fault}</div>{/if}
          {#if history[0]?.message === t.cancel && !fault}<p role="status">{t.cancel}</p>{/if}
          {#if errorCode === 'noSession'}
            <button class="primary" on:click={() => choose('qr')}><QrCode />{t.qr}</button>
          {:else}
            <button
              class="primary"
              disabled={unavailable || (session === 'new' && !token)}
              on:click={() => run('preview')}
            >
              {#if session === 'qr'}<QrCode />{t.connect}{:else if demo}<Gamepad2
                />{t.demo}{:else}<RefreshCw />{t.read}{/if}
            </button>
          {/if}
          {#if !demo}
            <button
              class="demoLink"
              disabled={unavailable}
              on:click={async () => {
                choose('demo')
                await tick()
                run('preview')
              }}>{t.tryDemo}<ArrowRight size={16} /></button
            >
          {:else}<button class="demoLink" on:click={() => choose('qr')}
              >{t.connect}<ArrowRight size={16} /></button
            >{/if}
        {/if}
      </div>
    </div>
  </main>
{:else}
  <div class="workspace" class:hasPlan={!!plan}>
    <header>
      <Mark />
      {#if plan}
        <nav>
          {#each sections as [key, icon]}
            <button
              class:chosen={view === key}
              aria-current={view === key ? 'page' : undefined}
              aria-label={t[key]}
              title={t[key]}
              on:click={() => browse(key)}
            >
              <svelte:component this={icon} /><span>{t[key]}</span>{#if key === 'diag' && issue}<i
                  class="attention"
                ></i>{/if}
            </button>
          {/each}
        </nav>
        <div class="account">
          <button
            class="quiet"
            title={t.change}
            aria-label={(demo ? t.demoLabel : 'Steam') + ' · ' + t.change}
            disabled={!!job}
            on:click={() => choose('qr')}
          >
            {#if demo}<Gamepad2 />{t.demoLabel}{:else}<CircleCheck />Steam{/if}
          </button>
          <button
            class="quiet"
            class:chosen={view === 'settings'}
            disabled={job === 'install'}
            title={!demo && release ? t.available + ' · ' + release.version : t.settings}
            aria-label={t.settings}
            on:click={() => browse(view === 'settings' ? 'library' : 'settings')}
            ><Settings />{#if !demo && release}<i class="attention"></i><span class="sr"
                >{t.available} {release.version}</span
              >{/if}</button
          >
        </div>
      {:else}<button disabled={job === 'install'} on:click={() => browse('library')}
          ><ArrowLeft />{t.back}</button
        >{/if}
    </header>
    {@render warning()}
    {#if issue && view !== 'diag'}
      <div class="warning" role="status">
        <CircleAlert /><span>{issue}</span><button class="quiet" on:click={() => browse('diag')}
          >{t.diag}<ChevronRight /></button
        >
      </div>
    {/if}
    {#if view === 'settings'}
      <main class="page">{@render settingsView()}</main>
    {:else if view === 'diag'}
      <main class="page">
        <section class="report">
          <div class="heading">
            <h1>{t.diag}</h1>
            <button
              disabled={!!job || demo || unavailable || !plan.unknown}
              on:click={() => run('diagnose')}><RefreshCw />{t.check}</button
            >
          </div>
          {#if issue}<div class="warning"><CircleAlert /><span>{issue}</span></div>{/if}
          <dl>
            {#each [['otherGames', plan.running], ['hidden', plan.private], ['unknown', plan.unknown]] as [key, n]}<div
              >
                <dt>{t[key]}</dt>
                <dd>{num(n, language)}</dd>
              </div>{/each}
          </dl>
          <div class="heading">
            <h2>{t.events}</h2>
            <button
              class="quiet"
              disabled={!history.length}
              on:click={() => {
                history = []
                lastIssue = ''
              }}><Trash2 />{t.clear}</button
            >
          </div>
          <div class="feed" role="log">
            {#each history as h}
              <div class:warn={h.warn}>
                <time>{h.time}</time>{#if h.warn}<CircleAlert />{:else}<CircleCheck />{/if}<span
                  >{h.message}</span
                >
              </div>
            {:else}<p>{t.empty}</p>{/each}
          </div>
        </section>
      </main>
    {:else if view === 'stats'}
      <main class="page">
        <section class="report">
          <h1>{t.stats}</h1>
          <dl>
            <div>
              <dt>{t.earned}</dt>
              <dd>{num(drops, language)}</dd>
            </div>
            <div>
              <dt>{t.rate}</dt>
              <dd>{num(rate, language)} {t.unit}</dd>
            </div>
            <div>
              <dt>{t.eta}</dt>
              <dd>{rate > 0 && drops >= 3 ? num(total / rate, language) + ' ' + t.hour : '—'}</dd>
            </div>
          </dl>
          {#if Object.keys(results).length}
            <table>
              <thead><tr><th>{t.game}</th><th>{t.earned}</th><th>{t.unit}</th></tr></thead>
              <tbody
                >{#each Object.values(results) as r}<tr
                    ><td
                      >{r.name}{#if r.stalled}<small>{t.stalled}</small>{/if}</td
                    ><td>{r.earned}</td><td>{num(r.rate, language)}</td></tr
                  >{/each}</tbody
              >
            </table>
          {:else}<p>{t.readyStats}</p>{/if}
          <small class="note">{t.notice}</small>
        </section>
      </main>
    {:else}
      <main class="collection" class:withDetail={view === 'library' && !!inspected}>
        <section class="catalog">
          <div class="heading">
            <div>
              <h1>{t[view]}</h1>
              <p>
                {t.games} <b>{selected.length}</b><span> · </span>{t.cards}
                <b>{num(total, language)}</b>
              </p>
            </div>
            <div class="pager">
              {#if lastPage > 0}
                <button
                  class="quiet"
                  title={t.previousPage}
                  aria-label={t.previousPage}
                  disabled={pageNumber === 0}
                  on:click={() => changePage(pageNumber - 1)}><ChevronLeft size={17} /></button
                >
                <span role="status">{pageNumber + 1} / {lastPage + 1}</span>
                <button
                  class="quiet"
                  title={t.nextPage}
                  aria-label={t.nextPage}
                  disabled={pageNumber === lastPage}
                  on:click={() => changePage(pageNumber + 1)}><ChevronRight size={17} /></button
                >
              {/if}
              {#if !job}
                <button
                  class="refresh"
                  title={t.refresh}
                  aria-label={t.refresh}
                  disabled={unavailable}
                  on:click={() => run('preview')}><RefreshCw /></button
                >
              {/if}
            </div>
          </div>
          <div class="filters">
            <label class="search"
              ><Search /><input
                type="search"
                bind:this={searchInput}
                aria-label={t.search}
                placeholder={t.search}
                bind:value={query}
                on:input={() => {
                  pageIndex = 0
                  collection.scrollTop = 0
                }}
              /></label
            >
            <select
              aria-label={t.install}
              bind:value={filter}
              on:change={() => {
                pageIndex = 0
                collection.scrollTop = 0
              }}
            >
              <option value="all">{t.all}</option><option value="installed">{t.installed}</option
              ><option value="absent">{t.absent}</option>
            </select>
            {#if !job && !restored}
              <select
                aria-label={t.sort}
                title={t.sort}
                bind:value={sort}
                on:change={() => {
                  pin = null
                  focused = null
                  pageIndex = 0
                  if (collection) collection.scrollTop = 0
                }}
                >{#each ['few', 'most', 'smart'] as mode}<option value={mode}>{t[mode]}</option
                  >{/each}</select
              >
            {/if}
          </div>
          {#if !job && !restored && ((enabled && offer.length && !fault) || filter !== 'all' || query || excluded.size)}
            <div class="tools">
              {#if enabled && offer.length && !fault}<button class="primary" on:click={restoreQueue}
                  >{t.offer} · {offer.length}</button
                >{/if}
              {#if filter !== 'all' || query}<button
                  disabled={!visible.length}
                  on:click={() => {
                    const ids = new Set(visible.map((g) => g.id))
                    excluded = new Set(games.filter((g) => !ids.has(g.id)).map((g) => g.id))
                  }}>{t.select}</button
                >{/if}
              {#if excluded.size}<button on:click={() => (excluded = new Set())}>{t.reset}</button>{/if}
            </div>
          {/if}
          {#if restored && !job}<p class="review" role="status">{t.review}</p>{/if}
          <div class="scroll" bind:this={collection}>
            {#if !visible.length}
              <div class="empty">
                <Library size={38} />
                <h2>{t.empty}</h2>
                {#if query || filter !== 'all'}<button on:click={clearFilters}>{t.resetSearch}</button>
                {:else}<p>{t.emptyHelp}</p>{/if}
              </div>
            {:else if view === 'library'}
              <div class="shelf">
                {#each pageGames as g (g.id)}
                  <button
                    class="book"
                    class:selected={inspected?.id === g.id}
                    class:muted={excluded.has(g.id)}
                    aria-pressed={inspected?.id === g.id}
                    title={g.name}
                    on:click={() => (focused = g.id)}
                  >
                    <span class="cover">
                      <Art game={g} {demo} enabled={artwork} />
                      {#if active === g.id}<span class="tag live"><i></i>{t.playing}</span>
                      {:else if excluded.has(g.id) || g.status || pin === g.id}<span class="tag"
                          >{excluded.has(g.id) ? t.skipped : g.status ? t[g.status] : t.sort}</span
                        >{/if}
                    </span>
                    <span class="caption"
                      ><strong>{g.name || 'AppID ' + g.id}</strong><span
                        aria-label={t.cards + ' ' + g.count}
                        ><GalleryVerticalEnd size={14} />{g.count}</span
                      ></span
                    >
                  </button>
                {/each}
              </div>
            {:else}
              <table class="queue">
                <thead
                  ><tr
                    ><th>#</th><th>{t.game}</th><th>{t.state}</th><th>{t.count}</th
                    >{#if !job && !restored}<th>{t.inspected}</th>{/if}</tr
                  ></thead
                >
                <tbody>
                  {#each pageGames as g (g.id)}
                    <tr class:live={active === g.id} class:muted={excluded.has(g.id)}>
                      <td>{positions.get(g.id) ?? '—'}</td>
                      <td
                        ><button
                          class="rowLink"
                          on:click={() => {
                            focused = g.id
                            browse('library')
                          }}
                          ><span class="thumb"><Art game={g} {demo} enabled={artwork} small /></span
                          ><span>{g.name || '—'}<small>AppID {g.id}</small></span></button
                        ></td
                      >
                      <td>{excluded.has(g.id) ? t.skipped : t[g.status || 'pending']}</td><td
                        >{g.count}</td
                      >
                      {#if !job && !restored}
                        <td
                          ><div class="actions">
                            {#if !excluded.has(g.id)}<button
                                class="quiet"
                                class:chosen={pin === g.id}
                                title={pin === g.id ? t.unpin : t.first}
                                aria-label={(pin === g.id ? t.unpin : t.first) + ' ' + g.name}
                                on:click={() => prioritize(g.id)}><ArrowUpToLine /></button
                              >{/if}
                            <button
                              class="quiet"
                              aria-label={(excluded.has(g.id) ? t.restore : t.exclude) + ' ' + g.name}
                              title={excluded.has(g.id) ? t.restore : t.exclude}
                              on:click={() => toggle(g.id)}
                              >{#if excluded.has(g.id)}<Plus />{:else}<Minus />{/if}</button
                            >
                          </div></td
                        >
                      {/if}
                    </tr>
                  {/each}
                </tbody>
              </table>
            {/if}
          </div>
        </section>
        {#if view === 'library' && inspected}
          {@const g = inspected}
          {#key g.id}
            <!-- svelte-ignore a11y_no_noninteractive_tabindex (Scrollable details have no buttons while the queue runs.) -->
            <aside class="inspector" tabindex="0" aria-label={t.inspected}>
              <div class="banner"><Art game={g} {demo} enabled={artwork} wide /></div>
              <div class="details">
                <h2>{g.name || 'AppID ' + g.id}</h2>
                <p>
                  {#if g.installed != null}{g.installed ? t.onDisk : t.offDisk} ·
                  {/if}AppID {g.id}
                </p>
                <dl>
                  <div>
                    <dt>{t.state}</dt>
                    <dd class:green={active === g.id}>
                      {excluded.has(g.id) ? t.skipped : t[g.status || 'pending']}
                    </dd>
                  </div>
                  <div>
                    <dt>{t.cards}</dt>
                    <dd>{g.count}</dd>
                  </div>
                  <div>
                    <dt>{t.order}</dt>
                    <dd>{positions.get(g.id) ?? '—'}</dd>
                  </div>
                  {#if results[g.id]}<div>
                      <dt>{t.earned}</dt>
                      <dd>{results[g.id].earned}</dd>
                    </div>{/if}
                </dl>
                {#if !job && !restored}
                  <div class="options">
                    {#if !excluded.has(g.id)}<button
                        class:chosen={pin === g.id}
                        on:click={() => prioritize(g.id)}
                        ><ArrowUpToLine />{pin === g.id ? t.unpin : t.first}</button
                      >{/if}
                    <button on:click={() => only(g.id)}><Gamepad2 />{t.only}</button>
                    <button class="quiet" on:click={() => toggle(g.id)}
                      >{#if excluded.has(g.id)}<Plus />{t.restore}{:else}<Minus
                        />{t.exclude}{/if}</button
                    >
                  </div>
                {:else if active === g.id}
                  <div class="checkTime">
                    <Clock3 />{lastCheck ? t.last + ' · ' + lastCheck : t.waiting}
                  </div>
                {/if}
                {#if results[g.id]}<small class="note">{t.notice}</small>{/if}
              </div>
            </aside>
          {/key}
        {/if}
      </main>
    {/if}
    {#if plan}
      <footer>
        <span class="sr" role="status"
          >{current
            ? current.name + ' · ' + t.cards + ' ' + current.count + ' · ' + t.earned + ' ' + drops
            : ''}</span
        >
        <div class="transport">
          {#if current}
            <button class="current" title={current.name} on:click={focusLive}>
              <span class="sr">{t.now}</span>
              <span class="thumb"><Art game={current} {demo} enabled={artwork} small /></span>
              <span
                ><strong>{current.name}</strong><small
                  ><i></i>{t.playing} · {t.cards} {current.count}</small
                ></span
              >
            </button>
          {:else}
            <div class="summary" role="status">
              <strong
                >{stopping
                  ? t.stopping
                  : paused
                    ? t.paused
                    : busy
                      ? t.wait
                      : job
                        ? job === 'install'
                          ? t.installing
                          : t.loading
                        : finished
                          ? t.finished
                          : demo
                            ? t.demo
                            : t.ready}</strong
              >
              <small
                >{scan
                  ? scan.index + ' / ' + scan.pages
                  : demo
                    ? t.demoHint
                    : t.rotation + ' · ' + duration(minutes * 60, t)}</small
              >
            </div>
          {/if}
        </div>
        {#if current}
          <div class="timer">
            <div><span>{duration(idle, t)} {t.idle}</span><span>{duration(minutes * 60, t)}</span></div>
            <progress aria-label={t.rotation} value={idle} max={minutes * 60}></progress>
          </div>
        {:else if !job}
          {@render rotate()}
        {/if}
        {#if busy || drops}
          <button class="earned" title={t.notice} on:click={() => browse('stats')}
            ><GalleryVerticalEnd /><span
              ><strong>{num(drops, language)}</strong><small>{t.earned}</small></span
            ></button
          >
        {/if}
        <div class="actions">
          {#if job}
            {#if active}<button disabled={stopping || skipping} on:click={skip}
                ><SkipForward />{t.skip}</button
              >{/if}
            {#if !['discard', 'forget', 'install'].includes(job)}<button
                class="stop"
                disabled={stopping}
                on:click={stop}><Square size={15} fill="currentColor" />{t.stop}</button
              >{/if}
          {:else}
            <button
              class="primary"
              disabled={unavailable || !!fault || !selected.length}
              on:click={() => run('run')}
              ><Play size={16} fill="currentColor" />{restored
                ? t.resume
                : demo
                  ? t.runDemo
                  : t.start}</button
            >
          {/if}
        </div>
      </footer>
    {/if}
  </div>
{/if}
