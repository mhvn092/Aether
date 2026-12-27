"""Headless UE 5.8 setup for AETHER v6.2 (Pure Infinite Void + Eve + Real 9-Clip Mixamo BlendSpace).
Eliminates UE5 Quinn/Manny mannequins, PoseableMeshComponent offsets, and boxy background slabs."""

import os
import sys
import unreal

SCRIPTS_DIR = os.path.dirname(os.path.abspath(__file__))
if SCRIPTS_DIR not in sys.path:
    sys.path.insert(0, SCRIPTS_DIR)

MEL = unreal.MaterialEditingLibrary
EAL = unreal.EditorAssetLibrary
AT = unreal.AssetToolsHelpers.get_asset_tools()

EVE_MESH_PATH = "/Game/Heroes/Eve/Eve"
EVE_SKEL_PATH = "/Game/Heroes/Vanguard/Vanguard_Skeleton"
EVE_DIFF_PATH = "/Game/Heroes/Eve/SpacePirate_diffuse"
EVE_NORM_PATH = "/Game/Heroes/Eve/SpacePirate_normal"
EVE_SPEC_PATH = "/Game/Heroes/Eve/SpacePirate_specular"

BLENDSPACE_GRID = [
    (0.0, 0.0, "/Game/Anims/Mixamo/Sad_Idle"),
    (0.0, 50.0, "/Game/Anims/Mixamo/Praying_4"),
    (0.0, 100.0, "/Game/Anims/Mixamo/Magic_Heal"),
    (50.0, 0.0, "/Game/Anims/Mixamo/Agony"),
    (50.0, 50.0, "/Game/Anims/Mixamo/Spell_Casting"),
    (50.0, 100.0, "/Game/Anims/Mixamo/Standing_2H_Magic_Area_Attack_02"),
    (100.0, 0.0, "/Game/Anims/Mixamo/Roar"),
    (100.0, 50.0, "/Game/Anims/Mixamo/House_Dancing"),
    (100.0, 100.0, "/Game/Anims/Mixamo/House_Dancing_2"),
]


def set_prop(obj, name, val):
    try:
        obj.set_editor_property(name, val)
    except Exception as exc:
        unreal.log_warning(f"AETHER: Property '{name}' on {type(obj).__name__}: {exc}")


def create_or_replace_asset(path, name, asset_class, factory):
    full = f"{path}/{name}"
    if EAL.does_asset_exist(full):
        EAL.delete_asset(full)
    return AT.create_asset(name, path, asset_class, factory)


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


def vec_param(mat, name, r, g, b, x, y, a=1.0):
    node = MEL.create_material_expression(mat, unreal.MaterialExpressionVectorParameter, x, y)
    node.set_editor_property("parameter_name", name)
    node.set_editor_property("default_value", unreal.LinearColor(float(r), float(g), float(b), float(a)))
    return node


