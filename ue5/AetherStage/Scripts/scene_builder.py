"""Applies any AetherSceneBlueprint JSON cleanly in BOTH standalone -game and Editor."""

import math
import unreal

MAT_MAP = {
    "basalt": "/Game/Materials/MI_Basalt",
    "obsidian_panel": "/Game/Materials/MI_ObsidianPanel",
    "kintsugi": "/Game/Materials/MI_Kintsugi",
    "obsidian_chrome": "/Game/Materials/MI_ObsidianPanel",
    "liquid_chrome": "/Game/Materials/MI_LiquidChrome",
}

HERO_MESHES = {
    "quinn": "/Game/Characters/Mannequins/Meshes/SKM_Quinn_Simple",
    "manny": "/Game/Characters/Mannequins/Meshes/SKM_Manny_Simple",
}

HERO_ANIMS = {
    "idle": "/Game/Characters/Mannequins/Anims/Unarmed/MM_Idle",
    "walk": "/Game/Characters/Mannequins/Anims/Unarmed/Walk/MF_Unarmed_Walk_Fwd",
}


def resolve_hero_mesh_path(model_name):
    key = (model_name or "quinn").strip()
    if key.lower() in HERO_MESHES:
        return HERO_MESHES[key.lower()]
    if key.startswith("/Game/"):
        return key
    custom_path = f"/Game/Heroes/{key}"
    if unreal.load_asset(custom_path) is not None:
        return custom_path
    return HERO_MESHES["quinn"]


def get_active_world():
    # Works in standalone -game mode!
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


def get_arch_pool(world):
    if not world:
        return []
    arr = list(unreal.GameplayStatics.get_all_actors_of_class_with_tag(world, unreal.StaticMeshActor, "AetherArchPool"))
    arr.sort(key=lambda a: a.get_name())
    return arr


def set_prop(obj, name, val):
    try:
        obj.set_editor_property(name, val)
    except Exception:
        pass


def create_dmi(world, base_mat):
    return unreal.MaterialLibrary.create_dynamic_material_instance(world, base_mat)


def make_hero_dmi(world, hero_spec):
    base = unreal.load_asset("/Game/Materials/M_AetherHero")
    dmi = create_dmi(world, base)
    mat_style = hero_spec.get("material", "obsidian_chrome")
    if mat_style == "liquid_chrome":
        dmi.set_vector_parameter_value("BaseTint", unreal.LinearColor(0.55, 0.58, 0.62, 1.0))
        dmi.set_scalar_parameter_value("Metallic", 1.0)
        dmi.set_scalar_parameter_value("Roughness", 0.08)
        seam_tex = unreal.load_asset("/Game/Textures/T_ObsidianPanel_Emissive")
    elif mat_style == "basalt":
        dmi.set_vector_parameter_value("BaseTint", unreal.LinearColor(0.06, 0.06, 0.07, 1.0))
        dmi.set_scalar_parameter_value("Metallic", 0.35)
        dmi.set_scalar_parameter_value("Roughness", 0.32)
        seam_tex = unreal.load_asset("/Game/Textures/T_Basalt_Emissive")
    elif mat_style == "kintsugi":
        dmi.set_vector_parameter_value("BaseTint", unreal.LinearColor(0.03, 0.03, 0.04, 1.0))
        dmi.set_scalar_parameter_value("Metallic", 0.75)
        dmi.set_scalar_parameter_value("Roughness", 0.14)
        seam_tex = unreal.load_asset("/Game/Textures/T_KintsugiMarble_Emissive")
    else:
        dmi.set_vector_parameter_value("BaseTint", unreal.LinearColor(0.04, 0.045, 0.055, 1.0))
        dmi.set_scalar_parameter_value("Metallic", 0.92)
        dmi.set_scalar_parameter_value("Roughness", 0.15)
        seam_tex = unreal.load_asset("/Game/Textures/T_KintsugiMarble_Emissive")
    if seam_tex:
        dmi.set_texture_parameter_value("SeamTex", seam_tex)
    sc = hero_spec.get("seam_color", [1.0, 0.45, 0.10])
    dmi.set_vector_parameter_value("SeamColor", unreal.LinearColor(sc[0], sc[1], sc[2], 1.0))
    dmi.set_scalar_parameter_value("SeamIntensity", float(hero_spec.get("seam_intensity", 6.0)))
    return dmi


