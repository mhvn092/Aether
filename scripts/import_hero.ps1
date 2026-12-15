$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $PSScriptRoot
$UE5Cmd = "D:\Unreal.Engine-v5.8.4-Compiled_www.P30Day.ir\UE_5.8\Engine\Binaries\Win64\UnrealEditor-Cmd.exe"
$Proj = "$Root\ue5\AetherStage\AetherStage.uproject"
$Script = "$Root\ue5\AetherStage\Scripts\import_custom_hero.py"
$DropDir = "$Root\ue5\AetherStage\ImportHeroes"

if (-not (Test-Path $UE5Cmd)) {
    throw "UnrealEditor-Cmd.exe not found at $UE5Cmd"
}

$Files = Get-ChildItem -Path $DropDir -File -ErrorAction SilentlyContinue | Where-Object { $_.Extension -in ".fbx", ".glb", ".gltf" }
if (-not $Files) {
    Write-Host "No .fbx / .glb / .gltf models found in:" -ForegroundColor Yellow
    Write-Host "  $DropDir" -ForegroundColor Cyan
    Write-Host "Drop a humanoid FBX or GLB file there and re-run .\scripts\import_hero.ps1" -ForegroundColor Gray
    exit 0
}

Write-Host "Importing $($Files.Count) custom hero model(s) into UE 5.8 (/Game/Heroes/)..." -ForegroundColor Cyan
$env:AETHER_NO_STARTUP = "1"
$env:AETHER_VERIFY_4K = "0"

& $UE5Cmd $Proj "-ExecutePythonScript=$Script" -NoZenAutoLaunch -nullrhi -unattended -nopause -nosplash

$LogFile = "$Root\ue5\AetherStage\Saved\Logs\AetherStage.log"
if (Test-Path $LogFile) {
    Select-String -Path $LogFile -Pattern "AETHER HERO IMPORT" | Select-Object -Last 20 | ForEach-Object { $_.Line }
}
