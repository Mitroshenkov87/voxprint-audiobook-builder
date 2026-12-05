# Gathers what the installer script needs into target\installer-tools: uv.exe (pinned release, checked against
# its published SHA-256) and the legal texts as UTF-8 with a byte-order mark (Inno Setup shows those correctly).
[CmdletBinding()]
param([string]$UvVersion = '0.13.8')
$ErrorActionPreference = 'Stop'
$root = Resolve-Path (Join-Path $PSScriptRoot '..\..')
$out = Join-Path $root 'target\installer-tools'
New-Item -ItemType Directory -Force -Path $out | Out-Null

$base = "https://github.com/astral-sh/uv/releases/download/$UvVersion"
$zip = Join-Path $out 'uv.zip'
Invoke-WebRequest "$base/uv-x86_64-pc-windows-msvc.zip" -OutFile $zip
$sum = (Invoke-WebRequest "$base/uv-x86_64-pc-windows-msvc.zip.sha256").Content
if ($sum -is [byte[]]) { $sum = [Text.Encoding]::ASCII.GetString($sum) }
$expected = ($sum.Trim() -split '\s+')[0]
$actual = (Get-FileHash $zip -Algorithm SHA256).Hash
if ($actual -ne $expected.ToUpper()) { throw "uv checksum mismatch: $actual vs $expected" }
Expand-Archive $zip -DestinationPath (Join-Path $out 'uv') -Force
Copy-Item (Join-Path $out 'uv\uv.exe') (Join-Path $out 'uv.exe') -Force

$bom = New-Object Text.UTF8Encoding $true
[IO.File]::WriteAllText((Join-Path $out 'EULA.txt'), [IO.File]::ReadAllText((Join-Path $root 'docs\legal\EULA-audiobook-builder.txt')), $bom)
[IO.File]::WriteAllText((Join-Path $out 'THIRD_PARTY_NOTICES.txt'), [IO.File]::ReadAllText((Join-Path $root 'THIRD_PARTY_NOTICES.md')), $bom)
Write-Host "installer tools ready in $out"
