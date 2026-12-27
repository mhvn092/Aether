"""Bakes precision-chamfered Nanite architecture + volumetric micro-dust field for AETHER v6
in /Game/Meshes/ via UE 5.8 GeometryScripting."""

import math
import unreal

PRIM = unreal.GeometryScript_Primitives
UVS = unreal.GeometryScript_UVs
NORM = unreal.GeometryScript_Normals
SEL = unreal.GeometryScript_MeshSelection
MOD = unreal.GeometryScript_MeshModeling
SM = unreal.GeometryScript_NewAssetUtils
EAL = unreal.EditorAssetLibrary


def _tf(loc=(0, 0, 0), rot=(0, 0, 0), scale=(1, 1, 1)):
    return unreal.Transform(
        unreal.Vector(*loc),
        unreal.Rotator(*rot),
        unreal.Vector(*scale),
    )


def _finalize_mesh(
    dmesh,
    asset_path,
    uv_scale=240.0,
    bevel_cm=2.2,
    enable_nanite=True,
    recompute_uvs=True,
):
    if EAL.does_asset_exist(asset_path):
        EAL.delete_asset(asset_path)

    if bevel_cm > 0.0:
        try:
            dmesh, edge_sel = SEL.select_mesh_sharp_edges(dmesh, 28.0)
            bevel_opts = unreal.GeometryScriptMeshBevelSelectionOptions(
                bevel_distance=float(bevel_cm),
                infer_material_id=True,
                set_material_id=0,
                subdivisions=2,
                round_weight=0.65,
            )
            dmesh = MOD.apply_mesh_bevel_edge_selection(dmesh, edge_sel, bevel_opts)
        except Exception as exc:
            unreal.log_warning(f"AETHER MESH: Bevel skipped on {asset_path}: {exc}")

    if recompute_uvs:
        box_tf = _tf(scale=(uv_scale, uv_scale, uv_scale))
        UVS.set_mesh_u_vs_from_box_projection(
            dmesh, 0, box_tf, unreal.GeometryScriptMeshSelection(), 2
        )

    NORM.compute_split_normals(
        dmesh,
        unreal.GeometryScriptSplitNormalsOptions(split_by_opening_angle=True, opening_angle_deg=35.0),
        unreal.GeometryScriptCalculateNormalsOptions(),
    )

    opts = unreal.GeometryScriptCreateNewStaticMeshAssetOptions()
    opts.set_editor_property("enable_collision", False)
    opts.set_editor_property("enable_nanite", bool(enable_nanite))
    res_sm, outcome = SM.create_new_static_mesh_asset_from_mesh(dmesh, asset_path, opts)
    EAL.save_asset(asset_path)
    unreal.log(f"AETHER MESH: Built {asset_path} (nanite={enable_nanite}, outcome={outcome})")
    return res_sm


def build_foreground_pier():
    dm = unreal.DynamicMesh()
    po = unreal.GeometryScriptPrimitiveOptions()
    base = unreal.GeometryScriptPrimitiveOriginMode.BASE
    # Anamorphic framing pier (140x180x1400 cm) with subtle plinth recess and vertical rib
    PRIM.append_box(dm, po, _tf((0, 0, 0)), 140.0, 180.0, 1400.0, 1, 1, 4, base)
    PRIM.append_box(dm, po, _tf((-42, 0, 0)), 62.0, 198.0, 1400.0, 1, 1, 4, base)
    return _finalize_mesh(dm, "/Game/Meshes/SM_ForegroundPier", uv_scale=280.0, bevel_cm=3.0)


