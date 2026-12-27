"""Generates 18 emotion-mapped 3D choreography clips using local MoMask (HumanML3D).
Outputs smoothed, seamlessly looping 30 FPS (N, 22, 3) .npz files in motion_data/<mood>/.
"""

from __future__ import annotations

import json
import os
import sys
import time
import types
from pathlib import Path

import numpy as np
# NumPy 2.x compatibility shims for legacy MoMask quaternion utilities.
for _alias, _target in (("float", float), ("int", int), ("bool", bool), ("object", object)):
    if not hasattr(np, _alias):
        setattr(np, _alias, _target)
import torch
from scipy.interpolate import CubicSpline
from scipy.signal import savgol_filter

# MoMask only calls CLIP's text encoder, so stub torchvision.transforms to avoid ABI mismatch.
if "torchvision.transforms" not in sys.modules:
    _tv = types.ModuleType("torchvision")
    _tv_tr = types.ModuleType("torchvision.transforms")
    for _n in ("Compose", "Resize", "CenterCrop", "ToTensor", "Normalize", "InterpolationMode"):
        setattr(_tv_tr, _n, type(_n, (), {"BICUBIC": 3, "__init__": lambda self, *a, **k: None, "__call__": lambda self, x: x}))
    _tv.transforms = _tv_tr
    sys.modules["torchvision"] = _tv
    sys.modules["torchvision.transforms"] = _tv_tr

ROOT = Path(__file__).resolve().parent.parent
MOMASK_DIR = ROOT / "tools" / "momask"
CKPT_ROOT = MOMASK_DIR / "checkpoints" / "t2m"
OUT_DIR = ROOT / "motion_data"

sys.path.insert(0, str(MOMASK_DIR))

# PyTorch 2.6+ defaults to weights_only=True; MoMask checkpoints store metadata dicts.
_ORIG_TORCH_LOAD = torch.load


def _compat_torch_load(*args, **kwargs):
    kwargs.setdefault("weights_only", False)
    return _ORIG_TORCH_LOAD(*args, **kwargs)


torch.load = _compat_torch_load

from models.mask_transformer.transformer import MaskTransformer, ResidualTransformer  # noqa: E402
from models.vq.model import RVQVAE  # noqa: E402
from utils.fixseed import fixseed  # noqa: E402
from utils.get_opt import get_opt  # noqa: E402
from utils.motion_process import recover_from_ric  # noqa: E402

PROMPTS = [
    ("melancholic", "melancholic_01", 196, "a person sways slowly in sorrow with head bowed, arms hanging heavily, then slowly reaches one hand upward"),
    ("melancholic", "melancholic_02", 180, "a grieving person slowly drops to one knee with shoulders hunched, pauses in silence, then rises slowly"),
    ("melancholic", "melancholic_03", 180, "a lonely person takes slow drifting steps backward while looking down and gently wrapping arms around themselves"),
    ("ethereal", "ethereal_01", 196, "a graceful contemporary dancer sweeps both arms in wide slow arcs while turning smoothly in place"),
    ("ethereal", "ethereal_02", 196, "a serene person lifts both palms gently skyward and rotates slowly in a calm meditative circle"),
    ("ethereal", "ethereal_03", 180, "a dancer sways fluidly with weightless drifting arm movements as if floating underwater"),
    ("tension", "tension_01", 168, "an uneasy person paces cautiously in a tight arc, crouching slightly and glancing back over their shoulder"),
    ("tension", "tension_02", 168, "a tense figure slowly raises clenched fists and braces their shoulders while leaning forward in anticipation"),
    ("tension", "tension_03", 168, "a dramatic performer coils down close to the floor then rises sharply with outstretched trembling arms"),
    ("hypnotic", "hypnotic_01", 196, "a dancer performs a smooth continuous rhythmic groove swaying shoulders and hips side to side in a trance"),
    ("hypnotic", "hypnotic_02", 196, "a contemporary dancer spins steadily in place with flowing wave-like arm movements"),
    ("hypnotic", "hypnotic_03", 180, "a person steps side to side in a steady hypnotic rhythm while rolling torso and arms fluidly"),
    ("euphoric", "euphoric_01", 196, "an expressive contemporary dancer performs sweeping joyous arm extensions with fluid turns and smooth footwork"),
    ("euphoric", "euphoric_02", 196, "an energetic dancer steps rhythmically and lifts both arms soaring upward with dynamic hip sway"),
    ("euphoric", "euphoric_03", 196, "a celebratory dancer moves dynamically through wide graceful spins and expressive full-body dance"),
    ("aggressive", "aggressive_01", 168, "a powerful dancer stomps heavily with sharp forceful chest pops and slashing arm strikes"),
    ("aggressive", "aggressive_02", 168, "a fierce person lunges forward explosively, swings both arms wide, and recoils back into a low stance"),
    ("aggressive", "aggressive_03", 168, "an intense hip hop dancer performs fast angular arm hits and heavy grounded stepping"),
]


