"""Headless UE 5.8 setup: imports 2K PBR textures, builds master materials + instances,
and constructs /Game/Maps/AetherStage with Hero in the Void, Lumen, and Volumetric Fog."""

import os
import sys
import unreal

SCRIPTS_DIR = os.path.dirname(os.path.abspath(__file__))
if SCRIPTS_DIR not in sys.path:
    sys.path.insert(0, SCRIPTS_DIR)
import build_meshes

PROJECT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
SRC_TEX_DIR = os.path.join(PROJECT_DIR, "SourceTextures")
MEL = unreal.MaterialEditingLibrary
EAL = unreal.EditorAssetLibrary


def import_pbr_textures():
    sets = ["Basalt", "ObsidianPanel", "WetMirrorFloor", "KintsugiMarble"]
    suffixes = ["Albedo", "Normal", "ORM", "Emissive"]
    tasks = []
    for s in sets:
        for suf in suffixes:
            fname = f"T_{s}_{suf}.png"
            fpath = os.path.join(SRC_TEX_DIR, fname)
            if not os.path.exists(fpath):
                raise RuntimeError(f"Missing texture: {fpath}")
            task = unreal.AssetImportTask()
            task.filename = fpath
            task.destination_path = "/Game/Textures"
            task.destination_name = f"T_{s}_{suf}"
            task.replace_existing = True
            task.automated = True
            task.save = True
            tasks.append(task)

    unreal.AssetToolsHelpers.get_asset_tools().import_asset_tasks(tasks)

    for s in sets:
        n_tex = unreal.load_asset(f"/Game/Textures/T_{s}_Normal")
        if n_tex:
            n_tex.set_editor_property("compression_settings", unreal.TextureCompressionSettings.TC_NORMALMAP)
            n_tex.set_editor_property("srgb", False)
            EAL.save_asset(f"/Game/Textures/T_{s}_Normal")

        orm_tex = unreal.load_asset(f"/Game/Textures/T_{s}_ORM")
        if orm_tex:
            orm_tex.set_editor_property("compression_settings", unreal.TextureCompressionSettings.TC_MASKS)
            orm_tex.set_editor_property("srgb", False)
            EAL.save_asset(f"/Game/Textures/T_{s}_ORM")

        for suf in ["Albedo", "Emissive"]:
            EAL.save_asset(f"/Game/Textures/T_{s}_{suf}")
    unreal.log("AETHER: Imported and saved 16 2K PBR textures.")


def create_or_replace_asset(path, name, asset_class, factory):
    full = f"{path}/{name}"
    if EAL.does_asset_exist(full):
        EAL.delete_asset(full)
    return unreal.AssetToolsHelpers.get_asset_tools().create_asset(name, path, asset_class, factory)


def tex_sample_param(mat, name, tex_path, sampler_type, x, y):
    node = MEL.create_material_expression(mat, unreal.MaterialExpressionTextureSampleParameter2D, x, y)
    node.set_editor_property("parameter_name", name)
    tex = unreal.load_asset(tex_path)
    if tex:
        node.set_editor_property("texture", tex)
    node.set_editor_property("sampler_type", sampler_type)
    return node


def scalar_param(mat, name, val, x, y):
    node = MEL.create_material_expression(mat, unreal.MaterialExpressionScalarParameter, x, y)
    node.set_editor_property("parameter_name", name)
    node.set_editor_property("default_value", float(val))
    return node


def vec_param(mat, name, r, g, b, x, y):
    node = MEL.create_material_expression(mat, unreal.MaterialExpressionVectorParameter, x, y)
    node.set_editor_property("parameter_name", name)
    node.set_editor_property("default_value", unreal.LinearColor(r, g, b, 1.0))
    return node


def uv_tiler(mat, tile_name, default_tile, x, y):
    tc = MEL.create_material_expression(mat, unreal.MaterialExpressionTextureCoordinate, x - 260, y)
    tile = scalar_param(mat, tile_name, default_tile, x - 260, y + 110)
    mul = MEL.create_material_expression(mat, unreal.MaterialExpressionMultiply, x - 80, y + 40)
    MEL.connect_material_expressions(tc, "", mul, "A")
    MEL.connect_material_expressions(tile, "", mul, "B")
    return mul


