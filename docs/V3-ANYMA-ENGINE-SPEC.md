# AETHER v3 — Multi-Engine Live Audio-Visual Concert Architecture

> **Status:** Architecture & Build Specification (Post-`v2-archive-checkpoint`, commit `afb9571`)  
> **Hardware Target:** NVIDIA GeForce RTX 3080 (12 GB VRAM) · Intel Core i5-13400 · 31.8 GB RAM · Windows 10/11  
> **Core Principle:** Keep the proven real-time audio/song-attachment brain (`ear`, `clock`, `context`, `gfx`), archive the static v2 renderer/planner bloat to `_archive/v2/`, and rebuild around **4 continuously kinetic, Anyma-caliber visual engines** driven by one unified 120 Hz `AetherBus`.

---

## 1. v2 Post-Mortem & The 5 Iron Rules of v3

### Why v2 Failed Visually
1. **Fake UE5 integration:** The runtime did not run UE5 live. It played a static 4-second looping video plate (`120` frames @ `30 fps`) over a procedural fallback built from Go-generated primitive boxes, capsules, and diamonds.
2. **Over-engineered control plane, under-built pixels:** Thousands of lines of YAML schemas, SQLite Vault leases, ShowBible/ShowScript planners, and 10-phase abstractions surrounded a single repetitive monolith scene that looked boring within 2 seconds.
3. **Lack of continuous kinetic motion:** No real-time GPU particle vortices, no dynamic camera choreography across diverse worlds, no real-time raymarched megastructures or fluid physics, and no live generative AI visual transitions.

### The 5 Iron Rules of v3
1. **Visuals-First:** Every milestone must look arresting at 60–120 FPS in a real-time window before adding metadata, presets, or tooling.
2. **Zero Static-Loop Boredom:** No looping 4-second video plates as a "world". Every active frame must have continuous simulation (GPU particle advection, volumetric beam sweeps, moving cameras, shader morphing, or live latent-space diffusion).
3. **Real 3D Assets + True GPU Simulations:** Use real sculpted `.glb`/`.fbx` heroes, real UE 5.8.4 Lumen/Niagara/Volumetric Fog, and real compute-shader fluid/particle/raymarch systems—never primitive Go-built boxes.
4. **One Clean 120 Hz Audio Bus (`AetherBus`):** Decouple song detection, WASAPI audio capture, and beat tracking (`aether-brain`) completely from rendering so all 4 visual engines subscribe to the same live stream over UDP/WebSocket.
5. **The 60-Second Wow Gate:** Every visual world must pass a 60-second live playback watch test—camera angles, lighting energy, geometry, and motion must evolve noticeably on drops, breaks, and track switches.

---

## 2. Exact Keep vs. Archive Inventory

When Milestone 0 begins, nothing is lost—`v2-archive-checkpoint` is tagged in Git (`afb9571`), and non-reused v2 directories move into `_archive/v2/`.

| Path / Package | Decision | Role in v3 |
|---|---|---|
| `internal/ear/` (`capture.go`, `features.go`, `stft.go`, `tempo.go`, `metadata.go`, `media_windows.go`) | **KEEP** | Core of `aether-brain`: WASAPI loopback audio capture, 64-band log-mel FFT, kick/snare/hat/vocal onset envelopes, BPM/beat-phase tracking, WinRT GSMTC + WMP/Spotify/YouTube/VLC song attachment (with video-session filtering). |
| `internal/clock/` (`clock.go`) | **KEEP** | Canonical `Features` + `Clock` (`BPM`, `Beat`, `BeatPhase`, `Bar`, `Phrase`, `Section`, `DropIn[3]`) snapshot structs. |
| `internal/replay/` | **KEEP** | Deterministic `.wav` replay source for offline benchmarking and visual tuning without live system audio. |
| `internal/context/` (`cover.go`, `oklab.go`, `tags.go`) | **KEEP** | Perceptual OKLab 6-color palette extraction, contrast/warmth metrics, and local/cover-art mood seeding. |
| `gfx/` (`fetcher.go`, `artanalysis.go`) | **KEEP** | Automatic album artwork fetching & caching for the currently playing song. |
| `scripts/get_media.ps1` | **KEEP** | PowerShell fallback media-session reader (GSMTC + WMP `SysListView32` + window-title scraper). |
| `sidecars/ml/` (`server.py`, `E:\colossus-ml-venv`) | **KEEP** | CUDA PyTorch sidecar (`HTDemucs` 4-stem separation, `Beat This!` downbeat tracking, `MiDaS DPT_SwinV2_T_256` cover depth). |
| `internal/room/` | **KEEP (Optional)** | WLED DDP room-lighting UDP bridge & OSC performer input listener. |
| `internal/render/wgpu/` (legacy SDF + box monolith + plate ring) | **ARCHIVE** -> `_archive/v2/` | Replace with clean v3 `engines/gpu-synth/` (keeping only the DPI-aware Win32 window + AgX/blue-noise dither reference). |
| `internal/artdir/`, `internal/director/`, `internal/studio/`, `internal/vault/`, `internal/show/`, `internal/frontier/` | **ARCHIVE** -> `_archive/v2/` | Over-engineered offline planning/SQLite/ShowBible layer; replaced by lightweight `brain` + `AetherBus` + Web DJ Deck. |
| `cmd/`, `shows/`, `styles/`, `spikes/`, `studio_ue/`, `docs/plan/` | **ARCHIVE** -> `_archive/v2/` | v2 prototypes, YAML world clutter, and 4-second MRQ plate scripts. |

