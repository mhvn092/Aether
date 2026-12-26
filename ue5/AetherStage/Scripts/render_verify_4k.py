"""Verifies AETHER v6.2 standalone -game 4K visual gates (Real Eve + Direct Mixamo AnimSequence + Pure Void):
AETHER_VERIFY_SCENE=sanctuary -> captures/ue5_v10_eve_sanctuary_4k.png (50mm f/2.0 Eve, Praying_4 mid-motion)
AETHER_VERIFY_SCENE=drop      -> captures/ue5_v10_eve_drop_4k.png (24mm f/3.2 Eve, House_Dancing mid-motion + Molten Amber beams)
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
    # All rear/side spotlight apexes sit above the camera frustum so shafts pour down cleanly with zero floating tips
    return [
        {"kind": "spot", "pos": [-7.5, 0.0, 7.6], "target": [0.0, 0.0, 1.4], "color": neutral, "intensity": key_int, "cone_angle": 24.0, "volumetric": 3.0, "reactive": "kick"},
        {"kind": "spot", "pos": [-3.5, -5.8, 9.8], "target": [0.0, 0.0, 1.4], "color": accent, "intensity": key_int * 0.72, "cone_angle": 26.0, "volumetric": 3.4, "reactive": "bass"},
        {"kind": "spot", "pos": [-3.5, 5.8, 9.8], "target": [0.0, 0.0, 1.4], "color": neutral, "intensity": key_int * 0.58, "cone_angle": 26.0, "volumetric": 3.4, "reactive": "vocal"},
        {"kind": "spot", "pos": [-1.5, -15.5, 16.0], "target": [0.5, 0.6, 0.0], "color": accent, "intensity": blade_int, "cone_angle": 16.0, "volumetric": 3.8, "reactive": "sweep"},
        {"kind": "spot", "pos": [-1.5, 15.5, 16.0], "target": [0.5, -0.6, 0.0], "color": accent, "intensity": blade_int, "cone_angle": 16.0, "volumetric": 3.8, "reactive": "sweep"},
        {"kind": "rect", "pos": [1.8, 0.0, 7.8], "target": [0.0, 0.0, 1.85], "color": neutral, "intensity": key_int * 0.34, "cone_angle": 28.0, "volumetric": 1.6, "reactive": "vocal"},
        {"kind": "spot", "pos": [-3.8, -3.8, 0.95], "target": [0.0, 0.0, 1.85], "color": accent, "intensity": key_int * 0.32, "cone_angle": 24.0, "volumetric": 1.8, "reactive": "bass"},
        {"kind": "spot", "pos": [-3.8, 3.8, 0.95], "target": [0.0, 0.0, 1.85], "color": neutral, "intensity": key_int * 0.26, "cone_angle": 24.0, "volumetric": 1.8, "reactive": "bass"},
    ]


SCENE_SANCTUARY = {
    "name": "v10_eve_sanctuary",
    "hero": {
        "enabled": True, "model": "eve", "scale": 1.0,
        "anim": os.environ.get("AETHER_VERIFY_ANIM", "Praying_4"),
        "anim_speed": 0.78, "material": "cyber_porcelain",
        "seam_color": [0.52, 0.78, 1.0],
    },
    "architecture": {"style": "void"},
    "floor": {"style": "wet_obsidian", "roughness": 0.030, "tile_scale": 4.2},
    "lights": _void_rig([0.90, 0.95, 1.0], [0.52, 0.78, 1.0], 210000.0, 320000.0),
    "fog": {"density": 0.015, "height_falloff": 0.28, "scattering": 0.78},
    "camera": {"mode": "void_portrait"},
}

SCENE_DROP = {
    "name": "v10_eve_drop",
    "hero": {
        "enabled": True, "model": "eve", "scale": 1.0,
        "anim": os.environ.get("AETHER_VERIFY_ANIM", "House_Dancing"),
        "anim_speed": 1.0, "material": "cyber_porcelain",
        "seam_color": [1.0, 0.48, 0.10],
    },
    "architecture": {"style": "void"},
    "floor": {"style": "wet_obsidian", "roughness": 0.028, "tile_scale": 4.2},
    "lights": _void_rig([1.0, 0.94, 0.86], [1.0, 0.48, 0.10], 260000.0, 560000.0),
    "fog": {"density": 0.015, "height_falloff": 0.28, "scattering": 0.78},
    "camera": {"mode": "void_wide"},
}

_MODE = os.environ.get("AETHER_VERIFY_SCENE", "sanctuary").strip().lower()
_IS_DROP = _MODE in ("drop", "euphoric", "dance")
_BP = SCENE_DROP if _IS_DROP else SCENE_SANCTUARY
_OUT = (
    "d:/Audio-Visualizer-V2/captures/ue5_v10_eve_drop_4k.png"
    if _IS_DROP
    else "d:/Audio-Visualizer-V2/captures/ue5_v10_eve_sanctuary_4k.png"
)

_ST = {"phase": 0, "wait": 0, "t": 0.0, "busy": False, "handle": None, "ctx": None, "world": None}


def _update_fx():
    ctx = _ST["ctx"]
    if not ctx:
        return
    ripples = [[0.72, 0.0, 0.0, 1.0], [1.45, 0.0, 0.0, 0.65]] if _IS_DROP else [[10.0, 0.0, 0.0, 0.0], [10.0, 0.0, 0.0, 0.0]]
    aether_live.apply_floor_ripples(ctx, ripples)
    if ctx.get("dust_dmi"):
        ctx["dust_dmi"].set_scalar_parameter_value("TimePhase", _ST["t"])
        ctx["dust_dmi"].set_scalar_parameter_value("DustIntensity", 2.6 if _IS_DROP else 1.8)
    aether_live.apply_cinema_camera(ctx.get("cam"), _BP["camera"]["mode"], bar=4 if _IS_DROP else 3, beat_phase=0.45)


def _step(dt):
    if _ST["busy"]:
        return
    _ST["busy"] = True
    try:
        dt_c = max(0.005, min(float(dt), 0.05))
        _ST["t"] += dt_c
        p = _ST["phase"]
        _ST["wait"] += 1

        if p == 0:
            w = scene_builder.get_active_world()
            if w and unreal.GameplayStatics.get_player_controller(w, 0):
                _ST["world"] = w
                ctx = scene_builder.apply_scene_blueprint(_BP)
                _ST["ctx"] = ctx
                aether_live.lock_camera(w, ctx["cam"])
                _update_fx()
                _ST["phase"] = 1
                _ST["wait"] = 0
                _ST["t"] = 0.0
                unreal.log(f"AETHER VERIFY v6.2 [{_MODE}]: Playing {_BP['hero']['anim']} directly.")
        elif p == 1:
            _update_fx()
            if _ST["t"] >= 1.6 and _ST["wait"] >= 65:
                _ST["phase"] = 2
                _ST["wait"] = 0
                unreal.SystemLibrary.execute_console_command(
                    _ST["world"], f'HighResShot 3840x2160 filename="{_OUT}"'
                )
                unreal.log(f"AETHER VERIFY v6.2 [{_MODE}]: Issued HighResShot at t={_ST['t']:.2f}s -> {_OUT}")
        elif p == 2 and (_ST["wait"] >= 45 or (os.path.exists(_OUT) and _ST["wait"] >= 10)):
            if _ST["handle"]:
                unreal.unregister_slate_post_tick_callback(_ST["handle"])
                _ST["handle"] = None
            pc = unreal.GameplayStatics.get_player_controller(_ST["world"], 0)
            unreal.log(f"AETHER VERIFY v6.2 [{_MODE}]: Done.")
            unreal.SystemLibrary.quit_game(_ST["world"], pc, unreal.QuitPreference.QUIT, False)
    finally:
        _ST["busy"] = False


def main():
    _ST["handle"] = unreal.register_slate_post_tick_callback(_step)
