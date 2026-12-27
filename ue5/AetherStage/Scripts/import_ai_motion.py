"""Direct analytic 22-joint HumanML3D -> UE 5.8 Eve_Skeleton retargeter.
Reads motion_data/<mood>/*.npz (from generate_ai_motions.py OR video_to_motion.py),
solves twist-free component-space rotations anchored to Eve's measured ref_pose,
grounds feet cleanly on Z=0, adds subtle breathing & relaxed hand curls,
and writes /Game/Anims/EveAI/<clip_name> AnimSequence assets."""

import json
import math
import os
import unreal

EAL = unreal.EditorAssetLibrary
SCRIPTS_DIR = os.path.dirname(os.path.abspath(__file__))
PROJECT_DIR = os.path.abspath(os.path.join(SCRIPTS_DIR, ".."))
REPO_ROOT = os.path.abspath(os.path.join(PROJECT_DIR, "..", ".."))
MOTION_DIR = os.path.join(REPO_ROOT, "motion_data")
REF_JSON = os.path.join(PROJECT_DIR, "Saved", "eve_skeleton_ref.json")
EVE_SKEL_PATH = "/Game/Heroes/EveNative/Eve_Skeleton"
TEMPLATE_SEQ = "/Game/Anims/EveNative/Sad_Idle"
DEST_DIR = "/Game/Anims/EveAI"

# (bone, parent, hml_start, hml_end, child_ref_bone)
BONE_MAP = [
    ("Spine", "Hips", 0, 3, "Spine1"),
    ("Spine1", "Spine", 3, 6, "Spine2"),
    ("Spine2", "Spine1", 6, 9, "Neck"),
    ("Neck", "Spine2", 9, 12, "Head"),
    ("Head", "Neck", 12, 15, "HeadTop_End"),
    ("LeftShoulder", "Spine2", 9, 16, "LeftArm"),
    ("LeftArm", "LeftShoulder", 16, 18, "LeftForeArm"),
    ("LeftForeArm", "LeftArm", 18, 20, "LeftHand"),
    ("RightShoulder", "Spine2", 9, 17, "RightArm"),
    ("RightArm", "RightShoulder", 17, 19, "RightForeArm"),
    ("RightForeArm", "RightArm", 19, 21, "RightHand"),
    ("LeftUpLeg", "Hips", 1, 4, "LeftLeg"),
    ("LeftLeg", "LeftUpLeg", 4, 7, "LeftFoot"),
    ("LeftFoot", "LeftLeg", 7, 10, "LeftToeBase"),
    ("RightUpLeg", "Hips", 2, 5, "RightLeg"),
    ("RightLeg", "RightUpLeg", 5, 8, "RightFoot"),
    ("RightFoot", "RightLeg", 8, 11, "RightToeBase"),
]

MOOD_CURL_DEG = {
    "melancholic": 18.0,
    "ethereal": 10.0,
    "tension": 36.0,
    "hypnotic": 14.0,
    "euphoric": 12.0,
    "aggressive": 52.0,
}


def v_sub(a, b): return (a[0]-b[0], a[1]-b[1], a[2]-b[2])
def v_add(a, b): return (a[0]+b[0], a[1]+b[1], a[2]+b[2])
def v_dot(a, b): return a[0]*b[0] + a[1]*b[1] + a[2]*b[2]
def v_cross(a, b): return (a[1]*b[2]-a[2]*b[1], a[2]*b[0]-a[0]*b[2], a[0]*b[1]-a[1]*b[0])
def v_len(a): return math.sqrt(v_dot(a, a))
def v_norm(a):
    l = v_len(a)
    return (a[0]/l, a[1]/l, a[2]/l) if l > 1e-6 else (0.0, 0.0, 1.0)


def q_norm(q):
    l = math.sqrt(q[0]*q[0] + q[1]*q[1] + q[2]*q[2] + q[3]*q[3])
    return (q[0]/l, q[1]/l, q[2]/l, q[3]/l) if l > 1e-8 else (0.0, 0.0, 0.0, 1.0)


def q_conj(q): return (-q[0], -q[1], -q[2], q[3])


def q_mul(a, b):
    ax, ay, az, aw = a
    bx, by, bz, bw = b
    return (
        aw*bx + ax*bw + ay*bz - az*by,
        aw*by - ax*bz + ay*bw + az*bx,
        aw*bz + ax*by - ay*bx + az*bw,
        aw*bw - ax*bx - ay*by - az*bz,
    )


