# --- installer.ps1: the menu the .bat shows ----------------------------------------------------
# $NapRuntimeText (the launch script's text) is set by the .bat before this runs.

$ErrorActionPreference = 'Stop'
$Host.UI.RawUI.WindowTitle = 'Napoleon: Total War - Borderless Fullscreen'

function Write-Step([string]$Text) { Write-Host "  $Text" }
function Write-Good([string]$Text) { Write-Host "  $Text" -ForegroundColor Green }
function Write-Warn([string]$Text) { Write-Host "  $Text" -ForegroundColor Yellow }
function Stop-Installer([string]$Text) { Write-Host "  $Text" -ForegroundColor Red; exit 1 }

function Wait-Until([scriptblock]$Condition, [int]$Seconds) {
    $deadline = (Get-Date).AddSeconds($Seconds)
    while (-not (& $Condition)) { if ((Get-Date) -gt $deadline) { return $false }; Start-Sleep -Milliseconds 500 }
    $true
}

function Confirm-GameClosed {
    if (-not (Get-Process -Name Napoleon -ErrorAction SilentlyContinue)) { return }
    Write-Warn 'Napoleon is running. Close the game first (it rewrites its settings when it quits).'
    Write-Step 'Waiting for it to close...'
    while (Get-Process -Name Napoleon -ErrorAction SilentlyContinue) { Start-Sleep -Milliseconds 500 }
}

# Steam rewrites its config when it exits, so it must be closed while we edit it.
# Returns $true if Steam was closed by us (so we offer to start it again).
function Close-SteamIfRunning([string]$SteamPath) {
    if (-not (Get-Process -Name steam -ErrorAction SilentlyContinue)) { return $false }
    Write-Warn 'Steam is running. It has to be closed to change the launch option.'
    $a = Read-Host '  Close Steam now? [Y/n]'
    if ($a -match '^[nN]') { return $null }
    Start-Process -FilePath (Join-Path $SteamPath 'steam.exe') -ArgumentList '-shutdown'
    Write-Step 'Waiting for Steam to close...'
    if (-not (Wait-Until { -not (Get-Process -Name steam -ErrorAction SilentlyContinue) } 90)) {
        Write-Warn 'Steam did not close within 90 seconds.'
        return $null
    }
    Start-Sleep -Seconds 2   # let it finish writing its files
    $true
}

function Update-LaunchOptions([string]$SteamPath, [scriptblock]$Change) {
    $files = @(Get-SteamConfigFiles $SteamPath)
    if ($files.Count -eq 0) { Write-Warn 'No Steam accounts found on this PC.'; return 0 }
    Write-Step 'Reading Steam settings...'
    $configs = @(foreach ($f in $files) {
        $text = [IO.File]::ReadAllText($f)
        [pscustomobject]@{ File = $f; Text = $text; Found = (Find-VdfBlock $text $script:NapAppPath 'LaunchOptions') }
    })
    # Accounts that have played the game; if none have, every account.
    $withGame = @($configs | Where-Object { $_.Found.BlockClose -ge 0 })
    if ($withGame.Count -gt 0) { $configs = $withGame }
    $n = 0
    foreach ($c in $configs) {
        $f = $c.File; $text = $c.Text
        $old = if ($c.Found.Value) { ConvertFrom-VdfString $c.Found.Value.Value } else { $null }
        $new = & $Change $old
        if ($null -eq $new) { Write-Warn "Skipped $f : another tool already uses %command% there ($old)"; continue }
        if ($new -eq $old -or ($new -eq '' -and $null -eq $old)) { $n++; continue }
        $backup = "$f.borderless-backup"
        if (-not (Test-Path -LiteralPath $backup)) { Copy-Item -LiteralPath $f -Destination $backup }
        $out = Set-VdfValue $text $script:NapAppPath 'LaunchOptions' $new $c.Found
        [IO.File]::WriteAllText($f, $out, (New-Object Text.UTF8Encoding $false))
        $n++
    }
    $n
}

function Restart-SteamIfWanted([string]$SteamPath, $WeClosedIt) {
    if ($WeClosedIt -ne $true) { return }
    $a = Read-Host '  Start Steam again? [Y/n]'
    if ($a -notmatch '^[nN]') { Start-Process -FilePath (Join-Path $SteamPath 'steam.exe') }
}

