# 有声书下载器（Rust + Rune）

基于 **Rust + Rune** 原生 GPU 渲染 UI 框架的多平台有声内容检索、试听与下载工具，采用 **macOS 液态玻璃（Liquid Glass）** 无边框视觉设计。

[English README](docs/README_EN.md) · [v0.0.2 更新内容](Release/更新内容_v0.0.2.md)

> 请仅在拥有合法授权的范围内使用本项目。下载内容的版权归原权利人所有，使用者应遵守相关法律法规、平台规则和版权要求。

## 核心特性

- **液态玻璃无边框 UI**：无边框原生窗口（右上角 Windows 风格 `─` / `□` / `✕` 控件）、半透明磨砂玻璃卡片、内置 **Leon Sans** 可变字体、无外壳底部融合播放器与实时音频频谱条。
- **丰富交互动效**：顶部导航物理弹簧滑块、`blur_replace` 毛玻璃页面切换、KPI 里程表数字滚动、卡片缩放过渡与列表按压反馈。
- **自定义动态 / 静态壁纸**：内置 4 套深/浅动态环境流光壁纸，支持自定义本地图片（PNG/JPG/WebP）与本地循环视频（MP4/MOV/WebM）壁纸及遮罩调节；深浅主题主要随背景变换而保持组件通透一致。
- **概览仪表盘**：汇总本地有声书库扫描结果、下载统计与多平台任务分布。
- **懒人听书**：支持移动端 App / 微信小程序 / Web 三种登录模式，搜索专辑与主播、分页加载章节（每页 50 集，支持加载全部）、原生试听、按选中 / 集数范围 / 全部批量下载（断点续传）。
- **喜马拉雅**：通过专辑网址或 ID 解析曲目列表、内置加密音频链接解密（`get_sound_crypt_link`）、试听与批量下载。
- **起点听书**：搜索书籍、加载章节、试听及独立 Cookie 配置。
- **缓存、转码与设置**：持久化搜索与专辑缓存（支持刷新强制重新请求）、按专辑名自动建下载目录、内置 FFmpeg 批量转码（M4A/M4B/AAC → MP3，可调码率与倍速）、日志查看与免责声明。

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

# 清理旧构建并编译 Windows 双语安装程序（仅输出 setup.exe）
python build\packaging\build_all.py
```

安装程序输出至 `Release/AudioBook Downloader-v0.0.2-setup.exe`，内置简体中文与 English 两种语言，默认自动跟随系统显示语言。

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
Cargo.toml               Rust 工程与内置 third_party/rune 依赖配置（当前版本 0.0.2）
third_party/rune/        内嵌的 Rune 框架源码与 vendor 补丁（独立可编译）
Release/                 发布目录（存放安装程序与 更新内容_v0.0.2.md）
assets/                  内嵌 SVG 图标与 Leon Sans 字体资源
config/                  本地认证与运行配置（lrts_app_auth.json 已加入忽略）
build/
  scripts/build_release.py   编译并整理打包暂存目录
  packaging/build_all.py     清理旧产物并调用 Inno Setup 生成安装程序
  packaging/installer.iss    中英双语 Inno Setup 安装脚本（默认跟随系统语言）
src/
  main.rs                Rune 无边框应用入口、字体加载与无头场景测试
  player.rs              基于 rune::Player::audio 的原生音频播放封装
  worker.rs              后台线程池、本地书库扫描与 rune::Waker 事件通道
  core/
    lrts_api.rs          懒人听书 API（Web / 微信 / App 三模式）
    ximalaya_api.rs      喜马拉雅专辑解析与曲目接口
    qidian_api.rs        起点听书搜索、章节与播放接口
    decrypt.rs           喜马拉雅加密音频链接解密
    downloader.rs        流式断点续传下载器（Range + .part）
    converter.rs         FFmpeg M4A→MP3 批量转换器
    settings.rs          设置、壁纸配置、认证与搜索缓存持久化
    logger.rs            文件与控制台日志（logs/app.log）
  ui/
    shell.rs             无边框顶栏、弹簧滑块导航、窗口控件与页面模糊过渡
    mod.rs               无外壳融合底部播放器与公共组件
    glass.rs             液态玻璃材质体系、KPI 滚动卡片与音频频谱条
    wallpaper.rs         动态流光 / 静态图片 / 循环视频壁纸渲染层
    wallpaper_page.rs    壁纸与外观自定义页面
    overview.rs          数据概览仪表盘与本地书库页面
    state.rs             应用全局状态与后台事件处理
    lrts.rs              懒人听书页面与登录弹窗
    ximalaya.rs          喜马拉雅页面与登录弹窗
    qidian.rs            起点听书页面与登录弹窗
    settings.rs          通用设置、转码工具、免责声明与关于页面
```

## 许可证与免责声明

请遵守相关法律法规及第三方平台服务条款，仅在拥有合法授权的范围内使用本项目。
