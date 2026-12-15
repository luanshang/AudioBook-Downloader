#!/usr/bin/env python3
r"""编译并打包双版本 Windows 安装程序（Inno Setup EXE）到 Release 目录：

1. 轻装版（不含 FFmpeg，支持软件内按需自动下载）：
   Release\AudioBook Downloader_v{version}-Lite-Setup.exe
2. 完整版（内置最新且通过可用性校验的 FFmpeg，离线开箱即用）：
   Release\AudioBook Downloader_v{version}-Full-FFmpeg_{ffmpeg_ver}-Setup.exe

用法:
    python build\packaging\build_all.py [--version 0.1.1] [--skip-cargo] [--offline] [--lite-only]
"""

from __future__ import annotations

import argparse
import re
import shutil
import subprocess
import sys
import urllib.request
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
RELEASE_DIR = ROOT / "Release"
LEGACY_OUTPUT_DIR = ROOT / "build" / "output"
STAGING_DIR = ROOT / "build" / "staging"
FFMPEG_CACHE_DIR = ROOT / "build" / "packaging" / "ffmpeg_cache"
ISS_FILE = ROOT / "build" / "packaging" / "installer.iss"

APP_SLUG = "AudioBook Downloader"
APP_VERSION = "0.1.1"

GYAN_RELEASE_VERSION_URL = "https://www.gyan.dev/ffmpeg/builds/release-version"
FFMPEG_DOWNLOAD_URLS = [
    ("Gyan.dev 官方最新发行版", "https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip"),
    ("GitHub 镜像加速源 (BtbN)", "https://ghfast.top/https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip"),
    ("GitHub BtbN 官方备用源", "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip"),
]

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


def verify_ffmpeg_binary(exe: Path) -> tuple[bool, str]:
    """验证 ffmpeg.exe 可正常执行且包含核心音频编码器（aac / libmp3lame / flac）。"""
    if not exe.is_file() or exe.stat().st_size < 1024 * 1024:
        return False, "文件不存在或体积异常"
    try:
        ver_proc = subprocess.run(
            [str(exe), "-version"],
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            timeout=15,
        )
        if ver_proc.returncode != 0:
            return False, f"-version 返回非零状态码 {ver_proc.returncode}"
        first_line = (ver_proc.stdout.splitlines() or [""])[0].strip()
        if "ffmpeg version" not in first_line.lower():
            return False, f"输出异常: {first_line}"

        enc_proc = subprocess.run(
            [str(exe), "-hide_banner", "-encoders"],
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            timeout=15,
        )
        encoders_out = enc_proc.stdout.lower()
        for required in ("aac", "libmp3lame", "flac"):
            if required not in encoders_out:
                return False, f"缺少必需音频编码器: {required}"
        return True, first_line
    except Exception as exc:
        return False, f"执行校验异常: {exc}"


def fetch_latest_ffmpeg_version() -> str | None:
    try:
        req = urllib.request.Request(
            GYAN_RELEASE_VERSION_URL,
            headers={"User-Agent": "AudioBook-Downloader-Builder/1.0"},
        )
        with urllib.request.urlopen(req, timeout=15) as resp:
            text = resp.read().decode("utf-8", errors="ignore").strip()
            return text if text else None
    except Exception as exc:
        print(f"[FFmpeg] 查询官方最新版本号失败（{exc}）", file=sys.stderr)
        return None