def q_rot(q, v):
    qv = (v[0], v[1], v[2], 0.0)
    r = q_mul(q_mul(q, qv), q_conj(q))
    return (r[0], r[1], r[2])


def q_from_axis_angle(axis, rad):
    a = v_norm(axis)
    s = math.sin(rad * 0.5)
    return q_norm((a[0]*s, a[1]*s, a[2]*s, math.cos(rad * 0.5)))


def q_from_two_vecs(v0, v1):
    a, b = v_norm(v0), v_norm(v1)
    d = max(-1.0, min(1.0, v_dot(a, b)))
    if d > 0.99999:
        return (0.0, 0.0, 0.0, 1.0)
    if d < -0.99999:
        ortho = v_cross(a, (0.0, 1.0, 0.0))
        if v_len(ortho) < 1e-4:
            ortho = v_cross(a, (1.0, 0.0, 0.0))
        return q_from_axis_angle(ortho, math.pi)
    c = v_cross(a, b)
    return q_norm((c[0], c[1], c[2], 1.0 + d))


def q_from_basis(left, fwd, up):
    # Matrix columns = [left(X), fwd(Y), up(Z)] -> quaternion (x, y, z, w)
    m00, m01, m02 = left[0], fwd[0], up[0]
    m10, m11, m12 = left[1], fwd[1], up[1]
    m20, m21, m22 = left[2], fwd[2], up[2]
    tr = m00 + m11 + m22
    if tr > 0.0:
        s = math.sqrt(tr + 1.0) * 2.0
        return q_norm(((m21 - m12) / s, (m02 - m20) / s, (m10 - m01) / s, 0.25 * s))
    if m00 > m11 and m00 > m22:
        s = math.sqrt(1.0 + m00 - m11 - m22) * 2.0
        return q_norm((0.25 * s, (m01 + m10) / s, (m02 + m20) / s, (m21 - m12) / s))
    if m11 > m22:
        s = math.sqrt(1.0 + m11 - m00 - m22) * 2.0
        return q_norm(((m01 + m10) / s, 0.25 * s, (m12 + m21) / s, (m02 - m20) / s))
    s = math.sqrt(1.0 + m22 - m00 - m11) * 2.0
    return q_norm(((m02 + m20) / s, (m12 + m21) / s, 0.25 * s, (m10 - m01) / s))


def hml_to_ue(raw):
    # HumanML3D (x=left, y=up, z=forward) -> Eve_Skeleton component (X=left, Y=forward, Z=up)
    return [[[p[0], p[2], p[1]] for p in frame] for frame in raw]


