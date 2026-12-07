param([Parameter(Mandatory=$true)][string]$BuildDirectory)
$ErrorActionPreference = 'Stop'
$bin = (Resolve-Path $BuildDirectory).Path
[void][Reflection.Assembly]::LoadFrom((Join-Path $bin 'HtmlAgilityPack.dll'))
$app = [Reflection.Assembly]::LoadFrom((Join-Path $bin 'IdleMasterExtended.exe'))
$badgeType = $app.GetType('IdleMasterExtended.Badge')
$parse = $badgeType.GetMethod('ReadRemainingCards', [Reflection.BindingFlags]'NonPublic,Static')
$cases = @(
    @('<div><span class="progress_info_bold">4 card drops remaining</span></div>', '4'),
    @('<span class="progress_info_bold extra">1 card drop remaining</span>', '1'),
    @('<span class="progress_info_bold">No card drops remaining</span>', '0'),
    @('<div class="badge_title_stats_playtime">120 hrs</div>', ''),
    @('<form action="/login"><input type="password"></form>', ''),
    @('<span class="progress_info_bold">HTTP 503</span>', ''),
    @('<span class="progress_info_bold">4 card drops', '')
)
foreach ($case in $cases) {
    $document = New-Object HtmlAgilityPack.HtmlDocument
    $document.LoadHtml($case[0])
    if ([string]$parse.Invoke($null,@($document.DocumentNode)) -cne $case[1]) { throw "Unexpected count for $($case[0])" }
}
$flags = [Reflection.BindingFlags]'Instance,NonPublic'
$type = $app.GetType('IdleMasterExtended.Statistics')
$stats = [Activator]::CreateInstance($type)
$observe = $type.GetMethod('Observe',$flags)
foreach ($reading in @(@(1,4),@(2,3),@(1,3),@(1,3),@(2,0),@(2,0))) {
    [void]$observe.Invoke($stats,$reading)
}
if ($stats.getSessionCardIdled() -ne 4 -or $type.GetProperty('Completed',$flags).GetValue($stats) -ne 1) { throw 'Incorrect per-game accounting' }
# Deterministic latency model: 291 eligible games, 30 per page, 200 ms per sequential response.
$choose = $app.GetType('IdleMasterExtended.frmMain').GetMethod('EarlyCandidate',[Reflection.BindingFlags]'Static,NonPublic')
$games = [Activator]::CreateInstance([System.Collections.Generic.List`1].MakeGenericType($badgeType))
$first = 0
for ($i=1; $i -le 291; $i++) {
    $games.Add([Activator]::CreateInstance($badgeType,@([string]$i,"Game $i",'4','3')))
    if ($i % 30 -eq 0 -and !$first -and $choose.Invoke($null,@($games,'default',$true,$false))) { $first = $i / 30 }
}
if ($first -ne 1 -or $choose.Invoke($null,@($games,'mostcards',$true,$false))) { throw 'Unsafe or late startup choice' }
$total = [int][Math]::Ceiling(291/30)
"PASS: $($cases.Count) page fixtures and per-game accounting. Simulated first selection: $($total*200) ms before, $($first*200) ms after. Full scan: $total requests in both cases."

$privacyParser = $app.GetType('IdleMasterExtended.CookieClient').GetMethod('ParsePrivateList',[Reflection.BindingFlags]'NonPublic,Static')
$private = $privacyParser.Invoke($null, @( '{"response":{"private_apps":{"appids":[397270,397270]}}}' ))
if ($private.Count -ne 1 -or !$private.Contains(397270)) { throw 'Private game missing from Steam list' }
foreach ($json in @('{"response":{}}','{"response":{"private_apps":{"appids":["bad"]}}}')) {
    if ($null -ne $privacyParser.Invoke($null,@($json))) { throw 'Unknown privacy treated as a known list' }
}
$empty = $privacyParser.Invoke($null,@('{"response":{"private_apps":{}}}'))
if ($null -eq $empty -or $empty.Count -ne 0) { throw 'Valid empty private list rejected' }
$formType = $app.GetType('IdleMasterExtended.frmMain')
$form = [Runtime.Serialization.FormatterServices]::GetUninitializedObject($formType)
$badges = [Activator]::CreateInstance([System.Collections.Generic.List`1].MakeGenericType($badgeType))
foreach ($id in '397270','370460') { $badges.Add([Activator]::CreateInstance($badgeType,@($id,"Game $id",'4','3'))) }
$form.AllBadges = $badges
if (@($form.CanIdleBadges).Count -ne 0) { throw 'Game eligible before Steam privacy is known' }
$formType.GetField('privateGames',$flags).SetValue($form,$private)
$formType.GetField('privacyVerified',$flags).SetValue($form,$true)
if ((@($form.CanIdleBadges).Count -ne 1) -or (@($form.CanIdleBadges)[0].AppId -ne 370460)) { throw 'Private game entered queue' }
$formType.GetField('privacyVerified',$flags).SetValue($form,$false)
$formType.GetField('continueWithoutPrivacy',$flags).SetValue($form,$true)
if ((@($form.CanIdleBadges).Count -ne 1) -or (@($form.CanIdleBadges)[0].AppId -ne 370460)) { throw 'Opt-in lost known private exclusions' }
'PASS: private, public, duplicate, empty and unavailable privacy list fixtures'

