# AETHER v5 — Next Session Roadmap

Captured at the end of the UE 5.8 mood-choreography & sculpted-mesh milestone so tomorrow's session picks up directly on visual polish, responsiveness, assets, and musical direction.

---

## 1. Continuous Movement & Eliminating Slow AI Latency

**Problem today:**
- While waiting for Ollama (`gemma-4-12B`) to return a new scene JSON, the hero holds a mostly static pose with slight arm/hand hover instead of organic full-body performance.
- Synchronous/large-model Ollama calls take too long, making scene changes feel disconnected from the beat.

**Plan for tomorrow:**
1. **Always-On Living Performance Layer (`aether_live.py`)**:
   - Even before or between AI responses, drive continuous multi-harmonic body phrasing locked to `beat_phase` and `bar`: gentle weight shifts across pelvis/thighs/calves, natural elbow + wrist + hand flow (`hand_l`, `hand_r`), breathing ribcage expansion (`spine_02`/`spine_03`), and subtle head/gaze tracking so hands never look stiff or frozen.
2. **Zero-Latency Pre-Generated Mood Queue (`aether-director`)**:
   - Pre-warm a ring buffer of 2–3 Ollama scenes ahead of time per upcoming mood (`MELANCHOLIC`, `EUPHORIC`, `ETHEREAL`, `TENSION`, `AGGRESSIVE`, `HYPNOTIC`) in background worker threads so swaps land **instantly (<50 ms)** on the next musical downbeat / bar boundary (`bar % 4 == 0`).
3. **Faster Local Structured Inference**:
   - Test a fast 3B–4B local model (`qwen2.5:3b` or `gemma3:4b`) with Ollama `format` JSON schema constraint + `keep_alive: -1` + concise compact diff prompts (e.g. changing palette, light motion, and choreography cues instead of regenerating an entire verbose JSON every time).

---

## 2. High-Quality Hero & Stage Assets (Moving Beyond Dark Mannequin)

**Problem today:**
- `SKM_Quinn_Simple` coated in dark obsidian looks like a monochrome mannequin rather than a striking protagonist or bespoke sculptural creature.

**Plan for tomorrow:**
1. **Hero Character Upgrade (via `.\scripts\import_hero.ps1` + UE5 MetaHuman / Fab / Mixamo)**:
   - Import 1–3 high-detail humanoid rigs into `ue5\AetherStage\ImportHeroes\` (e.g. porcelain sculptor android, luminous holographic sentinel, or expressive MetaHuman/Mixamo performer) so lighting catches real silhouette details, face/visor planes, cloth/armor separation, and rim speculars.
2. **Material Variety & Lighting Contrast**:
   - Break away from dark-on-dark palettes with richer contrast shaders: matte white ceramic/porcelain with gold leaf veins, brushed titanium + subsurface visor glow, glass/ice refraction, and balanced rim/fill lighting so the hero always reads crisply against the architecture.
3. **Megascans Props & Niagara Atmosphere**:
   - Supplement the 6 procedural `GeometryScript` meshes with high-detail Fab/Megascans ruins/monoliths and subtle UE 5.8 **Niagara GPU particle systems** (rising embers on drops, drifting dust/ash/rain in volumetric beams during melancholic breakdowns).

---

## 3. Show Direction, Musical Flow & Continuity

**Problem today:**
- Presets and AI outputs jump independently (`drop -> hero_void -> cathedral -> rings`) without an overarching visual story, palette continuity, or camera grammar across a whole track.

**Plan for tomorrow:**
1. **Storyboard Arc State Machine (`ShowDirector`)**:
   - Track song progression over time (`Intro Awakening -> Building Tension -> Drop Climax -> Fragile Breakdown -> Final Ascension`) so the stage evolves intentionally instead of randomly resetting every 16–32 bars.
2. **Smooth 2–4 Bar Cross-Fades (`aether_live.py`)**:
   - Instead of snapping lights, fog density, emissive colors, and camera angles instantaneously, smoothly interpolate (`lerp`) spotlight colors, volumetric scattering, fog density, and camera distance/elevation over 2–4 bars while phasing architecture in/out cleanly.
3. **Mood-Locked Camera Grammar**:
   - Tie camera framing directly to emotional state: intimate slow push-in + low rim silhouette on `MELANCHOLIC` breakdowns; suspended high angle on `ETHEREAL`; wide sweeping crane/dolly arcs + tight subtle impact micro-shake on `EUPHORIC`/`AGGRESSIVE` drops.

---

## 4. Additional Suggestions for Next Iterations

- **Real Motion-Capture Animation BlendSpace (`AnimBP` / Asset Packs)**:
  - Layer genuine free Mixamo / UE Marketplace expressive contemporary dance, kneeling sorrow, slow walk, and triumph animations inside a UE5 `BlendSpace` / `AnimBP` driven smoothly by mood weights (`melancholic_w`, `euphoric_w`, `tension_w`), with procedural `PoseableMeshComponent` or Control Rig audio micro-accents on top. That will immediately look 10x more lifelike than pure procedural bone rotations alone.
- **Deeper Musical Emotion DSP (`crates/aether-audio`)**:
  - Add 12-bin chromagram (minor vs. major chord/key estimation), onset density (sparse ambient pads vs. dense percussion), and vocal sustainedness so true minor-key sad breakdowns reliably trigger `MELANCHOLIC` even when mid-bass is present.
- **DMX-Style Moving-Head Beam & Laser Array**:
  - Add rhythmic sweeping volumetric spot/beam rigs (`PointLight` / `SpotLight` arrays synced in mirror symmetry on `bar`/`beat_phase`) to give stadium concert scale during drops without adding GPU cost.
- **Live VJ / MIDI Deck Hook (Optional)**:
  - Keep `-AutoAI` hands-free by default while allowing quick 1-key or MIDI controller triggers for manual lighting blinders, fog bursts, and camera cuts.
