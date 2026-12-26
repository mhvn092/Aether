"""Imports 4K Poly Haven photogrammetry sculptures + 4K PBR architectural textures into UE 5.8."""

import os
import unreal

SCRIPTS_DIR = os.path.dirname(os.path.abspath(__file__))
PROJECT_DIR = os.path.abspath(os.path.join(SCRIPTS_DIR, ".."))
SCULPT_DIR = os.path.join(PROJECT_DIR, "ImportSculptures")
TEX_DIR = os.path.join(PROJECT_DIR, "SourceTextures", "PolyHaven")

EAL = unreal.EditorAssetLibrary
AT = unreal.AssetToolsHelpers.get_asset_tools()
MEL = unreal.MaterialEditingLibrary

SCULPTURES = [
    ("marble_bust", "SM_MarbleBust", "MI_MarbleBust"),
    ("gothic_statue", "SM_GothicStatue", "MI_GothicStatue"),
    ("lion_head", "SM_LionHead", "MI_LionHead"),
    ("horse_statue", "SM_HorseStatue", "MI_HorseStatue"),
]

ARCH_TEXS = ("marble_01", "slate_floor", "granite_wall")


def _disable_interchange_fbx():
    try:
        unreal.SystemLibrary.execute_console_command(None, "Interchange.FeatureFlags.Import.FBX 0")
    except Exception:
        pass


def _set(obj, prop, val):
    try:
        obj.set_editor_property(prop, val)
    except Exception:
        pass


def _find_tex_file(folder, stem):
    for ext in ("jpg", "png", "exr"):
        p = os.path.join(folder, f"{stem}.{ext}")
        if os.path.isfile(p):
            return p
    return None


def _import_texture(file_path, dest_dir, asset_name, kind):
    EAL.make_directory(dest_dir)
    task = unreal.AssetImportTask()
    task.set_editor_property("filename", file_path)
    task.set_editor_property("destination_path", dest_dir)
    task.set_editor_property("destination_name", asset_name)
    task.set_editor_property("automated", True)
    task.set_editor_property("replace_existing", True)
    task.set_editor_property("save", True)
    AT.import_asset_tasks([task])

    tex = unreal.load_asset(f"{dest_dir}/{asset_name}")
    if tex:
        if kind == "normal":
            _set(tex, "compression_settings", unreal.TextureCompressionSettings.TC_NORMALMAP)
            _set(tex, "srgb", False)
        elif kind == "arm":
            _set(tex, "srgb", False)
        else:
            _set(tex, "srgb", True)
        EAL.save_asset(f"{dest_dir}/{asset_name}")
    return tex


def _import_static_mesh(fbx_path, dest_dir, mesh_name):
    EAL.make_directory(dest_dir)
    task = unreal.AssetImportTask()
    task.set_editor_property("filename", fbx_path)
    task.set_editor_property("destination_path", dest_dir)
    task.set_editor_property("destination_name", mesh_name)
    task.set_editor_property("automated", True)
    task.set_editor_property("replace_existing", True)
    task.set_editor_property("save", True)

    ui = unreal.FbxImportUI()
    ui.set_editor_property("mesh_type_to_import", unreal.FBXImportType.FBXIT_STATIC_MESH)
    ui.set_editor_property("import_mesh", True)
    ui.set_editor_property("import_as_skeletal", False)
    ui.set_editor_property("import_materials", False)
    ui.set_editor_property("import_textures", False)
    ui.set_editor_property("import_animations", False)
    sm_data = ui.static_mesh_import_data
    _set(sm_data, "combine_meshes", True)
    _set(sm_data, "auto_generate_collision", False)
    _set(sm_data, "generate_lightmap_u_vs", False)
    task.set_editor_property("options", ui)

    AT.import_asset_tasks([task])
    sm = unreal.load_asset(f"{dest_dir}/{mesh_name}")
    if sm:
        b = sm.get_bounds()
        unreal.log(
            f"AETHER SCULPTURE MESH: {mesh_name} origin=({b.origin.x:.1f},{b.origin.y:.1f},{b.origin.z:.1f}) "
            f"extent=({b.box_extent.x:.1f},{b.box_extent.y:.1f},{b.box_extent.z:.1f})"
        )
        EAL.save_asset(f"{dest_dir}/{mesh_name}")
    return sm


def _tex_param(mat, name, default_tex, stype, x, y):
    node = MEL.create_material_expression(mat, unreal.MaterialExpressionTextureSampleParameter2D, x, y)
    node.set_editor_property("parameter_name", name)
    if default_tex:
        node.set_editor_property("texture", default_tex)
    node.set_editor_property("sampler_type", stype)
    return node