$token = $app.GetType('IdleMasterExtended.CookieClient').GetMethod('GetCommunityWebToken',[Reflection.BindingFlags]'NonPublic,Static')
$account = '76561198000000000'
if ($token.Invoke($null,@($account,($account + '%7C%7Ca.b.c'))) -ne 'a.b.c') { throw 'Steam Community token rejected' }
if ($null -ne $token.Invoke($null,@($account,'76561198000000001||a.b.c'))) { throw 'Token for another account accepted' }
if ($null -ne $token.Invoke($null,@($account,($account + '||invalid')))) { throw 'Malformed web token accepted' }
'PASS: Steam Community token format and account binding'
$stats = [Activator]::CreateInstance($type)
$startGame = $type.GetMethod('StartGame',$flags)
$stopGame = $type.GetMethod('StopGame',$flags)
$failedRead = $type.GetMethod('FailedRead',$flags)
$rank = $formType.GetMethod('RankQueue',[Reflection.BindingFlags]'Static,NonPublic')
$observe.Invoke($stats,@(397270,4))
$observe.Invoke($stats,@(370460,4))
$startGame.Invoke($stats,@(370460,'Second game',[TimeSpan]::FromMinutes(1)))
$observe.Invoke($stats,@(370460,3))
$stopGame.Invoke($stats,@(370460,[TimeSpan]::FromMinutes(5)))
$failedRead.Invoke($stats,@(370460))
$deferred = [Collections.Generic.List[int]]::new()
function First-QueuedApp([bool]$prioritize) {
    $ranked = $rank.Invoke($null,@($badges,$deferred,$stats,$prioritize))
    $ranked[0].AppId
}
if ((First-QueuedApp $true) -ne 370460 -or (First-QueuedApp $false) -ne 397270) {
    throw 'Observed drop should only override the default ordering'
}
$deferred.Add(370460)
if ((First-QueuedApp $true) -ne 397270) { throw 'Deferred game was promoted' }
$deferred.Add(397270)
if ((First-QueuedApp $true) -ne 370460) { throw 'All-deferred queue should retain rotation order' }
$summary = ($type.GetProperty('Games',$flags).GetValue($stats).GetEnumerator() | Where-Object Key -eq 370460).Value
if (!$summary) { throw 'Missing game summary' }
$g = $summary.GetType()
if ($g.GetField('FirstCount',$flags).GetValue($summary) -ne 4 -or
    $g.GetField('LastCount',$flags).GetValue($summary) -ne 3 -or
    $g.GetField('FailedReads',$flags).GetValue($summary) -ne 1 -or
    $g.GetField('ActiveTime',$flags).GetValue($summary).TotalMinutes -ne 4) {
    throw 'Incorrect game summary'
}
'PASS: observed-drop priority, manual ordering, deferrals and game summaries'
$start = [Diagnostics.ProcessStartInfo]::new((Join-Path $bin 'IdleMasterExtended.exe'), '--check-steam invalid')
$start.CreateNoWindow = $true
$start.UseShellExecute = $false
$start.RedirectStandardOutput = $true
$process = [Diagnostics.Process]::Start($start)
try {
    if (!$process.WaitForExit(5000)) { $process.Kill(); throw 'CLI did not exit after invalid input' }
    if ($process.ExitCode -ne 2 -or $process.StandardOutput.ReadToEnd().Trim() -ne 'Usage: --check-steam [AppID]') {
        throw 'CLI did not return the expected usage and exit code'
    }
}
finally { $process.Dispose() }
'PASS: headless console output and invalid AppID exit code'
$ownedParser = $app.GetType('IdleMasterExtended.CookieClient').GetMethod('ParseOwnedGames',[Reflection.BindingFlags]'Static,NonPublic')
$owned = $ownedParser.Invoke($null,@('{"response":{"game_count":3,"games":[{"appid":100},{"appid":200},{"appid":300}]}}'))
if (!$owned.Contains(100) -or $owned.Count -ne 3) { throw 'Incorrect Steam ownership list' }
if ($null -ne $ownedParser.Invoke($null,@('{"response":{"game_count":2,"games":[{"appid":100}]}}'))) { throw 'Incomplete Steam list accepted' }
$filterType = $app.GetType('IdleMasterExtended.QueueFilter')
$filter = $filterType.GetConstructors($flags)[0].Invoke(@($owned,[int[]]@(200)))
$matchesFilter = $filterType.GetMethod('Matches',$flags)
foreach ($case in @(@(100,'2',$true),@(200,'2',$false),@(300,'0',$false),@(101,'2',$false),@(300,'-1',$false))) {
    $candidate = [Activator]::CreateInstance($badgeType,@([string]$case[0],'Fixture',[string]$case[1],'0'))
    if ($matchesFilter.Invoke($filter,@($candidate)) -ne $case[2]) { throw "Incorrect queue match for AppID $($case[0])" }
}
'PASS: queue filter uses confirmed ownership, installation state and positive badge counts'
$index = $app.GetType('IdleMasterExtended.InstalledGames').GetMethod('ReadIndexedApps',[Reflection.BindingFlags]'Static,NonPublic')
$cached = $index.Invoke($null,@('"apps" { "100" "32768" }'))
if ($cached.Count -ne 1 -or $cached[0] -ne 100) { throw 'Offline library app was not excluded' }
if ($null -ne $index.Invoke($null,@('"path" "unknown"'))) { throw 'Missing library index treated as an empty drive' }
'PASS: disconnected library app index is available for conservative exclusions'
$describe = $app.GetType('IdleMasterExtended.CardOverviewRow').GetMethod('Describe',[Reflection.BindingFlags]'Static,NonPublic')
[Threading.Thread]::CurrentThread.CurrentUICulture = [Globalization.CultureInfo]::GetCultureInfo('en-US')
function Get-CardReason($private,$excluded,$active,$progress) {
    $describe.Invoke($null,@($private,$excluded,$active,$progress))
}
if ((Get-CardReason $false $false $false $null) -ne 'Not tried this session' -or
    (Get-CardReason $true $true $false $null) -ne 'Marked private on Steam' -or
    (Get-CardReason $false $true $false $null) -ne 'Excluded by queue settings' -or
    (Get-CardReason $false $false $false $summary) -ne 'Badge read failed') { throw 'Incorrect card overview status' }
