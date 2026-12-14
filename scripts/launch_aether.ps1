param(
    [string]$MetaPath = "",
    [float]$LedLatencyMs = 0.0,
    [int]$Width = 2560,
    [int]$Height = 1440,
    [int]$Particles = 2000000,
    [switch]$HeroDemo,
    [switch]$AovDemo
)

$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $PSScriptRoot

Write-Host "Building AETHER release binaries..." -ForegroundColor Cyan
cargo build --release --workspace --manifest-path "$Root\Cargo.toml"

$BrainArgs = @("--led-latency-ms", $LedLatencyMs)
if ($MetaPath -ne "") { $BrainArgs += @("--meta", $MetaPath) }

$StageArgs = @("--width", $Width, "--height", $Height, "--particles", $Particles)
if ($HeroDemo) { $StageArgs += "--hero-demo" }
if ($AovDemo) { $StageArgs += "--aov-demo" }

Write-Host "Starting aether-brain (Web Deck at http://127.0.0.1:3000)..." -ForegroundColor Green
$brain = Start-Process -FilePath "$Root\target\release\aether-brain.exe" -ArgumentList $BrainArgs -PassThru

try {
    Write-Host "Starting aether-stage (120 Hz Master Shield)..." -ForegroundColor Green
    & "$Root\target\release\aether-stage.exe" @StageArgs
} finally {
    if ($brain -and !$brain.HasExited) {
        Stop-Process -Id $brain.Id -Force
    }
}
