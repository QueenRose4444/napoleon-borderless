# Runs the exact launch option the way Steam does (program + command line, %command% replaced by the
# quoted game path and its arguments), with a stand-in script in a folder with spaces. Checks the
# script gets the game path and arguments intact and that no visible window appears. No game starts.
$ErrorActionPreference = 'Stop'
$src = Join-Path (Split-Path $PSScriptRoot) 'src'
. (Join-Path $src 'steam.ps1')
$fail = 0
function Check([string]$Name, [bool]$Ok) { if ($Ok) { Write-Host "ok   $Name" } else { Write-Host "FAIL $Name" -ForegroundColor Red; $script:fail++ } }

Add-Type @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices;
public static class NapTestWins {
  delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc f, IntPtr l);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
  public static List<string> Visible() {
    var r = new List<string>();
    EnumWindows((h, l) => { if (IsWindowVisible(h)) { uint pid; GetWindowThreadProcessId(h, out pid); r.Add(h + " pid=" + pid); } return true; }, IntPtr.Zero);
    return r;
  }
}
'@

$dir = Join-Path ([IO.Path]::GetTempPath()) ("nap launch test " + [guid]::NewGuid().ToString('N').Substring(0, 8))
New-Item -ItemType Directory -Path $dir | Out-Null
$out = Join-Path $dir 'args.txt'
$fake = Join-Path $dir $script:NapScriptName
Set-Content -LiteralPath $fake -Value "`$args | Set-Content -LiteralPath '$out'; Start-Sleep -Seconds 4"

$gameCmd = '"D:\Fake Library\steamapps\common\Napoleon Total War\Napoleon.exe" -flag "two words"'
$line = (Get-NapLaunchOption $fake).Replace('%command%', $gameCmd)
if ($line -notmatch '^"([^"]+)" (.*)$') { throw 'launch option does not start with a quoted program' }
$before = [NapTestWins]::Visible()
$p = Start-Process -FilePath $Matches[1] -ArgumentList $Matches[2] -PassThru
$deadline = (Get-Date).AddSeconds(15)
while (-not (Test-Path -LiteralPath $out) -and (Get-Date) -lt $deadline) { Start-Sleep -Milliseconds 200 }
Start-Sleep -Milliseconds 1000
$new = @([NapTestWins]::Visible() | Where-Object { $_ -notin $before })
$got = @(if (Test-Path -LiteralPath $out) { Get-Content -LiteralPath $out })
Check 'script ran' ($got.Count -gt 0)
Check "game path arrived intact ($($got[0]))" ($got[0] -eq 'D:\Fake Library\steamapps\common\Napoleon Total War\Napoleon.exe')
Check "game arguments arrived intact ($($got[1..9] -join ' | '))" ($got.Count -eq 3 -and $got[1] -eq '-flag' -and $got[2] -eq 'two words')
Check "no visible window while it ran ($($new.Count) new)" ($new.Count -eq 0)
$p.WaitForExit(15000) | Out-Null
Remove-Item -LiteralPath $dir -Recurse -Force
if ($fail) { Write-Host "$fail failed" -ForegroundColor Red; exit 1 } else { Write-Host 'all passed' -ForegroundColor Green }
