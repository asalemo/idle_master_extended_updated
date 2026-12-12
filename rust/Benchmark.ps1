param([Parameter(Mandatory)][string]$CSharpDirectory)
$ErrorActionPreference='Stop'
Set-Location $PSScriptRoot
$cs=(Resolve-Path "$CSharpDirectory/IdleMasterExtended.exe").Path
$hap=(Resolve-Path "$CSharpDirectory/HtmlAgilityPack.dll").Path
Copy-Item $hap target -Force
& "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /optimize+ /out:target\Bench.exe "/r:$hap" Bench.cs
if($LASTEXITCODE){throw 'Compile error'}
function Measure-Parser($name){
 $start=New-Object Diagnostics.ProcessStartInfo
 $start.UseShellExecute=$false
 $start.CreateNoWindow=$true
 $start.RedirectStandardInput=$true
 $start.RedirectStandardOutput=$true
 $start.RedirectStandardError=$true
 if($name -eq 'Rust'){$start.FileName=(Resolve-Path target/release/idle-master-cli.exe).Path;$start.Arguments='__bench'}
 else{$start.FileName=(Resolve-Path target/Bench.exe).Path;$start.Arguments='"'+$cs+'"'}
 $timer=[Diagnostics.Stopwatch]::StartNew()
 $p=[Diagnostics.Process]::Start($start)
 try{
 $ready=$p.StandardOutput.ReadLineAsync()
 if(!$ready.Wait(12000) -or $ready.Result -ne 'READY'){throw 'Parser unavailable'}
 $ms=$timer.Elapsed.TotalMilliseconds
 $samples=@()
 $initial=$p.TotalProcessorTime.TotalSeconds
 $timer.Restart()
 $p.StandardInput.WriteLine('go')
 while(!$p.WaitForExit(20)){
 if($timer.Elapsed.TotalSeconds -gt 40){throw 'Timeout'}
 $p.Refresh()
 if(!$p.HasExited){$samples+=[pscustomobject]@{ws=$p.WorkingSet64/1MB;priv=$p.PrivateMemorySize64/1MB}}
 }
 $elapsed=$timer.Elapsed.TotalSeconds
 if($p.ExitCode -ne 0 -or $p.StandardOutput.ReadLine() -ne '400000'){throw 'Checksum failed'}
 $cpu=$p.TotalProcessorTime.TotalSeconds-$initial
 $ws=$samples|Measure-Object ws -Average -Maximum
 $priv=$samples|Measure-Object priv -Average -Maximum
 [pscustomobject]@{engine=$name;readyMs=[math]::Round($ms);duration=$elapsed;cpu=$cpu;percent=100*$cpu/$elapsed/[Environment]::ProcessorCount;n=$samples.Count;ws=$ws.Average;peak=$ws.Maximum;privateMiB=$priv.Average;peakPrivate=$priv.Maximum}
 }finally{if(!$p.HasExited){$p.Kill()};$p.Dispose()}
}
'Rust','CSharp','CSharp','Rust','Rust','CSharp' | ForEach-Object {Measure-Parser $_} | ConvertTo-Csv -NoTypeInformation
