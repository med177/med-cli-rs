param(
    [string]$ExePath = "d:\zez\target\debug\zez-gui.exe",
    [string]$Clicks = "",
    [switch]$ListButtons,
    [string]$ScreenshotPath = "",
    [int]$StartupWaitSec = 3,
    [int]$StepWaitMs = 900
)

$ErrorActionPreference = "Continue"

if (-not (Test-Path $ExePath)) {
    Write-Error "Binary bulunamadi: $ExePath (once 'cargo build -p zez-gui' calistirin)."
    exit 1
}

Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
if ($ScreenshotPath -ne "") {
    Add-Type -AssemblyName System.Drawing
    Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public struct ZezRect { public int Left, Top, Right, Bottom; }
public static class ZezWin32 {
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out ZezRect lpRect);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
}
"@
    [void][ZezWin32]::SetProcessDPIAware()
}

$errLog = Join-Path $env:TEMP ("zez_gui_err_" + $PID + ".log")
$outLog = Join-Path $env:TEMP ("zez_gui_out_" + $PID + ".log")
Remove-Item $errLog, $outLog -ErrorAction SilentlyContinue

function Invoke-UiButton {
    param($Root, [string]$Name)
    $cond = New-Object System.Windows.Automation.PropertyCondition(
        [System.Windows.Automation.AutomationElement]::NameProperty,
        $Name
    )
    $el = $Root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $cond)
    if ($null -eq $el) {
        Write-Host "BTN NOT FOUND: $Name"
        return $false
    }
    $invPattern = $null
    $expPattern = $null
    if ($el.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref]$invPattern)) {
        $invPattern.Invoke()
    } elseif ($el.TryGetCurrentPattern([System.Windows.Automation.ExpandCollapsePattern]::Pattern, [ref]$expPattern)) {
        $expPattern.Expand()
    } else {
        Write-Host "BTN NO INVOKE/EXPAND PATTERN: $Name"
        return $false
    }
    Write-Host "CLICKED: $Name"
    return $true
}

function Read-Stderr {
    if (Test-Path $errLog) {
        return (Get-Content $errLog -Raw -ErrorAction SilentlyContinue)
    }
    return ""
}

$env:RUST_BACKTRACE = "1"
$proc = Start-Process -FilePath $ExePath -RedirectStandardError $errLog -RedirectStandardOutput $outLog -PassThru
$failed = $false

try {
    Start-Sleep -Seconds $StartupWaitSec
    $proc.Refresh()
    if ($proc.HasExited) {
        Write-Host "[STARTUP] EXITED=True EXIT_CODE=$($proc.ExitCode)"
        $err = Read-Stderr
        if ($err) { Write-Host $err }
        exit 1
    }

    $root = [System.Windows.Automation.AutomationElement]::FromHandle($proc.MainWindowHandle)
    Write-Host "[STARTUP] PID=$($proc.Id) EXITED=False TITLE=$($proc.MainWindowTitle)"

    if ($ListButtons) {
        $all = $root.FindAll(
            [System.Windows.Automation.TreeScope]::Descendants,
            [System.Windows.Automation.Condition]::TrueCondition
        )
        Write-Host "A11Y_COUNT=$($all.Count)"
        foreach ($el in $all) {
            $name = $el.Current.Name
            if ($name) {
                $ct = $el.Current.ControlType.ProgrammaticName
                Write-Host "  [$ct] $name"
            }
        }
    }

    $clickList = @()
    if (-not [string]::IsNullOrWhiteSpace($Clicks)) {
        $clickList = $Clicks.Split(",") | ForEach-Object { $_.Trim() } | Where-Object { $_ -ne "" }
    }

    $step = 0
    foreach ($btn in $clickList) {
        $step++
        $ok = Invoke-UiButton -Root $root -Name $btn
        Start-Sleep -Milliseconds $StepWaitMs
        $proc.Refresh()
        $err = Read-Stderr
        $errLen = if ($err) { $err.Length } else { 0 }
        Write-Host "[STEP_${step}_${btn}] FOUND=$ok EXITED=$($proc.HasExited) ERR_LEN=$errLen"
        if ($errLen -gt 0) {
            Write-Host $err
            $failed = $true
        }
        if ($proc.HasExited -or -not $ok) {
            $failed = $true
            if ($proc.HasExited) { break }
        }
    }

    if ($ScreenshotPath -ne "" -and -not $proc.HasExited) {
        $hwnd = $proc.MainWindowHandle
        [void][ZezWin32]::SetForegroundWindow($hwnd)
        Start-Sleep -Milliseconds 350
        $rect = New-Object ZezRect
        [void][ZezWin32]::GetWindowRect($hwnd, [ref]$rect)
        $w = $rect.Right - $rect.Left
        $h = $rect.Bottom - $rect.Top
        if ($w -gt 0 -and $h -gt 0) {
            $dir = Split-Path -Parent $ScreenshotPath
            if ($dir -and -not (Test-Path $dir)) { New-Item -ItemType Directory -Path $dir | Out-Null }
            $bmp = New-Object System.Drawing.Bitmap($w, $h)
            $g = [System.Drawing.Graphics]::FromImage($bmp)
            $g.CopyFromScreen($rect.Left, $rect.Top, 0, 0, $bmp.Size)
            $bmp.Save($ScreenshotPath)
            $g.Dispose()
            $bmp.Dispose()
            Write-Host "[SCREENSHOT] SAVED=$ScreenshotPath SIZE=${w}x${h}"
        }
    }

    $finalErr = Read-Stderr
    if ($finalErr -and $finalErr.Length -gt 0 -and -not $failed) {
        Write-Host "[FINAL_STDERR]`n$finalErr"
        $failed = $true
    }
}
finally {
    if ($proc -and -not $proc.HasExited) {
        Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
    }
    Remove-Item $errLog, $outLog -ErrorAction SilentlyContinue
}

if ($failed) { exit 1 } else { Write-Host "[RESULT] PASS"; exit 0 }
