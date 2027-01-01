# Interactive desktop required. No network, microphone or cloud provider needed.
[CmdletBinding()]
param(
    [string]$App = "$env:LOCALAPPDATA\Programs\ProjectGlideNative\glide-native.exe",
    [switch]$Handy
)
$ErrorActionPreference = 'Stop'
if (!(Test-Path -LiteralPath $App -PathType Leaf)) { throw "Missing executable $App" }
$dir = New-Item -ItemType Directory -Path (Join-Path $env:TEMP ("GlideForth-check-" + [guid]::NewGuid()))
Write-Host "Evidence in $dir"

function Invoke-GlideCheck([string]$Name, [string]$Arguments) {
    $log = Join-Path $dir "$Name.txt"
    $errLog = Join-Path $dir "$Name-errors.txt"
    # Hidden startup can leave the child sandbox invisible to UI Automation.
    $process = Start-Process -FilePath $App -ArgumentList $Arguments -Wait -PassThru -RedirectStandardOutput $log -RedirectStandardError $errLog
    if ($process.ExitCode -ne 0) { throw "$Name failed. Inspect $log and $errLog" }
    Get-Content -LiteralPath $log -Raw
}

$arena = Invoke-GlideCheck 'arena' 'arena --trials 15 --live'
$live = ($arena -split '## Dive Arena Live Win32 Sandbox Fixtures', 2)[1]
if (!$live -or $arena -notmatch 'ALL PASSED' -or ([regex]::Matches($live, '\[PASS\]')).Count -lt 3 -or $arena -match '\[FAIL\]') {
    throw 'Incomplete replay or fixture evidence'
}
$live -split '\r?\n' | Select-String '\[PASS\]'
if (!$Handy) { return }

$cache = "$env:USERPROFILE\.cache\huggingface\hub\models--handy-computer--parakeet-tdt-0.6b-v3-gguf\snapshots"
$model = Get-ChildItem "$cache\*\parakeet-tdt-0.6b-v3-Q8_0.gguf" -File | Where-Object {
    (Get-FileHash -LiteralPath $_.FullName).Hash -eq '5859F77944EFCD8EAFA23A6350731960B2B55B2203DF51F319665C807D802CC7'
} | Select-Object -First 1
if (!$model) { throw 'No verified Handy Parakeet TDT v3 Q8_0 file in the default cache' }
$wav = Join-Path $dir 'example.wav'
$stream = New-Object -ComObject SAPI.SpFileStream
$stream.Format.Type = 18
$stream.Open($wav, 3, $false)
try {
    $speaker = New-Object -ComObject SAPI.SpVoice
    $speaker.AudioOutputStream = $stream
    [void]$speaker.Speak('Open the calculator and multiply twenty five by four.')
} finally { $stream.Close() }
$speech = Invoke-GlideCheck 'speech' ('test-stt --model "{0}" --wav "{1}"' -f $model.FullName, $wav)
if ($speech -notmatch 'FINAL: "Open the calculator and multiply (25|twenty[ -]five) by (4|four)\.?"') {
    throw 'Unexpected transcription. Review speech.txt and the local SAPI voice.'
}
Write-Host 'Verified Handy streaming transcription'