def build_eve_material():
    """High-detail MSM_SUBSURFACE shader preserving Eve's real face/hair/suit/finger normals."""
    # Ensure normal map uses TC_NORMALMAP & linear
    norm_tex = unreal.load_asset(EVE_NORM_PATH)
    if norm_tex:
        set_prop(norm_tex, "compression_settings", unreal.TextureCompressionSettings.TC_NORMALMAP)
        set_prop(norm_tex, "srgb", False)
        EAL.save_asset(EVE_NORM_PATH)

    mat = create_or_replace_asset("/Game/Materials", "M_AetherEve", unreal.Material, unreal.MaterialFactoryNew())
    set_prop(mat, "used_with_skeletal_mesh", True)
    set_prop(mat, "shading_model", unreal.MaterialShadingModel.MSM_SUBSURFACE)

    diff = tex_sample_param(mat, "HeroDiffuse", EVE_DIFF_PATH, unreal.MaterialSamplerType.SAMPLERTYPE_COLOR, -640, -340)
    nrm = tex_sample_param(mat, "HeroNormal", EVE_NORM_PATH, unreal.MaterialSamplerType.SAMPLERTYPE_NORMAL, -640, -80)
    spec = tex_sample_param(mat, "HeroSpec", EVE_SPEC_PATH, unreal.MaterialSamplerType.SAMPLERTYPE_COLOR, -640, 180)

    # Desaturate diffuse cleanly for sculptural cyber-porcelain while native_cinema keeps full color
    desat = MEL.create_material_expression(mat, unreal.MaterialExpressionDesaturation, -400, -280)
    desat_amt = scalar_param(mat, "DesaturateAmt", 0.85, -620, -460)
    MEL.connect_material_expressions(diff, "RGB", desat, "")
    MEL.connect_material_expressions(desat_amt, "", desat, "Fraction")

    base_tint = vec_param(mat, "BaseTint", 0.68, 0.66, 0.64, -400, -460)
    tint_mul = MEL.create_material_expression(mat, unreal.MaterialExpressionMultiply, -180, -300)
    MEL.connect_material_expressions(desat, "", tint_mul, "A")
    MEL.connect_material_expressions(base_tint, "RGB", tint_mul, "B")

    tint_blend = scalar_param(mat, "TintBlend", 0.72, -180, -480)
    base_lerp = MEL.create_material_expression(mat, unreal.MaterialExpressionLinearInterpolate, 20, -320)
    MEL.connect_material_expressions(diff, "RGB", base_lerp, "A")
    MEL.connect_material_expressions(tint_mul, "", base_lerp, "B")
    MEL.connect_material_expressions(tint_blend, "", base_lerp, "Alpha")

    # Lift dark areas slightly so face/suit stay sculpted under chiaroscuro rim light
    alb_lift = scalar_param(mat, "AlbedoGain", 1.15, 20, -180)
    base_out = MEL.create_material_expression(mat, unreal.MaterialExpressionMultiply, 200, -300)
    MEL.connect_material_expressions(base_lerp, "", base_out, "A")
    MEL.connect_material_expressions(alb_lift, "", base_out, "B")
    MEL.connect_material_property(base_out, "", unreal.MaterialProperty.MP_BASE_COLOR)

    # Roughness from specular map: Clamp((1.0 - Spec.R * 0.55) * RoughnessMul, 0.10, 0.85)
    sp_scale = MEL.create_material_expression(mat, unreal.MaterialExpressionConstant, -400, 140)
    set_prop(sp_scale, "r", 0.55)
    sp_mul = MEL.create_material_expression(mat, unreal.MaterialExpressionMultiply, -240, 180)
    MEL.connect_material_expressions(spec, "R", sp_mul, "A")
    MEL.connect_material_expressions(sp_scale, "", sp_mul, "B")
    one_m = MEL.create_material_expression(mat, unreal.MaterialExpressionOneMinus, -80, 180)
    MEL.connect_material_expressions(sp_mul, "", one_m, "")
    r_mul_p = scalar_param(mat, "RoughnessMul", 0.52, -80, 300)
    r_mul = MEL.create_material_expression(mat, unreal.MaterialExpressionMultiply, 80, 200)
    MEL.connect_material_expressions(one_m, "", r_mul, "A")
    MEL.connect_material_expressions(r_mul_p, "", r_mul, "B")
    r_clamp = MEL.create_material_expression(mat, unreal.MaterialExpressionClamp, 240, 200)
    set_prop(r_clamp, "min_default", 0.10)
    set_prop(r_clamp, "max_default", 0.85)
    MEL.connect_material_expressions(r_mul, "", r_clamp, "")
    MEL.connect_material_property(r_clamp, "", unreal.MaterialProperty.MP_ROUGHNESS)

    metal_p = scalar_param(mat, "Metallic", 0.08, -80, 420)
    MEL.connect_material_property(metal_p, "", unreal.MaterialProperty.MP_METALLIC)
    MEL.connect_material_property(nrm, "RGB", unreal.MaterialProperty.MP_NORMAL)

    # Physical Subsurface Scattering (zero unmasked Fresnel emissive)
    sss_tint = vec_param(mat, "SubsurfaceTint", 0.96, 0.84, 0.76, -220, 520)
    sss_w = scalar_param(mat, "SubsurfaceWeight", 0.42, -220, 660)
    sss_mul = MEL.create_material_expression(mat, unreal.MaterialExpressionMultiply, 20, 560)
    MEL.connect_material_expressions(sss_tint, "RGB", sss_mul, "A")
    MEL.connect_material_expressions(sss_w, "", sss_mul, "B")
    MEL.connect_material_property(sss_mul, "", unreal.MaterialProperty.MP_SUBSURFACE_COLOR)

    sss_op = scalar_param(mat, "SubsurfaceOpacity", 0.28, -220, 780)
    op_inv = MEL.create_material_expression(mat, unreal.MaterialExpressionOneMinus, 20, 780)
    MEL.connect_material_expressions(sss_op, "", op_inv, "")
    op_clamp = MEL.create_material_expression(mat, unreal.MaterialExpressionClamp, 200, 780)
    set_prop(op_clamp, "min_default", 0.25)
    set_prop(op_clamp, "max_default", 0.98)
    MEL.connect_material_expressions(op_inv, "", op_clamp, "")
    MEL.connect_material_property(op_clamp, "", unreal.MaterialProperty.MP_OPACITY)

    MEL.recompile_material(mat)
    EAL.save_asset("/Game/Materials/M_AetherEve")
    unreal.log("AETHER: Built /Game/Materials/M_AetherEve cleanly.")


