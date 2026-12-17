#Requires -Version 7.2
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string] $BaselineSetup,
    [Parameter(Mandatory)][string] $CandidateSetup,
    [Parameter(Mandatory)][string] $Receipt
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$baselineSha = '99ae11a565fafe7dde866b0cae7463611e0673b67b66a0aa1f00b34dd36f5edd'
$candidateSha = '38ea892356abf3a57260103bd7edb9c3ab374f13724bf9d60d9a37d8881d7557'
$candidateSource = '1fdb0000b97a87b8b14f302806f6ae55032ea854'
if (-not $IsWindows -or $env:GITHUB_ACTIONS -cne 'true' -or
    $env:RUNNER_ENVIRONMENT -cne 'github-hosted' -or
    $env:GITHUB_REPOSITORY -cne 'Herbertofury/MiruSync' -or
    [Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString() -cne 'X64') {
    throw 'Rollback qualification requires a fresh Windows x64 GitHub-hosted MiruSync runner.'
}
function Get-Sha([string] $Path) {
    (Get-FileHash -Algorithm SHA256 -LiteralPath $Path).Hash.ToLowerInvariant()
}
$BaselineSetup = (Resolve-Path -LiteralPath $BaselineSetup).Path
$CandidateSetup = (Resolve-Path -LiteralPath $CandidateSetup).Path
$Receipt = [IO.Path]::GetFullPath($Receipt)
if ((Get-Sha $BaselineSetup) -cne $baselineSha -or (Get-Sha $CandidateSetup) -cne $candidateSha) {
    throw 'Wrong pinned baseline or candidate Setup SHA-256.'
}
if (Test-Path -LiteralPath $Receipt) { throw 'Choose a new receipt path.' }

$uninstallKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{1FC9E468-C99C-4C11-BD53-E4B1573FD282}_is1'
$shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) 'MiruSync.lnk'
function Assert-Clean {
    if ((Test-Path -LiteralPath $uninstallKey) -or (Test-Path -LiteralPath $shortcut)) {
        throw 'Refusing to use an existing per-user installation or shortcut.'
    }
}
Assert-Clean
$root = (New-Item -ItemType Directory -Path (Join-Path $env:RUNNER_TEMP ('MiruSync rollback ' + [guid]::NewGuid().ToString('N')))).FullName
$install = Join-Path $root 'Upgrade Install'
$reinstall = Join-Path $root 'Rollback Install'
$candidateData = (New-Item -ItemType Directory -Path (Join-Path $root 'Candidate Library')).FullName
$snapshotData = (New-Item -ItemType Directory -Path (Join-Path $root 'Pre-upgrade Backup')).FullName
$restoredData = (New-Item -ItemType Directory -Path (Join-Path $root 'Restored Baseline Library')).FullName
$library = Join-Path $candidateData 'test library.sqlite'
$snapshot = Join-Path $snapshotData 'pre-upgrade.sqlite'
$restored = Join-Path $restoredData 'restored.sqlite'
$providerQueue = "$library.simkl.sqlite3"
$old = @('Rollback existing row one', 'Rollback existing row two')
$new = 'Rollback candidate-only row'

