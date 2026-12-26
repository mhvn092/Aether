"""Fixes Mixamo skeleton stretching on all 18 /Game/Anims/EveNative/* AnimSequence clips:
Decodes every frame via AnimationLibrary.get_bone_pose_for_frame (UE 5.8 safe), preserves 100%
of mocap rotation/scale keys (and Hips/root motion), and replaces every non-Hip bone's
translation with Eve_Skeleton's exact native reference-pose local translation."""

import os
import unreal

EAL = unreal.EditorAssetLibrary
AL = unreal.AnimationLibrary

SCRIPTS_DIR = os.path.dirname(os.path.abspath(__file__))
PROJECT_DIR = os.path.abspath(os.path.join(SCRIPTS_DIR, ".."))
DISK_ANIM_DIR = os.path.join(PROJECT_DIR, "Content", "Anims", "EveNative")
EVE_SKEL_PATH = "/Game/Heroes/EveNative/Eve_Skeleton"
ANIM_DIR = "/Game/Anims/EveNative"


def run():
    skel = unreal.load_asset(EVE_SKEL_PATH)
    if not skel:
        raise RuntimeError(f"Missing skeleton: {EVE_SKEL_PATH}")

    ref_pose = skel.get_reference_pose()
    uasset_files = sorted(f for f in os.listdir(DISK_ANIM_DIR) if f.lower().endswith(".uasset"))
    fixed_clips = 0

    for fname in uasset_files:
        stem = os.path.splitext(fname)[0]
        asset_path = f"{ANIM_DIR}/{stem}"
        seq = unreal.load_asset(asset_path)
        if not isinstance(seq, unreal.AnimSequence):
            continue
        model = seq.data_model_interface
        ctrl = seq.controller
        if not model or not ctrl:
            unreal.log_warning(f"AETHER PROPORTIONS: Missing model/ctrl on {stem}")
            continue

        nframes = int(model.get_number_of_frames())
        if nframes <= 0:
            continue
        track_names = list(model.get_bone_track_names())

        ctrl.open_bracket("AetherFixEveProportions")
        bones_fixed = 0
        try:
            for bname in track_names:
                bstr = str(bname).lower()
                if "hips" in bstr or bstr == "root":
                    continue
                ref_t = ref_pose.get_bone_pose(bname, unreal.AnimPoseSpaces.LOCAL).translation
                pos_keys = [unreal.Vector(ref_t.x, ref_t.y, ref_t.z)] * nframes
                rot_keys = []
                scale_keys = []
                for f_idx in range(nframes):
                    tf = AL.get_bone_pose_for_frame(seq, bname, f_idx, False)
                    rot_keys.append(tf.rotation)
                    scale_keys.append(tf.scale3d)
                ctrl.set_bone_track_keys(bname, pos_keys, rot_keys, scale_keys)
                bones_fixed += 1
        finally:
            ctrl.close_bracket()

        EAL.save_asset(asset_path)
        fixed_clips += 1
        # Verify post-fix neck length numerically on Praying_4
        if stem == "Praying_4":
            post_neck = AL.get_bone_pose_for_frame(seq, "neck", 0, False).translation
            unreal.log(f"AETHER PROPORTIONS: VERIFY Praying_4 post-fix neck f0=({post_neck.x:.2f},{post_neck.y:.2f},{post_neck.z:.2f})")
        unreal.log(f"AETHER PROPORTIONS: Fixed {bones_fixed} bones ({nframes} frames) in {stem}")

    unreal.log(f"AETHER PROPORTIONS: Complete! Fixed {fixed_clips} native Eve mocap clips!")


if __name__ == "__main__":
    run()
