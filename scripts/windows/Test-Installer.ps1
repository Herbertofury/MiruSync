[CmdletBinding()]
param(
    [Parameter(Mandatory)][string] $Setup,
    [Parameter(Mandatory)][string] $SourceDir,
    [Parameter(Mandatory)][string] $Receipt,
    [string] $BaselineSetup,
    [string] $CandidateVersion
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if (-not $IsWindows) { throw 'This smoke test requires an actual Windows desktop runner.' }
if (-not $env:GITHUB_ACTIONS -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted') {
    throw 'Run install/uninstall only on a disposable GitHub-hosted Windows machine.'
}
$caseRoot = New-Item -ItemType Directory -Path (Join-Path $env:RUNNER_TEMP ('MiruSync install smoke ' + [guid]::NewGuid().ToString('N')))
$install = Join-Path $caseRoot.FullName 'Installed App'
$data = (New-Item -ItemType Directory -Path (Join-Path $caseRoot.FullName 'User Data')).FullName
$database = Join-Path $data 'test library.sqlite'
$sample = 'MiruSync release smoke'
$sentinel = Join-Path $data 'keep.txt'
Set-Content -LiteralPath $sentinel -Value 'local synthetic user data' -Encoding ascii

function Invoke-CheckedProcess {
    param([string] $Executable, [string] $Arguments, [string] $Step)
    $process = Start-Process -FilePath $Executable -ArgumentList $Arguments -PassThru
    try {
        if (-not $process.WaitForExit(90000)) {
            $process.Kill()
            throw "${Step} timed out."
        }
        if ($process.ExitCode -ne 0) { throw "${Step} returned exit code $($process.ExitCode)." }
    } finally { $process.Dispose() }
}

$tool = Join-Path $install 'miru-tool.exe'
$app = Join-Path $install 'mirusync.exe'
$programs = [System.Environment]::GetFolderPath('Programs')
$shortcutPath = Join-Path $programs 'MiruSync.lnk'
$uninstallKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{1FC9E468-C99C-4C11-BD53-E4B1573FD282}_is1'
$baselineHash = $null

function Get-CheckedInstalledVersion {
    if (-not (Test-Path -LiteralPath $uninstallKey)) { throw 'Missing per-user Installed Apps entry.' }
    return (Get-ItemProperty -LiteralPath $uninstallKey -Name 'DisplayVersion').DisplayVersion
}

$installerLog = Join-Path $caseRoot.FullName 'install.log'
if ($BaselineSetup) {
    if ($CandidateVersion -cnotmatch '^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$' -or
        [version]$CandidateVersion -le [version]'0.1.1') { throw 'Upgrade smoke needs a candidate version newer than 0.1.1.' }
    $baselineHash = (Get-FileHash -LiteralPath $BaselineSetup).Hash.ToLowerInvariant()
    if ($baselineHash -cne '99ae11a565fafe7dde866b0cae7463611e0673b67b66a0aa1f00b34dd36f5edd') {
        throw 'Upgrade smoke requires the exact public MiruSync 0.1.1 setup file.'
    }
    if ((Test-Path -LiteralPath $uninstallKey) -or (Test-Path -LiteralPath $shortcutPath)) {
        throw 'Upgrade smoke requires a clean disposable runner.'
    }
    Invoke-CheckedProcess $BaselineSetup ('/SP- /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /DIR="{0}" /LOG="{1}"' -f $install, (Join-Path $caseRoot.FullName 'baseline.log')) 'Baseline installer'
    if ((Get-CheckedInstalledVersion) -ne '0.1.1') { throw 'Wrong baseline Installed Apps version.' }
    & $tool add $database $sample
    if ($LASTEXITCODE -ne 0) { throw 'Baseline CLI could not create the synthetic library.' }
    $oldDatabase = (Get-FileHash -LiteralPath $database).Hash
    # No /DIR for the candidate: the same per-user installer must rediscover its previous location.
    Invoke-CheckedProcess $Setup ('/SP- /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /LOG="{0}"' -f $installerLog) 'Upgrade installer'
    if ((Get-CheckedInstalledVersion) -ne $CandidateVersion) { throw 'Upgrade registered the wrong version.' }
    if ((Get-FileHash -LiteralPath $database).Hash -ne $oldDatabase) { throw 'Upgrade installer changed the existing synthetic library bytes.' }
} else {
    Invoke-CheckedProcess $Setup ('/SP- /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /DIR="{0}" /LOG="{1}"' -f $install, $installerLog) 'Installer'
}
$packaged = Get-ChildItem -LiteralPath $SourceDir -File
if (@($packaged).Count -ne 9) { throw 'Unexpected source package member count.' }
foreach ($asset in $packaged) {
    $actual = Join-Path $install $asset.Name
    if (-not (Test-Path -LiteralPath $actual -PathType Leaf)) { throw "Missing installed file: $($asset.Name)" }
    if ((Get-FileHash -LiteralPath $actual).Hash -ne (Get-FileHash -LiteralPath $asset.FullName).Hash) {
        throw "Installed file differs from the packaged binary: $($asset.Name)"
    }
}

if (-not (Test-Path -LiteralPath $shortcutPath -PathType Leaf) -or -not (Test-Path -LiteralPath $uninstallKey)) {
    throw 'The per-user Start menu shortcut and Installed Apps entry are required.'
}
$shortcut = (New-Object -ComObject WScript.Shell).CreateShortcut($shortcutPath)
if ($shortcut.TargetPath -ne (Join-Path $install 'mirusync.exe')) { throw 'Start menu shortcut targets the wrong executable.' }

# Exercise the installed files in a synthetic library, never a visitor's default library.
if (-not $BaselineSetup) {
    & $tool add $database $sample
    if ($LASTEXITCODE -ne 0) { throw 'Installed CLI could not create the synthetic library.' }
}

function Test-DesktopWindow {
    param([string] $Phase)
    $stdout = Join-Path $caseRoot.FullName "$Phase.stdout.txt"
    $stderr = Join-Path $caseRoot.FullName "$Phase.stderr.txt"
    $process = Start-Process -FilePath $app -ArgumentList ('--db "{0}"' -f $database) -WorkingDirectory $install -PassThru -RedirectStandardOutput $stdout -RedirectStandardError $stderr
    try {
        $deadline = [DateTime]::UtcNow.AddSeconds(35)
        do {
            Start-Sleep -Milliseconds 250
            $process.Refresh()
            if ($process.HasExited) {
                $reason = Get-Content -Raw -LiteralPath $stderr
                throw "Desktop exited before opening a window during ${Phase}: $($process.ExitCode). $reason"
            }
        } until (($process.MainWindowHandle -ne [IntPtr]::Zero -and $process.MainWindowTitle -eq 'MiruSync') -or [DateTime]::UtcNow -ge $deadline)
        if ($process.MainWindowHandle -eq [IntPtr]::Zero -or $process.MainWindowTitle -ne 'MiruSync') {
            throw "No visible native MiruSync window during $Phase."
        }
        if (-not $process.CloseMainWindow() -or -not $process.WaitForExit(15000)) { throw "Desktop did not close normally during $Phase." }
        if ($process.ExitCode -ne 0) { throw "Desktop failed after close during $Phase." }
    } finally {
        if (-not $process.HasExited) { $process.Kill(); [void]$process.WaitForExit(10000) }
        $process.Dispose()
    }
}
Test-DesktopWindow 'first-launch'
Test-DesktopWindow 'reopen'
$rows = & $tool list $database
if ($LASTEXITCODE -ne 0 -or -not (($rows -join [Environment]::NewLine).Contains($sample))) {
    throw 'Synthetic library did not survive launch/close/reopen.'
}
$libraryBefore = Get-FileHash -LiteralPath $database
$sentinelBefore = Get-FileHash -LiteralPath $sentinel

$uninstall = @(Get-ChildItem -LiteralPath $install -Filter 'unins*.exe' -File)
if ($uninstall.Count -ne 1) { throw 'Exactly one installer-provided uninstaller is required.' }
Invoke-CheckedProcess $uninstall[0].FullName ('/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /LOG="{0}"' -f (Join-Path $caseRoot.FullName 'uninstall.log')) 'Uninstaller'
foreach ($asset in $packaged) {
    if (Test-Path -LiteralPath (Join-Path $install $asset.Name)) { throw "Uninstaller left behind package member: $($asset.Name)" }
}
if (Test-Path -LiteralPath $shortcutPath) { throw 'Uninstaller left the per-user Start menu shortcut.' }
if (Test-Path -LiteralPath $uninstallKey) { throw 'Uninstaller left the per-user Installed Apps entry.' }
if ((Get-FileHash -LiteralPath $database).Hash -ne $libraryBefore.Hash -or (Get-FileHash -LiteralPath $sentinel).Hash -ne $sentinelBefore.Hash) {
    throw 'Uninstallation changed data outside the installation directory.'
}

[ordered]@{
    source_commit = $env:GITHUB_SHA
    windows = [System.Environment]::OSVersion.Version.ToString()
    architecture = [System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString()
    installer_sha256 = (Get-FileHash -LiteralPath $Setup).Hash.ToLowerInvariant()
    installed_files_match = $true
    native_window_open_close_reopen = $true
    per_user_shortcut_and_uninstall_entry = $true
    uninstalled_files_and_retained_synthetic_library = $true
    embedded_website_playback_account_tested = $false
    upgraded_from = $(if ($BaselineSetup) { '0.1.1' } else { $null })
    baseline_setup_sha256 = $baselineHash
    upgrade_reused_location_and_retained_synthetic_library = [bool]$BaselineSetup
} | ConvertTo-Json | Set-Content -LiteralPath $Receipt -Encoding utf8
Write-Output 'PASS: Windows install in a path with spaces, two native launches, and uninstall preserving synthetic library.'
