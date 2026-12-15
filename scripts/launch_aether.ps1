param(
    [ValidateSet("monolith", "cathedral", "surface", "figure")]
    [string]$Scene = "monolith",
    [int]$Width = 1920,
    [int]$Height = 1080,
    [float]$RenderScale = 0.75,
    [switch]$Fullscreen,
    [switch]$FakeAudio,
    [switch]$InputMic
)

$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $PSScriptRoot

Write-Host "Building AETHER v4 (release, offline)..." -ForegroundColor Cyan
cargo build --release --offline --manifest-path "$Root\Cargo.toml"

$ArgsList = @(
    "--scene", $Scene,
    "--width", $Width,
    "--height", $Height,
    "--render-scale", $RenderScale
)
if ($Fullscreen) { $ArgsList += "--fullscreen" }
if ($FakeAudio) { $ArgsList += "--fake-audio" }
if ($InputMic) { $ArgsList += "--input-mic" }

Write-Host "Launching aether-app ($Scene @ ${Width}x${Height})..." -ForegroundColor Green
& "$Root\target\release\aether-app.exe" @ArgsList
