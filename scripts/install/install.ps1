# TeleDrive installer for Windows.
# Usage: irm https://raw.githubusercontent.com/burkimen/teledrive/main/scripts/install/install.ps1 | iex

$ErrorActionPreference = "Stop"
$repo = "burkimen/teledrive"
$target = Join-Path $env:LOCALAPPDATA "Programs\TeleDrive"

Write-Host "TeleDrive kuruluyor..." -ForegroundColor Cyan

$release = Invoke-RestMethod "https://api.github.com/repos/$repo/releases/latest"
$asset = $release.assets | Where-Object { $_.name -eq "TeleDrive.exe" } | Select-Object -First 1
if (-not $asset) { throw "TeleDrive.exe bu sürümde bulunamadı." }

New-Item -ItemType Directory -Force -Path $target | Out-Null
$destination = Join-Path $target "TeleDrive.exe"
Invoke-WebRequest -Uri $asset.browser_download_url -OutFile $destination

$shell = New-Object -ComObject WScript.Shell
$shortcut = $shell.CreateShortcut((Join-Path ([Environment]::GetFolderPath("Desktop")) "TeleDrive.lnk"))
$shortcut.TargetPath = $destination
$shortcut.WorkingDirectory = $target
$shortcut.Save()

Write-Host "Kuruldu: $destination" -ForegroundColor Green
Write-Host "Masaüstündeki TeleDrive kısayolundan açabilirsiniz."
