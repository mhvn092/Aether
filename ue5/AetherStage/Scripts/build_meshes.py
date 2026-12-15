"""Bakes 6 high-poly sculpted architectural static meshes in /Game/Meshes/ via UE 5.8 GeometryScripting."""

import math
import unreal

PRIM = unreal.GeometryScript_Primitives
UVS = unreal.GeometryScript_UVs
NORM = unreal.GeometryScript_Normals
SM = unreal.GeometryScript_NewAssetUtils
EAL = unreal.EditorAssetLibrary


def _finalize_mesh(dmesh, asset_path, uv_scale=200.0):
    if EAL.does_asset_exist(asset_path):
        EAL.delete_asset(asset_path)

    box_tf = unreal.Transform(
        unreal.Vector(0, 0, 0),
        unreal.Rotator(0, 0, 0),
        unreal.Vector(uv_scale, uv_scale, uv_scale),
    )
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
    opts.set_editor_property("enable_nanite", False)
    res_sm, outcome = SM.create_new_static_mesh_asset_from_mesh(dmesh, asset_path, opts)
    EAL.save_asset(asset_path)
    unreal.log(f"AETHER MESH: Built {asset_path} (outcome={outcome})")
    return res_sm


def _tf(loc=(0, 0, 0), rot=(0, 0, 0), scale=(1, 1, 1)):
    return unreal.Transform(
        unreal.Vector(*loc),
        unreal.Rotator(*rot),
        unreal.Vector(*scale),
    )


def build_beveled_ring():
    dm = unreal.DynamicMesh()
    po = unreal.GeometryScriptPrimitiveOptions()
    ro = unreal.GeometryScriptRevolveOptions()
    # Upright high-poly torus in YZ plane (64 radial x 24 tube steps)
    PRIM.append_torus(
        dm, po, _tf(rot=(0, 90, 0)), ro,
        major_radius=450.0, minor_radius=24.0, major_steps=64, minor_steps=24,
        origin=unreal.GeometryScriptPrimitiveOriginMode.CENTER,
    )
    return _finalize_mesh(dm, "/Game/Meshes/SM_BeveledRing", uv_scale=300.0)


def build_fluted_column():
    dm = unreal.DynamicMesh()
    po = unreal.GeometryScriptPrimitiveOptions()
    base = unreal.GeometryScriptPrimitiveOriginMode.BASE
    # Stepped brutalist plinth base
    PRIM.append_box(dm, po, _tf((0, 0, 0)), 220.0, 220.0, 55.0, 0, 0, 0, base)
    PRIM.append_box(dm, po, _tf((0, 0, 55)), 175.0, 175.0, 45.0, 0, 0, 0, base)
    # 12-flute architectural shaft (tall 10m reference)
    PRIM.append_cylinder(dm, po, _tf((0, 0, 100)), radius=66.0, height=900.0, radial_steps=24, height_steps=4, capped=True, origin=base)
    for i in range(12):
        ang = (2.0 * math.pi * i) / 12.0
        fx = math.cos(ang) * 66.0
        fy = math.sin(ang) * 66.0
        PRIM.append_cylinder(dm, po, _tf((fx, fy, 115)), radius=9.5, height=870.0, radial_steps=10, height_steps=2, capped=True, origin=base)
    # Capital crown
    PRIM.append_box(dm, po, _tf((0, 0, 1000)), 185.0, 185.0, 50.0, 0, 0, 0, base)
    return _finalize_mesh(dm, "/Game/Meshes/SM_FlutedColumn", uv_scale=240.0)