def build_arch_master_and_instances():
    mat = create_or_replace_asset("/Game/Materials", "M_AetherArch", unreal.Material, unreal.MaterialFactoryNew())
    uv = uv_tiler(mat, "UVTile", 2.0, -760, -100)

    alb_tex = tex_sample_param(mat, "AlbedoTex", "/Game/Textures/T_Basalt_Albedo", unreal.MaterialSamplerType.SAMPLERTYPE_COLOR, -480, -340)
    nrm_tex = tex_sample_param(mat, "NormalTex", "/Game/Textures/T_Basalt_Normal", unreal.MaterialSamplerType.SAMPLERTYPE_NORMAL, -480, -100)
    orm_tex = tex_sample_param(mat, "ORMTex", "/Game/Textures/T_Basalt_ORM", unreal.MaterialSamplerType.SAMPLERTYPE_MASKS, -480, 140)
    ems_tex = tex_sample_param(mat, "EmissiveTex", "/Game/Textures/T_Basalt_Emissive", unreal.MaterialSamplerType.SAMPLERTYPE_COLOR, -480, 380)

    for node in (alb_tex, nrm_tex, orm_tex, ems_tex):
        MEL.connect_material_expressions(uv, "", node, "UVs")

    tint = vec_param(mat, "BaseTint", 0.35, 0.35, 0.38, -220, -440)
    alb_mul = MEL.create_material_expression(mat, unreal.MaterialExpressionMultiply, -40, -340)
    MEL.connect_material_expressions(alb_tex, "RGB", alb_mul, "A")
    MEL.connect_material_expressions(tint, "RGB", alb_mul, "B")
    MEL.connect_material_property(alb_mul, "", unreal.MaterialProperty.MP_BASE_COLOR)

    rough_mul_p = scalar_param(mat, "RoughnessMul", 1.0, -220, 80)
    rough_mul = MEL.create_material_expression(mat, unreal.MaterialExpressionMultiply, -40, 110)
    MEL.connect_material_expressions(orm_tex, "G", rough_mul, "A")
    MEL.connect_material_expressions(rough_mul_p, "", rough_mul, "B")

    metal_mul_p = scalar_param(mat, "MetallicMul", 1.0, -220, 220)
    metal_mul = MEL.create_material_expression(mat, unreal.MaterialExpressionMultiply, -40, 220)
    MEL.connect_material_expressions(orm_tex, "B", metal_mul, "A")
    MEL.connect_material_expressions(metal_mul_p, "", metal_mul, "B")

    MEL.connect_material_property(orm_tex, "R", unreal.MaterialProperty.MP_AMBIENT_OCCLUSION)
    MEL.connect_material_property(rough_mul, "", unreal.MaterialProperty.MP_ROUGHNESS)
    MEL.connect_material_property(metal_mul, "", unreal.MaterialProperty.MP_METALLIC)
    MEL.connect_material_property(nrm_tex, "RGB", unreal.MaterialProperty.MP_NORMAL)

    ems_col = vec_param(mat, "EmissiveColor", 1.0, 0.45, 0.10, -220, 480)
    ems_int = scalar_param(mat, "EmissiveIntensity", 4.0, -220, 620)
    ems_m1 = MEL.create_material_expression(mat, unreal.MaterialExpressionMultiply, -40, 420)
    ems_m2 = MEL.create_material_expression(mat, unreal.MaterialExpressionMultiply, 140, 480)
    MEL.connect_material_expressions(ems_tex, "RGB", ems_m1, "A")
    MEL.connect_material_expressions(ems_col, "RGB", ems_m1, "B")
    MEL.connect_material_expressions(ems_m1, "", ems_m2, "A")
    MEL.connect_material_expressions(ems_int, "", ems_m2, "B")
    MEL.connect_material_property(ems_m2, "", unreal.MaterialProperty.MP_EMISSIVE_COLOR)

    MEL.recompile_material(mat)
    EAL.save_asset("/Game/Materials/M_AetherArch")

    # Create 4 crisp PBR Material Instances
    specs = [
        ("MI_Basalt", "Basalt", (0.38, 0.38, 0.42), 1.0, 1.0, 2.0),
        ("MI_ObsidianPanel", "ObsidianPanel", (0.28, 0.29, 0.33), 0.9, 1.15, 2.5),
        ("MI_Kintsugi", "KintsugiMarble", (0.35, 0.35, 0.38), 0.85, 1.0, 1.8),
        ("MI_LiquidChrome", "WetMirrorFloor", (0.88, 0.90, 0.94), 0.18, 4.8, 1.5),
    ]
    for mi_name, tex_set, tint_rgb, r_mul, m_mul, uv_tile in specs:
        mi = create_or_replace_asset("/Game/Materials", mi_name, unreal.MaterialInstanceConstant, unreal.MaterialInstanceConstantFactoryNew())
        MEL.set_material_instance_parent(mi, mat)
        for p_name, suf in [("AlbedoTex", "Albedo"), ("NormalTex", "Normal"), ("ORMTex", "ORM"), ("EmissiveTex", "Emissive")]:
            t = unreal.load_asset(f"/Game/Textures/T_{tex_set}_{suf}")
            if t:
                MEL.set_material_instance_texture_parameter_value(mi, p_name, t)
        MEL.set_material_instance_vector_parameter_value(mi, "BaseTint", unreal.LinearColor(*tint_rgb, 1.0))
        MEL.set_material_instance_scalar_parameter_value(mi, "RoughnessMul", r_mul)
        MEL.set_material_instance_scalar_parameter_value(mi, "MetallicMul", m_mul)
        MEL.set_material_instance_scalar_parameter_value(mi, "UVTile", uv_tile)
        MEL.update_material_instance(mi)
        EAL.save_asset(f"/Game/Materials/{mi_name}")


