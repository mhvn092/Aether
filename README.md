# AETHER v7.0 — Local AI 3D Choreography (`MoMask`) + Video-to-Mocap Stage

Standalone **Unreal Engine 5.8** (`-game`, no Editor UI) driven at 60 Hz by `aether-audio` + `aether-director`, now powered by **locally AI-generated 3D choreography (`MoMask`)** and an optional **video-to-mocap pipeline** retargeted analytically onto `Eve_Skeleton`.

## What Changed in v7.0 (Replacing Generic Mixamo Loops)
- **Local Text-to-Motion AI (`MoMask` / HumanML3D):** `scripts/generate_ai_motions.py` runs completely offline in `.venv-motion` (`tools/momask`, CLIP `ViT-B/32`, RVQ + Mask + Residual Transformers) and synthesizes **18 bespoke emotion-mapped 3D performances** (3 per mood: `MELANCHOLIC`, `ETHEREAL`, `TENSION`, `HYPNOTIC`, `EUPHORIC`, `AGGRESSIVE`) in ~7 seconds on CPU.
  - Cubic-spline resampled `20 -> 30 FPS`, Savitzky-Golay smoothed, seamlessly loop-closed, and stage-centered so Eve never walks out of the hero spotlight.
- **Video-to-Mocap Drop-In (`scripts/video_to_motion.py`):** Drop any `.mp4`/`.mov`/`.mkv`/`.webm` dancer/actor clip into `motion_videos/<mood>/` and convert it into the exact same `(N, 22, 3)` HumanML3D `.npz` format (requires `mediapipe`).
- **Analytic Twist-Free Retargeter (`ue5/AetherStage/Scripts/import_ai_motion.py`):** Measures `Eve_Skeleton`'s exact reference pose (`Left=+X`, `Forward=+Y`, `Up=+Z`), solves twist-free component-space bone rotations top-down (zero neck stretching, zero backward limbs), grounds feet cleanly on `Z = 0`, adds subtle chest breathing, and curls fingers naturally per mood into `/Game/Anims/EveAI/*.uasset`.
- **Full-Body 3/4 Sculptural Cinema Framing:** Replaced tight static face close-ups with `void_sculpture_3q`, `void_wide`, `void_low_dolly`, and `void_orbit` over the horizonless obsidian mirror floor.
- **Temporal Motion Verification (`render_verify_motion.py`):** Captures 12 sequential frames (`3.6s`) into 4x3 motion contact strips + preview MP4s instead of relying on single still frames.

## Generate / Add Your Own Choreography
```powershell
# Regenerate all 18 emotion-mapped AI clips (edit PROMPTS in scripts/generate_ai_motions.py):
.\.venv-motion\Scripts\python.exe .\scripts\generate_ai_motions.py

# Optional: extract mocap from real dancer videos dropped in motion_videos\<mood>\:
.\.venv-motion\Scripts\python.exe .\scripts\video_to_motion.py

# Import into UE 5.8 Eve_Skeleton (/Game/Anims/EveAI/*):
& "D:\Unreal.Engine-v5.8.4-Compiled_www.P30Day.ir\UE_5.8\Engine\Binaries\Win64\UnrealEditor-Cmd.exe" `
  "d:\Audio-Visualizer-V2\ue5\AetherStage\AetherStage.uproject" -nullrhi -unattended -nop4 -nosplash `
  -ExecutePythonScript="d:\Audio-Visualizer-V2\ue5\AetherStage\Scripts\import_ai_motion.py"
```

## Run the Live Stage
```powershell
.\scripts\launch_ue5.ps1
# 4K fullscreen demo mode:
.\scripts\launch_ue5.ps1 -Width 3840 -Height 2160 -Fullscreen -FakeAudio
```

## Verification Notes
- Both `melancholic_03` (`Lunar Ice`) and `euphoric_02` (`Molten Amber`) were verified as 12-frame sequential motion strips (`captures/ue5_v7_motion_*_strip.png`) and MP4 previews (`captures/ue5_v7_motion_*.mp4`) in UE 5.8 `-game`.
- Note: `Eve` still lacks a facial rig/cloth simulation; sculptural full-body lighting and framing play to the strength of the AI choreography rather than static face close-ups. For archival-cinema/stock-footage audiovisuals, see the companion project at `C:\projects\liminal-av`.

Spec history: [V6-DE-VECCHI-STAGE-SPEC.md](docs/V6-DE-VECCHI-STAGE-SPEC.md).
