# --- installer.ps1: the menu the .bat shows ----------------------------------------------------
# Installs napoleon-fixes (dinput8.dll + napoleon-fixes.ini) into the game folder from the latest
# GitHub release, checking its SHA-256. Also removes the old v0.1.x launch-option method.

$ErrorActionPreference = 'Stop'
$Host.UI.RawUI.WindowTitle = 'Napoleon: Total War - Borderless Fullscreen'
$script:NapRepo = 'QueenRose4444/napoleon-borderless'
$script:NapDll = 'dinput8.dll'
$script:NapIni = 'napoleon-fixes.ini'
$script:NapLog = 'napoleon-fixes.log'
$script:NapVersionFile = 'napoleon-fixes.version'
$script:NapOtherDllBackup = 'dinput8.dll.other-mod-backup'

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
    Write-Warn 'Napoleon is running. Close the game first.'
    Write-Step 'Waiting for it to close...'
    while (Get-Process -Name Napoleon -ErrorAction SilentlyContinue) { Start-Sleep -Milliseconds 500 }
    Start-Sleep -Seconds 1
}

# True when the file is our DLL (it carries its own name), false for another mod's dinput8.dll.
function Test-OurDll([string]$Path) {
    if (-not (Test-Path -LiteralPath $Path)) { return $false }
    [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($Path)).Contains('napoleon-fixes')
}

function Get-InstalledVersion([string]$GameDir) {
    $f = Join-Path $GameDir $script:NapVersionFile
    if (Test-Path -LiteralPath $f) { return ([IO.File]::ReadAllText($f)).Trim() }
    if (Test-OurDll (Join-Path $GameDir $script:NapDll)) { return 'installed (version unknown)' }
    $null
}

# ---- the old v0.1.x method: a Steam launch option running napoleon-borderless.ps1 ----------------

function Test-OldLaunchOption([string]$SteamPath) {
    foreach ($f in Get-SteamConfigFiles $SteamPath) {
        if ([IO.File]::ReadAllText($f).Contains($script:NapScriptName)) { return $true }
    }
    $false
}

# Steam rewrites its config when it exits, so it must be closed while we edit it.
function Invoke-WithSteamClosed([string]$SteamPath, [scriptblock]$Action) {
    if (-not (Get-Process -Name steam -ErrorAction SilentlyContinue)) { & $Action; return $true }
    Write-Warn 'Steam has to restart to remove the old launch option.'
    $a = Read-Host '  Restart Steam now? [Y/n]'
    if ($a -match '^[nN]') { return $false }
    $steamExe = Join-Path $SteamPath 'steam.exe'
    Start-Process -FilePath $steamExe -ArgumentList '-shutdown'
    Write-Step 'Waiting for Steam to close...'
    if (-not (Wait-Until { -not (Get-Process -Name steam -ErrorAction SilentlyContinue) } 90)) {
        Write-Warn 'Steam did not close within 90 seconds.'
        return $false
    }
    Start-Sleep -Seconds 2   # let it finish writing its files
    & $Action
    Write-Step 'Starting Steam...'
    Start-Process -FilePath $steamExe
    $true
}

function Remove-OldLaunchOptions([string]$SteamPath) {
    $n = 0
    foreach ($f in Get-SteamConfigFiles $SteamPath) {
        $text = [IO.File]::ReadAllText($f)
        $found = Find-VdfBlock $text $script:NapAppPath 'LaunchOptions'
        if (-not $found.Value) { continue }
        $old = ConvertFrom-VdfString $found.Value.Value
        $new = Remove-NapLaunchOption $old
        if ($new -eq $old) { continue }
        $backup = "$f.borderless-backup"
        if (-not (Test-Path -LiteralPath $backup)) { Copy-Item -LiteralPath $f -Destination $backup }
        $out = Set-VdfValue $text $script:NapAppPath 'LaunchOptions' $new $found
        [IO.File]::WriteAllText($f, $out, (New-Object Text.UTF8Encoding $false))
        $n++
    }
    $n
}

function Remove-OldMethod([string]$SteamPath, [string]$GameDir) {
    # Only the launch option needs Steam closed; a leftover script file is just deleted.
    if (Test-OldLaunchOption $SteamPath) {
        Write-Host ''
        Write-Warn 'The older version (a Steam launch option) is still set up. It is not needed any more.'
        $done = Invoke-WithSteamClosed $SteamPath {
            $n = Remove-OldLaunchOptions $SteamPath
            Write-Good "Old launch option removed ($n Steam account(s))."
        }
        if (-not $done) {
            Write-Warn 'Steam was left open, so remove it by hand:'
            Write-Step 'Steam > right-click Napoleon > Properties > General > Launch Options > delete the conhost/powershell text.'
        }
    }
    $oldScript = Join-Path $GameDir $script:NapScriptName
    if (Test-Path -LiteralPath $oldScript) { Remove-Item -LiteralPath $oldScript; Write-Good "Removed $($script:NapScriptName)." }
}

# ---- download ----------------------------------------------------------------------------------

function Get-LatestRelease {
    # Windows PowerShell 5.1 may default to TLS 1.0, which GitHub refuses.
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
    $headers = @{ 'User-Agent' = 'napoleon-borderless-installer'; 'Accept' = 'application/vnd.github+json' }
    try {
        $rel = Invoke-RestMethod -Uri "https://api.github.com/repos/$($script:NapRepo)/releases/latest" -Headers $headers
    } catch {
        Stop-Installer "Could not reach GitHub to download the latest version: $($_.Exception.Message)"
    }
    $zip = $rel.assets | Where-Object { $_.name -like 'napoleon-fixes-*.zip' } | Select-Object -First 1
    $sha = $rel.assets | Where-Object { $_.name -eq "$($zip.name).sha256" } | Select-Object -First 1
    if (-not $zip -or -not $sha) { Stop-Installer "The latest release ($($rel.tag_name)) has no napoleon-fixes zip and checksum." }
    [pscustomobject]@{ Tag = $rel.tag_name; Zip = $zip; Sha = $sha }
}