def build_monolith_frame():
    dm = unreal.DynamicMesh()
    po = unreal.GeometryScriptPrimitiveOptions()
    base = unreal.GeometryScriptPrimitiveOriginMode.BASE
    center = unreal.GeometryScriptPrimitiveOriginMode.CENTER
    # Towering 14.5m tall x 9.2m wide chamfered brutalist portal frame
    for side in (-1.0, 1.0):
        y = side * 415.0
        PRIM.append_box(dm, po, _tf((0, y, 0)), 165.0, 92.0, 1360.0, 1, 1, 4, base)
        PRIM.append_box(dm, po, _tf((58, y - side * 42.0, 0)), 44.0, 32.0, 1360.0, 1, 1, 4, base)
    # Recessed stepped lintel crown
    PRIM.append_box(dm, po, _tf((0, 0, 1360)), 180.0, 922.0, 92.0, 1, 2, 1, base)
    PRIM.append_box(dm, po, _tf((24, 0, 1295)), 70.0, 820.0, 48.0, 1, 2, 1, center)
    return _finalize_mesh(dm, "/Game/Meshes/SM_MonolithFrame", uv_scale=300.0, bevel_cm=2.5)


def build_split_obelisk_half():
    dm = unreal.DynamicMesh()
    po = unreal.GeometryScriptPrimitiveOptions()
    base = unreal.GeometryScriptPrimitiveOriginMode.BASE
    # Precision-slotted 12.0m monolith half-slab (160 cm wide x 120 cm deep)
    PRIM.append_box(dm, po, _tf((0, 0, 0)), 120.0, 160.0, 1200.0, 1, 1, 4, base)
    # Machined inner shadow channel flanges
    PRIM.append_box(dm, po, _tf((36, 0, 0)), 44.0, 148.0, 1200.0, 1, 1, 4, base)
    PRIM.append_box(dm, po, _tf((0, 0, 1188)), 132.0, 168.0, 26.0, 1, 1, 1, base)
    return _finalize_mesh(dm, "/Game/Meshes/SM_SplitObeliskHalf", uv_scale=240.0, bevel_cm=1.8)


def build_kinetic_ring():
    dm = unreal.DynamicMesh()
    po = unreal.GeometryScriptPrimitiveOptions()
    ro = unreal.GeometryScriptRevolveOptions()
    center = unreal.GeometryScriptPrimitiveOriginMode.CENTER
    # Razor-thin machined gimbal ring (major=340 cm, minor=7.5 cm, apex well below top border)
    PRIM.append_torus(
        dm, po, _tf(rot=(0, 90, 0)), ro,
        major_radius=340.0, minor_radius=7.5, major_steps=96, minor_steps=28,
        origin=center,
    )
    # Four minimal industrial caliper blocks around the ring perimeter
    for idx in range(4):
        ang = idx * (math.pi * 0.5)
        py = math.cos(ang) * 340.0
        pz = math.sin(ang) * 340.0
        rot_r = math.degrees(ang)
        PRIM.append_box(dm, po, _tf((0, py, pz), rot=(rot_r, 0, 0)), 22.0, 26.0, 18.0, 1, 1, 1, center)
    return _finalize_mesh(dm, "/Game/Meshes/SM_KineticRing", uv_scale=180.0, bevel_cm=1.2)


def build_brutalist_column():
    dm = unreal.DynamicMesh()
    po = unreal.GeometryScriptPrimitiveOptions()
    base = unreal.GeometryScriptPrimitiveOriginMode.BASE
    # Chamfered 14.0m monolithic pilaster with dual vertical shadow channels
    PRIM.append_box(dm, po, _tf((0, 0, 0)), 148.0, 148.0, 48.0, 1, 1, 1, base)
    PRIM.append_box(dm, po, _tf((0, 0, 48)), 108.0, 108.0, 1304.0, 1, 1, 4, base)
    for side in (-1.0, 1.0):
        PRIM.append_box(dm, po, _tf((0, side * 58.0, 48)), 42.0, 18.0, 1304.0, 1, 1, 4, base)
    PRIM.append_box(dm, po, _tf((0, 0, 1352)), 142.0, 142.0, 48.0, 1, 1, 1, base)
    return _finalize_mesh(dm, "/Game/Meshes/SM_BrutalistColumn", uv_scale=260.0, bevel_cm=2.2)