$observe.Invoke($stats,@(370460,3))
$type.GetMethod('MarkRotation',$flags).Invoke($stats,@(370460,[TimeSpan]::FromMinutes(120)))
if ((Get-CardReason $false $false $false $summary) -ne 'Count unchanged for 120 min before rotation') {
    throw 'Card overview lost the observed time before rotation'
}
$type.GetMethod('HelperFailed',$flags).Invoke($stats,@(370460))
if ((Get-CardReason $false $false $false $summary) -ne 'Steam helper failed') { throw 'Helper failure not reported' }
'PASS: card overview reports observed reasons and keeps unknown causes separate'
$dictionaryType = [Collections.Generic.Dictionary`2].MakeGenericType([int],$badgeType)
$overview = [Activator]::CreateInstance($dictionaryType)
$overview.Add(400,[Activator]::CreateInstance($badgeType,@('400','Alpha','0','0')))
$overview.Add(644560,[Activator]::CreateInstance($badgeType,@('644560','Beta','5','3')))
$overview.Add(745850,[Activator]::CreateInstance($badgeType,@('745850','Gamma','4','3')))
$activeType = [Collections.Generic.HashSet`1].MakeGenericType($badgeType)
$formType.GetField('overviewBadges',$flags).SetValue($form,$overview)
$formType.GetField('desiredHelpers',$flags).SetValue($form,[Activator]::CreateInstance($activeType))
$formType.GetField('statistics',$flags).SetValue($form,$stats)
[void]$private.Add(644560)
$rows = @($formType.GetMethod('ReadCardOverview',$flags).Invoke($form,@()))
$rowType = $app.GetType('IdleMasterExtended.CardOverviewRow')
if ($rows.Count -ne 2 -or $rowType.GetField('AppId',$flags).GetValue($rows[0]) -ne 644560 -or
    $rowType.GetField('Reason',$flags).GetValue($rows[0]) -ne 'Marked private on Steam' -or
    $rowType.GetField('Count',$flags).GetValue($rows[1]) -ne 4) {
    throw 'Card overview must keep private badge rows visible and omit completed badges'
}
'PASS: overview rows include private games with cards and omit completed games'
$cookieClient = $app.GetType('IdleMasterExtended.CookieClient')
$staticFlags = [Reflection.BindingFlags]'Static,NonPublic'
$expiration = $cookieClient.GetMethod('IsCommunityTokenExpired',$staticFlags)
$auth = $cookieClient.GetMethod('ReadCommunitySessionStatus',$staticFlags)
$payload = [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes('{"exp":1800000000}')).TrimEnd('=')
$tokenFixture = "header.$payload.signature"
if (!$expiration.Invoke($null,@($tokenFixture,[DateTimeOffset]::FromUnixTimeSeconds(1800000000))) -or
    $expiration.Invoke($null,@($tokenFixture,[DateTimeOffset]::FromUnixTimeSeconds(1799999999))) -or
    $expiration.Invoke($null,@('invalid',[DateTimeOffset]::UtcNow))) { throw 'Incorrect expiry classification' }
