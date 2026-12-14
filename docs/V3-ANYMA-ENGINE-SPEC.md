# AETHER v3 — Festival-Grade Rust Audio-Visual Concert Architecture

> **Status:** Production Architecture & Build Specification (v3.2 — Booth-Hardened Rust + AOV Relighting)  
> **Deployment Modes:** Booth-Connected Laptop (RTX 3060/4060+ `6–8 GB`) · Studio Rig (RTX 3080 `12 GB` · i5-13400 · 32 GB RAM)  
> **Core Principle:** Pure **Rust** zero-GC 120 Hz core + **Offline Track Prep (`aether prep`)** + **Baked 4K60 AOV Relighting Stems (`HEVC All-Intra`, Beauty + Depth + Normal/Emissive)** + **Offline-Retargeted Native-4K Void Heroes** + **`N+1` Preloader**.

---

## 1. Post-Mortem & The 6 Festival Iron Rules

### Why Both v2 and the First v3 Draft Would Fail in a Real Booth
1. **Live Guesswork vs. Booth-Laptop Lookahead:** Waiting for WASAPI audio + window-title scraping fails to predict drops 2–4 bars ahead, and firing `HTDemucs` on the GPU mid-set causes instant frame drops or VRAM OOM crashes. Because **your laptop is in the booth playing the tracks**, we can pre-analyze every track offline (`aether prep`) into deterministic `.aethermeta` sidecars.
2. **Go GC & CGO Friction:** Go is fine for simple FFT math, but Go's garbage collector and CGO boundary (`wgpu`/Spout2/WinRT) introduce unpredictable frame-pacing micro-stutter at 120 Hz. Moving to a **single Rust Cargo workspace** eliminates GC pauses and unifies audio, preloading, and GPU rendering.
3. **Heavy Full-Scene Real-Time 3D on Modest GPUs:** Trying to run 32 volumetric `SpotLight`s + Lumen mirror GI + 1M Niagara particles live at 1440p/4K tanks mid-range or laptop GPUs to 20–35 FPS. Placing **curated `.glb`/`.fbx` heroes in a pitch-black `#000000` void** (or pre-baking heavy renders into 4K60 NVDEC/HAP stems) cuts GPU load by ~70% while looking vastly cleaner on giant LED walls.
4. **Amateur Visual Traps Killed:**
   - **No 4-bar MTV camera cuts:** Replaced with locked forced-perspective stage framing (slow 16–32 bar drift) so the LED wall reads as a physical architectural portal.
   - **No `512×512` live StreamDiffusion soup:** Replaced with crisp offline-baked 4K60 AI/CGI stems + real-time 120 FPS GPU particles/lasers.
   - **No `256×256` MiDaS album-cover stretching:** Replaced with curated hero geometry and pre-baked depth/alpha stems.
   - **No lifted grey blacks:** Hard **LED black-floor clamp (`#000000`)** prevents dark LED tiles from glowing as a grey rectangle behind the DJ.

### The 6 Festival Iron Rules
1. **Zero-Stutter 120 Hz Master Shield:** The Rust `wgpu` Master Compositor (`aether-stage`) **always** owns the stage output and runs at a locked 60/120 FPS. If a live 3D scene or video decoder stalls, it crossfades seamlessly to 120 FPS GPU particles/lasers—**never** flashing a Windows desktop.
2. **Pre-Analyze & Pre-Bake Everything Possible:** Never run heavy ML (`HTDemucs`, `Beat This!`) or heavy path-tracing during a live set. Bake heavy sequences offline; stream live at `< 8%` GPU load via hardware NVDEC.
3. **`N+1` Double-Buffered Song Preloading:** While Song `N` plays in Slot A, Song `N+1` (`.aethermeta`, hero buffers, animations, NVDEC decoder, shader PSOs) loads asynchronously into Slot B for **0.0 ms transition hitches**.
4. **Void-First Forced Perspective:** Pitch-black `#000000` void + minimal wet-obsidian floor reflection + subtle analytical haze beams beat cluttered environments and make the hero feel 20 meters tall.
5. **Native 4K Void + AOV Relighting (Skip `wgpu` DLSS FFI):** Do **not** jam C++ NVIDIA Streamline/DLSS into `wgpu-hal`—a void hero covers only 20–35% of pixels (fast natively at 4K or `1440p` + WGSL CAS), and temporal DLSS ghosts dark silhouettes against `#000000`. For heavy path-traced hero quality on laptop GPUs, bake **4K60 AOV passes (Beauty + Depth + Normal/Emissive)** offline and relight them live at 120 FPS in `wgpu`. (If UE5 is ever used optionally via Spout2, UE5 handles its own native DLSS plugin.)
6. **Hardware-Safe Booth Control & Art Restraint:** Bind `Blackout`, `Strobe`, `Drop Trigger`, `Scene Lock`, `Master Dimmer`, **`Tap Tempo`, `Phase Nudge (<< / >>)`, and `LED_LATENCY_MS`** to physical MIDI/OSC controllers (e.g., APC40 / LaunchControl XL). Enforce strict duotone/monochrome palettes and cohesive hero curation—never rainbow RGB spam.

