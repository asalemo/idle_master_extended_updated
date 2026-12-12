<script>
 import { onMount } from 'svelte'
 import { Channel, invoke } from '@tauri-apps/api/core'
 import { Layers, Play, Square, RefreshCw, Search, Activity, ListOrdered, CircleCheck, CircleAlert, ArrowUpToLine, SkipForward, Settings, ChartColumn, Trash2 } from '@lucide/svelte'
 import { languages,texts } from './i18n.js'
 const windows=navigator.userAgent.includes('Windows')
 let checking=true,missing=[]
 async function checkFiles(manual=false){
   checking=true
   try{
     missing=await invoke('check_files')
     if(manual&&!missing.length)log(t.filesOk)
   }catch{missing=['?']}
   finally{checking=false}
 }
 onMount(()=>{void checkFiles()})
 $: unavailable=checking||missing.length>0
 let saveDemo=false,saveSteam=false,offer=[],restored=false
 let language='fr',minutes=120,pause=true,sort='few'
 try{
   const saved=JSON.parse(localStorage.getItem('preferences')||'{}')
   saveDemo=saved.saveDemo===true
   saveSteam=saved.saveSteam===true
   language=Object.hasOwn(languages,saved.language)?saved.language:(Object.hasOwn(languages,navigator.language.slice(0,2))?navigator.language.slice(0,2):'en')
   if([3,15,30,60,120,240].includes(saved.minutes))minutes=saved.minutes
   if(typeof saved.pause==='boolean')pause=saved.pause
   if(['few','most','smart'].includes(saved.sort))sort=saved.sort
 }catch{}
 $: t=texts[language]
 $: document.documentElement.lang=language
 $: {try{localStorage.setItem('preferences',JSON.stringify({language,minutes,pause,sort,saveDemo,saveSteam}))}catch{}}
 let session='rust',token='',remember=false,qrReady=false
 let plan=null,games=[],history=[],query='',filter='all',limit=100,view='queue'
 let job='',stopping=false,fault='',active=null,idle=0,paused=false,skipping=false
 let drops=0,rate=null,gameRate=null,results={},excluded=new Set(),pin=null
 const num=n=>n==null?'—':n.toLocaleString(language,{maximumFractionDigits:2})
 const reasons={manual:'skipped',private:'hidden',complete:'done',active:'active',unknown:'unknown',license:'license',paused:'paused'}
 function rank(list,mode,first,stats){
   function score(g){
     if(mode==='most')return -g.count
     if(mode==='smart')return stats[g.id]?.stalled?1e6:-(stats[g.id]?.rate||0)
     return g.count
   }
   return [...list].sort((a,b)=>Number(b.id===first)-Number(a.id===first)||score(a)-score(b)||a.count-b.count||a.id-b.id)
 }
 $: ordered=restored||job==='run'?games:rank(games,sort,pin,results)
 $: selected=ordered.filter(g=>g.count>0&&!excluded.has(g.id))
 $: visible=ordered.filter(g=>(filter==='all'||g.installed===(filter==='installed'))&&(g.name+' '+g.id).toLowerCase().includes(query.trim().toLowerCase()))
 $: total=selected.reduce((sum,g)=>sum+g.count,0)
 $: current=games.find(g=>g.id===active)
 $: demo=session==='demo'
 $: canRecover=demo||session==='rust'
 $: enabled=demo?saveDemo:session==='rust'&&saveSteam
 function restoreQueue(){
   if(job||!enabled||!offer.length)return
   const byId=new Map(games.map(g=>[g.id,g]))
   const pending=offer.map(id=>byId.get(id)).filter(g=>g&&g.count>0)
   if(!pending.length){log(t.recoveryFailed,true);return}
   games=pending
   filter='all';query='';limit=100;excluded=new Set();pin=null
   offer=[];restored=true;view='queue'
   log(t.review)
 }
 async function discard(disable){
   if(job||!canRecover)return
   job='discard'
   try{
     await invoke('execute',{action:'discard',minutes,session,events:new Channel(),token:'',remember:false,selection:[[],pause],recovery:'save'})
     if(disable){if(demo)saveDemo=false;else saveSteam=false}
     offer=[];restored=false
     log(t.cleared)
   }catch{log(t.recoveryFailed,true)}
   finally{job=''}
 }
 function toggleRecovery(e){
   if(enabled){
     e.currentTarget.checked=true
     void discard(true)
   }else if(demo)saveDemo=true
   else saveSteam=true
 }
 function log(message,warn=false){
   history=[{time:new Date().toLocaleTimeString(language),message,warn},...history].slice(0,100)
 }
 function resetSession(){
   offer=[];restored=false
   token='';remember=false;qrReady=false;plan=null;games=[];history=[];query='';filter='all';fault='';active=null;idle=0;drops=0;rate=null;gameRate=null;results={};pin=null;excluded=new Set();view='queue';limit=100
   invoke('clear_memory').catch(()=>log(t.failed,true))
 }
 function toggle(id){
   if(excluded.has(id))excluded.delete(id)
   else excluded.add(id)
   excluded=new Set(excluded)
 }
 function update(e){
   if(e.type==='recovery'&&job==='preview'&&enabled){offer=e.ids;return}
   if(e.type==='recovery_unavailable'){log(t.recoveryFailed,true);return}
   if(e.type==='qr_ready'){qrReady=true;log(t.scan);return}
   if(e.type==='plan'){
     plan=e;games=e.games
     log(t.games+' · '+games.length+' / '+t.hidden+' · '+e.private)
     if(e.unknown)log(t.unknown+' · '+e.unknown,true)
     if(e.running==null)log(t.active+' · ?',true)
   }
   if(e.type==='error'){fault=t[e.code]||t.failed;log(fault,true)}
   if(e.type==='retry')log(t.retry+' · '+e.seconds+' s',true)
   if(e.type==='paused'){paused=true;log(t.pause,true)}
   if(e.type==='resumed'){paused=false;log(t.playing)}
   if(e.type==='diagnosis'){log('AppID '+e.id+' · '+(e.count??t.unknown),e.count==null);return}
   if(e.type==='transition'){active=null;log(t.wait)}
   if(!e.id)return
   const game=games.find(g=>g.id===e.id)
   if(!game)return
   if(e.type==='mismatch')log(t.mismatch+' · '+game.name+' · '+e.expected+' → '+e.count,true)
   if(e.type==='started'){
     active=e.id;idle=0;gameRate=null;game.status='playing';skipping=false
     log(t.playing+' · '+game.name)
   }
   if(e.type==='reading'){
     idle=e.idle;drops=e.drops;rate=e.rate;gameRate=e.gameRate
     results[e.id]={rate:e.gameRate,earned:e.earned??0,name:game.name,stalled:false}
     log(game.name+' · '+game.count+' → '+e.count+' · '+idle+' s '+t.idle)
     if(!e.count)game.status='done'
   }
   if(e.count!=null)game.count=e.count
   if(e.type==='stalled'){
     game.status='stalled';results[e.id]={...results[e.id],stalled:true};log(game.name+' · '+t.stalled+' · '+idle+' s',true)
   }
   if(e.type==='skip'){
     game.status=reasons[e.reason]||'skipped'
     if(e.reason==='private'){games=games.filter(g=>g.id!==e.id);delete results[e.id];results={...results}}
     active=null;log(t[game.status]+' · '+(e.reason==='private'?'':game.name),true)
   }
   games=[...games]
 }
 async function run(action){
   if(job||unavailable)return
   const selection=[selected.map(g=>g.id),pause]
   const recovery=enabled&&action!=='diagnose'?(restored&&action==='run'?'resume':'save'):null
   offer=[];restored=false
   job=action;fault='';stopping=false;active=null;view='queue';paused=false
   if(action==='run'){drops=0;rate=null;gameRate=null;games=selected;excluded=new Set()}
   log(demo?t.demoHint:t.loading)
   const events=new Channel()
   events.onmessage=update
   try{
     const pending=invoke('execute',{action,minutes,events,session,token,remember,selection,recovery})
     token=''
     await pending
     if((session==='new'||session==='qr')&&!stopping){session=remember?'rust':'memory';remember=false}
     if(stopping&&(session==='new'||session==='qr')){plan=null;games=[]}
     if(stopping)offer=[]
     log(stopping?t.stopped:t.done)
   }catch(error){
     offer=[]
     if(session==='qr'||session==='new'){games=[];plan=null}
     if(stopping)log(t.cancel)
     else if(!fault){fault=language==='fr'&&typeof error==='string'?error:t.failed;log(fault,true)}
   }finally{
     games=games.map(g=>g.status==='playing'?{...g,status:'stopped'}:g)
     if(action==='run'&&recovery&&(fault||stopping))log(t.recoverHint)
     active=null;job='';stopping=false;qrReady=false;paused=false
   }
 }
 async function stop(){
   stopping=true
   try{await invoke('stop')}catch{stopping=false;log(t.failed,true)}
 }
 async function skip(){
   skipping=true
   try{await invoke('skip',{id:active})}catch{skipping=false;log(t.failed,true)}
 }
 async function confirmQr(){
   qrReady=false
   try{await invoke('confirm_qr');log(t.loading)}catch{qrReady=true;log(t.failed,true)}
 }
