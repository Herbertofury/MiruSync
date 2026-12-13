#Requires -Version 7.2
# Fresh, disposable interactive Windows session only. Never run on a user's desktop.
[CmdletBinding()]
param(
    [switch]$IsolatedRunner,
    [ValidateRange(60, 900)]
    [int]$TimeoutSeconds = 300
)
$ErrorActionPreference = 'Stop'
if (-not $IsWindows -or -not $IsolatedRunner) {
    throw 'MIRUSYNC_GSMTC_UNVERIFIED: requires an isolated Windows test session and -IsolatedRunner.'
}

$repo = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
$fixture = Join-Path $repo 'crates/miru-detection/tests/fixtures/two-squares.mp4.hex'
$hex = [IO.File]::ReadAllText($fixture) -replace '\s', ''
$hash = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([Convert]::FromHexString($hex)))
if ($hash -ne '1d08b3e034b4a35bc402e754dd2c8f196f6c840888e850717cb49508efd27a45') {
    throw 'MIRUSYNC_GSMTC_UNVERIFIED: local fixture checksum mismatch.'
}

$info = [Diagnostics.ProcessStartInfo]::new()
$info.FileName = (Get-Command cargo -CommandType Application | Select-Object -First 1).Source
$info.WorkingDirectory = $repo
$info.UseShellExecute = $false
$info.RedirectStandardOutput = $true
$info.RedirectStandardError = $true
$info.Environment['MIRU_GSMTC_ISOLATED'] = '1'
foreach ($arg in @('test', '--locked', '-p', 'miru-detection', '--test', 'windows_gsmtc', '--',
                   '--ignored', '--exact', 'real_windows_gsmtc', '--nocapture', '--test-threads=1')) {
    $info.ArgumentList.Add($arg)
}

$process = [Diagnostics.Process]::new()
$process.StartInfo = $info
try {
    if (-not $process.Start()) { throw 'MIRUSYNC_GSMTC_UNVERIFIED: could not start cargo.' }
    $out = $process.StandardOutput.ReadToEndAsync()
    $err = $process.StandardError.ReadToEndAsync()
    if (-not $process.WaitForExit($TimeoutSeconds * 1000)) {
        $process.Kill($true)
        throw "MIRUSYNC_GSMTC_UNVERIFIED: isolated probe timed out after $TimeoutSeconds seconds."
    }
    $stdout = $out.GetAwaiter().GetResult()
    $stderr = $err.GetAwaiter().GetResult()
    Write-Output $stderr
    Write-Output $stdout
    if ($process.ExitCode -ne 0 -or
        $stdout -notmatch 'MIRUSYNC_GSMTC_PASS episodes=2 frames=\d+,\d+ viewed_ms=\d+,\d+ pause=observed stop=drained' -or
        $stdout -notmatch 'test result: ok\. 1 passed; 0 failed;') {
        throw 'MIRUSYNC_GSMTC_UNVERIFIED: require the real Windows probe, its evidence and one passing test. See diagnostics above.'
    }
} finally {
    $process.Dispose()
}
