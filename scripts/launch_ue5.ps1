param(
    [string]$Preset = "eve_void",
    [int]$Width = 1920,
    [int]$Height = 1080,
    [switch]$Fullscreen,
    [switch]$FakeAudio,
    [switch]$AutoAI,
    [switch]$ManualOnly,
    [switch]$InputMic
)

$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $PSScriptRoot
$UE5Exe = "D:\Unreal.Engine-v5.8.4-Compiled_www.P30Day.ir\UE_5.8\Engine\Binaries\Win64\UnrealEditor.exe"
$Proj = "$Root\ue5\AetherStage\AetherStage.uproject"

if (-not (Test-Path $UE5Exe)) {
    throw "UnrealEditor.exe not found at $UE5Exe"
}

# Stop any stale aether-director before rebuilding
Get-Process aether-director -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue

Write-Host "Building AETHER v6 Rust director (offline release)..." -ForegroundColor Cyan
cargo build --release --offline -p aether-director --manifest-path "$Root\Cargo.toml"

if ((Get-Command ollama -ErrorAction SilentlyContinue) -and -not (Get-Process ollama -ErrorAction SilentlyContinue)) {
    Write-Host "Starting Ollama daemon for live AI scene generation..." -ForegroundColor DarkCyan
    Start-Process -FilePath "ollama" -ArgumentList "serve" -WindowStyle Hidden
    Start-Sleep -Seconds 2
}

$env:AETHER_NO_STARTUP = "0"
$env:AETHER_VERIFY_4K = "0"

$UeArgs = @($Proj, "-game", "-ResX=$Width", "-ResY=$Height", "-nosplash", "-NoZenAutoLaunch")
if ($Fullscreen) { $UeArgs += "-fullscreen" } else { $UeArgs += "-windowed" }

Write-Host "Launching AETHER v6 Cybernetic Opera Stage (${Width}x${Height}, no Editor UI)..." -ForegroundColor Green
$ueProc = Start-Process -FilePath $UE5Exe -ArgumentList $UeArgs -PassThru

$DirArgs = @("--preset", $Preset)
if ($FakeAudio) { $DirArgs += "--fake-audio" }
if (-not $ManualOnly) { $DirArgs += "--auto-ai" }
if ($InputMic) { $DirArgs += "--input-mic" }

Write-Host "Starting AETHER v5 Audio + AI Scene Director..." -ForegroundColor Green
try {
    & "$Root\target\release\aether-director.exe" @DirArgs
} finally {
    if ($ueProc -and !$ueProc.HasExited) {
        Stop-Process -Id $ueProc.Id -Force -ErrorAction SilentlyContinue
    }
}
