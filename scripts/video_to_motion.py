"""Converts real dance/performance videos in motion_videos/<mood>/*.mp4 into the same
(N, 22, 3) HumanML3D Y-up .npz format consumed by ue5/AetherStage/Scripts/import_ai_motion.py.

Requires: pip install mediapipe
Drop any dancer/actor clip into motion_videos/<mood>/ (melancholic, ethereal, tension,
hypnotic, euphoric, aggressive) and run:
    .venv-motion\\Scripts\\python.exe scripts\\video_to_motion.py
"""

from __future__ import annotations

import json
import sys
from pathlib import Path

import cv2
import numpy as np
from scipy.signal import savgol_filter

ROOT = Path(__file__).resolve().parent.parent
VIDEO_DIR = ROOT / "motion_videos"
OUT_DIR = ROOT / "motion_data"
VIDEO_EXTS = {".mp4", ".mov", ".mkv", ".webm"}


def _mid(a: np.ndarray, b: np.ndarray) -> np.ndarray:
    return (a + b) * 0.5


def mediapipe_to_hml22(lm: np.ndarray) -> np.ndarray:
    """Maps 33 MediaPipe world landmarks (y-down, meters) -> 22 HumanML3D joints (y-up, meters)."""
    p = lm.copy()
    p[:, 1] = -p[:, 1]  # flip Y up
    p[:, 2] = -p[:, 2]  # flip Z forward

    l_hip, r_hip = p[23], p[24]
    l_sh, r_sh = p[11], p[12]
    pelvis = _mid(l_hip, r_hip)
    chest = _mid(l_sh, r_sh)
    spine1 = pelvis + (chest - pelvis) * 0.33
    spine2 = pelvis + (chest - pelvis) * 0.66
    neck = chest + (p[0] - chest) * 0.35
    head = p[0]

    j = np.zeros((22, 3), dtype=np.float32)
    j[0] = pelvis
    j[1], j[2] = l_hip, r_hip
    j[3] = spine1
    j[4], j[5] = p[25], p[26]   # knees
    j[6] = spine2
    j[7], j[8] = p[27], p[28]   # ankles
    j[9] = chest
    j[10], j[11] = p[31], p[32] # toes
    j[12] = neck
    j[13] = neck + (l_sh - neck) * 0.5
    j[14] = neck + (r_sh - neck) * 0.5
    j[15] = head
    j[16], j[17] = l_sh, r_sh
    j[18], j[19] = p[13], p[14] # elbows
    j[20], j[21] = p[15], p[16] # wrists
    return j


def extract_video(path: Path, mp_pose) -> tuple[np.ndarray, float]:
    cap = cv2.VideoCapture(str(path))
    fps = cap.get(cv2.CAP_PROP_FPS) or 30.0
    frames = []
    with mp_pose.Pose(model_complexity=2, min_detection_confidence=0.5, min_tracking_confidence=0.5) as pose:
        while True:
            ok, bgr = cap.read()
            if not ok:
                break
            rgb = cv2.cvtColor(bgr, cv2.COLOR_BGR2RGB)
            res = pose.process(rgb)
            if not res.pose_world_landmarks:
                if frames:
                    frames.append(frames[-1].copy())
                continue
            lm = np.array([[x.x, x.y, x.z] for x in res.pose_world_landmarks.landmark], dtype=np.float32)
            frames.append(mediapipe_to_hml22(lm))
    cap.release()
    if len(frames) < 15:
        raise RuntimeError(f"Too few tracked frames ({len(frames)}) in {path.name}")
    arr = np.stack(frames, axis=0)
    win = 7 if len(arr) >= 11 else 5
    arr = savgol_filter(arr, window_length=win, polyorder=3, axis=0).astype(np.float32)
    return arr, float(fps)


def main() -> int:
    try:
        import mediapipe as mp
    except ImportError:
        print("MediaPipe is not installed. Run:\n  .venv-motion\\Scripts\\pip install mediapipe", file=sys.stderr)
        return 1

    if not VIDEO_DIR.is_dir():
        print(f"Create {VIDEO_DIR}\\<mood>\\ and drop .mp4 dance clips inside.")
        return 0

    count = 0
    for mood_dir in sorted(p for p in VIDEO_DIR.iterdir() if p.is_dir()):
        mood = mood_dir.name.lower()
        for vid in sorted(mood_dir.iterdir()):
            if vid.suffix.lower() not in VIDEO_EXTS:
                continue
            print(f"[VIDEO->MOCAP] Extracting {mood}/{vid.name}...")
            joints, fps = extract_video(vid, mp.solutions.pose)
            out_dir = OUT_DIR / mood
            out_dir.mkdir(parents=True, exist_ok=True)
            out_name = f"vid_{vid.stem}"
            np.savez_compressed(out_dir / f"{out_name}.npz", joints=joints, fps=np.float32(fps), mood=mood, prompt=f"video:{vid.name}")
            print(f"  saved {mood}/{out_name}.npz frames={len(joints)} fps={fps:.1f}")
            count += 1
    print(f"[VIDEO->MOCAP] Extracted {count} video clip(s). Re-run UE5 import_ai_motion.py to import.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
