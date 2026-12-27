"""Live UE 5.8 tick controller for AETHER v6.2 (Pure Infinite Void + Real Mixamo Mocap BlendSpace).
ZERO PoseableMeshComponent offsets. ZERO boxy background slabs.
Continuously blends real 9-clip Mixamo motion capture (BS_AetherPerformance) on Eve driven by
60 Hz Rust audio DSP (strictly locking ambient beatless music into Sad_Idle/Praying_4/Magic_Heal)."""

import json
import math
import os
import socket
import sys
import unreal

SCRIPTS_DIR = os.path.dirname(os.path.abspath(__file__))
PROJECT_DIR = os.path.abspath(os.path.join(SCRIPTS_DIR, ".."))
SCENE_FILE = os.path.join(PROJECT_DIR, "Saved", "aether_scene.json")
if SCRIPTS_DIR not in sys.path:
    sys.path.insert(0, SCRIPTS_DIR)

import scene_builder

# Bespoke AI-generated choreography playlists (/Game/Anims/EveAI/*) per mood/section.
# Falls back to /Game/Anims/EveNative/* only if an AI clip is missing.
MOOD_CLIPS = {
    "MELANCHOLIC": ["melancholic_01", "melancholic_02", "melancholic_03"],
    "ETHEREAL": ["ethereal_01", "ethereal_02", "ethereal_03"],
    "TENSION": ["tension_01", "tension_02", "tension_03"],
    "EUPHORIC": ["euphoric_01", "euphoric_02", "euphoric_03"],
    "HYPNOTIC": ["hypnotic_01", "hypnotic_02", "hypnotic_03"],
    "AGGRESSIVE": ["aggressive_01", "aggressive_02", "aggressive_03"],
}

# Committed bar-locked cinema camera table framed for full-body sculptural choreography (~3.2m Eve).
# mode -> (focal_mm, aperture, dist_start_m, dist_end_m, z_start_m, z_end_m, orbit_start_deg, orbit_end_deg, aim_z_m, phrase_bars)
CAMERA_MODES = {
    "void_wide": (24.0, 3.2, 8.8, 7.6, 0.95, 1.15, -10.0, 10.0, 1.55, 16),
    "void_sculpture_3q": (32.0, 2.4, 7.2, 6.4, 1.10, 1.30, 22.0, 36.0, 1.55, 16),
    "void_portrait": (32.0, 2.4, 7.2, 6.4, 1.10, 1.30, 22.0, 36.0, 1.55, 16),
    "void_low_dolly": (22.0, 2.8, 9.2, 6.8, 0.55, 0.90, -4.0, 4.0, 1.60, 16),
    "void_orbit": (28.0, 2.8, 7.8, 7.2, 1.20, 1.40, -28.0, 28.0, 1.60, 16),
}

_STATE = {
    "sock_audio": None,
    "sock_scene": None,
    "audio": {
        "kick": 0.0, "snare": 0.0, "hat": 0.0, "bass": 0.0, "vocal": 0.0,
        "energy": 0.18, "bpm": 122.0, "beat_phase": 0.0, "bar": 0,
        "section": "INTRO", "mood": "ETHEREAL", "brightness": 0.40, "harmonicity": 0.65,
        "pulse": 0.0, "intro_w": 1.0, "build_w": 0.0, "drop_w": 0.0, "break_w": 0.0,
        "ripples": [[100.0, 0.0, 0.0, 0.0], [100.0, 0.0, 0.0, 0.0]],
    },
    "scene_ctx": None,
    "last_mtime": 0.0,
    "t": 0.0,
    "tick_handle": None,
    "bs_cur": [10.0, 80.0],
    "cur_clip": "",
    "clip_idx": 0,
    "last_clip_bar": -99,
    "light_int_cur": {},
    "last_cam_mode": "void_wide",
    "cut_dip": 1.0,
    "cam_locked": False,
    "init_done": False,
}


def init_sockets():
    for key, port in (("sock_audio", 9800), ("sock_scene", 9801)):
        if _STATE[key] is None:
            s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
            s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
            s.bind(("127.0.0.1", port))
            s.setblocking(False)
            _STATE[key] = s


def poll_udp_json(sock):
    latest = None
    while True:
        try:
            data, _ = sock.recvfrom(65535)
            latest = data
        except BlockingIOError:
            break
        except Exception:
            break
    if latest:
        try:
            return json.loads(latest.decode("utf-8"))
        except Exception:
            return None
    return None


