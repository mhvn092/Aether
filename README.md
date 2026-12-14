# AETHER — Audio-Visualizer V2 (Booth-Hardened Rust + AOV Relighting)

A festival-grade, zero-GC **Rust** audio-visual concert platform built for both **booth-connected laptops (RTX 3060/4060+)** and **studio rigs (RTX 3080 12 GB)**—combining offline track prep, cancellable `Deck A/B + N+1` preloading, offline-retargeted native-4K void heroes, pre-baked **4K60 `HEVC All-Intra` AOV relighting stems (Beauty + Depth + Normal/Emissive)**, and a 120 Hz `wgpu` Master Compositor.

> Predecessor repository (v1/v2, Phases 0–10): **[Audio-Visualizer](https://github.com/mhvn092/Audio-Visualizer)**

---

## Architecture Overview

Read the full engineering specification: **[`docs/V3-ANYMA-ENGINE-SPEC.md`](docs/V3-ANYMA-ENGINE-SPEC.md)**.

- **`aether-prep` (`tools/aether-prep/`)**: Pre-gig offline CUDA analyzer (`HTDemucs` stems, `Beat This!` downbeats, drop lookahead, OKLab palette, mood tags -> `.aethermeta`) so zero heavy ML runs during the live show.
- **`aether-brain` (`crates/aether-brain/`)**: Zero-GC Rust `cpal` (ASIO/WASAPI) + `realfft` + deterministic DJ deck telemetry (VirtualDJ OS2L / Mixxx / Ableton OSC / Built-in Deck), Hot-Cue jump recovery, `LED_LATENCY_MS` lead-time offset, and `512`-byte `Local\AetherBusSHM` Seqlock broadcast at `120 Hz`.
- **`aether-preloader` (`crates/aether-preloader/`)**: Cancellable async Tokio **`Slot A / Slot B` `N+1` preloader** staging upcoming tracks' `.aethermeta`, canonical `.glb` heroes, and NVDEC decoders in the background (`<= 1.5 ms/frame` upload budget).
- **`aether-hero` (`crates/aether-hero/`)**: Offline Blender-retargeted canonical `.glb` heroes rendered natively at `4K` (or `1440p + WGSL CAS`) in a pitch-black `#000000` void with half-time mood motion blending and ember disintegration.
- **`aether-stage` (`crates/aether-stage/`)**: Uncrashable `120 Hz` `wgpu` Master Compositor & Crash Shield—**NVDEC `HEVC All-Intra` (`B=0`) AOV relighting** (real-time depth-occluded lasers + live normal rim-lighting + vocal emissives), `2M` GPU particles, hard `#000000` LED black clamp, Spout2 & Art-Net DMX output.
- **Booth Control**: Physical MIDI/OSC controller bindings (`midir`/`rosc` including `Tap Tempo`, `Phase Nudge`, and `LED_LATENCY_MS`) + secondary telemetry Web Deck (`http://127.0.0.1:3000`).