---

## 2. Why Rust Replaces Go & Unified Cargo Workspace

| Subsystem | v3.0 (Go + Python + UE5) | v3.2 (Pure Rust Core + AOV Bakery) |
|---|---|---|
| **Audio & DJ Sync** | Go WASAPI + WinRT `powershell` | Rust `cpal` (ASIO/WASAPI) + `realfft` + VirtualDJ OS2L / Mixxx / Ableton OSC / Built-in Deck + Tap/Nudge |
| **Memory & Frame Pacing** | Go GC + CGO marshaling + JSON UDP | **Zero-GC Rust** + `Local\AetherBusSHM` Seqlock + fixed **512-byte `#[repr(C)]` `AetherBus`** |
| **GPU Compositor & Synth** | Separate Go/Rust/UE5 windows | Single Rust **`wgpu`** Master Compositor (120 FPS particles, depth-occluded lasers, AOV relighting, Spout2) |
| **Track Preloading** | None (on-change hitch + live ML) | Async **Tokio `Slot A / Slot B` Preloader** (2-deck blend + `N+1` staging + Hot-Cue safe) |
| **AI & Heavy 3D** | Live 512px StreamDiffusion + Editor UE5 | Offline **AOV Bakery (`aether-forge`)** -> 4K60 `HEVC All-Intra` (Beauty+Depth+Normal/Emissive) + canonical `.glb` void heroes |

```mermaid
flowchart TD
    Prep["Offline Prep (Pre-Gig): aether prep + aether bake + Blender retarget"] --> Meta[".aethermeta (Downbeats, Drops, Stems, Palette, Mood)"]
    Prep --> Stems["4K60 Baked AOV Stems (HEVC All-Intra B=0: Beauty + Depth + Normal/Emissive)"]
    Assets["Curated Canonical .glb Hero Vault + Motion Clips"] --> Preloader

    Booth["Booth Sync: Deck Telemetry (VDJ/Mixxx/Ableton/Built-In) + ASIO/WASAPI + LED Lead Offset"] --> Brain["aether-brain (Rust 120 Hz Zero-GC)"]
    Meta --> Preloader["Deck A/B + N+1 Preloader (Tokio)"]
    Stems --> Preloader
    Brain -->|"512B Seqlock SHM (Local) / UDP :9800"| Compositor["aether-stage (Rust wgpu 120 Hz Master Shield)"]
    Preloader -->|"Zero-Hitch Swap"| Compositor

    Hero["Live Void Hero Rig (Canonical .glb, Native 4K / 1440p+CAS)"] --> Compositor
    Baked["NVDEC HEVC All-Intra AOV Relighting Pass"] -->|"Depth + Normal + Emissive"| Compositor
    Synth["Pure-GPU 120 FPS Particles & Depth-Occluded Lasers"] --> Compositor

    MIDI["MIDI / OSC Hardware (APC40 + Tap/Nudge) + Web Deck (:3000)"] --> Brain
    Compositor -->|"4K60/120 Out (DP/HDMI / Spout2 to Resolume)"| Stage["Festival LED Wall / Club Screen"]
    Brain -->|"Art-Net / sACN DMX"| Lights["Stage Moving Heads & Lasers"]
```

---

## 3. Booth Audio, Offline Track Prep & `AetherBus` Protocol

