"""Verifies standalone -game 4K mood choreography (NO Editor UI):
AETHER_VERIFY_SCENE=sad      -> captures/ue5_mood_sad_4k.png (MELANCHOLIC + SM_CathedralArch)
AETHER_VERIFY_SCENE=euphoric -> captures/ue5_mood_euphoric_4k.png (EUPHORIC + SM_BeveledRing)
"""

import os
import sys
import unreal

SCRIPTS_DIR = os.path.dirname(os.path.abspath(__file__))
if SCRIPTS_DIR not in sys.path:
    sys.path.insert(0, SCRIPTS_DIR)

import scene_builder
import aether_live

SCENE_SAD = {
    "name": "mood_melancholic_cathedral",
    "hero": {
        "enabled": True, "model": "quinn", "scale": 3.8, "height": 0.0,
        "anim": "idle", "anim_speed": 0.25, "material": "obsidian_chrome",
        "seam_color": [0.35, 0.58, 1.0], "seam_intensity": 6.5,
        "pose": "grief_bow", "head_pitch": -26.0, "spine_bend": 22.0,
        "arm_raise": -5.0, "arm_spread": -10.0, "sway_amp": 0.35,
    },
    "architecture": {
        "style": "cathedral_arches", "count": 6, "radius": 9.0, "height": 11.0, "scale": 1.0,
        "rotation_speed": 0.0, "material": "basalt",
        "emissive_color": [0.28, 0.50, 0.95], "emissive_intensity": 4.2,
    },
    "floor": {"style": "wet_obsidian", "roughness": 0.04, "tile_scale": 8.0},
    "lights": [
        {"kind": "spot", "pos": [-15.0, 2.0, 12.0], "target": [0.0, 0.0, 3.6], "color": [0.72, 0.84, 1.0], "intensity": 380000.0, "cone_angle": 34.0, "volumetric": 8.5, "reactive": "kick"},
        {"kind": "spot", "pos": [-9.0, -7.5, 10.0], "target": [0.0, 0.0, 3.6], "color": [0.30, 0.52, 0.98], "intensity": 240000.0, "cone_angle": 32.0, "volumetric": 6.5, "reactive": "bass"},
        {"kind": "spot", "pos": [8.5, 5.5, 7.5], "target": [0.0, 0.0, 3.8], "color": [0.85, 0.90, 1.0], "intensity": 95000.0, "cone_angle": 38.0, "volumetric": 1.4, "reactive": "vocal"},
    ],
    "fog": {"density": 0.018, "height_falloff": 0.24, "scattering": 0.78},
    "camera": {"mode": "hero_orbit", "fov": 44.0, "distance": 16.5, "elevation": 2.4, "orbit_speed": 0.0},
}

SCENE_EUPHORIC = {
    "name": "mood_euphoric_orbital",
    "hero": {
        "enabled": True, "model": "quinn", "scale": 3.8, "height": 0.0,
        "anim": "idle", "anim_speed": 0.45, "material": "kintsugi",
        "seam_color": [1.0, 0.58, 0.14], "seam_intensity": 11.0,
        "pose": "ecstasy_open", "head_pitch": 22.0, "spine_bend": -14.0,
        "arm_raise": 82.0, "arm_spread": 45.0, "sway_amp": 0.85,
    },
    "architecture": {
        "style": "orbital_rings", "count": 4, "radius": 9.2, "height": 10.5, "scale": 1.0,
        "rotation_speed": 0.0, "material": "kintsugi",
        "emissive_color": [1.0, 0.52, 0.12], "emissive_intensity": 6.5,
    },
    "floor": {"style": "wet_obsidian", "roughness": 0.04, "tile_scale": 8.0},
    "lights": [
        {"kind": "spot", "pos": [-16.0, 0.0, 12.5], "target": [0.0, 0.0, 3.8], "color": [1.0, 0.92, 0.80], "intensity": 440000.0, "cone_angle": 35.0, "volumetric": 9.0, "reactive": "kick"},
        {"kind": "spot", "pos": [-10.0, -7.0, 10.5], "target": [0.0, 0.0, 3.8], "color": [1.0, 0.48, 0.10], "intensity": 290000.0, "cone_angle": 32.0, "volumetric": 7.0, "reactive": "bass"},
        {"kind": "spot", "pos": [8.0, 6.0, 8.0], "target": [0.0, 0.0, 3.8], "color": [1.0, 0.94, 0.86], "intensity": 105000.0, "cone_angle": 38.0, "volumetric": 1.5, "reactive": "vocal"},
    ],
    "fog": {"density": 0.017, "height_falloff": 0.25, "scattering": 0.74},
    "camera": {"mode": "hero_orbit", "fov": 45.0, "distance": 16.5, "elevation": 2.4, "orbit_speed": 0.0},
}

