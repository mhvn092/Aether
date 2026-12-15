# AETHER v4 — Look-First Real-Time Audio Visualizer Spec

> **Status:** Rewrite. Replaces v3.2 (archived at `docs/archive/V3-ANYMA-ENGINE-SPEC.v3.2-old.md`).
> **Target:** One Rust + `wgpu` app, a single RTX 3060+ laptop, 1080p internal render → 1080p/4K output at 60 FPS.
> **Core principle:** **The look comes first.** Nothing else gets built until one scene, as a still frame, holds up next to the reference images.

---

## 0. Why v2 and v3 Looked Bad

v3.2 was ~90% infrastructure (120 Hz, shared-memory seqlock, preloader, NVDEC, DMX, DJ telemetry) and ~10% visuals. The one visual line it had, *"2M curl-noise particles + laser cones + bloom in a black void"*, is the default look of every GPU demo. Every milestone gate measured performance. None of them asked "does this look good?"

The "Anyma" look v3 relied on also needed assets nobody was going to make: sculpted hero models, motion clips, path-traced bakes. With those missing, the engine fell back to particles in a void, which is the output we got.

**v4 fixes this by:**
1. Making the visuals **procedural (SDF raymarching + post-processing)**, so code alone can produce a monumental, cinematic image with no asset pipeline.
2. Defining the look in writing first: reference boards, palettes, camera rules, and how song sections map to visuals.
3. Giving every milestone a **visual gate** (a screenshot checked against references), not just an FPS number.
4. Cutting everything that doesn't make the image better (Section 9).

---

## 1. What "Looks Good" Means (The Rules)

Every scene follows all of these rules. A frame that breaks one fails review.

| # | Rule | Concretely |
|---|---|---|
| 1 | **Black is black** | ≥ 50% of the frame sits near `#000000` most of the time. The final pass clamps blacks; no grey haze floor. |
| 2 | **One subject** | One dominant form per scene (monolith, arch corridor, surface, figure). No clutter. |
| 3 | **Two colors max** | One neutral (white/steel/bone) + one accent per scene. No rainbows, no hue cycling. |
| 4 | **Scale** | Low camera, wide lens (18–24 mm equivalent), fog for depth. The subject should feel 50 m tall. |
| 5 | **Slow motion** | Camera drift ≤ 0.2 m/s. Big changes only on phrase boundaries (8/16/32 bars). |
| 6 | **Light does the reacting** | Audio drives light, fog density, emissive intensity and post FX. It **never** jitters geometry every frame. |
| 7 | **Contrast in time** | Breaks get darker and emptier so drops land. Peak brightness is reserved for drops. |
| 8 | **Film finish** | HDR → AgX/ACES tonemap, subtle grain (hides banding on LEDs), soft vignette, gentle bloom. Never neon-blown. |

---

## 2. Reference Boards (Do This Before Coding)

Make `docs/refs/<scene>/` holding **5–10 stills per scene**: concert photos, film frames, renders you want to match. Every look-dev session starts by putting the current render next to these.

Suggested sources: Anyma / Afterlife show photos, Blade Runner 2049 (orange fog), Arrival (monolith in mist), Dune (scale + haze), Tron Legacy (black + a single line accent), Ryoji Ikeda (stark white on black).

---

## 3. Scene Library (v4 Ships With 4 Scenes)

Each scene is one WGSL raymarch shader plus a parameter block. All four share the same lighting, fog and post-processing stack.

### 3.1 `MONOLITH`
- **Subject:** A massive slab or ring (SDF box/torus with beveled edges and fine surface grooves) standing in volumetric fog on a wet reflective floor.
- **Light:** One strong backlight behind the monolith → silhouette + rim + god rays. Optional thin emissive seam lines on the surface.
- **Palette:** Bone white + molten amber, or steel + crimson.
- **Camera:** Low, slow dolly toward the subject over 32 bars.
- **Reactivity:** Seams glow with `bass_env`. Backlight intensity follows `energy`. Fog density pulses slightly with `kick_env`.