def download_and_extract_ffmpeg(target_exe: Path) -> None:
    FFMPEG_CACHE_DIR.mkdir(parents=True, exist_ok=True)
    zip_path = FFMPEG_CACHE_DIR / "ffmpeg-essentials.zip"

    last_err = ""
    downloaded = False
    for name, url in FFMPEG_DOWNLOAD_URLS:
        print(f"[FFmpeg] 正在从 {name} 下载最新构建...")
        try:
            req = urllib.request.Request(url, headers={"User-Agent": "AudioBook-Downloader-Builder/1.0"})
            with urllib.request.urlopen(req, timeout=300) as resp, open(zip_path, "wb") as f:
                total = int(resp.headers.get("Content-Length") or 0)
                done = 0
                last_pct = -1
                while True:
                    chunk = resp.read(256 * 1024)
                    if not chunk:
                        break
                    f.write(chunk)
                    done += len(chunk)
                    if total > 0:
                        pct = int(done * 100 / total)
                        if pct >= last_pct + 10 or pct == 100:
                            last_pct = pct
                            print(f"  进度: {done / (1024 * 1024):.1f} / {total / (1024 * 1024):.1f} MB ({pct}%)")
            downloaded = True
            break
        except Exception as exc:
            last_err = f"{name}: {exc}"
            print(f"  下载失败 ({last_err})，尝试下一个源...", file=sys.stderr)
            if zip_path.exists():
                zip_path.unlink()

    if not downloaded:
        raise RuntimeError(f"所有 FFmpeg 下载源均失败：{last_err}")

    print("[FFmpeg] 正在从压缩包提取 ffmpeg.exe ...")
    with zipfile.ZipFile(zip_path, "r") as zf:
        match = next(
            (n for n in zf.namelist() if n.lower().endswith("/ffmpeg.exe") or n.lower() == "ffmpeg.exe"),
            None,
        )
        if not match:
            raise RuntimeError("下载的压缩包中未找到 ffmpeg.exe")
        with zf.open(match) as src, open(target_exe, "wb") as dst:
            shutil.copyfileobj(src, dst)
    zip_path.unlink(missing_ok=True)


def parse_ffmpeg_version_tag(version_line: str, fallback: str = "") -> str:
    m = re.search(r"ffmpeg version\s+([0-9]+(?:\.[0-9]+)*)", version_line, re.IGNORECASE)
    if m:
        return m.group(1)
    cleaned = re.sub(r"[^0-9A-Za-z._-]+", "", fallback.strip())
    return cleaned or "latest"


def ensure_latest_ffmpeg() -> tuple[Path, str]:
    """编译打包前检测 FFmpeg 是否为官方最新发行版且可正常运行，返回 (exe路径, 版本号)。"""
    FFMPEG_CACHE_DIR.mkdir(parents=True, exist_ok=True)
    cached_exe = FFMPEG_CACHE_DIR / "ffmpeg.exe"
    version_file = FFMPEG_CACHE_DIR / "version.txt"

    cached_ver = version_file.read_text(encoding="utf-8").strip() if version_file.is_file() else ""
    remote_ver = fetch_latest_ffmpeg_version()
    cache_ok, cache_info = verify_ffmpeg_binary(cached_exe)

    if remote_ver:
        print(f"[FFmpeg] 官方最新发行版: {remote_ver}；本地缓存版本: {cached_ver or '无'}")
    else:
        print(f"[FFmpeg] 无法联网获取最新版本号，检查本地缓存: {cached_ver or '无'}")

    need_download = (not cache_ok) or (remote_ver is not None and cached_ver != remote_ver)
    if need_download:
        if remote_ver is None and cache_ok:
            ver_tag = parse_ffmpeg_version_tag(cache_info, cached_ver)
            print(f"[FFmpeg] 复用已校验本地缓存：{cache_info}")
            return cached_exe, ver_tag
        download_and_extract_ffmpeg(cached_exe)
        ok, info = verify_ffmpeg_binary(cached_exe)
        if not ok:
            raise RuntimeError(f"下载的 FFmpeg 不可用：{info}")
        ver_tag = parse_ffmpeg_version_tag(info, remote_ver or "")
        if remote_ver:
            version_file.write_text(remote_ver, encoding="utf-8")
        print(f"[FFmpeg] 校验通过（最新且可用）：{info}")
        return cached_exe, ver_tag

    ver_tag = parse_ffmpeg_version_tag(cache_info, remote_ver or cached_ver)
    print(f"[FFmpeg] 本地缓存已是最新且可用：{cache_info}")
    return cached_exe, ver_tag


