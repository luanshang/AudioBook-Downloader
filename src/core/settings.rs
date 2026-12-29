//! 应用设置、认证参数与搜索缓存持久化。

use crate::core::logger;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct BookshelfItem {
    /// "lrts" | "ximalaya" | "qidian"
    pub platform: String,
    pub album_id: String,
    pub title: String,
    #[serde(default)]
    pub subtitle: String,
    #[serde(default)]
    pub added_at: String,
    /// 3D 书架单本摆放姿态："upright"(竖立) | "flat"(平躺) | "lean_left"(左倾) | "lean_right"(右倾) | "display"(展陈)
    #[serde(default)]
    pub pose: String,
    /// 封面网络链接
    #[serde(default)]
    pub cover_url: String,
    /// 封面本地相册文件路径
    #[serde(default)]
    pub cover_local_path: String,
    /// 书脊网络链接（用于「自定义图片」书脊款式）
    #[serde(default)]
    pub spine_url: String,
    /// 书脊本地相册文件路径（用于「自定义图片」书脊款式）
    #[serde(default)]
    pub spine_local_path: String,
    /// 拟真书脊款式："auto"(随机混搭) | "bunko"(文库贴签) | "colorblock"(拼色头天) |
    /// "minimal_foil"(极简烫印) | "oriental_gold"(东方金丝) | "avant_garde"(先锋画册) |
    /// "cover"(封面书脊) | "custom_image"(自定义图片)
    #[serde(default)]
    pub spine_style: String,
    /// 单本书脊自定义宽度（px，None 表示跟随全局书脊宽度）
    #[serde(default)]
    pub custom_width: Option<f32>,
    /// 单本封面自定义宽度（px，用于展陈/平铺封面模式，None 表示跟随全局封面书宽）
    #[serde(default)]
    pub custom_cover_width: Option<f32>,
    /// 单本书自定义高度（px，None 表示跟随全局书高）
    #[serde(default)]
    pub custom_height: Option<f32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct BookshelfSettings {
    /// 从书架移除后，同步删除该专辑本地已下载目录与文件（不可恢复）
    pub delete_local_on_remove: bool,
    /// 书架右侧竖型平台快速切换条（实体仿真书架下自动禁用）
    pub show_side_switcher: bool,
    /// 书架页视图："grid"(网格封面) | "list"(行卡列表) | "realistic"(实体仿真书架)
    pub view_mode: String,
    /// 网格与拟真视图隐藏书名/作者与遮罩蒙版（纯净书脊）
    pub hide_title_meta: bool,
    /// 拟真书脊宽度（px，20..=76，默认 36）
    pub spine_width: f32,
    /// 平铺/展陈封面书宽（px，84..=200，默认 124）
    pub cover_width: f32,
    /// 兼容旧配置的书宽字段
    pub book_width: f32,
    /// 拟真书高（px，110..=260，默认 172）
    pub book_height: f32,
    /// 封面书脊：开启后书脊显示封面截取纹理，关闭使用精选装帧自然混搭
    pub cover_spine_pattern: bool,
    /// 封面样式（仅书脊页封面）："flat"(平面) | "solid"(实体)
    pub cover_style: String,
    /// 书架样式（仅书脊页搁板）："flat"(平面) | "3d"(立体)
    pub shelf_style: String,
}

impl Default for BookshelfSettings {
    fn default() -> Self {
        Self {
            delete_local_on_remove: false,
            show_side_switcher: true,
            view_mode: "realistic".to_string(),
            hide_title_meta: false,
            spine_width: 36.0,
            cover_width: 124.0,
            book_width: 36.0,
            book_height: 172.0,
            cover_spine_pattern: true,
            cover_style: "solid".to_string(),
            shelf_style: "3d".to_string(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct ShortcutSettings {
    /// 全局快捷键：播放 / 暂停（后台或最小化同样生效，默认留空供自定义）
    pub global_play_pause: String,
    /// 全局快捷键：上一集（后台或最小化同样生效，默认留空供自定义）
    pub global_prev_track: String,
    /// 全局快捷键：下一集（后台或最小化同样生效，默认留空供自定义）
    pub global_next_track: String,
    /// 页面后退（默认鼠标后退侧键 MouseBack）
    pub nav_back: String,
    /// 页面前进（默认鼠标前进侧键 MouseForward）
    pub nav_forward: String,
    /// 播放 / 暂停
    pub play_pause: String,
    /// 上一集
    pub prev_track: String,
    /// 下一集
    pub next_track: String,
    /// 打开 / 关闭设置
    pub open_settings: String,
    /// 切换到我的书架
    pub go_bookshelf: String,
    /// 切换深浅外观
    pub toggle_theme: String,
}

impl Default for ShortcutSettings {
    fn default() -> Self {
        Self {
            global_play_pause: String::new(),
            global_prev_track: String::new(),
            global_next_track: String::new(),
            nav_back: "MouseBack".to_string(),
            nav_forward: "MouseForward".to_string(),
            play_pause: "Ctrl+Space".to_string(),
            prev_track: "Ctrl+Left".to_string(),
            next_track: "Ctrl+Right".to_string(),
            open_settings: "Ctrl+,".to_string(),
            go_bookshelf: "Ctrl+2".to_string(),
            toggle_theme: "Ctrl+Shift+T".to_string(),
        }
    }
}

/// 主题预设元信息（用于「壁纸与外观 → 主题预设」一键切换）
pub struct ThemePresetInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub desc: &'static str,
}

pub const THEME_PRESETS: [ThemePresetInfo; 5] = [
    ThemePresetInfo {
        id: "liquid_glass_3d",
        name: "3D 液态玻璃（默认）",
        desc: "复刻示例图：深色烟熏 3D 立体玻璃 · 镜面折射高光 · 全圆角透镜胶囊 · 冰川薄荷点缀",
    },
    ThemePresetInfo {
        id: "obsidian_prism",
        name: "黑曜石棱镜",
        desc: "深邃黑曜石液态玻璃 · 棱镜紫蓝强调色 · 紫晶幻境流光",
    },
    ThemePresetInfo {
        id: "aurora_ocean",
        name: "深海极光",
        desc: "通透深海电光蓝玻璃 · 极光青强调色 · 深海极光流光",
    },
    ThemePresetInfo {
        id: "porcelain_light",
        name: "瓷白液态玻璃",
        desc: "明亮通透瓷白浅色 3D 液态玻璃 · 纯白折射高光 · 高对比墨黑文字",
    },
    ThemePresetInfo {
        id: "fluent_acrylic",
        name: "Fluent 亚克力",
        desc: "Windows 11 经典哑光磨砂亚克力 · 跟随系统深浅色 · 翡翠绿强调色",
    },
];

#[derive(Clone,Copy,Debug,Default,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="snake_case")]
pub enum ScrollbarMode {
    #[default]
    Scrolling,
    Hidden,
    Always,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    /// 0 = 跟随系统, 1 = 亮色, 2 = 暗色
    pub dark_mode: i32,
    pub scrollbar_mode: ScrollbarMode,
    pub save_dir: String,
    /// 临时试听缓存与格式转换目录（留空默认使用软件根目录下的 `tmp/`）
    pub cache_dir: String,
    pub disclaimer_acked: bool,
    /// 是否已完成首次新手引导
    pub onboarding_done: bool,
    /// "wechat" | "app"
    pub lrts_mode: String,
    pub lrts_cookie: String,
    pub lrts_auth: Map<String, Value>,
    pub qidian_cookie: String,
    /// "web" | "app"
    pub qidian_mode: String,
    pub qidian_auth: Map<String, Value>,
    pub ximalaya_cookie: String,
    pub ximalaya_nickname: String,
    /// "pc_client" | "web"
    pub ximalaya_mode: String,
    pub ximalaya_auth: Map<String, Value>,
    /// 书架收藏的专辑列表
    pub bookshelf: Vec<BookshelfItem>,
    /// 书架展示方式（旧字段兼容）："spine" | "3d" | "list"
    pub bookshelf_view_mode: String,
    /// 书架详细设置（管理书架 -> 书架设置）
    pub bookshelf_settings: BookshelfSettings,
    /// 记忆的播放倍速（0.5 ..= 3.0，默认 1.0）
    pub playback_rate: f32,
    /// 记忆的各曲目播放进度（key -> 秒）
    pub playback_positions: HashMap<String, f64>,
    /// 兼容旧配置字段（已拆分为各平台独立下载间隔）
    pub download_delay: String,
    /// 懒人听书批量下载每集间隔："0" | "1" | "2" | "3" | "random"(默认 1~3 秒)
    pub lrts_download_delay: String,
    /// 喜马拉雅批量下载每集间隔："0"(默认无间隔) | "1" | "2" | "3" | "random"
    pub ximalaya_download_delay: String,
    /// 起点听书批量下载每集间隔："0" | "1" | "2" | "3" | "random"(默认 1~3 秒)
    pub qidian_download_delay: String,
    /// 懒人听书同时下载并发数（1..=8，默认 2）
    pub lrts_download_concurrency: usize,
    /// 喜马拉雅同时下载并发数（1..=8，默认 4）
    pub ximalaya_download_concurrency: usize,
    /// 起点听书同时下载并发数（1..=8，默认 2）
    pub qidian_download_concurrency: usize,
    /// 默认下载音频格式："original"(原格式) | "mp3" | "m4a" | "flac" | "wav" | "wma" | "aac" | "ogg" | "opus"
    pub default_download_format: String,
    /// 自定义 FFmpeg 可执行文件路径（留空则自动检测内置目录 / 软件目录 / 系统 PATH）
    pub ffmpeg_path: String,
    /// 兼容旧配置字段（已拆分为各平台独立开关）
    pub auto_downgrade_encrypted: bool,
    /// 懒人听书：加密音频自动降级（默认开启）
    pub lrts_auto_downgrade: bool,
    /// 喜马拉雅：加密音频自动降级（默认关闭，保留最高音质/可转换 XM 文件）
    pub ximalaya_auto_downgrade: bool,
    /// 起点听书：加密音频自动降级（默认开启）
    pub qidian_auto_downgrade: bool,
    /// 下载进度页是否按专辑分组展示（默认开启）
    pub downloads_group_by_album: bool,

    // 液态玻璃与壁纸个性化配置
    /// 主题预设："liquid_glass_3d"(默认，复刻示例图) | "obsidian_prism" | "aurora_ocean" | "porcelain_light" | "fluent_acrylic" | "custom"
    pub theme_preset: String,
    /// "dynamic" | "image" | "video"
    pub wallpaper_mode: String,
    /// 内置动态壁纸预设索引：0=液态流光 1=深海极光 2=紫晶幻境 3=极简纯色
    pub wallpaper_preset: usize,
    /// 自定义静态图片路径
    pub wallpaper_image_path: String,
    /// 自定义动态视频路径
    pub wallpaper_video_path: String,
    /// 玻璃背景模式："transparent"(透明，默认，纯透明窗口，由「玻璃」滑块控制阴影浓度) | "system"(系统，使用 Windows 玻璃样式)
    pub glass_backdrop: String,
    /// Windows 玻璃样式（当 glass_backdrop == "system" 时生效）："acrylic" | "accent" | "mica" | "mica-alt"
    pub windows_backdrop_style: String,
    /// 各材质的应用壁纸模糊半径，单位为逻辑像素。
    pub glass_blur: f32,
    pub transparent_blur: f32,
    pub acrylic_blur: f32,
    pub mica_blur: f32,
    /// 玻璃透明度/霜感 (0.04 .. 0.36)
    pub glass_opacity: f32,
    /// 背景暗化遮罩 (0.0 .. 0.65)
    pub wallpaper_dim: f32,
    /// 窗口材质。保留旧字段名，兼容已有的液态玻璃、磨砂和亚克力配置。
    pub glass_material: String,
    /// 整个软件窗口透明度/玻璃浓度 (0.05 .. 1.0，默认 0.20 即 20% 通透液态玻璃)
    pub window_opacity: f32,
    /// 兼容旧配置的页面不透明度字段
    pub page_opacity: f32,
    /// 强调色预设：0=棱镜紫蓝 1=极光青 2=翡翠绿 3=琥珀金 4=玫瑰红 5=石墨灰（默认）
    pub accent_index: usize,
    /// 自定义快捷键与鼠标侧键配置
    pub shortcuts: ShortcutSettings,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            scrollbar_mode: ScrollbarMode::default(),
            dark_mode: 2, // 默认深色 3D 液态玻璃主题（复刻 token-monitor README 示例效果），用户可在设置或侧栏左下角随时切换浅色/跟随系统
            save_dir: String::new(),
            cache_dir: String::new(),
            disclaimer_acked: false,
            onboarding_done: false,
            lrts_mode: "wechat".to_string(),
            lrts_cookie: String::new(),
            lrts_auth: Map::new(),
            qidian_cookie: String::new(),
            qidian_mode: "web".to_string(),
            qidian_auth: Map::new(),
            ximalaya_cookie: String::new(),
            ximalaya_nickname: String::new(),
            ximalaya_mode: "pc_client".to_string(),
            ximalaya_auth: Map::new(),
            bookshelf: Vec::new(),
            bookshelf_view_mode: "spine".to_string(),
            bookshelf_settings: BookshelfSettings::default(),
            playback_rate: 1.0,
            playback_positions: HashMap::new(),
            download_delay: "0".to_string(),
            lrts_download_delay: "random".to_string(),
            ximalaya_download_delay: "0".to_string(),
            qidian_download_delay: "random".to_string(),
            lrts_download_concurrency: 2,
            ximalaya_download_concurrency: 4,
            qidian_download_concurrency: 2,
            default_download_format: "original".to_string(),
            ffmpeg_path: String::new(),
            auto_downgrade_encrypted: true,
            lrts_auto_downgrade: true,
            ximalaya_auto_downgrade: false,
            qidian_auto_downgrade: true,
            downloads_group_by_album: true,
            theme_preset: "liquid_glass_3d".to_string(),
            wallpaper_mode: "dynamic".to_string(),
            wallpaper_preset: 3,
            wallpaper_image_path: String::new(),
            wallpaper_video_path: String::new(),
            glass_backdrop: "transparent".to_string(),
            windows_backdrop_style: "acrylic".to_string(),
            glass_blur: 0.0,
            transparent_blur: 0.0,
            acrylic_blur: 28.0,
            mica_blur: 54.0,
            glass_opacity: 0.12,
            wallpaper_dim: 0.0,
            glass_material: "liquid_glass".to_string(),
            window_opacity: 0.35,
            page_opacity: 0.35,
            accent_index: 5,
            shortcuts: ShortcutSettings::default(),
        }
    }
}

pub fn app_root_dir() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            // 开发构建位于 target/debug 或 target/release 下，向上回溯到项目根目录
            if dir.ends_with("debug") || dir.ends_with("release") {
                if let Some(root) = dir.parent().and_then(|p| p.parent()) {
                    if root.join("Cargo.toml").is_file() {
                        return root.to_path_buf();
                    }
                }
            }
            return dir.to_path_buf();
        }
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

/// 用户可写数据根目录：
/// - 源码开发目录下使用项目根目录；
/// - 安装版统一写入 `%LOCALAPPDATA%\AudioBook Downloader`，避免 `Program Files` 无写权限。
#[cfg(test)]
pub fn data_root_dir() -> PathBuf {
    app_root_dir().join(format!("test-data-{}",std::process::id()))
}

#[cfg(not(test))]
pub fn data_root_dir() -> PathBuf {
    let root = app_root_dir();
    if root.join("Cargo.toml").is_file() {
        return root;
    }
    if let Some(base) = dirs::data_local_dir() {
        let dir = base.join("AudioBook Downloader");
        if std::fs::create_dir_all(&dir).is_ok() {
            return dir;
        }
    }
    root
}

pub fn config_dir() -> PathBuf {
    let dir = data_root_dir().join("config");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn lrts_auth_file() -> PathBuf {
    config_dir().join("lrts_app_auth.json")
}

pub fn qidian_auth_file() -> PathBuf {
    config_dir().join("qidian_app_auth.json")
}

pub fn ximalaya_auth_file() -> PathBuf {
    config_dir().join("ximalaya_client_auth.json")
}

fn settings_file() -> PathBuf {
    config_dir().join("settings.json")
}

fn cache_file() -> PathBuf {
    config_dir().join("search_cache.json")
}

fn download_history_file() -> PathBuf {
    config_dir().join("download_history.json")
}

/// 自动下载的第三方工具（如 FFmpeg）存放目录（安装版自动位于 `%LOCALAPPDATA%\AudioBook Downloader\tools\ffmpeg`）。
pub fn ffmpeg_tools_dir() -> PathBuf {
    config_dir()
        .parent()
        .map(|p| p.join("tools").join("ffmpeg"))
        .unwrap_or_else(|| app_root_dir().join("tools").join("ffmpeg"))
}

/// 临时试听缓冲与格式转换目录：若用户指定了 `cache_dir` 且可写则优先使用；否则优先使用软件根目录下的 `tmp/`，只读时回退到用户数据目录 `tmp/`。
pub fn tmp_play_dir_with_custom(custom: &str) -> PathBuf {
    let trimmed = custom.trim();
    if !trimmed.is_empty() {
        let custom_path = PathBuf::from(trimmed);
        if std::fs::create_dir_all(&custom_path).is_ok() {
            return custom_path;
        }
    }
    let root_tmp = app_root_dir().join("tmp");
    if std::fs::create_dir_all(&root_tmp).is_ok() {
        let probe = root_tmp.join(".write_probe.tmp");
        if std::fs::write(&probe, b"ok").is_ok() {
            let _ = std::fs::remove_file(&probe);
            return root_tmp;
        }
    }
    let fallback = config_dir()
        .parent()
        .map(|p| p.join("tmp"))
        .unwrap_or(root_tmp);
    let _ = std::fs::create_dir_all(&fallback);
    fallback
}

#[allow(dead_code)]
pub fn tmp_play_dir() -> PathBuf {
    tmp_play_dir_with_custom("")
}

pub fn covers_dir() -> PathBuf {
    let dir = config_dir().join("covers");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn cover_cache_key(platform: &str, album_id: &str) -> String {
    format!("{}_{}", sanitize_name(platform, "p"), sanitize_name(album_id, "id"))
}

pub fn cover_cache_path(platform: &str, album_id: &str) -> PathBuf {
    covers_dir().join(format!("{}.img", cover_cache_key(platform, album_id)))
}

pub fn spine_cache_path(platform: &str, album_id: &str) -> PathBuf {
    covers_dir().join(format!("{}_spine.img", cover_cache_key(platform, album_id)))
}

pub fn local_cover_cache_path(platform: &str, album_id: &str) -> PathBuf {
    covers_dir().join(format!("{}_local_cover.jpg", cover_cache_key(platform, album_id)))
}

pub fn local_spine_cache_path(platform: &str, album_id: &str) -> PathBuf {
    covers_dir().join(format!("{}_local_spine.jpg", cover_cache_key(platform, album_id)))
}

pub fn read_lrts_auth_file() -> Option<Map<String, Value>> {
    let path = lrts_auth_file();
    let text = std::fs::read_to_string(&path).ok()?;
    let val: Value = serde_json::from_str(&text).ok()?;
    val.as_object().cloned()
}

pub fn write_lrts_auth_file(auth: &Map<String, Value>) {
    let path = lrts_auth_file();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    match serde_json::to_string_pretty(auth) {
        Ok(text) => {
            if let Err(e) = std::fs::write(&path, format!("{text}\n")) {
                logger::warn("settings", &format!("保存 App 认证文件失败：{e}"));
            }
        }
        Err(e) => logger::warn("settings", &format!("序列化 App 认证参数失败：{e}")),
    }
}

pub fn read_qidian_auth_file() -> Option<Map<String, Value>> {
    let path = qidian_auth_file();
    let text = std::fs::read_to_string(&path).ok()?;
    let val: Value = serde_json::from_str(&text).ok()?;
    val.as_object().cloned()
}

pub fn write_qidian_auth_file(auth: &Map<String, Value>) {
    let path = qidian_auth_file();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    match serde_json::to_string_pretty(auth) {
        Ok(text) => {
            if let Err(e) = std::fs::write(&path, format!("{text}\n")) {
                logger::warn("settings", &format!("保存起点 App 认证文件失败：{e}"));
            }
        }
        Err(e) => logger::warn("settings", &format!("序列化起点 App 认证参数失败：{e}")),
    }
}

pub fn read_ximalaya_auth_file() -> Option<Map<String, Value>> {
    let path = ximalaya_auth_file();
    let text = std::fs::read_to_string(&path).ok()?;
    let val: Value = serde_json::from_str(&text).ok()?;
    val.as_object().cloned()
}

pub fn write_ximalaya_auth_file(auth: &Map<String, Value>) {
    let path = ximalaya_auth_file();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    match serde_json::to_string_pretty(auth) {
        Ok(text) => {
            if let Err(e) = std::fs::write(&path, format!("{text}\n")) {
                logger::warn("settings", &format!("保存喜马拉雅 PC 客户端认证文件失败：{e}"));
            }
        }
        Err(e) => logger::warn("settings", &format!("序列化喜马拉雅 PC 客户端认证参数失败：{e}")),
    }
}

impl AppConfig {
    pub fn material_blur(&self) -> f32 {
        match self.glass_material.as_str() {
            "transparent" => self.transparent_blur,
            "acrylic" => self.acrylic_blur,
            "mica" | "mica-alt" => self.mica_blur,
            "solid" => 0.,
            _ => self.glass_blur,
        }.clamp(0., 60.)
    }

    pub fn set_material_blur(&mut self, radius: f32) {
        let target = match self.glass_material.as_str() {
            "transparent" => &mut self.transparent_blur,
            "acrylic" => &mut self.acrylic_blur,
            "mica" | "mica-alt" => &mut self.mica_blur,
            "solid" => return,
            _ => &mut self.glass_blur,
        };
        *target = radius.round().clamp(0., 60.);
    }

    pub fn is_glass(&self) -> bool {
        matches!(self.glass_material.as_str(), "liquid_glass" | "frosted")
    }

    pub fn material_name(&self) -> &'static str {
        match self.glass_material.as_str() {
            "solid" => "纯色",
            "transparent" => "透明",
            "frosted" => "磨砂玻璃",
            "acrylic" => "亚克力",
            "mica" => "云母",
            "mica-alt" => "云母 Alt",
            _ => "3D 液态玻璃",
        }
    }

    pub fn set_material(&mut self, key: &str) {
        if key == "glass" && self.is_glass() { return; }
        let key = if key == "glass" { "liquid_glass" } else { key };
        self.glass_material = key.into();
        if matches!(key, "acrylic" | "mica" | "mica-alt") {
            self.windows_backdrop_style = key.into();
        }
        if key == "frosted" && self.glass_blur < 1. {
            self.glass_blur = 22.;
        }
        self.theme_preset = "custom".into();
    }

    /// 一键应用主题预设（同步更新深浅色、玻璃材质、透明度、模糊度、壁纸与强调色）。
    pub fn apply_theme_preset(&mut self, preset_id: &str) -> bool {
        match preset_id {
            "liquid_glass_3d" => {
                self.theme_preset = "liquid_glass_3d".to_string();
                self.dark_mode = 2;
                self.glass_material = "liquid_glass".to_string();
                self.glass_backdrop = "transparent".to_string();
                self.windows_backdrop_style = "acrylic".to_string();
                self.window_opacity = 0.35;
                self.page_opacity = 0.35;
                self.glass_blur = 0.0;
                self.glass_opacity = 0.12;
                self.wallpaper_dim = 0.0;
                self.wallpaper_mode = "dynamic".to_string();
                self.wallpaper_preset = 3; // 纯净通透：直通桌面透明，由「玻璃」滑块控制暗度/可视度
                self.accent_index = 5; // 液态冰川 #b7ead4
                true
            }
            "obsidian_prism" => {
                self.theme_preset = "obsidian_prism".to_string();
                self.dark_mode = 2;
                self.glass_material = "liquid_glass".to_string();
                self.window_opacity = 0.42;
                self.page_opacity = 0.42;
                self.glass_blur = 24.0;
                self.glass_opacity = 0.14;
                self.wallpaper_dim = 0.05;
                self.wallpaper_mode = "dynamic".to_string();
                self.wallpaper_preset = 2;
                self.accent_index = 0; // 棱镜紫蓝
                true
            }
            "aurora_ocean" => {
                self.theme_preset = "aurora_ocean".to_string();
                self.dark_mode = 2;
                self.glass_material = "liquid_glass".to_string();
                self.window_opacity = 0.32;
                self.page_opacity = 0.32;
                self.glass_blur = 26.0;
                self.glass_opacity = 0.13;
                self.wallpaper_dim = 0.0;
                self.wallpaper_mode = "dynamic".to_string();
                self.wallpaper_preset = 1;
                self.accent_index = 1; // 极光青
                true
            }
            "porcelain_light" => {
                self.theme_preset = "porcelain_light".to_string();
                self.dark_mode = 1;
                self.glass_material = "liquid_glass".to_string();
                self.window_opacity = 0.38;
                self.page_opacity = 0.38;
                self.glass_blur = 26.0;
                self.glass_opacity = 0.14;
                self.wallpaper_dim = 0.0;
                self.wallpaper_mode = "dynamic".to_string();
                self.wallpaper_preset = 0;
                self.accent_index = 5;
                true
            }
            "fluent_acrylic" => {
                self.theme_preset = "fluent_acrylic".to_string();
                self.dark_mode = 0;
                self.glass_material = "acrylic".to_string();
                self.glass_backdrop = "system".to_string();
                self.windows_backdrop_style = "acrylic".to_string();
                self.window_opacity = 0.35;
                self.page_opacity = 0.35;
                self.acrylic_blur = 28.0;
                self.glass_opacity = 0.12;
                self.wallpaper_dim = 0.0;
                self.wallpaper_mode = "dynamic".to_string();
                self.wallpaper_preset = 3;
                self.accent_index = 2; // 翡翠绿
                true
            }
            _ => false,
        }
    }
}

pub fn load_config() -> AppConfig {
    let raw_text = std::fs::read_to_string(settings_file()).ok();
    let had_theme_preset = raw_text
        .as_deref()
        .and_then(|s| serde_json::from_str::<Value>(s).ok())
        .and_then(|v| v.get("theme_preset").and_then(|t| t.as_str()).map(|s| !s.is_empty()))
        .unwrap_or(false);

    let mut cfg = raw_text
        .as_deref()
        .and_then(|s| serde_json::from_str::<AppConfig>(s).ok())
        .unwrap_or_default();

    // 若为旧配置或默认预设，自动同步到最新纯净透明预设（保留所有账号/书架/目录/快捷键配置）
    if raw_text.is_some() && (!had_theme_preset || cfg.theme_preset == "liquid_glass_3d") {
        cfg.apply_theme_preset("liquid_glass_3d");
        save_config(&cfg);
    }

    // 优先同步 config/lrts_app_auth.json（与原 Python 版行为一致）
    if let Some(file_auth) = read_lrts_auth_file() {
        if !file_auth.is_empty() {
            cfg.lrts_auth = file_auth;
        }
    }
    if let Some(qd_auth) = read_qidian_auth_file() {
        if !qd_auth.is_empty() {
            cfg.qidian_auth = qd_auth;
        }
    }
    if let Some(xm_auth) = read_ximalaya_auth_file() {
        if !xm_auth.is_empty() {
            cfg.ximalaya_auth = xm_auth;
        }
    }
    cfg
}

pub fn save_config(cfg: &AppConfig) {
    let path = settings_file();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    match serde_json::to_string_pretty(cfg) {
        Ok(text) => {
            if let Err(e) = std::fs::write(&path, text) {
                logger::warn("settings", &format!("保存设置失败：{e}"));
            }
        }
        Err(e) => logger::warn("settings", &format!("序列化设置失败：{e}")),
    }
}

pub fn load_search_cache() -> HashMap<String, Value> {
    std::fs::read_to_string(cache_file())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_search_cache(cache: &HashMap<String, Value>) {
    let path = cache_file();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(text) = serde_json::to_string(cache) {
        let _ = std::fs::write(&path, text);
    }
}

pub fn load_download_history() -> Vec<crate::worker::DownloadTaskRecord> {
    let mut list = std::fs::read_to_string(download_history_file())
        .ok()
        .and_then(|s| serde_json::from_str::<Vec<crate::worker::DownloadTaskRecord>>(&s).ok())
        .unwrap_or_default();
    for item in &mut list {
        if item.status == "下载中"
            || item.status == "已暂停"
            || item.status.starts_with("重试")
            || item.status.starts_with("转码")
        {
            item.status = "已停止".into();
        }
    }
    list
}

pub fn save_download_history(tasks: &[crate::worker::DownloadTaskRecord]) {
    let path = download_history_file();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(text) = serde_json::to_string(tasks) {
        if let Err(e) = std::fs::write(&path, text) {
            logger::warn("settings", &format!("保存下载历史失败：{e}"));
        }
    }
}

/// 解析 Cookie 文本，去掉 `Cookie:` 前缀和换行，规范化为 `k=v; k2=v2`。
pub fn parse_cookie_parts(cookie_text: &str) -> Vec<(String, String)> {
    let mut text = cookie_text.trim();
    if text.len() >= 7 && text[..7].eq_ignore_ascii_case("cookie:") {
        text = text[7..].trim();
    }
    let mut out = Vec::new();
    let mut seen = HashMap::new();
    for part in text.replace(['\r', '\n'], ";").split(';') {
        if let Some((k, v)) = part.split_once('=') {
            let k = k.trim();
            let v = v.trim();
            if !k.is_empty() && !v.is_empty() {
                if let Some(&idx) = seen.get(k) {
                    out[idx] = (k.to_string(), v.to_string());
                } else {
                    seen.insert(k.to_string(), out.len());
                    out.push((k.to_string(), v.to_string()));
                }
            }
        }
    }
    out
}

pub fn normalize_cookie(cookie_text: &str) -> String {
    parse_cookie_parts(cookie_text)
        .into_iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("; ")
}

pub fn default_save_dir() -> PathBuf {
    dirs::audio_dir()
        .or_else(|| dirs::home_dir().map(|h| h.join("Music")))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("有声书")
}

pub fn sanitize_name(raw: &str, fallback: &str) -> String {
    let mut name = raw.trim().to_string();
    for ch in ['<', '>', ':', '"', '/', '\\', '|', '?', '*'] {
        name = name.replace(ch, "_");
    }
    let trimmed = name.trim_end_matches(['.', ' ']).to_string();
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed
    }
}

pub fn resolve_download_dir(save_dir: &str, album_title: &str) -> PathBuf {
    let root = if save_dir.trim().is_empty() {
        default_save_dir()
    } else {
        PathBuf::from(save_dir.trim())
    };
    if album_title.trim().is_empty() {
        root
    } else {
        root.join(sanitize_name(album_title, "未命名专辑"))
    }
}

pub fn ensure_dir(path: &Path) {
    let _ = std::fs::create_dir_all(path);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cookie_normalization_strips_prefix_and_dedups() {
        let raw = "Cookie: a=1; b=2\nc=3; a=9";
        assert_eq!(normalize_cookie(raw), "a=9; b=2; c=3");
    }

    #[test]
    fn sanitize_replaces_windows_forbidden_chars() {
        assert_eq!(sanitize_name("  三体:死神永生? / * . ", "未命名"), "三体_死神永生_ _ _");
    }
}
