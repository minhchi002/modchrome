$ErrorActionPreference = 'Stop'

$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$RootDir   = Split-Path -Parent $ScriptDir
$DaemonExe = Join-Path $RootDir 'bin\HydroChromeDaemon.exe'
$ExtDir    = Join-Path $RootDir 'extension'
$BackupDir = Join-Path $RootDir 'backup'
$LocalData = Join-Path $env:LOCALAPPDATA 'HydroChromeTheme'
$NmhJson   = Join-Path $LocalData 'com.hydro.chrome.theme.json'
$RegKey    = 'HKCU:\Software\Google\Chrome\NativeMessagingHosts\com.hydro.chrome.theme'
$ExtId     = 'lkekedogpddljlcbfoidcilhjkoajeec'

Write-Host '=== Hydro Chrome Theme Studio — Installer ===' -ForegroundColor Cyan

# 1. Build daemon if binary missing
if (-not (Test-Path $DaemonExe)) {
    Write-Host '[1/5] Dang build HydroChromeDaemon.exe...' -ForegroundColor Yellow
    Push-Location (Join-Path $RootDir 'rust-daemon')
    try {
        cargo build --release
        if ($LASTEXITCODE -ne 0) { throw "Cargo build failed ($LASTEXITCODE)" }
        New-Item -ItemType Directory -Force -Path (Split-Path -Parent $DaemonExe) | Out-Null
        Copy-Item 'target\release\HydroChromeDaemon.exe' $DaemonExe -Force
    } finally {
        Pop-Location
    }
}
Write-Host "[1/5] Daemon OK: $DaemonExe" -ForegroundColor Green

# 2. Ensure directories & default config.json
New-Item -ItemType Directory -Force -Path $BackupDir | Out-Null
New-Item -ItemType Directory -Force -Path (Join-Path $RootDir 'user_media') | Out-Null
New-Item -ItemType Directory -Force -Path $LocalData | Out-Null

# 3. Register Native Messaging Host (HKCU, no admin required)
$nmhObj = [ordered]@{
    name            = 'com.hydro.chrome.theme'
    description     = 'Hydro Chrome Theme Native Messaging Daemon Bridge'
    path            = $DaemonExe
    type            = 'stdio'
    allowed_origins = @("chrome-extension://$ExtId/")
}
$nmhObj | ConvertTo-Json -Depth 4 | Set-Content -Path $NmhJson -Encoding UTF8

New-Item -Path $RegKey -Force | Out-Null
Set-ItemProperty -Path $RegKey -Name '(default)' -Value $NmhJson
Write-Host "[2/5] Native Messaging Host da dang ky: $RegKey" -ForegroundColor Green

# 4. Find Chrome executable & patch / create shortcuts
$ChromeExe = @(
    'C:\Program Files\Google\Chrome\Application\chrome.exe',
    'C:\Program Files (x86)\Google\Chrome\Application\chrome.exe',
    (Join-Path $env:LOCALAPPDATA 'Google\Chrome\Application\chrome.exe')
) | Where-Object { Test-Path $_ } | Select-Object -First 1

$WshShell = New-Object -ComObject WScript.Shell

function Patch-ChromeShortcut {
    param(
        [string]$LnkPath,
        [string]$BackupName
    )
    if (-not (Test-Path $LnkPath)) { return $false }
    try {
        $bakFile = Join-Path $BackupDir $BackupName
        if (-not (Test-Path $bakFile)) {
            Copy-Item $LnkPath $bakFile -Force
        }
        $sc = $WshShell.CreateShortcut($LnkPath)
        $origArgs = [string]$sc.Arguments
        $origTarget = [string]$sc.TargetPath

        # Preserve user profile/other flags if originally pointed to chrome.exe
        $passArgs = '--launch-chrome'
        if ($origTarget -match 'chrome\.exe' -and -not [string]::IsNullOrWhiteSpace($origArgs)) {
            $passArgs = "--launch-chrome $origArgs"
        } elseif ($origTarget -match 'HydroChromeDaemon\.exe' -and -not [string]::IsNullOrWhiteSpace($origArgs)) {
            $passArgs = $origArgs
        }

        $sc.TargetPath = $DaemonExe
        $sc.Arguments = $passArgs
        $sc.WorkingDirectory = $RootDir
        if ($ChromeExe) { $sc.IconLocation = "$ChromeExe,0" }
        $sc.Save()
        return $true
    } catch {
        return $false
    }
}

