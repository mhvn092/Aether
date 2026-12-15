AETHER v5 Custom Hero Importer
===============================

Drop any humanoid Skeletal Mesh (.fbx, .glb, or .gltf — e.g. from Mixamo, Fab, or Blender)
into this folder:

    ue5\AetherStage\ImportHeroes\

Then run from the repository root:

    .\scripts\import_hero.ps1

Imported heroes are saved in Unreal Engine under /Game/Heroes/<AssetName>.
You can reference them by name in any scene blueprint ("model": "<AssetName>").
For mood bone choreography, skeletons compatible with the UE5 Mannequin hierarchy
(spine_01..spine_03, neck_01, head, clavicle_l/r, upperarm_l/r, lowerarm_l/r) animate best.