### 3.2 `CATHEDRAL`
- **Subject:** An endless corridor of repeating arches or pillars (domain-repeated SDF) receding into fog.
- **Light:** Light shafts from above between the arches; a far vanishing-point light.
- **Palette:** Black + cold white, with an optional single cyan accent.
- **Camera:** Slow forward travel down the corridor. Speed steps up per phrase during builds.
- **Reactivity:** Arch rim lights run as a "wave" down the corridor, one arch per beat. The far light swells into the drop.

### 3.3 `SURFACE`
- **Subject:** A macro shot of a liquid-chrome / obsidian surface (displaced plane, smooth noise, ripples).
- **Light:** 1–2 moving area lights reflected in the chrome. This is where the "expensive" look comes from.
- **Palette:** Chrome + a single accent reflected from the light color.
- **Camera:** Grazing angle, very slow pan.
- **Reactivity:** Ripple rings spawn on kicks (capped, they decay smoothly). Light sweeps on snares. Displacement amplitude follows a **smoothed** `bass_env`.

### 3.4 `FIGURE`
- **Subject:** A single **static** statue or head mesh (one free scan/sculpt `.glb`, no skeleton, no animation), drawn rasterized into the same depth buffer as the raymarched fog/floor.
- **Light:** Hard rim light + a dark front. Emissive cracks via a noise mask.
- **Palette:** Stone grey + one accent through the cracks.
- **Camera:** Very slow orbit (≤ 10° per 16 bars), low angle.
- **Reactivity:** Crack emissive follows `vocal_env`. On the drop, the surface dissolves into embers (noise-threshold dissolve plus a GPU particle burst, capped at 200K particles).

> [!NOTE]
> Particles are a **garnish**, not the subject. They're allowed only as embers/dust in the light beams, at ≤ 200K, and they always respect fog and depth.

---

## 4. Audio Analysis (Real-Time Only in v4)

The input is system loopback (WASAPI via `cpal`) or a chosen input device. There's no offline prep and no ML in v4.

| Signal | How | Notes |
|---|---|---|
| `bands[8]` | 2048-pt FFT (`realfft`), Hann window, log-spaced bands, dB → 0..1 with auto-gain | Auto-gain = rolling 10 s percentile normalize, so quiet and loud tracks both use the full range. |
| `kick`, `snare`, `hat` | Spectral-flux onset detection in the low / mid / high bands, adaptive threshold | Each one fires a trigger plus a decaying envelope. |
| `bass`, `vocal` (approx.) | Band energy 40–120 Hz; 300 Hz–3 kHz with flatness gating | A good-enough proxy without stem separation. |
| `energy` | Loudness over a 4 s window, normalized against a 60 s window | Drives the overall intensity level. |
| `bpm`, `beat_phase`, `bar` | Onset autocorrelation (range 80–180 BPM) + phase lock to kicks | **Tap Tempo** and **Nudge** keys override it. |
| `section` | Heuristic on `energy` trend + kick presence (Section 5.2) | `Intro`, `Build`, `Drop`, `Break`. |

### 4.1 Envelopes (Mandatory)
**No shader ever reads a raw band value.** Everything goes through an attack/release follower:

```text
env = x > env ? lerp(env, x, attack) : lerp(env, x, release)
```

| Envelope | Attack | Release | Used for |
|---|---|---|---|
| `kick_env` | instant | 150 ms | Light flashes, fog pulse |
| `bass_env` | 30 ms | 400 ms | Seams, displacement |
| `vocal_env` | 80 ms | 600 ms | Emissive cracks |
| `energy` | 1 s | 3 s | Scene intensity |

This one rule removes most of the "garbage visualizer" jitter.

---

## 5. Show Logic: How Sections Drive the Visuals

### 5.1 Section → Visual Mapping (Applies to Every Scene)

| Section | Light | Fog | Camera | Accent color | Particles | Post |
|---|---|---|---|---|---|---|
| **Intro** | 20–40%, backlight only | Thick | Slow drift | Off / very dim | Dust only | Heavy vignette |
| **Build** | Rises with bar count | Thins gradually | Speed steps up each phrase | Fades in | More dust in the beams | Bloom rises; optional riser shake (tiny) |
| **Drop** | 100% on the downbeat, then follows `energy` | Clears | Holds, or one deliberate move | Full | Burst on the downbeat, then embers | Flash on beat 1, kick-synced exposure pulses |
| **Break** | Drops to 10–20% | Thickens | Near-still | Off | None | Darkest, longest grain |