def build_performance_blendspace():
    """Builds 2D 3x3 Mixamo mocap BlendSpace: X=Energy(0..100), Y=Valence(0..100)."""
    skel = unreal.load_asset(EVE_SKEL_PATH)
    eve_mesh = unreal.load_asset(EVE_MESH_PATH)
    if not skel:
        raise RuntimeError(f"Missing skeleton: {EVE_SKEL_PATH}")

    EAL.make_directory("/Game/Anims")
    factory = unreal.BlendSpaceFactoryNew()
    factory.set_editor_property("target_skeleton", skel)
    if eve_mesh:
        factory.set_editor_property("preview_skeletal_mesh", eve_mesh)

    bs = create_or_replace_asset("/Game/Anims", "BS_AetherPerformance", unreal.BlendSpace, factory)
    set_prop(bs, "loop", True)
    set_prop(bs, "interpolate_using_grid", True)
    set_prop(bs, "target_weight_interpolation_speed_per_sec", 1.15)
    set_prop(bs, "target_weight_interpolation_ease_in_out", True)

    p_energy = unreal.BlendParameter()
    p_energy.set_editor_property("display_name", "Energy")
    p_energy.set_editor_property("min", 0.0)
    p_energy.set_editor_property("max", 100.0)
    p_energy.set_editor_property("grid_num", 2)
    p_energy.set_editor_property("snap_to_grid", True)

    p_valence = unreal.BlendParameter()
    p_valence.set_editor_property("display_name", "Valence")
    p_valence.set_editor_property("min", 0.0)
    p_valence.set_editor_property("max", 100.0)
    p_valence.set_editor_property("grid_num", 2)
    p_valence.set_editor_property("snap_to_grid", True)

    p_unused = unreal.BlendParameter()
    p_unused.set_editor_property("display_name", "None")
    p_unused.set_editor_property("min", 0.0)
    p_unused.set_editor_property("max", 100.0)
    p_unused.set_editor_property("grid_num", 1)

    set_prop(bs, "blend_parameters", [p_energy, p_valence, p_unused])

    samples = []
    for ex, vy, anim_path in BLENDSPACE_GRID:
        seq = unreal.load_asset(anim_path)
        if not seq:
            unreal.log_warning(f"AETHER BS: Missing clip {anim_path}")
            continue
        samp = unreal.BlendSample()
        samp.set_editor_property("animation", seq)
        samp.set_editor_property("sample_value", unreal.Vector(ex, vy, 0.0))
        samp.set_editor_property("rate_scale", 1.0)
        samp.set_editor_property("include_in_analyse_all", False)
        samples.append(samp)

    set_prop(bs, "sample_data", samples)
    EAL.save_asset("/Game/Anims/BS_AetherPerformance")
    verified_count = len(bs.get_editor_property("sample_data"))
    unreal.log(f"AETHER BS: Saved /Game/Anims/BS_AetherPerformance with {verified_count} samples.")
    return bs


def spawn_actor(cls, label, loc, rot=unreal.Rotator(0, 0, 0), scale=unreal.Vector(1, 1, 1), tag=None):
    sub = unreal.get_editor_subsystem(unreal.EditorActorSubsystem)
    actor = sub.spawn_actor_from_class(cls, loc, rot)
    actor.set_actor_label(label)
    actor.set_actor_scale3d(scale)
    actor.tags = [tag or label]
    return actor


