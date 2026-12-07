[CmdletBinding()]
param(
    [string]$ExePath = "",
    [int]$TimeoutSeconds = 30,
    [string]$OutputDir = "",
    [switch]$AllowMissingWebView2
)

$ErrorActionPreference = "Stop"
$repoRoot = Split-Path -Parent $PSScriptRoot

if ([string]::IsNullOrWhiteSpace($ExePath)) {
    $ExePath = Join-Path $repoRoot "dist\easyremote.exe"
}
$ExePath = [IO.Path]::GetFullPath($ExePath)
if (-not (Test-Path -LiteralPath $ExePath)) {
    throw "找不到可执行文件：$ExePath。先运行 build.cmd。"
}

if ([string]::IsNullOrWhiteSpace($OutputDir)) {
    $OutputDir = Join-Path $repoRoot "dist\compat-smoke"
}
New-Item -ItemType Directory -Force -Path $OutputDir | Out-Null
$ReportPath = Join-Path $OutputDir "compat-smoke.json"

$failures = New-Object System.Collections.Generic.List[string]
$warnings = New-Object System.Collections.Generic.List[string]

$os = $null
try {
    $os = Get-CimInstance -ClassName Win32_OperatingSystem
} catch {
    $warnings.Add("无法读取 Win32_OperatingSystem，改用 Environment.OSVersion")
}

$versionKey = "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion"
$displayVersion = $null
try {
    $displayVersion = (Get-ItemProperty -LiteralPath $versionKey -ErrorAction Stop).DisplayVersion
} catch {
    $warnings.Add("无法读取 Windows DisplayVersion")
}

$webview2Keys = @(
    "HKLM:\SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
    "HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
    "HKCU:\Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
)
$webview2Version = $null
foreach ($key in $webview2Keys) {
    if (Test-Path -LiteralPath $key) {
        $value = (Get-ItemProperty -LiteralPath $key -Name "pv" -ErrorAction SilentlyContinue).pv
        if (-not [string]::IsNullOrWhiteSpace($value)) {
            $webview2Version = $value
            break
        }
    }
}
$webview2Folder = $env:WEBVIEW2_BROWSER_EXECUTABLE_FOLDER
$hasWebView2 = -not [string]::IsNullOrWhiteSpace($webview2Version) -or -not [string]::IsNullOrWhiteSpace($webview2Folder)

$mstsc = Get-Command -Name "mstsc.exe" -ErrorAction SilentlyContinue
$mstscPath = if ($null -ne $mstsc) { $mstsc.Source } else { Join-Path $env:SystemRoot "System32\mstsc.exe" }
if (-not (Test-Path -LiteralPath $mstscPath)) {
    $mstscPath = $null
}

if (-not $hasWebView2 -and -not $AllowMissingWebView2) {
    $failures.Add("未检测到 WebView2 Evergreen Runtime；如需验证缺失场景，使用 -AllowMissingWebView2")
}
if ($null -eq $mstscPath) {
    $warnings.Add("未找到 mstsc.exe；RDP 功能不可用")
}
if (-not [Environment]::UserInteractive) {
    $failures.Add("当前不是交互式桌面会话，无法验证 GUI 窗口")
}

$process = $null
$windowSeen = $false
$startedAt = Get-Date
$exitCode = $null
try {
    $process = Start-Process -FilePath $ExePath -PassThru
    $deadline = (Get-Date).AddSeconds([Math]::Max(5, $TimeoutSeconds))
    while ((Get-Date) -lt $deadline) {
        Start-Sleep -Milliseconds 500
        $process.Refresh()
        if ($process.HasExited) {
            break
        }
        if ($process.MainWindowHandle -ne [IntPtr]::Zero) {
            $windowSeen = $true
            break
        }
    }
    if ($process.HasExited) {
        $exitCode = $process.ExitCode
        $failures.Add("EasyRemote 在出现主窗口前退出，exit code=$exitCode")
    } elseif (-not $windowSeen) {
        $failures.Add("在 $TimeoutSeconds 秒内未检测到 EasyRemote 主窗口")
    }
} catch {
    $failures.Add("启动 EasyRemote 失败：$($_.Exception.Message)")
} finally {
    if ($null -ne $process -and -not $process.HasExited) {
        try {
            Stop-Process -Id $process.Id -Force -ErrorAction Stop
        } catch {
            $warnings.Add("清理测试进程失败：$($_.Exception.Message)")
        }
    }
}

$logTail = @()
$logPath = Join-Path $env:APPDATA "EasyRemote\logs\app.log"
if (Test-Path -LiteralPath $logPath) {
    $logTail = @(Get-Content -LiteralPath $logPath -Tail 20 -ErrorAction SilentlyContinue)
} else {
    $warnings.Add("未找到应用日志：$logPath")
}

$status = if ($failures.Count -eq 0) { "pass" } else { "fail" }
$report = [ordered]@{
    status = $status
    timestamp = (Get-Date).ToString("o")
    duration_seconds = [Math]::Round(((Get-Date) - $startedAt).TotalSeconds, 1)
    os = if ($null -ne $os) { $os.Caption } else { [Environment]::OSVersion.VersionString }
    os_version = if ($null -ne $os) { $os.Version } else { [Environment]::OSVersion.Version.ToString() }
    os_build = if ($null -ne $os) { $os.BuildNumber } else { [Environment]::OSVersion.Version.Build }
    windows_display_version = $displayVersion
    webview2_version = $webview2Version
    webview2_folder = $webview2Folder
    has_webview2 = $hasWebView2
    mstsc = $mstscPath
    exe = $ExePath
    main_window_seen = $windowSeen
    process_exit_code = $exitCode
    failures = @($failures)
    warnings = @($warnings)
    log_tail = @($logTail)
}
$json = $report | ConvertTo-Json -Depth 6
$json | Set-Content -LiteralPath $ReportPath -Encoding utf8
Write-Output $json

if ($status -ne "pass") {
    exit 1
}