def build_floor_material():
    mat = create_or_replace_asset("/Game/Materials", "M_AetherFloor", unreal.Material, unreal.MaterialFactoryNew())
    uv = uv_tiler(mat, "UVTile", 10.0, -760, -100)
    alb = tex_sample_param(mat, "AlbedoTex", "/Game/Textures/T_WetMirrorFloor_Albedo", unreal.MaterialSamplerType.SAMPLERTYPE_COLOR, -480, -320)
    nrm = tex_sample_param(mat, "NormalTex", "/Game/Textures/T_WetMirrorFloor_Normal", unreal.MaterialSamplerType.SAMPLERTYPE_NORMAL, -480, -80)
    orm = tex_sample_param(mat, "ORMTex", "/Game/Textures/T_WetMirrorFloor_ORM", unreal.MaterialSamplerType.SAMPLERTYPE_MASKS, -480, 160)
    for node in (alb, nrm, orm):
        MEL.connect_material_expressions(uv, "", node, "UVs")

    tint = vec_param(mat, "FloorTint", 0.08, 0.08, 0.10, -220, -400)
    alb_mul = MEL.create_material_expression(mat, unreal.MaterialExpressionMultiply, -40, -320)
    MEL.connect_material_expressions(alb, "RGB", alb_mul, "A")
    MEL.connect_material_expressions(tint, "RGB", alb_mul, "B")
    MEL.connect_material_property(alb_mul, "", unreal.MaterialProperty.MP_BASE_COLOR)

    r_mul_p = scalar_param(mat, "RoughnessMul", 0.45, -220, 140)
    r_mul = MEL.create_material_expression(mat, unreal.MaterialExpressionMultiply, -40, 140)
    MEL.connect_material_expressions(orm, "G", r_mul, "A")
    MEL.connect_material_expressions(r_mul_p, "", r_mul, "B")
    MEL.connect_material_property(r_mul, "", unreal.MaterialProperty.MP_ROUGHNESS)

    metal_p = scalar_param(mat, "Metallic", 0.28, -220, 260)
    MEL.connect_material_property(metal_p, "", unreal.MaterialProperty.MP_METALLIC)
    MEL.connect_material_property(nrm, "RGB", unreal.MaterialProperty.MP_NORMAL)

    MEL.recompile_material(mat)
    EAL.save_asset("/Game/Materials/M_AetherFloor")


