"""Applies any AetherSceneBlueprint JSON cleanly in BOTH standalone -game and Editor (AETHER v6.2).
Loads real Eve (or custom /Game/Heroes/<Name>/<Name>) directly onto visible AetherHero with
M_AetherEve MSM_SUBSURFACE material + real 9-clip Mixamo BlendSpace (BS_AetherPerformance)
inside a pure infinite volumetric void over the horizonless rippling obsidian mirror floor."""

import unreal

EVE_MESH_PATH = "/Game/Heroes/EveNative/Eve"
ANIM_DIR = "/Game/Anims/EveNative"
HERO_YAW_DEG = -90.0  # Mixamo FBX faces camera (+X) at -90 deg yaw


def get_active_world():
    w = unreal.find_object(None, "/Game/Maps/AetherStage.AetherStage")
    if w:
        return w
    try:
        ues = unreal.get_editor_subsystem(unreal.UnrealEditorSubsystem)
        if ues:
            return ues.get_editor_world()
    except Exception:
        pass
    return None


def find_actor_by_tag(world, cls, tag):
    if not world:
        return None
    arr = unreal.GameplayStatics.get_all_actors_of_class_with_tag(world, cls, tag)
    return arr[0] if arr else None


def set_prop(obj, name, val):
    try:
        obj.set_editor_property(name, val)
    except Exception:
        pass


def create_dmi(world, base_mat):
    return unreal.MaterialLibrary.create_dynamic_material_instance(world, base_mat)


def resolve_hero_mesh_path(model_name):
    key = str(model_name or "eve").strip()
    low = key.lower()
    if low in ("eve", "quinn", "eva", ""):
        return EVE_MESH_PATH
    if low == "nightshade":
        return "/Game/Heroes/Nightshade/Nightshade"
    if low == "vanguard":
        return "/Game/Heroes/Vanguard/Vanguard"
    if key.startswith("/Game/"):
        return key
    custom = f"/Game/Heroes/{key}/{key}"
    if unreal.load_asset(custom):
        return custom
    custom_flat = f"/Game/Heroes/{key}"
    if unreal.load_asset(custom_flat):
        return custom_flat
    return EVE_MESH_PATH


def make_eve_dmi(world, hero_spec):
    base = unreal.load_asset("/Game/Materials/M_AetherEve")
    if not base:
        return None
    dmi = create_dmi(world, base)
    mat_style = str(hero_spec.get("material", "native_cinema")).strip().lower()

    if mat_style == "native_cinema":
        dmi.set_scalar_parameter_value("DesaturateAmt", 0.0)
        dmi.set_scalar_parameter_value("TintBlend", 0.0)
        dmi.set_scalar_parameter_value("AlbedoGain", 1.25)
        dmi.set_scalar_parameter_value("RoughnessMul", 0.44)
        dmi.set_scalar_parameter_value("Metallic", 0.06)
        dmi.set_vector_parameter_value("SubsurfaceTint", unreal.LinearColor(1.0, 0.52, 0.36, 1.0))
        dmi.set_scalar_parameter_value("SubsurfaceWeight", 0.46)
        dmi.set_scalar_parameter_value("SubsurfaceOpacity", 0.22)
    elif mat_style == "obsidian_chrome":
        dmi.set_scalar_parameter_value("DesaturateAmt", 0.95)
        dmi.set_vector_parameter_value("BaseTint", unreal.LinearColor(0.16, 0.17, 0.21, 1.0))
        dmi.set_scalar_parameter_value("TintBlend", 0.92)
        dmi.set_scalar_parameter_value("AlbedoGain", 1.0)
        dmi.set_scalar_parameter_value("RoughnessMul", 0.24)
        dmi.set_scalar_parameter_value("Metallic", 0.88)
        dmi.set_scalar_parameter_value("SubsurfaceWeight", 0.0)
        dmi.set_scalar_parameter_value("SubsurfaceOpacity", 0.0)
    elif mat_style == "liquid_silver":
        dmi.set_scalar_parameter_value("DesaturateAmt", 1.0)
        dmi.set_vector_parameter_value("BaseTint", unreal.LinearColor(0.76, 0.80, 0.86, 1.0))
        dmi.set_scalar_parameter_value("TintBlend", 0.92)
        dmi.set_scalar_parameter_value("AlbedoGain", 1.05)
        dmi.set_scalar_parameter_value("RoughnessMul", 0.18)
        dmi.set_scalar_parameter_value("Metallic", 0.96)
        dmi.set_scalar_parameter_value("SubsurfaceWeight", 0.0)
        dmi.set_scalar_parameter_value("SubsurfaceOpacity", 0.0)
    else:  # cyber_porcelain (sculpted pearl-alabaster preserving face/suit micro-detail, zero blowout)
        dmi.set_scalar_parameter_value("DesaturateAmt", 0.85)
        dmi.set_vector_parameter_value("BaseTint", unreal.LinearColor(0.58, 0.56, 0.54, 1.0))
        dmi.set_scalar_parameter_value("TintBlend", 0.72)
        dmi.set_scalar_parameter_value("AlbedoGain", 0.88)
        dmi.set_scalar_parameter_value("RoughnessMul", 0.52)
        dmi.set_scalar_parameter_value("Metallic", 0.08)
        dmi.set_vector_parameter_value("SubsurfaceTint", unreal.LinearColor(0.95, 0.78, 0.68, 1.0))
        dmi.set_scalar_parameter_value("SubsurfaceWeight", 0.28)
        dmi.set_scalar_parameter_value("SubsurfaceOpacity", 0.16)
    return dmi