def _find_subdir(prefix: str, fallback: str) -> str:
    if (CKPT_ROOT / fallback).is_dir():
        return fallback
    for p in sorted(CKPT_ROOT.iterdir()):
        if p.is_dir() and p.name.startswith(prefix):
            return p.name
    raise FileNotFoundError(f"Could not find checkpoint folder starting with '{prefix}' in {CKPT_ROOT}")


def load_models(device: torch.device):
    t2m_name = _find_subdir("t2m_", "t2m_nlayer8_nhead6_ld384_ff1024_cdp0.1_rvq6ns")
    res_name = _find_subdir("tres_", "tres_nlayer8_ld384_ff1024_rvq6ns_cdp0.2_sw")

    model_opt = get_opt(str(CKPT_ROOT / t2m_name / "opt.txt"), device=device)
    vq_opt = get_opt(str(CKPT_ROOT / model_opt.vq_name / "opt.txt"), device=device)
    vq_opt.dim_pose = 263
    res_opt = get_opt(str(CKPT_ROOT / res_name / "opt.txt"), device=device)

    vq_model = RVQVAE(
        vq_opt, vq_opt.dim_pose, vq_opt.nb_code, vq_opt.code_dim, vq_opt.output_emb_width,
        vq_opt.down_t, vq_opt.stride_t, vq_opt.width, vq_opt.depth, vq_opt.dilation_growth_rate,
        vq_opt.vq_act, vq_opt.vq_norm,
    )
    vq_ckpt = torch.load(str(CKPT_ROOT / model_opt.vq_name / "model" / "net_best_fid.tar"), map_location=device)
    vq_model.load_state_dict(vq_ckpt["vq_model" if "vq_model" in vq_ckpt else "net"])

    model_opt.num_tokens = vq_opt.nb_code
    model_opt.num_quantizers = vq_opt.num_quantizers
    model_opt.code_dim = vq_opt.code_dim
    res_opt.num_quantizers = vq_opt.num_quantizers
    res_opt.num_tokens = vq_opt.nb_code

    t2m = MaskTransformer(
        code_dim=model_opt.code_dim, cond_mode="text", latent_dim=model_opt.latent_dim,
        ff_size=model_opt.ff_size, num_layers=model_opt.n_layers, num_heads=model_opt.n_heads,
        dropout=model_opt.dropout, clip_dim=512, cond_drop_prob=model_opt.cond_drop_prob,
        clip_version="ViT-B/32", opt=model_opt,
    )
    t2m_ckpt = torch.load(str(CKPT_ROOT / t2m_name / "model" / "latest.tar"), map_location=device)
    t2m.load_state_dict(t2m_ckpt["t2m_transformer" if "t2m_transformer" in t2m_ckpt else "trans"], strict=False)

    res = ResidualTransformer(
        code_dim=vq_opt.code_dim, cond_mode="text", latent_dim=res_opt.latent_dim,
        ff_size=res_opt.ff_size, num_layers=res_opt.n_layers, num_heads=res_opt.n_heads,
        dropout=res_opt.dropout, clip_dim=512, shared_codebook=vq_opt.shared_codebook,
        cond_drop_prob=res_opt.cond_drop_prob, share_weight=res_opt.share_weight,
        clip_version="ViT-B/32", opt=res_opt,
    )
    res_ckpt = torch.load(str(CKPT_ROOT / res_name / "model" / "net_best_fid.tar"), map_location=device)
    res.load_state_dict(res_ckpt["res_transformer"], strict=False)

    mean = np.load(str(CKPT_ROOT / model_opt.vq_name / "meta" / "mean.npy"))
    std = np.load(str(CKPT_ROOT / model_opt.vq_name / "meta" / "std.npy"))

    for m in (vq_model, t2m, res):
        m.eval().to(device)
    return vq_model, t2m, res, mean, std


