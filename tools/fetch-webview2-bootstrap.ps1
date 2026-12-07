# 下载微软官方 WebView2 Evergreen Bootstrapper 到发布目录。
# 该文件约 1.8 MB，安装时仍需联网下载对应架构的 Evergreen Runtime。
param(
    [string]$OutDir = (Join-Path $PSScriptRoot '..\dist')
)

$ErrorActionPreference = 'Stop'
$url = 'https://go.microsoft.com/fwlink/p/?LinkId=2124703'
$outDir = [IO.Path]::GetFullPath($OutDir)
New-Item -ItemType Directory -Force $outDir | Out-Null
$outFile = Join-Path $outDir 'MicrosoftEdgeWebview2Setup.exe'

Invoke-WebRequest -Uri $url -OutFile $outFile -UseBasicParsing
$file = Get-Item $outFile
if ($file.Length -lt 1MB) {
    throw "WebView2 bootstrapper download looks truncated: $($file.Length) bytes"
}

$hash = (Get-FileHash $outFile -Algorithm SHA256).Hash.ToLowerInvariant()
"SHA256 $hash  $($file.Name) ($($file.Length) bytes)"