function Invoke-Installer([string] $Exe, [string] $Arguments, [string] $Phase) {
    $proc = Start-Process -FilePath $Exe -ArgumentList $Arguments -PassThru
    try {
        if (-not $proc.WaitForExit(90000)) {
            $proc.Kill()
            throw "$Phase timed out."
        }
        if ($proc.ExitCode -ne 0) { throw "$Phase returned exit code $($proc.ExitCode)." }
    } finally { $proc.Dispose() }
}
function Assert-Install([string] $Dir, [string] $Version) {
    if ((Get-ItemProperty -LiteralPath $uninstallKey -Name DisplayVersion).DisplayVersion -cne $Version) {
        throw 'Unexpected Installed Apps version.'
    }
    $link = (New-Object -ComObject WScript.Shell).CreateShortcut($shortcut)
    if ($link.TargetPath -ne (Join-Path $Dir 'mirusync.exe')) { throw 'Unexpected installed executable path.' }
    foreach ($name in @('miru-tool.exe', 'miru-bridge.exe', 'mirusync.exe')) {
        if (-not (Test-Path -LiteralPath (Join-Path $Dir $name) -PathType Leaf)) {
            throw "Installed executable is missing: $name."
        }
    }
}
function Remove-CaseInstall([string] $Dir, [string] $Version, [string] $Phase) {
    Assert-Install $Dir $Version
    $uninstall = @(Get-ChildItem -LiteralPath $Dir -Filter 'unins*.exe' -File)
    if ($uninstall.Count -ne 1) { throw 'Expected exactly one case-local uninstaller.' }
    Invoke-Installer $uninstall[0].FullName ('/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /LOG="{0}"' -f (Join-Path $root "$Phase.log")) $Phase
    Assert-Clean
    foreach ($name in @('miru-tool.exe', 'miru-bridge.exe', 'mirusync.exe')) {
        if (Test-Path -LiteralPath (Join-Path $Dir $name)) { throw 'Uninstall left a packaged executable.' }
    }
}
function Invoke-Cli([string] $Exe, [string[]] $ArgumentList, [string] $Phase) {
    $out = @(& $Exe @ArgumentList)
    if ($LASTEXITCODE -ne 0) { throw "$Phase failed with exit code $LASTEXITCODE." }
    $out
}
function Assert-Rows([string] $Exe, [string] $Db, [string[]] $Expected) {
    $out = @(Invoke-Cli $Exe @('list', $Db) 'read library')
    $rows = @($out | Where-Object { $_ -cmatch '^  ' } | ForEach-Object { $_.Substring(2) })
    if ($rows.Count -ne $Expected.Count -or @(Compare-Object -ReferenceObject $Expected -DifferenceObject $rows -CaseSensitive).Count -ne 0) {
        throw 'Library rows differed from the expected exact synthetic set.'
    }
}
function Get-DataManifest([string] $Dir) {
    @(Get-ChildItem -LiteralPath $Dir -File -Force -Recurse |
        Sort-Object FullName | ForEach-Object {
            $name = [IO.Path]::GetRelativePath($Dir, $_.FullName)
            '{0}|{1}|{2}' -f $name, $_.Length, (Get-Sha $_.FullName)
        })
}
function Assert-Preserved([string[]] $Before, [string] $SnapshotHash) {
    $after = @(Get-DataManifest $candidateData)
    if ($after.Count -ne $Before.Count -or @(Compare-Object -ReferenceObject $Before -DifferenceObject $after -CaseSensitive).Count -ne 0) {
        throw 'Candidate library or sidecars changed, were removed, or were added.'
    }
    if ((Get-Sha $snapshot) -cne $SnapshotHash) { throw 'Pre-upgrade snapshot changed.' }
}
function Open-RestoredDesktop([string] $Dir, [string] $Db) {
    $exe = Join-Path $Dir 'mirusync.exe'
    $proc = Start-Process -FilePath $exe -ArgumentList ('--db "{0}"' -f $Db) -WorkingDirectory $Dir -PassThru
    try {
        $deadline = [DateTime]::UtcNow.AddSeconds(35)
        do {
            Start-Sleep -Milliseconds 250
            $proc.Refresh()
            if ($proc.HasExited) { throw 'Baseline Desktop exited before opening restored library.' }
        } until (($proc.MainWindowHandle -ne [IntPtr]::Zero -and $proc.MainWindowTitle -ceq 'MiruSync') -or [DateTime]::UtcNow -ge $deadline)
        if ($proc.MainWindowHandle -eq [IntPtr]::Zero -or $proc.MainWindowTitle -cne 'MiruSync') {
            throw 'Baseline Desktop did not display its native window.'
        }
        if (-not $proc.CloseMainWindow() -or -not $proc.WaitForExit(15000) -or $proc.ExitCode -ne 0) {
            throw 'Baseline Desktop did not close normally.'
        }
    } finally {
        if (-not $proc.HasExited) { $proc.Kill(); [void]$proc.WaitForExit(10000) }
        $proc.Dispose()
    }
}

