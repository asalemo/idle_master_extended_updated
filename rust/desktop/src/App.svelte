<script>
  import { Channel, invoke } from '@tauri-apps/api/core'
  import { QrCode, Layers, Play, Square, RefreshCw, Search, Activity, ListOrdered, ScanSearch, Clock3, CircleCheck, CircleAlert } from '@lucide/svelte'

  const windows=navigator.userAgent.includes('Windows')
  let session='rust', token='', remember=false, qrReady=false
  async function confirmQr(){
    qrReady=false
    try {
      await invoke('confirm_qr')
      log('Vérification de la session Steam…')
    } catch {qrReady=true;log('Confirmation indisponible. Réessayez.',true)}
  }
  function resetSession(){
    token='';remember=false;qrReady=false
    invoke('clear_memory').catch(()=>log('Réinitialisation impossible',true))
    plan=null;games=[];history=[];query='';fault='';active=null;idle=0;drops=0;rate=null;gameRate=null
  }
  let plan = null, games = [], history = [], query = '', minutes = 120
  let job = '', stopping = false, fault = '', active = null, idle = 0
  let drops = 0, rate = null, gameRate = null
  const reasons = {private:'Jeu privé',complete:'Terminé',active:'Déjà lancé',unknown:'Compteur absent',license:'Licence non confirmée'}
  const details = {missing:'compteur absent',empty:'compteur vide',format:'texte non reconnu'}
  const num = n => n == null ? '—' : n.toLocaleString('fr-FR',{maximumFractionDigits:2})
  $: visible = games.filter(g => (g.name+' '+g.id).toLowerCase().includes(query.trim().toLowerCase()))
  $: total = games.reduce((sum,g)=>sum+g.count,0)
  $: ready = !!plan && !job && !fault
  $: current = games.find(g=>g.id===active)
  const cardsLabel = n => n+' carte'+(n>1?'s restantes':' restante')
  function log(message, warn=false) {
    history = [{time:new Date().toLocaleTimeString('fr-FR'),message,warn},...history].slice(0,100)
  }
  function update(e) {
    if(e.type==='qr_ready'){
      qrReady=true
      log('Scannez le QR code dans la fenêtre Steam, puis revenez ici.')
      return
    }
    if (e.type==='plan') {
      plan=e
      games=e.games
      log(games.length+' jeux disponibles · '+e.private+' privés exclus')
      if(e.unknown) log('Compteurs non confirmés : '+e.unknown,true)
      if(e.running==null) log('Détection des jeux actifs indisponible',true)
      else if(e.running) log('Jeux actifs : '+e.running+' · déjà lancés et exclus : '+e.excluded)
    }
    if(e.type==='error') {fault=e.message; log(e.message,true)}
    if (e.type==='diagnosis') log('AppID '+e.id+' · '+(e.count==null ? details[e.detail] : cardsLabel(e.count)),e.count==null)
    if (e.type==='transition') {active=null; log('Pause de 3 s avant le prochain jeu')}
    if (!e.id || e.type==='diagnosis') return
    const game=games.find(g=>g.id===e.id)
    if(!game) return
    if(e.type==='started'){
      active=e.id; idle=0; gameRate=null; game.status='En cours'
      log('Démarrage · '+game.name)
    }
    if(e.type==='reading'){
      idle=e.idle; drops=e.drops; rate=e.rate; gameRate=e.gameRate
      log(game.name+' · '+game.count+' → '+e.count+' · '+idle+' s sans changement')
      if(!e.count) game.status='Terminé'
    }
    if(e.count!=null) game.count=e.count
    if(e.type==='stalled'){game.status='Bloqué'; log(game.name+' · délai atteint',true)}
    if(e.type==='skip'){
      game.status=reasons[e.reason]
      if(e.reason==='private'){games=games.filter(g=>g.id!==e.id);active=null}
      log('Jeu ignoré · '+game.status,true)
    }
    games=[...games]
  }
  async function run(action){
    if(job) return
    job=action; fault=''; stopping=false; active=null
    if(action==='run'){drops=0;rate=null;gameRate=null}
    log(session==='qr'?'Ouverture de Steam Community…':action==='diagnose'?'Vérification des badges individuels…':'Lecture des badges Steam…')
    const events=new Channel()
    events.onmessage=update
    try {
      const pending=invoke('execute',{action,minutes:minutes || 120,events,session,token,remember})
      token=''
      await pending
      if((session==='new'||session==='qr') && !stopping) {session=remember?'rust':'memory';remember=false}
      if(stopping && (session==='new'||session==='qr')){plan=null;games=[]}
      log(stopping?'Arrêt demandé':action==='run'?'Passage terminé':'Analyse terminée')
    } catch(error) {
      if(session==='qr'||session==='new'){games=[];plan=null}
      if(stopping) log('Connexion annulée')
      else if(!fault) {fault=String(error);log(fault,true)}
    } finally {
      games=games.map(g=>g.status==='En cours'?{...g,status:'Arrêté'}:g)
      active=null; job=''; stopping=false; qrReady=false
    }
  }
  async function stop(){
    stopping=true
    try {await invoke('stop')} catch {stopping=false;log('Arrêt impossible. Réessayez.',true)}
  }
