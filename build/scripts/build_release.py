#!/usr/bin/env python3
"""打包便携版（PyInstaller），供开发测试与 Inno Setup 安装包使用。"""

from __future__ import annotations

import argparse
import importlib.util
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path


ROOT = Path(__file__).resolve().parent.parent.parent
QRC = ROOT / "app" / "qml" / "resource.qrc"
QRC_PY = ROOT / "app" / "qml" / "app_qml_rc.py"
RELEASE_DIR = ROOT / "build" / "output"
RELEASE_PORTABLE_DIR = RELEASE_DIR / "有声书下载器_便携版"


def run(args: list[str], cwd: Path = ROOT, env: dict[str, str] | None = None) -> None:
    command = [str(sys.executable), *args]
    print("\n> " + " ".join(f'"{item}"' if " " in item else item for item in command))
    subprocess.run(command, cwd=cwd, env=env, check=True)


def find_rcc() -> Path:
    spec = importlib.util.find_spec("PySide6")
    if spec and spec.origin:
        candidate = Path(spec.origin).parent / "rcc.exe"
        if candidate.is_file():
            return candidate
    candidate = shutil.which("pyside6-rcc") or shutil.which("rcc")
    if candidate:
        return Path(candidate)
    raise FileNotFoundError(
        "找不到 PySide6 rcc.exe。请确认当前 Python 环境已安装 PySide6。"
    )


def compile_qml_resources() -> None:
    rcc = find_rcc()
    print(f"\n[1/2] 编译 QML 资源: {rcc}")
    subprocess.run(
        [str(rcc), "--generator", "python", str(QRC), "-o", str(QRC_PY)],
        cwd=ROOT,
        check=True,
    )


def build_portable(work_dir: Path) -> Path:
    print("\n[2/2] 打包便携版")
    dist_dir = work_dir / "dist"
    build_dir = work_dir / "build"
    run([
        "-m", "PyInstaller", str(ROOT / "build" / "packaging" / "lrts.spec"),
        "--noconfirm", "--clean",
        "--distpath", str(dist_dir),
        "--workpath", str(build_dir),
    ])
    portable_dir = dist_dir / "有声书下载器_便携版"
    exe = portable_dir / "有声书下载器.exe"
    if not exe.is_file():
        raise FileNotFoundError(f"便携版主程序不存在: {exe}")
    return portable_dir


def verify_qml_startup() -> None:
    print("\n[验证] QML 页面启动")
    script = '''
import sys
from PySide6.QtCore import QUrl, QTimer
from PySide6.QtGui import QGuiApplication
from PySide6.QtQml import QQmlApplicationEngine
import app.qml.app_qml_rc
from FluentUI import FluentUI
app = QGuiApplication(sys.argv)
engine = QQmlApplicationEngine()
FluentUI.registerTypes(engine)
engine.load(QUrl("qrc:/qml/App.qml"))
if not engine.rootObjects():
    raise SystemExit("QML root object failed to load")
def check_main_window():
    if not any(window.isVisible() for window in app.topLevelWindows()):
        print("QML main window failed to become visible", file=sys.stderr)
        app.exit(1)
        return
    app.quit()
QTimer.singleShot(1000, check_main_window)
sys.exit(app.exec())
'''
    env = os.environ.copy()
    env["QT_QPA_PLATFORM"] = "offscreen"
    subprocess.run([str(sys.executable), "-c", script], cwd=ROOT, env=env, check=True)


def publish(portable_dir: Path) -> None:
    print(f"\n[发布] 汇总文件到: {RELEASE_DIR}")
    RELEASE_DIR.mkdir(parents=True, exist_ok=True)
    shutil.copytree(portable_dir, RELEASE_PORTABLE_DIR, dirs_exist_ok=True)


def main() -> int:
    parser = argparse.ArgumentParser(
        description="打包便携版（PyInstaller），安装包请用 build_all.py 生成 Inno EXE/MSI。"
    )
    parser.add_argument(
        "--skip-qml",
        action="store_true",
        help="跳过 QML 资源编译，使用现有 app_qml_rc.py。",
    )
    args = parser.parse_args()

    try:
        if not args.skip_qml:
            compile_qml_resources()
        else:
            print("\n[1/2] 跳过 QML 资源编译")
        with tempfile.TemporaryDirectory(prefix="audiobook-build-") as temp_dir:
            work_dir = Path(temp_dir)
            portable_dir = build_portable(work_dir)
            verify_qml_startup()
            publish(portable_dir)
    except subprocess.CalledProcessError as exc:
        print(f"\n打包失败，退出码: {exc.returncode}", file=sys.stderr)
        return exc.returncode or 1
    except (FileNotFoundError, OSError) as exc:
        print(f"\n打包失败: {exc}", file=sys.stderr)
        return 1

    print("\n打包完成:")
    print(f"  便携版: {RELEASE_PORTABLE_DIR}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())