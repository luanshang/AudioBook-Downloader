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


def stage_portable(exe_path: Path, ffmpeg_path: Path | None = None, include_ffmpeg: bool = True) -> Path:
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

    # 按需带入 ffmpeg.exe（轻装版 --no-ffmpeg 不带入；完整版显式传入已校验的最新 ffmpeg.exe）
    if include_ffmpeg:
        selected_ffmpeg: Path | None = None
        if ffmpeg_path is not None and ffmpeg_path.is_file():
            selected_ffmpeg = ffmpeg_path
        else:
            candidate = ROOT / "assets" / "ffmpeg.exe"
            if candidate.is_file():
                selected_ffmpeg = candidate
        if selected_ffmpeg is not None:
            assets_dir = STAGING_DIR / "assets"
            assets_dir.mkdir(parents=True, exist_ok=True)
            shutil.copy2(selected_ffmpeg, assets_dir / "ffmpeg.exe")

    stage_qq_music_tools()

    return STAGING_DIR


# QQ 音乐 hook 解码器（自研 Frida launcher）。源码与 hook 脚本入库，二进制不入库。
# 打包时从本地已构建产物复制；缺失时仅告警，不中断打包。
QQ_HOOK_LAUNCHER_EXE = "qq-hook-launcher.exe"
QQ_HOOK_LAUNCHER_BUILD = ROOT / "tools" / "qq_hook_launcher" / "target" / "release" / QQ_HOOK_LAUNCHER_EXE


def stage_qq_music_tools() -> None:
    """把自研 QQ 音乐 hook launcher 复制到暂存目录的 tools/qqmusic 下。"""
    if not QQ_HOOK_LAUNCHER_BUILD.is_file():
        print(
            "[QQ 音乐解码器] 未找到已构建的 "
            f"{QQ_HOOK_LAUNCHER_EXE}（{QQ_HOOK_LAUNCHER_BUILD}）。\n"
            "  本次安装包将不含 QQ 音乐 hook 兜底能力。\n"
            "  构建方法：cd tools/qq_hook_launcher && cargo build --release\n"
            "  （需要 libclang 与 Frida devkit，详见 README「QQ 音乐加密音频」一节）"
        )
        return
    dst_dir = STAGING_DIR / "tools" / "qqmusic"
    dst_dir.mkdir(parents=True, exist_ok=True)
    shutil.copy2(QQ_HOOK_LAUNCHER_BUILD, dst_dir / QQ_HOOK_LAUNCHER_EXE)
    size = (dst_dir / QQ_HOOK_LAUNCHER_EXE).stat().st_size / (1024 * 1024)
    print(f"[QQ 音乐解码器] 已复制 {QQ_HOOK_LAUNCHER_EXE}（{size:.1f} MB）")


def main() -> int:
    parser = argparse.ArgumentParser(description="构建 Rust + Rune 便携版目录。")
    parser.add_argument("--skip-cargo", action="store_true", help="跳过 cargo build --release，直接使用已有产物")
    parser.add_argument("--offline", action="store_true", help="以 --offline 模式运行 cargo")
    parser.add_argument("--no-ffmpeg", action="store_true", help="不打包 ffmpeg.exe（轻装版）")
    parser.add_argument("--ffmpeg", default="", help="显式指定要打包进 assets/ffmpeg.exe 的路径")
    args = parser.parse_args()

    try:
        exe = CARGO_RELEASE_EXE if args.skip_cargo else build_cargo_release(offline=args.offline)
        if not exe.is_file():
            raise FileNotFoundError(f"未找到可执行文件: {exe}")
        ff_path = Path(args.ffmpeg) if args.ffmpeg else None
        portable = stage_portable(exe, ffmpeg_path=ff_path, include_ffmpeg=not args.no_ffmpeg)
        size_mb = (portable / TARGET_EXE_NAME).stat().st_size / (1024 * 1024)
        print(f"便携版已就绪: {portable / TARGET_EXE_NAME} ({size_mb:.2f} MB)")
        return 0
    except Exception as exc:
        print(f"打包失败: {exc}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
