# --- steam.ps1: finding Steam, the game and the launch option ---------------------------------

$script:NapAppId = '34030'
$script:NapScriptName = 'napoleon-borderless.ps1'
$script:NapAppPath = @('UserLocalConfigStore', 'Software', 'Valve', 'Steam', 'apps', $script:NapAppId)

function Get-SteamPath {
    $p = (Get-ItemProperty -Path 'HKCU:\Software\Valve\Steam' -Name SteamPath -ErrorAction SilentlyContinue).SteamPath
    if ($p -and (Test-Path -LiteralPath $p)) { return (Resolve-Path -LiteralPath $p).Path }
    foreach ($c in @("${env:ProgramFiles(x86)}\Steam", "$env:ProgramFiles\Steam")) { if (Test-Path -LiteralPath "$c\steam.exe") { return $c } }
    $null
}

function Get-SteamLibraries([string]$SteamPath) {
    $libs = @($SteamPath)
    $vdf = Join-Path $SteamPath 'steamapps\libraryfolders.vdf'
    if (Test-Path -LiteralPath $vdf) {
        foreach ($m in [regex]::Matches([IO.File]::ReadAllText($vdf), '"path"\s+("(?:[^"\\]|\\.)*")')) {
            $libs += (ConvertFrom-VdfString $m.Groups[1].Value)
        }
    }
    $libs | Select-Object -Unique
}

function Find-NapGameDir([string]$SteamPath) {
    foreach ($lib in Get-SteamLibraries $SteamPath) {
        $acf = Join-Path $lib "steamapps\appmanifest_$($script:NapAppId).acf"
        if (-not (Test-Path -LiteralPath $acf)) { continue }
        $m = [regex]::Match([IO.File]::ReadAllText($acf), '"installdir"\s+("(?:[^"\\]|\\.)*")')
        if (-not $m.Success) { continue }
        $dir = Join-Path $lib ('steamapps\common\' + (ConvertFrom-VdfString $m.Groups[1].Value))
        if (Test-Path -LiteralPath (Join-Path $dir 'Napoleon.exe')) { return $dir }
    }
    $null
}

# Every Steam account on this PC that has a local config.
function Get-SteamConfigFiles([string]$SteamPath) {
    Get-ChildItem -LiteralPath (Join-Path $SteamPath 'userdata') -Directory -ErrorAction SilentlyContinue |
        ForEach-Object { Join-Path $_.FullName 'config\localconfig.vdf' } |
        Where-Object { Test-Path -LiteralPath $_ }
}

# Steam on Windows needs the wrapper as a full, quoted path: a bare powershell.exe is looked for in
# the game folder and fails with "Missing game executable" (v0.1.0 bug).
function Get-NapPowerShellPath {
    Join-Path $env:SystemRoot 'System32\WindowsPowerShell\v1.0\powershell.exe'
}

# conhost --headless runs PowerShell with no window at all. -WindowStyle Hidden is not enough:
# when Windows Terminal is the default terminal it ignores it and the window stays open while the
# script watches the game (v0.1.1 test build).
function Get-NapConhostPath {
    Join-Path $env:SystemRoot 'System32\conhost.exe'
}

function Get-NapLaunchOption([string]$ScriptPath) {
    '"' + (Get-NapConhostPath) + '" --headless "' + (Get-NapPowerShellPath) + '" -nop -ep bypass -f "' + $ScriptPath + '" %command%'
}

# Removes our launch option from $Existing, in any form we have written (v0.1.0's bare
# powershell.exe, a quoted full path, or through conhost --headless), keeping anything else there.
function Remove-NapLaunchOption([string]$Existing) {
    if (-not $Existing) { return '' }
    $pattern = '(?:(?:"[^"]*\\)?conhost\.exe"?\s+--headless\s+)?(?:"[^"]*\\)?powershell\.exe"?\s+[^%]*?' +
               [regex]::Escape($script:NapScriptName) + '"\s+%command%\s*'
    ($Existing -replace $pattern, '').Trim()
}

# Our option first, then whatever else was there (those become arguments to the game).
# Returns $null when another tool already wraps the game with %command%: chaining two is not safe.
function Add-NapLaunchOption([string]$Existing, [string]$ScriptPath) {
    $others = Remove-NapLaunchOption $Existing
    if ($others -match '%command%') { return $null }
    ((Get-NapLaunchOption $ScriptPath) + ' ' + $others).Trim()
}
