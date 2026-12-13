# Builds dist/Napoleon-Borderless.bat, the one-file installer users double-click. It downloads the
# DLL from the latest GitHub release, so it does not need rebuilding for a new DLL version.
# Run:  powershell -ExecutionPolicy Bypass -File build.ps1
$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot
$src = Join-Path $root 'src'
$dist = Join-Path $root 'dist'
New-Item -ItemType Directory -Force -Path $dist | Out-Null
Get-ChildItem -LiteralPath $dist -File | Remove-Item

function Read-Src([string]$Name) { [IO.File]::ReadAllText((Join-Path $src $Name)).TrimEnd() + "`r`n`r`n" }

$header = @'
<# : Napoleon: Total War - Borderless Fullscreen installer. Double-click to run.
@echo off
setlocal
set "NB_SELF=%~f0"
powershell.exe -NoProfile -ExecutionPolicy Bypass -Command "iex ([IO.File]::ReadAllText($env:NB_SELF))"
echo.
pause
exit /b
#>

'@
$bat = $header + (Read-Src 'vdf.ps1') + (Read-Src 'steam.ps1') + (Read-Src 'installer.ps1')
$bat = $bat -replace "(?<!`r)`n", "`r`n"
if ($bat -match '[^\x00-\x7F]') { throw 'the .bat must be plain ASCII' }
[IO.File]::WriteAllText((Join-Path $dist 'Napoleon-Borderless.bat'), $bat, (New-Object Text.ASCIIEncoding))
Write-Host "Built: $dist\Napoleon-Borderless.bat ($($bat.Length) bytes)"