$flags = '/SP- /VERYSILENT /SUPPRESSMSGBOXES /NORESTART'
Invoke-Installer $BaselineSetup ('{0} /DIR="{1}" /LOG="{2}"' -f $flags, $install, (Join-Path $root 'baseline-install.log')) 'baseline install'
Assert-Install $install '0.1.1'
$tool = Join-Path $install 'miru-tool.exe'
foreach ($row in $old) { Invoke-Cli $tool @('add', $library, $row) 'create baseline row' | Out-Null }
Assert-Rows $tool $library $old
Invoke-Cli $tool @('backup', $library, $snapshot) 'create baseline snapshot' | Out-Null
$snapshotHash = Get-Sha $snapshot
$originalHash = Get-Sha $library
$oldToolHash = Get-Sha $tool
# No /DIR: the real upgrade must rediscover the baseline's installation path.
Invoke-Installer $CandidateSetup ('{0} /LOG="{1}"' -f $flags, (Join-Path $root 'candidate-upgrade.log')) 'candidate in-place upgrade'
Assert-Install $install '0.1.2'
if ((Get-Sha $library) -cne $originalHash) { throw 'Installer changed the baseline library file.' }
Assert-Rows $tool $library $old
Invoke-Cli $tool @('add', $library, $new) 'write candidate-only row' | Out-Null
Assert-Rows $tool $library ($old + $new)
if ((Get-Sha $library) -ceq $originalHash) { throw 'Candidate mutation was not persisted.' }
# This opens only an isolated local queue; it never calls SIMKL.
Invoke-Cli (Join-Path $install 'miru-bridge.exe') @('status', $library, '1') 'create local provider queue' | Out-Null
if (-not (Test-Path -LiteralPath $providerQueue -PathType Leaf)) { throw 'Real local provider sidecar is missing.' }
$frozen = @(Get-DataManifest $candidateData)
if ($frozen.Count -lt 2) { throw 'Candidate DB and real local sidecar must both be fingerprinted.' }
Assert-Preserved $frozen $snapshotHash

Remove-CaseInstall $install '0.1.2' 'candidate-uninstall'
Assert-Preserved $frozen $snapshotHash
Invoke-Installer $BaselineSetup ('{0} /DIR="{1}" /LOG="{2}"' -f $flags, $reinstall, (Join-Path $root 'baseline-reinstall.log')) 'baseline reinstall'
Assert-Install $reinstall '0.1.1'
$baselineTool = Join-Path $reinstall 'miru-tool.exe'
if ((Get-Sha $baselineTool) -cne $oldToolHash) { throw 'Reinstalled baseline CLI differs from the original baseline CLI.' }
Assert-Preserved $frozen $snapshotHash

# The downgraded app never opens the candidate library. The older CLI restores
# and its Desktop opens a new database from the older app's own backup.
Invoke-Cli $baselineTool @('restore', $snapshot, $restored) 'restore baseline into unused path' | Out-Null
Assert-Rows $baselineTool $restored $old
Open-RestoredDesktop $reinstall $restored
Assert-Rows $baselineTool $restored $old
if (Test-Path -LiteralPath "$restored.simkl.sqlite3") { throw 'Backup unexpectedly carried its own provider queue.' }
Assert-Preserved $frozen $snapshotHash
Remove-CaseInstall $reinstall '0.1.1' 'baseline-uninstall'
Assert-Preserved $frozen $snapshotHash

$result = [ordered]@{
    schema = 1
    windows = [Environment]::OSVersion.Version.ToString()
    architecture = 'X64'
    workflow_sha = $env:GITHUB_SHA
    run_id = $env:GITHUB_RUN_ID
    run_attempt = $env:GITHUB_RUN_ATTEMPT
    baseline_setup_sha256 = $baselineSha
    candidate_setup_sha256 = $candidateSha
    candidate_source = $candidateSource
    snapshot_sha256 = $snapshotHash
    candidate_files = $frozen
    v011_backup_restore_separate_destination = $true
    v011_reinstall_original_cli_bytes = $true
    candidate_change_excluded_from_restored_library = $true
    v011_native_desktop_open_close_restored_copy = $true
    candidate_library_and_sidecars_unchanged = $true
    in_place_reverse_schema_tested = $false
    provider_data_restored = $false
    live_provider_tested = $false
}
$bytes = [Text.Encoding]::UTF8.GetBytes(($result | ConvertTo-Json -Depth 4))
$receiptStream = [IO.File]::Open($Receipt, [IO.FileMode]::CreateNew)
try { $receiptStream.Write($bytes, 0, $bytes.Length) } finally { $receiptStream.Dispose() }
Write-Output 'MIRUSYNC_ROLLBACK_FROM_BACKUP_PASS'