---

## 3. High-Level System Architecture (`AETHER`)

`aether-brain` runs as a lightweight standalone daemon/process capturing Windows audio and attached media metadata, broadcasting a 120 Hz state stream over `AetherBus` (local UDP for `< 1 ms` engine sync + WebSocket for the live Web DJ Deck). Any visual engine—or multiple engines blended via Spout2/WebGPU—connects immediately without restarting audio capture.

```mermaid
flowchart TD
    WASAPI["Windows Audio Loopback (WASAPI)"] --> Brain["aether-brain (Go)"]
    Media["GSMTC / Spotify / YouTube / WMP / VLC"] --> Brain
    Cover["Album Cover + OKLab Palette + MiDaS Depth"] --> Brain
    ML["Optional CUDA Sidecar (HTDemucs + BeatThis)"] -.-> Brain

    Brain -->|"UDP 120 Hz (127.0.0.1:9800)"| Bus["AetherBus Protocol"]
    Brain <-->|"WebSocket + REST (:3000)"| Deck["Web DJ Control Deck"]

    Bus --> EngA["Engine A: UE 5.8.4 Live Concert Stage"]
    Bus --> EngB["Engine B: Pure-GPU Generative Synth (120 FPS)"]
    Bus --> EngC["Engine C: Hybrid AI Cinema + 2.5D Depth Deck"]
    Assets["Engine D: Drop-In 3D Hero Assets (.glb/.fbx)"] --> EngA
    Assets --> EngB

    EngA -->|"Direct Display or Spout2 Texture"| Out["1440p / 4K Stage Output"]
    EngB -->|"Direct Display or Spout2 Mixer"| Out
    EngC -->|"Direct Display or Spout2 Texture"| Out
```

---

## 4. The Unified Audio & Song-Attachment Brain (`brain/`)

### 4.1 Real-Time Audio Pipeline (`120 Hz` hop rate)
- **Capture:** `internal/ear/capture.go` (WASAPI loopback on default Windows render endpoint, lock-free atomic snapshot swap).
- **Spectral & Percussive Envelopes:**
  - `64`-band log-mel spectrum (`Bands[64]`, normalized `0..1`).
  - Sub-band transient detectors: `Kick` (`40–120 Hz`), `Snare` (`150–300 Hz` + `2–6 kHz`), `Hat` (`7–15 kHz`), `Vocal` (`300 Hz–3 kHz`).
  - Spectral descriptors: `Loudness`, `Centroid`, `Flatness`, `Chroma[12]` (pitch classes for harmonic color shifts), `Silent`.
- **Musical Clock & Drop Predictor:**
  - Real-time BPM lock, `Beat` counter, `BeatPhase` (`0..1`), `Bar`, `BeatInBar` (`0..3`), `Phrase` (`8`-bar phrasing), `Section` (`Intro`, `Build`, `Drop`, `Break`, `Outro`), and `DropIn[3]` (1/2/4-bar buildup escalation signal).
- **Optional Local File Lookahead (`sidecars/ml`):**
  - When a local track path matches the active song, `HTDemucs` + `Beat This!` pre-computes exact downbeats and stem energy curves (`drums`, `bass`, `vocals`, `other`) in `< 50 s` on the RTX 3080.

