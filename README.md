# 有声书下载器（Rust + Rune）

基于 **Rust + Rune** 原生 GPU 渲染 UI 框架的多平台有声内容检索、试听与下载工具，采用 **macOS 液态玻璃（Liquid Glass）** 无边框视觉设计。

[English README](docs/README_EN.md) · [下载最新版（Latest Release）](https://github.com/luanshang/AudioBook-Downloader/releases/latest) · [历史版本与更新日志](https://github.com/luanshang/AudioBook-Downloader/releases)

> 请仅在拥有合法授权的范围内使用本项目。下载内容的版权归原权利人所有，使用者应遵守相关法律法规、平台规则和版权要求。

## 下载安装

前往 **[GitHub Releases（Latest）](https://github.com/luanshang/AudioBook-Downloader/releases/latest)** 下载最新 Windows 双语安装程序（`AudioBook Downloader-v*-setup.exe`），默认跟随系统显示语言（简体中文 / English）。

- 安装版配置、书架与运行日志自动持久化至 `%LOCALAPPDATA%\AudioBook Downloader\`，无需管理员权限即可正常保存。

## 核心特性

- **液态玻璃无边框 UI**：无边框原生窗口（右上角液态玻璃胶囊 Windows 控件）、半透明磨砂玻璃卡片、内置 **Leon Sans** 可变字体、无外壳底部融合播放器、实时音频频谱条与自动消失可复制悬浮提示条。
- **原生音频播放与 WSOLA 变速不变调**：内置 `0.5x ~ 3.0x` 实时 WSOLA 变速不变调引擎，倍速不改变人声音调；自动记忆播放倍速与各平台单集断点进度，支持重启后自动续播。
- **跨平台书架与概览仪表盘**：一键将懒人听书、喜马拉雅、起点听书专辑加入「书架」并快速打开；「概览」集中展示本地有声书库扫描结果、下载统计与多平台任务分布。
- **自定义动态 / 静态壁纸**：在「设置 → 壁纸与外观」中内置 4 套深/浅动态环境流光壁纸，支持导入本地图片（PNG/JPG/WebP）与循环视频（MP4/MOV/WebM）壁纸及遮罩调节。
- **懒人听书**：支持**微信小程序**（默认）与**移动端 App** 两种登录模式，支持「搜索（缓存）」/「重新搜索」、剧集「更新集数」（增量拉取）与「重新获取」（全量缓存不截断）、原生试听与断点续传批量下载。
- **喜马拉雅**：通过专辑网址或 ID 解析曲目列表、内置加密音频链接解密（`get_sound_crypt_link`）、试听与批量下载。
- **起点听书**：搜索书籍、加载章节、试听及独立 Cookie 配置。
- **转码与设置**：按专辑名自动建下载目录、内置 FFmpeg 批量转码（M4A/M4B/AAC → MP3，可调码率与倍速）、运行日志查看与免责声明。

## 运行环境

- Windows 10/11（64 位）
- Rust 工具链（Edition 2024）
- 内置 Rune 依赖目录：`third_party/rune/`（已随项目内嵌，无需额外外部路径）
- 打包安装程序需安装 Inno Setup 6 或 7（`ISCC.exe`）
- 音频格式转换可选依赖 `ffmpeg.exe`（放入 `assets/`、`app/resources/` 或系统 `PATH`）

## 构建、测试与打包

```powershell
# 开发运行
cargo run

# 运行单元测试与 Rune 无头界面测试
cargo test

# 发布版构建
cargo build --release

# 编译 Windows 双语安装程序（仅输出当前版本 setup.exe，保留历史版本）
python build\packaging\build_all.py
```

安装程序输出至 `Release/AudioBook Downloader-v0.0.4-setup.exe`（`Release/` 目录已由 `.gitignore` 忽略，发布包统一托管于 [GitHub Releases](https://github.com/luanshang/AudioBook-Downloader/releases/latest)）。

### Rune 无头渲染截图调试

```powershell
cargo run -- --snap overview.png --scene overview
cargo run -- --snap overview-light.png --scene overview-light
cargo run -- --snap lrts.png --scene lrts
cargo run -- --snap ximalaya.png --scene ximalaya
cargo run -- --snap qidian.png --scene qidian
cargo run -- --snap wallpaper.png --scene wallpaper
cargo run -- --snap settings.png --scene settings
```

## 项目结构

```text
Cargo.toml               Rust 工程与内置 third_party/rune 依赖配置（当前版本 0.0.4）
build.rs                 Windows 可执行文件资源与图标嵌入脚本
third_party/rune/        内嵌的 Rune 框架源码与 vendor 补丁（含 WSOLA 变速不变调）
assets/                  内嵌应用图标、SVG 图标与 Leon Sans 字体资源
config/                  本地认证与运行配置（lrts_app_auth.json 已加入忽略）
build/
  scripts/build_release.py   编译并整理打包暂存目录
  packaging/build_all.py     编译并调用 Inno Setup 生成安装程序（保留历史版本）
  packaging/installer.iss    中英双语 Inno Setup 安装脚本（默认跟随系统语言）
src/
  main.rs                Rune 无边框应用入口、字体加载与无头场景测试
  player.rs              基于 rune::Player::audio 的原生音频播放与断点续播封装
  worker.rs              后台线程池、增量缓存、本地书库扫描与 rune::Waker 事件通道
  core/
    lrts_api.rs          懒人听书 API（微信小程序 / 移动端 App）
    ximalaya_api.rs      喜马拉雅专辑解析与曲目接口
    qidian_api.rs        起点听书搜索、章节与播放接口
    decrypt.rs           喜马拉雅加密音频链接解密
    downloader.rs        流式断点续传下载器（Range + .part）
    converter.rs         FFmpeg M4A→MP3 批量转换器
    settings.rs          设置、书架、壁纸、播放进度/倍速与搜索缓存持久化
    logger.rs            文件与控制台日志（%LOCALAPPDATA%\AudioBook Downloader\logs\）
  ui/
    shell.rs             无边框顶栏、弹簧滑块导航、液态玻璃窗口控件与悬浮提示条
    mod.rs               无外壳融合底部播放器与公共组件
    glass.rs             液态玻璃材质体系、KPI 滚动卡片与音频频谱条
    wallpaper.rs         动态流光 / 静态图片 / 循环视频壁纸渲染层
    wallpaper_page.rs    壁纸与外观自定义页面（集成于设置页）
    bookshelf.rs         跨平台书架页面
    overview.rs          数据概览仪表盘与本地书库页面
    state.rs             应用全局状态与后台事件处理
    lrts.rs              懒人听书页面与登录弹窗
    ximalaya.rs          喜马拉雅页面与登录弹窗
    qidian.rs            起点听书页面与登录弹窗
    settings.rs          通用设置、壁纸与外观、转码工具、免责声明与关于页面
```

## 许可证与免责声明

请遵守相关法律法规及第三方平台服务条款，仅在拥有合法授权的范围内使用本项目。