### 3.1 Pre-Gig Offline Analysis (`aether prep <playlist_dir>`)
Because your laptop plays the set, every track is analyzed **before doors open** (`HTDemucs` 4-stem energy curves + `Beat This!` exact downbeats + structural drop/break detection + perceptual OKLab palette + mood tags). Output is saved alongside each audio file as `<track>.aethermeta` (compressed JSON/MessagePack, ~80 KB per track):
- **Exact Musical Timeline:** `bpm`, sample-accurate `downbeat_samples[]`, `phrases[]` (`Intro`, `Build`, `Drop`, `Break`, `Outro`), and exact millisecond timestamps for every buildup (`drop_in_bars: 4 -> 2 -> 1 -> 0`).
- **Pre-Baked 4-Stem Envelopes (120 Hz):** `drums`, `bass`, `vocals`, `other`—so visuals react cleanly to vocals or basslines even during dense mixes without live GPU ML overhead.
- **Visual Direction Tag:** `mood` (`abyssal`, `brutalist`, `euphoric`, `industrial`), `palette_oklab`, suggested `hero_id`, and `motion_profile`.

### 3.2 Live Booth Sync Hierarchy, Non-Linear DJ Handling & Latency Compensation
`aether-brain` (`crates/aether-brain/`) separates **full track/playhead telemetry** (required for `.aethermeta` drop lookahead) from **beat-only clock sync**:
1. **Tier 1 — Deterministic Track + Playhead Telemetry (Full Lookahead):**
   - **AETHER Built-In Dual-Deck Player**, **VirtualDJ** (official OS2L / plugin telemetry exposing Deck A/B filenames, millisecond playhead, and channel faders), **Mixxx** (open-source deck telemetry), **Ableton Live** (lightweight Max4Live OSC sender), or standalone **Pioneer Pro DJ Link (BeatLink)** on Ethernet CDJs.
   - *Note:* **Ableton Link** and **Rekordbox Performance Mode** do *not* expose track identity or absolute playhead timestamps—they operate as Tier 2 beat-phase sync only.
2. **Tier 2 — Beat-Only Clock Sync:** **Ableton Link** / MIDI Clock provides phase-locked BPM/Beat without `.aethermeta` lookahead.
3. **Tier 3 — Real-Time ASIO / WASAPI Fallback + Manual Operator Override:** Zero-CGO Rust `cpal` + `realfft` 64-band log-mel spectrum + spectral flux onset detection (`Kick`, `Snare`, `Hat`, `Vocal`), paired with mandatory physical **MIDI Tap Tempo + Phase Nudge (`<<` / `>>`)** so an operator can fix any half-time/drift lock in `< 1 s`.
4. **Non-Linear DJ State Machine:** Tracks **Deck A vs. Deck B fader dominance** during 32-bar overlapping transitions and continuously validates playhead monotonicity—if the DJ hits a **Hot Cue** or engages a **4-bar loop**, `drop_in_bars` re-evaluates immediately instead of firing a stale drop cue.
5. **LED Latency Lead-Time Offset (`LED_LATENCY_MS`, `-150..+150 ms`):** Venue LED processors (Novastar/Brompton) plus swapchain buffers add `40–100 ms` of visual lag. In Tier 1 lookahead mode, `aether-brain` shifts `.aethermeta` timeline lookups early by `LED_LATENCY_MS` (dialed in at soundcheck) so drop strobes hit the eyes on the exact millisecond sub-bass hits the crowd.

