$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $PSScriptRoot
$SculptDir = "$Root\ue5\AetherStage\ImportSculptures"
$TexDir = "$Root\ue5\AetherStage\SourceTextures\PolyHaven"
New-Item -ItemType Directory -Force -Path $SculptDir, $TexDir | Out-Null

function Get-FileSafe([string]$Url, [string]$OutPath) {
    if ((Test-Path $OutPath) -and ((Get-Item $OutPath).Length -gt 51200)) {
        Write-Host "[SKIP] $(Split-Path -Leaf $OutPath)" -ForegroundColor DarkGray
        return
    }
    Write-Host "[GET ] $(Split-Path -Leaf $OutPath) ..." -ForegroundColor Cyan
    & curl.exe --ssl-no-revoke -L --fail --retry 3 -s -S $Url -o $OutPath
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path $OutPath)) {
        Invoke-WebRequest -Uri $Url -OutFile $OutPath -UseBasicParsing
    }
    $len = (Get-Item $OutPath).Length
    if ($len -le 51200) {
        throw "Downloaded file too small ($len bytes): $OutPath"
    }
}

function Pick-TexEntry($Data, [string]$Channel) {
    $block = $Data.$Channel
    if (-not $block -or -not $block.'4k') { return $null }
    $k4 = $block.'4k'
    foreach ($ext in @("jpg", "png", "exr")) {
        if ($k4.$ext -and $k4.$ext.url) {
            return @{ Ext = $ext; Url = $k4.$ext.url }
        }
    }
    return $null
}

$Sculptures = @(
    @{ Id = "marble_bust_01";  Stem = "marble_bust" },
    @{ Id = "gothic_statue";   Stem = "gothic_statue" },
    @{ Id = "lion_head";       Stem = "lion_head" },
    @{ Id = "horse_statue_01"; Stem = "horse_statue" }
)

foreach ($s in $Sculptures) {
    $meta = Invoke-RestMethod "https://api.polyhaven.com/files/$($s.Id)" -TimeoutSec 20
    $fbxUrl = $meta.fbx.'4k'.fbx.url
    if (-not $fbxUrl) { throw "No 4k FBX URL for $($s.Id)" }
    Get-FileSafe $fbxUrl "$SculptDir\$($s.Stem).fbx"

    # Prefer JPG/PNG in fbx include if available, else fall back to 4k EXR/JPG channels
    $inc = $meta.fbx.'4k'.fbx.include
    foreach ($pair in @(@{Key="Diffuse"; Name="diff"}, @{Key="nor_dx"; Name="nor_dx"}, @{Key="arm"; Name="arm"})) {
        $entry = Pick-TexEntry $meta $pair.Key
        if ($entry) {
            Get-FileSafe $entry.Url "$SculptDir\$($s.Stem)_$($pair.Name).$($entry.Ext)"
        }
    }
}

$ArchTextures = @("marble_01", "slate_floor", "granite_wall")
foreach ($tId in $ArchTextures) {
    $meta = Invoke-RestMethod "https://api.polyhaven.com/files/$tId" -TimeoutSec 20
    foreach ($pair in @(@{Key="Diffuse"; Name="diff"}, @{Key="nor_dx"; Name="nor_dx"}, @{Key="arm"; Name="arm"})) {
        $entry = Pick-TexEntry $meta $pair.Key
        if ($entry) {
            Get-FileSafe $entry.Url "$TexDir\${tId}_$($pair.Name).$($entry.Ext)"
        }
    }
}

Write-Host "`nDownloaded 4K Poly Haven Sculptures:" -ForegroundColor Green
Get-ChildItem $SculptDir | Select-Object Name, @{N='MB';E={[math]::Round($_.Length/1MB,2)}} | Format-Table -AutoSize
Write-Host "Downloaded 4K Poly Haven PBR Textures:" -ForegroundColor Green
Get-ChildItem $TexDir | Select-Object Name, @{N='MB';E={[math]::Round($_.Length/1MB,2)}} | Format-Table -AutoSize