### 4.2 Live Song Attachment & Context Seeding
- **Sources:** WinRT `GlobalSystemMediaTransportControls` (`200 ms` poll) + `scripts/get_media.ps1` fallback (`WMP`, `Spotify`, `Chrome/Edge/Firefox YouTube Music`, `Foobar2000`, `MusicBee`, `VLC`) with automatic video-file/player filtering (`Test-IsVideoMedia`).
- **On Track Change Event:**
  1. Resolve album artwork (`gfx/fetcher.go` + local tags/folder).
  2. Extract 6-color perceptual OKLab palette (`primary`, `secondary`, `accent`, `warmth`, `contrast`, `luma`) via `internal/context/oklab.go`.
  3. Generate a deterministic track visual seed + AI prompt descriptor (e.g., *"colossal chrome monoliths, abyssal bioluminescent fog, crimson volumetric lasers"* mapped from mood/palette/title).
  4. Broadcast `TrackEvent` over `AetherBus` so active visual engines morph palettes, switch worlds, or regenerate AI scene themes seamlessly.

### 4.3 `AetherBus` Packet Schema (`udp://127.0.0.1:9800` + `ws://127.0.0.1:3000/ws`)
Compact JSON (or 512-byte binary frame for zero-parse overhead in shaders/UE5):

| Field Group | Fields | Rate |
|---|---|---|
| **Timing & Clock** | `seq`, `t_ms`, `bpm`, `beat`, `beat_phase`, `bar`, `beat_in_bar`, `phrase`, `bar_in_phrase`, `section`, `drop_in_1b`, `drop_in_2b` | `120 Hz` |
| **Audio Envelopes** | `kick`, `snare`, `hat`, `vocal`, `bass`, `mid`, `treble`, `onset`, `loudness`, `centroid`, `flatness`, `silent`, `bands_16[16]`, `chroma[12]` | `120 Hz` |
| **Song & Palette** | `track_id`, `artist`, `title`, `album`, `cover_path`, `palette_rgb[4][3]`, `accent_rgb[3]`, `warmth`, `ai_prompt` | On change + `2 Hz` heartbeat |
| **Director / DJ State** | `active_engine` (`ue5`/`synth`/`ai`/`mix`), `world_id`, `camera_mode`, `energy_mul`, `strobe_armed`, `blackout`, `manual_overrides` | `120 Hz` / immediate |

---

## 5. The 4 Visual Engines

### Engine A — Live Unreal Engine 5.8.4 Native Concert Stage (`engines/ue5-stage/`)
Runs **live in real time** inside Unreal Engine 5.8.4 (DX12 SM6, Lumen GI/Reflections, Nanite, Niagara GPU Simulation, Volumetric Fog)—never pre-baked 4-second video loops.

- **Real-Time Communication Plugin / Bridge:**
  - Use UE 5.8's native `OSC` / `RemoteControl` / Python `slate_post_tick` UDP socket (`127.0.0.1:9800`) OR a lightweight C++ `AetherLivePlugin` (`FUdpSocketReceiver` -> `UWorld` Actor/Niagara/MPC update on GameThread with zero Python GC hitch) driving:
    - **Material Parameter Collection (`MPC_AetherAudio`):** `Kick`, `Snare`, `Hat`, `Vocal`, `Bass`, `BeatPhase`, `AccentColor`, `SecondaryColor`, `EmissiveGain`, `Dissolve`.
    - **Niagara User Parameters (`NS_*`):** `SpawnRateMul`, `CurlStrength`, `VortexSpeed`, `AttractRadius`, `ExplodeImpulse`, `BeamColor`.
- **Core UE5 Concert Subsystems:**
  1. **Niagara GPU Particle Systems (500K–1M particles):**
     - *Surface Disintegration:* Samples the active Hero mesh surface so the colossus fractures/dissolves into swirling glowing embers on breakdowns and snaps back together on Beat 1 of a Drop.
     - *Atmosphere Dust & Ember Vortex:* Beat-turbulent GPU curl-noise field filling the cathedral air.
  2. **Volumetric Concert Lighting Rig (16–32 DMX-Style Moving Heads):**
     - `SpotLight` arrays with `volumetric_scattering_intensity` inside `ExponentialHeightFog` (`VolumetricFog = True`), sweeping pan/tilt curves synced to `Bar`/`Phrase` and snapping to strobe/blinder arrays on `Drop` transitions.
     - **Dynamic Sky/Backdrop Swap:** Smooth transitions between Void Concert Black, High-Key Brutalist Horizon, and Bioluminescent Abyss.
  3. **Multi-Camera Choreography Rig (`8` Dynamic `CineCameraActor` Rigs):**
     - Automated `CameraRigDirector` cuts or blends on 4-bar / 8-bar musical boundaries: *Low-Angle Hero Reveal*, *Orbital Sweeping Crane*, *Close-Up Visor/Material Macro*, *Crowd-POV Silhouette*, *Overhead Architectural God-View*, *Telephoto Moving-Head Silhouette*, *Tracking Dolly Fly-Through*, *Handheld Strobe Shake* (on drops).
