[CmdletBinding()]
param([Parameter(Mandatory)][string] $Version, [switch] $VerifyUpgradeFrom011)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if (-not $IsWindows) { throw 'Build the Windows release on Windows.' }
if ($Version -cnotmatch '^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$') { throw 'Expected major.minor.patch.' }
if ($env:GITHUB_SHA -cnotmatch '^[a-f0-9]{40}$') { throw 'Exact GitHub source commit is required.' }

$metadata = cargo metadata --no-deps --locked --format-version 1 | ConvertFrom-Json
if ($LASTEXITCODE -ne 0) { throw 'Could not verify Cargo package versions.' }
$apps = @($metadata.packages | Where-Object { $_.name -in @('miru-desktop', 'miru-tool', 'miru-bridge') })
if ($apps.Count -ne 3 -or @($apps | Where-Object { $_.version -ne $Version }).Count) {
    throw 'The release version must match all three shipped Cargo packages.'
}

$prefix = "MiruSync-$Version-Windows-x64"
$out = New-Item -ItemType Directory -Path (Join-Path (Get-Location) 'dist-release')
$stage = New-Item -ItemType Directory -Path (Join-Path $out.FullName 'stage')
Copy-Item target/release/mirusync.exe,target/release/miru-tool.exe,target/release/miru-bridge.exe,README.md,project/STATUS.md,crates/miru-desktop/LICENSE-GPUI,crates/miru-bridge/fixtures/watchlist-review.json -Destination $stage.FullName
@(
    "Source commit: $env:GITHUB_SHA"
    "Target: Windows x64 MSVC (GitHub-hosted Windows runner)"
    "Version: $Version"
    'Unsigned release candidate. No claim of live WebView2, real playback or account authentication testing.'
) | Set-Content -Encoding utf8 -LiteralPath (Join-Path $stage.FullName 'BUILD.md')
Get-ChildItem -LiteralPath $stage.FullName -File | Sort-Object Name | ForEach-Object {
    '{0}  {1}' -f (Get-FileHash -Algorithm SHA256 -LiteralPath $_.FullName).Hash.ToLowerInvariant(),$_.Name
} | Set-Content -Encoding ascii -LiteralPath (Join-Path $stage.FullName 'SHA256SUMS')

$packages = New-Item -ItemType Directory -Path (Join-Path $out.FullName 'assets')
$portable = Join-Path $packages.FullName "$prefix-Portable.zip"
Compress-Archive -Path (Join-Path $stage.FullName '*') -DestinationPath $portable

# Pin an original compiler release and validate both immutable byte digest and the publisher.
$url = 'https://github.com/jrsoftware/issrc/releases/download/is-7_1_1/innosetup-7.1.1-x64.exe'
$sha = '8a5a6711c3766a6e5fb74f280ba0e3551e719ce94538d901fdbd1f8f9920b3f0'
$innoRoot = (New-Item -ItemType Directory -Path (Join-Path $env:RUNNER_TEMP ('miru-inno-' + [guid]::NewGuid().ToString('N')))).FullName
$compilerSetup = Join-Path $innoRoot 'inno-7.1.1.exe'
Invoke-WebRequest -Uri $url -OutFile $compilerSetup
if ((Get-FileHash -LiteralPath $compilerSetup).Hash.ToLowerInvariant() -cne $sha) { throw 'Inno Setup compiler SHA-256 mismatch.' }
$sig = Get-AuthenticodeSignature -LiteralPath $compilerSetup
if ($sig.Status -ne 'Valid' -or $sig.SignerCertificate.Subject -notmatch '(^|,\s*)CN=Pyrsys B\.V\.(,|$)') {
    throw 'Compiler failed Authenticode or did not match the expected publisher.'
}
$installCompiler = Start-Process -FilePath $compilerSetup -ArgumentList ('/SP- /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /DIR="{0}"' -f (Join-Path $innoRoot 'compiler')) -Wait -PassThru
if ($installCompiler.ExitCode -ne 0) { throw "Compiler installer returned $($installCompiler.ExitCode)." }
$compiler = Join-Path $innoRoot 'compiler/ISCC.exe'
& $compiler "/DSourceDir=$($stage.FullName)" "/DOutputDir=$($packages.FullName)" "/DAppVersion=$Version" 'packaging/windows/MiruSync.iss'
if ($LASTEXITCODE -ne 0) { throw 'Inno Setup compiler failed.' }
$installer = Join-Path $packages.FullName "$prefix-Setup.exe"
if (-not (Test-Path -LiteralPath $installer -PathType Leaf)) { throw 'Expected Setup executable was not built.' }

$smoke = @{
    Setup = $installer
    SourceDir = $stage.FullName
    Receipt = (Join-Path $packages.FullName 'windows-install-evidence.json')
    CandidateVersion = $Version
}
if ($VerifyUpgradeFrom011) {
    $baseline = Join-Path $innoRoot 'MiruSync-0.1.1-Windows-x64-Setup.exe'
    Invoke-WebRequest -Uri 'https://github.com/Herbertofury/MiruSync/releases/download/v0.1.1/MiruSync-0.1.1-Windows-x64-Setup.exe' -OutFile $baseline
    $smoke.BaselineSetup = $baseline
}
& "$PSScriptRoot/Test-Installer.ps1" @smoke
$hashes = foreach ($path in @($installer, $portable)) {
    '{0}  {1}' -f (Get-FileHash -Algorithm SHA256 -LiteralPath $path).Hash.ToLowerInvariant(),(Split-Path -Leaf $path)
}
$hashes | Set-Content -Encoding ascii -LiteralPath (Join-Path $packages.FullName 'SHA256SUMS')
