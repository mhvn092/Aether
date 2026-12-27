"""Temporal motion & hand/cloth verification harness for AETHER v7.1:
- AETHER_VERIFY_SCENE=melancholic -> 12 frames (0.30s apart) full-color Eve + sapphire silk cape
- AETHER_VERIFY_SCENE=drop        -> 12 frames (0.30s apart) full-color Eve + crimson-gold silk cape
- AETHER_VERIFY_SCENE=closeup     -> 1x 1920x1080 upper-body/hands close-up check
"""

import os
import sys
import unreal

SCRIPTS_DIR = os.path.dirname(os.path.abspath(__file__))
if SCRIPTS_DIR not in sys.path:
    sys.path.insert(0, SCRIPTS_DIR)

import scene_builder
import aether_live


def _void_rig(neutral, accent, key_int, blade_int):
    return [
        {"kind": "spot", "pos": [-7.5, 0.0, 7.6], "target": [0.0, 0.0, 1.4], "color": neutral, "intensity": key_int, "cone_angle": 24.0, "volumetric": 3.0, "reactive": "kick"},
        {"kind": "spot", "pos": [-3.5, -5.8, 9.8], "target": [0.0, 0.0, 1.4], "color": accent, "intensity": key_int * 0.72, "cone_angle": 26.0, "volumetric": 3.4, "reactive": "bass"},
        {"kind": "spot", "pos": [-3.5, 5.8, 9.8], "target": [0.0, 0.0, 1.4], "color": neutral, "intensity": key_int * 0.58, "cone_angle": 26.0, "volumetric": 3.4, "reactive": "vocal"},
        {"kind": "spot", "pos": [-1.5, -15.5, 16.0], "target": [0.5, 0.6, 0.0], "color": accent, "intensity": blade_int, "cone_angle": 16.0, "volumetric": 3.8, "reactive": "sweep"},
        {"kind": "spot", "pos": [-1.5, 15.5, 16.0], "target": [0.5, -0.6, 0.0], "color": accent, "intensity": blade_int, "cone_angle": 16.0, "volumetric": 3.8, "reactive": "sweep"},
        {"kind": "rect", "pos": [1.8, 0.0, 7.8], "target": [0.0, 0.0, 1.85], "color": neutral, "intensity": key_int * 0.36, "cone_angle": 28.0, "volumetric": 1.6, "reactive": "vocal"},
        {"kind": "spot", "pos": [-3.8, -3.8, 3.4], "target": [0.0, 0.0, 1.85], "color": accent, "intensity": key_int * 0.30, "cone_angle": 28.0, "volumetric": 1.6, "reactive": "bass"},
        {"kind": "spot", "pos": [-3.8, 3.8, 3.4], "target": [0.0, 0.0, 1.85], "color": neutral, "intensity": key_int * 0.24, "cone_angle": 28.0, "volumetric": 1.6, "reactive": "bass"},
    ]


_MODE = os.environ.get("AETHER_VERIFY_SCENE", "melancholic").strip().lower()
_IS_DROP = _MODE in ("drop", "euphoric", "dance")
_IS_CLOSEUP = _MODE in ("closeup", "hands")
_CLIP = os.environ.get("AETHER_VERIFY_ANIM", "euphoric_02" if (_IS_DROP or _IS_CLOSEUP) else "melancholic_03")
_TAG = "closeup" if _IS_CLOSEUP else ("drop" if _IS_DROP else "melancholic")
_OUT_DIR = f"d:/Audio-Visualizer-V2/captures/v7_frames_{_TAG}"
os.makedirs(_OUT_DIR, exist_ok=True)

_BP = {
    "name": f"v71_motion_{_TAG}",
    "hero": {
        "enabled": True, "model": "eve", "scale": 1.0, "anim": _CLIP,
        "anim_speed": 1.0, "material": "native_cinema", "cloth": False,
        "cloth_color": [0.92, 0.24, 0.12] if (_IS_DROP or _IS_CLOSEUP) else [0.18, 0.38, 0.85],
        "seam_color": [1.0, 0.48, 0.10] if (_IS_DROP or _IS_CLOSEUP) else [0.52, 0.78, 1.0],
    },
    "architecture": {"style": "void"},
    "floor": {"style": "wet_obsidian", "roughness": 0.028 if _IS_DROP else 0.032, "tile_scale": 4.2},
    "lights": _void_rig(
        [1.0, 0.94, 0.86] if (_IS_DROP or _IS_CLOSEUP) else [0.92, 0.96, 1.0],
        [1.0, 0.48, 0.10] if (_IS_DROP or _IS_CLOSEUP) else [0.52, 0.78, 1.0],
        280000.0 if (_IS_DROP or _IS_CLOSEUP) else 240000.0,
        560000.0 if _IS_DROP else 340000.0,
    ),
    "fog": {"density": 0.014, "height_falloff": 0.28, "scattering": 0.78},
    "camera": {"mode": "void_wide" if _IS_DROP else "void_sculpture_3q"},
}

