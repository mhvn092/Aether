# AETHER v6 — Cybernetic Opera & Monolithic Stage Specification (De Vecchi Standard)

> **Status:** Active Architectural & Visual Gate Spec. Supersedes the v5 photogrammetry-gallery pivot.
> **Target:** Unreal Engine 5.8 (`-game` standalone, Lumen GI/Reflections, Nanite, SM6 Volumetric Fog) driven at 60 Hz by `aether-audio` + `aether-director` over UDP `:9800` / `:9801`.
> **Core Thesis:** **One unified cybernetic world per performance.** Scale, chiaroscuro, tactile subsurface materiality, and bar-quantized dramaturgy replace museum prop shuffling and flat VJ clichés.

---

## 0. Forensic Post-Mortem of v5–v8

Auditing the v5–v8 codebase and 4K captures (`ue5_v7_vanguard_dance_4k.png`, `ue5_v8_ambient_marble_4k.png`, `ue5_v8_euphoric_gothic_4k.png`, `AetherStage.log`) exposes ten concrete failures that kept the stage at "programmer kitbash" level:

1. **Museum Gift-Shop Props:** Swapping 4 Poly Haven scans (`marble_bust`, `gothic_statue`, `lion_head`, `horse_statue`) destroys narrative continuity; `sway_yaw = sin(t * 0.12) * 5.0` in `aether_live.py` wiggles solid stone like a turntable display.
2. **Coaster Plinth & UV Checker Grid:** `SM_HeroPlinth` (`radial_steps=8`) coated in 4×4 gridded `MI_ObsidianPanel` reads as a low-poly octagon with a debug UV grid.
3. **Top-Cropped Sun Halo:** `SM_HeroHalo` attaches 8 four-sided cones (`radial_steps=4`) and has its top arc sliced off by the 16:9 upper edge in both v8 4K captures.
4. **Unlit Polka-Dot Motes:** `AetherMotePool` spawns 32 opaque `BasicShapes/Sphere` actors (`MSM_UNLIT`), rendering as flat grey/white dots floating in front of the fog.
5. **Front-Fill Destruction of Chiaroscuro:** `AetherLight_2` at `pos: [9.0, 5.5, 7.5]` (`115,000 cd`) blasts flat frontal fill onto the subject, eliminating shadow tension.
6. **Milky Grey Fog Soup:** `35°–42°` flood cones with `volumetric: 8.5` aimed straight toward the camera wash the center of the frame into `#606060` grey haze.
7. **The Kitchen-Counter Horizon Bug:** `scene_builder.py` sets `RoughnessMul = roughness * 6.5` (`0.39` satin scatter) across a `220m × 220m` flat plane, drawing a sharp horizontal horizon line behind the figure's knees and shrinking the stage to tabletop scale.
8. **Fake Video-Game Rim Emissive:** Unmasked `Fresnel -> MP_EMISSIVE_COLOR` makes edges glow in total darkness with zero light incidence; zero Subsurface Scattering leaves shells looking like grey PVC.
9. **Portrait Lens & Buoy Camera Bobbing:** Fixed `42°–46°` FOV with `CameraFocusMethod.DISABLE` and independent `math.sin(t)` distance/elevation waves makes the camera bob like a cork.
10. **LLM Roulette & Thrashing Mood Swaps:** `ShowDirector` lacks bar-dwell hysteresis (causing 69ms rapid-fire swaps in `AetherStage.log`), and `arch_fade` inflates 10m meshes from `0.15x` to `1.0x` scale like rubber balloons.

---

## 1. The 8 Non-Negotiable Visual Laws

Every frame rendered by AETHER v6 must satisfy all eight laws; any violation fails the visual gate.

