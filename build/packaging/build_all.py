#!/usr/bin/env python3
r"""编译并打包 Windows 安装程序（Inno Setup EXE）到 Release 目录。

用法:
    python build\packaging\build_all.py [--version 0.0.4] [--skip-cargo] [--offline]
"""

from __future__ import annotations

import argparse
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
RELEASE_DIR = ROOT / "Release"
LEGACY_OUTPUT_DIR = ROOT / "build" / "output"
STAGING_DIR = ROOT / "build" / "staging"
ISS_FILE = ROOT / "build" / "packaging" / "installer.iss"

APP_SLUG = "AudioBook Downloader"
APP_VERSION = "0.0.4"

ISCC_FALLBACKS = [
    Path(r"C:\Program Files (x86)\Inno Setup 6\ISCC.exe"),
    Path(r"C:\Program Files\Inno Setup 6\ISCC.exe"),
    Path(r"C:\Program Files\Inno Setup 7\ISCC.exe"),
    Path(r"C:\Program Files (x86)\Inno Setup 7\ISCC.exe"),
]


def find_iscc() -> str | None:
    for name in ("ISCC.exe", "iscc"):
        found = shutil.which(name)
        if found:
            return found
    for candidate in ISCC_FALLBACKS:
        if candidate.is_file():
            return str(candidate)
    return None


def clean_previous_builds(version: str) -> None:
    for target in (LEGACY_OUTPUT_DIR, STAGING_DIR):
        if target.exists():
            shutil.rmtree(target)
    RELEASE_DIR.mkdir(parents=True, exist_ok=True)
    # 仅清理当前待打包版本的同名安装包及附属杂项，保留历史版本的 *-setup.exe 与 更新内容_*.md
    current_exe = f"{APP_SLUG}-v{version}-setup.exe"
    for item in RELEASE_DIR.iterdir():
        if not item.is_file():
            continue
        if (
            item.name == current_exe
            or item.suffix.lower() in (".zip", ".msi", ".sha256")
            or item.name == "latest.json"
        ):
            item.unlink()


def run_stage(skip_cargo: bool, offline: bool) -> None:
    cmd = [sys.executable, str(ROOT / "build" / "scripts" / "build_release.py")]
    if skip_cargo:
        cmd.append("--skip-cargo")
    if offline:
        cmd.append("--offline")
    subprocess.run(cmd, cwd=ROOT, check=True)


def build_installer(iscc: str, version: str) -> Path:
    print(f"编译 Inno Setup 安装程序 (v{version}) ...")
    subprocess.run([iscc, f"/DMyAppVersion={version}", str(ISS_FILE)], cwd=ROOT, check=True)
    out_exe = RELEASE_DIR / f"{APP_SLUG}-v{version}-setup.exe"
    if not out_exe.is_file():
        raise FileNotFoundError(f"安装程序未生成: {out_exe}")
    return out_exe


def main() -> int:
    parser = argparse.ArgumentParser(description="编译并打包 Windows 安装程序到 Release 目录（仅输出 setup.exe）")
    parser.add_argument("--version", default=APP_VERSION, help="发行版本号（默认 0.0.4）")
    parser.add_argument("--skip-cargo", action="store_true", help="跳过 cargo build --release，直接使用已有产物")
    parser.add_argument("--offline", action="store_true", help="以 --offline 模式运行 cargo")
    args = parser.parse_args()

    iscc = find_iscc()
    if not iscc:
        print("未找到 ISCC.exe，请安装 Inno Setup 6/7。", file=sys.stderr)
        return 1

    clean_previous_builds(args.version)
    try:
        run_stage(skip_cargo=args.skip_cargo, offline=args.offline)
        out_exe = build_installer(iscc, args.version)
    finally:
        if STAGING_DIR.exists():
            shutil.rmtree(STAGING_DIR)

    size_mb = out_exe.stat().st_size / (1024 * 1024)
    print(f"\n打包完成：{out_exe} ({size_mb:.2f} MB)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
