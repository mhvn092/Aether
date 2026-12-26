"""Batch-imports Mixamo characters (Vanguard, Eve, Nightshade) and 18 mocap clips onto a shared Skeleton."""

import os
import unreal

SCRIPTS_DIR = os.path.dirname(os.path.abspath(__file__))
PROJECT_DIR = os.path.abspath(os.path.join(SCRIPTS_DIR, ".."))
HEROES_DIR = os.path.join(PROJECT_DIR, "ImportHeroes")
ANIMS_DIR = os.path.join(PROJECT_DIR, "ImportAnims")
EAL = unreal.EditorAssetLibrary
AT = unreal.AssetToolsHelpers.get_asset_tools()


def _disable_interchange_fbx():
    try:
        unreal.SystemLibrary.execute_console_command(None, "Interchange.FeatureFlags.Import.FBX 0")
    except Exception:
        pass


def _find_skeleton(folder_path):
    for asset_path in EAL.list_assets(folder_path, recursive=True, include_folder=False):
        obj = EAL.load_asset(asset_path)
        if isinstance(obj, unreal.Skeleton):
            return obj
    return None


def _import_skeletal_mesh(fbx_path, dest_dir, name, shared_skeleton=None):
    EAL.make_directory(dest_dir)
    task = unreal.AssetImportTask()
    task.set_editor_property("filename", fbx_path)
    task.set_editor_property("destination_path", dest_dir)
    task.set_editor_property("destination_name", name)
    task.set_editor_property("automated", True)
    task.set_editor_property("replace_existing", True)
    task.set_editor_property("save", True)

    ui = unreal.FbxImportUI()
    ui.set_editor_property("mesh_type_to_import", unreal.FBXImportType.FBXIT_SKELETAL_MESH)
    ui.set_editor_property("import_mesh", True)
    ui.set_editor_property("import_as_skeletal", True)
    ui.set_editor_property("import_materials", True)
    ui.set_editor_property("import_textures", True)
    ui.set_editor_property("import_animations", False)
    if shared_skeleton is not None:
        ui.set_editor_property("skeleton", shared_skeleton)
    task.set_editor_property("options", ui)

    AT.import_asset_tasks([task])
    paths = list(task.get_editor_property("imported_object_paths"))
    unreal.log(f"AETHER MIXAMO HERO: {name} -> {paths}")
    return paths


def _import_animation(fbx_path, dest_dir, name, shared_skeleton):
    task = unreal.AssetImportTask()
    task.set_editor_property("filename", fbx_path)
    task.set_editor_property("destination_path", dest_dir)
    task.set_editor_property("destination_name", name)
    task.set_editor_property("automated", True)
    task.set_editor_property("replace_existing", True)
    task.set_editor_property("save", True)

    ui = unreal.FbxImportUI()
    ui.set_editor_property("mesh_type_to_import", unreal.FBXImportType.FBXIT_ANIMATION)
    ui.set_editor_property("import_mesh", False)
    ui.set_editor_property("import_as_skeletal", True)
    ui.set_editor_property("import_animations", True)
    ui.set_editor_property("skeleton", shared_skeleton)
    task.set_editor_property("options", ui)

    AT.import_asset_tasks([task])
    paths = list(task.get_editor_property("imported_object_paths"))
    for p in paths:
        obj = EAL.load_asset(p)
        if isinstance(obj, unreal.AnimSequence):
            unreal.log(f"AETHER MIXAMO ANIM: {name} -> {p} (len={obj.get_play_length():.2f}s)")
    return paths


def run():
    _disable_interchange_fbx()
    EAL.make_directory("/Game/Heroes")
    EAL.make_directory("/Game/Anims/Mixamo")

    # 1. Import Vanguard first to establish the shared Mixamo Skeleton
    vg_fbx = os.path.join(HEROES_DIR, "Vanguard.fbx")
    if not os.path.isfile(vg_fbx):
        raise RuntimeError(f"Missing hero FBX: {vg_fbx}")
    _import_skeletal_mesh(vg_fbx, "/Game/Heroes/Vanguard", "Vanguard", shared_skeleton=None)

    shared_skel = _find_skeleton("/Game/Heroes/Vanguard")
    if shared_skel is None:
        raise RuntimeError("AETHER MIXAMO ERROR: No Skeleton found under /Game/Heroes/Vanguard!")
    unreal.log(f"AETHER MIXAMO: Shared Skeleton = {shared_skel.get_path_name()}")

    # 2. Import Eve & Nightshade onto that exact shared Skeleton
    for name in ("Eve", "Nightshade"):
        fbx = os.path.join(HEROES_DIR, f"{name}.fbx")
        if os.path.isfile(fbx):
            _import_skeletal_mesh(fbx, f"/Game/Heroes/{name}", name, shared_skeleton=shared_skel)
        else:
            unreal.log_warning(f"AETHER MIXAMO: Missing {fbx}, skipping.")

    # 3. Import all mocap clips from ImportAnims/ onto the shared Skeleton
    anim_files = sorted(f for f in os.listdir(ANIMS_DIR) if f.lower().endswith(".fbx"))
    for fname in anim_files:
        clip_name = os.path.splitext(fname)[0]
        _import_animation(os.path.join(ANIMS_DIR, fname), "/Game/Anims/Mixamo", clip_name, shared_skel)

    EAL.save_directory("/Game/Heroes", only_if_is_dirty=False, recursive=True)
    EAL.save_directory("/Game/Anims/Mixamo", only_if_is_dirty=False, recursive=True)
    unreal.log("AETHER MIXAMO: Saved all heroes and mocap animations cleanly!")


if __name__ == "__main__":
    run()