def apply_hero(world, hero_spec):
    hero_driver = find_actor_by_tag(world, unreal.SkeletalMeshActor, "AetherHero")
    pose_actor = find_actor_by_tag(world, unreal.Actor, "AetherHeroPoseable")
    plinth = find_actor_by_tag(world, unreal.StaticMeshActor, "AetherPlinth")
    enabled = bool(hero_spec.get("enabled", True))
    if hero_driver:
        hero_driver.set_actor_hidden_in_game(True)  # Always hidden animation pose source
    if pose_actor:
        pose_actor.set_actor_hidden_in_game(not enabled)
    elif hero_driver:
        hero_driver.set_actor_hidden_in_game(not enabled)
    if plinth:
        plinth.set_actor_hidden_in_game(not enabled)
    if not enabled:
        return None

    mesh_path = resolve_hero_mesh_path(hero_spec.get("model", "quinn"))
    mesh = unreal.load_asset(mesh_path)
    dmi = make_hero_dmi(world, hero_spec)

    if hero_driver:
        skc = hero_driver.skeletal_mesh_component
        set_prop(
            skc,
            "visibility_based_anim_tick_option",
            unreal.VisibilityBasedAnimTickOption.ALWAYS_TICK_POSE_AND_REFRESH_BONES,
        )
        if mesh:
            skc.set_skinned_asset_and_update(mesh)
        for i in range(skc.get_num_materials()):
            skc.set_material(i, dmi)
        anim_key = "walk" if hero_spec.get("anim") == "walk" else "idle"
        anim = unreal.load_asset(HERO_ANIMS[anim_key])
        if anim:
            skc.set_animation_mode(unreal.AnimationMode.ANIMATION_SINGLE_NODE)
            skc.play_animation(anim, True)
            skc.set_play_rate(max(0.15, min(0.65, float(hero_spec.get("anim_speed", 0.35)))))

    sc = float(hero_spec.get("scale", 3.8))
    hz = max(0.0, float(hero_spec.get("height", 0.0)))
    target_actor = pose_actor if pose_actor else hero_driver
    if pose_actor:
        pmc = pose_actor.get_component_by_class(unreal.PoseableMeshComponent)
        if pmc:
            if mesh:
                pmc.set_skinned_asset_and_update(mesh)
            for i in range(pmc.get_num_materials()):
                pmc.set_material(i, dmi)
            if hero_driver:
                pmc.copy_pose_from_skeletal_component(hero_driver.skeletal_mesh_component)
    if target_actor:
        target_actor.set_actor_location_and_rotation(
            unreal.Vector(0, 0, hz), unreal.Rotator(0.0, 0.0, -90.0), False, False
        )
        target_actor.set_actor_scale3d(unreal.Vector(sc, sc, sc))
    if plinth:
        plinth.set_actor_location_and_rotation(unreal.Vector(0, 0, -88.0), unreal.Rotator(0, 0, 0), False, False)
        plinth_mat = unreal.load_asset("/Game/Materials/MI_ObsidianPanel")
        if plinth_mat:
            p_dmi = create_dmi(world, plinth_mat)
            sc_col = hero_spec.get("seam_color", [1.0, 0.45, 0.10])
            p_dmi.set_vector_parameter_value("EmissiveColor", unreal.LinearColor(sc_col[0], sc_col[1], sc_col[2], 1.0))
            p_dmi.set_scalar_parameter_value("EmissiveIntensity", 1.2)
            plinth.static_mesh_component.set_material(0, p_dmi)
    return dmi


def apply_floor_and_fog(world, floor_spec, fog_spec):
    floor = find_actor_by_tag(world, unreal.StaticMeshActor, "AetherFloor")
    if floor:
        style = floor_spec.get("style", "wet_obsidian")
        hidden = style == "void"
        floor.set_actor_hidden_in_game(hidden)
        if not hidden:
            base = unreal.load_asset("/Game/Materials/M_AetherFloor")
            dmi = create_dmi(world, base)
            if style == "chrome":
                dmi.set_vector_parameter_value("FloorTint", unreal.LinearColor(0.55, 0.58, 0.62, 1.0))
                dmi.set_scalar_parameter_value("Metallic", 0.96)
                dmi.set_scalar_parameter_value("RoughnessMul", 0.16)
            elif style == "basalt":
                dmi.set_vector_parameter_value("FloorTint", unreal.LinearColor(0.14, 0.14, 0.16, 1.0))
                dmi.set_scalar_parameter_value("Metallic", 0.15)
                dmi.set_scalar_parameter_value("RoughnessMul", 0.85)
            else:
                dmi.set_vector_parameter_value("FloorTint", unreal.LinearColor(0.08, 0.08, 0.10, 1.0))
                dmi.set_scalar_parameter_value("Metallic", 0.30)
                dmi.set_scalar_parameter_value("RoughnessMul", float(floor_spec.get("roughness", 0.06)) * 6.5)
            dmi.set_scalar_parameter_value("UVTile", float(floor_spec.get("tile_scale", 8.0)))
            floor.static_mesh_component.set_material(0, dmi)

    fog = find_actor_by_tag(world, unreal.ExponentialHeightFog, "AetherFog")
    if fog:
        fc = fog.get_component_by_class(unreal.ExponentialHeightFogComponent)
        set_prop(fc, "fog_density", float(fog_spec.get("density", 0.018)))
        set_prop(fc, "fog_height_falloff", float(fog_spec.get("height_falloff", 0.25)))
        set_prop(fc, "volumetric_fog_scattering_distribution", float(fog_spec.get("scattering", 0.74)))