def build_hero_material():
    mat = create_or_replace_asset("/Game/Materials", "M_AetherHero", unreal.Material, unreal.MaterialFactoryNew())
    set_prop(mat, "used_with_skeletal_mesh", True)
    nrm = tex_sample_param(mat, "HeroNormal", "/Game/Characters/Mannequins/Textures/Quinn/T_Quinn_01_N", unreal.MaterialSamplerType.SAMPLERTYPE_NORMAL, -480, -120)
    mra = tex_sample_param(mat, "HeroMRA", "/Game/Characters/Mannequins/Textures/Quinn/T_Quinn_01_MRA", unreal.MaterialSamplerType.SAMPLERTYPE_LINEAR_COLOR, -480, 60)
    seam_uv = uv_tiler(mat, "SeamTile", 2.0, -760, 260)
    seam_tex = tex_sample_param(mat, "SeamTex", "/Game/Textures/T_KintsugiMarble_Emissive", unreal.MaterialSamplerType.SAMPLERTYPE_COLOR, -480, 260)
    MEL.connect_material_expressions(seam_uv, "", seam_tex, "UVs")

    base_col = vec_param(mat, "BaseTint", 0.05, 0.055, 0.065, -200, -340)
    metal_p = scalar_param(mat, "Metallic", 0.90, -240, -200)
    rough_p = scalar_param(mat, "Roughness", 0.55, -240, -80)
    metal_mul = MEL.create_material_expression(mat, unreal.MaterialExpressionMultiply, -40, -160)
    rough_mul = MEL.create_material_expression(mat, unreal.MaterialExpressionMultiply, -40, -20)
    MEL.connect_material_expressions(mra, "R", metal_mul, "A")
    MEL.connect_material_expressions(metal_p, "", metal_mul, "B")
    MEL.connect_material_expressions(mra, "G", rough_mul, "A")
    MEL.connect_material_expressions(rough_p, "", rough_mul, "B")

    MEL.connect_material_property(base_col, "RGB", unreal.MaterialProperty.MP_BASE_COLOR)
    MEL.connect_material_property(metal_mul, "", unreal.MaterialProperty.MP_METALLIC)
    MEL.connect_material_property(rough_mul, "", unreal.MaterialProperty.MP_ROUGHNESS)
    MEL.connect_material_property(mra, "B", unreal.MaterialProperty.MP_AMBIENT_OCCLUSION)
    MEL.connect_material_property(nrm, "RGB", unreal.MaterialProperty.MP_NORMAL)

    ems_col = vec_param(mat, "SeamColor", 1.0, 0.45, 0.10, -260, 340)
    ems_int = scalar_param(mat, "SeamIntensity", 6.0, -260, 460)
    fres = MEL.create_material_expression(mat, unreal.MaterialExpressionFresnel, -260, 600)
    set_prop(fres, "exponent", 4.5)
    rim_mul = MEL.create_material_expression(mat, unreal.MaterialExpressionMultiply, -80, 560)
    rim_pow = scalar_param(mat, "RimBoost", 0.22, -260, 720)
    MEL.connect_material_expressions(fres, "", rim_mul, "A")
    MEL.connect_material_expressions(rim_pow, "", rim_mul, "B")

    seam_add = MEL.create_material_expression(mat, unreal.MaterialExpressionAdd, -80, 240)
    MEL.connect_material_expressions(seam_tex, "RGB", seam_add, "A")
    MEL.connect_material_expressions(rim_mul, "", seam_add, "B")

    m1 = MEL.create_material_expression(mat, unreal.MaterialExpressionMultiply, 80, 300)
    m2 = MEL.create_material_expression(mat, unreal.MaterialExpressionMultiply, 240, 360)
    MEL.connect_material_expressions(seam_add, "", m1, "A")
    MEL.connect_material_expressions(ems_col, "RGB", m1, "B")
    MEL.connect_material_expressions(m1, "", m2, "A")
    MEL.connect_material_expressions(ems_int, "", m2, "B")
    MEL.connect_material_property(m2, "", unreal.MaterialProperty.MP_EMISSIVE_COLOR)

    MEL.recompile_material(mat)
    EAL.save_asset("/Game/Materials/M_AetherHero")


