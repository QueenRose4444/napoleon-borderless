# --- runtime.ps1: what runs each time the game starts -----------------------------------------
# Steam launch option:  powershell.exe -WindowStyle Hidden -ExecutionPolicy Bypass -File "<this file>" %command%
#   With %command%: sets the game to windowed at the main monitor's size, starts the game, then keeps
#   its window borderless on the main monitor until the game exits (the game can put the frame back,
#   for example after a settings change). Staying alive also keeps Steam showing "Playing".
#   With no arguments: makes an already running game borderless once and exits.

$mon = Get-PrimaryMonitorRect
$monW = $mon.R - $mon.L; $monH = $mon.B - $mon.T

function Get-NapGameProcess($Started) {
    if ($Started -and -not $Started.HasExited) { return $Started }
    Get-Process -Name Napoleon -ErrorAction SilentlyContinue | Select-Object -First 1
}

if (-not $args -or $args.Count -eq 0) {
    $p = Get-NapGameProcess $null
    if (-not $p -or $p.MainWindowHandle -eq [IntPtr]::Zero) { Write-Host 'Napoleon is not running.'; exit 1 }
    Set-Borderless $p.MainWindowHandle $mon
    Write-Host "Borderless: ${monW}x${monH} on the main monitor."
    exit 0
}

# Windowed, at the main monitor's size, at its top-left corner.
Set-NapPrefs @{ gfx_fullscreen = 'false'; x_res = $monW; y_res = $monH; x_pos = 0; y_pos = 0 } | Out-Null

$exe = $args[0]
$rest = @($args | Select-Object -Skip 1)
$startArgs = @{ FilePath = $exe; WorkingDirectory = (Split-Path -LiteralPath $exe); PassThru = $true }
if ($rest.Count -gt 0) { $startArgs.ArgumentList = $rest }
$started = Start-Process @startArgs

# Watch until the game has been gone for 10 seconds (it can hand over to a second process once).
$goneSince = $null
while ($true) {
    $p = Get-NapGameProcess $started
    if (-not $p) {
        if (-not $goneSince) { $goneSince = Get-Date }
        elseif (((Get-Date) - $goneSince).TotalSeconds -ge 10) { break }
    } else {
        $goneSince = $null
        $p.Refresh()
        $h = $p.MainWindowHandle
        if ($h -ne [IntPtr]::Zero -and [NapWin]::IsWindow($h) -and -not [NapWin]::IsIconic($h) -and -not (Test-Borderless $h $mon)) {
            Set-Borderless $h $mon
        }
    }
    Start-Sleep -Milliseconds 500
}