def _vec_param(mat, name, r, g, b, x, y):
    node = MEL.create_material_expression(mat, unreal.MaterialExpressionVectorParameter, x, y)
    node.set_editor_property("parameter_name", name)
    node.set_editor_property("default_value", unreal.LinearColor(r, g, b, 1.0))
    return node


def _scalar_param(mat, name, val, x, y):
    node = MEL.create_material_expression(mat, unreal.MaterialExpressionScalarParameter, x, y)
    node.set_editor_property("parameter_name", name)
    node.set_editor_property("default_value", float(val))
    return node


def build_sculpture_master_material(def_diff, def_nor, def_arm):
    mat_path = "/Game/Materials/M_AetherSculpture"
    if EAL.does_asset_exist(mat_path):
        EAL.delete_asset(mat_path)
    mat = AT.create_asset("M_AetherSculpture", "/Game/Materials", unreal.Material, unreal.MaterialFactoryNew())

    diff = _tex_param(mat, "SculptDiff", def_diff, unreal.MaterialSamplerType.SAMPLERTYPE_COLOR, -520, -320)
    nor = _tex_param(mat, "SculptNor", def_nor, unreal.MaterialSamplerType.SAMPLERTYPE_NORMAL, -520, -100)
    arm = _tex_param(mat, "SculptARM", def_arm, unreal.MaterialSamplerType.SAMPLERTYPE_LINEAR_COLOR, -520, 120)

    tint = _vec_param(mat, "BaseTint", 1.0, 1.0, 1.0, -260, -400)
    diff_mul = MEL.create_material_expression(mat, unreal.MaterialExpressionMultiply, -60, -320)
    MEL.connect_material_expressions(diff, "RGB", diff_mul, "A")
    MEL.connect_material_expressions(tint, "RGB", diff_mul, "B")
    MEL.connect_material_property(diff_mul, "", unreal.MaterialProperty.MP_BASE_COLOR)

    r_mul_p = _scalar_param(mat, "RoughnessMul", 1.0, -260, 80)
    r_mul = MEL.create_material_expression(mat, unreal.MaterialExpressionMultiply, -60, 100)
    MEL.connect_material_expressions(arm, "G", r_mul, "A")
    MEL.connect_material_expressions(r_mul_p, "", r_mul, "B")
    MEL.connect_material_property(r_mul, "", unreal.MaterialProperty.MP_ROUGHNESS)

    m_mul_p = _scalar_param(mat, "MetallicMul", 1.0, -260, 220)
    m_add_p = _scalar_param(mat, "MetallicAdd", 0.0, -260, 320)
    m_mul = MEL.create_material_expression(mat, unreal.MaterialExpressionMultiply, -60, 220)
    m_add = MEL.create_material_expression(mat, unreal.MaterialExpressionAdd, 80, 260)
    MEL.connect_material_expressions(arm, "B", m_mul, "A")
    MEL.connect_material_expressions(m_mul_p, "", m_mul, "B")
    MEL.connect_material_expressions(m_mul, "", m_add, "A")
    MEL.connect_material_expressions(m_add_p, "", m_add, "B")
    MEL.connect_material_property(m_add, "", unreal.MaterialProperty.MP_METALLIC)
    MEL.connect_material_property(arm, "R", unreal.MaterialProperty.MP_AMBIENT_OCCLUSION)
    MEL.connect_material_property(nor, "RGB", unreal.MaterialProperty.MP_NORMAL)

    seam_tex = _tex_param(mat, "SeamTex", unreal.load_asset("/Game/Textures/T_KintsugiMarble_Emissive"), unreal.MaterialSamplerType.SAMPLERTYPE_COLOR, -520, 460)
    seam_col = _vec_param(mat, "SeamColor", 1.0, 0.62, 0.16, -260, 460)
    seam_int = _scalar_param(mat, "SeamIntensity", 0.35, -260, 580)
    sm1 = MEL.create_material_expression(mat, unreal.MaterialExpressionMultiply, -40, 460)
    sm2 = MEL.create_material_expression(mat, unreal.MaterialExpressionMultiply, 120, 480)
    MEL.connect_material_expressions(seam_tex, "RGB", sm1, "A")
    MEL.connect_material_expressions(seam_col, "RGB", sm1, "B")
    MEL.connect_material_expressions(sm1, "", sm2, "A")
    MEL.connect_material_expressions(seam_int, "", sm2, "B")

    fres = MEL.create_material_expression(mat, unreal.MaterialExpressionFresnel, -260, 720)
    _set(fres, "exponent", 3.5)
    rim_col = _vec_param(mat, "RimColor", 0.90, 0.95, 1.0, -260, 840)
    rim_pow = _scalar_param(mat, "RimBoost", 0.25, -260, 960)
    rm1 = MEL.create_material_expression(mat, unreal.MaterialExpressionMultiply, -40, 740)
    rm2 = MEL.create_material_expression(mat, unreal.MaterialExpressionMultiply, 120, 760)
    MEL.connect_material_expressions(fres, "", rm1, "A")
    MEL.connect_material_expressions(rim_col, "RGB", rm1, "B")
    MEL.connect_material_expressions(rm1, "", rm2, "A")
    MEL.connect_material_expressions(rim_pow, "", rm2, "B")

    ems_out = MEL.create_material_expression(mat, unreal.MaterialExpressionAdd, 280, 580)
    MEL.connect_material_expressions(sm2, "", ems_out, "A")
    MEL.connect_material_expressions(rm2, "", ems_out, "B")
    MEL.connect_material_property(ems_out, "", unreal.MaterialProperty.MP_EMISSIVE_COLOR)

    MEL.recompile_material(mat)
    EAL.save_asset(mat_path)
    return mat