def postprocess_joints(joints_20: np.ndarray, target_fps: float = 30.0) -> np.ndarray:
    t_in = np.linspace(0.0, (len(joints_20) - 1) / 20.0, len(joints_20))
    n_out = max(30, int(round(t_in[-1] * target_fps)) + 1)
    t_out = np.linspace(0.0, t_in[-1], n_out)

    flat = joints_20.reshape(len(joints_20), -1)
    cs = CubicSpline(t_in, flat, axis=0)
    out = cs(t_out).reshape(n_out, 22, 3)

    win = 7 if n_out >= 11 else 5
    out = savgol_filter(out, window_length=win, polyorder=3, axis=0)

    # Center horizontal XZ around the clip mean while preserving real footwork travel.
    xz_mean = out[:, 0:1, [0, 2]].mean(axis=0, keepdims=True)
    out[:, :, 0] -= xz_mean[:, :, 0]
    out[:, :, 2] -= xz_mean[:, :, 1]

    # Seamless loop closure over last 18 frames (blend end pose into start pose).
    blend_n = min(18, n_out // 5)
    for i in range(blend_n):
        alpha = i / float(max(1, blend_n - 1))
        s = alpha * alpha * (3.0 - 2.0 * alpha)
        idx = n_out - blend_n + i
        out[idx] = out[idx] * (1.0 - s) + out[0] * s
    return out.astype(np.float32)


def main() -> int:
    os.chdir(MOMASK_DIR)
    device = torch.device("cuda" if torch.cuda.is_available() else "cpu")
    print(f"[AI MOTION] Loading MoMask on {device}...", flush=True)
    fixseed(42)
    vq_model, t2m, res, mean, std = load_models(device)

    manifest = {"fps": 30.0, "clips": []}
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    t0_all = time.time()

    # Generate in batches of 3 (one mood per batch) for speed and low memory use.
    for i in range(0, len(PROMPTS), 3):
        batch = PROMPTS[i : i + 3]
        moods, names, lens, texts = zip(*batch)
        token_lens = torch.tensor([l // 4 for l in lens], dtype=torch.long, device=device)
        m_lens = token_lens * 4
        t0 = time.time()
        print(f"[AI MOTION] Generating mood={moods[0]} ({', '.join(names)})...", flush=True)

        with torch.no_grad():
            mids = t2m.generate(list(texts), token_lens, timesteps=12, cond_scale=4.0, temperature=1.0, topk_filter_thres=0.9, gsample=False)
            mids = res.generate(mids, list(texts), token_lens, temperature=1.0, cond_scale=5.0)
            pred = vq_model.forward_decoder(mids).detach().cpu().numpy()

        data = pred * std + mean
        for k, (mood, name, _, prompt) in enumerate(batch):
            raw = data[k, : int(m_lens[k])]
            j20 = recover_from_ric(torch.from_numpy(raw).float(), 22).numpy()
            j30 = postprocess_joints(j20, target_fps=30.0)
            if not np.isfinite(j30).all():
                raise RuntimeError(f"NaN/Inf in generated clip {name}")

            out_dir = OUT_DIR / mood
            out_dir.mkdir(parents=True, exist_ok=True)
            out_path = out_dir / f"{name}.npz"
            np.savez_compressed(out_path, joints=j30, fps=np.float32(30.0), mood=mood, prompt=prompt)
            std_motion = float(j30.std(axis=0).mean())
            print(f"  saved {mood}/{name}.npz frames={len(j30)} ({len(j30)/30:.1f}s) motion_std={std_motion:.4f}", flush=True)
            manifest["clips"].append({
                "name": name, "mood": mood.upper(), "path": f"{mood}/{name}.npz",
                "frames": int(len(j30)), "fps": 30.0, "motion_std": round(std_motion, 4), "prompt": prompt,
            })
        print(f"  batch time: {time.time() - t0:.1f}s", flush=True)

    (OUT_DIR / "manifest.json").write_text(json.dumps(manifest, indent=2), encoding="utf-8")
    print(f"[AI MOTION] Done! Generated {len(manifest['clips'])} clips in {time.time() - t0_all:.1f}s", flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