$patchedAny = $false
if (Patch-ChromeShortcut -LnkPath (Join-Path $env:USERPROFILE 'Desktop\Google Chrome.lnk') -BackupName 'UserDesktop_Google_Chrome.lnk') {
    Write-Host '[3/5] Da cap nhat shortcut Google Chrome tren User Desktop' -ForegroundColor Green
    $patchedAny = $true
}
if (Patch-ChromeShortcut -LnkPath (Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\Google Chrome.lnk') -BackupName 'StartMenu_Google_Chrome.lnk') {
    Write-Host '[3/5] Da cap nhat shortcut Google Chrome trong Start Menu' -ForegroundColor Green
    $patchedAny = $true
}
if (Patch-ChromeShortcut -LnkPath 'C:\Users\Public\Desktop\Google Chrome.lnk' -BackupName 'PublicDesktop_Google_Chrome.lnk') {
    Write-Host '[3/5] Da cap nhat C:\Users\Public\Desktop\Google Chrome.lnk (da backup)' -ForegroundColor Green
    $patchedAny = $true
} else {
    Write-Host '[3/5] Bo qua Public Desktop shortcut (khong co quyen ghi / Admin) — tao shortcut rieng cho User...' -ForegroundColor Yellow
}

$HydroLnk = Join-Path $env:USERPROFILE 'Desktop\Hydro Chrome.lnk'
$scNew = $WshShell.CreateShortcut($HydroLnk)
$scNew.TargetPath = $DaemonExe
$scNew.Arguments = '--launch-chrome'
$scNew.WorkingDirectory = $RootDir
$scNew.Description = 'Launch Google Chrome with Hydro D3D11 Live Theme & Glass Frame'
if ($ChromeExe) { $scNew.IconLocation = "$ChromeExe,0" }
$scNew.Save()
Write-Host "[3/5] Da tao shortcut: $HydroLnk" -ForegroundColor Green

# 5. Start daemon now
Get-Process -Name 'HydroChromeDaemon' -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 200
Start-Process -FilePath $DaemonExe -ArgumentList '--daemon' -WorkingDirectory $RootDir
Start-Sleep -Milliseconds 600

$pingOk = $false
try {
    $resp = Invoke-RestMethod -Uri 'http://127.0.0.1:47821/ping' -TimeoutSec 2
    if ($resp.ok) { $pingOk = $true }
} catch {}

if ($pingOk) {
    Write-Host '[4/5] HydroChromeDaemon dang chay tren http://127.0.0.1:47821' -ForegroundColor Green
} else {
    Write-Host '[4/5] Daemon da khoi chay (cho Chrome mo de gan overlay)' -ForegroundColor Yellow
}

Write-Host ''
Write-Host '[5/5] BUOC CUOI TRONG CHROME:' -ForegroundColor Cyan
Write-Host '  1. Mo Chrome va truy cap: chrome://extensions'
Write-Host '  2. Bat "Developer mode" (Che do cho nha phat trien) o goc tren phai'
Write-Host "  3. Bam 'Load unpacked' -> chon thu muc: $ExtDir" -ForegroundColor White
Write-Host "  4. (Tuy chon) Load them Frame Theme trong: $(Join-Path $RootDir 'frame-themes\hydro-furina')" -ForegroundColor Gray
Write-Host '  5. Mo Tab moi -> thuong thuc + bam Studio (Ctrl+Shift+H) de tuy chinh!'
Write-Host ''
