$ErrorActionPreference = 'Continue'

$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$RootDir   = Split-Path -Parent $ScriptDir
$BackupDir = Join-Path $RootDir 'backup'
$LocalData = Join-Path $env:LOCALAPPDATA 'HydroChromeTheme'
$RegKey    = 'HKCU:\Software\Google\Chrome\NativeMessagingHosts\com.hydro.chrome.theme'

Write-Host '=== Hydro Chrome Theme Studio — Uninstaller ===' -ForegroundColor Yellow

# 1. Stop daemon gracefully
try {
    Invoke-RestMethod -Uri 'http://127.0.0.1:47821/action' -Method Post -ContentType 'application/json' -Body '{"cmd":"shutdown"}' -TimeoutSec 1 | Out-Null
    Start-Sleep -Milliseconds 300
} catch {}
Get-Process -Name 'HydroChromeDaemon' -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Write-Host '[1/3] Da tat HydroChromeDaemon' -ForegroundColor Green

# 2. Remove Native Messaging Host registry & local manifest
if (Test-Path $RegKey) {
    Remove-Item -Path $RegKey -Force -ErrorAction SilentlyContinue
}
if (Test-Path $LocalData) {
    Remove-Item -Path $LocalData -Recurse -Force -ErrorAction SilentlyContinue
}
Write-Host '[2/3] Da go Native Messaging Host' -ForegroundColor Green

# 3. Restore shortcuts from backup
function Restore-Shortcut {
    param([string]$BackupName, [string]$DestPath)
    $bak = Join-Path $BackupDir $BackupName
    if (Test-Path $bak) {
        try {
            Copy-Item $bak $DestPath -Force
            Remove-Item $bak -Force -ErrorAction SilentlyContinue
            Write-Host "  Da khoi phuc: $DestPath" -ForegroundColor Green
        } catch {
            Write-Host "  Khong the khoi phuc $DestPath (co the can quyen Admin)" -ForegroundColor Yellow
        }
    }
}

Restore-Shortcut -BackupName 'UserDesktop_Google_Chrome.lnk' -DestPath (Join-Path $env:USERPROFILE 'Desktop\Google Chrome.lnk')
Restore-Shortcut -BackupName 'StartMenu_Google_Chrome.lnk' -DestPath (Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\Google Chrome.lnk')
Restore-Shortcut -BackupName 'PublicDesktop_Google_Chrome.lnk' -DestPath 'C:\Users\Public\Desktop\Google Chrome.lnk'

$HydroLnk = Join-Path $env:USERPROFILE 'Desktop\Hydro Chrome.lnk'
if (Test-Path $HydroLnk) {
    Remove-Item $HydroLnk -Force -ErrorAction SilentlyContinue
}

Write-Host '[3/3] Go cai dat hoan tat! Hay xoa extension khoi chrome://extensions neu muon.' -ForegroundColor Cyan
