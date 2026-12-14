#!/usr/bin/env python3
"""
aether-forge: Offline AOV Relighting Bakery -> HEVC All-Intra (B=0) stems.

Encodes a Beauty PNG/EXR sequence and an optional AOV (Normal XY + Depth + Emissive)
sequence into instant-seek 4K60 HEVC All-Intra streams for hardware NVDEC decode.
"""

from __future__ import annotations

import argparse
import shutil
import subprocess
import sys
from pathlib import Path


def encode_all_intra(
    pattern: str,
    out_mp4: Path,
    fps: int = 60,
    prefer_nvenc: bool = True,
) -> None:
    ffmpeg = shutil.which("ffmpeg")
    if not ffmpeg:
        raise RuntimeError("ffmpeg not found on PATH")

    codec_args = (
        ["-c:v", "hevc_nvenc", "-preset", "p5", "-g", "1", "-bf", "0", "-rc", "constqp", "-qp", "18"]
        if prefer_nvenc
        else ["-c:v", "libx265", "-x265-params", "keyint=1:min-keyint=1:bframes=0", "-crf", "16"]
    )
    cmd = [
        ffmpeg,
        "-y",
        "-framerate",
        str(fps),
        "-i",
        pattern,
        *codec_args,
        "-pix_fmt",
        "yuv420p",
        str(out_mp4),
    ]
    print("Running:", " ".join(cmd))
    subprocess.run(cmd, check=True)


def main() -> int:
    parser = argparse.ArgumentParser(description="Bake PNG sequences into HEVC All-Intra stems")
    parser.add_argument("--beauty-pattern", required=True, help="e.g. renders/beauty_%04d.png")
    parser.add_argument("--aov-pattern", help="Optional packed AOV sequence pattern")
    parser.add_argument("--out-dir", type=Path, default=Path("assets/stems"))
    parser.add_argument("--name", required=True, help="Stem output base name")
    parser.add_argument("--fps", type=int, default=60)
    parser.add_argument("--cpu", action="store_true", help="Use libx265 instead of hevc_nvenc")
    args = parser.parse_args()

    args.out_dir.mkdir(parents=True, exist_ok=True)
    encode_all_intra(
        args.beauty_pattern,
        args.out_dir / f"{args.name}_beauty.mp4",
        fps=args.fps,
        prefer_nvenc=not args.cpu,
    )
    if args.aov_pattern:
        encode_all_intra(
            args.aov_pattern,
            args.out_dir / f"{args.name}_aov.mp4",
            fps=args.fps,
            prefer_nvenc=not args.cpu,
        )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
