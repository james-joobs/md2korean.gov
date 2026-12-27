# Exercise the packaged app through Windows UI Automation, including WebView2.
using namespace System.Windows.Automation
param([string]$Exe, [string]$Source, [string]$Screenshot)
$ErrorActionPreference = "Stop"
if ($env:MD2GOV_VERSION) {
    $info = (Get-Item -LiteralPath $Exe).VersionInfo
    if ($info.FileVersion -ne $env:MD2GOV_VERSION -or $info.ProductVersion -ne $env:MD2GOV_VERSION) {
        throw "Wrong Windows version resource: $($info.FileVersion) / $($info.ProductVersion)"
    }
}
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes,System.Drawing
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class WindowCapture {
    [DllImport("user32.dll")]
    public static extern bool PrintWindow(IntPtr window, IntPtr dc, uint flags);
}
'@
function Find-Control($Id) {
    $window.FindFirst([TreeScope]::Descendants,
        [PropertyCondition]::new([AutomationElement]::AutomationIdProperty, $Id))
}
function Find-Label($Pattern) {
    $window.FindAll([TreeScope]::Descendants, [Condition]::TrueCondition) |
        Where-Object { $_.Current.Name -match $Pattern } | Select-Object -First 1
}
function Wait-Until($Description, [scriptblock]$Test) {
    $end = [DateTime]::UtcNow.AddSeconds(30)
    do {
        if ($app.HasExited) { throw "App exited: $($app.ExitCode)" }
        try {
            $found = & $Test
            if ($found) { Write-Host "Passed $Description"; return $found }
        } catch [ElementNotAvailableException] {}
        Start-Sleep -Milliseconds 300
    } while ([DateTime]::UtcNow -lt $end)
    throw "Timed out waiting for $Description"
}
function Invoke-Button($Button) {
    $pattern = $null
    Write-Host "Activate" $Button.Current.Name ($Button.GetSupportedPatterns().ProgrammaticName -join ",")
    if ($Button.TryGetCurrentPattern([InvokePattern]::Pattern, [ref]$pattern)) {
        $pattern.Invoke()
    } elseif ($Button.TryGetCurrentPattern([ExpandCollapsePattern]::Pattern, [ref]$pattern)) {
        $pattern.Expand()
    } elseif ($Button.TryGetCurrentPattern([TogglePattern]::Pattern, [ref]$pattern)) {
        $pattern.Toggle()
    } else {
        throw "No supported button action"
    }
}
$env:WEBVIEW2_USER_DATA_FOLDER = Join-Path $env:TEMP ([guid]::NewGuid().ToString())
$app = Start-Process -FilePath $Exe -PassThru
try {
    $handle = Wait-Until "startup" {
        $app.Refresh()
        if ($app.MainWindowHandle -ne [IntPtr]::Zero) { $app.MainWindowHandle }
    }
    $window = [AutomationElement]::FromHandle($handle)
    $editor = Wait-Until "editor" { Find-Control source }
    $content = [IO.File]::ReadAllText($Source)
    $value = $editor.GetCurrentPattern([ValuePattern]::Pattern)
    $value.SetValue($content)
    $null = Wait-Until "recommended original" { Find-Label '^보조사업자 선정 공고,' }
    $before = $value.Current.Value
    # UI Automation may expose an additional newline at the end of a multiline edit.
    if ($before.Replace("`r","").TrimEnd("`n") -cne $content.Replace("`r","").TrimEnd("`n")) {
        Write-Host "Input" ($content | ConvertTo-Json -Compress) "Read back" ($before | ConvertTo-Json -Compress)
        throw "Unexpected editor input"
    }
    Invoke-Button (Find-Control pickCompare)
    $null = Wait-Until "comparison" { Find-Control pickClose }
    Invoke-Button (Find-Label '^보조사업자 선정 공고,')
    $null = Wait-Until "7/7 original fields" { Find-Label '^입력 7 / 7' }
    $null = Wait-Until "HWPX preview and save enabled" {
        (Find-Control paper) -and (Find-Control save).Current.IsEnabled
    }
    # A modal dialog detaches the background controls from the accessibility tree.
    $after = (Find-Control source).GetCurrentPattern([ValuePattern]::Pattern).Current.Value
    if ($after -cne $before) {
        Write-Host "Before" ($before | ConvertTo-Json -Compress) "After" ($after | ConvertTo-Json -Compress)
        throw "Markdown changed on apply"
    }
    $rect = $window.Current.BoundingRectangle
    $image = [Drawing.Bitmap]::new([int]$rect.Width, [int]$rect.Height)
    $graphics = [Drawing.Graphics]::FromImage($image)
    $dc = $graphics.GetHdc()
    try {
        if (![WindowCapture]::PrintWindow($handle, $dc, 2)) { throw "Capture failed" }
    } finally {
        $graphics.ReleaseHdc($dc)
        $graphics.Dispose()
    }
    $image.Save($Screenshot, [Drawing.Imaging.ImageFormat]::Png)
    $image.Dispose()
    Invoke-Button (Find-Control pickUndo)
    $null = Wait-Until "undo" {
        !(Find-Control pickUndo) -and !(Find-Control mapOpen) -and (Find-Label "^업무 보고서$") -and (Find-Control save).Current.IsEnabled
    }
} catch {
    if ($window) {
        $window.FindAll([TreeScope]::Descendants, [Condition]::TrueCondition) |
            Select-Object -First 90 | ForEach-Object {
                Write-Host $_.Current.AutomationId ($_.Current.Name -replace '(?s)^(.{80}).*','$1')
            }
    }
    throw
} finally {
    if (!$app.HasExited) { $app.Kill(); $app.WaitForExit() }
}