def lock_camera(world, cam):
    if not world or not cam:
        return
    pc = unreal.GameplayStatics.get_player_controller(world, 0)
    if pc:
        pc.set_view_target_with_blend(cam, 0.0)
        pc.set_editor_property("show_mouse_cursor", False)
        unreal.SystemLibrary.execute_console_command(world, "DisableAllScreenMessages")
        pawn = unreal.GameplayStatics.get_player_pawn(world, 0)
        if pawn:
            pawn.set_actor_hidden_in_game(True)
            pawn.set_actor_location(unreal.Vector(0.0, 0.0, -50000.0), False, False)
        _STATE["cam_locked"] = True


def apply_floor_ripples(ctx, ripples):
    f_dmi = ctx.get("floor_dmi")
    if not f_dmi:
        return
    for idx in range(2):
        if idx < len(ripples) and len(ripples[idx]) >= 4:
            age, _sx, _sz, strength = ripples[idx]
            radius_cm = max(0.0, float(age) * 380.0)
            f_dmi.set_vector_parameter_value(
                f"Ripple{idx}",
                unreal.LinearColor(float(age), radius_cm, float(strength), 0.0),
            )
        else:
            f_dmi.set_vector_parameter_value(f"Ripple{idx}", unreal.LinearColor(10.0, 0.0, 0.0, 0.0))


def apply_mocap_clip(skc, clip_name, play_rate):
    if not skc or not clip_name:
        return False
    clip = (
        unreal.load_asset(f"/Game/Anims/EveAI/{clip_name}")
        or unreal.load_asset(f"/Game/Anims/EveNative/{clip_name}")
        or unreal.load_asset(f"/Game/Anims/Mixamo/{clip_name}")
    )
    if not clip:
        return False
    skc.set_animation_mode(unreal.AnimationMode.ANIMATION_SINGLE_NODE)
    skc.play_animation(clip, True)
    skc.set_play_rate(float(play_rate))
    _STATE["cur_clip"] = clip_name
    unreal.log(f"AETHER LIVE: Switched choreography -> {clip_name} (rate={play_rate:.2f})")
    return True


def apply_blendspace_drive(skc, energy_x, valence_y, play_rate):
    """Kept for compatibility; direct AnimSequence playback is primary."""
    if skc:
        skc.set_play_rate(float(play_rate))


def drive_facial_morphs(skc, mood, vocal, energy, t):
    """Auto-drives ARKit/MetaHuman facial morph targets if present (safe no-op on Mixamo Eve)."""
    if not skc or not hasattr(skc, "set_morph_target"):
        return
    try:
        mesh = skc.get_skinned_asset() if hasattr(skc, "get_skinned_asset") else None
        morphs = mesh.get_all_morph_targets() if (mesh and hasattr(mesh, "get_all_morph_targets")) else None
        if not morphs:
            return
        names = {str(m) for m in morphs}
        blink = max(0.0, math.sin(t * 0.85) ** 28.0)
        for nm in ("eyeBlinkLeft", "eyeBlinkRight"):
            if nm in names:
                skc.set_morph_target(nm, blink)
        if "jawOpen" in names:
            skc.set_morph_target("jawOpen", min(0.65, vocal * 0.55 + energy * 0.12))
        if mood in ("MELANCHOLIC", "TENSION") and "browInnerUp" in names:
            skc.set_morph_target("browInnerUp", 0.55 + 0.15 * vocal)
        if mood == "EUPHORIC":
            for nm in ("mouthSmileLeft", "mouthSmileRight"):
                if nm in names:
                    skc.set_morph_target(nm, 0.35 + 0.25 * vocal)
    except Exception:
        pass


def apply_cinema_camera(cam, mode_name, bar, beat_phase):
    if not cam:
        return
    spec = CAMERA_MODES.get(mode_name, CAMERA_MODES["void_wide"])
    focal_mm, aperture, d0, d1, z0, z1, o0, o1, aim_z, phrase_bars = spec
    p = max(0.0, min(1.0, ((float(bar) % float(phrase_bars)) + float(beat_phase)) / float(phrase_bars)))
    e = p * p * (3.0 - 2.0 * p)

    dist = (d0 + (d1 - d0) * e) * 100.0
    elev = (z0 + (z1 - z0) * e) * 100.0
    orbit_rad = math.radians(o0 + (o1 - o0) * e)
    cam_loc = unreal.Vector(math.cos(orbit_rad) * dist, math.sin(orbit_rad) * dist, elev)
    aim_pt = unreal.Vector(0.0, 0.0, aim_z * 100.0)
    cam_rot = unreal.MathLibrary.find_look_at_rotation(cam_loc, aim_pt)
    cam.set_actor_location_and_rotation(cam_loc, cam_rot, False, False)

    cc = cam.get_cine_camera_component()
    focus_dist = math.sqrt((cam_loc.x - aim_pt.x) ** 2 + (cam_loc.y - aim_pt.y) ** 2 + (cam_loc.z - aim_pt.z) ** 2)
    scene_builder.set_prop(cc, "current_focal_length", focal_mm)
    scene_builder.set_prop(cc, "current_aperture", aperture)
    scene_builder.set_prop(
        cc,
        "focus_settings",
        unreal.CameraFocusSettings(
            focus_method=unreal.CameraFocusMethod.MANUAL,
            manual_focus_distance=focus_dist,
        ),
    )