NUM_SHOTS = 1 if _IS_CLOSEUP else 12
SHOT_INTERVAL = 0.30
_ST = {"phase": 0, "idx": 0, "t": 0.0, "next_shot_t": 1.20 if _IS_CLOSEUP else 0.60, "wait": 0, "busy": False, "handle": None, "ctx": None, "world": None}


def _update_fx():
    ctx = _ST["ctx"]
    if not ctx:
        return
    ripples = [[0.72 + (_ST["t"] % 1.0), 0.0, 0.0, 0.95], [1.45, 0.0, 0.0, 0.6]] if _IS_DROP else [[10.0, 0.0, 0.0, 0.0], [10.0, 0.0, 0.0, 0.0]]
    aether_live.apply_floor_ripples(ctx, ripples)
    if ctx.get("dust_dmi"):
        ctx["dust_dmi"].set_scalar_parameter_value("TimePhase", _ST["t"])
        ctx["dust_dmi"].set_scalar_parameter_value("DustIntensity", 2.2 if _IS_DROP else 1.7)
    if ctx.get("cloth_dmi"):
        ctx["cloth_dmi"].set_scalar_parameter_value("ClothTime", _ST["t"] * (1.25 if _IS_DROP else 0.65))
        ctx["cloth_dmi"].set_scalar_parameter_value("WindStrength", 1.35 if _IS_DROP else 0.72)
    if _IS_CLOSEUP and ctx.get("cam"):
        cam = ctx["cam"]
        cam.get_cine_camera_component().set_editor_property("current_focal_length", 48.0)
        loc = unreal.Vector(420.0, 120.0, 225.0)
        aim = unreal.Vector(0.0, 0.0, 210.0)
        cam.set_actor_location_and_rotation(loc, unreal.MathLibrary.find_look_at_rotation(loc, aim), False, False)
    else:
        aether_live.apply_cinema_camera(ctx.get("cam"), _BP["camera"]["mode"], bar=4 if _IS_DROP else 2, beat_phase=min(0.99, _ST["t"] * 0.14))


def _step(dt):
    if _ST["busy"]:
        return
    _ST["busy"] = True
    try:
        dt_c = max(0.005, min(float(dt), 0.05))
        _ST["t"] += dt_c
        _ST["wait"] += 1
        p = _ST["phase"]
        if p == 0:
            if aether_live._STATE.get("tick_handle") is not None:
                unreal.unregister_slate_post_tick_callback(aether_live._STATE["tick_handle"])
                aether_live._STATE["tick_handle"] = None
            w = scene_builder.get_active_world()
            if w and unreal.GameplayStatics.get_player_controller(w, 0):
                _ST["world"] = w
                ctx = scene_builder.apply_scene_blueprint(_BP)
                _ST["ctx"] = ctx
                aether_live.lock_camera(w, ctx["cam"])
                _update_fx()
                _ST["phase"] = 1
                _ST["t"] = 0.0
                _ST["wait"] = 0
                unreal.log(f"AETHER V7.1 MOTION [{_TAG}]: Starting {NUM_SHOTS}-frame capture of {_CLIP}")
        elif p == 1:
            _update_fx()
            if _ST["t"] >= _ST["next_shot_t"] and _ST["wait"] >= 4:
                i = _ST["idx"]
                out = f"{_OUT_DIR}/f_{i:02d}.png"
                res_str = "1920x1080" if _IS_CLOSEUP else "1280x720"
                unreal.SystemLibrary.execute_console_command(_ST["world"], f'HighResShot {res_str} filename="{out}"')
                _ST["idx"] = i + 1
                _ST["next_shot_t"] += SHOT_INTERVAL
                _ST["wait"] = 0
                if _ST["idx"] >= NUM_SHOTS:
                    _ST["phase"] = 2
                    _ST["wait"] = 0
        elif p == 2 and _ST["wait"] >= 30:
            if _ST["handle"]:
                unreal.unregister_slate_post_tick_callback(_ST["handle"])
                _ST["handle"] = None
            unreal.SystemLibrary.execute_console_command(_ST["world"], "quit")
    finally:
        _ST["busy"] = False


def start():
    if _ST["handle"] is None:
        _ST["handle"] = unreal.register_slate_post_tick_callback(_step)


if __name__ == "__main__":
    start()
