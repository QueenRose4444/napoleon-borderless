# Builds dist/Napoleon-Borderless.bat, the one-file installer users double-click. It downloads the
# DLL from the latest GitHub release, so it does not need rebuilding for a new DLL version.
# Also builds dist/Napoleon-Borderless-TEST.bat: the same installer in test mode (newest pre-release,
# with a backup it can go back to), and dist/Napoleon-Network-TEST.bat: the TEST one with the window
# fixes switched off in the installed ini (network fixes only).
# Run:  powershell -ExecutionPolicy Bypass -File build.ps1
$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot
$src = Join-Path $root 'src'
$dist = Join-Path $root 'dist'
New-Item -ItemType Directory -Force -Path $dist | Out-Null
Get-ChildItem -LiteralPath $dist -File | Remove-Item

function Read-Src([string]$Name) { [IO.File]::ReadAllText((Join-Path $src $Name)).TrimEnd() + "`r`n`r`n" }

$header = @'
<# : Napoleon: Total War - Borderless Fullscreen installer{0}. Double-click to run.
@echo off
setlocal
set "NB_SELF=%~f0"
powershell.exe -NoProfile -ExecutionPolicy Bypass -Command "iex ([IO.File]::ReadAllText($env:NB_SELF))"
echo.
pause
exit /b
#>

'@

# All .bat files come from the same sources; the test ones only set flags in front of the installer.
foreach ($variant in @(
        @{ Name = 'Napoleon-Borderless.bat'; Flag = ''; Label = '' },
        @{ Name = 'Napoleon-Borderless-TEST.bat'; Flag = "`$script:NapTest = `$true`r`n`r`n"; Label = ' (TEST BUILD)' },
        @{ Name = 'Napoleon-Network-TEST.bat'; Flag = "`$script:NapTest = `$true`r`n`$script:NapNoWindow = `$true`r`n`r`n"; Label = ' (TEST BUILD, network fixes only)' })) {
    $bat = ($header -f $variant.Label) + (Read-Src 'vdf.ps1') + (Read-Src 'steam.ps1') + $variant.Flag + (Read-Src 'installer.ps1')
    $bat = $bat -replace "(?<!`r)`n", "`r`n"
    if ($bat -match '[^\x00-\x7F]') { throw "$($variant.Name) must be plain ASCII" }
    [IO.File]::WriteAllText((Join-Path $dist $variant.Name), $bat, (New-Object Text.ASCIIEncoding))
    Write-Host "Built: $dist\$($variant.Name) ($($bat.Length) bytes)"
}
