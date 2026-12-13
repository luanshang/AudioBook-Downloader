# 有声书下载器（Rust + Rune）

基于 **Rust + Rune** 原生 GPU 渲染 UI 框架的多平台有声内容检索、试听与下载工具，采用 **iOS 液态玻璃（Liquid Glass）** 与极简细线条无边框视觉设计。

[English README](docs/README_EN.md) · [下载最新版（Latest Release）](https://github.com/luanshang/AudioBook-Downloader/releases/latest) · [历史版本与更新日志](https://github.com/luanshang/AudioBook-Downloader/releases) · [抓包 Skill 文档](docs/SKILL.md)

> 请仅在拥有合法授权的范围内使用本项目。下载内容的版权归原权利人所有，使用者应遵守相关法律法规、平台规则和版权要求。

## 下载安装

前往 **[GitHub Releases（Latest）](https://github.com/luanshang/AudioBook-Downloader/releases/latest)** 下载最新 Windows 双语安装程序（`AudioBook Downloader-v*-setup.exe`），默认跟随系统显示语言（简体中文 / English）。

- 安装版配置、书架、封面缓存与运行日志自动持久化至 `%LOCALAPPDATA%\AudioBook Downloader\`，无需管理员权限即可正常保存。

## 核心特性

- **全窗真透明 iOS 液态玻璃 & 极简细线条 UI**：
  - 原生无边框窗口支持真透明毛玻璃（默认 20% 通透液态玻璃，可在设置中自由切换 **iOS 液态玻璃 / 亚克力磨砂** 与调节窗口透明度、模糊度及石墨等 6 套强调色）。
  - 左侧悬浮毛玻璃侧栏搭配右侧极简无边框融合内容区、全套 `1.65px` 极简空心细线条矢量图标、1080P 高密度抗锯齿圆角描边、内置 **Leon Sans** 可变字体、无外壳底部融合播放器与自动消失可复制悬浮 Toast。
- **3D 拟真书架与自定义装帧**：
  - 支持**实体仿真书架 / 网格封面 / 行卡列表**三种视图，实体书脊支持鼠标悬停平滑抽书动画、自由拖拽排序、单本摆放姿态切换（竖立 / 平躺 / 左倾 / 右倾 / 展陈）。
  - 内置可拖动半透明「编辑书籍信息」悬浮窗，支持自定义封面/书脊（网络链接或本地相册）、8 种拟真书脊款式（随机混搭 / 文库贴签 / 拼色头天 / 极简烫印 / 东方金丝 / 先锋画册 / 封面书脊 / 自定义图片）以及独立调节书脊宽度、封面宽度与书高。
- **内置「使用说明」中心 & 可视化「登录配置 · 智能解析」**：
  - 首页首位直达「使用说明」，采用左右双栏 + 可折叠树形目录（默认全展开），内置图文并茂的 Markdown 教程渲染器（支持本地截图内联预览、点击查看大图、代码块一键复制与在线编辑 `.md`）。
  - 覆盖懒人听书、喜马拉雅、起点听书三平台的 **手动抓包（MuMu 模拟器 + Reqable）** 与 **AI 辅助抓包（提示词 / Reqable MCP）** 教程。
  - 「使用说明」顶部内置 **「登录配置」** 可视化 JSON 编辑器：上方支持粘贴原始 HTTP 请求、cURL、JSON 或 Cookie 一键 **「智能解析」**（自动 URL 解码 `%3D` 与别名映射），下方提供带中文翻译的键值对输入框（如 `ClientVersion（客户端版本）`、`token（登录令牌）`），保存后直接替换 `config/lrts_app_auth.json` 或 `config/settings.json` 中的对应字段并立即生效。
  - 首次启动内置 7 步交互式「新手引导」，可随时在「使用说明」中重播。
- **原生音频播放与 WSOLA 变速不变调**：
  - 内置 `0.5x ~ 3.0x` 实时 WSOLA 变速不变调引擎，倍速不改变人声音调；自动记忆播放倍速与各平台单集断点进度，支持单集播完自动连播下一集及重启后自动续播。
- **高效曲目列表与交互体验**：
  - 搜索结果列表展示专辑封面缩略图并支持长书名自动换行；曲目列表支持点击表头 **「序号 / 时长」** 双向排序（顺序 / 逆序）、拖拽表头调整列宽以及 `Shift + 鼠标滚轮` / 横向滚动条顺滑查看超长标题。
  - 支持自定义快捷键与鼠标侧键绑定（默认鼠标侧键控制页面后退/前进，亦可自定义播放/暂停、切集、打开设置、切主题等）。
- **多平台检索、加密降级与批量下载**：
  - **懒人听书**：支持**移动端 App** 与**微信小程序**两种认证模式，「搜索（缓存）」/「重新搜索」、「更新集数」（基于缓存增量拉取）与「重新获取」（全量缓存不截断）；支持全部下载前选择默认音质、可配置下载间隔（0~3 秒 / 随机）与**加密音频自动降级**。
  - **喜马拉雅**：通过专辑网址或 ID 解析曲目列表、展示专辑封面、内置加密音频链接解密（`get_sound_crypt_link`）、试听与批量下载。
  - **起点听书**：搜索书籍、展示封面、加载章节、试听及独立 Cookie 配置。
- **转码与个性化壁纸**：
  - 在「设置 → 壁纸与外观」中内置 4 套深/浅动态环境流光壁纸，支持导入本地静态图片（PNG/JPG/WebP）与循环视频（MP4/MOV/WebM）壁纸。
  - 按专辑名自动创建下载目录、内置 FFmpeg 批量转码（M4A/M4B/AAC → MP3，可调码率与倍速）。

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

# 运行单元测试与 Rune 无头界面测试（13 项测试）
cargo test --offline

# 发布版构建
cargo build --release --offline

# 编译 Windows 双语安装程序（自动打包教程与配图，保留 Release/ 中的历史版本）
python build\packaging\build_all.py --offline
```

安装程序输出至 `Release/AudioBook Downloader-v0.0.6-setup.exe`（`Release/` 目录已由 `.gitignore` 忽略，发布包统一托管于 [GitHub Releases](https://github.com/luanshang/AudioBook-Downloader/releases/latest)）。

### Rune 无头渲染截图调试

```powershell
cargo run -- --snap overview.png --scene overview
cargo run -- --snap overview-light.png --scene overview-light
cargo run -- --snap bookshelf.png --scene bookshelf
cargo run -- --snap lrts.png --scene lrts
cargo run -- --snap ximalaya.png --scene ximalaya
cargo run -- --snap qidian.png --scene qidian
cargo run -- --snap guide.png --scene guide
cargo run -- --snap settings.png --scene settings
```

## 项目结构

```text
Cargo.toml               Rust 工程与内置 third_party/rune 依赖配置（当前版本 0.0.6）
build.rs                 Windows 可执行文件资源与图标嵌入脚本
third_party/rune/        内嵌的 Rune 框架源码与 vendor 补丁（含 WSOLA 变速不变调）
assets/                  内嵌应用图标、SVG 图标与 Leon Sans 字体资源
config/                  本地认证与运行配置（lrts_app_auth.json 与 settings.json 已忽略）
docs/
  README_EN.md           英文 README
  SKILL.md               Reqable 抓包与 MCP 协作 Skill 文档
  guide/                 内置「使用说明」Markdown 教程与配图（原始抓包样本目录已忽略）
build/
  scripts/build_release.py   编译并整理打包暂存目录（含教程与配图，排除敏感样本）
  packaging/build_all.py     编译并调用 Inno Setup 生成安装程序（保留历史版本）
  packaging/installer.iss    中英双语 Inno Setup 安装脚本（默认跟随系统语言）
src/
  main.rs                Rune 无边框应用入口、字体加载、无头场景与 13 项单元/UI 测试
  player.rs              基于 rune::Player::audio 的原生音频播放与断点续播封装
  worker.rs              后台线程池、增量缓存、封面拉取、本地书库扫描与 Waker 事件通道
  core/
    lrts_api.rs          懒人听书 API（移动端 App / 微信小程序）
    ximalaya_api.rs      喜马拉雅专辑解析与曲目接口
    qidian_api.rs        起点听书搜索、章节与播放接口
    decrypt.rs           喜马拉雅加密音频链接解密
    downloader.rs        流式断点续传下载器（Range + .part + 下载间隔控制）
    converter.rs         FFmpeg M4A→MP3 批量转换器
    settings.rs          设置、书架、壁纸、快捷键、播放进度/倍速与搜索缓存持久化
    logger.rs            文件与控制台日志（%LOCALAPPDATA%\AudioBook Downloader\logs\）
  ui/
    shell.rs             无边框顶栏、极简细线导航侧栏、弹出式设置/登录配置与悬浮 Toast
    mod.rs               无外壳融合底部播放器、可排序/拖拽列宽表头与双向滚动容器
    glass.rs             iOS 液态玻璃 / 亚克力材质体系、1080P 抗锯齿圆角、极简矢量图标库
    wallpaper.rs         动态流光 / 静态图片 / 循环视频壁纸渲染层
    wallpaper_page.rs    壁纸与外观自定义页面（集成于设置弹窗）
    overview.rs          首页（使用说明首位直达、本地有声书库、缓存与任务分布）
    bookshelf.rs         3D 拟真书架、拖拽排序、姿态切换与可拖动书籍信息编辑窗
    guide.rs             左右可折叠 Markdown 使用说明中心（含图文渲染与 7 步新手引导）
    login_config.rs      平台登录配置弹窗（智能解析 cURL/HTTP/JSON/Cookie + 中文注释键值对）
    state.rs             应用全局状态、快捷键/鼠标侧键处理与后台事件轮询
    lrts.rs              懒人听书页面、登录弹窗与全部下载音质确认窗
    ximalaya.rs          喜马拉雅页面与登录弹窗
    qidian.rs            起点听书页面与登录弹窗
    settings.rs          弹出式设置（通用与转码、壁纸与外观、快捷键、免责声明与关于）
```

## 隐私与安全提示

- Cookie、`token`、`imei`、`lrid`、`duId`、`sc`、`shield_token` 及原始抓包样本均为敏感凭据，切勿上传或提交到公开 Git 仓库。
- 本项目 `.gitignore` 已默认忽略 `config/lrts_app_auth.json`、`config/settings.json` 及 `docs/guide/原始请求+响应示例/`。

## 许可证与免责声明

请遵守相关法律法规及第三方平台服务条款，仅在拥有合法授权的范围内使用本项目。