def apply_lights(world, lights_spec):
    out_lights = []
    for i in range(6):
        is_rect = i == 5
        cls = unreal.RectLight if is_rect else unreal.SpotLight
        lt = find_actor_by_tag(world, cls, f"AetherLight_{i}")
        if not lt:
            continue
        lc = lt.get_component_by_class(unreal.RectLightComponent if is_rect else unreal.SpotLightComponent)
        if i < len(lights_spec):
            spec = lights_spec[i]
            pos = spec.get("pos", [-16.0, 0.0, 12.0])
            tgt = spec.get("target", [0.0, 0.0, 4.0])
            p_vec = unreal.Vector(pos[0] * 100.0, pos[1] * 100.0, pos[2] * 100.0)
            t_vec = unreal.Vector(tgt[0] * 100.0, tgt[1] * 100.0, tgt[2] * 100.0)
            lt.set_actor_location_and_rotation(p_vec, unreal.MathLibrary.find_look_at_rotation(p_vec, t_vec), False, False)

            col = spec.get("color", [1.0, 0.95, 0.90])
            base_int = float(spec.get("intensity", 250000.0))
            set_prop(lc, "light_color", unreal.Color(r=int(min(1.0, col[0]) * 255), g=int(min(1.0, col[1]) * 255), b=int(min(1.0, col[2]) * 255), a=255))
            set_prop(lc, "intensity", base_int)
            set_prop(lc, "volumetric_scattering_intensity", float(spec.get("volumetric", 6.0)))
            if not is_rect:
                set_prop(lc, "outer_cone_angle", float(spec.get("cone_angle", 32.0)))
                set_prop(lc, "inner_cone_angle", float(spec.get("cone_angle", 32.0)) * 0.42)
            out_lights.append({"actor": lt, "comp": lc, "base_int": base_int, "pos": p_vec, "tgt": t_vec, "reactive": spec.get("reactive", "kick")})
        else:
            set_prop(lc, "intensity", 0.0)
    return out_lights


