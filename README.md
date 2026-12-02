# 有声书下载器（Rust + Rune）

基于 **Rust + Rune** 原生 GPU 渲染 UI 框架的多平台有声内容检索、试听与下载工具。

> 请仅在拥有合法授权的范围内使用本项目。下载内容的版权归原权利人所有，使用者应遵守相关法律法规、平台规则和版权要求。

## 功能

- **懒人听书**：支持移动端 App / 微信小程序 / Web 三种登录模式，搜索专辑与主播、分页加载章节（每页 50 集，支持加载全部）、原生试听、按选中 / 集数范围 / 全部批量下载（断点续传）。
- **喜马拉雅**：通过专辑网址或 ID 解析曲目列表、内置加密音频链接解密（`get_sound_crypt_link`）、试听与批量下载。
- **起点听书**：搜索书籍、加载章节、试听及独立 Cookie 配置。
- **本地缓存与设置**：持久化搜索与专辑缓存（支持刷新强制重新请求）、下载根目录按专辑名自动建文件夹、深色/浅色/跟随系统主题切换、日志查看、版权与免责声明。
- **音频格式转换**：设置页内置 FFmpeg 批量转换工具，支持 M4A/M4B/AAC 转 MP3（码率与倍速可调）。

## 运行环境

- Windows 10/11
- Rust 工具链（Edition 2024）
- 本地 Rune 依赖目录：`E:\AI\Chat\WorkSpace\第三方库\Rust\rune`（通过 `Cargo.toml` 相对路径引用）
- 音频格式转换可选依赖 `ffmpeg.exe`（放入 `assets/`、`app/resources/` 或系统 `PATH`）

## 构建与运行

```powershell
# 开发运行
cargo run

# 运行单元测试与 Rune 无头界面测试
cargo test

# 发布版构建
cargo build --release
```

### Rune 无头渲染截图调试

```powershell
cargo run -- --snap lrts.png --scene lrts
cargo run -- --snap ximalaya.png --scene ximalaya
cargo run -- --snap qidian.png --scene qidian
cargo run -- --snap settings.png --scene settings
```

## 项目结构

```text
Cargo.toml               Rust 工程与本地 Rune / [patch.crates-io] 配置
assets/                  应用 SVG 图标与资源
config/                  本地认证与运行配置（lrts_app_auth.json 已加入忽略）
src/
  main.rs                Rune 应用入口、场景与无头测试
  player.rs              基于 rune::Player::audio 的原生音频播放封装
  worker.rs              后台线程池 + rune::Waker 异步事件通道
  core/
    lrts_api.rs          懒人听书 API（Web / 微信 / App 三模式）
    ximalaya_api.rs      喜马拉雅专辑解析与曲目接口
    qidian_api.rs        起点听书搜索、章节与播放接口
    decrypt.rs           喜马拉雅加密音频链接解密
    downloader.rs        流式断点续传下载器（Range + .part）
    converter.rs         FFmpeg M4A→MP3 批量转换器
    settings.rs          设置、认证文件与搜索缓存持久化
    logger.rs            文件与控制台日志（logs/app.log）
  ui/
    shell.rs             主壳层、可折叠侧边栏与首次启动免责声明
    state.rs             应用全局状态与后台事件处理
    lrts.rs              懒人听书页面与登录弹窗
    ximalaya.rs          喜马拉雅页面与登录弹窗
    qidian.rs            起点听书页面与登录弹窗
    settings.rs          通用设置、转码工具、免责声明与关于页面
```

## 许可证与免责声明

请遵守相关法律法规及第三方平台服务条款，仅在拥有合法授权的范围内使用本项目。