def spawn_actor(cls, label, loc, rot=unreal.Rotator(0, 0, 0), scale=unreal.Vector(1, 1, 1), tag=None):
    sub = unreal.get_editor_subsystem(unreal.EditorActorSubsystem)
    actor = sub.spawn_actor_from_class(cls, loc, rot)
    actor.set_actor_label(label)
    actor.set_actor_scale3d(scale)
    actor.tags = [tag or label]
    return actor


def set_prop(obj, name, val):
    try:
        obj.set_editor_property(name, val)
    except Exception as e:
        unreal.log_warning(f"AETHER: Property '{name}' on {type(obj).__name__}: {e}")


def build_poseable_hero_bp():
    EAL.make_directory("/Game/Blueprints")
    bp_path = "/Game/Blueprints/BP_AetherHero"
    if EAL.does_asset_exist(bp_path):
        EAL.delete_asset(bp_path)
    factory = unreal.BlueprintFactory()
    factory.set_editor_property("parent_class", unreal.Actor)
    bp = unreal.AssetToolsHelpers.get_asset_tools().create_asset("BP_AetherHero", "/Game/Blueprints", unreal.Blueprint, factory)

    sub_sys = unreal.get_engine_subsystem(unreal.SubobjectDataSubsystem)
    handles = sub_sys.k2_gather_subobject_data_for_blueprint(bp)
    params = unreal.AddNewSubobjectParams(
        parent_handle=handles[0],
        new_class=unreal.PoseableMeshComponent,
        blueprint_context=bp,
    )
    new_h, fail_reason = sub_sys.add_new_subobject(params)
    unreal.log(f"AETHER BP: Added PoseableMeshComponent (fail='{fail_reason}')")
    unreal.BlueprintEditorLibrary.compile_blueprint(bp)
    EAL.save_asset(bp_path)
    return bp