def _median(vals):
    s = sorted(vals)
    n = len(s)
    return s[n // 2] if n % 2 else 0.5 * (s[n // 2 - 1] + s[n // 2])


# Exact rest bend-plane normals in UE component space (cross(upper, lower) in natural bend direction)
ELBOW_KNEE_TWIST = {
    "LeftArm": (18, 20, (0.0, 0.0, 1.0)),      # elbow bends forward (+Y); (+X) x (+Y) = +Z
    "RightArm": (19, 21, (0.0, 0.0, -1.0)),    # elbow bends forward (+Y); (-X) x (+Y) = -Z
    "LeftUpLeg": (4, 7, (1.0, 0.0, 0.0)),      # knee bends backward (-Y); (-Z) x (-Y) = +X
    "RightUpLeg": (5, 8, (1.0, 0.0, 0.0)),
}


def _apply_bend_plane_twist(bd, d_tgt, v_lo, n_rest):
    l_lo = v_len(v_lo)
    if l_lo < 1e-4:
        return bd
    d_lo = v_norm(v_lo)
    n_tgt = v_cross(d_tgt, d_lo)
    sin_bend = v_len(n_tgt)
    if sin_bend < 0.16:
        return bd
    n_tgt = (n_tgt[0] / sin_bend, n_tgt[1] / sin_bend, n_tgt[2] / sin_bend)
    n_inh = q_rot(bd, n_rest)
    # Project both normals onto the plane perpendicular to bone axis d_tgt
    dot_t = v_dot(n_tgt, d_tgt)
    nt = v_norm((n_tgt[0] - d_tgt[0]*dot_t, n_tgt[1] - d_tgt[1]*dot_t, n_tgt[2] - d_tgt[2]*dot_t))
    dot_i = v_dot(n_inh, d_tgt)
    ni = v_norm((n_inh[0] - d_tgt[0]*dot_i, n_inh[1] - d_tgt[1]*dot_i, n_inh[2] - d_tgt[2]*dot_i))
    cos_a = max(-1.0, min(1.0, v_dot(ni, nt)))
    sin_a = v_dot(v_cross(ni, nt), d_tgt)
    twist = math.atan2(sin_a, cos_a)
    # Clamp max twist correction to +/-110 deg and blend smoothly with bend angle
    weight = min(1.0, (sin_bend - 0.16) / 0.28)
    twist = max(-1.92, min(1.92, twist)) * weight
    return q_mul(q_from_axis_angle(d_tgt, twist), bd)


def solve_clip(raw_joints, ref_pose, ref_local_t, mood):
    pts_ue = hml_to_ue(raw_joints)
    nframes = len(pts_ue)

    # Scale clip to Eve's exact leg length
    eve_leg = v_len(v_sub(ref_pose["LeftLeg"]["world_t"], ref_pose["LeftUpLeg"]["world_t"])) + \
              v_len(v_sub(ref_pose["LeftFoot"]["world_t"], ref_pose["LeftLeg"]["world_t"]))
    hml_leg = _median([
        v_len(v_sub(f[4], f[1])) + v_len(v_sub(f[7], f[4]))
        for f in pts_ue
    ])
    scale = eve_leg / max(hml_leg, 0.1)
    pts_ue = [[[c * scale for c in pt] for pt in frame] for frame in pts_ue]

    rest_dir = {b: v_norm(v_sub(ref_pose[ch]["world_t"], ref_pose[b]["world_t"])) for b, _, _, _, ch in BONE_MAP}
    rest_q = {k: tuple(v["world_q"]) for k, v in ref_pose.items()}
    hips_start = pts_ue[0][0]

    # Track per-bone local quaternion keys
    rot_keys = {k: [] for k in ref_pose}
    hips_pos_keys = []
    curl_rad = math.radians(MOOD_CURL_DEG.get(mood, 16.0))

    for f in range(nframes):
        p = pts_ue[f]
        # Root basis: left = L_Hip - R_Hip, up = Spine1 - Hips, fwd = up x left
        up = v_norm(v_sub(tuple(p[3]), tuple(p[0])))
        left_raw = v_sub(tuple(p[1]), tuple(p[2]))
        fwd = v_norm(v_cross(up, left_raw))
        left = v_norm(v_cross(fwd, up))
        q_hips_delta = q_from_basis(left, fwd, up)
        q_delta = {"Hips": q_hips_delta}
        q_comp = {"Hips": q_mul(q_hips_delta, rest_q["Hips"])}

        for bone, parent, i0, i1, _ in BONE_MAP:
            pd = q_delta[parent]
            d_inh = q_rot(pd, rest_dir[bone])
            d_tgt = v_norm(v_sub(tuple(p[i1]), tuple(p[i0])))
            ld = q_from_two_vecs(d_inh, d_tgt)
            # Subtle breathing pitch on Spine2
            if bone == "Spine2":
                breath = math.sin(f * (2.0 * math.pi / 95.0)) * 0.022
                ld = q_mul(q_from_axis_angle(left, breath), ld)
            bd = q_mul(ld, pd)
            if bone in ELBOW_KNEE_TWIST:
                mid_i, end_i, n_rest = ELBOW_KNEE_TWIST[bone]
                v_lo = v_sub(tuple(p[end_i]), tuple(p[mid_i]))
                bd = _apply_bend_plane_twist(bd, d_tgt, v_lo, n_rest)
            q_delta[bone] = bd
            q_comp[bone] = q_mul(bd, rest_q[bone])

        # Keep full expressive weight shift / hip sway on stage while preventing walk-off-screen drift.
        raw_dx = float(p[0][0] - hips_start[0])
        raw_dy = float(p[0][1] - hips_start[1])
        hip_xy = (max(-32.0, min(32.0, raw_dx * 0.22)), max(-32.0, min(32.0, raw_dy * 0.22)))
        min_foot_rel_z = 9999.0
        for side in ("Left", "Right"):
            pos = (0.0, 0.0, 0.0)
            prev_b = "Hips"
            for b in (f"{side}UpLeg", f"{side}Leg", f"{side}Foot", f"{side}ToeBase"):
                lt = ref_local_t[b]
                pos = v_add(pos, q_rot(q_comp[prev_b], lt))
                if b.endswith("Foot") or b.endswith("ToeBase"):
                    min_foot_rel_z = min(min_foot_rel_z, pos[2])
                prev_b = b
        hips_pos_keys.append(unreal.Vector(hip_xy[0], hip_xy[1], -min_foot_rel_z))

        # Convert component quats -> parent-local quats
        rot_keys["Hips"].append(q_comp["Hips"])
        parent_lookup = {b: par for b, par, _, _, _ in BONE_MAP}
        for b, par in parent_lookup.items():
            rot_keys[b].append(q_mul(q_conj(q_comp[par]), q_comp[b]))

    # Add natural inward finger curls (measured: -local X curls fingers DOWN toward palm -Z_world)
    for b in ref_pose:
        if b in rot_keys and len(rot_keys[b]) == nframes:
            continue
        is_finger = ("HandIndex" in b or "HandMiddle" in b or "HandRing" in b or "HandPinky" in b) and b[-1] in "123"
        is_thumb = "HandThumb" in b and b[-1] in "23"
        if is_finger:
            amt = curl_rad * (0.70 if b.endswith("1") else (0.95 if b.endswith("2") else 0.75))
            q_curl = q_from_axis_angle((-1.0, 0.0, 0.0), amt)
            lt_q = q_mul(q_norm(ref_pose[b]["local_q"]), q_curl)
            rot_keys[b] = [lt_q] * nframes
        elif is_thumb:
            amt = curl_rad * 0.42
            sign = 1.0 if b.startswith("Left") else -1.0
            q_curl = q_from_axis_angle((-1.0, 0.25 * sign, 0.0), amt)
            lt_q = q_mul(q_norm(ref_pose[b]["local_q"]), q_curl)
            rot_keys[b] = [lt_q] * nframes
        else:
            rot_keys[b] = [q_norm(ref_pose[b]["local_q"])] * nframes

    return nframes, hips_pos_keys, rot_keys


def run():
    if not os.path.isfile(REF_JSON):
        raise RuntimeError(f"Missing {REF_JSON} — run inspect_eve_skel.py first")
    ref_data = json.load(open(REF_JSON))
    ref_pose = ref_data["pose"]
    skel = unreal.load_asset(EVE_SKEL_PATH)
    rp = skel.get_reference_pose()
    ref_local_t = {}
    ref_local_q = {}
    for b in ref_data["bones"]:
        tf = rp.get_bone_pose(b, unreal.AnimPoseSpaces.LOCAL)
        ref_local_t[b] = (float(tf.translation.x), float(tf.translation.y), float(tf.translation.z))
        ref_local_q[b] = (float(tf.rotation.x), float(tf.rotation.y), float(tf.rotation.z), float(tf.rotation.w))
        ref_pose[b]["local_q"] = ref_local_q[b]

    if not EAL.does_directory_exist(DEST_DIR):
        EAL.make_directory(DEST_DIR)

    all_json = os.path.join(MOTION_DIR, "all_clips.json")
    clips_data = json.load(open(all_json))
    imported = 0
    for entry in clips_data:
        clip_name = entry["name"]
        mood = entry["mood"]
        dest_path = f"{DEST_DIR}/{clip_name}"
        if EAL.does_asset_exist(dest_path):
            EAL.delete_asset(dest_path)
        seq = EAL.duplicate_asset(TEMPLATE_SEQ, dest_path)
        if not isinstance(seq, unreal.AnimSequence):
            continue

        nframes, hips_pos, rot_keys = solve_clip(entry["joints"], ref_pose, ref_local_t, mood)
        ctrl = seq.controller
        ctrl.open_bracket(f"AetherAI_{clip_name}")
        try:
            ctrl.set_frame_rate(unreal.FrameRate(30, 1))
            ctrl.set_number_of_frames(unreal.FrameNumber(nframes - 1))
            one_scale = [unreal.Vector(1.0, 1.0, 1.0)] * nframes
            for b in ref_data["bones"]:
                if b == "Hips":
                    pos = hips_pos
                else:
                    t = ref_local_t[b]
                    pos = [unreal.Vector(t[0], t[1], t[2])] * nframes
                rks = [unreal.Quat(q[0], q[1], q[2], q[3]) for q in rot_keys[b]]
                ctrl.set_bone_track_keys(b, pos, rks, one_scale)
        finally:
            ctrl.close_bracket()

        EAL.save_asset(dest_path)
        imported += 1
        unreal.log(f"AETHER AI IMPORT: Saved {dest_path} ({nframes} frames, mood={mood})")
    unreal.log(f"AETHER AI IMPORT: Complete! Imported {imported} AI choreography clips into {DEST_DIR}")


if __name__ == "__main__":
    run()