def build_cathedral_arch():
    dm = unreal.DynamicMesh()
    po = unreal.GeometryScriptPrimitiveOptions()
    base = unreal.GeometryScriptPrimitiveOriginMode.BASE
    center = unreal.GeometryScriptPrimitiveOriginMode.CENTER
    # Twin gothic-brutalist piers + stepped bases + soaring pointed arch ribs
    for side in (-1.0, 1.0):
        y = side * 480.0
        PRIM.append_box(dm, po, _tf((0, y, 0)), 190.0, 190.0, 75.0, 0, 0, 0, base)
        PRIM.append_box(dm, po, _tf((0, y, 75)), 125.0, 125.0, 680.0, 0, 0, 0, base)
        PRIM.append_box(dm, po, _tf((0, y * 0.56, 980), rot=(side * 34.0, 0, 0)), 110.0, 110.0, 640.0, 0, 0, 0, center)
    # Apex keystone & subtle upper tie
    PRIM.append_box(dm, po, _tf((0, 0, 1245)), 120.0, 90.0, 90.0, 0, 0, 0, center)
    PRIM.append_box(dm, po, _tf((0, 0, 760)), 50.0, 920.0, 34.0, 0, 0, 0, center)
    return _finalize_mesh(dm, "/Game/Meshes/SM_CathedralArch", uv_scale=260.0)


def build_beveled_monolith():
    dm = unreal.DynamicMesh()
    po = unreal.GeometryScriptPrimitiveOptions()
    base = unreal.GeometryScriptPrimitiveOriginMode.BASE
    # Stepped plinth + tapered brutalist obsidian slab with horizontal relief bands
    PRIM.append_box(dm, po, _tf((0, 0, 0)), 260.0, 340.0, 55.0, 0, 0, 0, base)
    PRIM.append_box(dm, po, _tf((0, 0, 55)), 180.0, 260.0, 1050.0, 2, 2, 4, base)
    for z in (280.0, 560.0, 840.0):
        PRIM.append_box(dm, po, _tf((0, 0, z)), 198.0, 278.0, 26.0, 0, 0, 0, unreal.GeometryScriptPrimitiveOriginMode.CENTER)
    PRIM.append_box(dm, po, _tf((0, 0, 1105)), 150.0, 220.0, 45.0, 0, 0, 0, base)
    return _finalize_mesh(dm, "/Game/Meshes/SM_BeveledMonolith", uv_scale=250.0)


def build_obsidian_shard():
    dm = unreal.DynamicMesh()
    po = unreal.GeometryScriptPrimitiveOptions()
    base = unreal.GeometryScriptPrimitiveOriginMode.BASE
    # Sharp double-tapered crystalline obsidian prism
    PRIM.append_cone(dm, po, _tf((0, 0, 150)), base_radius=95.0, top_radius=12.0, height=520.0, radial_steps=6, height_steps=2, capped=True, origin=base)
    PRIM.append_cone(dm, po, _tf((0, 0, 150), rot=(180, 0, 0)), base_radius=95.0, top_radius=8.0, height=220.0, radial_steps=6, height_steps=1, capped=True, origin=base)
    return _finalize_mesh(dm, "/Game/Meshes/SM_ObsidianShard", uv_scale=180.0)


def build_hero_plinth():
    dm = unreal.DynamicMesh()
    po = unreal.GeometryScriptPrimitiveOptions()
    base = unreal.GeometryScriptPrimitiveOriginMode.BASE
    # Sleek 3-tier octagonal obsidian plinth (top surface sits cleanly at Z=0 if placed at Z=-90)
    PRIM.append_cylinder(dm, po, _tf((0, 0, 0)), radius=360.0, height=34.0, radial_steps=8, height_steps=1, capped=True, origin=base)
    PRIM.append_cylinder(dm, po, _tf((0, 0, 34)), radius=285.0, height=30.0, radial_steps=8, height_steps=1, capped=True, origin=base)
    PRIM.append_cylinder(dm, po, _tf((0, 0, 64)), radius=220.0, height=26.0, radial_steps=8, height_steps=1, capped=True, origin=base)
    return _finalize_mesh(dm, "/Game/Meshes/SM_HeroPlinth", uv_scale=200.0)


def build_all_meshes():
    EAL.make_directory("/Game/Meshes")
    build_beveled_ring()
    build_fluted_column()
    build_cathedral_arch()
    build_beveled_monolith()
    build_obsidian_shard()
    build_hero_plinth()
    unreal.log("AETHER MESH: Built all 6 sculpted GeometryScript static meshes.")