function Install-Nap([string]$SteamPath, [string]$GameDir) {
    Confirm-GameClosed
    $scriptPath = Join-Path $GameDir $script:NapScriptName
    [IO.File]::WriteAllText($scriptPath, $NapRuntimeText, (New-Object Text.UTF8Encoding $true))
    Write-Good "Launch script written: $scriptPath"

    $prefs = Get-NapPrefsPath
    if (Test-Path -LiteralPath $prefs) {
        if (-not (Test-Path -LiteralPath "$prefs.borderless-backup")) { Copy-Item -LiteralPath $prefs -Destination "$prefs.borderless-backup" }
        Write-Good 'Game settings found (they are set to windowed at each launch; backup kept).'
    } else {
        Write-Warn 'Game settings not found yet: that is fine, they are set at the first launch.'
    }

    $option = Get-NapLaunchOption $scriptPath
    if ($option.Length -gt 250) { Write-Warn "The launch option is $($option.Length) characters; Steam may cut it off near 259." }
    $closed = Close-SteamIfRunning $SteamPath
    if ($null -eq $closed) {
        Set-Clipboard -Value $option
        Write-Warn 'Steam was left open, so set the launch option by hand. It is on your clipboard:'
        Write-Host "    $option"
        Write-Step 'Steam > right-click Napoleon > Properties > General > Launch Options > paste.'
        return
    }
    $n = Update-LaunchOptions $SteamPath { param($old) Add-NapLaunchOption $old $scriptPath }
    Write-Good "Launch option set for $n Steam account(s)."
    Restart-SteamIfWanted $SteamPath $closed
    Write-Host ''
    Write-Good 'Done. Start Napoleon from Steam: it opens borderless fullscreen on your main monitor.'
}

function Uninstall-Nap([string]$SteamPath, [string]$GameDir) {
    Confirm-GameClosed
    $closed = Close-SteamIfRunning $SteamPath
    if ($null -eq $closed) {
        Write-Warn 'Steam was left open, so remove the launch option by hand:'
        Write-Step 'Steam > right-click Napoleon > Properties > General > Launch Options > clear the powershell part.'
    } else {
        $n = Update-LaunchOptions $SteamPath { param($old) Remove-NapLaunchOption $old }
        Write-Good "Launch option removed for $n Steam account(s)."
    }
    $scriptPath = Join-Path $GameDir $script:NapScriptName
    if (Test-Path -LiteralPath $scriptPath) { Remove-Item -LiteralPath $scriptPath; Write-Good 'Launch script removed.' }
    $prefs = Get-NapPrefsPath
    $was = Get-NapPref 'gfx_fullscreen' "$prefs.borderless-backup"
    if ($was) { Set-NapPrefs @{ gfx_fullscreen = $was } | Out-Null; Write-Good "Fullscreen setting put back to '$was'." }
    if ($null -ne $closed) { Restart-SteamIfWanted $SteamPath $closed }
    Write-Host ''
    Write-Good 'Uninstalled.'
}

Write-Host ''
Write-Host '  Napoleon: Total War - Borderless Fullscreen' -ForegroundColor Cyan
Write-Host '  ------------------------------------------'
$steam = Get-SteamPath
if (-not $steam) { Stop-Installer 'Steam was not found.' }
$game = Find-NapGameDir $steam
if (-not $game) { Stop-Installer 'Napoleon: Total War (Steam app 34030) was not found in any Steam library.' }
Write-Step "Game: $game"
$installed = Test-Path -LiteralPath (Join-Path $game $script:NapScriptName)
Write-Step ('Status: ' + $(if ($installed) { 'installed' } else { 'not installed' }))
Write-Host ''
Write-Step '[1] Install (or update)'
Write-Step '[2] Uninstall'
Write-Step '[Q] Quit'
$choice = Read-Host '  Choose'
switch -Regex ($choice) {
    '^1' { Install-Nap $steam $game }
    '^2' { Uninstall-Nap $steam $game }
    default { Write-Step 'Nothing changed.' }
}
exit 0