def apply_hero(world, hero_spec):
    hero = find_actor_by_tag(world, unreal.SkeletalMeshActor, "AetherHero")
    if not hero:
        return None, None, None, False, 320.0
    enabled = bool(hero_spec.get("enabled", True))
    hero.set_actor_hidden_in_game(not enabled)
    if not enabled:
        return hero, None, None, False, 320.0

    mesh_path = resolve_hero_mesh_path(hero_spec.get("model", "eve"))
    mesh = unreal.load_asset(mesh_path)
    hero_dmi = make_eve_dmi(world, hero_spec)
    skc = hero.skeletal_mesh_component
    set_prop(
        skc,
        "visibility_based_anim_tick_option",
        unreal.VisibilityBasedAnimTickOption.ALWAYS_TICK_POSE_AND_REFRESH_BONES,
    )
    if mesh:
        skc.set_skinned_asset_and_update(mesh)
    # Apply sculptural M_AetherEve finish for Eve (or keep native materials for Nightshade/Vanguard unless overridden)
    if hero_dmi and (mesh_path == EVE_MESH_PATH or str(hero_spec.get("material", "")) not in ("", "native")):
        for i in range(skc.get_num_materials()):
            skc.set_material(i, hero_dmi)

    # Auto-scale cleanly to ~3.2m monumental height with feet flush on obsidian water (Z=0)
    target_h = 320.0 * max(0.75, min(1.35, float(hero_spec.get("scale", 1.0)) if float(hero_spec.get("scale", 1.0)) <= 1.6 else 1.0))
    uniform_sc = 1.8
    ground_z = 0.0
    if mesh:
        b = mesh.get_bounds()
        full_h = max(b.box_extent.z * 2.0, 1.0)
        uniform_sc = target_h / full_h
        min_z_local = b.origin.z - b.box_extent.z
        ground_z = -(min_z_local * uniform_sc)

    yaw_deg = float(hero_spec.get("yaw", HERO_YAW_DEG))
    hero.set_actor_location_and_rotation(
        unreal.Vector(0.0, 0.0, ground_z),
        unreal.Rotator(0.0, 0.0, yaw_deg),
        False,
        False,
    )
    hero.set_actor_scale3d(unreal.Vector(uniform_sc, uniform_sc, uniform_sc))

    # Prefer bespoke AI-generated / video-to-mocap choreography (/Game/Anims/EveAI/*) first
    anim_req = str(hero_spec.get("anim", "melancholic_01")).strip()
    if anim_req.lower() in ("", "blendspace", "auto", "idle"):
        anim_req = "melancholic_01"
    clip = (
        unreal.load_asset(f"/Game/Anims/EveAI/{anim_req}")
        or unreal.load_asset(f"{ANIM_DIR}/{anim_req}")
        or unreal.load_asset(f"{ANIM_DIR}/Praying_4")
        or unreal.load_asset(f"/Game/Anims/Mixamo/{anim_req}")
    )
    skc.set_animation_mode(unreal.AnimationMode.ANIMATION_SINGLE_NODE)
    if clip:
        skc.play_animation(clip, True)
        skc.set_play_rate(max(0.45, min(1.25, float(hero_spec.get("anim_speed", 0.85)))))
        unreal.log(f"AETHER HERO: Playing choreography '{clip.get_path_name()}' on {mesh_path}")
    return hero, skc, hero_dmi, False, target_h


