"""Auto-loaded by UE 5.8 PythonScriptPlugin on boot (works in -game standalone and Editor)."""

import os
import sys
import unreal

proj_dir = unreal.Paths.project_dir()
scripts_dir = os.path.abspath(os.path.join(proj_dir, "Scripts"))
if scripts_dir not in sys.path:
    sys.path.insert(0, scripts_dir)

if os.environ.get("AETHER_VERIFY_4K") == "1":
    unreal.log("AETHER: Running standalone -game 4K verification.")
    import render_verify_4k
    render_verify_4k.main()
elif os.environ.get("AETHER_NO_STARTUP") == "1":
    unreal.log("AETHER: Startup skipped (AETHER_NO_STARTUP=1).")
else:
    import aether_live
    aether_live.start()
