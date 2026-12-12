import { spawn } from 'node:child_process'
import { createInterface } from 'node:readline'
import assert from 'node:assert/strict'
import { once } from 'node:events'
const binary=process.argv[2]
assert.ok(binary)
for(const mode of ['skip','stop','invalid']){
 const child=spawn(binary,['__desktop','run','3','demo'],{windowsHide:true,timeout:12000})
 const done=once(child,'exit')
 const starts=[]
 let skipped=false
 child.stdin.write(JSON.stringify([mode==='invalid'?[]:[103,101,104,999],true])+'\n')
 try{
 for await(const line of createInterface({input:child.stdout})){
 if(!line.startsWith('{'))continue
 const e=JSON.parse(line)
 if(e.type==='plan')assert.deepEqual(e.games.map(g=>g.id),[103,101])
 if(e.type==='skip'&&e.id===103&&e.reason==='manual')skipped=true
 if(e.type==='started'){
 starts.push(e.id)
 if(mode==='skip'&&starts.length===1)child.stdin.write('skip 103\n')
 else child.stdin.end()
 }
 }
 const [code]=await done
 assert.equal(code,mode==='invalid'?1:0)
 assert.deepEqual(starts,mode==='invalid'?[]:mode==='stop'?[103]:[103,101])
 assert.equal(skipped,mode==='skip')
 } finally{if(child.exitCode===null)child.kill()}
}
console.log('Offline engine IPC passed')
