# --- window.ps1: making a window borderless on the main monitor -------------------------------
# Never activates the window, never sends input.

Add-Type @'
using System; using System.Runtime.InteropServices;
public static class NapWin {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
  [StructLayout(LayoutKind.Sequential)] public struct MONITORINFO { public int cb; public RECT mon; public RECT work; public uint flags; }
  [DllImport("user32.dll")] public static extern IntPtr GetWindowLongPtr(IntPtr h, int i);
  [DllImport("user32.dll")] public static extern IntPtr SetWindowLongPtr(IntPtr h, int i, IntPtr v);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int cx, int cy, uint f);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
  [DllImport("user32.dll")] public static extern bool IsWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr MonitorFromPoint(POINT pt, uint f);
  [DllImport("user32.dll")] public static extern bool GetMonitorInfo(IntPtr m, ref MONITORINFO mi);
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr ctx);
}
'@

# Work in real pixels, so a scaled main monitor still gets its full size.
try { [NapWin]::SetProcessDpiAwarenessContext([IntPtr](-4)) | Out-Null } catch { }

$script:NapStyleOff   = 0x00C00000 -bor 0x00040000 -bor 0x00080000 -bor 0x00020000 -bor 0x00010000  # CAPTION THICKFRAME SYSMENU MINIMIZEBOX MAXIMIZEBOX
$script:NapExStyleOff = 0x00000100 -bor 0x00000200 -bor 0x00000001 -bor 0x00020000                  # WINDOWEDGE CLIENTEDGE DLGMODALFRAME STATICEDGE

# The main monitor's rectangle. Point 0,0 is always on it.
function Get-PrimaryMonitorRect {
    $mi = New-Object NapWin+MONITORINFO
    $mi.cb = [Runtime.InteropServices.Marshal]::SizeOf($mi)
    $origin = New-Object NapWin+POINT
    [NapWin]::GetMonitorInfo([NapWin]::MonitorFromPoint($origin, 1), [ref]$mi) | Out-Null
    $mi.mon
}

function Test-Borderless([IntPtr]$Hwnd, $Mon) {
    $style = [NapWin]::GetWindowLongPtr($Hwnd, -16).ToInt64()
    if ($style -band $script:NapStyleOff) { return $false }
    $r = New-Object NapWin+RECT
    [NapWin]::GetWindowRect($Hwnd, [ref]$r) | Out-Null
    return ($r.L -eq $Mon.L -and $r.T -eq $Mon.T -and $r.R -eq $Mon.R -and $r.B -eq $Mon.B)
}

function Set-Borderless([IntPtr]$Hwnd, $Mon) {
    $style = [NapWin]::GetWindowLongPtr($Hwnd, -16).ToInt64() -band (-bnot $script:NapStyleOff)
    [NapWin]::SetWindowLongPtr($Hwnd, -16, [IntPtr]$style) | Out-Null
    $ex = [NapWin]::GetWindowLongPtr($Hwnd, -20).ToInt64() -band (-bnot $script:NapExStyleOff)
    [NapWin]::SetWindowLongPtr($Hwnd, -20, [IntPtr]$ex) | Out-Null
    # SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_NOOWNERZORDER
    [NapWin]::SetWindowPos($Hwnd, [IntPtr]::Zero, $Mon.L, $Mon.T, $Mon.R - $Mon.L, $Mon.B - $Mon.T, 0x0234) | Out-Null
}