| # | Law | Concrete Engineering Standard |
|---|---|---|
| 1 | **True Chiaroscuro** | `>= 60%` of frame pixels sit near `#000000`. Camera-side (`X > +2.0m`) front fill illumination is **banned** (`<= 3%` indirect Lumen bounce only). |
| 2 | **Horizonless Obsidian Abyss** | Floor roughness `0.018–0.065`, concentric `kick_ripples` wave normal perturbation, and a smooth radial distance extinction mask (`11m -> 32m`) driving `BaseColor` and `MP_SPECULAR` to `0.0` so no horizon line ever appears. |
| 3 | **One Cybernetic Protagonist** | One unified entity per track: *EVA* (`SKM_Quinn_Simple`) or *ADAM* (`SKM_Manny_Simple`). Zero museum-prop swaps, zero Mixamo combat/hip-hop dances, zero turntable `sin(t)` wiggle. |
| 4 | **Industrial Design & Micro-Chamfers** | `enable_nanite = True` for all opaque architectural meshes; `1.8–3.5 cm` 2-subdivision edge bevels via `GeometryScript`; clean world-aligned/triplanar UVs; anamorphic foreground monolith piers; zero frame-edge tangents. |
| 5 | **Physical Subsurface & Dual-Slot Materiality** | Slot 0 (`M_AetherHeroShell`) uses `MSM_SUBSURFACE` translucent alabaster/silicone/liquid-titanium with **zero** unmasked Fresnel emissive. Slot 1 (`M_AetherHeroCore`) uses brushed dark gunmetal (`Metallic = 0.94`) + AO-cavity internal core radiance. |
| 6 | **Strict Two-Tone Palette Discipline** | One cold structural neutral (bone `#EAE6DF`, brushed titanium `#C8D0DC`, or obsidian `#08090C`) + **one** surgical accent per act: Molten Amber `[1.0, 0.48, 0.10]`, Lunar Ice `[0.52, 0.78, 1.0]`, or Laser Crimson `[1.0, 0.14, 0.08]`. |
| 7 | **Cinema Optics & Committed Vectors** | `CineCameraComponent` manual focus tracking enabled at `f/1.8–f/3.5`. Cut deliberately between `18–21mm` worm's-eye wides (`Z = 48–75 cm`) and `65–85mm` shallow-DOF portraits. Movement follows monotonic bar-phase curves, never `sin(t)` bobbing. |
| 8 | **Musical Dramaturgy & Hysteresis** | Minimum dwell hysteresis (`8 / 16 / 32` bars) before mood/act swaps. Transitions use smooth 2–4 bar light/shader crossfades or hard downbeat blackout cuts—never `0.15 -> 1.0` mesh balloon-scaling. |

---

## 2. Spatial Architecture & Anamorphic Monolith Stage Spec

The stage abandons the flat open parking lot for a **16m-deep brutalist threshold chamber** ("window into another dimension") that creates immediate foreground parallax and monumental scale:

* **Foreground Framing Piers (`SM_ForegroundPier`, 2× actors at `X = +6.5m, Y = ±4.6m, Z = 0`):** Dark chamfered obsidian walls (`1.4m × 1.8m × 14.0m`) framing the left/right edges of wide shots to compress perspective and anchor foreground depth.
* **Recessed Monolith Portal (`SM_MonolithFrame`, `X = -3.8m, Z = 0`):** Towering `14.5m` tall × `9.2m` wide chamfered portal frame (`2.5 cm` bevels, 2 subdivisions) acting as the dimensional threshold behind the protagonist.
* **Kinetic Split Obelisk (`SM_SplitObeliskLeft` / `SM_SplitObeliskRight`, `X = -2.4m, Z = 0`):** Twin `12.0m` precision-slotted monolith slabs (`1.8 cm` bevels) meeting flush at `Y = ±18 cm` during `Intro`/`Break`. During `Build` and `Drop`, they part cleanly along world `Y` (`0 -> 140 cm` separation driven by `build_w` and `drop_w`), exposing the vertical `AetherLight_0` backlight slit behind the protagonist.
* **Surgical Architectural Arrays (Pool of 32 Nanite `StaticMeshActor`s):**
  * `SM_KineticRing`: Razor-thin machined torus (`major_radius = 340 cm`, `minor_radius = 7.5 cm`, `96 × 28` segments) centered behind the upper torso (`Z = 315 cm`, apex `Z = 655 cm` — **never** clipped by the 16:9 top border).
  * `SM_BrutalistColumn`: Chamfered square/fluted monolithic columns (`14.0m` tall) arranged in recessed receding colonnades (`X = -3m .. -26m`).
  * `SM_ObsidianShard`: Precision-faceted beveled prisms (`2.2 cm` edge bevels) suspended only in deep midground (`X = -4m .. -18m`), drifting slowly along vertical vectors.
