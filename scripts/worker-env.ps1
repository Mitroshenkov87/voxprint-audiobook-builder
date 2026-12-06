# Create the model worker's Python 3.14 environment in <worker>\.venv (Windows twin of worker-env.sh).
#   -Dev      test tools (pytest, ruff)
#   -Mdl      voxprint-common (VOXPrint MDL), pinned by commit
#   -Qwen3    Qwen3-TTS engine (torch CPU wheels; add -Cuda for CUDA 13 wheels)
#   -WorkerDir DIR  another worker folder (the installer uses this)
#   -Uv PATH  the uv program to use (the installer ships one); default: uv on PATH
[CmdletBinding()]
param(
    [switch]$Dev,
    [switch]$Mdl,
    [switch]$Qwen3,
    [switch]$Cuda,
    [string]$WorkerDir = (Join-Path (Split-Path -Parent $PSScriptRoot) 'worker'),
    [string]$Uv = 'uv'
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true

function Invoke-Uv {
    & $Uv @args
    if ($LASTEXITCODE -ne 0) { throw "uv failed (exit $LASTEXITCODE): uv $($args -join ' ')" }
}

$extras = @()
if ($Dev) { $extras += 'dev' }
if ($Mdl) { $extras += 'mdl' }
if ($Qwen3) { $extras += @('qwen3', 'mdl') }

Set-Location $WorkerDir
$py = Join-Path $WorkerDir '.venv\Scripts\python.exe'
if (-not (Test-Path $py)) { Invoke-Uv venv -q -p 3.14 .venv }
if ($Qwen3) {
    $index = if ($Cuda) { 'https://download.pytorch.org/whl/cu130' } else { 'https://download.pytorch.org/whl/cpu' }
    Invoke-Uv pip install -q -p $py --index-url $index torch==2.11.0 torchaudio==2.11.0
}
$spec = '.'
if ($extras.Count -gt 0) { $spec = ".[$((($extras | Select-Object -Unique) -join ','))]" }
Invoke-Uv pip install -q -p $py -e $spec
if ($Qwen3) { Invoke-Uv pip install -q -p $py --no-deps qwen-tts-hf==0.1.1.post1 }
[Console]::Error.WriteLine("worker environment ready: $WorkerDir\.venv")
