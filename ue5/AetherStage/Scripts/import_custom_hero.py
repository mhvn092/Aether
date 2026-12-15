"""Imports custom humanoid .fbx / .glb / .gltf models from ImportHeroes/ into /Game/Heroes/."""

import os
import unreal

SCRIPTS_DIR = os.path.dirname(os.path.abspath(__file__))
PROJECT_DIR = os.path.abspath(os.path.join(SCRIPTS_DIR, ".."))
IMPORT_DIR = os.path.join(PROJECT_DIR, "ImportHeroes")
DEST_PATH = "/Game/Heroes"
SUPPORTED_EXTS = (".fbx", ".glb", ".gltf")


def import_all():
    EAL = unreal.EditorAssetLibrary
    EAL.make_directory(DEST_PATH)

    if not os.path.isdir(IMPORT_DIR):
        os.makedirs(IMPORT_DIR, exist_ok=True)

    candidates = sorted(
        f for f in os.listdir(IMPORT_DIR)
        if os.path.isfile(os.path.join(IMPORT_DIR, f)) and f.lower().endswith(SUPPORTED_EXTS)
    )
    if not candidates:
        unreal.log(f"AETHER HERO IMPORT: No .fbx/.glb/.gltf files found in {IMPORT_DIR}")
        return []

    mannequin_skel = unreal.load_asset("/Game/Characters/Mannequins/Meshes/SK_Mannequin")
    tasks = []
    for fname in candidates:
        src = os.path.join(IMPORT_DIR, fname)
        asset_name = os.path.splitext(fname)[0].replace(" ", "_")
        task = unreal.AssetImportTask()
        task.set_editor_property("filename", src)
        task.set_editor_property("destination_path", DEST_PATH)
        task.set_editor_property("destination_name", asset_name)
        task.set_editor_property("automated", True)
        task.set_editor_property("replace_existing", True)
        task.set_editor_property("save", True)

        if fname.lower().endswith(".fbx"):
            ui = unreal.FbxImportUI()
            ui.set_editor_property("import_mesh", True)
            ui.set_editor_property("import_as_skeletal", True)
            ui.set_editor_property("import_animations", False)
            ui.set_editor_property("import_materials", True)
            ui.set_editor_property("import_textures", True)
            if mannequin_skel:
                ui.set_editor_property("skeleton", mannequin_skel)
            task.set_editor_property("options", ui)

        tasks.append(task)

    unreal.AssetToolsHelpers.get_asset_tools().import_asset_tasks(tasks)
    EAL.save_directory(DEST_PATH, only_if_is_dirty=False, recursive=True)

    imported = []
    for t in tasks:
        paths = list(t.get_editor_property("imported_object_paths"))
        unreal.log(f"AETHER HERO IMPORT: {t.get_editor_property('destination_name')} -> {paths}")
        imported.extend(paths)
    unreal.log(f"AETHER HERO IMPORT: Done ({len(imported)} asset(s) imported into {DEST_PATH}).")
    return imported


if __name__ == "__main__":
    import_all()