### 3.3 Zero-Copy `AetherBus` (`#[repr(C)]` 512-Byte Seqlock Frame)
All live engines read the same `512`-byte cache-aligned binary frame over non-admin Windows shared memory (**`Local\AetherBusSHM`**, never `Global\` which requires `SeCreateGlobalPrivilege`) guarded by an **atomic Seqlock (`seq_lock: AtomicU64`, odd = write in progress, even = stable snapshot)** so readers never observe torn frames, plus localhost UDP (`127.0.0.1:9800`) for external tools:

| Offset / Group | Fields | Rate |
|---|---|---|
| **Seqlock & Clock** | `seq_lock: u64`, `t_ms: f64`, `led_latency_ms: f32`, `bpm: f32`, `beat: u32`, `beat_phase: f32`, `bar: u32`, `beat_in_bar: u8`, `phrase: u32`, `section: u8`, `drop_in_bars: f32` (`4.0 -> 0.0`) | `120 Hz` |
| **Audio & Stems** | `kick`, `snare`, `hat`, `vocal`, `bass`, `mid`, `treble`, `loudness`, `centroid`, `flatness`, `stem_drums`, `stem_bass`, `stem_vocals`, `bands_16: [f32; 16]`, `chroma: [f32; 12]` | `120 Hz` |
| **Track & Palette** | `deck_a_hash: u64`, `deck_b_hash: u64`, `deck_blend: f32`, `mood_id: u16`, `hero_id: u16`, `palette_rgb: [[f32; 3]; 4]`, `accent_rgb: [f32; 3]`, `warmth: f32` | On change + `2 Hz` |
| **Booth Controls** | `active_layer_mask: u8`, `master_dimmer: f32`, `energy_mul: f32`, `strobe_armed: u8`, `blackout: u8`, `scene_lock: u8`, `cam_drift_speed: f32` | `120 Hz` / immediate |

---

## 4. Deck-Aware `Slot A / Slot B` + `N+1` Song Preloader

To guarantee **zero frame drops during overlapping DJ transitions, Hot Cues, or last-second track swaps**—even on an 8 GB laptop GPU—AETHER never loads a hero mesh, animation clip, or 4K video decoder on the active render thread.

```text
[ ACTIVE: Slot A (Dominant Deck / Song N) ] ──▶ 120 FPS Render / NVDEC All-Intra (Zero Disk I/O)
                                                      ▲
                                                      │ Crossfade Driven by Deck Fader / 0.0 ms Swap
                                                      ▼
[ STAGING: Slot B (Cued Deck / Song N+1)  ] ◀── Cancellable Tokio Worker (GPU Upload <= 1.5 ms/frame)
```

1. **Cancellable `N+1` Preload:** As soon as a new track is loaded onto the cued DJ deck (or queued `Next Up`), a cancellable Tokio task reads its `.aethermeta` and stages its canonical `.glb` hero, motion clips, and/or baked AOV stem into Slot B. If the DJ changes their mind and loads a different track on Deck B, the in-flight task cancels cleanly without leaking VRAM.
2. **Paced GPU Staging:** Textures, skinned vertex buffers, and NVDEC decoder contexts upload incrementally during idle frame slack (capped at `<= 1.5 ms` per frame) so Slot A never misses an 8.33 ms (`120 Hz`) deadline.
3. **Fader-Driven Blend & Deferred Eviction:** During a 16–32 bar DJ mix, Slot A and Slot B crossfade smoothly (or swap atomically in `0.0 ms` on hard cuts). Once the outgoing deck drops below fader dominance, its VRAM slot is recycled asynchronously—keeping peak VRAM strictly bounded (`<= 2` active slots at any moment).

---

## 5. The Visual Pipeline: Void Heroes, Offline Retargeting & AOV Relighting Bakery

### 5.1 Offline-Retargeted Void Heroes (`crates/aether-hero/`)
Putting a single monumental hero inside a **pitch-black `#000000` void** (with only a subtle mirror-wet obsidian floor plane and analytical haze beams—no heavy city geometry or 32 real-time shadow lights) leaves 65–80% of pixels empty early-Z sky, cutting GPU cost by **~70%**:
- **Zero Runtime Retargeting (`tools/ingest_hero.py` via Blender Python):** All `.fbx`/`.glb` cleanup, `5.5 m` scale normalization, foot-grounding `(0,0,0)`, and humanoid IK retargeting run **100% offline in Blender**. Every hero exports as a clean **`.glb` sharing one canonical skeleton**, so the Rust runtime loads uniform clips without reinventing a skeletal retargeter or parsing binary FBX.
- **Native 4K Void Render (No `wgpu` DLSS FFI Wall):** Because a void hero touches only ~25–35% of screen pixels, forward PBR in Rust `wgpu` runs at **native `3840×2160` (`2.5–4.5 ms`)**—or `1440p` + 50-line WGSL CAS on 6 GB laptops—avoiding `wgpu-hal` Streamline C++ FFI fragility and temporal DLSS silhouette ghosting on `#000000`. *(Optional heavy UE5 Lumen stages run UE5's native DLSS plugin in a separate packaged executable via Spout2.)*
- **Mood-Driven Concert Motion Library + Live Additive Layer:**
  - Offline curated / AI text-to-motion clips (`IDLE_VOID`, `AWAKEN_REACH`, `BUILD_COIL`, `DROP_IMPACT`) play at **half- or quarter-time** (`speed = (bpm / 120.0) * 0.5`) for godlike weight.
  - Real-time additive impulses pulse visor/vein emissives on `stem_vocals`, trigger subtle spine recoil on `kick`, and dissolve vertices into GPU embers on breakdowns (`< 1.2 ms` compute pass).
- **Forced-Perspective Camera Rule:** Locked low-angle framing with ultra-slow 16–32 bar drift (`<= 0.15 m/s`)—never 4-bar TV cuts.

### 5.2 Offline AOV Relighting Bakery (`aether-forge`) & Codec Spec
For path-traced Anyma-grade visuals on modest laptop GPUs—without flat "pasted-on" pre-rendered video:
1. **Bake Modular 8/16-Bar Loops + AOV Passes:** `aether bake` renders offline Blender Cycles / UE5 MRQ hero sequences at 4K60 and exports **Beauty + Depth + Normal/Emissive Mask** passes.
2. **Instant-Seek Codec (`HEVC All-Intra`, `B=0` — Never Long-GOP or 500 MB/s HAP Alpha):**
   - Encode 4K60 stems as **`HEVC All-Intra`** (or `GOP <= 15`, `B-frames = 0`, `~60–120 Mbps`) for hardware **NVDEC** decode (`< 8%` 3D shader load) with **zero keyframe stall** on beat-loops or Hot Cues.
   - Pack **Depth + Normal + Emissive/Alpha matte** in a synchronized half-res sideband stream (or short modular HAP Q loops where needed), avoiding 4K60 HAP Alpha's `~400–650 MB/s` (`~2 TB/hr`) SSD bottleneck.
3. **Live 120 Hz `wgpu` Relighting & Depth-Occluded Lasers (`< 1.5 ms/frame`):**
   - **Depth Pass:** Real-time 120 FPS volumetric lasers and 2M particles pass physically *behind and in front of* the pre-rendered hero.
   - **Normal Pass:** Live beat-synced moving rim-lights relight the hero's chrome/stone surfaces in real time.
   - **Emissive Mask:** Pulses eyes, armor seams, and fracture veins directly on `stem_vocals` and kicks.

### 5.3 `aether-stage`: 120 Hz `wgpu` Master Compositor, Crash Shield & Art Restraint
- **Always-On 120 FPS Shield:** Composites Slot A/B (`AOV Relit Stem` or `Native Void Hero`) with 2M GPU curl-noise/attractor particles, analytical volumetric laser cones, Jimenez bloom, and a **hard `#000000` LED black-floor clamp**. If any decoder or external Spout2 feed stalls, pure 120 FPS GPU particles/lasers cover seamlessly—never flashing a desktop.
- **Festival Art-Direction Guardrails:** Enforce strict **2-color / monochrome palettes** (e.g., obsidian + molten amber, void white + crimson), **5–8 cohesive sculpted heroes**, and dark negative-space breakdowns so drops hit maximally.

---

## 6. VRAM Budget, Booth Controls, Repo Layout & Roadmap

### 6.1 Hardware Profiles (Laptop `6–8 GB` vs. Studio `12 GB`)
| Profile | Render Path -> Output | Active Layers | Peak VRAM (Slot A + B) | Target FPS |
|---|---|---|---|---|
| **Laptop Safe (RTX 3060/4060)** | `4K HEVC All-Intra AOV` or `1440p+CAS Void` -> `4K` | AOV Relit Stem / Canonical `.glb` Hero + 500K Particles + Depth Lasers | `~3.8 – 5.2 GB` | `60 – 120 FPS` |
| **Studio / Mainstage (RTX 3080 12 GB)** | `Native 4K Void` + `4K HEVC All-Intra AOV` | Canonical `.glb` Hero / AOV Relighting + 2M Particles + Depth Lasers + Spout2 | `~5.2 – 7.4 GB` | `120 FPS` locked |

### 6.2 Booth Hardware & Lighting Integration
- **Physical MIDI/OSC First (`midir` / `rosc`):** Bind `Blackout`, `Strobe Hold` (capped `<= 3 Hz` photosafe or operator-held), `Drop Impact`, `Scene Lock`, `Deck Blend`, `Master Dimmer`, **`Tap Tempo`, `Phase Nudge (<< / >>)`, and `LED_LATENCY_MS`** to an Akai APC40 / Novation LaunchControl XL. Web Deck (`http://127.0.0.1:3000`) serves strictly as secondary telemetry & cue monitor.
- **Stage Output & DMX:** Direct fullscreen borderless/exclusive DisplayPort/HDMI **4K**, **Spout2** zero-copy feed into Resolume Arena for festival pixel-mapping, and **Art-Net / sACN DMX** output so virtual color palettes and drop strobes drive real moving heads & lasers.

### 6.3 Target Repository Layout (`d:\Audio-Visualizer-V2\`)
```text
d:\Audio-Visualizer-V2\
├── Cargo.toml                    # Rust workspace (zero-GC core)
├── crates/
│   ├── aether-bus/               # 512-byte #[repr(C)] Local\ SHM Seqlock + UDP binary state
│   ├── aether-brain/             # cpal ASIO/WASAPI + realfft + VDJ/Mixxx/Ableton/Deck + LED offset + .aethermeta
│   ├── aether-preloader/         # Cancellable Tokio Deck A/B + N+1 async asset & NVDEC preloader
│   ├── aether-hero/              # Native 4K / 1440p+CAS void renderer, canonical .glb clips, ember dissolve
│   └── aether-stage/             # 120 Hz wgpu Master Shield, AOV relighting, 2M particles, depth lasers, Spout2, Art-Net
├── tools/
│   ├── aether-prep/              # Offline Python/CUDA CLI: HTDemucs + BeatThis + OKLab -> .aethermeta
│   ├── ingest_hero.py            # Offline Blender Python: .fbx/.glb cleanup + IK retarget -> canonical .glb
│   └── aether-forge/             # Offline AOV bakery (Blender/UE5 -> 4K60 HEVC All-Intra Beauty+Depth+Normal/Emissive)
├── web-deck/                     # Secondary telemetry & cue UI (http://127.0.0.1:3000)
├── assets/
│   ├── heroes/                   # Curated canonical .glb void statues & mechs
│   ├── motions/                  # Mood-tagged canonical .glb clips (IDLE_VOID, AWAKEN_REACH, BUILD_COIL, DROP_IMPACT)
│   └── stems/                    # Pre-baked 4K60 HEVC All-Intra (B=0) Beauty + AOV sideband loops
└── docs/
    └── V3-ANYMA-ENGINE-SPEC.md   # This specification
```

### 6.4 5-Milestone Build Roadmap
| Milestone | Deliverables | Concrete Verification Gate |
|---|---|---|
| **M0: Rust Workspace & `aether-prep`** | Initialize Cargo workspace + `aether-bus` (512B `Local\` Seqlock SHM/UDP) + `aether-brain` (`cpal`, `realfft`, `.aethermeta`, `LED_LATENCY_MS`, Tap/Nudge) + offline `aether-prep` CLI. | `cargo test --workspace` passes; `aether-brain` streams zero-tear `120 Hz` audio + deterministic `drop_in_bars` (with Hot-Cue jump recovery) and zero GC stutter. |
| **M1: `aether-stage` 120 Hz Master Shield** | Build `wgpu` compositor with `2M` particle attractor/curl compute, analytical volumetric laser cones, Jimenez bloom, hard `#000000` LED black clamp, and Spout2 out. | Locked `120 FPS` (`<= 6.5 ms/frame`) at `1440p/4K` on RTX 3080; instant `Blackout`/`Drop` MIDI response; zero lifted grey blacks. |
| **M2: `Slot A / Slot B` Preloader + `HEVC All-Intra` AOV Relighting** | Build cancellable Tokio deck preloader + NVDEC `HEVC All-Intra` (`B=0`) 4K60 playback + live `wgpu` Depth-occluded lasers & Normal/Emissive relighting + `aether-forge` Blender bake script. | Beat-locked loops and Hot-Cue jumps seek with `0.0 ms` stall; real-time lasers pass behind/in front of baked 4K heroes at `120 FPS` and `< 15%` 3D load. |
| **M3: `aether-hero` Canonical `.glb` Void Rig** | Build offline Blender `ingest_hero.py` canonical retargeter + native 4K (`1440p+CAS` laptop mode) `.glb` mood-clip blender (`(bpm/120)*0.5`) + beat-reactive ember disintegration. | Dropped-in hero retargeted offline animates smoothly in `#000000` void across `IDLE -> BUILD -> DROP` at `60–120 FPS` with zero ghosting or C++ DLSS FFI. |
| **M4: Booth Hardening (MIDI, Art-Net, DJ Telemetry)** | Wire `midir`/`rosc` controls (incl. Tap Tempo, Phase Nudge, `LED_LATENCY_MS`), Art-Net DMX out, VirtualDJ/Mixxx/Ableton/Built-in Deck sync, and `web-deck/`; run 60-min burn-in. | Unattended 60-minute multi-track set with simulated Hot Cues & 32-bar blends completes with zero dropped frames, zero VRAM creep, and instant manual overrides. |
