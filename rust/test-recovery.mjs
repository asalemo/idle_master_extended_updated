import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { mkdtempSync, rmdirSync, readdirSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { createInterface } from 'node:readline'
import assert from 'node:assert/strict'

// Use only the synthetic account and an isolated home, including on Windows.
const binary=process.argv[2]
assert.ok(binary)
const home=mkdtempSync(join(tmpdir(),'idle-recovery-'))
async function session(action, ids, mode='normal', enabled=true){
  const child=spawn(binary,['__desktop',action,'3','demo',...(enabled?[['resume','invalid'].includes(mode)?'--resume':'--recovery']:[])],{
    windowsHide:true,timeout:14000,env:{...process.env,HOME:home,USERPROFILE:home}
  })
  const exit=once(child,'exit')
  const events=[]
  if(ids)child.stdin.write(JSON.stringify([ids,true])+'\n')
  try {
    for await(const line of createInterface({input:child.stdout})){
      if(!line.startsWith('{'))continue
      const e=JSON.parse(line)
      events.push(e)
      if(e.type==='started'){
        if(mode==='crash'){
          if(e.id===103)child.stdin.write('skip 103\n')
          else {assert.equal(e.id,101);child.kill()}
        }
        if(mode==='stop')child.stdin.end()
      }
    }
    const [code]=await exit
    if(mode==='crash')assert.deepEqual(events.filter(e=>e.type==='started').map(e=>e.id),[103,101])
    else if(mode==='invalid'){
      assert.equal(code,1)
      assert.ok(!events.some(e=>e.type==='started'))
    }else assert.equal(code,0)
    if(action==='preview')assert.ok(!events.some(e=>e.type==='started'))
    return events.find(e=>e.type==='recovery')?.ids
  }finally{if(child.exitCode===null&&child.signalCode===null)child.kill()}
}
try{
  await session('run',[101],'stop',false)
  assert.deepEqual(readdirSync(home),[])
  await session('run',[103,104,101,102,105,999],'crash')
  assert.equal(await session('preview',null,'normal',false),undefined)
  assert.deepEqual(await session('preview'),[101,102])
  await session('run',[102,101],'invalid')
  await session('run',[101,102],'stop')
  assert.deepEqual(await session('preview'),[101,102])
  await session('discard')
  assert.equal(await session('preview'),undefined)
  await session('run',[102],'stop')
  await session('run',[102],'resume')
  assert.equal(await session('preview'),undefined)
  assert.deepEqual(readdirSync(home),[])
  console.log('Offline recovery passed: opt-out, abrupt exit, stop, discard, completion')
}finally{
  if(readdirSync(home).length===0)rmdirSync(home)
}
