# Install Passgen for the current Windows user (Start Menu + Installed Apps + App Paths).
$ErrorActionPreference = "Stop"

$repoRoot = Split-Path -Parent $PSScriptRoot
$exeSource = Join-Path $repoRoot "target\release\passgen.exe"
$iconSource = Join-Path $repoRoot "assets\passgen.ico"

if (-not (Test-Path $exeSource)) {
    throw "Release binary not found at $exeSource. Run 'cargo build --release' first."
}

$installDir = Join-Path $env:LOCALAPPDATA "Programs\Passgen"
New-Item -ItemType Directory -Force -Path $installDir | Out-Null

$exeDest = Join-Path $installDir "passgen.exe"
$iconDest = Join-Path $installDir "passgen.ico"
$uninstallDest = Join-Path $installDir "uninstall.ps1"

Copy-Item -Force $exeSource $exeDest
if (Test-Path $iconSource) { Copy-Item -Force $iconSource $iconDest }
Copy-Item -Force (Join-Path $PSScriptRoot "uninstall.ps1") $uninstallDest

# Start Menu shortcut
$startMenuDir = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs"
$shortcutPath = Join-Path $startMenuDir "Passgen.lnk"
$wsh = New-Object -ComObject WScript.Shell
$sc = $wsh.CreateShortcut($shortcutPath)
$sc.TargetPath = $exeDest
$sc.WorkingDirectory = $installDir
$sc.IconLocation = "$exeDest,0"
$sc.Description = "Minimalist Cryptographic Password Generator"
$sc.Save()

# Windows Settings > Installed Apps registration (per-user, no admin required)
$uninstallKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Passgen"
New-Item -Path $uninstallKey -Force | Out-Null
$sizeKb = [int][Math]::Ceiling((Get-Item $exeDest).Length / 1KB)
Set-ItemProperty -Path $uninstallKey -Name "DisplayName" -Value "Passgen"
Set-ItemProperty -Path $uninstallKey -Name "DisplayVersion" -Value "0.1.0"
Set-ItemProperty -Path $uninstallKey -Name "Publisher" -Value "SanderNL10"
Set-ItemProperty -Path $uninstallKey -Name "InstallLocation" -Value $installDir
Set-ItemProperty -Path $uninstallKey -Name "DisplayIcon" -Value "$exeDest,0"
Set-ItemProperty -Path $uninstallKey -Name "EstimatedSize" -Value $sizeKb -Type DWord
Set-ItemProperty -Path $uninstallKey -Name "NoModify" -Value 1 -Type DWord
Set-ItemProperty -Path $uninstallKey -Name "NoRepair" -Value 1 -Type DWord
Set-ItemProperty -Path $uninstallKey -Name "UninstallString" -Value "powershell.exe -NoProfile -ExecutionPolicy Bypass -File `"$uninstallDest`""

# App Paths registration so Win+R -> passgen works
$appPathKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\App Paths\passgen.exe"
New-Item -Path $appPathKey -Force | Out-Null
Set-ItemProperty -Path $appPathKey -Name "(Default)" -Value $exeDest
Set-ItemProperty -Path $appPathKey -Name "Path" -Value $installDir

Write-Output "Installed Passgen to $exeDest"
Write-Output "Start Menu shortcut: $shortcutPath"
