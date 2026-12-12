import {execFileSync} from 'node:child_process'
import {copyFileSync,mkdirSync} from 'node:fs'
import {fileURLToPath} from 'node:url'
import {join,dirname} from 'node:path'

const root=dirname(fileURLToPath(import.meta.url))
const desktop=join(root,'desktop')
const library={win32:'steam_api64.dll',linux:'libsteam_api.so',darwin:'libsteam_api.dylib'}[process.platform]
if(!library)throw new Error('Unsupported operating system')
const suffix=process.platform==='win32'?'.exe':''
const release=process.argv.includes('--release')
const output=join(root,'target',release?'alpha':'native')
mkdirSync(output,{recursive:true})
function run(command,args,cwd=root){
  execFileSync(command,args,{cwd,stdio:'inherit',windowsHide:true})
}
function compile(cwd,name){
  const messages=execFileSync('cargo',['build','--locked',...(release?['--release']:[]),'--message-format=json-render-diagnostics'],{
    cwd,encoding:'utf8',stdio:['ignore','pipe','inherit'],maxBuffer:32*1024*1024,windowsHide:true
  }).trim().split(/\r?\n/).map(line=>JSON.parse(line))
  const exe=messages.find(m=>m.executable && m.target.name===name)?.executable
  if(!exe)throw new Error('Missing binary '+name)
  copyFileSync(exe,join(output,name+suffix))
  return messages
}
const cli=compile(root,'idle-master-cli')
const native=cli.find(m=>m.reason==='build-script-executed' && m.package_id.includes('steamworks-sys'))
copyFileSync(join(native.out_dir,library),join(output,library))
run(join(output,'idle-master-cli'+suffix),['--help'],output)
for (const script of ['test-engine.mjs','test-recovery.mjs'])run(process.execPath,[script,join(output,'idle-master-cli'+suffix)])
for(const args of [...(process.argv.includes('--installed')?[]:[['ci','--no-fund','--no-audit']]),['run','check'],['run','build']]){
  if(process.platform==='win32')run('cmd.exe',['/d','/c','npm',...args],desktop)
  else run('npm',args,desktop)
}
compile(join(desktop,'src-tauri'),'idle-master-desktop')
if(release){
  const files=['idle-master-cli'+suffix,'idle-master-desktop'+suffix,library,'README.md','LICENSE','ALPHA.md','BENCHMARK.md']
  for(const name of files.slice(3))copyFileSync(join(root,name==='LICENSE'?'..':'.',name),join(output,name))
  const archive='../IdleMaster-2.0.0-alpha.2-'+process.platform+'-'+process.arch
  if(process.platform==='win32'){
    run('powershell.exe',['-NoProfile','-NonInteractive','-Command',`Compress-Archive -LiteralPath ${files.join(',')} -DestinationPath ${archive}.zip -Force`],output)
  }else run('tar',['-czf',archive+'.tar.gz',...files],output)
}
console.log('Native build:',output)