* **Volumetric Micro-Dust (`SM_VolumetricDust`):** Replaces the 32 solid `BasicShapes/Sphere` actors. A single static/slowly-drifting Niagara-style GPU/WPO point cloud mesh composed of **380 crossed micro-quads** (`1.6–3.6 cm` diameter) seeded inside the `X = -6m .. +3m, Y = ±4.5m, Z = 0.4m .. 8.5m` beam corridor, shaded with `BLEND_ADDITIVE` soft Gaussian bokeh falloff and beam-proximity attenuation.

---

## 3. Dual-Slot Cybernetic Protagonist & Anatomical Choreography

* **Hero Assets & Scale:** `EVA` (`/Game/Characters/Mannequins/Meshes/SKM_Quinn_Simple`) or `ADAM` (`/Game/Characters/Mannequins/Meshes/SKM_Manny_Simple`), mounted directly on the flooded obsidian floor (`Z = 0`, no coaster plinth) at `scale = 2.65` (`~4.65 m` monumental humanoid height) facing camera `+X` (`yaw = -90°`).
* **Dual-Slot Material Architecture:** Both `SKM_Quinn_Simple` and `SKM_Manny_Simple` expose two mesh material slots:
  * **Slot 0 (Outer Shell -> `M_AetherHeroShell`):** Porcelain, translucent silicone wax, brushed chrome, or matte obsidian armor plates.
  * **Slot 1 (Endoskeleton / Seams -> `M_AetherHeroCore`):** Dark machined titanium structural joints (`Metallic = 0.94`, `Roughness = 0.24`) with surgical emissive pulse lines bleeding solely from inner joint crevices.
* **Pose Driving (`AetherHero` + `PoseableMeshComponent`):** Hidden `AetherHero` ticks `MM_Idle` at `0.18×` play rate for natural micro-weight transfer. Visible `AetherHeroPoseable` copies bone transforms every frame and layers critically-damped additive offsets across `pelvis`, `spine_01..03`, `neck_01`, `head`, `clavicle_l/r`, `upperarm_l/r`, `lowerarm_l/r`, and `hand_l/r`.
* **Six Sculptural Posture States (No Combat/Hip-Hop Loops):**

| Posture | `head_pitch` | `spine_bend` | `arm_raise` | `arm_spread` | Emotional Register |
|---|---|---|---|---|---|
| `dormant_bow` | `-24°` | `+16°` | `0.04` | `0.06` | Intro / Fragile isolation |
| `vulnerability_inward` | `-16°` | `+12°` | `0.18` | `-0.12` | Melancholic breakdown, arms drawn inward |
| `awakening_reach` | `+10°` | `-4°` | `0.42` | `0.34` | Ethereal vocal emergence |
| `tension_levitate` | `+14°` | `-6°` | `0.62` | `0.55` | Build compression; subtle `Z` float (`0 -> 45 cm`) |
| `ascension_open` | `+22°` | `-14°` | `0.86` | `0.88` | Drop climax, chest open to zenith beam |
| `monolith_still` | `0°` | `0°` | `0.08` | `0.14` | Hypnotic architectural stillness |

* **Strict Drum/Pulse Gate (`pulse_activity < 0.28`):** When ambient/beatless music plays, dynamic motion scales to `0.15×`, levitation stays `0 cm`, and camera orbits remain glacial (`<= 0.015 rad/s`).

---