</script>

<header>
 <div class="brand"><Layers size={23}/><strong>Idle Master</strong><span>2.0 α</span></div>
 <label style="margin-left:auto">{t.session}
  <select aria-label={t.session} bind:value={session} disabled={!!job} on:change={resetSession}>
    <option value="rust">{t.saved}</option><option value="demo">{t.demo}</option>
    <option value="qr">{t.qr}</option><option value="new">{t.manual}</option>
    {#if session==='memory'}<option value="memory">{t.temp}</option>{/if}
    {#if windows}<option value="desktop">C# 1.12</option>{/if}
  </select>
 </label>
 <select aria-label={t.language} bind:value={language}>{#each Object.entries(languages) as [id,title]}<option value={id}>{title}</option>{/each}</select>
 <button aria-label={t.settings} title={t.settings} class:chosen={view==='settings'} on:click={()=>view=view==='settings'?'queue':'settings'}><Settings size={17}/></button>
</header>
<main>
 <section class="toolbar">
   <h1>{demo?t.demo:t.queue}</h1>
   <div class="controls">
    <select bind:value={minutes} disabled={!!job} aria-label={t.rotation} title={t.rotation}>{#each [3,15,30,60,120,240] as n}<option value={n}>{n<60?n+' min':n/60+' h'}</option>{/each}</select>
    {#if session==='qr'}
     {#if qrReady}<button class="primary" disabled={stopping} on:click={confirmQr}>{t.confirm}</button>
     {:else if !job}<button class="primary" disabled={unavailable} on:click={()=>run('preview')}>{t.open}</button>{/if}
    {:else if !job}
     <button disabled={unavailable||(session==='new'&&!token)} on:click={()=>run('preview')} class:primary={!plan}><RefreshCw size={16}/>{plan?t.refresh:demo?t.demo:t.read}</button>
    {/if}
    {#if job&&job!=='discard'}
     {#if active}<button disabled={stopping||skipping} on:click={skip}><SkipForward size={15}/>{t.skip}</button>{/if}
     <button class="stop" disabled={stopping} on:click={stop}><Square size={15}/>{t.stop}</button>
    {:else if plan&&!job}
     <button class="primary" disabled={unavailable||!!fault||!selected.length} on:click={()=>run('run')}><Play size={16}/>{restored?t.resume:demo?t.runDemo:t.start}</button>
    {/if}
   </div>
 </section>
 {#if session==='qr'||session==='new'}
   <section class="signin" class:qr={session==='qr'}>
     {#if session==='new'}<label>steamLoginSecure<input aria-label="steamLoginSecure" type="password" maxlength="16384" autocomplete="off" spellcheck="false" disabled={!!job} bind:value={token}/></label>{/if}
     <label><input type="checkbox" disabled={!!job} bind:checked={remember}/>{t.remember}</label>
     <small>{session==='qr'?'Steam Guard · 3 min':t.secret}</small>
   </section>
 {/if}
 <section class="metrics">
   <div><small>{t.cards}</small><b>{num(plan?total:null)}</b></div>
   <div><small>{t.games}</small><b>{num(plan?selected.length:null)}</b></div>
   <div><small>{t.drops}</small><b>{num(drops)}</b></div>
   <div><small>{t.rate}</small><b>{num(rate)} <em>{t.unit}</em></b></div>
 </section>
 {#if missing.length}
  <section class="fileWarning" role="alert"><span>{t.incomplete} {missing.join(', ')}</span><button disabled={checking||!!job} on:click={()=>checkFiles(true)}>{t.files}</button></section>
 {:else if current}
  <section class="now"><strong>{current.name}</strong> · {current.count} · {num(gameRate)} {t.unit} · {idle} s {t.idle}<progress max={minutes*60} value={idle}></progress></section>
 {:else if restored&&!job}
  <small role="status">{t.review}</small>
 {:else if paused||fault||job||demo}
  <small role="status">{fault||(paused?t.pause:demo?t.demoHint:qrReady?t.qrHint:t.loading)}</small>
 {/if}
 <div class="split">
  <section class="panel">
   <div class="head">
    <button class:chosen={view==='queue'} on:click={()=>view='queue'} aria-label={t.queue} title={t.queue}><ListOrdered size={18}/></button>
    <button class:chosen={view==='stats'} on:click={()=>view='stats'} aria-label={t.stats} title={t.stats}><ChartColumn size={18}/></button>
    {#if view==='queue'}
     <select aria-label={t.installed} bind:value={filter} on:change={()=>limit=100}><option value="all">{t.all}</option><option value="installed">{t.installed}</option><option value="absent">{t.absent}</option></select>
     <label class="search"><Search size={16}/><input type="search" aria-label={t.search} placeholder={t.search} bind:value={query} on:input={()=>limit=100}/></label>
    {:else}<h2>{t[view]}</h2>{/if}
   </div>
   {#if view==='queue'&&plan&&!job&&!restored}
    <div class="tools">
     {#if enabled&&offer.length&&!fault}<button class="primary" on:click={restoreQueue}>{t.offer} · {offer.length}</button>{/if}
     <select aria-label={t.sort} title={t.sort} bind:value={sort} on:change={()=>pin=null}>{#each ['few','most','smart'] as mode}<option value={mode}>{t[mode]}</option>{/each}</select>
     {#if filter!=='all'||query}<button disabled={!visible.length} on:click={()=>{const ids=new Set(visible.map(g=>g.id));excluded=new Set(games.filter(g=>!ids.has(g.id)).map(g=>g.id))}}>{t.select}</button>{/if}
     {#if excluded.size}<button on:click={()=>excluded=new Set()}>{t.reset}</button>{/if}
    </div>
   {/if}
   <div class="scroll">
    {#if view==='settings'}
     <div class="facts">
      <label>{t.rotation}<select bind:value={minutes} disabled={!!job}>{#each [3,15,30,60,120,240] as n}<option value={n}>{n} min</option>{/each}</select></label>
      <label><input type="checkbox" disabled={!!job} bind:checked={pause}/>{t.pause}</label>
      {#if canRecover}
       <label><input type="checkbox" disabled={!!job} checked={enabled} on:change={toggleRecovery}/>{t.checkpoint}</label>
       <small>{demo?t.checkpointDemo:t.checkpointInfo}</small>
       {#if enabled}
        <button disabled={!!job} on:click={()=>discard(false)}>{t.discard}</button>
       {/if}
      {/if}
      <button on:click={()=>history=[]}>{t.clear}</button>
      {#if !missing.length}<button disabled={checking||!!job} on:click={()=>checkFiles(true)}>{t.files}</button>{/if}
      <small>Idle Master · 2.0.0-alpha.2</small>
     </div>
    {:else if view==='stats'}
     <div class="facts">{t.eta} · {rate>0&&drops>=3?num(total/rate)+' h':'—'}</div>
     <table><thead><tr><th></th><th>{t.game}</th><th>{t.drops}</th><th>{t.unit}</th></tr></thead>
      <tbody>{#each Object.values(results) as r}<tr><td>{r.stalled?'!':'·'}</td><td>{r.name}</td><td>{r.earned}</td><td>{num(r.rate)}</td></tr>{:else}<tr><td colspan="4">{t.empty}</td></tr>{/each}</tbody>
     </table>
    {:else if visible.length}
     <table><thead><tr><th>#</th><th>{t.game}</th><th>{t.state}</th><th>◇</th></tr></thead>
      <tbody>{#each visible.slice(0,limit) as g (g.id)}
       <tr class:live={active===g.id} class:muted={excluded.has(g.id)}>
        <td>{#if !job&&!restored}<button class="mini" aria-label={(excluded.has(g.id)?t.restore:t.exclude)+' '+g.name} title={excluded.has(g.id)?t.restore:t.exclude} on:click={()=>toggle(g.id)}>{excluded.has(g.id)?'+':'−'}</button>{:else}{ordered.indexOf(g)+1}{/if}</td>
        <td>{g.name||'—'}<small>AppID {g.id} · {g.installed==null?'?':g.installed?t.installed:t.absent}</small></td>
        <td>{#if !job&&!restored&&!excluded.has(g.id)}<button class="mini" class:chosen={pin===g.id} title={t.first} aria-label={t.first+' '+g.name} on:click={()=>pin=pin===g.id?null:g.id}><ArrowUpToLine size={14}/></button>{/if}{excluded.has(g.id)?t.skipped:t[g.status||'pending']}</td><td>{g.count}</td>
       </tr>
      {/each}</tbody>
     </table>
     {#if limit<visible.length}<button on:click={()=>limit+=100}>{t.more}</button>{/if}
    {:else}
     <div class="empty"><Layers size={38}/>
      {#if session==='qr'}<h3>{qrReady?t.scan:t.qr}</h3><p>{t.qrHint}</p>
      {:else}<h3>{job?t.loading:plan?t.empty:t.prepare}</h3><p>{plan?'':demo?t.demoHint:t.hint}</p>{/if}
     </div>
    {/if}
   </div>
  </section>
  <aside class="panel">
   <div class="head"><h2><Activity/>{t.diag}</h2><button class="mini" title={t.clear} aria-label={t.clear} on:click={()=>history=[]}><Trash2 size={15}/></button></div>
   <div class="facts">
    <div>{t.active}<strong>{num(plan?.running)}</strong></div>
    <div>{t.hidden}<strong>{num(plan?.private)}</strong></div>
    <div>{t.unknown}<strong>{num(plan?.unknown)}</strong></div>
    {#if !demo}<button disabled={unavailable||!!job||!plan?.unknown} on:click={()=>run('diagnose')}>{t.check}</button>{/if}
   </div>
   <div class="scroll feed" role="log">
    {#each history as h}
     <div class:warning={h.warn}>{#if h.warn}<CircleAlert size={16}/>{:else}<CircleCheck size={16}/>{/if}<div><small>{h.time}</small>{h.message}</div></div>
    {:else}<p>{t.pending}</p>{/each}
   </div>
  </aside>
 </div>
 <footer>{t.rotation} · {minutes} min {t.idle}</footer>
</main>