### 5.2 Section Detection (Heuristic)
- **Drop:** `energy` jumps > 0.35 within 1 bar **and** kicks are present → snaps to the next downbeat.
- **Break:** kicks absent for ≥ 2 bars **and** `energy` falling.
- **Build:** `energy` rising for ≥ 4 bars **or** hat/snare density rising, with no kicks or a filtered kick.
- **Intro:** the first 16 bars after silence.
- **Hysteresis:** sections can only change on bar boundaries, and each must last ≥ 4 bars (except Drop, which can interrupt a Build).
- **Manual override always wins:** keys/MIDI for `Force Drop`, `Force Break`, `Hold`.

### 5.3 Scene Switching
- Scene changes happen **only at the start of a Break or on a 32-bar boundary**, never mid-drop.
- Transition = 2–4 bar fade through black (respects Rule 1) or a fog white-out. No wipes, no glitch transitions.
- Auto mode rotates through the scenes. `Scene Lock` keeps the current one.

### 5.4 Strobe and Safety
- Full-frame flashes are capped at **3 Hz** (photosensitivity safety). Faster accents use partial-frame light only.
- `Blackout` and `Master Dimmer` are always one key away.

---

## 6. Rendering Pipeline

All of it runs in one `wgpu` app, at 1080p internal and 60 FPS on an RTX 3060 laptop.

```text
Raymarch scene (half-res 960x540, rgba16f, outputs color + depth)
  → Temporal reprojection / upscale to 1080p (or plain bilateral upscale in M1)
  → Raster pass: FIGURE mesh + particles (depth-tested against raymarch depth)
  → Volumetric fog + god rays (froxel-free: analytic height fog + screen-space radial light shafts)
  → Bloom (dual-filter downsample/upsample, threshold-free, low intensity)
  → Tonemap (AgX) → color grade (palette LUT per scene) → grain → vignette → black clamp
  → Present (window / fullscreen); optional output scale to 4K
```

**Raymarch quality checklist** (this is where the "expensive" look comes from):
- Soft shadows (penumbra-estimate SDF shadows) for the key light.
- Ambient occlusion (5-tap SDF AO).
- Wet floor: rough reflection via a single extra march with jittered direction plus a blur.
- Fresnel rim on every surface.
- Detail: beveled edges (`sdRoundBox`), grooves/panel lines, micro-noise in the normals.
- Dithered march start (blue noise) + temporal accumulation to kill banding and stepping.

**Frame budget (60 FPS = 16.6 ms):** raymarch ≤ 8 ms, fog+rays ≤ 2 ms, bloom+post ≤ 2 ms, headroom ~4 ms.

---

## 7. Architecture (Small on Purpose)

One binary, two crates. Everything is in-process: no shared memory, no UDP bus, no separate processes.

```text
d:\Audio-Visualizer-V2\
├── Cargo.toml                 # workspace
├── crates/
│   ├── aether-audio/          # cpal capture, FFT, onsets, envelopes, BPM, section detector → AudioState
│   └── aether-app/            # winit + wgpu, scenes, post stack, input (keys/MIDI), HUD
├── shaders/                   # WGSL, HOT-RELOADED on save
│   ├── common/                # sdf.wgsl, noise.wgsl, lighting.wgsl, fog.wgsl
│   ├── scenes/                # monolith.wgsl, cathedral.wgsl, surface.wgsl, figure.wgsl
│   └── post/                  # bloom.wgsl, tonemap.wgsl, grade.wgsl
├── assets/
│   ├── figure/                # 1 static .glb (statue/head scan)
│   └── luts/                  # per-scene color grade LUTs
├── docs/
│   ├── refs/<scene>/          # reference stills (Section 2)
│   └── V3-ANYMA-ENGINE-SPEC.md
└── captures/                  # screenshots from F12, for look reviews
```

**Data flow:** the audio thread → `AudioState` (a small `Copy` struct) through a lock-free triple buffer → the render thread copies it into a uniform buffer once per frame. That's all there is.