def apply_floor_fog_dust(world, floor_spec, fog_spec, hero_spec):
    floor_dmi = None
    floor = find_actor_by_tag(world, unreal.StaticMeshActor, "AetherFloor")
    if floor:
        style = str(floor_spec.get("style", "wet_obsidian")).lower()
        hidden = style == "void"
        floor.set_actor_hidden_in_game(hidden)
        if not hidden:
            base = unreal.load_asset("/Game/Materials/M_AetherFloor")
            if base:
                floor_dmi = create_dmi(world, base)
                raw_r = float(floor_spec.get("roughness", 0.030))
                clamped_r = max(0.018, min(0.065, raw_r))
                if style == "chrome":
                    floor_dmi.set_vector_parameter_value("FloorTint", unreal.LinearColor(0.28, 0.30, 0.34, 1.0))
                    floor_dmi.set_scalar_parameter_value("Metallic", 0.92)
                    floor_dmi.set_scalar_parameter_value("BaseRoughness", min(clamped_r, 0.035))
                else:
                    floor_dmi.set_vector_parameter_value("FloorTint", unreal.LinearColor(0.04, 0.042, 0.05, 1.0))
                    floor_dmi.set_scalar_parameter_value("Metallic", 0.25)
                    floor_dmi.set_scalar_parameter_value("BaseRoughness", clamped_r)
                floor_dmi.set_scalar_parameter_value("TileScaleCm", max(2.0, min(14.0, float(floor_spec.get("tile_scale", 4.2)))) * 100.0)
                floor_dmi.set_vector_parameter_value("Ripple0", unreal.LinearColor(10.0, 0.0, 0.0, 0.0))
                floor_dmi.set_vector_parameter_value("Ripple1", unreal.LinearColor(10.0, 0.0, 0.0, 0.0))
                floor.static_mesh_component.set_material(0, floor_dmi)

    fog = find_actor_by_tag(world, unreal.ExponentialHeightFog, "AetherFog")
    if fog:
        fc = fog.get_component_by_class(unreal.ExponentialHeightFogComponent)
        set_prop(fc, "fog_density", max(0.008, min(0.018, float(fog_spec.get("density", 0.015)))))
        set_prop(fc, "fog_height_falloff", max(0.18, min(0.50, float(fog_spec.get("height_falloff", 0.28)))))
        set_prop(fc, "volumetric_fog_scattering_distribution", max(0.65, min(0.88, float(fog_spec.get("scattering", 0.78)))))
        set_prop(fc, "volumetric_fog_extinction_scale", 0.85)
        set_prop(fc, "fog_inscattering_luminance", unreal.LinearColor(0.0, 0.0, 0.0, 1.0))

    ppv = find_actor_by_tag(world, unreal.PostProcessVolume, "AetherPostProcess")
    if ppv:
        s = ppv.get_editor_property("settings")
        set_prop(s, "auto_exposure_bias", 0.25)
        set_prop(s, "film_toe", 0.56)
        set_prop(s, "film_black_clip", 0.005)
        set_prop(s, "bloom_intensity", 0.28)
        set_prop(s, "bloom_threshold", 1.35)
        set_prop(ppv, "settings", s)

    dust_dmi = None
    dust_actor = find_actor_by_tag(world, unreal.StaticMeshActor, "AetherDustField")
    if dust_actor:
        d_base = unreal.load_asset("/Game/Materials/M_AetherDust")
        if d_base:
            dust_dmi = create_dmi(world, d_base)
            sc = hero_spec.get("seam_color", [0.78, 0.86, 1.0])
            dust_dmi.set_vector_parameter_value(
                "DustColor",
                unreal.LinearColor(sc[0] * 0.55 + 0.45, sc[1] * 0.55 + 0.45, sc[2] * 0.55 + 0.45, 1.0),
            )
            dust_dmi.set_scalar_parameter_value("DustIntensity", 1.9)
            dust_dmi.set_scalar_parameter_value("TimePhase", 0.0)
            dust_actor.static_mesh_component.set_material(0, dust_dmi)

    return floor_dmi, dust_dmi


