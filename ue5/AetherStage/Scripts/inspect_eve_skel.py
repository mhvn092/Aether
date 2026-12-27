import json, os, unreal

skel = unreal.load_asset("/Game/Heroes/EveNative/Eve_Skeleton")
if not skel:
    raise RuntimeError("Missing /Game/Heroes/EveNative/Eve_Skeleton")
ref = skel.get_reference_pose()
names = [str(n) for n in ref.get_bone_names()]

# Compute component-space transforms by walking parents via Sad_Idle frame 0? No, use ref pose directly!
data = {}
for n in names:
    lt = ref.get_bone_pose(n, unreal.AnimPoseSpaces.LOCAL)
    wt = ref.get_bone_pose(n, unreal.AnimPoseSpaces.WORLD)
    data[n] = {
        "local_t": [round(float(lt.translation.x), 3), round(float(lt.translation.y), 3), round(float(lt.translation.z), 3)],
        "world_t": [round(float(wt.translation.x), 3), round(float(wt.translation.y), 3), round(float(wt.translation.z), 3)],
        "world_q": [round(float(wt.rotation.x), 5), round(float(wt.rotation.y), 5), round(float(wt.rotation.z), 5), round(float(wt.rotation.w), 5)],
    }

out_path = "d:/Audio-Visualizer-V2/ue5/AetherStage/Saved/eve_skeleton_ref.json"
os.makedirs(os.path.dirname(out_path), exist_ok=True)
with open(out_path, "w") as f:
    json.dump({"bones": names, "pose": data}, f, indent=2)
unreal.log(f"AETHER SKEL INSPECT: Wrote {len(names)} bones to {out_path}")
for n in names[:30]:
    wt = data[n]["world_t"]
    unreal.log(f"  {n}: world_t={wt}")