## 4. UE 5.8 Shader & Material Graph Specification

All shaders are compiled programmatically in `setup_project.py` using LWC-safe `Subtract(WorldPosition, ActorPositionWS)` transforms and explicit parameter defaults.

1. **`M_AetherHeroShell` (Outer Shell — `MSM_SUBSURFACE`, Zero Unmasked Fresnel Emissive):**
   * `BaseColor`: `T_Quinn_01_D` (or neutral desaturated porcelain tint) × `BaseTint` (`Porcelain` `[0.92, 0.89, 0.84]`, `SiliconeWax` `[0.86, 0.80, 0.76]`, `LiquidTitanium` `[0.72, 0.76, 0.82]`, `ObsidianArmor` `[0.04, 0.045, 0.055]`).
   * `Roughness`: `MRA.G` × `RoughnessMul` (`0.28` porcelain, `0.42` silicone, `0.10` chrome).
   * `Metallic`: `Lerp(MRA.R, 1.0, MetallicOverride)` (`0.0` dielectrics, `0.96` liquid titanium).
   * `SubsurfaceColor`: `BaseTint * SubsurfaceWeight` (`0.45–0.75` for porcelain/silicone, `0.0` for chrome/obsidian) + `MP_OPACITY` = `1.0 - SubsurfaceOpacity` (`0.35–0.65`) so strong backlights scatter warm rim luminance physically through thin anatomy.
   * **Zero** `Fresnel -> MP_EMISSIVE_COLOR`. Unlit backs remain `#000000`.
2. **`M_AetherHeroCore` (Endoskeleton — `MSM_DEFAULT_LIT`):**
   * Dark anodized gunmetal (`BaseColor = [0.03, 0.035, 0.04]`, `Metallic = 0.94`, `Roughness = 0.24`).
   * `Emissive`: Driven by `MRA.B` (Ambient Occlusion cavity mask inverted via `pow(1.0 - AO, 3.0)`) × `CoreColor` × `CoreIntensity` (`0.0 -> 14.0` synced smoothly to `vocal_env` + `bass_env`).
3. **`M_AetherFloor` (Horizonless Rippling Obsidian Abyss):**
   * World-space UV projection (`WorldPos.xy / TileScaleCm`) over `T_slate_floor` / `T_WetMirrorFloor` normals, **zero** `* 6.5` roughness multiplier (`Roughness = clamp(BaseRoughness, 0.018, 0.065)`).
   * **Radial Horizon Extinction Mask:** `fade = 1.0 - smoothstep(1100.0, 3200.0, length(WorldPos.xy - ActorPos.xy))`. Multiply **both** `BaseColor` and `MP_SPECULAR` (`0.5 * fade`) by `fade` so grazing reflections dissolve smoothly into pure `#000000` with zero horizon line.
   * **Audio Kick-Ripple Normal Solver (`MaterialExpressionCustom` HLSL):** Evaluates 2 UDP-driven expanding shockwave rings (`Ripple0` `[age, radius_cm, strength, unused]`, `Ripple1`) from origin `(0, 0)` perturbing the surface normal with damped radial sinusoids (`sin(dist * freq - age * speed) * exp(-dist * decay) * strength`).
4. **`M_AetherArch` (Monolith Stone & Brushed Metal):**
   * World-space triplanar-scaled UVs (`UVTile`), `RoughnessMul` (`0.18` brushed silver, `0.55` travertine/alabaster, `0.78` basalt), and hairline recessed groove emissive (`EmissiveTex * EmissiveColor * EmissiveIntensity`).
5. **`M_AetherDust` (Micro-Dust Bokeh — `BLEND_ADDITIVE`, `MSM_UNLIT`):**
   * Soft radial Gaussian falloff `pow(saturate(1.0 - length(UV * 2.0 - 1.0)), 3.0)` × **beam-corridor spatial mask** (bright only inside `|Y| < 320 cm, X in [-550, +250] cm`), plus gentle `Sin(Time)` WPO thermal updraft.

---

