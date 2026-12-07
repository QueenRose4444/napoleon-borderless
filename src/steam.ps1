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

function Get-NapLaunchOption([string]$ScriptPath) {
    'powershell.exe -WindowStyle Hidden -ExecutionPolicy Bypass -File "' + $ScriptPath + '" %command%'
}

# Removes our launch option from $Existing, keeping anything else that was there.
function Remove-NapLaunchOption([string]$Existing) {
    if (-not $Existing) { return '' }
    ($Existing -replace ('powershell\.exe\s+[^%]*?' + [regex]::Escape($script:NapScriptName) + '"\s+%command%\s*'), '').Trim()
}

# Our option first, then whatever else was there (those become arguments to the game).
# Returns $null when another tool already wraps the game with %command%: chaining two is not safe.
function Add-NapLaunchOption([string]$Existing, [string]$ScriptPath) {
    $others = Remove-NapLaunchOption $Existing
    if ($others -match '%command%') { return $null }
    ((Get-NapLaunchOption $ScriptPath) + ' ' + $others).Trim()
}