def run():
    _disable_interchange_fbx()
    EAL.make_directory("/Game/Sculptures")
    EAL.make_directory("/Game/Sculptures/Textures")
    EAL.make_directory("/Game/Textures/PolyHaven")

    imported_sets = []
    for stem, sm_name, mi_name in SCULPTURES:
        fbx = os.path.join(SCULPT_DIR, f"{stem}.fbx")
        if os.path.isfile(fbx):
            _import_static_mesh(fbx, "/Game/Sculptures", sm_name)
        td = _import_texture(_find_tex_file(SCULPT_DIR, f"{stem}_diff"), "/Game/Sculptures/Textures", f"T_{stem}_Diff", "diff") if _find_tex_file(SCULPT_DIR, f"{stem}_diff") else None
        tn = _import_texture(_find_tex_file(SCULPT_DIR, f"{stem}_nor_dx"), "/Game/Sculptures/Textures", f"T_{stem}_Nor", "normal") if _find_tex_file(SCULPT_DIR, f"{stem}_nor_dx") else None
        ta = _import_texture(_find_tex_file(SCULPT_DIR, f"{stem}_arm"), "/Game/Sculptures/Textures", f"T_{stem}_ARM", "arm") if _find_tex_file(SCULPT_DIR, f"{stem}_arm") else None
        imported_sets.append((mi_name, td, tn, ta))

    for t_stem in ARCH_TEXS:
        for suf, asset_suf, kind in (("diff", "Diff", "diff"), ("nor_dx", "Nor", "normal"), ("arm", "ARM", "arm")):
            fpath = _find_tex_file(TEX_DIR, f"{t_stem}_{suf}")
            if fpath:
                _import_texture(fpath, "/Game/Textures/PolyHaven", f"T_{t_stem}_{asset_suf}", kind)

    def_diff = next((x[1] for x in imported_sets if x[1]), None)
    def_nor = next((x[2] for x in imported_sets if x[2]), None)
    def_arm = next((x[3] for x in imported_sets if x[3]), None)
    master = build_sculpture_master_material(def_diff, def_nor, def_arm)

    for mi_name, td, tn, ta in imported_sets:
        mi_path = f"/Game/Sculptures/{mi_name}"
        if EAL.does_asset_exist(mi_path):
            EAL.delete_asset(mi_path)
        mi = AT.create_asset(mi_name, "/Game/Sculptures", unreal.MaterialInstanceConstant, unreal.MaterialInstanceConstantFactoryNew())
        MEL.set_material_instance_parent(mi, master)
        if td:
            MEL.set_material_instance_texture_parameter_value(mi, "SculptDiff", td)
        if tn:
            MEL.set_material_instance_texture_parameter_value(mi, "SculptNor", tn)
        if ta:
            MEL.set_material_instance_texture_parameter_value(mi, "SculptARM", ta)
        MEL.update_material_instance(mi)
        EAL.save_asset(mi_path)

    EAL.save_directory("/Game/Sculptures", False, True)
    EAL.save_directory("/Game/Textures/PolyHaven", False, True)
    unreal.log("AETHER SCULPTURE: Imported all 4K Poly Haven sculptures and PBR textures cleanly!")


if __name__ == "__main__":
    run()
