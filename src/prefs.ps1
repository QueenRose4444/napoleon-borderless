# --- prefs.ps1: the game's own settings file -------------------------------------------------
# %APPDATA%\The Creative Assembly\Napoleon\scripts\preferences.script.txt, UTF-16 LE with a BOM.
# Lines look like:  gfx_fullscreen true; # gfx_fullscreen <bool>, ... #
# The game writes this file when it quits, so edit it only while the game is closed.

function Get-NapPrefsPath {
    Join-Path $env:APPDATA 'The Creative Assembly\Napoleon\scripts\preferences.script.txt'
}

# Sets each key in $Values (hashtable key -> value text) on its existing line. Keys that are not in
# the file are left alone. Returns $true if the file was found.
function Set-NapPrefs([hashtable]$Values, [string]$Path = (Get-NapPrefsPath)) {
    if (-not (Test-Path -LiteralPath $Path)) { return $false }
    $text = [IO.File]::ReadAllText($Path, [Text.Encoding]::Unicode)
    $new = $text
    foreach ($k in $Values.Keys) {
        $pattern = '(?m)^(\s*' + [regex]::Escape($k) + '\s+)[^;\r\n]*;'
        $v = [string]$Values[$k]
        $new = [regex]::Replace($new, $pattern, { param($m) $m.Groups[1].Value + $v + ';' })
    }
    if ($new -ne $text) { [IO.File]::WriteAllText($Path, $new, [Text.Encoding]::Unicode) }
    return $true
}

function Get-NapPref([string]$Key, [string]$Path = (Get-NapPrefsPath)) {
    if (-not (Test-Path -LiteralPath $Path)) { return $null }
    $text = [IO.File]::ReadAllText($Path, [Text.Encoding]::Unicode)
    $m = [regex]::Match($text, '(?m)^\s*' + [regex]::Escape($Key) + '\s+([^;\r\n]*);')
    if ($m.Success) { $m.Groups[1].Value.Trim() } else { $null }
}