</script>

<header>
  <div class="brand"><Layers size={24}/><strong>Idle Master</strong><span>Extended</span></div>
  <label style="margin-left:auto;margin-right:12px">Session Steam
    <select aria-label="Session Steam" bind:value={session} disabled={!!job} on:change={resetSession}>
      <option value="rust">Session mémorisée</option>
      <option value="qr">QR code Steam</option>
      <option value="new">Saisie manuelle</option>
      {#if session==='memory'}<option value="memory">Session temporaire</option>{/if}
      {#if windows}<option value="desktop">Ancienne version C#</option>{/if}
    </select>
  </label>
  <div class="status" class:connected={plan && !fault}><i></i>{fault?'À vérifier': job ? (stopping?'Arrêt en cours…':job==='run'?'Session active':'Analyse en cours') : plan?'Steam vérifié':'En attente'}</div>
</header>
<main>
  <section class="toolbar">
    <h1>Cartes Steam</h1>
    <div class="controls">
      <label><Clock3 size={16}/>Rotation
        <select bind:value={minutes} disabled={!!job} aria-label="Délai de rotation">
          {#each [3,15,30,60,120,240] as n}<option value={n}>{n<60?n+' min':n/60+' h'}</option>{/each}
        </select>
      </label>
      {#if session==='qr'}
        {#if qrReady}
          <button class="primary" disabled={stopping} on:click={confirmQr}><CircleCheck size={16}/>Utiliser cette connexion</button>
        {:else if !job}
          <button class="primary" on:click={()=>run('preview')}><QrCode size={17}/>Ouvrir Steam</button>
        {/if}
      {:else}
        <button disabled={!!job || (session==='new' && !token)} on:click={()=>run('preview')} class:primary={!plan}><RefreshCw size={16}/>{plan?'Actualiser':'Lire les badges'}</button>
      {/if}
      {#if job}
        <button class="stop" disabled={stopping} on:click={stop}><Square size={15}/>Arrêter</button>
      {:else if plan}
        <button class="primary" disabled={!ready || !games.length} on:click={()=>run('run')}><Play size={16}/>Démarrer</button>
      {/if}
    </div>
  </section>
  {#if session==='qr'}
    <section class="signin qr">
      <label><input type="checkbox" disabled={!!job} bind:checked={remember}/>Mémoriser sur cet appareil</label>
      <small>Steam Guard · 3 minutes pour confirmer</small>
    </section>
  {:else if session==='new'}
    <section class="signin">
      <label>steamLoginSecure
        <input aria-label="steamLoginSecure" type="password" maxlength="16384" autocomplete="off" spellcheck="false" disabled={!!job} bind:value={token}/>
      </label>
      <label><input type="checkbox" disabled={!!job} bind:checked={remember}/>Mémoriser sur cet appareil</label>
      <small>Session Steam Community de votre compte. Ne partagez jamais cette valeur. Le mot de passe Steam est inutile.</small>
    </section>
  {/if}
  <section class="metrics">
    <div><small>Cartes restantes</small><b>{num(plan?total:null)}</b></div>
    <div><small>Jeux sélectionnés</small><b>{num(plan?games.length:null)}</b></div>
    <div><small>Cartes obtenues</small><b>{num(drops)}</b></div>
    <div><small>Rythme observé</small><b>{num(rate)} <em>cartes/h</em></b></div>
  </section>
  {#if current}
    <section class="now"><strong>{current.name}</strong> · {cardsLabel(current.count)} · {num(gameRate)} cartes/h · {idle} s sans changement
    <progress max={minutes*60} value={idle}></progress></section>
  {/if}
  <div class="split">
    <section class="panel">
      <div class="head"><h2><ListOrdered/>File de jeux</h2>
        <label class="search"><Search size={16}/><input type="search" aria-label="Rechercher dans la file" placeholder="Nom ou AppID" bind:value={query}/></label>
      </div>
      <div class="scroll">
        {#if visible.length}
          <table><thead><tr><th>N°</th><th>Jeu</th><th>État</th><th>Cartes</th></tr></thead>
          <tbody>{#each visible as g (g.id)}
            <tr class:live={active===g.id}><td>{games.indexOf(g)+1}</td><td>{g.name || 'Sans titre'}<small>AppID {g.id}</small></td><td>{g.status || 'En attente'}</td><td>{g.count}</td></tr>
          {/each}</tbody></table>
        {:else}
          <div class="empty"><Layers size={44} strokeWidth={1.4}/>
            {#if session==='qr'}
              <h3>{qrReady?'Validez sur votre téléphone':job?'Connexion en cours…':'Connexion par QR code'}</h3>
              <p>{qrReady?'Vérifiez la demande dans Steam Guard. Après validation, revenez ici sans fermer Steam et cliquez sur « Utiliser cette connexion ».':'Ouvrez la page officielle de Steam dans une fenêtre privée. Scannez le QR code avec Steam Guard pour autoriser Idle Master à lire vos badges.'}</p>
            {:else}
            <h3>{job?'Analyse en cours…':plan?'Aucun jeu à afficher':'Préparez votre file'}</h3>
            <p>{query?'Modifiez votre recherche.':plan?'Seuls les jeux admissibles apparaissent ici.':'Choisissez « QR code Steam » ou « Saisie manuelle » dans le menu Session Steam. Aucun jeu ne sera lancé.'}</p>
            {/if}
          </div>
        {/if}
      </div>
    </section>
    <aside class="panel">
      <div class="head"><h2><Activity/>Diagnostics</h2></div>
      <div class="facts">
        <div>Jeux actifs détectés <strong>{num(plan?.running)}</strong></div>
        <div>Jeux privés ignorés <strong>{num(plan?.private)}</strong></div>
        <div>Compteurs inconnus <strong>{num(plan?.unknown)}</strong></div>
        <button disabled={!!job || !plan?.unknown} on:click={()=>run('diagnose')}><ScanSearch size={17}/>Vérifier les compteurs</button>
      </div>
      <div class="scroll feed" role="log">
        {#each history as h}
          <div class:warning={h.warn}>{#if h.warn}<CircleAlert size={16}/>{:else}<CircleCheck size={16}/>{/if}<div><small>{h.time}</small>{h.message}</div></div>
        {:else}<p>Les contrôles et les changements de jeu apparaîtront ici.</p>{/each}
      </div>
    </aside>
  </div>
  <footer>Le délai repart à zéro à chaque changement du compteur. Steam détermine les récompenses.</footer>
</main>
