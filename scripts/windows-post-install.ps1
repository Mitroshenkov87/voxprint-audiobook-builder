# Runs once after the files are copied (the installer calls it; you can also run it again to repair or to add
# the engine or models later). Windows twin of the second half of scripts/install-linux.sh.
#   -InstallDir DIR  the folder the program is installed in (default: the folder above this script)
#   -Engine none|cpu|cuda   Qwen3-TTS engine into the worker environment (torch CPU or CUDA 13 wheels)
#   -Models base,ru  models to fetch through VOXPrint MDL: base = narrator model + four ready voices,
#                    ru = optional Russian narration model + stress data
#   -PauseOnError    keep the console open after a failure (the installer sets it)
#   -Lang en|ru      interface language to start in (kept when a choice already exists)
[CmdletBinding()]
param(
    [string]$InstallDir = (Split-Path -Parent $PSScriptRoot),
    [ValidateSet('none', 'cpu', 'cuda')][string]$Engine = 'none',
    [string[]]$Models = @(),
    [ValidateSet('', 'en', 'ru')][string]$Lang = '',
    [string]$Version = '0.1.0',
    [switch]$PauseOnError
)
$ErrorActionPreference = 'Stop'
$Models = @($Models | ForEach-Object { $_ -split ',' } | Where-Object { $_ -and $_ -ne 'none' })
try {
$worker = Join-Path $InstallDir 'share\worker'
$uv = Join-Path $InstallDir 'tools\uv.exe'
$say = { param($m) Write-Host $m }

& $say "Setting up the model worker (Python 3.14, this needs the internet) ..."
$envArgs = @{ WorkerDir = $worker; Uv = $uv; Mdl = $true }
if ($Engine -ne 'none') { $envArgs.Qwen3 = $true }
if ($Engine -eq 'cuda') { $envArgs.Cuda = $true }
& (Join-Path $InstallDir 'scripts\worker-env.ps1') @envArgs

$mdl = Join-Path $worker '.venv\Scripts\voxprint-mdl.exe'
$descriptor = Join-Path $InstallDir 'mdl.json'
& $mdl register --app audiobook-builder --path $InstallDir --display-name 'VOXPrint AI Audiobook Builder' `
    --version $Version --descriptor $descriptor
if ($LASTEXITCODE -ne 0) { throw "voxprint-mdl register failed (exit $LASTEXITCODE)" }

# The audio converter (ffmpeg, LGPL build) is always fetched: MP3, FLAC and M4B export need it.
$wanted = @('ffmpeg-win')
if ($Models -contains 'base') {
    $wanted += @('qwen3-tts-1.7b-base')
    $wanted += @('voice-seremet', 'voice-chulsky', 'voice-tovarisch', 'voice-ponomarenko', 'voice-solokha', 'voice-xenium5', 'voice-chenevert', 'voice-gurzynski', 'voice-tucker', 'voice-neilson', 'voice-carlyle', 'voice-smallheer')
}
if ($Models -contains 'ru') { $wanted += @('qwen3-tts-1.7b-ru-stress', 'ruaccent-turbo2') }
if ($wanted.Count -gt 0) {
    & $say "Downloading models through VOXPrint MDL (several GB) ..."
    $ensure = @('ensure', '--app-manifest', $descriptor)
    foreach ($id in $wanted) { $ensure += @('--model', $id) }
    # A fresh Windows keeps only a few roots in its store (CryptoAPI fetches the rest lazily, OpenSSL never asks),
    # so downloads fail with CERTIFICATE_VERIFY_FAILED. Use certifi's bundle unless the user set one.
    $bundle = Join-Path $worker '.venv\Lib\site-packages\certifi\cacert.pem'
    if (-not $env:SSL_CERT_FILE -and (Test-Path $bundle)) { $env:SSL_CERT_FILE = $bundle }
    & $mdl @ensure
    if ($LASTEXITCODE -ne 0) { throw "model download failed (exit $LASTEXITCODE); run this script again to retry" }
}

# The language the program starts in; Settings and the View menu change it later. An existing choice is kept.
if ($Lang -ne '') {
    $config = if ($env:VXA_CONFIG_DIR) { $env:VXA_CONFIG_DIR } else { Join-Path $env:APPDATA 'voxprint-audiobook' }
    $file = Join-Path $config 'ui.json'
    if (-not (Test-Path $file)) {
        New-Item -ItemType Directory -Force -Path $config | Out-Null
        [IO.File]::WriteAllText($file, "{ `"language`": `"$Lang`" }`n", (New-Object Text.UTF8Encoding $false))
    }
}
& $say "Done."
} catch {
    Write-Host "ERROR: $($_.Exception.Message)" -ForegroundColor Red
    if ($PauseOnError) { Read-Host 'Press Enter to close' | Out-Null }
    exit 1
}
