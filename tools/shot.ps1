# Smoke-test screenshot helper for the migration.
#
# Why: several acceptance criteria are "manual smoke tests", but the agent
# driving the migration cannot see the GUI. This launches the built app,
# captures its window to a PNG, and (by default) closes it again.
#
# Usage (from anywhere):
#   & D:\CarRe\tools\shot.ps1                 # capture target/debug build
#   & D:\CarRe\tools\shot.ps1 -Wait 8 -Keep   # wait longer, leave window open
#   & D:\CarRe\tools\shot.ps1 -Exe path\to\exe -Out path\to.png
#
# NOTE: keep this file pure ASCII - Windows PowerShell 5.1 reads .ps1 without a
# BOM as ANSI, so any non-ASCII text would be mangled.
param(
    [int]$Wait = 6,
    [string]$Out = "D:\CarRe\target\shot.png",
    [string]$Exe = "D:\CarRe\target\debug\carre-tauri.exe",
    [switch]$Keep
)

Add-Type -AssemblyName System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class Win {
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
}
"@

function Capture([System.Diagnostics.Process]$proc, [string]$path) {
    $proc.Refresh()
    $handle = $proc.MainWindowHandle
    if ($handle -eq [IntPtr]::Zero) { throw "no main window handle yet" }
    [void][Win]::SetForegroundWindow($handle)
    Start-Sleep -Milliseconds 600
    $rect = New-Object Win+RECT
    [void][Win]::GetWindowRect($handle, [ref]$rect)
    $w = $rect.Right - $rect.Left
    $h = $rect.Bottom - $rect.Top
    if ($w -le 0 -or $h -le 0) { throw "bad window size: $w x $h" }
    $bmp = New-Object System.Drawing.Bitmap($w, $h)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.CopyFromScreen($rect.Left, $rect.Top, 0, 0, $bmp.Size)
    $dir = Split-Path -Parent $path
    if ($dir -and -not (Test-Path $dir)) { New-Item -ItemType Directory -Force -Path $dir | Out-Null }
    $bmp.Save($path, [System.Drawing.Imaging.ImageFormat]::Png)
    $g.Dispose()
    $bmp.Dispose()
    "screenshot: $path ($w x $h)"
}

if (-not (Test-Path $Exe)) { throw "missing exe, run 'cargo build -p carre-tauri' first: $Exe" }

$proc = Start-Process -FilePath $Exe -PassThru
try {
    Start-Sleep -Seconds $Wait
    $proc.Refresh()
    if ($proc.HasExited) {
        "process exited, code=$($proc.ExitCode)"
        Get-Content "D:\CarRe\carre\logs\crash.log" -Tail 20 -ErrorAction SilentlyContinue
        exit 1
    }
    Capture $proc $Out
} finally {
    if (-not $Keep) {
        Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
    }
}
