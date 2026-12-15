# Uninstall Passgen for the current Windows user.
$ErrorActionPreference = "SilentlyContinue"

Get-Process -Name "passgen" | Stop-Process -Force

$shortcutPath = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs\Passgen.lnk"
if (Test-Path $shortcutPath) { Remove-Item -Force $shortcutPath }

Remove-Item -Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Passgen" -Recurse -Force
Remove-Item -Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\App Paths\passgen.exe" -Recurse -Force

$installDir = Join-Path $env:LOCALAPPDATA "Programs\Passgen"
if (Test-Path $installDir) {
    Start-Process powershell.exe -WindowStyle Hidden -ArgumentList "-NoProfile -Command `"Start-Sleep -Milliseconds 400; Remove-Item -LiteralPath '$installDir' -Recurse -Force`""
}

Write-Output "Uninstalled Passgen"
