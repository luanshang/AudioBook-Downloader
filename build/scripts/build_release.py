#!/usr/bin/env python3
"""打包 Rust + Rune 便携版目录，供开发测试与 Inno Setup / WiX 安装包使用。"""

from __future__ import annotations

import argparse
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
STAGING_DIR = ROOT / "build" / "staging"
CARGO_RELEASE_EXE = ROOT / "target" / "release" / "audiobook-downloader.exe"
TARGET_EXE_NAME = "有声书下载器.exe"


def build_cargo_release(offline: bool = False) -> Path:
    cmd = ["cargo", "build", "--release"]
    if offline:
        cmd.append("--offline")
    print("\n> " + " ".join(cmd))
    subprocess.run(cmd, cwd=ROOT, check=True)
    if not CARGO_RELEASE_EXE.is_file():
        raise FileNotFoundError(f"Release 可执行文件不存在: {CARGO_RELEASE_EXE}")
    return CARGO_RELEASE_EXE


def stage_portable(exe_path: Path) -> Path:
    print(f"\n[整理打包暂存目录] {STAGING_DIR}")
    if STAGING_DIR.exists():
        shutil.rmtree(STAGING_DIR)
    STAGING_DIR.mkdir(parents=True, exist_ok=True)

    # 主程序（SVG 图标与字体均已编译内嵌进可执行文件）
    shutil.copy2(exe_path, STAGING_DIR / TARGET_EXE_NAME)

    # 复制认证示例配置（不打包用户个人密钥）
    example_auth = ROOT / "config" / "lrts_app_auth.example.json"
    if example_auth.is_file():
        cfg_dir = STAGING_DIR / "config"
        cfg_dir.mkdir(parents=True, exist_ok=True)
        shutil.copy2(example_auth, cfg_dir / example_auth.name)

    # 复制「使用说明」Markdown 教程及配图（严格排除含敏感样本的「原始请求+响应示例」目录）
    guide_src = ROOT / "docs" / "guide"
    if guide_src.is_dir():
        guide_dst = STAGING_DIR / "docs" / "guide"
        guide_dst.mkdir(parents=True, exist_ok=True)
        for item in guide_src.iterdir():
            if item.name == "原始请求+响应示例":
                continue
            if item.is_file() and item.suffix.lower() in (".md", ".png", ".jpg", ".jpeg", ".webp"):
                shutil.copy2(item, guide_dst / item.name)
            elif item.is_dir() and item.name == "assets":
                shutil.copytree(item, guide_dst / "assets", dirs_exist_ok=True)

    # 若本地放置了 ffmpeg.exe，一并带入安装目录
    for candidate in (ROOT / "assets" / "ffmpeg.exe", ROOT / "app" / "resources" / "ffmpeg.exe"):
        if candidate.is_file():
            assets_dir = STAGING_DIR / "assets"
            assets_dir.mkdir(parents=True, exist_ok=True)
            shutil.copy2(candidate, assets_dir / "ffmpeg.exe")
            break

    return STAGING_DIR


def main() -> int:
    parser = argparse.ArgumentParser(description="构建 Rust + Rune 便携版目录。")
    parser.add_argument("--skip-cargo", action="store_true", help="跳过 cargo build --release，直接使用已有产物")
    parser.add_argument("--offline", action="store_true", help="以 --offline 模式运行 cargo")
    args = parser.parse_args()

    try:
        exe = CARGO_RELEASE_EXE if args.skip_cargo else build_cargo_release(offline=args.offline)
        if not exe.is_file():
            raise FileNotFoundError(f"未找到可执行文件: {exe}")
        portable = stage_portable(exe)
        size_mb = (portable / TARGET_EXE_NAME).stat().st_size / (1024 * 1024)
        print(f"便携版已就绪: {portable / TARGET_EXE_NAME} ({size_mb:.2f} MB)")
        return 0
    except Exception as exc:
        print(f"打包失败: {exc}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
