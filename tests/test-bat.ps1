# Checks the built .bat without changing anything: parses as PowerShell, the cmd part is inside the
# first comment, and the whole .bat runs end to end when told to quit.
$ErrorActionPreference = 'Stop'
$dist = Join-Path (Split-Path $PSScriptRoot) 'dist'
$fail = 0
function Check([string]$Name, [bool]$Ok) { if ($Ok) { Write-Host "ok   $Name" } else { Write-Host "FAIL $Name" -ForegroundColor Red; $script:fail++ } }

foreach ($name in @('Napoleon-Borderless.bat', 'Napoleon-Borderless-TEST.bat', 'Napoleon-Network-TEST.bat')) {
    $isTest = $name -like '*TEST*'
    $batPath = Join-Path $dist $name
    Write-Host "-- $name"
    $t = [IO.File]::ReadAllText($batPath)
    $tokens = $null; $errors = $null
    [Management.Automation.Language.Parser]::ParseInput($t, [ref]$tokens, [ref]$errors) | Out-Null
    Check "bat parses as PowerShell ($($errors.Count) errors)" ($errors.Count -eq 0)
    Check 'cmd part is the first comment' ($tokens[0].Kind -eq 'Comment' -and $tokens[0].Text -match 'exit /b\r\n#>$')
    Check 'CRLF line endings only' (-not ($t -match '(?<!\r)\n'))
    Check 'no old launch script embedded' (-not $t.Contains('<#RUNTIME'))
    Check "test flag is $(if ($isTest) { 'set' } else { 'not set' })" (($t -match '(?m)^\$script:NapTest = \$true\r$') -eq $isTest)

    # End to end through cmd.exe, choosing Q: finds Steam and the game, changes nothing.
    $out = cmd.exe /c "(echo q& echo.) | `"$batPath`"" 2>&1 | Out-String
    Check 'runs: found the game' ($out -match 'Game: .*Napoleon')
    Check 'runs: quit changes nothing' ($out -match 'Nothing changed')
    Check "runs: $(if ($isTest) { 'says TEST BUILD and offers the log' } else { 'no TEST wording' })" ($(if ($isTest) { $out -cmatch 'TEST BUILD' -and $out -match '\[4\] Open the log' -and $out -match 'newest pre-release' } else { $out -cnotmatch 'TEST' }))
    Write-Host ($out -split "`r?`n" | Where-Object { $_.Trim() } | ForEach-Object { "     | $_" }) -Separator "`n"
}

if ($fail) { Write-Host "$fail failed" -ForegroundColor Red; exit 1 } else { Write-Host 'all passed' -ForegroundColor Green }
