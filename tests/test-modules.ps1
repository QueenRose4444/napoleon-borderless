# Tests the VDF, prefs and launch-option modules on copies. Never touches the real files.
# Run:  powershell -ExecutionPolicy Bypass -File tests\test-modules.ps1 [path to a localconfig.vdf to copy] [path to a prefs file to copy]
param([string]$RealVdf, [string]$RealPrefs)
$ErrorActionPreference = 'Stop'
$src = Join-Path (Split-Path $PSScriptRoot) 'src'
. (Join-Path $src 'prefs.ps1'); . (Join-Path $src 'vdf.ps1'); . (Join-Path $src 'steam.ps1')
$fail = 0
function Check([string]$Name, [bool]$Ok) { if ($Ok) { Write-Host "ok   $Name" } else { Write-Host "FAIL $Name" -ForegroundColor Red; $script:fail++ } }
$tmp = Join-Path ([IO.Path]::GetTempPath()) ("nap-test-" + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $tmp | Out-Null
$path = $script:NapAppPath
$sp = 'D:\Steam Library\steamapps\common\Napoleon Total War\napoleon-borderless.ps1'

# 1. A small synthetic config: app block exists without LaunchOptions.
$t = "`"UserLocalConfigStore`"`n{`n`t`"Software`"`n`t{`n`t`t`"Valve`"`n`t`t{`n`t`t`t`"Steam`"`n`t`t`t{`n`t`t`t`t`"apps`"`n`t`t`t`t{`n`t`t`t`t`t`"34030`"`n`t`t`t`t`t{`n`t`t`t`t`t`t`"Playtime`"`t`t`"6`"`n`t`t`t`t`t}`n`t`t`t`t}`n`t`t`t}`n`t`t}`n`t}`n}`n"
$opt = Add-NapLaunchOption $null $sp
$t2 = Set-VdfValue $t $path 'LaunchOptions' $opt
Check 'insert into existing app block reads back' ((Get-VdfValue $t2 $path 'LaunchOptions') -eq $opt)
Check 'inserted line is escaped VDF' ($t2.Contains('"LaunchOptions"		"\"' + ((Get-NapConhostPath) -replace '\\', '\\') + '\" --headless \"' + ((Get-NapPowerShellPath) -replace '\\', '\\') + '\" -nop -ep bypass -f \"D:\\Steam Library\\'))
Check 'inserted at the right indent' ($t2.Contains("`n`t`t`t`t`t`t`"LaunchOptions`""))
Check 'other values untouched' ((Get-VdfValue $t2 $path 'Playtime') -eq '6')
$t3 = Set-VdfValue $t2 $path 'LaunchOptions' 'x'
Check 'replace existing value' ((Get-VdfValue $t3 $path 'LaunchOptions') -eq 'x' -and $t3.Length -eq ($t2.Length - (ConvertTo-VdfString $opt).Length + 3))

# 2. App block missing: created inside apps.
$noApp = $t -replace '(?s)\t+"34030".*?\t+\}\n', ''
$t4 = Set-VdfValue $noApp $path 'LaunchOptions' $opt
Check 'create missing app block' ((Get-VdfValue $t4 $path 'LaunchOptions') -eq $opt)

# 3. Launch option merge / removal.
Check 'keep other options' ((Add-NapLaunchOption '-nopause' $sp) -eq ((Get-NapLaunchOption $sp) + ' -nopause'))
Check 'reinstall does not duplicate' ((Add-NapLaunchOption ((Get-NapLaunchOption $sp) + ' -nopause') $sp) -eq ((Get-NapLaunchOption $sp) + ' -nopause'))
Check 'refuse to chain another %command% tool' ($null -eq (Add-NapLaunchOption '"C:\x\other.exe" %command%' $sp))
Check 'remove leaves the others' ((Remove-NapLaunchOption ((Get-NapLaunchOption $sp) + ' -nopause')) -eq '-nopause')
Check 'remove of only ours is empty' ((Remove-NapLaunchOption (Get-NapLaunchOption $sp)) -eq '')
$v010 = 'powershell.exe -WindowStyle Hidden -ExecutionPolicy Bypass -File "' + $sp + '" %command%'
Check 'remove the v0.1.0 form' ((Remove-NapLaunchOption "$v010 -nopause") -eq '-nopause')
Check 'reinstall over v0.1.0 replaces it' ((Add-NapLaunchOption $v010 $sp) -eq (Get-NapLaunchOption $sp))
$v011 = '"' + (Get-NapPowerShellPath) + '" -WindowStyle Hidden -ExecutionPolicy Bypass -File "' + $sp + '" %command%'
Check 'remove the v0.1.1 test-build form' ((Remove-NapLaunchOption "$v011 -nopause") -eq '-nopause')
Check 'reinstall over the v0.1.1 test build replaces it' ((Add-NapLaunchOption $v011 $sp) -eq (Get-NapLaunchOption $sp))
Check 'launch option: quoted full conhost path, then quoted full powershell path, both exist' (
    (Get-NapLaunchOption $sp) -match '^"([A-Za-z]:\\[^"]+\\conhost\.exe)" --headless "([A-Za-z]:\\[^"]+\\powershell\.exe)" ' -and
    (Test-Path -LiteralPath $Matches[1]) -and (Test-Path -LiteralPath $Matches[2]))
Check "launch option length $((Get-NapLaunchOption $sp).Length) is under 259" ((Get-NapLaunchOption $sp).Length -lt 259)

# 4. The real config, copied: round trip changes only the one value.
if ($RealVdf) {
    $copy = Join-Path $tmp 'localconfig.vdf'; Copy-Item -LiteralPath $RealVdf -Destination $copy
    $real = [IO.File]::ReadAllText($copy)
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $before = Get-VdfValue $real $path 'LaunchOptions'
    $new = Set-VdfValue $real $path 'LaunchOptions' (Add-NapLaunchOption $before $sp)
    $back = Set-VdfValue $new $path 'LaunchOptions' (Remove-NapLaunchOption (Get-VdfValue $new $path 'LaunchOptions'))
    $sw.Stop()
    Check "real config: option reads back ($([int]$sw.Elapsed.TotalMilliseconds) ms for 3 passes)" ((Get-VdfValue $new $path 'LaunchOptions') -like '"*powershell.exe" *%command%')
    $diff = $new.Length - $real.Length
    $countReal = ([regex]::Matches($real, '"LaunchOptions"')).Count
    $countNew = ([regex]::Matches($new, '"LaunchOptions"')).Count
    if ($null -eq $before) {
        Check "real config (no option yet): only the inserted line differs (+$diff chars)" (($new -replace '\t+"LaunchOptions"\t\t"\\"[^\n]*powershell[^\n]*\n', '') -eq $real)
        Check 'real config: other apps untouched' ($countNew -eq $countReal + 1)
    } else {
        Check "real config (option '$before' already there): setting it back gives the file byte for byte (+$diff chars)" ((Set-VdfValue $new $path 'LaunchOptions' $before) -eq $real)
        Check 'real config: other apps untouched' ($countNew -eq $countReal)
    }
    Check 'real config: uninstall leaves the other options' ((Get-VdfValue $back $path 'LaunchOptions') -eq (Remove-NapLaunchOption $before))
}

# 5. The real prefs, copied: UTF-16 kept, values set.
if ($RealPrefs) {
    $pc = Join-Path $tmp 'preferences.script.txt'; Copy-Item -LiteralPath $RealPrefs -Destination $pc
    $orig = [IO.File]::ReadAllText($pc, [Text.Encoding]::Unicode)
    Set-NapPrefs @{ gfx_fullscreen = 'false'; x_res = 2560; y_res = 1440; x_pos = 0; y_pos = 0 } $pc | Out-Null
    $b = [IO.File]::ReadAllBytes($pc)
    Check 'prefs: still UTF-16 LE with BOM' ($b[0] -eq 255 -and $b[1] -eq 254)
    Check 'prefs: values set' ((Get-NapPref 'gfx_fullscreen' $pc) -eq 'false' -and (Get-NapPref 'x_res' $pc) -eq '2560' -and (Get-NapPref 'y_res' $pc) -eq '1440')
    $after = [IO.File]::ReadAllText($pc, [Text.Encoding]::Unicode)
    $lines0 = $orig -split "`n"; $lines1 = $after -split "`n"
    $changed = @(for ($i = 0; $i -lt $lines0.Count; $i++) { if ($lines0[$i] -ne $lines1[$i]) { $lines0[$i].Split(' ')[0] } })
    Check "prefs: only those lines changed ($($changed -join ', '))" ($lines0.Count -eq $lines1.Count -and -not ($changed | Where-Object { $_ -notin 'gfx_fullscreen', 'x_res', 'y_res', 'x_pos', 'y_pos' }))
    Check 'prefs: comments kept' ($after -match 'gfx_fullscreen false; # gfx_fullscreen <bool>')
}

Remove-Item -LiteralPath $tmp -Recurse -Force
if ($fail) { Write-Host "$fail failed" -ForegroundColor Red; exit 1 } else { Write-Host 'all passed' -ForegroundColor Green }