- **5 Distinct Live UE5 Concert Worlds (Switchable Live or Auto-Matched to Track):**
  1. **Genesys Chrome Awakening:** Giant liquid-chrome cybernetic hero rising from a mirror-wet obsidian floor with rotating concentric laser halos and particle disintegration.
  2. **Brutalist Sun Monolith:** Monumental sand-blasted concrete megastructures under a blinding amber desert sun, sweeping shadow shafts, and towering brass kinetic pendulums.
  3. **Abyssal Bio-Cathedral:** Deep ocean/void gothic arches with glowing bioluminescent tendrils, pulsing jellyfish-like volumetric membranes, and rising spore streams.
  4. **Cyber-Brutalist Rain Megacity:** Neon-soaked monolith canyon, wet-asphalt specular reflections, vertical light-blade billboards, and sweeping searchlights.
  5. **Singularity Horizon:** Central black-hole accretion ring bending volumetric light shafts, orbiting fractured obsidian shards, and radial particle shockwaves.

---

### Engine B — Pure-GPU Generative Synth (`engines/gpu-synth/`)
Zero-UE-overhead, instant-boot (`< 0.5 s`), locked **120 FPS at 1440p/4K** TouchDesigner/Shadertoy-grade kinetic visual synth (built in Rust + `wgpu` or Go + `gogpu/wgpu` compute/render pipelines). Built for non-stop mathematical beauty and instantaneous response.

- **4 Kinetic Generative Worlds:**
  1. **2M-Particle Strange-Attractor & Curl-Noise Galaxy:**
     - Compute shader updates `2,000,000` particles per frame (`pos`, `vel`, `age`, `hue`) along audio-morphed Thomas/Aizawa/Dadras strange attractors + 3D curl noise.
     - Renders via atomic/additive HDR density splatting into `RGBA16F` + spatial bloom + spectral color ramp from `AetherBus` palette.
  2. **Infinite Raymarched KIFS / Mandelbox Megastructure Flythrough:**
     - Live camera flying continuously through an infinitely repeating alien cathedral/fractal megastructure (`KIFS` folding + metallic PBR reflections + ambient occlusion + volumetric fog scattering).
     - Fractal fold angles, glowing seam veins, and camera roll/thrust modulate smoothly to `Vocal`/`Bass`/`BeatPhase`.
  3. **GPU Navier-Stokes Fluid & Liquid-Mercury Morph Field:**
     - 2D/3D ping-pong compute fluid solver (`advect`, `divergence`, `Jacobi pressure`, `vorticity confinement`) injected with beat-synced emitters + real-time iridescent thin-film normal shading (`liquid chrome / oil-slick`).
  4. **Volumetric Strobe & Sacred Laser Portal Arena:**
     - High-contrast concert lighting simulator: analytical volumetric cone shafts, 32 scanning laser planes, rotating sacred-geometry rings, and floor reflections—zero geometry bottlenecks, razor-sharp at 120 Hz.
- **Unified HDR Finish Chain:** `RGBA16F` -> Jimenez 13-tap Karis Bloom -> AgX Tonemap -> Radial Chromatic Aberration (subtle, onset-coupled) -> 64×64 Blue-Noise Dither.

---

### Engine C — Hybrid AI Generative Cinema (`engines/ai-cinema/`, RTX 3080 CUDA)
Leverages `E:\colossus-ml-venv` (`torch 2.6.0+cu124`) and `E:\ComfyUI` to produce surreal Anyma-style generative imagery without static boredom.