def build_stage_level(hero_bp):
    level_sub = unreal.get_editor_subsystem(unreal.LevelEditorSubsystem)
    EAL.make_directory("/Game/Maps")
    if EAL.does_asset_exist("/Game/Maps/AetherStage"):
        EAL.delete_asset("/Game/Maps/AetherStage")
    world = unreal.EditorLoadingAndSavingUtils.new_blank_map(False)
    _ = level_sub

    # 1. Volumetric Fog with pure black inscattering so the void stays #000000
    fog = spawn_actor(unreal.ExponentialHeightFog, "AetherFog", unreal.Vector(0, 0, 0))
    fc = fog.get_component_by_class(unreal.ExponentialHeightFogComponent)
    set_prop(fc, "fog_density", 0.017)
    set_prop(fc, "fog_height_falloff", 0.25)
    set_prop(fc, "fog_inscattering_luminance", unreal.LinearColor(0.0, 0.0, 0.0, 1.0))
    set_prop(fc, "enable_volumetric_fog", True)
    set_prop(fc, "volumetric_fog_scattering_distribution", 0.74)
    set_prop(fc, "volumetric_fog_albedo", unreal.Color(255, 255, 255, 255))
    set_prop(fc, "volumetric_fog_extinction_scale", 0.70)
    set_prop(fc, "volumetric_fog_distance", 9500.0)

    # 2. Unbound PostProcessVolume (Lumen GI & Reflections + Manual EV100 + AgX-style tone)
    ppv = spawn_actor(unreal.PostProcessVolume, "AetherPostProcess", unreal.Vector(0, 0, 0))
    set_prop(ppv, "unbound", True)
    s = ppv.get_editor_property("settings")
    set_prop(s, "override_auto_exposure_method", True)
    set_prop(s, "auto_exposure_method", unreal.AutoExposureMethod.AEM_MANUAL)
    set_prop(s, "override_auto_exposure_bias", True)
    set_prop(s, "auto_exposure_bias", 0.0)
    set_prop(s, "override_bloom_intensity", True)
    set_prop(s, "bloom_intensity", 0.35)
    set_prop(s, "override_bloom_threshold", True)
    set_prop(s, "bloom_threshold", 1.2)
    set_prop(s, "override_vignette_intensity", True)
    set_prop(s, "vignette_intensity", 0.42)
    set_prop(s, "override_dynamic_global_illumination_method", True)
    set_prop(s, "dynamic_global_illumination_method", unreal.DynamicGlobalIlluminationMethod.LUMEN)
    set_prop(s, "override_reflection_method", True)
    set_prop(s, "reflection_method", unreal.ReflectionMethod.LUMEN)
    set_prop(ppv, "settings", s)

    # 3. Flooded Mirror Obsidian Floor (220m x 220m, Movable for runtime material swaps)
    plane_mesh = unreal.load_asset("/Engine/BasicShapes/Plane")
    floor_mat = unreal.load_asset("/Game/Materials/M_AetherFloor")
    floor = spawn_actor(unreal.StaticMeshActor, "AetherFloor", unreal.Vector(0, 0, 0), unreal.Rotator(0, 0, 0), unreal.Vector(220, 220, 1))
    smc = floor.static_mesh_component
    set_prop(smc, "mobility", unreal.ComponentMobility.MOVABLE)
    smc.set_static_mesh(plane_mesh)
    smc.set_material(0, floor_mat)

    # 4. Hidden Skeletal Animation Driver (always runs calm MM_Idle — NEVER combat/punching!)
    hero_mesh = unreal.load_asset("/Game/Characters/Mannequins/Meshes/SKM_Quinn_Simple")
    hero_anim = unreal.load_asset("/Game/Characters/Mannequins/Anims/Unarmed/MM_Idle")
    hero_mat = unreal.load_asset("/Game/Materials/M_AetherHero")
    hero = spawn_actor(unreal.SkeletalMeshActor, "AetherHero", unreal.Vector(0, 0, -50000), unreal.Rotator(0, 0, -90), unreal.Vector(3.8, 3.8, 3.8))
    hero.set_actor_hidden_in_game(True)
    skc = hero.skeletal_mesh_component
    set_prop(skc, "mobility", unreal.ComponentMobility.MOVABLE)
    skc.set_skinned_asset_and_update(hero_mesh)
    for slot_idx in range(skc.get_num_materials()):
        skc.set_material(slot_idx, hero_mat)
    skc.set_update_animation_in_editor(True)
    skc.set_animation_mode(unreal.AnimationMode.ANIMATION_SINGLE_NODE)
    skc.play_animation(hero_anim, True)
    skc.set_play_rate(0.35)

    # 4b. Visible Poseable Hero Actor driven by mood choreography + skeletal breathing pose
    eas = unreal.get_editor_subsystem(unreal.EditorActorSubsystem)
    pose_actor = eas.spawn_actor_from_object(hero_bp, unreal.Vector(0, 0, 0), unreal.Rotator(0, 0, -90))
    pose_actor.set_actor_label("AetherHeroPoseable")
    pose_actor.set_actor_scale3d(unreal.Vector(3.8, 3.8, 3.8))
    pose_actor.tags = ["AetherHeroPoseable"]
    pmc = pose_actor.get_component_by_class(unreal.PoseableMeshComponent)
    if pmc:
        set_prop(pmc, "mobility", unreal.ComponentMobility.MOVABLE)
        pmc.set_skinned_asset_and_update(hero_mesh)
        for slot_idx in range(pmc.get_num_materials()):
            pmc.set_material(slot_idx, hero_mat)

    # 4c. Sculpted Octagonal Stage Plinth under Hero
    plinth_mesh = unreal.load_asset("/Game/Meshes/SM_HeroPlinth")
    plinth_mi = unreal.load_asset("/Game/Materials/MI_ObsidianPanel")
    plinth = spawn_actor(unreal.StaticMeshActor, "AetherPlinth", unreal.Vector(0, 0, -88), unreal.Rotator(0, 0, 0), unreal.Vector(1, 1, 1))
    psmc0 = plinth.static_mesh_component
    set_prop(psmc0, "mobility", unreal.ComponentMobility.MOVABLE)
    psmc0.set_static_mesh(plinth_mesh)
    psmc0.set_material(0, plinth_mi)

    # 5. 6 Movable Volumetric Spot/Rect Stage Lights
    for i in range(6):
        if i < 5:
            lt = spawn_actor(unreal.SpotLight, f"AetherLight_{i}", unreal.Vector(-1600, 0, 1200))
            lc = lt.get_component_by_class(unreal.SpotLightComponent)
            set_prop(lc, "mobility", unreal.ComponentMobility.MOVABLE)
            set_prop(lc, "intensity_units", unreal.LightUnits.CANDELAS)
            set_prop(lc, "intensity", 340000.0 if i == 0 else 0.0)
            set_prop(lc, "attenuation_radius", 8000.0)
            set_prop(lc, "outer_cone_angle", 32.0)
            set_prop(lc, "inner_cone_angle", 12.0)
            set_prop(lc, "volumetric_scattering_intensity", 8.0)
            set_prop(lc, "cast_volumetric_shadow", True)
        else:
            lt = spawn_actor(unreal.RectLight, f"AetherLight_{i}", unreal.Vector(0, 0, 1600))
            lc = lt.get_component_by_class(unreal.RectLightComponent)
            set_prop(lc, "mobility", unreal.ComponentMobility.MOVABLE)
            set_prop(lc, "intensity_units", unreal.LightUnits.CANDELAS)
            set_prop(lc, "intensity", 0.0)
            set_prop(lc, "attenuation_radius", 8000.0)
            set_prop(lc, "source_width", 1400.0)
            set_prop(lc, "source_height", 140.0)
            set_prop(lc, "volumetric_scattering_intensity", 3.0)

    # 6. Pre-spawned Pool of 48 Movable Architecture Actors for zero-hitch -game scene swaps
    cube_mesh = unreal.load_asset("/Engine/BasicShapes/Cube")
    arch_mi = unreal.load_asset("/Game/Materials/MI_ObsidianPanel")
    for i in range(48):
        pa = spawn_actor(
            unreal.StaticMeshActor,
            f"AetherArchPool_{i:02d}",
            unreal.Vector(0, 0, -50000),
            unreal.Rotator(0, 0, 0),
            unreal.Vector(1, 1, 1),
            tag="AetherArchPool",
        )
        psmc = pa.static_mesh_component
        set_prop(psmc, "mobility", unreal.ComponentMobility.MOVABLE)
        psmc.set_static_mesh(cube_mesh)
        psmc.set_material(0, arch_mi)
        pa.set_actor_hidden_in_game(True)

    # 7. CineCameraActor aimed low-angle up at the grounded Hero
    cam = spawn_actor(unreal.CineCameraActor, "AetherCam", unreal.Vector(1950, 0, 140))
    cc = cam.get_cine_camera_component()
    set_prop(cc, "current_focal_length", 21.0)
    set_prop(cc, "focus_settings", unreal.CameraFocusSettings(focus_method=unreal.CameraFocusMethod.DISABLE))
    cam.set_actor_rotation(unreal.MathLibrary.find_look_at_rotation(unreal.Vector(1950, 0, 140), unreal.Vector(0, 0, 320)), False)

    unreal.EditorLoadingAndSavingUtils.save_map(world, "/Game/Maps/AetherStage")
    unreal.log("AETHER: Saved /Game/Maps/AetherStage cleanly.")


def main():
    import_pbr_textures()
    build_meshes.build_all_meshes()
    build_arch_master_and_instances()
    build_floor_material()
    build_hero_material()
    hero_bp = build_poseable_hero_bp()
    build_stage_level(hero_bp)
    unreal.log("AETHER: Setup complete!")


if __name__ == "__main__":
    main()
