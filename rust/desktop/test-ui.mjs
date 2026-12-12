import { chromium } from 'playwright-core'
import { preview } from 'vite'
import assert from 'node:assert/strict'
import { existsSync } from 'node:fs'

const browser=await chromium.launch({headless:true,channel:process.env.BROWSER_CHANNEL || 'msedge'})
const server=await preview({preview:{host:'127.0.0.1',port:0}})
try {
  const page=await browser.newPage({locale:'fr-FR'})
  const errors=[]
  page.on('pageerror',e=>errors.push(e.message))
  page.setDefaultTimeout(5000)
  await page.addInitScript(()=>{
    let finish, approve
    window.__TAURI_INTERNALS__={
      transformCallback:()=>1,unregisterCallback:()=>{},
      invoke:async (cmd,args)=>{
        if(cmd==='check_files')return window.missing||[]
        if(cmd==='skip'){window.skipped=args.id;return}
        if(cmd==='stop'){finish(false);return}
        if(cmd==='confirm_qr'){approve(true);return}
        if(cmd==='clear_memory')return
        window.lastRecovery=args.recovery
        if(args.action==='discard'){window.discardSource=args.session;return}
        window.lastSource=args.session
        window.selection=args.selection;window.saved=args.remember
        window.hasToken=!!args.token
        const send=e=>args.events.onmessage(e)
        if(args.session==='qr'){
          if(args.token || args.action!=='preview')throw new Error('Bad QR request')
          send({type:'qr_ready'})
          if(!await new Promise(resolve=>{approve=finish=resolve})) throw new Error('Annulée')
        }
        if(args.action==='diagnose')send({type:'diagnosis',id:9876,detail:'missing',count:null})
        send({type:'plan',games:['Solar Drift','Skyline Valley','Paper Trails','Starlight Express','The Silent Islands','Northwind','Sunken Pier','Last Stop'].map((name,i)=>({id:3200+i,name,installed:i===7?null:i%2===0,count:2+i})),unknown:1,private:4,excluded:1,running:2})
        if(args.action==='preview'&&args.recovery==='save')send({type:'recovery',ids:[3204,3200]})
        if(args.action==='run'){
          send({type:'started',id:args.selection[0][0],count:2})
          send({type:'reading',id:args.selection[0][0],count:1,rate:2,gameRate:2,drops:1,idle:60})
          await new Promise(resolve=>finish=resolve)
        }
      }
    }
  })
  await page.goto(server.resolvedUrls.local[0])
  const click=name=>page.getByRole('button',{name}).click()
  await click('Lire les badges')
  await page.getByText('Solar Drift',{exact:false}).first().waitFor()
  assert.equal(await page.evaluate(()=>window.lastSource),'rust')
  await page.getByLabel('Session Steam').selectOption('new')
  assert.ok(await page.getByRole('button',{name:'Lire les badges'}).isDisabled())
  await page.getByLabel('steamLoginSecure').fill('synthetic')
  assert.equal(await page.locator('tbody tr').count(),0)
  assert.equal(await page.getByRole('button',{name:'Démarrer'}).count(),0)
  await click('Lire les badges')
  await page.getByText('Solar Drift',{exact:false}).first().waitFor()
  assert.equal(await page.getByLabel('Session Steam').inputValue(),'memory')
  assert.deepEqual(await page.evaluate(()=>[window.lastSource,window.saved,window.hasToken]),['new',false,true])
  await page.getByRole('searchbox').fill('3201')
  assert.equal(await page.locator('tbody tr').count(),1)
  await page.getByRole('searchbox').fill('')
  await click('Vérifier les compteurs')
  await page.getByText(/9876/).waitFor()
  assert.deepEqual(await page.evaluate(()=>[window.lastSource,window.hasToken]),['memory',false])
  await page.getByLabel('Délai de rotation').selectOption({label:'3 min'})
  await click('Démarrer')
  await page.locator('tr.live').waitFor()
  assert.equal(await page.locator('tr.live td:last-child').textContent(),'1')
  for(const [width,height] of [[1150,770],[780,550]]){
    await page.setViewportSize({width,height})
    assert.ok(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth))
    if(existsSync('../target'))await page.screenshot({path:'../target/ui-'+width+'.png'})
  }
  await click('Sauter')
  assert.equal(await page.evaluate(()=>window.skipped),3200)
  await click('Arrêter')
  await page.getByRole('log').getByText('Arrêt demandé').waitFor()
  await page.getByLabel('Session Steam').selectOption('new')
  await page.getByLabel('steamLoginSecure').fill('synthetic')
  await page.getByRole('checkbox').check()
  await click('Lire les badges')
  await page.getByText('Solar Drift',{exact:false}).first().waitFor()
  assert.equal(await page.getByLabel('Session Steam').inputValue(),'rust')
  assert.equal(await page.evaluate(()=>window.saved),true)
  const source=page.getByLabel('Session Steam')
  await source.selectOption('qr')
  assert.equal(await page.getByRole('checkbox').isChecked(),false)
  await click('Ouvrir Steam')
  await page.getByRole('heading',{name:'Validez sur votre téléphone'}).waitFor()
  if(existsSync('../target'))await page.screenshot({path:'../target/ui-qr.png'})
  await click('Arrêter')
  await page.getByText('Connexion annulée').waitFor()
  assert.equal(await page.locator('tbody tr').count(),0)
  for(const remember of [false,true]){
    await source.selectOption('qr')
    if(remember)await page.getByRole('checkbox').check()
    await click('Ouvrir Steam')
    await click('Utiliser cette connexion')
    await page.getByText('Solar Drift',{exact:false}).first().waitFor()
    assert.equal(await source.inputValue(),remember?'rust':'memory')
    assert.deepEqual(await page.evaluate(()=>[window.lastSource,window.saved,window.hasToken]),['qr',remember,false])
  }
  await source.selectOption('demo')
  await click('Simulation hors ligne')
  await page.getByLabel('Installés',{exact:true}).selectOption('absent')
  assert.equal(await page.locator('tbody tr').count(),3)
  await click('Sélectionner les résultats')
  await click('Placer en tête Northwind')
  await click('Simuler')
  await page.locator('tr.live').waitFor()
  assert.match(await page.locator('tr.live').textContent(),/Northwind/)
  assert.deepEqual(await page.evaluate(()=>window.selection),[[3205,3201,3203],true])
  await click('Arrêter')
  await click('Statistiques')
  await page.getByText(/Estimation indicative/).waitFor()
  await click('Réglages')
  await page.getByLabel('Suspendre si un autre jeu est détecté').uncheck()
  const resumeSetting=page.getByLabel('Conserver la file en cas d’interruption')
  assert.equal(await resumeSetting.isChecked(),false)
  await resumeSetting.check()
  await page.reload()
  await click('Lire les badges')
  await page.getByText('Solar Drift',{exact:false}).first().waitFor()
  assert.equal(await page.evaluate(()=>window.lastRecovery),null)
  await source.selectOption('demo')
  await click('Simulation hors ligne')
  await click('Restaurer la file')
  assert.equal(await page.locator('tbody tr').count(),2)
  assert.match(await page.locator('tbody tr').first().textContent(),/The Silent Islands/)
  assert.equal(await page.locator('tr.live').count(),0)
  await click('Reprendre')
  await page.locator('tr.live').waitFor()
  assert.deepEqual(await page.evaluate(()=>[window.lastRecovery,window.selection]),['resume',[[3204,3200],false]])
  await click('Arrêter')
  await page.getByRole('log').getByText(/Actualisez pour/).waitFor()
  await click('Réglages')
  await click('Effacer la file sauvegardée')
  await page.getByRole('log').getByText(/File sauvegardée effacée/).waitFor()
  assert.equal(await page.evaluate(()=>window.discardSource),'demo')
  await resumeSetting.uncheck()
  await page.waitForFunction(()=>JSON.parse(localStorage.preferences).saveDemo===false)
  for(const lang of ['en','de','it','pt','es','fr']){
    await page.locator('header>select').selectOption(lang)
    assert.equal(await page.locator('html').getAttribute('lang'),lang)
    assert.ok(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth))
  }
  assert.deepEqual(await page.evaluate(()=>Object.keys(JSON.parse(localStorage.preferences)).sort()),['language','minutes','pause','saveDemo','saveSteam','sort'])
  await page.evaluate(()=>window.missing=['steam_api64.dll'])
  await click('Vérifier les fichiers')
  await page.getByRole('alert').getByText(/steam_api64.dll/).waitFor()
  assert.ok(await page.getByRole('button',{name:'Actualiser'}).isDisabled())
  await page.evaluate(()=>window.missing=[])
  await click('Vérifier les fichiers')
  await page.getByRole('alert').waitFor({state:'hidden'})
  assert.ok(await page.getByRole('button',{name:'Actualiser'}).isEnabled())
  assert.deepEqual(errors,[])
  console.log('Offline dashboard interactions passed')
}finally{
  await browser.close()
  await server.close()
}
