#Requires -Version 7.2
[CmdletBinding()]
param(
 [Parameter(Mandatory)][string]$BaselinePortable,
 [Parameter(Mandatory)][string]$CandidatePortable,
 [Parameter(Mandatory)][string]$Receipt
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$baseline = '4a0edcb4ace2d247b145839c01cbca644f7c211487f76ba35690072190388a3f'
$candidate = '11614fae7e33f0a7026fe5acbbe19e42b52bef1af354966b7b4bff2f4d497ed1'
if (-not $IsWindows -or $env:GITHUB_ACTIONS -cne 'true' -or
    $env:RUNNER_ENVIRONMENT -cne 'github-hosted' -or $env:GITHUB_REPOSITORY -cne 'Herbertofury/MiruSync' -or
    [Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString() -cne 'X64') {
    throw 'Use a disposable Windows x64 GitHub-hosted MiruSync review job.'
}
function Digest([string]$p) { (Get-FileHash -Algorithm SHA256 -LiteralPath $p).Hash.ToLowerInvariant() }
if ((Digest $BaselinePortable) -cne $baseline -or (Digest $CandidatePortable) -cne $candidate) {
    throw 'Exact Portable asset digest mismatch.'
}
if (Test-Path -LiteralPath $Receipt) { throw 'Receipt must not already exist.' }
$root = (New-Item -ItemType Directory -Path (Join-Path $env:RUNNER_TEMP ('MiruSync perf ' + [guid]::NewGuid().ToString('N')))).FullName
$packages = @{}
foreach ($arm in @('baseline','candidate')) {
    $pkg = Join-Path $root $arm
    $archive = if ($arm -ceq 'baseline') { $BaselinePortable } else { $CandidatePortable }
    Expand-Archive -LiteralPath $archive -DestinationPath $pkg
    foreach ($exe in @('miru-tool.exe','mirusync.exe')) {
        if (-not (Test-Path -LiteralPath (Join-Path $pkg $exe) -PathType Leaf)) {
            throw 'Executable missing in verified package.'
        }
    }
    $packages[$arm] = $pkg
}
$python = (Get-Command python -CommandType Application | Select-Object -First 1).Source
$fixture = Join-Path $root 'equivalent.jsonl'
$t0 = 1797141000000
function Obs([int]$e,[int]$ms,[int]$pos,[string]$state) {
    [ordered]@{
        source='perf-fixture'; session="episode-$e"; title="QA Benchmark S01E0$e"
        at_ms=($t0+$ms); position_ms=$pos; duration_ms=10000; state=$state; rate=1
    } | ConvertTo-Json -Compress
}
@(
  for ($i=0; $i -le 5; $i++) { Obs 1 (1000*$i) (1000*$i) 'playing' }
  Obs 1 6000 5000 'stopped'
  Obs 2 7000 0 'playing'
  Obs 2 8000 1000 'playing'
  Obs 2 9000 9000 'seeking'
  Obs 2 10000 9000 'playing'
  Obs 2 10500 10000 'ended'
) | Set-Content -LiteralPath $fixture -Encoding ascii

# SQLite read-only verification outside the timer. CLI writers and GUI have
# exited before reading. All persisted use cases are independently asserted.
$assertor = @'
import pathlib, sqlite3, sys
p = pathlib.Path(sys.argv[1]).resolve()
with sqlite3.connect(p.as_uri() + "?mode=ro", uri=True) as db:
    m = db.execute("select kind,season,episode,episode_end,duration_ms,viewed_ms,watched from media order by episode").fetchall()
    j = db.execute("select m.episode,j.action,j.viewed_ms from journal j join media m on m.id=j.media_id order by j.id").fetchall()
    active = db.execute("select count(*) from sessions where playing").fetchone()[0]
assert m == [(2,1,1,None,10000,5000,1),(2,1,2,None,10000,1000,0)], m
assert j == [(1,0,0),(1,1,5000),(2,0,0)], j
assert active == 0, active
'@
function Assert-Coverage([string]$db) {
    $assertor | & $python -B - $db
    if ($LASTEXITCODE -ne 0) { throw 'Coverage semantics differ or did not pass.' }
}
function Invoke-Gui([string]$folder,[string]$db) {
    $info = [Diagnostics.ProcessStartInfo]::new()
    $info.FileName = Join-Path $folder 'mirusync.exe'
    $info.WorkingDirectory = $folder
    $info.UseShellExecute = $false
    $info.ArgumentList.Add('--db')
    $info.ArgumentList.Add($db)
    $p = [Diagnostics.Process]::new()
    $p.StartInfo = $info
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $started = $false
    try {
        $started = $p.Start()
        if (-not $started) { throw 'Desktop did not start.' }
        do {
            Start-Sleep -Milliseconds 25
            $p.Refresh()
            if ($p.HasExited) { throw 'Desktop exited before showing its native window.' }
            if ($clock.Elapsed.TotalSeconds -gt 15) { throw 'Window timing ceiling exceeded.' }
        } until ($p.MainWindowHandle -ne [IntPtr]::Zero -and $p.MainWindowTitle -ceq 'MiruSync')
        $readyMs = $clock.Elapsed.TotalMilliseconds
        Start-Sleep -Milliseconds 750
        $samples = @(
          for($k=0;$k -lt 10;$k++) {
            $p.Refresh()
            if ($p.HasExited -or $p.MainWindowHandle -eq [IntPtr]::Zero -or $p.MainWindowTitle -cne 'MiruSync') {
                throw 'Desktop window lost before the memory window completed.'
            }
            [ordered]@{rss_bytes=$p.WorkingSet64; private_commit_bytes=$p.PrivateMemorySize64}
            Start-Sleep -Milliseconds 100
          }
        )
        $p.Refresh()
        $peak = $p.PeakWorkingSet64
        $cpu = $p.TotalProcessorTime.TotalMilliseconds
        if (-not $p.CloseMainWindow() -or -not $p.WaitForExit(10000) -or $p.ExitCode -ne 0) {
            throw 'Desktop did not close cleanly.'
        }
        [ordered]@{window_ms=$readyMs; samples=$samples; peak_rss_bytes=$peak; process_cpu_ms=$cpu}
    } finally {
        if ($started -and -not $p.HasExited) { $p.Kill(); [void]$p.WaitForExit(5000) }
        $p.Dispose()
    }
}

function Run-Arm([string]$arm,[int]$trial) {
    $folder = $packages[$arm]
    $dir = (New-Item -ItemType Directory -Path (Join-Path $root "$trial-$arm")).FullName
    $db = Join-Path $dir 'offline.sqlite'
    $exe = Join-Path $folder 'miru-tool.exe'
    & $exe threshold $db 50 | Out-Null
    if ($LASTEXITCODE -ne 0) { throw 'Could not prepare untouched threshold fixture.' }
    $timer = [Diagnostics.Stopwatch]::StartNew()
    $applied = @(& $exe replay $db $fixture)
    $timer.Stop()
    if ($LASTEXITCODE -ne 0 -or $applied.Count -ne 1 -or $applied[0] -cne 'Applied 12/12 observations offline.') {
        throw 'Timed batch was not wholly accepted.'
    }
    Assert-Coverage $db
    # Replaying identical input after reopening must not create extra credit.
    & $exe replay $db $fixture | Out-Null
    if ($LASTEXITCODE -ne 0) { throw 'Second replay failed.' }
    Assert-Coverage $db
    $fresh = Invoke-Gui $folder $db
    $reopen = Invoke-Gui $folder $db
    Assert-Coverage $db
    [ordered]@{
        product='MiruSync'; arm=$arm; trial=$trial; replay_ms=$timer.Elapsed.TotalMilliseconds
        desktop_fresh=$fresh; desktop_reopen=$reopen; equivalent_coverage=$true
    }
}

# Warm both exact apps and the runner once. The first process in each measured
# arm is a fresh launch on its own DB, not a cold OS-cache observation.
$warm = @((Run-Arm baseline 0), (Run-Arm candidate 0))
$runs = @(
  for ($trial=1; $trial -le 6; $trial++) {
    $order = if ($trial % 2 -eq 1) { @('baseline','candidate') } else { @('candidate','baseline') }
    foreach ($arm in $order) { Run-Arm $arm $trial }
  }
)
$receiptData = [ordered]@{
  schema=1; workflow_sha=$env:GITHUB_SHA; run_id=$env:GITHUB_RUN_ID; run_attempt=$env:GITHUB_RUN_ATTEMPT
  windows=[Environment]::OSVersion.Version.ToString(); architecture='X64'
  cpu_name=(Get-CimInstance Win32_Processor | Select-Object -First 1 -ExpandProperty Name)
  logical_cpus=[Environment]::ProcessorCount
  machine_ram_bytes=[uint64](Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory
  baseline_portable_sha256=$baseline; baseline_source='0b4dfdb8f2c0670fff0daf42d99c6bc8d8a5a692'
  candidate_portable_sha256=$candidate; candidate_source='1fdb0000b97a87b8b14f302806f6ae55032ea854'
  candidate_run='49150587270'; candidate_artifact='16691733157'; fixture_sha256=(Digest $fixture)
  baseline_cli_sha256=(Digest (Join-Path $packages.baseline 'miru-tool.exe'))
  candidate_cli_sha256=(Digest (Join-Path $packages.candidate 'miru-tool.exe'))
  baseline_desktop_sha256=(Digest (Join-Path $packages.baseline 'mirusync.exe'))
  candidate_desktop_sha256=(Digest (Join-Path $packages.candidate 'mirusync.exe'))
  memory_scope='main desktop process only; working set and private commit are distinct'
  workload_scope='same synthetic offline replay; Portable startup and reopen; no playback or provider'
  official_simkl_tv_tracker_measured=$false; warmups=$warm; samples=$runs
}
$bytes = [Text.Encoding]::UTF8.GetBytes(($receiptData | ConvertTo-Json -Depth 10))
$stream = [IO.File]::Open([IO.Path]::GetFullPath($Receipt), [IO.FileMode]::CreateNew)
try { $stream.Write($bytes,0,$bytes.Length) } finally { $stream.Dispose() }
Write-Output 'MIRUSYNC_MATCHED_PORTABLE_PERF_RECEIPT'

