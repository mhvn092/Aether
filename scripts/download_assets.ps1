$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $PSScriptRoot
$BaseUrl = "https://huggingface.co/datasets/Linzhan/Mixamo-Animations-Characters/resolve/main"
$HeroesDir = "$Root\ue5\AetherStage\ImportHeroes"
$AnimsDir = "$Root\ue5\AetherStage\ImportAnims"

New-Item -ItemType Directory -Force -Path $HeroesDir, $AnimsDir | Out-Null

$Characters = @(
    @{ Url = "$BaseUrl/character_refined/Vanguard_By_T._Choonyung.fbx"; Out = "$HeroesDir\Vanguard.fbx" },
    @{ Url = "$BaseUrl/character_refined/Eve_By_J.Gonzales.fbx";        Out = "$HeroesDir\Eve.fbx" },
    @{ Url = "$BaseUrl/character_refined/Nightshade_J_Friedrich.fbx";   Out = "$HeroesDir\Nightshade.fbx" }
)

$Animations = @(
    "Sad_Idle.fbx",
    "Defeat.fbx",
    "Praying_4.fbx",
    "Praying_2.fbx",
    "Agony.fbx",
    "Spell_Casting.fbx",
    "Magic_Heal.fbx",
    "Hip_Hop_Dancing_17.fbx",
    "Hip_Hop_Dancing_5.fbx",
    "Rumba_Dancing.fbx",
    "House_Dancing.fbx",
    "House_Dancing_2.fbx",
    "Hip_Hop_Dancing_15.fbx",
    "Victory.fbx",
    "Robot_Hip_Hop_Dance.fbx",
    "Breakdance_Uprock.fbx",
    "Roar.fbx",
    "Standing_2H_Magic_Area_Attack_02.fbx"
)

function Get-AssetFile([string]$Url, [string]$OutPath) {
    if ((Test-Path $OutPath) -and ((Get-Item $OutPath).Length -gt 10240)) {
        Write-Host "[SKIP] $(Split-Path -Leaf $OutPath)" -ForegroundColor DarkGray
        return
    }
    Write-Host "[GET ] $(Split-Path -Leaf $OutPath) ..." -ForegroundColor Cyan
    & curl.exe --ssl-no-revoke -L --fail --retry 3 -s -S $Url -o $OutPath
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path $OutPath)) {
        Invoke-WebRequest -Uri $Url -OutFile $OutPath -UseBasicParsing
    }
    $len = (Get-Item $OutPath).Length
    if ($len -le 10240) {
        throw "Downloaded file too small ($len bytes): $OutPath"
    }
}

foreach ($c in $Characters) {
    Get-AssetFile $c.Url $c.Out
}

foreach ($a in $Animations) {
    Get-AssetFile "$BaseUrl/animation_motion/$a" "$AnimsDir\$a"
}

Write-Host "`nDownloaded Mixamo pack summary:" -ForegroundColor Green
Get-ChildItem $HeroesDir -Filter "*.fbx" | Select-Object Name, @{N='MB';E={[math]::Round($_.Length/1MB,2)}} | Format-Table -AutoSize
Write-Host ("Animations ready: {0} .fbx clips in {1}" -f (Get-ChildItem $AnimsDir -Filter "*.fbx").Count, $AnimsDir) -ForegroundColor Green