_MODE = os.environ.get("AETHER_VERIFY_SCENE", "euphoric").strip().lower()
_BP = SCENE_SAD if _MODE == "sad" else SCENE_EUPHORIC
_OUT = (
    "d:/Audio-Visualizer-V2/captures/ue5_mood_sad_4k.png"
    if _MODE == "sad"
    else "d:/Audio-Visualizer-V2/captures/ue5_mood_euphoric_4k.png"
)

_ST = {
    "phase": 0, "wait": 0, "busy": False, "handle": None,
    "cam": None, "world": None, "driver": None, "poseable": None, "t": 0.0,
}


def _place_cam(world, cam, bp):
    cam_spec = bp["camera"]
    dist = cam_spec["distance"] * 100.0
    elev = cam_spec["elevation"] * 100.0
    aim_z = bp["hero"]["height"] + bp["hero"]["scale"] * 78.0
    loc = unreal.Vector(dist, 0.0, elev)
    rot = unreal.MathLibrary.find_look_at_rotation(loc, unreal.Vector(0.0, 0.0, aim_z))
    if cam:
        cam.set_actor_location_and_rotation(loc, rot, False, False)
        pc = unreal.GameplayStatics.get_player_controller(world, 0)
        if pc:
            pc.set_view_target_with_blend(cam, 0.0)
            pc.set_editor_property("show_mouse_cursor", False)
            unreal.SystemLibrary.execute_console_command(world, "DisableAllScreenMessages")
            pawn = unreal.GameplayStatics.get_player_pawn(world, 0)
            if pawn:
                pawn.set_actor_hidden_in_game(True)
                pawn.set_actor_location(unreal.Vector(0.0, 0.0, -50000.0), False, False)


def _apply_pose():
    choreo = aether_live._choreo_from_bp(_BP)
    aether_live.apply_hero_choreography(
        _ST["driver"], _ST["poseable"], choreo, _ST["t"],
        energy=0.65, bass=0.45, vocal=0.55,
        break_w=(1.0 if _MODE == "sad" else 0.0),
        drop_w=(1.0 if _MODE == "euphoric" else 0.0),
        base_z=0.0,
    )


def _step(dt):
    if _ST["busy"]:
        return
    _ST["busy"] = True
    try:
        _ST["t"] += max(0.001, min(float(dt), 0.05))
        p = _ST["phase"]
        _ST["wait"] += 1

        if p == 0:
            w = scene_builder.get_active_world()
            if w and unreal.GameplayStatics.get_player_controller(w, 0):
                _ST["world"] = w
                ctx = scene_builder.apply_scene_blueprint(_BP)
                _ST["cam"] = ctx["cam"]
                _ST["driver"] = scene_builder.find_actor_by_tag(w, unreal.SkeletalMeshActor, "AetherHero")
                _ST["poseable"] = scene_builder.find_actor_by_tag(w, unreal.Actor, "AetherHeroPoseable")
                _place_cam(w, _ST["cam"], _BP)
                _apply_pose()
                _ST["phase"] = 1
                _ST["wait"] = 0
                unreal.log(f"AETHER VERIFY -game [{_MODE}]: Scene applied & pose driven.")
        elif p == 1:
            _apply_pose()
            if _ST["wait"] >= 60:
                _ST["phase"] = 2
                _ST["wait"] = 0
                unreal.SystemLibrary.execute_console_command(
                    _ST["world"], f'HighResShot 3840x2160 filename="{_OUT}"'
                )
                unreal.log(f"AETHER VERIFY -game [{_MODE}]: Issued HighResShot -> {_OUT}")
        elif p == 2:
            _apply_pose()
            if _ST["wait"] >= 45 or (os.path.exists(_OUT) and _ST["wait"] >= 8):
                if _ST["handle"]:
                    unreal.unregister_slate_post_tick_callback(_ST["handle"])
                    _ST["handle"] = None
                pc = unreal.GameplayStatics.get_player_controller(_ST["world"], 0)
                unreal.log(f"AETHER VERIFY -game [{_MODE}]: Done, quitting standalone game.")
                unreal.SystemLibrary.quit_game(_ST["world"], pc, unreal.QuitPreference.QUIT, False)
    finally:
        _ST["busy"] = False


def main():
    _ST["handle"] = unreal.register_slate_post_tick_callback(_step)