def build_architecture(world, arch_spec):
    pool = get_arch_pool(world)
    for a in pool:
        a.set_actor_hidden_in_game(True)

    sm_ring = unreal.load_asset("/Game/Meshes/SM_BeveledRing")
    sm_col = unreal.load_asset("/Game/Meshes/SM_FlutedColumn")
    sm_arch = unreal.load_asset("/Game/Meshes/SM_CathedralArch")
    sm_mono = unreal.load_asset("/Game/Meshes/SM_BeveledMonolith")
    sm_shard = unreal.load_asset("/Game/Meshes/SM_ObsidianShard")
    cube = unreal.load_asset("/Engine/BasicShapes/Cube")

    mi_path = MAT_MAP.get(arch_spec.get("material", "basalt"), "/Game/Materials/MI_Basalt")
    mi = unreal.load_asset(mi_path)
    dmi = create_dmi(world, mi)
    ec = arch_spec.get("emissive_color", [1.0, 0.45, 0.10])
    dmi.set_vector_parameter_value("EmissiveColor", unreal.LinearColor(ec[0], ec[1], ec[2], 1.0))
    dmi.set_scalar_parameter_value("EmissiveIntensity", float(arch_spec.get("emissive_intensity", 4.0)))

    style = arch_spec.get("style", "void_minimal")
    count = int(arch_spec.get("count", 6))
    rad = float(arch_spec.get("radius", 9.0)) * 100.0
    h_cm = float(arch_spec.get("height", 10.0)) * 100.0
    sc = float(arch_spec.get("scale", 1.0))
    used = []

    def place(mesh, loc, rot, scale):
        idx = len(used)
        if idx >= len(pool):
            return
        a = pool[idx]
        smc = a.static_mesh_component
        smc.set_static_mesh(mesh or cube)
        smc.set_material(0, dmi)
        a.set_actor_location_and_rotation(loc, rot, False, False)
        a.set_actor_scale3d(scale)
        a.set_actor_hidden_in_game(False)
        used.append(a)

    if style in ("orbital_rings", "eclipse_halo"):
        rings = min(max(count, 2), 5)
        for r_i in range(rings):
            ring_scale = (rad / 450.0) * (0.85 + 0.16 * r_i) * sc
            tilt_p = (r_i - rings * 0.5) * 16.0 if style == "orbital_rings" else 0.0
            tilt_r = (r_i % 2 * 2 - 1) * 14.0 if style == "orbital_rings" else 0.0
            center_x = -140.0 - r_i * 75.0
            center_z = h_cm * 0.68
            place(sm_ring, unreal.Vector(center_x, 0.0, center_z), unreal.Rotator(tilt_p, 0.0, tilt_r), unreal.Vector(ring_scale, ring_scale, ring_scale))

    elif style == "cathedral_arches":
        bays = min(max(count, 4), 10)
        arch_y_sc = max(0.75, (rad / 650.0)) * sc
        arch_z_sc = max(0.75, (h_cm / 1150.0)) * sc
        for b in range(bays):
            bx = 350.0 - b * 520.0
            place(sm_arch, unreal.Vector(bx, 0.0, 0.0), unreal.Rotator(0, 0, 0), unreal.Vector(1.0 * sc, arch_y_sc, arch_z_sc))

    elif style == "brutalist_pillars":
        n_p = min(max(count, 4), 24)
        for p_i in range(n_p):
            ang = (2.0 * math.pi * p_i) / n_p
            px = math.cos(ang) * rad - 220.0
            py = math.sin(ang) * rad
            ph = h_cm * (0.78 + 0.32 * ((p_i * 3) % 4) / 3.0)
            place(sm_col, unreal.Vector(px, py, 0.0), unreal.Rotator(0, math.degrees(ang), 0), unreal.Vector(1.15 * sc, 1.15 * sc, (ph / 1050.0) * sc))

    elif style in ("floating_shards", "prism_tunnel"):
        n_sh = min(max(count, 6), 36)
        for s_i in range(n_sh):
            ang = (2.0 * math.pi * s_i) / n_sh
            px = math.cos(ang) * rad - 160.0
            py = math.sin(ang) * rad
            pz = 220.0 + ((s_i * 190) % int(max(h_cm, 400.0)))
            rot = unreal.Rotator(14.0 * math.sin(s_i), 20.0 * math.cos(s_i), math.degrees(ang))
            mesh_pick = sm_col if (style == "prism_tunnel" and s_i % 3 == 0) else sm_shard
            place(mesh_pick, unreal.Vector(px, py, pz), rot, unreal.Vector(0.95 * sc, 0.95 * sc, 0.95 * sc))

    else:  # void_minimal
        for side in (-1.0, 1.0):
            place(sm_mono, unreal.Vector(-420.0, side * 430.0, 0.0), unreal.Rotator(0, side * -12.0, 0), unreal.Vector(1.05 * sc, 1.05 * sc, (h_cm / 1150.0) * sc))

    return used, dmi


def apply_camera_spec(world, cam_spec):
    cam = find_actor_by_tag(world, unreal.CineCameraActor, "AetherCam")
    if not cam:
        return None
    cc = cam.get_cine_camera_component()
    fov = float(cam_spec.get("fov", 46.0))
    focal = 10.125 / max(math.tan(math.radians(fov * 0.5)), 0.1)
    set_prop(cc, "current_focal_length", max(14.0, min(85.0, focal)))
    return cam


def apply_scene_blueprint(bp):
    world = get_active_world()
    hero_dmi = apply_hero(world, bp.get("hero", {}))
    apply_floor_and_fog(world, bp.get("floor", {}), bp.get("fog", {}))
    lights = apply_lights(world, bp.get("lights", []))
    arch_actors, arch_dmi = build_architecture(world, bp.get("architecture", {}))
    cam = apply_camera_spec(world, bp.get("camera", {}))
    return {
        "world": world,
        "bp": bp,
        "hero_dmi": hero_dmi,
        "arch_actors": arch_actors,
        "arch_dmi": arch_dmi,
        "lights": lights,
        "cam": cam,
    }