def apply_new_scene(bp):
    ctx = scene_builder.apply_scene_blueprint(bp)
    _STATE["scene_ctx"] = ctx
    cam_mode = str(bp.get("camera", {}).get("mode", "void_wide")).lower()
    if cam_mode != _STATE["last_cam_mode"]:
        _STATE["last_cam_mode"] = cam_mode
        _STATE["cut_dip"] = 0.06
    lock_camera(ctx.get("world"), ctx.get("cam"))
    unreal.log(f"AETHER LIVE v6.2: Applied void act '{bp.get('name', '?')}' (hero={bp.get('hero', {}).get('model', 'eve')}, bs={ctx.get('using_bs')})")


def _try_initial_bind():
    world = scene_builder.get_active_world()
    if not world:
        return
    _STATE["init_done"] = True
    if os.path.exists(SCENE_FILE):
        try:
            with open(SCENE_FILE, "r", encoding="utf-8") as f:
                apply_new_scene(json.load(f))
            _STATE["last_mtime"] = os.path.getmtime(SCENE_FILE)
            return
        except Exception as exc:
            unreal.log_warning(f"AETHER LIVE v6.2: Initial scene load error: {exc}")
    cam = scene_builder.find_actor_by_tag(world, unreal.CineCameraActor, "AetherCam")
    lock_camera(world, cam)


