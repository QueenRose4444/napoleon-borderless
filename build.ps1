# Builds dist/napoleon-borderless.ps1 (the launch script) and dist/Napoleon-Borderless.bat (the
# one-file installer users double-click). Run:  powershell -ExecutionPolicy Bypass -File build.ps1
$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot
$src = Join-Path $root 'src'
$dist = Join-Path $root 'dist'
New-Item -ItemType Directory -Force -Path $dist | Out-Null

function Read-Src([string]$Name) { [IO.File]::ReadAllText((Join-Path $src $Name)).TrimEnd() + "`r`n`r`n" }

$runtime = "# Napoleon: Total War - borderless fullscreen on the main monitor. Built from src/ by build.ps1.`r`n`r`n" +
    (Read-Src 'prefs.ps1') + (Read-Src 'window.ps1') + (Read-Src 'runtime.ps1')
$runtime = $runtime -replace "(?<!`r)`n", "`r`n"
if ($runtime -match '#>') { throw 'runtime text must not contain #> (it is embedded in a block comment)' }
[IO.File]::WriteAllText((Join-Path $dist 'napoleon-borderless.ps1'), $runtime, (New-Object Text.UTF8Encoding $true))

$header = @'
<# : Napoleon: Total War - Borderless Fullscreen installer. Double-click to run.
@echo off
setlocal
set "NB_SELF=%~f0"
powershell.exe -NoProfile -ExecutionPolicy Bypass -Command "$t=[IO.File]::ReadAllText($env:NB_SELF); $m=[regex]::Match($t,'(?s)<#RUNTIME\r?\n(.*?)\r?\nRUNTIME[#]>'); $NapRuntimeText=$m.Groups[1].Value; iex $t"
echo.
pause
exit /b
#>

'@
$bat = $header + (Read-Src 'prefs.ps1') + (Read-Src 'vdf.ps1') + (Read-Src 'steam.ps1') + (Read-Src 'installer.ps1') +
    "<#RUNTIME`r`n" + $runtime.TrimEnd() + "`r`nRUNTIME#>`r`n"
$bat = $bat -replace "(?<!`r)`n", "`r`n"
if ($bat -match '[^\x00-\x7F]') { throw 'the .bat must be plain ASCII' }
[IO.File]::WriteAllText((Join-Path $dist 'Napoleon-Borderless.bat'), $bat, (New-Object Text.ASCIIEncoding))
Write-Host "Built: $dist\Napoleon-Borderless.bat ($($bat.Length) bytes) and napoleon-borderless.ps1"
