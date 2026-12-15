# AETHER v5 — UE 5.8 Standalone 4K Stage + Mood-Driven AI Scene Director

Clean standalone **Unreal Engine 5.8** (`-game` window, no Unreal Editor UI) with grounded high-poly articulated android heroes (`SKM_Quinn_Simple` / `SKM_Manny_Simple` or custom `.fbx`/`.glb` imports), sculpted `GeometryScript` architectural meshes, 2048×2048 PBR textures, Lumen reflections, and SM6 Volumetric Fog, driven live at 60 Hz by Rust audio DSP (`aether-audio`) and local **Ollama (`gemma-4-12B`)** dynamic AI scene generation.

## Features
- **Mood-Aware Live Choreography**: `aether-audio` computes spectral `brightness` and `harmonicity` to classify musical mood (`MELANCHOLIC`, `ETHEREAL`, `HYPNOTIC`, `TENSION`, `EUPHORIC`, `AGGRESSIVE`). UE 5.8 smoothly interpolates grounded `PoseableMeshComponent` bone rotations (head pitch, spine bow, arm raise/spread, half-time sway) with zero goofy punching or floating.
- **Tolerant Ollama Scene Generation**: All scene blueprint fields default cleanly and stray LLM entries are filtered, while mood shifts trigger expressive stage, lighting, and hero pose updates in `auto` mode.
- **Sculpted Architecture Meshes**: Six procedural `GeometryScript` meshes baked under `/Game/Meshes/` (`SM_BeveledRing`, `SM_CathedralArch`, `SM_FlutedColumn`, `SM_BeveledMonolith`, `SM_ObsidianShard`, `SM_HeroPlinth`) paired with `M_AetherHero` (`T_Quinn_01_N` + `T_Quinn_01_MRA` + Fresnel obsidian/kintsugi seams).
- **1-Click Custom Hero Importer**: Drop any humanoid `.fbx`, `.glb`, or `.gltf` file into `ue5\AetherStage\ImportHeroes\` and run `.\scripts\import_hero.ps1` to import it into `/Game/Heroes/`.

## How to Run
```powershell
# Standalone stage window (1920x1080) + live system audio + interactive AI prompt console
.\scripts\launch_ue5.ps1

# Fullscreen 4K stage + scripted 128 BPM audio + automatic AI scene generation
.\scripts\launch_ue5.ps1 -Width 3840 -Height 2160 -Fullscreen -FakeAudio -AutoAI

# Import custom humanoid .fbx / .glb / .gltf models from ue5\AetherStage\ImportHeroes\
.\scripts\import_hero.ps1
```

In the `director>` console while the stage is running:
- Type **`1`–`6`** for presets (`hero_void`, `orbital_sanctuary`, `shattered_cathedral`, `crimson_citadel`, `chrome_abyss`, `solar_eclipse`)
- Type **`auto`** to toggle automatic AI scene generation on musical mood/section shifts
- Type **`sad`**, **`euphoric`**, **`ethereal`**, **`hypnotic`**, **`tension`**, or **`aggressive`** to trigger an immediate mood-matched scene and hero choreography
- Type **`drop`**, **`break`**, **`build`**, **`intro`**, or **`auto_sec`** to override section intensity
- Type **any text description** (e.g. `"sorrowful chrome angel inside dark cathedral arches"`) to have Gemma-4 12B build and push a brand-new UE 5.8 scene live over UDP `:9801`
