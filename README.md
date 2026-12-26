# AETHER v6.2 — Pure Void + Eve Real-Mocap Concert Stage

> **Status: Archived.** Development on the headless UE 5.8 real-time 3D character approach has stopped here. The reusable real-time audio engine (`crates/aether-audio`) has been carried forward into the new archival-cinema audiovisual engine at `C:\projects\liminal-av`.

Standalone **Unreal Engine 5.8** (`-game`, no Editor UI) driven at 60 Hz by `aether-audio` + `aether-director`.

## Project Archived — Why v6.2 Is the Best We Could Do Here

Stopping here is an honest engineering call. After iterating through procedural rigs, UE5 mannequins, museum statues, volumetric sets, and retargeted Mixamo mocap, v6.2 hit four hard structural ceilings that more scripting cannot overcome:

1. **Source Motion Ceiling:** The 18 Mixamo clips are generic game mocap unchoreographed to music — not expressive contemporary choreography. Looping or speed-warping stock game animations never produces musical phrasing, weight transfer, or emotional intention.
2. **Model & Secondary-Motion Ceiling:** `Eve` is a ~2015 game mesh with no facial rig/blendshapes, no eye tracking, no breathing chest rig, and no cloth/hair simulation. Even under strong lighting and subsurface shaders, close-ups read as stiff and lifeless.
3. **Headless Tooling Ceiling:** Headless UE 5.8 Python scripting cannot hand-author a motion-matching Animation Blueprint, inertialization, foot-locking IK, and Control Rig secondary-motion polish. Python-constructed `BlendSpace` triangulation also fails to bake properly in `-game`, forcing direct `AnimSequence` playback.
4. **Verification Blind Spot:** Evaluating a live motion stage from single 4K still frames masked temporal stiffness, awkward hand holds, and hard clip transitions that are immediately obvious in motion.

### What Succeeded & Moves Forward
The Rust audio DSP stack (`crates/aether-audio`) is solid and production-ready: lock-free WASAPI loopback via `cpal`, 2048-pt FFT, attack/release envelopes, BPM/bar tracking, section detection (`Intro`/`Build`/`Drop`/`Break`), mood classification, and strict `pulse_activity < 0.28` ambient lock. It is reused directly in the successor project (`C:\projects\liminal-av`), which replaces headless 3D character animation with curated archival/stock cinema, unified film grading, optical slow-motion, and Kuleshov emotional counterpoint.

## What Changed in v6.2 (Post-Regression Fix)
- **Zero UE5 Mannequins:** `SKM_Quinn_Simple` / `SKM_Manny_Simple` and `PoseableMeshComponent` procedural Euler offsets are permanently removed.
- **Real Hero (`Eve`) + High-Detail Subsurface Shader (`M_AetherEve`):** Uses `/Game/Heroes/Eve/Eve` (15.3 MB mesh with real face, hair, fingers, and normals) with 4 finishes: `cyber_porcelain`, `native_cinema`, `obsidian_chrome`, and `liquid_silver`. Custom MetaHuman/FBX heroes can still be dropped into `ue5\AetherStage\ImportHeroes\`.
- **Real 9-Clip Mixamo Mocap BlendSpace (`BS_AetherPerformance`):** Designed to blend `Sad_Idle`, `Praying_4`, `Magic_Heal`, `Agony`, `Spell_Casting`, `Standing_2H_Magic_Area_Attack_02`, `Roar`, `House_Dancing`, and `House_Dancing_2` driven by `(Energy, Valence)` + BPM-synced play rate (with strict `pulse < 0.28` ambient lock so beatless music never dances). Note that due to the headless `BlendSpace` triangulation baking limitation noted above, `-game` playback fell back to direct retargeted `AnimSequence` playback on `Eve_Skeleton`.
- **Pure Infinite `#000000` Volumetric Void:** All boxy background slabs (`SM_ForegroundPier`, `SM_MonolithFrame`, `SM_SplitObeliskHalf`) removed. Only the horizonless rippling obsidian mirror floor (`M_AetherFloor`), diagonal volumetric beam blades, and soft Gaussian bokeh dust (`M_AetherDust`) surround Eve (with optional single thin `eclipse_ring`).

## How to Run
```powershell
.\scripts\launch_ue5.ps1
# 4K fullscreen demo mode:
.\scripts\launch_ue5.ps1 -Width 3840 -Height 2160 -Fullscreen -FakeAudio
```

Presets **`1`–`6`**: `eve_void`, `lunar_solitude`, `ethereal_ritual`, `kinetic_build`, `amber_ascension`, `crimson_eclipse`.
Spec history: [V6-DE-VECCHI-STAGE-SPEC.md](docs/V6-DE-VECCHI-STAGE-SPEC.md).