- **Mode C1 — Live Audio-Driven Diffusion Stream (`StreamDiffusion` / `SDXL-Turbo`):**
  - Runs at `512×512` or `768×432` FP16 + TensorRT/torch.compile (`~15–25 FPS` live on RTX 3080, ~4.5 GB VRAM), upscaled via GPU Lanczos/CAS + frame-interpolated to display refresh.
  - **Audio Coupling:**
    - `Kick` & `Bass` inject controlled latent-space noise bursts + radial zoom/warp feedback between frames so imagery *breathes and mutates* on every beat.
    - `TrackEvent` morphs text prompts seamlessly via prompt-travel / cross-attention blending (driven by track mood, genre tags, and OKLab palette).
  - **Prerequisite Note:** Requires local weights (`SDXL-Turbo` or `SD1.5` + `StreamDiffusion` / `LCM-LoRA`) in `E:\ComfyUI\models\` or HuggingFace download access.
- **Mode C2 — Drop-In AI Video Deck + Instant 2.5D Depth Diorama (Works 100% Offline Immediately):**
  - **Cover-Comes-Alive 2.5D Diorama:** On every song change, `MiDaS DPT_SwinV2_T_256` (`~16 ms` on RTX 3080) turns the current album artwork into a displaced 3D parallax mesh + depth buffer, adding live camera orbit, breathing displacement, and depth-occluded concert lasers behind the cover subject.
  - **Drop-In AI Video Loop Deck (`assets/cinema/`):** Drop any high-res AI-generated `.mp4`/`.mkv` clips (Runway, Kling, Sora, ComfyUI AnimateDiff/Wan); the deck beat-warps playback speed (`0.5×` on breaks -> `2.0×` reverse/forward scratch on drops), injects audio-reactive RGB split / strobe / bloom, and crossfades cleanly between clips every 8–16 bars.

---

### Engine D — Drop-In 3D Hero & Performer Asset Rig (`assets/heroes/`)
Turns any external 3D sculpture, robot, creature, or character into a stage-ready concert centerpiece in seconds—solving v2's "grey/white cylinder & mannequin" limitation.

- **Supported Formats:** `.glb`, `.gltf`, `.fbx` (sourced from **Fab / Quixel Megascans**, **Sketchfab** CC0/free statues & mechs, **Mixamo** rigged dancers/characters, or **Meshy/Tripo/TRELLIS** AI-to-3D exports).
- **Auto-Ingestion Pipeline (`tools/ingest_hero.py` + UE5 / GPU-Synth Loader):**
  1. Scan `assets/heroes/*.glb|*.fbx` and inspect bounding box + skeletal rig.
  2. Auto-normalize scale (e.g., `5.5 m` monumental hero height), pivot at feet `(0, 0, 0)`, and forward-facing orientation (`-X` toward main camera).
  3. Generate hero metadata (`hero.json`: bounds, head/chest focal target height, animation clips, surface sample points for particle disintegration).
  4. Bind to **6 One-Click Concert Material Presets**:
     - `liquid_chrome` (mirror metallic `0.04` roughness)
     - `cracked_marble_emissive` (statue stone with glowing audio-reactive fracture veins)
     - `obsidian_glass` (dark refractive/specular silhouette)
     - `holo_wireframe` (scanline + Fresnel edge hologram)
     - `molten_foundry` (scorched iron + glowing orange-red inner heat)
     - `iridescent_pearl` (thin-film color-shifting chrome)
  5. **Drop-In Motion:** Automatically binds embedded skeletal animations (e.g. Mixamo dance/idle/awakening) or procedural breathing/levitation + Niagara surface particle emission.

---

## 6. RTX 3080 12 GB VRAM & Composition Profiles

Running all heavy GPU engines simultaneously at 4K would exceed 12 GB VRAM and starve frame pacing. `AETHER` defines **3 explicit execution profiles** selectable from the Web DJ Deck:

| Profile | Active Engines | Estimated VRAM | Target FPS @ 1440p | Best Use Case |
|---|---|---|---|---|
| **Profile 1: UE5 Live Concert** | `aether-brain` + **Engine A (UE 5.8.4 Live)** + Engine D Heroes | `~5.0 – 6.8 GB` | `60 – 90 FPS` (Lumen + TSR) | Full 3D Anyma stage, Niagara particles, volumetric DMX beams, multi-cam cuts |
| **Profile 2: Hyper-Kinetic Synth + AI** | `aether-brain` + **Engine B (GPU Synth)** + **Engine C (AI Cinema / Depth Diorama)** | `~4.8 – 6.5 GB` | `120 FPS` (Synth) + `20–30 FPS` (AI layer) | Instant-boot non-stop psychedelic/fractal/particle flow + surreal AI morphing |
| **Profile 3: Live Dual-Deck Mixer (Spout2)** | `aether-brain` + **Engine B (120 FPS)** + **Engine C2 (Video/2.5D Deck)** + optional Engine A swap | `~3.5 – 7.5 GB` | `120 FPS` output | Seamless DJ A/B crossfading between fractals, 2M particles, AI cinema clips, and UE5 scenes |

> **Spout2 / Shared Texture Mixing:** On Windows, UE 5.8.4 (via Spout-UE5 or NDI/window capture) and Engine B/C can share GPU textures at zero-copy DX12/Vulkan speed, allowing Engine B to overlay razor-sharp 120 FPS lasers/particles on top of Engine C AI video or composite live crossfades.

---

## 7. Anti-Boredom Choreography & Live Web DJ Deck (`web-deck/`)

### Hard Anti-Boredom Pacing Rules
A visual show **never sits still for more than 4–8 bars**:
1. **Continuous Kinetic Floor:** Even in calm intros, particles drift, volumetric haze rolls, and the camera executes slow crane/orbit motion (`> 0` velocity at all times).
2. **4-Bar Camera Evolution:** Every `4` bars (`~8 s` at `120 BPM`), the camera smoothly transitions or cuts to a contrasting angle/focal length (`wide` -> `low hero` -> `orbital macro` -> `overhead`).
3. **Drop Escalation & Impact:** When `DropIn` climbs during a build (`bars -2..0`), beams narrow, particles compress inward, and camera tightens; on **Beat 1 of the Drop**, strobe flash fires (capped at `<= 3 flashes/s` photosafety ceiling), particle vortex explodes outward, full beam fan opens, and camera switches to kinetic wide/sweep.
4. **Track-Change World Shift:** Every new song transitions palette, lighting temperature, and (when in Auto-Show mode) cycles to a fresh world/scene so two songs back-to-back never look identical.

### Live Web DJ Control Deck (`http://127.0.0.1:3000`) & Hotkeys
Built as a sleek dark-mode React/vanilla WebSocket dashboard + keyboard shortcuts (`1–9`):
- **Live Telemetry:** Currently attached song + album art + OKLab palette swatches, live BPM/Beat/Bar/Section indicator, 64-band spectrum & onset meters, GPU FPS/VRAM readout.
- **Deck Controls:**
  - Switch Engine/Profile (`UE5 Live`, `GPU Synth`, `AI Cinema`, `Dual Mixer`).
  - Switch World (`1–5` keys) & Drop-In Hero (`assets/heroes/` selector + material preset picker `liquid_chrome`, `cracked_marble_emissive`, etc.).
  - **Live Performance FX Pads:** `Drop Impact` trigger, `Particle Burst`, `Camera Cut Now`, `Blackout` (`B`), `Strobe Hold` (`Space`), `Laser Overdrive`, `Freeze/Lock World`, `AI Prompt Override` text box.

---

## 8. Clean Target Repository Layout & 5-Milestone Execution Roadmap

### Target Repository Layout
```text
d:\rust visualizer\
├── _archive/v2/                  # Archived v2 code (tagged v2-archive-checkpoint)
├── brain/                        # Go unified audio + GSMTC/media + OKLab palette + AetherBus
│   ├── cmd/aether-brain/         # Standalone 120 Hz audio brain + WebSocket/HTTP server
│   ├── ear/                      # Kept WASAPI + FFT + tempo + WinRT/PS media attachment
│   ├── clock/                    # Kept Features + Clock structs
│   ├── context/                  # Kept CoverProfile + OKLab + artwork fetcher
│   └── bus/                      # AetherBus UDP (127.0.0.1:9800) + WS (:3000) protocol
├── engines/
│   ├── gpu-synth/                # Engine B: 120 FPS Pure-GPU Synth (2M particles, KIFS, fluid, lasers)
│   ├── ue5-stage/                # Engine A: Live UE 5.8.4 concert project, Niagara FX, DMX beams, multi-cam
│   └── ai-cinema/                # Engine C: CUDA StreamDiffusion + 2.5D MiDaS cover diorama + video deck
├── web-deck/                     # Browser DJ Control Deck UI (served at http://127.0.0.1:3000)
├── assets/
│   ├── heroes/                   # Drop-in .glb/.fbx 3D heroes + auto-ingested hero.json manifests
│   └── cinema/                   # Drop-in 4K AI video clips for Mode C2 deck
├── scripts/
│   ├── get_media.ps1             # Kept media-session helper
│   └── launch_aether.ps1         # Single launcher for brain + chosen engine profile + web deck
└── docs/
    └── V3-ANYMA-ENGINE-SPEC.md   # This specification
```

### 5-Milestone Execution Roadmap

| Milestone | Scope & Deliverables | Concrete Verification Gate |
|---|---|---|
| **M0: Archive v2 & Launch `aether-brain`** | Move v2 clutter to `_archive/v2/`; stand up `brain/` (`ear` + `clock` + `context` + `gfx`) broadcasting `AetherBus` at 120 Hz over UDP `:9800` + WebSocket `:3000`; keep all existing `ear`/`clock`/`context` tests green. | `go test ./brain/...` passes; live `aether-brain` prints real-time BPM, Kick/Snare/Vocal envelopes, attached song title, and OKLab palette from active Spotify/YouTube/WMP playback. |
| **M1: Engine B — Pure-GPU Generative Synth** | Build `engines/gpu-synth/` with all **4 instant-boot 120 FPS worlds** (2M-particle Strange Attractor Galaxy, Infinite KIFS Megastructure Flythrough, GPU Navier-Stokes Liquid Mercury Fluid, Volumetric Strobe/Laser Arena) + anti-boredom 4-bar camera/world sequencer + Jiminez bloom + AgX. | **Visual Wow Gate:** Capture 1440p screenshots + run live window at `120 FPS` (`<= 6.5 ms/frame` on RTX 3080) showing smooth transitions, zero blur, and dramatic drop bursts across all 4 worlds. |
| **M2: Engine A — Live UE 5.8.4 Concert Stage + Engine D Hero Rig** | Build `engines/ue5-stage/` in UE 5.8.4 driven live via `AetherBus` UDP (`127.0.0.1:9800`): 500K+ Niagara GPU particle disintegration/vortex, 16+ volumetric moving-head beams + fog, 8 dynamic `CineCamera` rigs, 5 live worlds, and `tools/ingest_hero.py` for `.glb`/`.fbx` heroes + 6 material presets. | Live UE 5.8.4 viewport (`1440p`, `>= 60 FPS`) responds instantaneously (`< 20 ms` latency) to live music drops, swaps cameras every 4–8 bars, disintegrates a dropped-in `.glb` statue into Niagara particles on breaks, and snaps back on drops. |
| **M3: Engine C — Hybrid AI Cinema & 2.5D Diorama** | Build `engines/ai-cinema/` (Python CUDA): Mode C2 Cover-Comes-Alive 2.5D MiDaS depth diorama + beat-warped AI video loop deck (100% offline), plus Mode C1 live StreamDiffusion/SDXL-Turbo audio-latent stream (when local SDXL-Turbo/SD1.5 weights are present). | Mode C2 runs at `60+ FPS` turning any playing track's album cover into an animated 3D parallax concert world with lasers; Mode C1 streams continuous audio-morphing AI frames when model weights are provided. |
| **M4: Web DJ Control Deck & Multi-Engine Integration** | Build `web-deck/` UI at `http://127.0.0.1:3000` (engine/profile switcher, world selector, hero/material picker, performance FX pads, live audio/BPM telemetry), unified `scripts/launch_aether.ps1`, and Spout2/overlay mixing between Engine B & C/A. | User launches `launch_aether.ps1`, plays any song, switches live between UE5 Stage, GPU Synth, and AI Cinema from the browser deck without audio stutter or crashes, and passes the 60-second boredom-free watch test. |

---

### Optional External Inputs to Maximize Quality
- **3D Hero Drops (`assets/heroes/`):** Any `.glb` or `.fbx` models downloaded from **Fab**, **Sketchfab** (CC0 sculptures, cybernetic angels, ancient ruins, mechs), or **Mixamo** (animated characters) can be dropped straight into `assets/heroes/` for Engine D.
- **Live Diffusion Weights (`E:\ComfyUI\models\`):** For Engine C1 live generative diffusion, place `sdxl_turbo` or `sd1.5` checkpoints locally (or enable HuggingFace download access) so Mode C1 runs without network timeouts.