## 5. Concert Chiaroscuro Lighting Rig & Optical Post-Process

### 5.1 Eight-Fixture Concert Plot (`AetherLight_0..7`)

| Slot | Type | Pos (m) | Target (m) | Cone / Size | Volumetrics | Audio Role |
|---|---|---|---|---|---|---|
| `0` | `SpotLight` | `[-13.5, 0.0, 6.2]` | `[0.0, 0.0, 2.7]` | `14°` (`inner 4°`) | `2.6` (shadowed) | Key silhouette backlight (`kick` / `energy`) |
| `1` | `SpotLight` | `[-7.5, -5.2, 8.5]` | `[0.0, 0.0, 2.5]` | `12°` (`inner 3°`) | `2.2` | Asymmetric razor rim left (`bass`) |
| `2` | `SpotLight` | `[-7.5, +5.2, 8.5]` | `[0.0, 0.0, 2.5]` | `12°` (`inner 3°`) | `2.2` | Asymmetric razor rim right (`vocal`) |
| `3` | `SpotLight` | `[-9.5, -6.5, 11.5]` | `[0.0, +2.0, 1.5]` | `10°` (`inner 2°`) | `2.8` | Sweeping beam blade L (`sweep` / `snare`) |
| `4` | `SpotLight` | `[-9.5, +6.5, 11.5]` | `[0.0, -2.0, 1.5]` | `10°` (`inner 2°`) | `2.8` | Sweeping beam blade R (`sweep` / `snare`) |
| `5` | `RectLight` | `[0.0, 0.0, 11.5]` | `[0.0, 0.0, 2.4]` | `420×65 cm`, barn `24°/45cm` | `1.8` | Caravaggio overhead zenith blade (`drop` / `vocal`) |
| `6` | `SpotLight` | `[-5.5, -4.8, 0.9]` | `[0.0, 0.0, 2.6]` | `18°` (`inner 5°`) | `1.2` | Low floor-graze kicker (`bass`) |
| `7` | `SpotLight` | `[-5.5, +4.8, 0.9]` | `[0.0, 0.0, 2.6]` | `18°` (`inner 5°`) | `1.2` | Low floor-graze kicker (`bass`) |

* **Zero front lights (`X > 0`)**. Volumetric fog baseline: `fog_density = 0.011`, `fog_height_falloff = 0.32`, `volumetric_fog_scattering_distribution = 0.84` (strong forward anisotropy so rays only illuminate looking toward the rear slit), `fog_inscattering_luminance = (0, 0, 0)`.

### 5.2 Optical Post-Process (`AetherPostProcess`)

* `auto_exposure_method = AEM_MANUAL`, `auto_exposure_bias = -0.35` (protects true `#000000` blacks).
* Tonemapper black-clamp & curve: `film_toe = 0.72`, `film_slope = 0.92`, `film_shoulder = 0.26`, `film_black_clip = 0.02`, `color_contrast = Vector4(1.06, 1.06, 1.06, 1.0)`, `color_contrast_shadows = Vector4(1.12, 1.12, 1.12, 1.0)`.
* Film finish: `bloom_intensity = 0.22`, `bloom_threshold = 1.65`, `vignette_intensity = 0.52`, `film_grain_intensity = 0.16`, `scene_fringe_intensity = 0.35` (subtle anamorphic lens dispersion).

---

## 6. Cinema Camera Shot Grammar & Bar-Locked Trajectories

* **Optical Setup (`CineCameraComponent`):** `sensor_width = 36.0 mm`, `sensor_height = 20.25 mm` (16:9 full-frame), `focus_method = CameraFocusMethod.MANUAL`, `manual_focus_distance = length(cam_loc - hero_focus_pt)` updated every tick, `current_aperture = f/1.8 .. f/3.5`.
* **Five Committed Shot Modes (Zero `math.sin(t)` Buoy Bobbing):**
  All motion is driven by monotonic bar-quantized phrase progress `p = clamp(((bar % phrase_len) + beat_phase) / phrase_len, 0.0, 1.0)`:

