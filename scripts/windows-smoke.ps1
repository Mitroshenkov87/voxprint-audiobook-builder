# Model-free smoke of an installed (or built) program on Windows: the CLI and the headless UI each narrate a
# sample with the mock engine. Windows twin of scripts/thin-smoke.sh.
#   -InstallDir DIR   an installed program (bin\, share\worker\ ...)
#   -BinDir DIR       or a folder with the two built .exe (use with VXA_WORKER_DIR set)
[CmdletBinding()]
param([string]$InstallDir = '', [string]$BinDir = '')
$ErrorActionPreference = 'Stop'
if ($InstallDir) { $BinDir = Join-Path $InstallDir 'bin' }
$cli = Join-Path $BinDir 'voxprint-audiobook.exe'
$ui = Join-Path $BinDir 'voxprint-audiobook-ui.exe'
$tmp = Join-Path ([IO.Path]::GetTempPath()) ("vxa-smoke-" + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $tmp | Out-Null
$env:VXA_CONFIG_DIR = Join-Path $tmp 'config'
$env:VOXPRINT_HOME = Join-Path $tmp 'home'
$env:VXA_ENGINE = 'mock'
try {
    & $cli --version
    if ($LASTEXITCODE -ne 0) { throw 'CLI --version failed' }
    $list = (& $cli --json model list | Select-Object -Last 1) | ConvertFrom-Json
    if (-not $list.ok) { throw "model list not ok: $list" }
    # The text model's runtime on Windows is the -win llama.cpp build (programs + CUDA runtime files).
    $needs = (& $cli --json model needs --feature llm:cuda | Select-Object -Last 1) | ConvertFrom-Json
    if (-not ($needs.parts | Where-Object { $_.id -eq 'llama-cpp-cuda-win' })) { throw "llm:cuda does not ask for llama-cpp-cuda-win: $($needs | ConvertTo-Json -Depth 4)" }
    if ($list.models | Where-Object { $_.id -eq 'llama-cpp-cuda' }) { throw 'the Linux llama.cpp runtime is listed on Windows' }
    if (-not ($list.models | Where-Object { $_.id -eq 'ffmpeg-win' })) { throw 'the Windows ffmpeg download (ffmpeg-win) is not listed' }
    $text = 'Добрый день. Это проверка.'
    $out = (& $cli --engine mock --json narrate sample --voice seremet --text $text --out (Join-Path $tmp 'cli.wav') | Select-Object -Last 1)
    Write-Host $out
    if ($LASTEXITCODE -ne 0) { throw 'CLI narrate sample failed' }

    $proj = Join-Path $tmp 'proj'
    $uiWav = (Join-Path $tmp 'ui.wav') -replace '\\', '/'
    $steps = @(
        @{ cli = 'project create'; args = @{ dir = ($proj -replace '\\', '/'); title = 'Smoke' } },
        @{ cli = 'voice pick'; args = @{ id = 'solokha' } },
        @{ cli = 'narrate sample'; args = @{ voice = 'solokha'; text = $text; out = $uiWav } }
    )
    $script = Join-Path $tmp 'script.json'
    [IO.File]::WriteAllText($script, ($steps | ConvertTo-Json -Depth 5), (New-Object Text.UTF8Encoding $false))
    $log = Join-Path $tmp 'ui.out.txt'
    $p = Start-Process $ui -Wait -PassThru -RedirectStandardOutput $log -RedirectStandardError (Join-Path $tmp 'ui.err.txt') `
        -ArgumentList '--engine', 'mock', '--project', "`"$proj`"", '--script', "`"$script`"", '--exit-when-done'
    Get-Content $log -ErrorAction SilentlyContinue | Select-Object -Last 5
    if ($p.ExitCode -ne 0) { Get-Content (Join-Path $tmp 'ui.err.txt') -ErrorAction SilentlyContinue; throw "UI script exit code $($p.ExitCode)" }

    $check = Join-Path (Split-Path -Parent $PSScriptRoot) 'scripts\check_wav.py'
    & python $check (Join-Path $tmp 'cli.wav') (Join-Path $tmp 'ui.wav')
    if ($LASTEXITCODE -ne 0) { throw 'wav check failed' }
    Write-Host 'windows smoke ok'
} finally {
    Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
}
