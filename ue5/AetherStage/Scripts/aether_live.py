"""Live UE 5.8 tick controller (standalone -game + Editor): polls audio UDP :9800 & AI scene UDP :9801,
locks player camera onto AetherCam, and drives grounded Hero, 2K PBR architecture, and volumetric lights."""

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

# Smooth mood-driven choreography presets: (head_pitch, spine_bend, arm_raise, arm_spread, sway_amp)
MOOD_POSES = {
    "MELANCHOLIC": (-26.0, 22.0, -5.0, -10.0, 0.35),
    "ETHEREAL": (14.0, -8.0, 42.0, 38.0, 0.70),
    "HYPNOTIC": (-4.0, 4.0, 12.0, 14.0, 0.50),
    "TENSION": (-10.0, 10.0, 24.0, -14.0, 0.45),
    "EUPHORIC": (22.0, -14.0, 82.0, 45.0, 0.85),
    "AGGRESSIVE": (-8.0, 12.0, 36.0, 28.0, 0.65),
}

# Component-space axis sign constants for SKM_Quinn_Simple (+Y forward, +Z up)
BOW_SIGN = 1.0
ARM_L_RAISE_SIGN = 1.0
ARM_R_RAISE_SIGN = -1.0

_STATE = {
    "sock_audio": None,
    "sock_scene": None,
    "audio": {
        "kick": 0.0, "snare": 0.0, "hat": 0.0, "bass": 0.0, "vocal": 0.0,
        "energy": 0.25, "bpm": 128.0, "beat_phase": 0.0, "bar": 0,
        "section": "INTRO", "mood": "HYPNOTIC", "brightness": 0.35, "harmonicity": 0.5,
        "intro_w": 1.0, "build_w": 0.0, "drop_w": 0.0, "break_w": 0.0,
    },
    "scene_ctx": None,
    "last_mtime": 0.0,
    "t": 0.0,
    "tick_handle": None,
    "hero_driver": None,
    "hero_poseable": None,
    "hero_base_z": 0.0,
    "choreo_cur": [-4.0, 4.0, 12.0, 14.0, 0.50],
    "choreo_tgt": [-4.0, 4.0, 12.0, 14.0, 0.50],
    "last_mood": "HYPNOTIC",
    "arch_base_pos": [],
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


def _rot_bone(pmc, bone_name, roll=0.0, pitch=0.0, yaw=0.0):
    cur = pmc.get_bone_rotation_by_name(bone_name, unreal.BoneSpaces.COMPONENT_SPACE)
    new_rot = unreal.MathLibrary.compose_rotators(cur, unreal.Rotator(roll, pitch, yaw))
    pmc.set_bone_rotation_by_name(bone_name, new_rot, unreal.BoneSpaces.COMPONENT_SPACE)


def apply_hero_choreography(
    driver_actor,
    pose_actor,
    choreo,
    t,
    energy=0.3,
    bass=0.0,
    vocal=0.0,
    break_w=0.0,
    drop_w=0.0,
    base_z=0.0,
):
    head_pitch, spine_bend, arm_raise, arm_spread, sway_amp = choreo
    if pose_actor:
        yaw_sway = math.sin(t * 0.22) * sway_amp * 5.0
        pose_actor.set_actor_location(unreal.Vector(0.0, 0.0, base_z), False, False)
        pose_actor.set_actor_rotation(unreal.Rotator(0.0, 0.0, -90.0 + yaw_sway), False)
        pmc = pose_actor.get_component_by_class(unreal.PoseableMeshComponent)
        if pmc and driver_actor:
            pmc.copy_pose_from_skeletal_component(driver_actor.skeletal_mesh_component)
            sway_lat = math.sin(t * 0.65) * sway_amp * (2.5 + 3.0 * energy)
            breath = math.sin(t * 1.1) * (1.5 + 2.0 * vocal)
            sb = spine_bend * BOW_SIGN
            hp = (-head_pitch) * BOW_SIGN

            # Spine & head chain (strict parent -> child order)
            _rot_bone(pmc, "spine_01", roll=sb * 0.28, pitch=sway_lat * 0.35)
            _rot_bone(pmc, "spine_02", roll=sb * 0.34 - breath * 0.3, pitch=sway_lat * 0.35)
            _rot_bone(pmc, "spine_03", roll=sb * 0.38 - breath * 0.5, pitch=sway_lat * 0.30)
            _rot_bone(pmc, "neck_01", roll=hp * 0.42, yaw=sway_lat * 0.3)
            _rot_bone(pmc, "head", roll=hp * 0.58 + breath * 0.35, yaw=-sway_lat * 0.4)

            # Left arm chain (shoulder abduction around +Y + natural forward lift)
            ar_wave = math.sin(t * 0.85) * sway_amp * 4.5 + bass * 4.0 * (1.0 - break_w)
            fwd_lift = (-arm_spread * 0.28) * BOW_SIGN
            elbow_bend = (-max(0.0, arm_raise) * 0.18) * BOW_SIGN
            _rot_bone(pmc, "clavicle_l", pitch=(arm_raise * 0.16) * ARM_L_RAISE_SIGN)
            _rot_bone(
                pmc,
                "upperarm_l",
                roll=fwd_lift,
                pitch=(arm_raise * 0.78 + ar_wave) * ARM_L_RAISE_SIGN,
            )
            _rot_bone(pmc, "lowerarm_l", roll=elbow_bend, pitch=(arm_raise * 0.14) * ARM_L_RAISE_SIGN)

            # Right arm chain
            _rot_bone(pmc, "clavicle_r", pitch=(arm_raise * 0.16) * ARM_R_RAISE_SIGN)
            _rot_bone(
                pmc,
                "upperarm_r",
                roll=fwd_lift,
                pitch=(arm_raise * 0.78 + ar_wave) * ARM_R_RAISE_SIGN,
            )
            _rot_bone(pmc, "lowerarm_r", roll=elbow_bend, pitch=(arm_raise * 0.14) * ARM_R_RAISE_SIGN)


def _choreo_from_bp(bp):
    h = bp.get("hero", {})
    return [
        float(h.get("head_pitch", -4.0)),
        float(h.get("spine_bend", 4.0)),
        float(h.get("arm_raise", 12.0)),
        float(h.get("arm_spread", 14.0)),
        float(h.get("sway_amp", 0.50)),
    ]


def apply_new_scene(bp):
    ctx = scene_builder.apply_scene_blueprint(bp)
    _STATE["scene_ctx"] = ctx
    world = ctx.get("world")
    _STATE["hero_driver"] = scene_builder.find_actor_by_tag(world, unreal.SkeletalMeshActor, "AetherHero")
    _STATE["hero_poseable"] = scene_builder.find_actor_by_tag(world, unreal.Actor, "AetherHeroPoseable")
    _STATE["hero_base_z"] = max(0.0, float(bp.get("hero", {}).get("height", 0.0)))
    _STATE["choreo_tgt"] = _choreo_from_bp(bp)
    _STATE["arch_base_pos"] = [
        (a.get_actor_location(), a.get_actor_rotation()) for a in ctx.get("arch_actors", [])
    ]
    lock_camera(world, ctx.get("cam"))
    unreal.log(f"AETHER LIVE: Applied scene '{bp.get('name', '?')}'")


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
        except Exception as e:
            unreal.log_warning(f"AETHER LIVE: Initial scene load error: {e}")

    cam = scene_builder.find_actor_by_tag(world, unreal.CineCameraActor, "AetherCam")
    lock_camera(world, cam)
    _STATE["hero_driver"] = scene_builder.find_actor_by_tag(world, unreal.SkeletalMeshActor, "AetherHero")
    _STATE["hero_poseable"] = scene_builder.find_actor_by_tag(world, unreal.Actor, "AetherHeroPoseable")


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
            except Exception as e:
                unreal.log_warning(f"AETHER LIVE: Scene JSON read error: {e}")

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
    energy = float(a.get("energy", 0.25))
    intro_w = float(a.get("intro_w", 1.0))
    build_w = float(a.get("build_w", 0.0))
    drop_w = float(a.get("drop_w", 0.0))
    break_w = float(a.get("break_w", 0.0))
    sec_mul = intro_w * 0.42 + build_w * 0.85 + drop_w * 1.45 + break_w * 0.18
    bp = ctx["bp"]

    # 1. Grounded Hero with smooth mood-aware PoseableMeshComponent choreography
    mood = str(a.get("mood", _STATE["last_mood"])).upper()
    if mood != _STATE["last_mood"] and mood in MOOD_POSES:
        _STATE["last_mood"] = mood
        _STATE["choreo_tgt"] = list(MOOD_POSES[mood])

    alpha = min(1.0, dt * 1.8)
    for idx in range(5):
        _STATE["choreo_cur"][idx] += (_STATE["choreo_tgt"][idx] - _STATE["choreo_cur"][idx]) * alpha

    if bp.get("hero", {}).get("enabled", True):
        apply_hero_choreography(
            _STATE["hero_driver"],
            _STATE["hero_poseable"],
            _STATE["choreo_cur"],
            t,
            energy=energy,
            bass=bass,
            vocal=vocal,
            break_w=break_w,
            drop_w=drop_w,
            base_z=_STATE["hero_base_z"],
        )
    if ctx.get("hero_dmi"):
        base_seam = float(bp.get("hero", {}).get("seam_intensity", 6.0))
        seam_val = base_seam * (0.25 + 1.6 * vocal + 0.65 * bass + 0.8 * drop_w) * (1.0 - 0.85 * break_w)
        ctx["hero_dmi"].set_scalar_parameter_value("SeamIntensity", seam_val)

    # 2. Architectural drift & emissive reactivity
    if ctx.get("arch_dmi"):
        base_em = float(bp.get("architecture", {}).get("emissive_intensity", 4.0))
        em_val = base_em * (0.22 + 1.4 * bass + 0.75 * kick + 0.6 * drop_w) * (1.0 - 0.85 * break_w)
        ctx["arch_dmi"].set_scalar_parameter_value("EmissiveIntensity", em_val)

    rot_spd = float(bp.get("architecture", {}).get("rotation_speed", 0.05))
    style = bp.get("architecture", {}).get("style", "void_minimal")
    if rot_spd > 0.001 and style in ("orbital_rings", "floating_shards", "eclipse_halo", "brutalist_pillars"):
        ang = t * rot_spd * (1.0 + 0.45 * drop_w)
        ca, sa = math.cos(ang), math.sin(ang)
        for idx, actor in enumerate(ctx.get("arch_actors", [])):
            base_loc, base_rot = _STATE["arch_base_pos"][idx]
            nx = base_loc.x * ca - base_loc.y * sa
            ny = base_loc.x * sa + base_loc.y * ca
            nz = base_loc.z + (math.sin(t * 0.7 + idx) * 24.0 if style == "floating_shards" else 0.0)
            actor.set_actor_location_and_rotation(unreal.Vector(nx, ny, nz), unreal.Rotator(base_rot.roll, base_rot.pitch, base_rot.yaw + math.degrees(ang)), False, False)

    # 3. Real Volumetric Stage Lights
    for l_info in ctx.get("lights", []):
        react = l_info["reactive"]
        base_int = l_info["base_int"]
        if react == "kick":
            mul = sec_mul * (0.55 + 0.55 * energy + 1.15 * kick * (1.0 - break_w))
        elif react == "bass":
            mul = sec_mul * (0.50 + 1.15 * bass)
        elif react == "vocal":
            mul = sec_mul * (0.35 + 1.40 * vocal)
        elif react == "sweep":
            mul = sec_mul * (0.60 + 0.90 * snare + 0.40 * energy)
            sw_ang = math.sin(t * 0.45) * 28.0 + snare * 10.0
            p0 = l_info["pos"]
            t0 = l_info["tgt"]
            tgt = unreal.Vector(t0.x, t0.y + math.sin(math.radians(sw_ang)) * 450.0, t0.z)
            l_info["actor"].set_actor_rotation(unreal.MathLibrary.find_look_at_rotation(p0, tgt), False)
        else:
            mul = sec_mul
        scene_builder.set_prop(l_info["comp"], "intensity", base_int * max(0.04, mul))

    # 4. Slow architectural camera aimed cleanly at grounded Hero
    cam_spec = bp.get("camera", {})
    dist = float(cam_spec.get("distance", 20.0)) * 100.0 * (1.0 - 0.06 * drop_w)
    elev = float(cam_spec.get("elevation", 1.4)) * 100.0
    orbit_spd = min(0.14, float(cam_spec.get("orbit_speed", 0.06)))
    orbit = math.sin(t * orbit_spd) * 0.42
    cam_loc = unreal.Vector(math.cos(orbit) * dist, math.sin(orbit) * dist, elev + math.sin(t * 0.25) * 18.0)
    hero_sc = float(bp.get("hero", {}).get("scale", 3.8))
    aim_z = _STATE["hero_base_z"] + hero_sc * 78.0
    cam_rot = unreal.MathLibrary.find_look_at_rotation(cam_loc, unreal.Vector(0.0, 0.0, aim_z))

    if ctx.get("cam"):
        ctx["cam"].set_actor_location_and_rotation(cam_loc, cam_rot, False, False)


def start():
    init_sockets()
    if _STATE["tick_handle"] is None:
        _STATE["tick_handle"] = unreal.register_slate_post_tick_callback(_tick)
        unreal.log("AETHER LIVE: Started UDP :9800 (audio) & :9801 (AI scene) director.")
