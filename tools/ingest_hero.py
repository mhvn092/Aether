#!/usr/bin/env python3
"""
ingest_hero.py: Offline Blender Python hero normalizer & canonical `.glb` exporter.

Usage:
  blender -b --python tools/ingest_hero.py -- input_hero.fbx assets/heroes/hero.glb
"""

from __future__ import annotations

import json
import sys
from pathlib import Path


def parse_args() -> tuple[Path, Path]:
    if "--" not in sys.argv:
        raise SystemExit("Usage: blender -b --python tools/ingest_hero.py -- <input> <output.glb>")
    idx = sys.argv.index("--")
    args = sys.argv[idx + 1 :]
    if len(args) < 2:
        raise SystemExit("Expected <input> and <output.glb> after '--'")
    return Path(args[0]), Path(args[1])


def main() -> int:
    src, dst = parse_args()
    import bpy  # type: ignore
    from mathutils import Vector  # type: ignore

    bpy.ops.wm.read_factory_settings(use_empty=True)
    ext = src.suffix.lower()
    if ext in {".glb", ".gltf"}:
        bpy.ops.import_scene.gltf(filepath=str(src))
    elif ext == ".fbx":
        bpy.ops.import_scene.fbx(filepath=str(src))
    else:
        raise SystemExit(f"Unsupported hero format: {ext}")

    meshes = [obj for obj in bpy.context.scene.objects if obj.type == "MESH"]
    if not meshes:
        raise SystemExit("No mesh objects found in imported hero")

    min_v = Vector((1e9, 1e9, 1e9))
    max_v = Vector((-1e9, -1e9, -1e9))
    for obj in meshes:
        for corner in obj.bound_box:
            w = obj.matrix_world @ Vector(corner)
            min_v.x = min(min_v.x, w.x)
            min_v.y = min(min_v.y, w.y)
            min_v.z = min(min_v.z, w.z)
            max_v.x = max(max_v.x, w.x)
            max_v.y = max(max_v.y, w.y)
            max_v.z = max(max_v.z, w.z)

    height = max(max_v.z - min_v.z, 1e-4)
    scale = 5.5 / height
    center_x = (min_v.x + max_v.x) * 0.5
    center_y = (min_v.y + max_v.y) * 0.5

    for obj in bpy.context.scene.objects:
        if obj.parent is None:
            obj.location.x -= center_x
            obj.location.y -= center_y
            obj.location.z -= min_v.z
            obj.scale *= scale

    dst.parent.mkdir(parents=True, exist_ok=True)
    bpy.ops.export_scene.gltf(
        filepath=str(dst),
        export_format="GLB",
        export_apply=True,
        export_animations=True,
    )

    meta = {
        "source": src.name,
        "target_height_m": 5.5,
        "focal_chest_y": 3.4,
        "focal_head_y": 4.7,
    }
    dst.with_suffix(".hero.json").write_text(json.dumps(meta, indent=2), encoding="utf-8")
    print(f"Exported canonical hero: {dst}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
