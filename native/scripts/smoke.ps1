# Run on an ephemeral GitHub Actions Windows host only.
$ErrorActionPreference = 'Stop'
if ($env:RUNNER_ENVIRONMENT -ne 'github-hosted') { throw 'Requires hosted CI' }
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\ProjectGlideNativePreview_is1'
$dir = Join-Path $env:LOCALAPPDATA 'Programs\ProjectGlideNative'
$link = Join-Path ([Environment]::GetFolderPath('Programs')) 'GlideForth.lnk'
if ((Test-Path $key) -or (Test-Path $dir) -or (Test-Path $link)) { throw 'Existing install' }
$flags = '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART'
$setup = Start-Process .\dist\GlideForth-Setup.exe $flags -Wait -PassThru
if ($setup.ExitCode) { throw 'Setup failed' }
$app = Join-Path $dir 'glide-native.exe'
try {
    if (!(Test-Path $key) -or !(Test-Path $link)) { throw 'Registration missing' }
    if (Compare-Object @('glide-native.exe','LICENSE','THIRD_PARTY_NOTICES.md','unins000.dat','unins000.exe') (Get-ChildItem $dir -Name)) { throw 'Unexpected payload' }
    if ((Get-ItemProperty $key).DisplayName -notlike 'GlideForth*') { throw 'Unexpected uninstall name' }
    $expected = (Get-FileHash .\target\release\buadive.exe).Hash
    if ((Get-FileHash $app).Hash -ne $expected) { throw 'Clean install binary mismatch' }
    # Simulate an older preview with the same version resource but different contents.
    # Append a marker only on the disposable test host. Never launch the marked file.
    [IO.File]::AppendAllText($app, 'PREVIOUS-PREVIEW')
    if ((Get-FileHash $app).Hash -eq $expected) { throw 'Upgrade fixture unchanged' }
    $upgrade = Start-Process .\dist\GlideForth-Setup.exe $flags -Wait -PassThru
    if ($upgrade.ExitCode -or (Get-FileHash $app).Hash -ne $expected) {
        throw 'Setup skipped a same-version upgrade'
    }
    $build = $env:GITHUB_RUN_NUMBER
    if ((Get-Item $app).VersionInfo.FileVersion -ne "0.6.0.$build") { throw 'Wrong file version' }
    if ((Get-ItemProperty $key).DisplayVersion -ne "0.6.0-preview.$build") { throw 'Wrong display version' }
    Write-Host "Upgrade verified for preview $build SHA256 $expected"
    $bytes = [IO.File]::ReadAllBytes($app)
    $pe = [BitConverter]::ToInt32($bytes, 0x3c)
    if ([BitConverter]::ToUInt16($bytes, $pe + 24 + 68) -ne 2) { throw 'Expected Windows GUI subsystem' }
    $version = Start-Process $app '--version' -Wait -PassThru -RedirectStandardOutput "$PWD\version.txt"
    if ($version.ExitCode) { throw 'App failed' }
    $identity = Get-Content version.txt
    if ($identity -ne "glide-native 0.6.0-preview.$build") { throw "Unexpected identity $identity" }
    New-Item -ItemType Directory -Force dist-previews | Out-Null
    $snap = Start-Process $app 'snap --tab notch --out dist-previews\bar.png' -Wait -PassThru
    if ($snap.ExitCode) { throw 'Bar rendering failed' }
    foreach ($state in 'idle','settings','models','voice','your-ai','welcome-1','all-models','setup-summary','local') {
        if (!(Test-Path "dist-previews\bar-$state.png")) { throw "Missing preview $state" }
    }
    & "$PSScriptRoot\test-bar.ps1" -App $app
    $probe = Start-Process $app 'mcp --http 127.0.0.1:8787' -PassThru -RedirectStandardError "$PWD\mcp.log"
    if (!$probe.WaitForExit(5000)) { $probe.Kill(); throw 'HTTP server did not refuse startup' }
    if (!$probe.ExitCode -or !(Select-String -Path mcp.log -SimpleMatch 'HTTP MCP disabled')) { throw 'Unexpected MCP result' }
} finally {
    $remove = Start-Process "$dir\unins000.exe" $flags -Wait -PassThru
    if ($remove.ExitCode -or (Test-Path $app) -or (Test-Path $key) -or (Test-Path $link)) { throw 'Incomplete uninstall' }
}