| Mode | Focal / Aperture | Trajectory (`p: 0 -> 1`) | Aim Target | Use Case |
|---|---|---|---|---|
| `monumental_wide` | `19 mm`, `f/3.5` | `dist: 12.2m -> 10.6m`, `Z: 0.58m -> 0.72m`, `orbit: ±6°` | `Z = 2.65m` | Worm's-eye Drop / Climax |
| `intimate_macro` | `72 mm`, `f/1.8` | `dist: 5.8m -> 4.6m`, `Z: 2.85m -> 3.05m`, `orbit: +10° -> +22°` | `Z = 3.55m` (head/chest) | Melancholic / Vocal Break |
| `low_push_in` | `24 mm`, `f/2.8` | `dist: 13.5m -> 8.8m`, `Z: 0.65m -> 1.15m`, `orbit: 0°` | `Z = 2.55m` | Relentless Build push-in |
| `oblique_monolith` | `26 mm`, `f/2.8` | `dist: 11.0m -> 9.8m`, `Z: 0.85m`, `orbit: -24° -> -14°` | `Z = 2.50m` | Hypnotic / Tension |
| `cathedral_ascend` | `21 mm`, `f/3.2` | `dist: 12.8m -> 11.4m`, `Z: 0.55m -> 2.10m`, `orbit: -8° -> +8°` | `Z = 2.80m` | Intro Awakening / Ascension |

* **Downbeat Cuts & Blackout Discipline:** Lens switches (`19mm <-> 72mm`) snap cleanly on `bar % 8 == 0` or `Section::Drop` / `Section::Break` transitions with a brief `120 ms` exposure blackout (`MasterDimmer -> 0.02 -> 1.0`) rather than disorienting `fov` zoom-rubberbanding.

---

## 7. Audio-to-Stage Bus, Hysteresis State Machine & AI Act Director

### 7.1 UDP `:9800` `AudioPacket` Extension
Keep existing envelope/section/mood fields and add real-time kick ripples from `AudioState.kick_ripples`:
```json
{
  "kick": 0.0, "snare": 0.0, "hat": 0.0, "bass": 0.0, "vocal": 0.0,
  "energy": 0.25, "bpm": 124.0, "beat_phase": 0.0, "bar": 0,
  "section": "INTRO", "mood": "ETHEREAL", "brightness": 0.35, "harmonicity": 0.65,
  "pulse": 0.0, "intro_w": 1.0, "build_w": 0.0, "drop_w": 0.0, "break_w": 0.0,
  "ripples": [[0.24, 0.0, 0.0, 0.85], [100.0, 0.0, 0.0, 0.0]]
}
```

### 7.2 `ShowDirector` Hysteresis (Eliminating Mood-Thrash)
* `ShowDirector::on_frame` enforces strict bar-dwell locks:
  * **Minimum Dwell:** No mood-triggered blueprint swap can occur within `< 8` bars of `last_swap_bar` (unless transitioning into an explicit `Section::Drop` after `>= 4` bars).
  * **Ambient Dwell (`pulse < 0.28`):** Minimum dwell `16` bars; phrase rotation `32` bars.
  * **Mood Confirmation Window:** A candidate `Mood` must hold continuously for `>= 2` consecutive bars before triggering an act cue, preventing sub-second spectral-flux jitter from thrashing UE5 scenes.

### 7.3 Unified World & Constrained AI Director (`DirectorCue`)
* **One Track, One World:** `hero_model` (`eva` or `adam`) and `arch_style` stay locked for a track's act unless explicitly overridden by user prompt/preset.
* Ollama (`gemma-4-12B`) outputs compact JSON modulating **act lighting palette, shell material (`porcelain_subsurface` / `silicone_wax` / `liquid_titanium` / `obsidian_armor`), posture (`dormant_bow`..`ascension_open`), kinetic aperture separation, beam formation (`monolith_slit`, `cathedral_blades`, `eclipse_rim`, `citadel_sweep`), and shot mode (`monumental_wide`..`cathedral_ascend`)**—never museum animals or busts.

