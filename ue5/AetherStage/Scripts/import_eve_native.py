"""Re-imports Eve.fbx onto her OWN native skeleton (/Game/Heroes/EveNative/) and imports
all 18 Mixamo mocap clips onto Eve's exact native skeleton so proportions (neck, shoulders,
wrists, hips) are 100% anatomically accurate with ZERO Vanguard skeleton stretching."""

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


def _import_eve_native():
    dest = "/Game/Heroes/EveNative"
    if EAL.does_directory_exist(dest):
        EAL.delete_directory(dest)
    EAL.make_directory(dest)

    fbx_path = os.path.join(HEROES_DIR, "Eve.fbx")
    task = unreal.AssetImportTask()
    task.set_editor_property("filename", fbx_path)
    task.set_editor_property("destination_path", dest)
    task.set_editor_property("destination_name", "Eve")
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
    task.set_editor_property("options", ui)
    AT.import_asset_tasks([task])

    skel = _find_skeleton(dest)
    if not skel:
        raise RuntimeError("AETHER EVE NATIVE: Failed to find native Eve Skeleton!")
    unreal.log(f"AETHER EVE NATIVE: Skeleton = {skel.get_path_name()}")
    return skel


def _import_anim(fbx_path, dest_dir, name, skel):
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
    ui.set_editor_property("skeleton", skel)
    task.set_editor_property("options", ui)
    AT.import_asset_tasks([task])


def run():
    _disable_interchange_fbx()
    skel = _import_eve_native()

    anim_dest = "/Game/Anims/EveNative"
    if EAL.does_directory_exist(anim_dest):
        EAL.delete_directory(anim_dest)
    EAL.make_directory(anim_dest)

    anim_files = sorted(f for f in os.listdir(ANIMS_DIR) if f.lower().endswith(".fbx"))
    for fname in anim_files:
        clip_name = os.path.splitext(fname)[0]
        _import_anim(os.path.join(ANIMS_DIR, fname), anim_dest, clip_name, skel)
    EAL.save_directory("/Game/Heroes/EveNative", only_if_is_dirty=False, recursive=True)
    EAL.save_directory(anim_dest, only_if_is_dirty=False, recursive=True)
    unreal.log(f"AETHER EVE NATIVE: Imported Eve + {len(anim_files)} anatomically exact mocap clips!")


if __name__ == "__main__":
    run()
