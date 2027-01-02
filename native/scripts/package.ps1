$ErrorActionPreference = 'Stop'
Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    $build = [uint16]$env:GITHUB_RUN_NUMBER
    cargo rustc --locked --release -p buadive-app --bin buadive -- -C target-feature=+crt-static
    if ($LASTEXITCODE) { throw 'Release build failed' }
    & "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe" "/DPreviewBuild=$build" scripts\glide.iss
    if ($LASTEXITCODE) { throw 'Installer build failed' }
    $hash = Get-FileHash dist\GlideForth-Setup.exe -Algorithm SHA256
    "$($hash.Hash)  GlideForth-Setup.exe" | Set-Content dist\SHA256SUMS
} finally {
    Pop-Location
}