def apply_void_ring(world, arch_spec):
    """Pure infinite void by default; only reveals single thin SM_KineticRing for eclipse_ring."""
    ring = find_actor_by_tag(world, unreal.StaticMeshActor, "AetherEclipseRing")
    if not ring:
        return None
    style = str(arch_spec.get("style", "void")).strip().lower()
    show_ring = style == "eclipse_ring"
    ring.set_actor_hidden_in_game(not show_ring)
    if show_ring:
        mi = unreal.load_asset("/Game/Materials/MI_BrushedSilver")
        if mi:
            dmi = create_dmi(world, mi)
            ec = arch_spec.get("emissive_color", [1.0, 0.48, 0.10])
            dmi.set_vector_parameter_value("EmissiveColor", unreal.LinearColor(float(ec[0]), float(ec[1]), float(ec[2]), 1.0))
            dmi.set_scalar_parameter_value("EmissiveIntensity", 1.25)
            ring.static_mesh_component.set_material(0, dmi)
            return dmi
    return None


def apply_lights(world, lights_spec):
    out_lights = []
    for i in range(8):
        is_rect = i == 5
        cls = unreal.RectLight if is_rect else unreal.SpotLight
        lt = find_actor_by_tag(world, cls, f"AetherLight_{i}")
        if not lt:
            continue
        lc = lt.get_component_by_class(unreal.RectLightComponent if is_rect else unreal.SpotLightComponent)
        if i < len(lights_spec):
            spec = lights_spec[i]
            pos = spec.get("pos", [-9.5, 0.0, 5.6])
            tgt = spec.get("target", [0.0, 0.0, 1.75])
            if float(pos[0]) > 1.8:
                set_prop(lc, "intensity", 0.0)
                continue

            p_vec = unreal.Vector(float(pos[0]) * 100.0, float(pos[1]) * 100.0, float(pos[2]) * 100.0)
            t_vec = unreal.Vector(float(tgt[0]) * 100.0, float(tgt[1]) * 100.0, float(tgt[2]) * 100.0)
            lt.set_actor_location_and_rotation(p_vec, unreal.MathLibrary.find_look_at_rotation(p_vec, t_vec), False, False)

            col = spec.get("color", [0.92, 0.96, 1.0])
            base_int = float(spec.get("intensity", 240000.0))
            set_prop(
                lc,
                "light_color",
                unreal.Color(
                    r=int(min(1.0, max(0.0, float(col[0]))) * 255),
                    g=int(min(1.0, max(0.0, float(col[1]))) * 255),
                    b=int(min(1.0, max(0.0, float(col[2]))) * 255),
                    a=255,
                ),
            )
            set_prop(lc, "intensity", base_int)
            set_prop(lc, "volumetric_scattering_intensity", min(3.8, max(0.2, float(spec.get("volumetric", 2.8)))))
            if not is_rect:
                cone = max(10.0, min(28.0, float(spec.get("cone_angle", 18.0))))
                set_prop(lc, "outer_cone_angle", cone)
                set_prop(lc, "inner_cone_angle", cone * 0.34)
            out_lights.append({
                "idx": i,
                "actor": lt,
                "comp": lc,
                "base_int": base_int,
                "pos": p_vec,
                "tgt": t_vec,
                "reactive": str(spec.get("reactive", "kick")),
            })
        else:
            set_prop(lc, "intensity", 0.0)
    return out_lights


def apply_camera_spec(world):
    cam = find_actor_by_tag(world, unreal.CineCameraActor, "AetherCam")
    if not cam:
        return None
    cc = cam.get_cine_camera_component()
    set_prop(cc, "filmback", unreal.CameraFilmbackSettings(sensor_width=36.0, sensor_height=20.25))
    return cam