def build_obsidian_shard():
    dm = unreal.DynamicMesh()
    po = unreal.GeometryScriptPrimitiveOptions()
    base = unreal.GeometryScriptPrimitiveOriginMode.BASE
    # Precision-faceted vertical beveled prism
    PRIM.append_cone(
        dm, po, _tf((0, 0, 150)),
        base_radius=58.0, top_radius=10.0, height=480.0,
        radial_steps=6, height_steps=2, capped=True, origin=base,
    )
    PRIM.append_cone(
        dm, po, _tf((0, 0, 150), rot=(180, 0, 0)),
        base_radius=58.0, top_radius=8.0, height=200.0,
        radial_steps=6, height_steps=1, capped=True, origin=base,
    )
    return _finalize_mesh(dm, "/Game/Meshes/SM_ObsidianShard", uv_scale=180.0, bevel_cm=2.2)


def build_volumetric_dust():
    dm = unreal.DynamicMesh()
    po = unreal.GeometryScriptPrimitiveOptions()
    # 380 deterministic crossed micro-quads (1.6 - 3.6 cm) seeded in the beam corridor
    # X in [-600, 300], Y in [-450, 450], Z in [40, 850]
    def _rand(seed):
        x = math.sin(seed * 12.9898 + 78.233) * 43758.5453
        return x - math.floor(x)

    count = 380
    for i in range(count):
        rx = _rand(i * 3.17 + 1.1)
        ry = _rand(i * 5.73 + 2.3)
        rz = _rand(i * 7.19 + 3.7)
        rs = _rand(i * 11.13 + 5.9)
        rr = _rand(i * 13.41 + 8.3)

        px = -600.0 + rx * 900.0
        # Bias slightly denser near central beam column Y=0
        y_signed = ry * 2.0 - 1.0
        py = math.copysign(abs(y_signed) ** 1.35, y_signed) * 450.0
        pz = 40.0 + rz * 810.0
        sz = 1.6 + rs * 2.0
        yaw = rr * 180.0

        # Two orthogonal crossed quads facing camera/sides for volumetric bokeh density
        PRIM.append_rectangle_xy(
            dm, po, _tf((px, py, pz), rot=(0.0, 90.0, yaw)),
            dimension_x=sz, dimension_y=sz, steps_width=1, steps_height=1,
        )
        PRIM.append_rectangle_xy(
            dm, po, _tf((px, py, pz), rot=(90.0, 0.0, yaw + 90.0)),
            dimension_x=sz, dimension_y=sz, steps_width=1, steps_height=1,
        )

    return _finalize_mesh(
        dm,
        "/Game/Meshes/SM_VolumetricDust",
        uv_scale=1.0,
        bevel_cm=0.0,
        enable_nanite=False,
        recompute_uvs=False,
    )


def build_silk_cape():
    """High-density 20x28 subdivided vertical sheet hanging from Z=0 (collar) to Z=-124 (hem).
    Nanite is OFF so M_AetherSilkCloth WPO fans, arches, and ripples the trailing silk smoothly."""
    dm = unreal.DynamicMesh()
    po = unreal.GeometryScriptPrimitiveOptions()
    # Center at Z=-62 so top edge (V=0 or V=1) sits cleanly at local origin Z=0 behind shoulders.
    PRIM.append_rectangle_xy(
        dm,
        po,
        _tf((0.0, 0.0, -62.0), rot=(90.0, 0.0, 0.0)),
        dimension_x=44.0,
        dimension_y=124.0,
        steps_width=20,
        steps_height=28,
    )
    return _finalize_mesh(
        dm,
        "/Game/Meshes/SM_AetherSilkCape",
        uv_scale=1.0,
        bevel_cm=0.0,
        enable_nanite=False,
        recompute_uvs=False,
    )


def build_all_meshes():
    EAL.make_directory("/Game/Meshes")
    build_foreground_pier()
    build_monolith_frame()
    build_split_obelisk_half()
    build_kinetic_ring()
    build_brutalist_column()
    build_obsidian_shard()
    build_volumetric_dust()
    build_silk_cape()
    unreal.log("AETHER MESH: Built all 8 v7 meshes (including SM_AetherSilkCape).")


if __name__ == "__main__":
    build_all_meshes()