### 7.1 Look-Dev Tools (Build These First, They Matter Most)
- **Shader hot-reload:** save a `.wgsl` → it recompiles in < 1 s, and the old pipeline stays alive if compilation fails.
- **Live parameter panel (`egui`):** every scene parameter (colors, fog, light positions, camera) is tweakable live and saved to `scenes/<name>.ron`.
- **Fake audio mode:** a scripted 128 BPM signal with a built-in Intro → Build → Drop → Break cycle, so looks can be tuned without music playing.
- **F12 capture:** saves the frame + params to `captures/`. **F11:** side-by-side view against a chosen reference image.
- **HUD (toggle):** FPS, GPU ms per pass, BPM, section, envelopes as bars.

---

## 8. Milestones (Every Gate Includes a Visual Check)

| Milestone | Build | Gate — must pass ALL |
|---|---|---|
| **M0 — Canvas** | winit + wgpu window, fullscreen-quad shader, hot-reload, `egui` panel, F12 capture, HUD. | Edit a shader → change visible in < 1 s. A broken shader doesn't crash the app. |
| **M1 — One Beautiful Still** | `MONOLITH` only, **no audio**. SDF + soft shadows + AO + wet floor + fog + god rays + full post stack. | F12 still placed next to the `docs/refs/monolith/` images: someone who isn't you says "that looks like a concert visual". Passes all 8 rules in Section 1. 60 FPS @ 1080p on target laptop. |
| **M2 — It Breathes** | `aether-audio`: capture, FFT, auto-gain, onsets, envelopes, BPM, tap/nudge. Map onto `MONOLITH` per Section 3.1. Fake audio mode. | A 3-minute screen recording over a real track: reactions read as *on beat*, nothing jitters, blacks stay black. BPM within ±1 on 4/4 house/techno. |
| **M3 — It Performs** | Section detector + Section 5.1 mapping + manual overrides. | Over 3 different tracks, drops are detected within 1 bar (or manually forced). Breaks visibly go dark. Recorded video makes the drop feel like a drop. |
| **M4 — The Set** | Remaining scenes (`CATHEDRAL`, `SURFACE`, `FIGURE`) + fade-through-black transitions + auto rotation + scene lock. | Each scene passes its own M1-style still review **before** getting audio wiring. 30-minute mix runs with no visual repetition fatigue and no transition hitches. |
| **M5 — Booth Ready** | MIDI (`midir`) for Blackout, Dimmer, Force Drop/Break, Hold, Scene Lock, Tap, Nudge. Output display selection, 4K output scale. 60-min burn-in. | 60 minutes unattended with no crash, no frame-time spikes > 25 ms, and every control responding instantly. |

**Rule:** don't start a milestone until the previous gate has passed. If M1 doesn't look good, keep iterating on M1. Adding features won't fix the look.

---

## 9. Cut From v3 (Not Doing; Revisit Only After M5)

| v3 feature | Why it's cut |
|---|---|
| 120 Hz | LED walls/club screens run at 50/60 Hz. It doubled the cost for zero visible gain. |
| Shared-memory seqlock bus, UDP :9800 | One process. A triple buffer is enough. |
| Slot A/B N+1 preloader | Procedural scenes have nothing heavy to preload. |
| Offline `aether prep` (HTDemucs, Beat This!) | The real-time heuristics plus manual override are good enough to start. Optional later for lookahead. |
| AOV-baked HEVC stems + NVDEC → wgpu | Needs an art pipeline and fragile decoder interop; relighting without albedo looks pasted on. |
| Skinned/animated `.glb` heroes, retargeting, text-to-motion | Reads as a stock character in a void. Static figure + light + dissolve looks better. |
| 2M particles as the main subject | The "GPU demo" look. Capped at 200K, garnish only. |
| VirtualDJ / Mixxx / Ableton / Pro DJ Link telemetry | Loopback audio works with any setup. Revisit only if lookahead is needed. |
| Art-Net / sACN DMX, Spout2, web deck | Booth extras. Look first, integrations later. |

---

## 10. Optional Later (Post-M5)
- Offline track prep for exact downbeats and drop lookahead.
- Spout2 output into Resolume.
- DMX output for real lights, mirroring the scene's accent color.
- More scenes, each going through the same refs → still review → audio wiring loop.