def build_stage_level(bs_asset):
    EAL.make_directory("/Game/Maps")
    if EAL.does_asset_exist("/Game/Maps/AetherStage"):
        EAL.delete_asset("/Game/Maps/AetherStage")
    world = unreal.EditorLoadingAndSavingUtils.new_blank_map(False)

    # 1. Pure Infinite Black Volumetric Fog (#000000 void, crisp diagonal beam scatter)
    fog = spawn_actor(unreal.ExponentialHeightFog, "AetherFog", unreal.Vector(0, 0, 0))
    fc = fog.get_component_by_class(unreal.ExponentialHeightFogComponent)
    set_prop(fc, "fog_density", 0.015)
    set_prop(fc, "fog_height_falloff", 0.28)
    set_prop(fc, "fog_inscattering_luminance", unreal.LinearColor(0.0, 0.0, 0.0, 1.0))
    set_prop(fc, "enable_volumetric_fog", True)
    set_prop(fc, "volumetric_fog_scattering_distribution", 0.78)
    set_prop(fc, "volumetric_fog_albedo", unreal.Color(255, 255, 255, 255))
    set_prop(fc, "volumetric_fog_extinction_scale", 0.85)
    set_prop(fc, "volumetric_fog_distance", 9000.0)

    # 2. Unbound PostProcessVolume (AgX black clamp + Lumen GI & Reflections + subtle film finish)
    ppv = spawn_actor(unreal.PostProcessVolume, "AetherPostProcess", unreal.Vector(0, 0, 0))
    set_prop(ppv, "unbound", True)
    s = ppv.get_editor_property("settings")
    set_prop(s, "override_auto_exposure_method", True)
    set_prop(s, "auto_exposure_method", unreal.AutoExposureMethod.AEM_MANUAL)
    set_prop(s, "override_auto_exposure_bias", True)
    set_prop(s, "auto_exposure_bias", 0.25)
    set_prop(s, "override_film_toe", True)
    set_prop(s, "film_toe", 0.56)
    set_prop(s, "override_film_slope", True)
    set_prop(s, "film_slope", 0.90)
    set_prop(s, "override_film_shoulder", True)
    set_prop(s, "film_shoulder", 0.26)
    set_prop(s, "override_film_black_clip", True)
    set_prop(s, "film_black_clip", 0.005)
    set_prop(s, "override_color_contrast", True)
    set_prop(s, "color_contrast", unreal.Vector4(1.04, 1.04, 1.04, 1.0))
    set_prop(s, "override_color_contrast_shadows", True)
    set_prop(s, "color_contrast_shadows", unreal.Vector4(1.08, 1.08, 1.08, 1.0))
    set_prop(s, "override_bloom_intensity", True)
    set_prop(s, "bloom_intensity", 0.28)
    set_prop(s, "override_bloom_threshold", True)
    set_prop(s, "bloom_threshold", 1.35)
    set_prop(s, "override_vignette_intensity", True)
    set_prop(s, "vignette_intensity", 0.48)
    set_prop(s, "override_film_grain_intensity", True)
    set_prop(s, "film_grain_intensity", 0.14)
    set_prop(s, "override_scene_fringe_intensity", True)
    set_prop(s, "scene_fringe_intensity", 0.25)
    set_prop(s, "override_dynamic_global_illumination_method", True)
    set_prop(s, "dynamic_global_illumination_method", unreal.DynamicGlobalIlluminationMethod.LUMEN)
    set_prop(s, "override_reflection_method", True)
    set_prop(s, "reflection_method", unreal.ReflectionMethod.LUMEN)
    set_prop(ppv, "settings", s)

    # 3. Horizonless Rippling Obsidian Mirror Floor (220m x 220m)
    plane_mesh = unreal.load_asset("/Engine/BasicShapes/Plane")
    floor_mat = unreal.load_asset("/Game/Materials/M_AetherFloor")
    floor = spawn_actor(unreal.StaticMeshActor, "AetherFloor", unreal.Vector(0, 0, 0), unreal.Rotator(0, 0, 0), unreal.Vector(220, 220, 1))
    f_smc = floor.static_mesh_component
    set_prop(f_smc, "mobility", unreal.ComponentMobility.MOVABLE)
    f_smc.set_static_mesh(plane_mesh)
    if floor_mat:
        f_smc.set_material(0, floor_mat)

    # 4. Directly Visible Real Eve SkeletalMeshActor (NO mannequin, NO PoseableMeshComponent)
    eve_mesh = unreal.load_asset(EVE_MESH_PATH)
    eve_mat = unreal.load_asset("/Game/Materials/M_AetherEve")
    hero = spawn_actor(unreal.SkeletalMeshActor, "AetherHero", unreal.Vector(0, 0, 0), unreal.Rotator(0, 0, 90), unreal.Vector(1.8, 1.8, 1.8))
    skc = hero.skeletal_mesh_component
    set_prop(skc, "mobility", unreal.ComponentMobility.MOVABLE)
    set_prop(
        skc,
        "visibility_based_anim_tick_option",
        unreal.VisibilityBasedAnimTickOption.ALWAYS_TICK_POSE_AND_REFRESH_BONES,
    )
    if eve_mesh:
        skc.set_skinned_asset_and_update(eve_mesh)
        if eve_mat:
            for i in range(skc.get_num_materials()):
                skc.set_material(i, eve_mat)
    if bs_asset:
        skc.set_animation_mode(unreal.AnimationMode.ANIMATION_SINGLE_NODE)
        skc.override_animation_data(bs_asset, True, True, 0.0, 1.0)

    # 5. Optional single thin Eclipse Ring (hidden by default in pure void mode)
    ring_mesh = unreal.load_asset("/Game/Meshes/SM_KineticRing")
    ring_mi = unreal.load_asset("/Game/Materials/MI_BrushedSilver")
    if ring_mesh:
        ring = spawn_actor(unreal.StaticMeshActor, "AetherEclipseRing", unreal.Vector(-260, 0, 210), unreal.Rotator(0, 0, 0), unreal.Vector(0.75, 0.75, 0.75))
        r_smc = ring.static_mesh_component
        set_prop(r_smc, "mobility", unreal.ComponentMobility.MOVABLE)
        r_smc.set_static_mesh(ring_mesh)
        if ring_mi:
            r_smc.set_material(0, ring_mi)
        ring.set_actor_hidden_in_game(True)

    # 5b. Flowing backlit silk cape attached in scene_builder.py to Eve's Spine2 (saved so -game finds it!)
    cape_mesh = unreal.load_asset("/Game/Meshes/SM_AetherSilkCape")
    cloth_mat = unreal.load_asset("/Game/Materials/M_AetherSilkCloth")
    if cape_mesh:
        cloth = spawn_actor(unreal.StaticMeshActor, "AetherCloth", unreal.Vector(0, -10, 120), unreal.Rotator(0, 0, 0), unreal.Vector(1.0, 1.0, 1.0))
        c_smc = cloth.static_mesh_component
        set_prop(c_smc, "mobility", unreal.ComponentMobility.MOVABLE)
        set_prop(c_smc, "cast_shadow", True)
        c_smc.set_static_mesh(cape_mesh)
        if cloth_mat:
            c_smc.set_material(0, cloth_mat)

    # 6. Soft Gaussian Bokeh Micro-Dust Field
    dust_mesh = unreal.load_asset("/Game/Meshes/SM_VolumetricDust")
    dust_mat = unreal.load_asset("/Game/Materials/M_AetherDust")
    if dust_mesh:
        dust_actor = spawn_actor(unreal.StaticMeshActor, "AetherDustField", unreal.Vector(0, 0, 0))
        d_smc = dust_actor.static_mesh_component
        set_prop(d_smc, "mobility", unreal.ComponentMobility.MOVABLE)
        set_prop(d_smc, "cast_shadow", False)
        d_smc.set_static_mesh(dust_mesh)
        if dust_mat:
            d_smc.set_material(0, dust_mat)

    # 7. Pure Void 8-Fixture Concert Lighting Plot (zero boxy slabs blocking beams)
    light_defs = [
        # (idx, kind, pos_cm, tgt_cm, intensity_cd, outer_cone, inner_cone, vol, cast_vol_shadow)
        (0, "spot", (-750, 0, 760), (0, 0, 140), 240000.0, 24.0, 7.0, 3.0, True),
        (1, "spot", (-350, -580, 980), (0, 0, 140), 185000.0, 26.0, 8.0, 3.4, True),
        (2, "spot", (-350, 580, 980), (0, 0, 140), 185000.0, 26.0, 8.0, 3.4, True),
        (3, "spot", (-150, -1550, 1600), (50, 60, 0), 520000.0, 16.0, 5.0, 3.8, True),
        (4, "spot", (-150, 1550, 1600), (50, -60, 0), 520000.0, 16.0, 5.0, 3.8, True),
        # Soft overhead Caravaggio key sculpting Eve's real face, cheekbones, and hands
        (5, "rect", (180, 0, 780), (0, 0, 185), 80000.0, 0.0, 0.0, 1.6, False),
        (6, "spot", (-380, -380, 95), (0, 0, 185), 85000.0, 24.0, 6.0, 1.8, False),
        (7, "spot", (-380, 380, 95), (0, 0, 185), 85000.0, 24.0, 6.0, 1.8, False),
    ]
    for idx, kind, pos, tgt, inten, outer, inner, vol, cvs in light_defs:
        p_vec = unreal.Vector(*pos)
        t_vec = unreal.Vector(*tgt)
        rot = unreal.MathLibrary.find_look_at_rotation(p_vec, t_vec)
        if kind == "rect":
            lt = spawn_actor(unreal.RectLight, f"AetherLight_{idx}", p_vec, rot)
            lc = lt.get_component_by_class(unreal.RectLightComponent)
            set_prop(lc, "mobility", unreal.ComponentMobility.MOVABLE)
            set_prop(lc, "intensity_units", unreal.LightUnits.CANDELAS)
            set_prop(lc, "intensity", inten)
            set_prop(lc, "attenuation_radius", 6500.0)
            set_prop(lc, "source_width", 360.0)
            set_prop(lc, "source_height", 140.0)
            set_prop(lc, "barn_door_angle", 28.0)
            set_prop(lc, "barn_door_length", 45.0)
            set_prop(lc, "volumetric_scattering_intensity", vol)
        else:
            lt = spawn_actor(unreal.SpotLight, f"AetherLight_{idx}", p_vec, rot)
            lc = lt.get_component_by_class(unreal.SpotLightComponent)
            set_prop(lc, "mobility", unreal.ComponentMobility.MOVABLE)
            set_prop(lc, "intensity_units", unreal.LightUnits.CANDELAS)
            set_prop(lc, "intensity", inten)
            set_prop(lc, "attenuation_radius", 7500.0)
            set_prop(lc, "outer_cone_angle", outer)
            set_prop(lc, "inner_cone_angle", inner)
            set_prop(lc, "volumetric_scattering_intensity", vol)
            set_prop(lc, "cast_volumetric_shadow", cvs)

    # 8. Full-Frame Cinema Camera aimed cleanly at 3.2m Eve
    cam = spawn_actor(unreal.CineCameraActor, "AetherCam", unreal.Vector(820, 0, 120))
    cc = cam.get_cine_camera_component()
    set_prop(cc, "filmback", unreal.CameraFilmbackSettings(sensor_width=36.0, sensor_height=20.25))
    set_prop(cc, "current_focal_length", 24.0)
    set_prop(cc, "current_aperture", 2.8)
    set_prop(
        cc,
        "focus_settings",
        unreal.CameraFocusSettings(
            focus_method=unreal.CameraFocusMethod.MANUAL,
            manual_focus_distance=825.0,
        ),
    )
    cam.set_actor_rotation(
        unreal.MathLibrary.find_look_at_rotation(unreal.Vector(820, 0, 120), unreal.Vector(0, 0, 165)),
        False,
    )

    unreal.EditorLoadingAndSavingUtils.save_map(world, "/Game/Maps/AetherStage")
    unreal.log("AETHER: Saved v6.2 pure-void Eve + BlendSpace /Game/Maps/AetherStage cleanly.")


