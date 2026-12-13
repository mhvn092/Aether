# AETHER — Audio-Visualizer V2

A multi-engine, continuously kinetic real-time audio-visual concert platform built for **NVIDIA RTX 3080 (12 GB)** on Windows, pairing a zero-latency audio & live song-attachment brain with 4 real-time visual engines.

> Predecessor repository (v1/v2, Phases 0–10): **[Audio-Visualizer](https://github.com/mhvn092/Audio-Visualizer)**

---

## Architecture Overview

Start with the full engineering specification: **[`docs/V3-ANYMA-ENGINE-SPEC.md`](docs/V3-ANYMA-ENGINE-SPEC.md)**.

- **`aether-brain` (`brain/`)**: Zero-CGO Windows WASAPI loopback capture, 64-band log-mel FFT, beat/bar/phrase/drop clock, live GSMTC/Spotify/YouTube/WMP/VLC song attachment, OKLab palette extraction, and 120 Hz `AetherBus` UDP/WebSocket broadcast.
- **Engine A (`engines/ue5-stage/`)**: Live Unreal Engine 5.8.4 concert stage (Lumen, Nanite, 500K+ Niagara GPU particle disintegration, volumetric DMX moving-head beams, 8-camera beat choreography).
- **Engine B (`engines/gpu-synth/`)**: Instant-boot 120 FPS pure-GPU generative synth (2M-particle strange attractors, infinite raymarched KIFS megastructures, Navier-Stokes liquid mercury fluid, volumetric laser arena).
- **Engine C (`engines/ai-cinema/`)**: CUDA StreamDiffusion live morphing + offline 2.5D MiDaS cover-art depth diorama & beat-warped AI video loop deck.
- **Engine D (`assets/heroes/`)**: Drag-and-drop `.glb`/`.fbx` 3D hero rig (Mixamo/Sketchfab/Fab) with 6 concert material presets and Niagara surface disintegration.
- **Web DJ Control Deck (`web-deck/`)**: Browser performance controller at `http://127.0.0.1:3000`.