---

## 8. Implementation Roadmap & Visual Verification Gates

| Milestone | Scope & Files | Pass / Fail Gate |
|---|---|---|
| **M1 — Monolith Geometry & Shaders** | `build_meshes.py`, `setup_project.py` | Nanite ON; `SM_MonolithFrame`, `SM_SplitObelisk`, `SM_ForegroundPier`, `SM_KineticRing` (`minor_radius=7.5cm`), `SM_VolumetricDust` (380 bokeh quads); `M_AetherHeroShell` (`MSM_SUBSURFACE`), `M_AetherHeroCore`, horizonless `M_AetherFloor` (distance mask + 2-ripple HLSL), 8-light chiaroscuro rig, `AetherPostProcess` AgX black clamp. |
| **M2 — Stage Builder & Live Controller** | `scene_builder.py`, `aether_live.py` | `AetherSculpture` / `AetherPlinth` / `AetherHeroHalo` / `AetherMotePool` permanently retired. Dual-slot *EVA*/*ADAM* `PoseableMeshComponent` choreography, split-obelisk kinetic separation, bar-locked cinema camera + manual DOF tracking, UDP ripple forwarding, zero balloon-scaling. |
| **M3 — Rust Audio + Hysteresis Director** | `crates/aether-director/*` | `AudioPacket` includes `ripples`; `ShowDirector` bar-dwell hysteresis tests pass (`cargo test`); `scene_schema.rs` & `ollama.rs` updated to *EVA*/*ADAM* Cybernetic Opera presets (`eva_awakening`, `obsidian_fracture`, `molten_ascension`, `lunar_solitude`, `crimson_citadel`, `chrome_genesis`). |
| **M4 — 4K Visual Gate Verification** | `render_verify_4k.py` -> `captures/ue5_v9_*.png` | Render `ue5_v9_intimate_sanctuary_4k.png` (`72mm f/1.8` porcelain *EVA* in `vulnerability_inward`, Lunar Ice slit) and `ue5_v9_monumental_drop_4k.png` (`19mm f/3.5` worm's-eye *EVA* in `ascension_open`, parted obelisk + Molten Amber beams). Visually inspect both against all **8 Visual Laws** (zero horizon line, `>= 60%` true `#000000`, zero polka-dots, zero top-edge crop, visible subsurface scattering). |

---

## 9. v6.2 Addendum — Pure Void + Eve Real-Mocap BlendSpace Mandate (Supersedes Sections 2–3)

Post-v9 visual review flagged three critical regressions that are **permanently banned**:
1. **UE5 Mannequins (`SKM_Quinn_Simple` / `SKM_Manny_Simple`):** Replaced by `/Game/Heroes/Eve/Eve` (15.3 MB mesh with real face, hair, fingers, and normals) shaded by `M_AetherEve` (`MSM_SUBSURFACE`, preserving `SpacePirate_normal`).
2. **Procedural `PoseableMeshComponent` Euler Offsets:** Replaced by real Mixamo motion capture blended continuously across `/Game/Anims/BS_AetherPerformance` (3×3 `(Energy, Valence)` grid: `Sad_Idle`, `Praying_4`, `Magic_Heal`, `Agony`, `Spell_Casting`, `Standing_2H_Magic_Area_Attack_02`, `Roar`, `House_Dancing`, `House_Dancing_2`), BPM-synced with strict `pulse < 0.28` ambient lock.
3. **Boxy Background Slabs:** `SM_ForegroundPier`, `SM_MonolithFrame`, and `SM_SplitObeliskHalf` are retired in favor of a **pure infinite `#000000` volumetric void** over the horizonless rippling obsidian mirror floor (`M_AetherFloor`), diagonal concert light blades, and soft Gaussian bokeh micro-dust (`M_AetherDust`). Optional single thin `SM_KineticRing` is available exclusively under `eclipse_ring`.