def build_silk_cloth_material():
    """Backlit translucent two-sided silk shader with smooth WPO fan-out, back arch & audio-reactive wind."""
    mat = create_or_replace_asset("/Game/Materials", "M_AetherSilkCloth", unreal.Material, unreal.MaterialFactoryNew())
    set_prop(mat, "two_sided", True)
    set_prop(mat, "shading_model", unreal.MaterialShadingModel.MSM_SUBSURFACE)

    cloth_col = vec_param(mat, "ClothColor", 0.05, 0.07, 0.14, -500, -260)
    MEL.connect_material_property(cloth_col, "RGB", unreal.MaterialProperty.MP_BASE_COLOR)
    sss_mul = MEL.create_material_expression(mat, unreal.MaterialExpressionMultiply, -240, -140)
    sss_gain = MEL.create_material_expression(mat, unreal.MaterialExpressionConstant, -460, -80)
    set_prop(sss_gain, "r", 0.30)
    MEL.connect_material_expressions(cloth_col, "RGB", sss_mul, "A")
    MEL.connect_material_expressions(sss_gain, "", sss_mul, "B")
    MEL.connect_material_property(sss_mul, "", unreal.MaterialProperty.MP_SUBSURFACE_COLOR)

    r_p = scalar_param(mat, "Roughness", 0.48, -240, 20)
    m_p = scalar_param(mat, "Metallic", 0.24, -240, 120)
    MEL.connect_material_property(r_p, "", unreal.MaterialProperty.MP_ROUGHNESS)
    MEL.connect_material_property(m_p, "", unreal.MaterialProperty.MP_METALLIC)

    # Pin shoulders (V=0 -> 0) and drape downward with silk pleat folds & wind ripple
    t_p = scalar_param(mat, "ClothTime", 0.0, -760, 320)
    w_p = scalar_param(mat, "WindStrength", 1.0, -760, 420)
    uv = MEL.create_material_expression(mat, unreal.MaterialExpressionTextureCoordinate, -760, 220)
    custom = MEL.create_material_expression(mat, unreal.MaterialExpressionCustom, -420, 300)
    set_prop(custom, "output_type", unreal.CustomMaterialOutputType.CMOT_FLOAT3)
    set_prop(
        custom,
        "code",
        "float u = UV.x - 0.5;\n"
        "float v = saturate(UV.y);\n"
        "float pin = v * v;\n"
        "float flare_x = u * (-18.0 + v * 58.0);\n"
        "float pleats = sin(u * 25.13) * 3.8 * (0.35 + 0.65 * v);\n"
        "float arch_y = -(2.0 + 18.0 * v + 10.0 * sin(v * 3.14159)) * (0.65 + 0.35 * Wind);\n"
        "float w1 = sin(UV.x * 6.0 + v * 6.2 - T * 2.3) * 9.5;\n"
        "float w2 = sin(UV.x * 11.3 - v * 4.6 - T * 1.6) * 4.2;\n"
        "float ripple_y = (w1 + w2) * pin * Wind + pleats;\n"
        "float ripple_x = cos(v * 4.8 - T * 1.8 + UV.x * 3.2) * 5.0 * pin * Wind;\n"
        "float lift_z = abs(w1) * 0.25 * pin * Wind;\n"
        "return float3(flare_x + ripple_x, arch_y + ripple_y, lift_z);",
    )
    in_uv = unreal.CustomInput()
    in_uv.set_editor_property("input_name", "UV")
    in_t = unreal.CustomInput()
    in_t.set_editor_property("input_name", "T")
    in_w = unreal.CustomInput()
    in_w.set_editor_property("input_name", "Wind")
    set_prop(custom, "inputs", [in_uv, in_t, in_w])
    MEL.connect_material_expressions(uv, "", custom, "UV")
    MEL.connect_material_expressions(t_p, "", custom, "T")
    MEL.connect_material_expressions(w_p, "", custom, "Wind")
    MEL.connect_material_property(custom, "", unreal.MaterialProperty.MP_WORLD_POSITION_OFFSET)

    MEL.recompile_material(mat)
    EAL.save_asset("/Game/Materials/M_AetherSilkCloth")
    unreal.log("AETHER: Built /Game/Materials/M_AetherSilkCloth cleanly.")


def main():
    build_eve_material()
    build_silk_cloth_material()
    bs = build_performance_blendspace()
    build_stage_level(bs)
    unreal.log("AETHER: Setup complete!")


if __name__ == "__main__":
    main()
