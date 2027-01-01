# Run on an ephemeral GitHub Actions Windows host only.
$ErrorActionPreference = 'Stop'
if ($env:RUNNER_ENVIRONMENT -ne 'github-hosted') { throw 'Requires hosted CI' }
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\ProjectGlideNativePreview_is1'
$dir = Join-Path $env:LOCALAPPDATA 'Programs\ProjectGlideNative'
$link = Join-Path ([Environment]::GetFolderPath('Programs')) 'Project Glide Native Preview.lnk'
if ((Test-Path $key) -or (Test-Path $dir) -or (Test-Path $link)) { throw 'Existing install' }
$flags = '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART'
$setup = Start-Process .\dist\Glide-Native-Setup.exe $flags -Wait -PassThru
if ($setup.ExitCode) { throw 'Setup failed' }
$app = Join-Path $dir 'glide-native.exe'
try {
    if (!(Test-Path $key) -or !(Test-Path $link)) { throw 'Registration missing' }
    if (Compare-Object @('glide-native.exe','LICENSE','THIRD_PARTY_NOTICES.md','unins000.dat','unins000.exe') (Get-ChildItem $dir -Name)) { throw 'Unexpected payload' }
    $identity = & $app --version
    if ($identity -ne 'glide-native 0.6.0-preview') { throw "Unexpected identity $identity" }
    if ($LASTEXITCODE) { throw 'App failed' }
    & $app snap --tab notch --out "$PWD\dist\bar.png"
    if ($LASTEXITCODE -or !(Test-Path dist\bar-idle.png) -or !(Test-Path dist\bar-settings.png) -or !(Test-Path dist\bar-models.png) -or !(Test-Path dist\bar-voice.png) -or !(Test-Path dist\bar-your-ai.png) -or !(Test-Path dist\bar-welcome-1.png)) { throw 'Bar rendering failed' }
    $probe = Start-Process $app 'mcp --http 127.0.0.1:8787' -PassThru -RedirectStandardError "$PWD\mcp.log"
    if (!$probe.WaitForExit(5000)) { $probe.Kill(); throw 'HTTP server did not refuse startup' }
    if (!$probe.ExitCode -or !(Select-String -Path mcp.log -SimpleMatch 'HTTP MCP disabled')) { throw 'Unexpected MCP result' }
} finally {
    $remove = Start-Process "$dir\unins000.exe" $flags -Wait -PassThru
    if ($remove.ExitCode -or (Test-Path $app) -or (Test-Path $key) -or (Test-Path $link)) { throw 'Incomplete uninstall' }
}