$expected = '76561198000000000'
if ($auth.Invoke($null,@('{"logged_in":false}',$expected)).ToString() -ne 'Expired' -or
    $auth.Invoke($null,@('{"logged_in":true,"steamid":"76561198000000000"}',$expected)).ToString() -ne 'Connected' -or
    $auth.Invoke($null,@('{"logged_in":true,"steamid":"76561198000000001"}',$expected)).ToString() -ne 'Unavailable') {
    throw 'Incorrect Steam log-in status'
}
'PASS: expired saved sessions are distinguished from unavailable Steam checks'
$canSkip = $formType.GetMethod('CanSkipCurrentGame',$flags)
$defer = $formType.GetMethod('DeferGame',$flags)
$settingsType = $app.GetType('IdleMasterExtended.Properties.Settings')
$currentSettings = $settingsType.GetProperty('Default',[Reflection.BindingFlags]'Static,Public').GetValue($null)
$fastMode = $settingsType.GetProperty('fastMode')
$whitelistMode = $settingsType.GetProperty('IdlingModeWhitelist')
$previousFastMode = $fastMode.GetValue($currentSettings)
$previousWhitelistMode = $whitelistMode.GetValue($currentSettings)
try {
    $fastMode.SetValue($currentSettings,$true)
    $whitelistMode.SetValue($currentSettings,$false)
    $form.IsSteamReady = $true
    $form.CurrentBadge = $badges[0]
    $formType.GetField('privacyVerified',$flags).SetValue($form,$true)
    $formType.GetField('privateGames',$flags).SetValue($form,[Collections.Generic.HashSet[int]]::new())
    $helpers = [Activator]::CreateInstance($activeType)
    [void]$helpers.Add($badges[0])
    $formType.GetField('desiredHelpers',$flags).SetValue($form,$helpers)
    if (!$canSkip.Invoke($form,@())) { throw 'Fast mode must permit skipping a solo game with another eligible game' }
    $deferred = [Collections.Generic.List[int]]::new()
    $formType.GetField('deferredGames',$flags).SetValue($form,$deferred)
    $defer.Invoke($form,@($form.CurrentBadge.AppId))
    if ((First-QueuedApp $true) -ne $badges[1].AppId -or $form.AllBadges.Count -ne 2) {
        throw 'Skipping must defer the current game and leave its badge in the queue'
    }
    [void]$helpers.Add($badges[1])
    if ($canSkip.Invoke($form,@())) { throw 'An ambiguous multi-game selection cannot be skipped' }
    [void]$helpers.Remove($badges[1])
    $badges[1].RemainingCard = 0
    if ($canSkip.Invoke($form,@())) { throw 'Cannot skip the only eligible game' }
}
finally {
    $fastMode.SetValue($currentSettings,$previousFastMode)
    $whitelistMode.SetValue($currentSettings,$previousWhitelistMode)
}
'PASS: manual skip works in fast solo mode and defers the game without removing its badge'
