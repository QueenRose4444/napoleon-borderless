# Checks the built .bat without changing anything: parses as PowerShell, the cmd part is inside the
# first comment, the embedded launch script matches dist/napoleon-borderless.ps1, and the whole .bat
# runs end to end when told to quit.
$ErrorActionPreference = 'Stop'
$dist = Join-Path (Split-Path $PSScriptRoot) 'dist'
$batPath = Join-Path $dist 'Napoleon-Borderless.bat'
$fail = 0
function Check([string]$Name, [bool]$Ok) { if ($Ok) { Write-Host "ok   $Name" } else { Write-Host "FAIL $Name" -ForegroundColor Red; $script:fail++ } }

$t = [IO.File]::ReadAllText($batPath)
$tokens = $null; $errors = $null
[Management.Automation.Language.Parser]::ParseInput($t, [ref]$tokens, [ref]$errors) | Out-Null
Check "bat parses as PowerShell ($($errors.Count) errors)" ($errors.Count -eq 0)
Check 'cmd part is the first comment' ($tokens[0].Kind -eq 'Comment' -and $tokens[0].Text -match 'exit /b\r\n#>$')
Check 'CRLF line endings only' (-not ($t -match '(?<!\r)\n'))

$m = [regex]::Match($t, '(?s)<#RUNTIME\r?\n(.*?)\r?\nRUNTIME[#]>')
$runtimeFile = [IO.File]::ReadAllText((Join-Path $dist 'napoleon-borderless.ps1'))
Check 'embedded launch script matches the built one' ($m.Success -and $m.Groups[1].Value -eq $runtimeFile.TrimEnd())
[Management.Automation.Language.Parser]::ParseInput($runtimeFile, [ref]$tokens, [ref]$errors) | Out-Null
Check "launch script parses ($($errors.Count) errors)" ($errors.Count -eq 0)

# End to end through cmd.exe, choosing Q: finds Steam and the game, changes nothing.
$out = cmd.exe /c "(echo q& echo.) | `"$batPath`"" 2>&1 | Out-String
Check 'runs: found the game' ($out -match 'Game: .*Napoleon')
Check 'runs: quit changes nothing' ($out -match 'Nothing changed')
Write-Host ($out -split "`r?`n" | Where-Object { $_.Trim() } | ForEach-Object { "     | $_" }) -Separator "`n"

if ($fail) { Write-Host "$fail failed" -ForegroundColor Red; exit 1 } else { Write-Host 'all passed' -ForegroundColor Green }
