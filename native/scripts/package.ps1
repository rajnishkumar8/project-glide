$ErrorActionPreference = 'Stop'
Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    cargo rustc --locked --release -p buadive-app --bin buadive -- -C target-feature=+crt-static
    if ($LASTEXITCODE) { throw 'Release build failed' }
    & "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe" scripts\glide.iss
    if ($LASTEXITCODE) { throw 'Installer build failed' }
    $hash = Get-FileHash dist\Glide-Native-Setup.exe -Algorithm SHA256
    "$($hash.Hash)  Glide-Native-Setup.exe" | Set-Content dist\SHA256SUMS
} finally {
    Pop-Location
}
