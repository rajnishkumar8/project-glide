# Exercise the installed GUI in a disposable profile, without moving the user's mouse.
param([Parameter(Mandatory)][string]$App)
$ErrorActionPreference = 'Stop'
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class BarProbe {
    [StructLayout(LayoutKind.Sequential)]
    public struct Rect { public int Left, Top, Right, Bottom; }
    [DllImport("user32.dll", CharSet=CharSet.Unicode)]
    static extern IntPtr FindWindowEx(IntPtr parent, IntPtr after, string cls, string title);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out Rect rect);
    [DllImport("user32.dll")] static extern IntPtr SendMessageTimeoutW(IntPtr h, uint msg, IntPtr w,
        IntPtr l, uint flags, uint timeout, out IntPtr result);
    [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr mode);
    public static IntPtr Find(int id) {
        IntPtr h = IntPtr.Zero;
        uint pid;
        while ((h = FindWindowEx(IntPtr.Zero, h, "ProjectGlideDynamicNotchClass", "GlideForth")) != IntPtr.Zero) {
            GetWindowThreadProcessId(h, out pid);
            if (pid == id && IsWindowVisible(h)) return h;
        }
        return IntPtr.Zero;
    }
    public static Rect Bounds(IntPtr h) {
        Rect r;
        if (!GetWindowRect(h, out r)) throw new Exception("Missing bar");
        return r;
    }
    public static void Send(IntPtr h, uint msg, int w, int x, int y) {
        IntPtr result;
        if (SendMessageTimeoutW(h, msg, (IntPtr)w, (IntPtr)((y << 16) | (x & 65535)),
            2, 5000, out result) == IntPtr.Zero) throw new Exception("Bar stopped responding to " + msg);
    }
}
"@
$root = Join-Path ([IO.Path]::GetTempPath()) ("GlideForth-" + [Guid]::NewGuid())
$config = Join-Path $root 'ProjectGlideNative'
New-Item -ItemType Directory -Path $config | Out-Null
New-Item -ItemType File -Path "$config\welcome-v1" | Out-Null
$oldDpi = [BarProbe]::SetThreadDpiAwarenessContext(-4)
try {
    foreach ($pass in 1,2) {
        $start = [Diagnostics.ProcessStartInfo]::new($App)
        $start.UseShellExecute = $false
        foreach ($key in 'APPDATA','LOCALAPPDATA','USERPROFILE','HOME') { $start.Environment[$key] = $root }
        $start.Environment['PATH'] = "$env:SystemRoot\System32;$env:SystemRoot"
        $process = [Diagnostics.Process]::Start($start)
        try {
            for ($i = 0; $i -lt 150; $i++) {
                if ($process.HasExited) { throw "Unexpected startup exit $($process.ExitCode)" }
                $h = [BarProbe]::Find($process.Id)
                if ($h -ne 0) { break }
                Start-Sleep -Milliseconds 100
            }
            if ($h -eq 0) { throw 'No visible GlideForth bar after 15 seconds' }
            Start-Sleep -Seconds 2
            if ($pass -eq 1) {
                $idle = [BarProbe]::Bounds($h)
                $scale = ($idle.Right - $idle.Left) / 360.0
                foreach ($point in @(@(298,21), @(100,114), @(100,114), @(90,158), @(180,120), @(300,120), @(70,120), @(340,72))) {
                    $px = [int]($point[0] * $scale)
                    $py = [int]($point[1] * $scale)
                    [BarProbe]::Send($h,0x201,1,$px,$py)
                    [BarProbe]::Send($h,0x202,0,$px,$py)
                    Start-Sleep -Milliseconds 250
                    $panel = [BarProbe]::Bounds($h)
                    if ($point[1] -eq 120) {
                        $expected = if ($point[0] -eq 70) { 406 } else { 560 }
                        if ([Math]::Abs(($panel.Bottom - $panel.Top) - $expected * $scale) -gt 3) {
                            throw "Model tab at $px,$py did not open its panel"
                        }
                    }
                    $expanded = ($panel.Bottom - $panel.Top) -gt (100 * $scale)
                    if ($expanded -ne ($point[0] -ne 340)) {
                        throw "Settings navigation failed at $px,$py"
                    }
                }
                Write-Host "Opened settings, provider routes, all three model tabs and closed the panel"
                foreach ($delta in -70,110) {
                    $before = [BarProbe]::Bounds($h)
                    [BarProbe]::Send($h,0x201,1,18,18)
                    [BarProbe]::Send($h,0x200,1,(18+$delta),78)
                    [BarProbe]::Send($h,0x202,0,18,18)
                    $saved = [BarProbe]::Bounds($h)
                    if ($saved.Left -ne ($before.Left+$delta) -or $saved.Top -ne ($before.Top+60)) {
                        throw "Drag failed from $($before.Left),$($before.Top) to $($saved.Left),$($saved.Top)"
                    }
                    Write-Host "Dragged to $($saved.Left),$($saved.Top)"
                }
                [BarProbe]::Send($h,0x112,0xf020,0,0)
                Start-Sleep -Seconds 4
                if (![BarProbe]::IsIconic($h)) { throw 'Keepalive defeated minimize' }
                [BarProbe]::Send($h,0x112,0xf120,0,0)
                Start-Sleep -Seconds 2
                if ([BarProbe]::IsIconic($h)) { throw 'Restore failed' }
                if ($env:RUNNER_ENVIRONMENT -eq 'github-hosted') {
                    & powershell.exe -NoProfile -NonInteractive -File "$PSScriptRoot\test-taskbar.ps1" -Bar $h.ToInt64()
                    if ($LASTEXITCODE) { throw 'Explorer taskbar check failed' }
                }
            }
            $actual = [BarProbe]::Bounds($h)
            if ([BarProbe]::IsIconic($h) -or ![BarProbe]::IsWindowVisible($h) -or
                $actual.Left -ne $saved.Left -or $actual.Top -ne $saved.Top) {
                throw "Position lost on pass $pass at $($actual.Left),$($actual.Top)"
            }
            [BarProbe]::Send($h,0x10,0,0,0)
            if (!$process.WaitForExit(12000) -or $process.ExitCode -ne 0 -or [BarProbe]::Find($process.Id) -ne 0) {
                throw 'WM_CLOSE failed to quit cleanly'
            }
            Write-Host "Pass $pass verified position and clean exit"
        } finally {
            if (!$process.HasExited) { $process.Kill(); $process.WaitForExit() }
            $process.Dispose()
        }
    }
} finally {
    [void][BarProbe]::SetThreadDpiAwarenessContext($oldDpi)
}
