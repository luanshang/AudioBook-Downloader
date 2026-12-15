# 有声书下载器

基于 **Rust + Rune** 原生 GPU 渲染 UI 框架打造的多平台有声书检索、试听、收藏、并发下载与多格式转码桌面工具，采用 **全窗真透明玻璃**、极细 `1px` 轮廓线与极简空心细线条视觉设计，支持一键切换 5 套主题预设及 Windows 11 原生透明 / 亚克力 / Accent Blur / 云母玻璃材质。

[English README](docs/README_EN.md) · [下载最新版（Latest Release）](https://github.com/luanshang/AudioBook-Downloader/releases/latest) · [历史版本与更新日志](https://github.com/luanshang/AudioBook-Downloader/releases) · [软件使用说明](docs/guide/%E8%BD%AF%E4%BB%B6%E4%BD%BF%E7%94%A8%E8%AF%B4%E6%98%8E.md) · [抓包 Skill 文档](docs/SKILL.md)

> 请仅在拥有合法授权的范围内使用本项目。下载内容的版权归原权利人所有，使用者应遵守相关法律法规、平台规则和版权要求。

## 效果预览

### 1. 3D 实体仿真书架 · 悬停抽书、右键姿态菜单与本地导入
> 支持「实体仿真 / 网格封面 / 行卡列表」三种视图、60fps 平滑抽书、拖拽自由排序、右键弹出液态玻璃摆放姿态菜单（竖立 / 平躺 / 左倾 / 右倾 / 展陈 / 左右移位 / 批量摆放）与本地有声书文件夹一键导入。

![3D 实体仿真书架预览](./assets/nomo-img-09143658896d5ef5183195dc.png)

### 2. 在线搜索、千集曲目列表与底部悬浮「播放列表」
> 三大平台统一「专辑 + 节目列表」双栏布局，搜索结果展示封面缩略图与自动换行书名；曲目列表支持表头「全选本页」与「序号 / 时长」双向排序、拖拽列宽及 `Shift + 滚轮` 横移；底部无外壳融合播放器支持 WSOLA `0.5x ~ 3.0x` 变速不变调及右下角悬浮播放队列。

![在线搜索与悬浮播放列表预览](./assets/nomo-img-f2dfa8b66c06c0b5994db285.png)

### 3. 全本批量下载 · 多档音质选择与自动拉齐全集
> 点击「全部下载」弹出音质确认窗（懒人听书 3 档 / 喜马拉雅官方 4 档含超高与无损音质），确认后自动增量拉取该专辑全部剩余集数并启动多线程并发下载；支持按平台独立设置并发数、下载间隔与加密音频自动降级。

![批量下载音质选择预览](./assets/nomo-img-658a5fbd7f838d303fa3932d.png)

### 4. 图文「使用说明」中心与交互式新手引导
> 左右分栏 + 可折叠树形目录（默认展开），内置 Markdown 与本地截图内联渲染（点击查看大图）、提示词一键复制，涵盖三大平台 **手动抓包** 与 **AI 辅助抓包（Reqable MCP）** 详细教程及 7 步新手引导。

![使用说明界面预览](./assets/nomo-img-02addd20790b40405e2c594a.png)

### 5. 独立「登录配置」页面 · 智能解析一键替换 JSON
> 上方直接粘贴 Reqable 原始 HTTP 请求、cURL、JSON 或 Cookie，点击 **「智能解析」** 即可自动清洗并填充下方带中文注释的键值对（如 `ClientVersion（客户端版本）`、`xm-sign（客户端签名）`），一键写入对应配置文件并立即生效。

![一键登录配置预览](./assets/nomo-img-a6094fcf044d59370b27637a.png)

### 6. 独立「下载进度」页面 · 紧凑表格、筛选排序与断点重试
> 支持按专辑分组（可单专辑收起/展开）或平铺表格展示，点击表头可按 **序号/ID、时长、进度/大小、状态** 排序，顶部一键筛选 **仅看失败**；支持单专辑 **暂停 / 继续 / 停止 / 重试失败**、单集失败自动随机退避重试（上限 3 次）以及连续失败 3 集自动暂停并在更新凭据后无缝续传。

![下载进度队列预览](./assets/nomo-img-925874a0b67b987c1ad5d626.png)

### 7. 独立「音频转码」页面 · 拖放上传、跟随原码率与多格式互转
> 顶部提供居中大尺寸拖放上传区（支持直接拖入单个文件或整个文件夹），基于 FFmpeg 支持 `M4A / MP3 / FLAC / WAV / WMA / AAC / OGG / OPUS` 八种格式批量互转与 **「保持原容器（仅解密）」** 无损直出；默认输出 **M4A + 跟随原码率（自动）**（提供 `64k ~ 512k` 全档位并按编码器上限安全钳位），支持自定义倍速、独立输出目录与可复制逐条转换日志。

![音频转码页面预览](./assets/nomo-img-620abf61ac2fcdbb05e588fa.png)

### 8. 弹出式「系统设置」· 各平台独立下载策略与外观定制
> 集中管理默认保存目录、缓存目录（TMP）、默认下载格式、各平台独立 **下载间隔**、**并发数量（1~8）**、**加密音质自动降级**、环境检测与 FFmpeg 一键下载、检查更新，以及液态玻璃/亚克力材质、透明度、动态/视频壁纸与系统级全局快捷键。

![系统设置界面预览](./assets/nomo-img-c588818f8c9102b27b5adfa3.png)

### 9. 多平台音频转换 · 支持常规音频与主流加密格式
> 按来源平台一键筛选（全部格式 / 通用音频 / QQ 音乐 / 酷狗音乐 / 酷我音乐 / 网易云音乐），支持常规音频批量互转以及多平台专有格式的一键转换与无损直出。

![多平台音频转换预览](./assets/nomo-img-b9aece81892b2ee751ea9341.png)

### 10. 背景和玻璃 · 主题预设、真透明阴影与 Windows 玻璃样式
> 整窗与侧边栏统一透明融合，仅以极细 `1px` 轮廓线勾勒容器层次、零卡顿无阴影；内置 5 套主题预设一键切换，支持 **透明**（直通桌面，通过「玻璃」0–100 滑动条精准调节纯黑/纯白阴影深浅）与 **系统**（Acrylic 亚克力 / Accent Blur 实验性失焦持续模糊 / Mica 云母 / Mica Alt 云母变体）双模式，并支持「深度」层次调节、自定义背景图片、动态视频壁纸或「无」纯净透明画布。

![背景和玻璃设置预览](./assets/nomo-img-36ccca6b65f6b8be36afe748.png)

## 下载安装

前往 **[GitHub Releases（Latest）](https://github.com/luanshang/AudioBook-Downloader/releases/latest)** 下载最新 Windows 双语安装程序，提供两种版本：

- **轻量版**（`AudioBook Downloader_v*-Lite-Setup.exe`，约 13 MB）：体积小巧，可在软件「设置 → 环境检测」中一键自动检测或下载 FFmpeg。
- **完整版**（`AudioBook Downloader_v*-Full-FFmpeg_*-Setup.exe`，约 41 MB）：内置官方最新版 FFmpeg，离线开箱即用。
- 安装程序支持**简体中文 / English**，且界面语言与浅色/深色风格默认均自动跟随 Windows 系统设置。
- 安装版配置、书架、封面缓存与运行日志自动持久化至 `%LOCALAPPDATA%\AudioBook Downloader\`，无需管理员权限即可正常保存。

## 支持来源与能力一览

| 来源 | 搜索 / 解析 | 试听 & 倍速不变调 | 并发下载 & 断点续传 | 加密与音质处理 | 书架收藏 & 播放列表 |
| :--- | :---: | :---: | :---: | :---: | :---: |
| **懒人听书（App / 微信）** | 缓存 + 增量更新 / 强制刷新 | 支持（优先非加密直链） | 选中 / 分区 / 自动拉齐全集（默认 2 并发） | 独立自动降级开关 | 支持 |
| **喜马拉雅（PC 抓包 / 扫码）** | 免登录搜索 + 账号搜索 + ID 解析 | 支持（优先非加密直链） | 选中 / 分区 / 自动拉齐全集（默认 4 并发） | 官方 4 档音质 + AES-ECB 解密 + 独立降级 | 支持 |
| **起点听书（网页 / App）** | 关键词搜索 + 章节分页 | 支持（断点续播） | 独立网页 / App 会话 | 独立自动降级开关 | 支持 |
| **本地导入有声书** | 文件夹自然序扫描 | 支持（断点续播） | 本地直读（9 种格式） | 自动识别目录封面 | 支持 |

## 核心特性

- **全窗真透明玻璃、主题预设 & 极简细线条 UI**：
  - 侧边栏与主页面统一色温与透明度、无冗余分隔线与外阴影，仅以克制的 `1px` 极细轮廓线区分容器层次，文字与图标保持 100% 不透明清晰锐利；内置 5 套 **主题预设** 一键切换。
  - 完整「背景和玻璃」定制：支持 **透明**（默认，完全透明直通桌面，由「玻璃」0–100 滑块直接控制纯黑/纯白透明阴影浓度）与 **系统**（支持 **Acrylic 亚克力 / Accent Blur 实验性失焦保持模糊 / Mica 云母 / Mica Alt 云母变体** 4 种 Windows 玻璃样式），支持「深度」0–100 层次调节、自定义背景图片/视频壁纸、内置流光或「无」纯透明画布以及 6 套强调色。
  - 全套 `1.65px` 极简空心细线条矢量图标、内置 **Leon Sans** 可变字体、无外壳底部融合播放器与自动消失可复制悬浮 Toast。
- **多线程并发下载、紧凑队列与高容错断点续传**：
  - 独立「下载进度」页面采用紧凑表格视图，支持 **按专辑分组（可折叠/展开）** 与 **平铺表格** 切换，支持按 **序号/ID、时长、进度/大小、状态** 排序及 **全部 / 进行中 / 已完成 / 仅看失败** 一键筛选。
  - 各平台独立配置 **并发数（1~8，喜马拉雅默认 4 并发）**、**下载间隔（喜马拉雅默认无间隔，懒人/起点默认随机 1~3 秒）** 与 **加密音频自动降级**。
  - 内置 HTTP/1.1 + `Range` `.part` 断点续传与已下载秒跳过（请求接口前校验本地文件）；单集失败自动随机间隔 **2~5 秒** 重试（最多 3 次），连续失败 3 集自动暂停该专辑并在更新凭据点击「继续」时自动热重载新凭据续传。
- **3D 拟真书架、本地导入与安全移除**：
  - 支持**实体仿真 / 网格封面 / 行卡列表**三种视图，实体书脊支持 60fps 悬停抽书、直接拖拽排序、单本五态独立摆放（竖立 / 平躺 / 左倾 / 右倾 / 展陈）。
  - 点击顶部 **「导入」** 即可导入本地有声书文件夹（支持 `mp3/m4a/m4b/aac/flac/wav/ogg/opus/wma`，自然序排列并自动识别封面），点击书本直接播放；移除时弹出二次确认框 **「是否一并删除本地已下载文件？」**。
  - 内置可拖动半透明「编辑书籍信息」悬浮窗，支持自定义封面/书脊（网络或本地相册）、8 种拟真书脊款式以及独立调节书脊宽度、封面宽度与书高。
- **独立「登录配置」与图文「使用说明」中心**：
  - 侧边栏独立 **「登录配置」** 页面：支持粘贴 Reqable 原始 HTTP 请求、cURL、JSON 或 Cookie 一键 **「智能解析」**（自动解码 `%3D`、提取 `xm-sign` 与别名映射），下方展示带中文翻译的键值对输入框，保存后直接替换 `config/lrts_app_auth.json`、`config/ximalaya_client_auth.json`、`config/qidian_app_auth.json` 或 `config/settings.json` 并立即生效。
  - 首页首位卡片直达「使用说明」：涵盖三大平台 **手动抓包** 与 **AI 辅助抓包（提示词 / Reqable MCP）** 图文教程及 7 步交互式「新手引导」。
- **独立「音频转码」页面、原生播放与系统级全局快捷键**：
  - 独立「音频转码」页面采用居中拖放上传区，支持拖入单个文件或整个文件夹，默认 **M4A (.m4a) + 跟随原码率（自动）**（提供 `64k ~ 512k` 共 10 档并按格式上限安全钳位），支持 **「保持原容器（仅解密）」** 无损直出、8 种音频格式批量互转、倍速调节、自定义输出目录及可复制的逐条详细日志；也支持在设置中配置下载后自动转码格式。
  - 内置 `0.5x ~ 3.0x` 实时 WSOLA 变速不变调引擎，自动记忆播放倍速与单集断点进度，支持播完自动连播与悬浮「播放列表」；支持 Windows 原生系统级全局热键（**全局 · 播放/暂停 / 上一集 / 下一集**，默认留空供自定义）与鼠标侧键前进/后退。

## QQ 音乐加密音频（.mgg / .mflac）

「音频转码」页面支持解密 QQ 音乐下载的加密音频（`.mgg` / `.mgg0` / `.mgg1` / `.mggl` /
`.mflac` / `.mflac0` / `.tkm` / `.mmp4` 等）。处理分两级：

1. **纯 Rust 解密（零外部依赖）** —— 完整实现 QMC v1 静态表、v2 RC4、v2 Map 三套算法，
   并从文件尾部 `QTag` 读取内嵌 ekey。该路径已用 unlock-music 官方测试向量逐字节校验通过。
2. **hook 兜底** —— 新版客户端下载的文件尾部是 `musicex` / `cex` 标记，**不含 ekey**，
   纯算法无法还原。此时调用随包分发的 `tools/qqmusic/qq-hook-launcher.exe`。

### hook 兜底的工作方式

launcher 是一个独立的小型 Rust 程序，源码位于 `tools/qq_hook_launcher/`：

- 用 **Frida** 附加到**正在运行的 QQ 音乐客户端进程**；
- 在其中加载 `hook_qq_music.js`，调用 `QQMusicCommon.dll` 导出的
  `EncAndDesMediaFile::Open / GetSize / Read`，把明文音频分块读出并写盘；
- 解密完全由 QQ 音乐客户端自身完成，本项目只负责「搭桥」，不破解任何密钥。

> ⚠️ **使用前提**：必须先启动 QQ 音乐客户端并保持登录（且为 32 位客户端），否则 hook 阶段会失败。
> hook 阶段是串行的（并发 = 1），避免多个注入互相干扰。

### ⚠️ 杀毒软件误报提醒

`qq-hook-launcher.exe` 内嵌了 **Frida** 运行时，会执行**进程注入与跨进程内存读写**——
这与木马的行为特征高度重合，因此**极易被 Windows Defender、火绒、360 等安全软件误报或直接拦截**。

- 这是**预期内的误报**，不是本项目携带恶意代码：launcher 的全部源码（`src/main.rs` 与
  `hook_qq_music.js`）均随项目开源，你可以自行审阅，也可以自行编译验证。
- 被拦截时请将 `有声书下载器.exe` 与 `tools/qqmusic/qq-hook-launcher.exe` 加入杀软白名单。
- 若你不接受注入类行为，可以删除 `tools/qqmusic/` 目录——其余功能与纯 Rust 解密不受影响，
  只是无法处理无 ekey 的新版 QQ 音乐文件。

### 从源码构建 launcher

launcher 不随仓库提交二进制，需要自行构建一次（已随安装包分发成品）：

```powershell
cd tools/qq_hook_launcher
# bindgen 需要 libclang；若系统没有 LLVM，可从 pip 包提取：
#   pip download libclang ; 解压其中的 libclang.dll 后设置 LIBCLANG_PATH
# Frida devkit 由 auto-download feature 自动下载（需要能访问 GitHub）
cargo build --release
```

产物 `target/release/qq-hook-launcher.exe` 会被 `build/scripts/build_release.py` 自动复制进安装包。

## 运行环境

- Windows 10/11（64 位）
- Rust 工具链（Edition 2024）
- 内置 Rune 依赖目录：`third_party/rune/`（已随项目内嵌，无需额外外部路径）
- 打包安装程序需安装 Inno Setup 6 或 7（`ISCC.exe`）
- 音频格式转换可选依赖 `ffmpeg.exe`（放入 `assets/`、系统 `PATH`，或在「设置 → 环境检测」中一键自动下载）
- QQ 音乐 hook 兜底（可选）需本机已安装并**正在运行** QQ 音乐客户端（32 位）；详见上文「QQ 音乐加密音频」

## 构建、测试与打包

```powershell
# 开发运行
cargo run

# 运行单元测试与 Rune 无头界面测试（29 项测试）
cargo test --offline

# 发布版构建
cargo build --release --offline

# 编译 Windows 双语安装程序（自动打包图文教程，保留 Release/ 中的历史版本）
python build\packaging\build_all.py --offline
```

安装程序输出至 `Release/AudioBook Downloader_v0.1.1-Lite-Setup.exe` 与 `Release/AudioBook Downloader_v0.1.1-Full-FFmpeg_<ver>-Setup.exe`（`Release/` 目录已由 `.gitignore` 忽略，发布包统一托管于 [GitHub Releases](https://github.com/luanshang/AudioBook-Downloader/releases/latest)）。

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
Cargo.toml               Rust 工程与内置 third_party/rune 依赖配置（当前版本 0.1.1）
build.rs                 Windows 可执行文件资源与图标嵌入脚本
third_party/rune/        内嵌的 Rune 框架源码与 vendor 补丁（含 WSOLA 变速不变调）
assets/                  内嵌应用图标、SVG 图标、README 预览图与 Leon Sans 字体资源
config/                  本地认证与运行配置（*auth*.json 与 settings.json 已忽略）
docs/
  README_EN.md           英文 README
  SKILL.md               Reqable 抓包与 MCP 协作 Skill 文档
  guide/                 内置「使用说明」Markdown 教程与配图（原始抓包样本目录已忽略）
build/
  scripts/build_release.py   编译并整理打包暂存目录（含教程与配图，排除敏感样本）
  packaging/build_all.py     编译并调用 Inno Setup 生成安装程序（保留历史版本）
  packaging/installer.iss    中英双语 Inno Setup 安装脚本（语言与明暗主题默认跟随系统）
src/
  main.rs                Rune 无边框应用入口、字体加载、无头场景与 29 项单元/UI 测试
  player.rs              基于 rune::Player::audio 的原生音频播放（在线流 + 本地文件断点续播）
  worker.rs              后台并发下载池、自动退避重试、连续失败暂停、增量缓存、封面拉取与 Waker 通道
  core/
    global_hotkey.rs     Windows 原生系统级全局热键管理器（RegisterHotKey）
    lrts_api.rs          懒人听书 API（移动端 App / 微信小程序）
    ximalaya_api.rs      喜马拉雅 PC 客户端 / 扫码登录、免登录搜索、专辑解析与下载接口
    qidian_api.rs        起点听书网页 / App 搜索、章节与播放接口
    decrypt.rs           喜马拉雅 AES-128-ECB / mpay 加密音频链接解密
    music_decrypt.rs     多平台音频解密引擎（QQ 音乐 QMC v1/v2、酷狗 KGM/VPR、酷我 KWM、网易云 NCM）
    downloader.rs        HTTP/1.1 流式断点续传下载器（Range + .part + 300s 超时 + 416 自恢复）
    converter.rs         FFmpeg 多格式批量音频转换器（自动探测原码率、64k~512k 档位、单文件/目录支持）
    settings.rs          设置、书架、壁纸、快捷键、各平台并发/间隔/降级与搜索缓存持久化
    logger.rs            文件与控制台日志（%LOCALAPPDATA%\AudioBook Downloader\logs\）
  ui/
    shell.rs             无边框顶栏、统一悬停极简细线侧栏、弹出式设置、播放列表抽屉与 Toast
    mod.rs               无外壳融合底部播放器（含播放列表按钮）、可排序/调宽表头与双向滚动
    glass.rs             iOS 液态玻璃 / 亚克力材质体系、1080P 抗锯齿圆角与极简矢量图标库
    wallpaper.rs         动态流光 / 静态图片 / 循环视频壁纸渲染层
    wallpaper_page.rs    壁纸与外观自定义页面（集成于设置弹窗）
    overview.rs          首页（使用说明首位直达、本地有声书库、缓存与任务分布）
    bookshelf.rs         3D 拟真书架、右键摆放姿态菜单、本地导入、移除确认弹窗、拖拽排序与书籍编辑窗
    convert.rs           独立「音频转码」页面（拖放上传框、多平台筛选、跟随原码率与可复制日志）
    downloads.rs         独立「下载进度」页面（按专辑分组/折叠、紧凑表格、排序、筛选与重试）
    login_config.rs      独立「登录配置」页面（智能解析 cURL/HTTP/JSON/Cookie + 中文注释键值对）
    guide.rs             左右可折叠图文 Markdown 使用说明中心与 7 步交互式新手引导
    state.rs             应用全局状态、自动拉齐全集下载、全局/应用内快捷键与后台事件轮询
    lrts.rs              懒人听书页面、登录弹窗与全部下载音质确认窗
    ximalaya.rs          喜马拉雅页面、PC 抓包/扫码登录弹窗与 4 档音质确认窗
    qidian.rs            起点听书页面与网页/App 登录弹窗
    settings.rs          弹出式设置（通用下载策略、壁纸与外观、全局/应用内快捷键、免责声明与关于）
```

## 隐私与安全提示

- Cookie、`token`、`xm-sign`、`imei`、`lrid`、`duId`、`sc`、`shield_token` 及原始抓包样本均为敏感凭据，切勿上传或提交到公开 Git 仓库。
- 本项目 `.gitignore` 已默认忽略 `config/*auth*.json`、`config/settings.json` 及 `docs/guide/原始请求+响应示例/`。

## 许可证与免责声明

请遵守相关法律法规及第三方平台服务条款，仅在拥有合法授权的范围内使用本项目。