def _tick(delta_seconds):
    dt = max(0.001, min(float(delta_seconds), 0.05))
    _STATE["t"] += dt
    t = _STATE["t"]

    if not _STATE["init_done"]:
        _try_initial_bind()

    if _STATE["sock_audio"]:
        pkt = poll_udp_json(_STATE["sock_audio"])
        if pkt:
            _STATE["audio"] = pkt

    if _STATE["sock_scene"]:
        bp = poll_udp_json(_STATE["sock_scene"])
        if bp:
            apply_new_scene(bp)
            if os.path.exists(SCENE_FILE):
                _STATE["last_mtime"] = os.path.getmtime(SCENE_FILE)

    if os.path.exists(SCENE_FILE):
        mt = os.path.getmtime(SCENE_FILE)
        if mt != _STATE["last_mtime"]:
            _STATE["last_mtime"] = mt
            try:
                with open(SCENE_FILE, "r", encoding="utf-8") as f:
                    apply_new_scene(json.load(f))
            except Exception as exc:
                unreal.log_warning(f"AETHER LIVE v6.2: Scene JSON read error: {exc}")

    ctx = _STATE["scene_ctx"]
    if not ctx:
        return

    if not _STATE["cam_locked"] and ctx.get("cam"):
        lock_camera(ctx.get("world"), ctx.get("cam"))

    a = _STATE["audio"]
    kick = float(a.get("kick", 0.0))
    snare = float(a.get("snare", 0.0))
    bass = float(a.get("bass", 0.0))
    vocal = float(a.get("vocal", 0.0))
    energy = float(a.get("energy", 0.18))
    bpm = float(a.get("bpm", 122.0))
    beat_phase = float(a.get("beat_phase", 0.0))
    bar = int(a.get("bar", 0))
    mood = str(a.get("mood", "ETHEREAL")).upper()
    pulse = max(0.0, min(1.0, float(a.get("pulse", 0.0))))
    intro_w = float(a.get("intro_w", 1.0))
    build_w = float(a.get("build_w", 0.0))
    drop_w = float(a.get("drop_w", 0.0))
    break_w = float(a.get("break_w", 0.0))
    ripples = a.get("ripples", [])

    is_ambient = pulse < 0.28
    dyn = 0.20 if is_ambient else (0.35 + 0.65 * pulse)
    sec_mul = (0.62 + 0.25 * energy + 0.22 * vocal) if is_ambient else (
        intro_w * 0.52 + build_w * 0.88 + drop_w * 1.45 + break_w * 0.38
    )
    bp = ctx["bp"]
    _STATE["cut_dip"] = min(1.0, _STATE["cut_dip"] + dt * 8.0)

    # 1. Real Mixamo AnimSequence Mocap Drive (strict ambient lock -> emotional/ritual clips ONLY)
    skc = ctx.get("skc")
    if skc:
        if is_ambient:
            pool_key = "MELANCHOLIC" if mood == "MELANCHOLIC" else "ETHEREAL"
            play_rate = max(0.55, min(0.72, 0.56 + energy * 0.18))
            dwell_bars = 16
        else:
            pool_key = mood if mood in MOOD_CLIPS else "EUPHORIC"
            play_rate = max(0.75, min(1.18, bpm / 122.0))
            dwell_bars = 8
        pool = MOOD_CLIPS[pool_key]
        cur_clip = _STATE["cur_clip"]
        need_swap = (cur_clip not in pool) or (bar - _STATE["last_clip_bar"] >= dwell_bars)
        if need_swap and (cur_clip == "" or bar - _STATE["last_clip_bar"] >= 4):
            _STATE["clip_idx"] = (_STATE["clip_idx"] + 1) % len(pool)
            if apply_mocap_clip(skc, pool[_STATE["clip_idx"]], play_rate):
                _STATE["last_clip_bar"] = bar
        else:
            skc.set_play_rate(float(play_rate))

    # 2. Horizonless Floor Kick Ripples, Micro-Dust Bokeh, Silk Cloth & Auto Facial Morphs
    apply_floor_ripples(ctx, ripples)
    if ctx.get("dust_dmi"):
        ctx["dust_dmi"].set_scalar_parameter_value("TimePhase", t * (0.45 if is_ambient else 1.0))
        ctx["dust_dmi"].set_scalar_parameter_value("DustIntensity", 1.3 + 1.8 * vocal + 1.6 * drop_w * dyn)
    if ctx.get("cloth_dmi"):
        ctx["cloth_dmi"].set_scalar_parameter_value("ClothTime", t * (0.55 if is_ambient else 1.15))
        ctx["cloth_dmi"].set_scalar_parameter_value("WindStrength", 0.52 + 0.55 * vocal + 0.85 * energy * dyn + 0.45 * kick * dyn)
    drive_facial_morphs(skc, mood, vocal, energy, t)

    # 3. Smooth Cross-Faded 8-Fixture Concert Void Rig
    for l_info in ctx.get("lights", []):
        l_idx = l_info["idx"]
        react = l_info["reactive"]
        base_int = l_info["base_int"]
        if is_ambient:
            mul = sec_mul * (0.85 + 0.18 * math.sin(t * 0.35 + l_idx * 0.9) + 0.22 * vocal)
        elif react == "kick":
            mul = sec_mul * (0.58 + 0.48 * energy + 1.05 * kick * dyn)
        elif react == "bass":
            mul = sec_mul * (0.48 + 1.05 * bass * dyn)
        elif react == "vocal":
            mul = sec_mul * (0.45 + 1.25 * vocal)
        elif react == "sweep":
            mul = sec_mul * (0.58 + 0.90 * snare * dyn + 0.35 * energy)
            sw_ang = math.sin(t * 0.32 + l_idx * 1.57) * (10.0 + 18.0 * pulse)
            p0 = l_info["pos"]
            t0 = l_info["tgt"]
            tgt = unreal.Vector(t0.x, t0.y + math.sin(math.radians(sw_ang)) * 380.0, t0.z)
            l_info["actor"].set_actor_rotation(unreal.MathLibrary.find_look_at_rotation(p0, tgt), False)
        else:
            mul = sec_mul

        tgt_int = base_int * max(0.05, mul) * _STATE["cut_dip"]
        cur_int = _STATE["light_int_cur"].get(l_idx, tgt_int)
        cur_int += (tgt_int - cur_int) * min(1.0, dt * 6.0)
        _STATE["light_int_cur"][l_idx] = cur_int
        scene_builder.set_prop(l_info["comp"], "intensity", cur_int)

    # 4. Bar-Locked Cinema Camera Tracking 3.2m Eve
    cam_mode = str(bp.get("camera", {}).get("mode", "void_wide")).lower()
    apply_cinema_camera(ctx.get("cam"), cam_mode, bar, beat_phase)


def start():
    init_sockets()
    if _STATE["tick_handle"] is None:
        _STATE["tick_handle"] = unreal.register_slate_post_tick_callback(_tick)
        unreal.log("AETHER LIVE v6.2: Started Pure Void + Real Eve Mocap BlendSpace director.")