# Downloads, checks the SHA-256 and unpacks. Returns the folder with the files.
function Get-ReleaseFiles($Release) {
    $tmp = Join-Path ([IO.Path]::GetTempPath()) ('napoleon-borderless-' + [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $tmp | Out-Null
    $zipPath = Join-Path $tmp $Release.Zip.name
    $headers = @{ 'User-Agent' = 'napoleon-borderless-installer' }
    Write-Step "Downloading $($Release.Zip.name)..."
    $ProgressPreference = 'SilentlyContinue'
    Invoke-WebRequest -Uri $Release.Zip.browser_download_url -OutFile $zipPath -Headers $headers -UseBasicParsing
    # GitHub serves the .sha256 as application/octet-stream, so save it and read it as text.
    $shaPath = Join-Path $tmp $Release.Sha.name
    Invoke-WebRequest -Uri $Release.Sha.browser_download_url -OutFile $shaPath -Headers $headers -UseBasicParsing
    $want = ([IO.File]::ReadAllText($shaPath).Trim() -split '\s+')[0]
    $got = (Get-FileHash -Algorithm SHA256 -LiteralPath $zipPath).Hash
    if ($got -ne $want.ToUpper()) { Stop-Installer "Download check failed (SHA-256 $got, expected $want). Nothing was changed." }
    Write-Good 'Download checked (SHA-256 matches).'
    $out = Join-Path $tmp 'files'
    Expand-Archive -LiteralPath $zipPath -DestinationPath $out
    if (-not (Test-Path -LiteralPath (Join-Path $out $script:NapDll))) { Stop-Installer 'The download has no dinput8.dll. Nothing was changed.' }
    $out
}

# ---- menu actions ------------------------------------------------------------------------------

function Install-Nap([string]$SteamPath, [string]$GameDir) {
    Confirm-GameClosed
    $rel = Get-LatestRelease
    Write-Step "Latest version: $($rel.Tag)"
    $files = Get-ReleaseFiles $rel

    $dll = Join-Path $GameDir $script:NapDll
    if ((Test-Path -LiteralPath $dll) -and -not (Test-OurDll $dll)) {
        Write-Warn 'Another mod already uses a dinput8.dll in the game folder. Only one can be there.'
        $a = Read-Host '  Replace it? It is kept as dinput8.dll.other-mod-backup [y/N]'
        if ($a -notmatch '^[yY]') { Write-Step 'Nothing changed.'; return }
        Copy-Item -LiteralPath $dll -Destination (Join-Path $GameDir $script:NapOtherDllBackup) -Force
    }
    Copy-Item -LiteralPath (Join-Path $files $script:NapDll) -Destination $dll -Force
    Write-Good "Installed $($script:NapDll)."

    $ini = Join-Path $GameDir $script:NapIni
    if (Test-Path -LiteralPath $ini) {
        Write-Good "Kept your settings ($($script:NapIni))."
    } else {
        Copy-Item -LiteralPath (Join-Path $files $script:NapIni) -Destination $ini
        Write-Good "Installed $($script:NapIni) (settings, open it in Notepad)."
    }
    [IO.File]::WriteAllText((Join-Path $GameDir $script:NapVersionFile), $rel.Tag)
    Remove-Item -LiteralPath (Split-Path $files) -Recurse -Force -ErrorAction SilentlyContinue

    Remove-OldMethod $SteamPath $GameDir
    Write-Host ''
    Write-Good 'Done. Start Napoleon as usual.'
    Write-Step 'In Options > Graphics use Fullscreen, or Windowed at your monitor''s resolution:'
    Write-Step 'both are now borderless, and alt-tab no longer pauses the game.'
}

function Uninstall-Nap([string]$SteamPath, [string]$GameDir) {
    Confirm-GameClosed
    $dll = Join-Path $GameDir $script:NapDll
    if (Test-OurDll $dll) {
        Remove-Item -LiteralPath $dll
        Write-Good "Removed $($script:NapDll)."
        $other = Join-Path $GameDir $script:NapOtherDllBackup
        if (Test-Path -LiteralPath $other) { Move-Item -LiteralPath $other -Destination $dll; Write-Good 'Put the other mod''s dinput8.dll back.' }
    } elseif (Test-Path -LiteralPath $dll) {
        Write-Warn 'The dinput8.dll in the game folder belongs to another mod: left alone.'
    }
    foreach ($f in @($script:NapIni, $script:NapLog, $script:NapVersionFile)) {
        $p = Join-Path $GameDir $f
        if (Test-Path -LiteralPath $p) { Remove-Item -LiteralPath $p }
    }
    Remove-OldMethod $SteamPath $GameDir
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
$installed = Get-InstalledVersion $game
Write-Step ('Installed: ' + $(if ($installed) { $installed } else { 'no' }))
Write-Host ''
Write-Step '[1] Install or update (downloads the latest version)'
Write-Step '[2] Uninstall'
Write-Step '[3] Open the game folder'
Write-Step '[Q] Quit'
$choice = Read-Host '  Choose'
switch -Regex ($choice) {
    '^1' { Install-Nap $steam $game }
    '^2' { Uninstall-Nap $steam $game }
    '^3' { Start-Process explorer.exe -ArgumentList "`"$game`"" }
    default { Write-Step 'Nothing changed.' }
}
exit 0
