# 有声书下载器

基于 **Rust + Rune** 原生 GPU 渲染 UI 框架打造的多平台有声书检索、试听、收藏与批量下载桌面工具，采用 **iOS 液态玻璃（Liquid Glass）**、全窗原生透明与极简空心细线条视觉设计，浅色/深色外观默认跟随 Windows 系统自动切换。

[English README](docs/README_EN.md) · [下载最新版（Latest Release）](https://github.com/luanshang/AudioBook-Downloader/releases/latest) · [历史版本与更新日志](https://github.com/luanshang/AudioBook-Downloader/releases) · [软件使用说明](docs/guide/%E8%BD%AF%E4%BB%B6%E4%BD%BF%E7%94%A8%E8%AF%B4%E6%98%8E.md) · [抓包 Skill 文档](docs/SKILL.md)

> 请仅在拥有合法授权的范围内使用本项目。下载内容的版权归原权利人所有，使用者应遵守相关法律法规、平台规则和版权要求。

## 效果预览

### 1. 3D 实体仿真书架 · 悬停抽书、本地导入与自由装帧
> 支持「实体仿真 / 网格封面 / 行卡列表」三种视图、60fps 平滑抽书、拖拽自由排序、单本五态摆放与本地有声书文件夹一键导入。

![3D 实体仿真书架预览](./assets/nomo-img-09143658896d5ef5183195dc.png)

### 2. 在线搜索、千集曲目列表与底部悬浮「播放列表」
> 搜索结果展示封面缩略图与自动换行书名，曲目列表支持表头「序号 / 时长」双向排序、拖拽列宽与 `Shift + 滚轮` 横移；底部无外壳融合播放器支持 WSOLA `0.5x ~ 3.0x` 变速不变调及右下角悬浮播放队列。

![在线搜索与悬浮播放列表预览](./assets/nomo-img-f2dfa8b66c06c0b5994db285.png)

### 3. 全本批量下载 · 音质选择与加密音频自动降级
> 点击「全部下载」弹出默认音质选择窗（标准 / 高清 / 极致预估体积），搭配「加密音频自动降级」与可配置防风控下载间隔，大部头专辑也能稳妥下载。

![批量下载音质选择预览](./assets/nomo-img-658a5fbd7f838d303fa3932d.png)

## 下载安装

前往 **[GitHub Releases（Latest）](https://github.com/luanshang/AudioBook-Downloader/releases/latest)** 下载最新 Windows 双语安装程序（`AudioBook Downloader-v*-setup.exe`）：

- 安装程序支持**简体中文 / English**，且界面语言与浅色/深色风格默认均自动跟随 Windows 系统设置。
- 安装版配置、书架、封面缓存与运行日志自动持久化至 `%LOCALAPPDATA%\AudioBook Downloader\`，无需管理员权限即可正常保存。

## 支持来源与能力一览

| 来源 | 搜索 / 解析 | 试听 & 倍速不变调 | 批量下载 & 断点续传 | 加密处理 | 书架收藏 & 播放列表 |
| :--- | :---: | :---: | :---: | :---: | :---: |
| **懒人听书（App / 微信）** | 缓存 + 强制刷新 | 支持（断点续播） | 选中 / 分区 / 全本 | 自动降级普通音质 | 支持 |
| **喜马拉雅** | 免登录关键词搜索 + 专辑 ID 解析 | 支持（断点续播） | 选中 / 批量 + 自动转码 | 内置密链解密 + 降级 | 支持 |
| **起点听书** | 关键词搜索 + 章节 | 支持（断点续播） | 独立 Cookie 试听 | 独立会话 | 支持 |
| **本地导入有声书** | 文件夹自然序扫描 | 支持（断点续播） | 本地直读（9 种格式） | 自动识别目录封面 | 支持 |

## 核心特性

- **全窗真透明 iOS 液态玻璃 & 极简细线条 UI**：
  - 原生无边框窗口支持真透明毛玻璃（默认 20% 通透液态玻璃、去圆框透明纯 LOGO，浅色/深色自动跟随系统），可在设置中切换 **iOS 液态玻璃 / 亚克力磨砂** 并调节窗口透明度、模糊度与石墨灰等 6 套强调色。
  - 全套 `1.65px` 极简空心细线条矢量图标、1080P 高密度抗锯齿圆角描边、内置 **Leon Sans** 可变字体、无外壳底部融合播放器与自动消失可复制悬浮 Toast。
- **3D 拟真书架、本地导入与安全移除**：
  - 支持**实体仿真 / 网格封面 / 行卡列表**三种视图，实体书脊支持 60fps 悬停抽书、直接拖拽排序、单本五态独立摆放（竖立 / 平躺 / 左倾 / 右倾 / 展陈）。
  - 点击顶部 **「导入」** 即可导入本地有声书文件夹（支持 `mp3/m4a/m4b/aac/flac/wav/ogg/opus/wma`，自然序排列并自动识别封面），点击书本直接播放。
  - 点击移除时弹出二次确认框 **「是否一并删除本地已下载文件？」**，避免误删珍贵音频。
  - 内置可拖动半透明「编辑书籍信息」悬浮窗，支持自定义封面/书脊（网络或本地相册）、8 种拟真书脊款式以及独立调节书脊宽度、封面宽度与书高。
- **可视化「登录配置 · 智能解析」与图文「使用说明」中心**：
  - 左侧边栏「使用说明」正上方内置 **「登录配置」** 快捷入口：上方支持粘贴 Reqable 原始 HTTP 请求、cURL、JSON 或 Cookie 一键 **「智能解析」**（自动解码 `%3D` 与别名映射），下方展示带中文翻译的键值对输入框（如 `ClientVersion（客户端版本）`、`token（登录令牌）`），保存后直接替换 `config/lrts_app_auth.json` 或 `config/settings.json` 并立即生效。
  - 首页首位卡片直达「使用说明」：左右分栏 + 可折叠树形目录（默认全展开），内置 Markdown 与本地截图内联渲染（点击查看大图）、提示词/代码块一键复制，涵盖三大平台 **手动抓包（MuMu 模拟器 + Reqable）** 与 **AI 辅助抓包（提示词 / Reqable MCP）** 教程及 7 步交互式「新手引导」。
- **原生音频播放、悬浮播放列表与 WSOLA 变速不变调**：
  - 内置 `0.5x ~ 3.0x` 实时 WSOLA 变速不变调引擎，倍速不改变人声音调；自动记忆播放倍速与各平台/本地单集断点进度，支持播完自动连播下一集及重启续播。
  - 底部播放控件内置 **「播放列表」** 按钮，随时弹出右下角悬浮玻璃队列一键切集。
- **系统级全局快捷键 & 鼠标侧键自定义**：
  - 内置 Windows 原生系统级全局热键（**全局 · 播放/暂停**、**全局 · 上一集**、**全局 · 下一集**），即使窗口最小化或后台运行也能直接控制播放；**默认均不设置**，避免与常用软件冲突，按需在「设置 → 快捷键」中录制自定义。
  - 支持应用内快捷键与鼠标侧键自定义（默认鼠标侧键控制后退/前进与关闭弹窗）。
- **高效曲目列表、转码与自定义壁纸**：
  - 曲目表头支持点击 **「序号 / 时长」** 双向排序、拖拽拉宽列宽及 `Shift + 鼠标滚轮` / 横向滚动条浏览超长标题。
  - 内置 4 套动态流光壁纸，支持导入本地静态图片（PNG/JPG/WebP）与循环静音视频（MP4/MOV/WebM）壁纸；内置 FFmpeg 批量转码（M4A/M4B/AAC → MP3，可调码率与倍速）。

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

# 运行单元测试与 Rune 无头界面测试（15 项测试）
cargo test --offline

# 发布版构建
cargo build --release --offline

# 编译 Windows 双语安装程序（自动打包图文教程，保留 Release/ 中的历史版本）
python build\packaging\build_all.py --offline
```

安装程序输出至 `Release/AudioBook Downloader-v0.0.7-setup.exe`（`Release/` 目录已由 `.gitignore` 忽略，发布包统一托管于 [GitHub Releases](https://github.com/luanshang/AudioBook-Downloader/releases/latest)）。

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
Cargo.toml               Rust 工程与内置 third_party/rune 依赖配置（当前版本 0.0.7）
build.rs                 Windows 可执行文件资源与图标嵌入脚本
third_party/rune/        内嵌的 Rune 框架源码与 vendor 补丁（含 WSOLA 变速不变调）
assets/                  内嵌应用图标、SVG 图标、README 预览图与 Leon Sans 字体资源
config/                  本地认证与运行配置（lrts_app_auth.json 与 settings.json 已忽略）
docs/
  README_EN.md           英文 README
  SKILL.md               Reqable 抓包与 MCP 协作 Skill 文档
  guide/                 内置「使用说明」Markdown 教程与配图（原始抓包样本目录已忽略）
build/
  scripts/build_release.py   编译并整理打包暂存目录（含教程与配图，排除敏感样本）
  packaging/build_all.py     编译并调用 Inno Setup 生成安装程序（保留历史版本）
  packaging/installer.iss    中英双语 Inno Setup 安装脚本（语言与明暗主题默认跟随系统）
src/
  main.rs                Rune 无边框应用入口、字体加载、无头场景与 14 项单元/UI 测试
  player.rs              基于 rune::Player::audio 的原生音频播放（在线流 + 本地文件断点续播）
  worker.rs              后台线程池、增量缓存、封面拉取、本地书库扫描与 Waker 事件通道
  core/
    global_hotkey.rs     Windows 原生系统级全局热键管理器（RegisterHotKey）
    lrts_api.rs          懒人听书 API（移动端 App / 微信小程序）
    ximalaya_api.rs      喜马拉雅专辑解析与曲目接口
    qidian_api.rs        起点听书搜索、章节与播放接口
    decrypt.rs           喜马拉雅加密音频链接解密
    downloader.rs        流式断点续传下载器（Range + .part + 下载间隔控制）
    converter.rs         FFmpeg M4A→MP3 批量转换器
    settings.rs          设置、书架、壁纸、快捷键、播放进度/倍速与搜索缓存持久化
    logger.rs            文件与控制台日志（%LOCALAPPDATA%\AudioBook Downloader\logs\）
  ui/
    shell.rs             无边框顶栏、极简细线侧栏、弹出式设置/登录配置、播放列表抽屉与 Toast
    mod.rs               无外壳融合底部播放器（含播放列表按钮）、可排序/调宽表头与双向滚动
    glass.rs             iOS 液态玻璃 / 亚克力材质体系、1080P 抗锯齿圆角与极简矢量图标库
    wallpaper.rs         动态流光 / 静态图片 / 循环视频壁纸渲染层
    wallpaper_page.rs    壁纸与外观自定义页面（集成于设置弹窗）
    overview.rs          首页（使用说明首位直达、本地有声书库、缓存与任务分布）
    bookshelf.rs         3D 拟真书架、本地导入、移除确认弹窗、拖拽排序与可拖动书籍编辑窗
    guide.rs             左右可折叠图文 Markdown 使用说明中心与 7 步交互式新手引导
    login_config.rs      平台登录配置弹窗（智能解析 cURL/HTTP/JSON/Cookie + 中文注释键值对）
    state.rs             应用全局状态、全局/应用内快捷键、本地队列与后台事件轮询
    lrts.rs              懒人听书页面、登录弹窗与全部下载音质确认窗
    ximalaya.rs          喜马拉雅页面与登录弹窗
    qidian.rs            起点听书页面与登录弹窗
    settings.rs          弹出式设置（通用与转码、壁纸与外观、全局/应用内快捷键、免责声明与关于）
```

## 隐私与安全提示

- Cookie、`token`、`imei`、`lrid`、`duId`、`sc`、`shield_token` 及原始抓包样本均为敏感凭据，切勿上传或提交到公开 Git 仓库。
- 本项目 `.gitignore` 已默认忽略 `config/lrts_app_auth.json`、`config/settings.json` 及 `docs/guide/原始请求+响应示例/`。

## 许可证与免责声明

请遵守相关法律法规及第三方平台服务条款，仅在拥有合法授权的范围内使用本项目。
