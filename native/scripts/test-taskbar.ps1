# Windows PowerShell provides the desktop UIAutomationClient assembly.
# Actual mouse clicks are restricted to an ephemeral GitHub-hosted desktop.
param([Parameter(Mandatory)][long]$Bar)
$ErrorActionPreference = 'Stop'
if ($env:RUNNER_ENVIRONMENT -ne 'github-hosted') { throw 'Requires hosted CI' }
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class TaskbarProbe {
    [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr hwnd);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern void mouse_event(uint flags, int x, int y, int data, UIntPtr extra);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)]
    public static extern IntPtr FindWindow(string cls, IntPtr caption);
    [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr mode);
}
"@
[void][TaskbarProbe]::SetThreadDpiAwarenessContext([IntPtr](-4))
$tray = [TaskbarProbe]::FindWindow('Shell_TrayWnd',[IntPtr]::Zero)
if ($tray -eq [IntPtr]::Zero) {
    Write-Host 'Explorer unavailable on this runner. Only Win32 command tests ran.'
    exit 0
}
$root = [Windows.Automation.AutomationElement]::FromHandle($tray)
foreach ($minimize in $true,$false) {
    $buttons = $root.FindAll([Windows.Automation.TreeScope]::Descendants,
        [Windows.Automation.Condition]::TrueCondition)
    $button = $buttons | Where-Object {
        $_.Current.Name -like 'GlideForth*' -and $_.Current.Name -notlike '*toggle the mic*' -and
        ($_.Current.ClassName -like '*TaskListButton*' -or $_.Current.AutomationId -like 'Appid:*')
    } | Select-Object -First 1
    if (!$button) {
        $buttons | Where-Object { $_.Current.Name -like '*Glide*' } |
            ForEach-Object { Write-Host $_.Current.Name $_.Current.ClassName $_.Current.AutomationId }
        throw 'Missing GlideForth taskbar button'
    }
    $r = $button.Current.BoundingRectangle
    if ($r.IsEmpty -or ![TaskbarProbe]::SetCursorPos([int]($r.X+$r.Width/2),[int]($r.Y+$r.Height/2))) {
        throw 'Taskbar button unreachable'
    }
    [TaskbarProbe]::mouse_event(2,0,0,0,[UIntPtr]::Zero)
    [TaskbarProbe]::mouse_event(4,0,0,0,[UIntPtr]::Zero)
    Start-Sleep -Seconds 4
    if ([TaskbarProbe]::IsIconic([IntPtr]$Bar) -ne $minimize) { throw "Taskbar toggle failed for minimize=$minimize" }
    Write-Host "Explorer click verified minimize=$minimize"
}