def clean_previous_builds(version: str) -> None:
    for target in (LEGACY_OUTPUT_DIR, STAGING_DIR):
        if target.exists():
            shutil.rmtree(target)
    RELEASE_DIR.mkdir(parents=True, exist_ok=True)
    # 仅清理当前待打包版本的同名/旧命名安装包及附属杂项，保留历史版本
    legacy_prefixes = (
        f"{APP_SLUG}-v{version}-",
        f"{APP_SLUG}_v{version}-",
    )
    for item in RELEASE_DIR.iterdir():
        if not item.is_file():
            continue
        if (
            any(item.name.startswith(p) and item.suffix.lower() == ".exe" for p in legacy_prefixes)
            or item.suffix.lower() in (".zip", ".msi", ".sha256")
            or item.name == "latest.json"
        ):
            item.unlink()


def run_stage(skip_cargo: bool, offline: bool, no_ffmpeg: bool, ffmpeg_path: Path | None = None) -> None:
    cmd = [sys.executable, str(ROOT / "build" / "scripts" / "build_release.py")]
    if skip_cargo:
        cmd.append("--skip-cargo")
    if offline:
        cmd.append("--offline")
    if no_ffmpeg:
        cmd.append("--no-ffmpeg")
    if ffmpeg_path is not None:
        cmd.extend(["--ffmpeg", str(ffmpeg_path)])
    subprocess.run(cmd, cwd=ROOT, check=True)


def build_installer(iscc: str, version: str, base_name: str, tag: str) -> Path:
    print(f"编译 Inno Setup 安装程序 v{version} [{tag}] -> {base_name}.exe ...")
    subprocess.run(
        [
            iscc,
            f"/DMyAppVersion={version}",
            f"/DMyOutputBaseName={base_name}",
            str(ISS_FILE),
        ],
        cwd=ROOT,
        check=True,
    )
    out_exe = RELEASE_DIR / f"{base_name}.exe"
    if not out_exe.is_file():
        raise FileNotFoundError(f"安装程序未生成: {out_exe}")
    return out_exe


def main() -> int:
    parser = argparse.ArgumentParser(description="编译并打包轻装版与内置 FFmpeg 完整版 Windows 安装程序")
    parser.add_argument("--version", default=APP_VERSION, help="发行版本号（默认 0.1.1）")
    parser.add_argument("--skip-cargo", action="store_true", help="跳过 cargo build --release，直接使用已有产物")
    parser.add_argument("--offline", action="store_true", help="以 --offline 模式运行 cargo（FFmpeg 检测仍会校验最新）")
    parser.add_argument("--lite-only", action="store_true", help="仅打包轻装版（跳过内置 FFmpeg 完整版）")
    args = parser.parse_args()

    iscc = find_iscc()
    if not iscc:
        print("未找到 ISCC.exe，请安装 Inno Setup 6/7。", file=sys.stderr)
        return 1

    ffmpeg_exe: Path | None = None
    ffmpeg_ver: str = ""
    if not args.lite_only:
        ffmpeg_exe, ffmpeg_ver = ensure_latest_ffmpeg()

    clean_previous_builds(args.version)
    outputs: list[Path] = []
    try:
        # 1. 轻装版（不含 FFmpeg，复用本次 cargo build 产物）
        run_stage(skip_cargo=args.skip_cargo, offline=args.offline, no_ffmpeg=True)
        lite_base = f"{APP_SLUG}_v{args.version}-Lite-Setup"
        outputs.append(build_installer(iscc, args.version, lite_base, "轻装版"))

        # 2. 内置最新 FFmpeg 完整版（直接复用刚编译好的可执行文件，无需二次 cargo build）
        if not args.lite_only and ffmpeg_exe is not None:
            run_stage(skip_cargo=True, offline=args.offline, no_ffmpeg=False, ffmpeg_path=ffmpeg_exe)
            full_base = f"{APP_SLUG}_v{args.version}-Full-FFmpeg_{ffmpeg_ver}-Setup"
            outputs.append(build_installer(iscc, args.version, full_base, f"完整版（内置 FFmpeg {ffmpeg_ver}）"))
    finally:
        if STAGING_DIR.exists():
            shutil.rmtree(STAGING_DIR)

    print("\n打包完成：")
    for p in outputs:
        size_mb = p.stat().st_size / (1024 * 1024)
        print(f"  - {p} ({size_mb:.2f} MB)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