def apply_hero_cloth(world, skc, hero_spec):
    """Attaches optional experimental silk cape (off by default to avoid floating flat-sheet artifacts)."""
    cloth = find_actor_by_tag(world, unreal.StaticMeshActor, "AetherCloth")
    enabled = bool(hero_spec.get("cloth", False))
    if cloth:
        cloth.set_actor_hidden_in_game(not enabled)
    if not skc or not enabled:
        return None
    cape_mesh = unreal.load_asset("/Game/Meshes/SM_AetherSilkCape")
    cloth_mat = unreal.load_asset("/Game/Materials/M_AetherSilkCloth")
    if not cape_mesh or not cloth_mat:
        return None

    if not cloth:
        cloth = unreal.EditorLevelLibrary.spawn_actor_from_class(
            unreal.StaticMeshActor, unreal.Vector(0, 0, 0), unreal.Rotator(0, 0, 0)
        ) if hasattr(unreal, "EditorLevelLibrary") else None
        if not cloth:
            # In standalone -game, spawn via GameplayStatics / World
            sub = unreal.get_editor_subsystem(unreal.EditorActorSubsystem) if hasattr(unreal, "EditorActorSubsystem") else None
            if sub:
                cloth = sub.spawn_actor_from_class(unreal.StaticMeshActor, unreal.Vector(0, 0, 0), unreal.Rotator(0, 0, 0))
    if not cloth:
        return None
    cloth.tags = ["AetherCloth"]
    smc = cloth.static_mesh_component
    set_prop(smc, "mobility", unreal.ComponentMobility.MOVABLE)
    set_prop(smc, "cast_shadow", True)
    smc.set_static_mesh(cape_mesh)

    dmi = create_dmi(world, cloth_mat)
    col = hero_spec.get("cloth_color") or hero_spec.get("seam_color", [0.18, 0.34, 0.72])
    # Dark obsidian-tinted silk (never blows out into a bright floating rectangle)
    dmi.set_vector_parameter_value("ClothColor", unreal.LinearColor(float(col[0]) * 0.14, float(col[1]) * 0.14, float(col[2]) * 0.14, 1.0))
    dmi.set_scalar_parameter_value("ClothTime", 0.0)
    dmi.set_scalar_parameter_value("WindStrength", 0.85)
    smc.set_material(0, dmi)

    # Attach to skc root (NOT Spine2's 90-deg rolled Mixamo frame) so cape ALWAYS drapes down with gravity
    cloth.attach_to_component(
        skc,
        unreal.Name("None"),
        unreal.AttachmentRule.SNAP_TO_TARGET,
        unreal.AttachmentRule.KEEP_RELATIVE,
        unreal.AttachmentRule.KEEP_RELATIVE,
        False,
    )
    # In Eve's mesh local frame (cm): +Y is forward, -Y is behind back, Z=112 is shoulder blades
    smc.set_relative_location_and_rotation(
        unreal.Vector(0.0, -14.0, 114.0),
        unreal.Rotator(0.0, 0.0, 0.0),
        False,
        False,
    )
    smc.set_relative_scale3d(unreal.Vector(0.82, 0.82, 0.85))
    return dmi


def apply_scene_blueprint(bp):
    world = get_active_world()
    hero_spec = bp.get("hero", {})
    hero, skc, hero_dmi, using_bs, hero_h = apply_hero(world, hero_spec)
    cloth_dmi = apply_hero_cloth(world, skc, hero_spec)
    floor_dmi, dust_dmi = apply_floor_fog_dust(world, bp.get("floor", {}), bp.get("fog", {}), hero_spec)
    ring_dmi = apply_void_ring(world, bp.get("architecture", {}))
    lights = apply_lights(world, bp.get("lights", []))
    cam = apply_camera_spec(world)
    return {
        "world": world,
        "bp": bp,
        "hero": hero,
        "skc": skc,
        "hero_dmi": hero_dmi,
        "cloth_dmi": cloth_dmi,
        "using_bs": using_bs,
        "hero_h": hero_h,
        "floor_dmi": floor_dmi,
        "dust_dmi": dust_dmi,
        "ring_dmi": ring_dmi,
        "lights": lights,
        "cam": cam,
    }
