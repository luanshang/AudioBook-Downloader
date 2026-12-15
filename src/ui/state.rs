//! 应用全局状态、事件处理与后台轮询。

use crate::core::converter::{CONVERT_FORMAT_OPTIONS, QUALITY_OPTIONS, SPEED_OPTIONS};
use crate::core::global_hotkey::{GlobalHotkeyAction, GlobalHotkeyBindings, GlobalHotkeyManager};
use crate::core::logger;
use crate::core::lrts_api::{LrtsSearchItem, LrtsSectionReq, LrtsTrack};
use crate::core::qidian_api::{QidianBook, QidianChapter};
use crate::core::settings::{
    self, AppConfig, BookshelfItem, ShortcutSettings, cover_cache_key, cover_cache_path,
    ensure_dir, local_cover_cache_path, local_spine_cache_path, normalize_cookie,
    resolve_download_dir, spine_cache_path, write_lrts_auth_file, write_qidian_auth_file,
    write_ximalaya_auth_file,
};
use crate::core::ximalaya_api::{
    XimalayaClient, XimalayaQrStatus, XimalayaSearchItem, XimalayaThirdParty, XimalayaTrack,
    build_effective_ximalaya_cookie, parse_ximalaya_capture,
};
use crate::player::AudioPlayer;
use crate::ui::login_config::{LoginConfigPlatform, smart_parse_login_input};
use crate::worker::{
    DownloadTaskRecord, EnvCheckReport, LrtsLoadMode, Platform, UpdateCheckInfo, Worker,
    WorkerEvent, XimalayaLoadMode,
};
use rune::{
    ColorScheme, Drag, Image, ImageCache, Key, KeyEvent, Phase, Player, PointerButton, TextEdit,
    Tx, Waker,
};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavPage {
    Overview,
    Bookshelf,
    Lrts,
    Ximalaya,
    Qidian,
    Convert,
    Downloads,
    LoginConfig,
    Guide,
    #[allow(dead_code)]
    Settings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DownloadSortKey {
    Order,
    Id,
    Duration,
    Size,
    Status,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DownloadFilter {
    All,
    Active,
    Done,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuideDoc {
    QuickStart,
    SoftwareUsage,
    BookshelfAndUi,
    LrtsManualSniff,
    XmManualSniff,
    QdManualSniff,
    LrtsAiSniff,
    XmAiSniff,
    QdAiSniff,
    FaqLrts,
    FaqXimalaya,
    FaqQidian,
    FaqFfmpeg,
    FaqGeneral,
    Shortcuts,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrackSortField {
    Index,
    Duration,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrackSort {
    pub field: TrackSortField,
    pub asc: bool,
}

impl Default for TrackSort {
    fn default() -> Self {
        Self {
            field: TrackSortField::Index,
            asc: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverviewTab {
    Recent,
    QuickPlatforms,
    Tips,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsCategory {
    General,
    Environment,
    Wallpaper,
    Shortcuts,
    Disclaimer,
    About,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShortcutAction {
    GlobalPlayPause,
    GlobalPrevTrack,
    GlobalNextTrack,
    NavBack,
    NavForward,
    PlayPause,
    PrevTrack,
    NextTrack,
    OpenSettings,
    GoBookshelf,
    ToggleTheme,
}

impl ShortcutAction {
    pub const GLOBAL: [ShortcutAction; 3] = [
        ShortcutAction::GlobalPlayPause,
        ShortcutAction::GlobalPrevTrack,
        ShortcutAction::GlobalNextTrack,
    ];

    pub const LOCAL: [ShortcutAction; 8] = [
        ShortcutAction::NavBack,
        ShortcutAction::NavForward,
        ShortcutAction::PlayPause,
        ShortcutAction::PrevTrack,
        ShortcutAction::NextTrack,
        ShortcutAction::OpenSettings,
        ShortcutAction::GoBookshelf,
        ShortcutAction::ToggleTheme,
    ];

    #[allow(dead_code)]
    pub const ALL: [ShortcutAction; 11] = [
        ShortcutAction::GlobalPlayPause,
        ShortcutAction::GlobalPrevTrack,
        ShortcutAction::GlobalNextTrack,
        ShortcutAction::NavBack,
        ShortcutAction::NavForward,
        ShortcutAction::PlayPause,
        ShortcutAction::PrevTrack,
        ShortcutAction::NextTrack,
        ShortcutAction::OpenSettings,
        ShortcutAction::GoBookshelf,
        ShortcutAction::ToggleTheme,
    ];

    pub fn is_global(self) -> bool {
        matches!(
            self,
            Self::GlobalPlayPause | Self::GlobalPrevTrack | Self::GlobalNextTrack
        )
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::GlobalPlayPause => "全局 · 播放 / 暂停",
            Self::GlobalPrevTrack => "全局 · 上一集",
            Self::GlobalNextTrack => "全局 · 下一集",
            Self::NavBack => "后退",
            Self::NavForward => "前进",
            Self::PlayPause => "播放 / 暂停",
            Self::PrevTrack => "上一集",
            Self::NextTrack => "下一集",
            Self::OpenSettings => "打开 / 关闭设置",
            Self::GoBookshelf => "前往我的书架",
            Self::ToggleTheme => "切换深浅外观",
        }
    }

    pub fn desc(self) -> &'static str {
        match self {
            Self::GlobalPlayPause => "系统级全局热键：最小化或后台运行也能控制播放/暂停（默认不设置，按需自定义）",
            Self::GlobalPrevTrack => "系统级全局热键：最小化或后台运行也能切到上一集（默认不设置，按需自定义）",
            Self::GlobalNextTrack => "系统级全局热键：最小化或后台运行也能切到下一集（默认不设置，按需自定义）",
            Self::NavBack => "关闭当前弹窗或返回上一个浏览页面（默认鼠标后退侧键）",
            Self::NavForward => "前进到刚才返回的页面（默认鼠标前进侧键）",
            Self::PlayPause => "快速切换当前有声书播放或暂停状态",
            Self::PrevTrack => "切到当前专辑的上一集",
            Self::NextTrack => "切到当前专辑的下一集",
            Self::OpenSettings => "打开或关闭系统设置弹窗",
            Self::GoBookshelf => "快速跳转到「我的书架」页面",
            Self::ToggleTheme => "在黑曜石深色与瓷白浅色之间切换",
        }
    }
}

#[derive(Clone, Debug)]
pub struct LocalAudioTrack {
    pub title: String,
    pub path: std::path::PathBuf,
}

pub fn format_shortcut_label(code: &str) -> String {
    let trimmed = code.trim();
    if trimmed.is_empty() {
        return "未设置".to_string();
    }
    match trimmed {
        "MouseBack" => "鼠标后退键 (侧键1)".to_string(),
        "MouseForward" => "鼠标前进键 (侧键2)".to_string(),
        "MouseMiddle" => "鼠标中键".to_string(),
        other => other
            .replace("Left", "←")
            .replace("Right", "→")
            .replace("Up", "↑")
            .replace("Down", "↓")
            .replace("Space", "空格")
            .replace('+', " + "),
    }
}

fn key_event_to_shortcut_code(ev: &KeyEvent) -> Option<String> {
    let base = match &ev.key {
        Key::BrowserBack => return Some("MouseBack".to_string()),
        Key::BrowserForward => return Some("MouseForward".to_string()),
        Key::Left => "Left".to_string(),
        Key::Right => "Right".to_string(),
        Key::Up => "Up".to_string(),
        Key::Down => "Down".to_string(),
        Key::Home => "Home".to_string(),
        Key::End => "End".to_string(),
        Key::PageUp => "PageUp".to_string(),
        Key::PageDown => "PageDown".to_string(),
        Key::Enter => "Enter".to_string(),
        Key::Tab => "Tab".to_string(),
        Key::Backspace => "Backspace".to_string(),
        Key::Delete => "Delete".to_string(),
        Key::Command(c) => {
            if *c == ' ' {
                "Space".to_string()
            } else {
                c.to_ascii_uppercase().to_string()
            }
        }
        Key::Text(s) => {
            if s == " " {
                "Space".to_string()
            } else if s.chars().count() == 1 {
                s.to_ascii_uppercase()
            } else {
                return None;
            }
        }
        _ => return None,
    };

    let mut parts: Vec<String> = Vec::new();
    if ev.mods.ctrl || ev.mods.cmd {
        parts.push("Ctrl".to_string());
    }
    if ev.mods.alt {
        parts.push("Alt".to_string());
    }
    if ev.mods.shift {
        parts.push("Shift".to_string());
    }
    parts.push(base);
    Some(parts.join("+"))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LrtsLoginMode {
    Wechat,
    App,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QidianLoginMode {
    WebQr,
    Cookie,
    App,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum XimalayaLoginTab {
    /// PC 客户端抓包 / JSON 智能解析登录（默认，支持 VIP 四档音质）
    ClientCapture,
    /// 喜马拉雅 PC 客户端扫码（source=喜马拉雅电脑版）
    PcQr,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenSelect {
    LrtsQuality,
    LrtsPage,
    XimalayaQuality,
    XimalayaPage,
    QidianPage,
    Theme,
    DownloadFormat,
    ConvertFormat,
    ConvertQuality,
    ConvertSpeed,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BookshelfDrag {
    pub from_idx: usize,
    pub to_idx: usize,
    pub dx: f32,
    pub dy: f32,
    pub active: bool,
}

#[derive(Clone, Debug)]
pub struct ToastItem {
    pub id: u64,
    pub message: String,
    pub is_error: bool,
    pub expires_at: f64,
    #[allow(dead_code)]
    pub copied: bool,
}

pub struct AppIcons {
    pub cache: ImageCache,
    pub app_icon: Image,
    pub lrts: Image,
    pub ximalaya: Image,
    pub qidian: Image,
    pub settings: Image,
    pub about: Image,
}

impl AppIcons {
    pub fn load(waker: Waker) -> Self {
        let cache = ImageCache::new(waker);
        let app_icon = cache.load(include_bytes!("../../assets/app_icon.png").as_slice());
        let lrts = cache.svg(include_bytes!("../../assets/platform-lrts.svg").as_slice(), 24.0, 2.0);
        let ximalaya = cache.svg(include_bytes!("../../assets/platform-ximalaya.svg").as_slice(), 24.0, 2.0);
        let qidian = cache.svg(include_bytes!("../../assets/platform-qidian.svg").as_slice(), 24.0, 2.0);
        let settings = cache.svg(include_bytes!("../../assets/settings.svg").as_slice(), 24.0, 2.0);
        let about = cache.svg(include_bytes!("../../assets/about.svg").as_slice(), 24.0, 2.0);
        Self {
            cache,
            app_icon,
            lrts,
            ximalaya,
            qidian,
            settings,
            about,
        }
    }
}

pub struct AppState {
    pub config: AppConfig,
    pub worker: Worker,
    pub player: AudioPlayer,
    pub global_hotkeys: GlobalHotkeyManager,
    pub icons: Option<AppIcons>,

    // 本地导入有声书与底部播放列表弹窗状态
    pub local_album_title: String,
    pub local_album_dir: String,
    pub local_tracks: Vec<LocalAudioTrack>,
    pub local_current_track: Option<usize>,
    pub playlist_open: bool,

    // 导航与主题
    pub page: NavPage,
    pub nav_back: Vec<NavPage>,
    pub nav_forward: Vec<NavPage>,
    pub recording_shortcut: Option<ShortcutAction>,
    pub overview_tab: OverviewTab,
    pub bookshelf_filter: String,
    pub bookshelf_edit_pose: bool,
    pub bookshelf_pose_target: Option<usize>,
    /// 书架右键/姿态菜单状态 `(book_idx, anchor_x, anchor_y)`
    pub bookshelf_context_menu: Option<(usize, f32, f32)>,
    pub bookshelf_hovered: Option<usize>,
    pub bookshelf_hover_t: HashMap<usize, f32>,
    pub bookshelf_drag: Option<BookshelfDrag>,
    pub bookshelf_settings_open: bool,
    /// 待确认移除的书架条目 `(platform, album_id, title)`
    pub bookshelf_remove_confirm: Option<(String, String, String)>,
    pub book_covers: HashMap<String, Image>,
    pub book_cover_inflight: HashSet<String>,
    pub book_spine_images: HashMap<String, Image>,
    pub book_spine_inflight: HashSet<String>,
    // 编辑单本书籍信息可拖动悬浮窗口状态
    pub book_edit_index: Option<usize>,
    pub book_editor_pos: [f32; 2],
    pub book_editor_drag_start: [f32; 2],
    pub book_edit_title: TextEdit,
    pub book_edit_subtitle: TextEdit,
    pub book_edit_cover_url: TextEdit,
    pub book_edit_spine_url: TextEdit,
    pub window_focused: bool,
    pub appearance: ColorScheme,
    pub show_disclaimer_modal: bool,
    pub show_onboarding: bool,
    pub onboarding_step: usize,
    pub guide_doc: GuideDoc,
    pub guide_collapsed: HashSet<String>,
    pub guide_images: HashMap<String, Image>,
    // 平台登录配置弹窗（JSON 键值对编辑 + 智能解析）
    pub login_cfg_open: bool,
    pub login_cfg_platform: LoginConfigPlatform,
    pub login_cfg_smart_input: TextEdit,
    pub login_cfg_fields: Vec<TextEdit>,
    pub login_cfg_status: String,
    // 曲目列表可拖拽表头列宽与排序状态
    pub track_title_col_w: f32,
    track_title_col_drag_start: f32,
    pub track_dur_col_w: f32,
    track_dur_col_drag_start: f32,
    pub select_all_hover: Option<Platform>,
    pub lrts_sort: TrackSort,
    pub xm_sort: TrackSort,
    pub qd_sort: TrackSort,
    pub open_select: Option<OpenSelect>,

    // 左下角自动消失且可复制的消息弹窗
    pub toast: Option<ToastItem>,
    toast_seq: u64,
    last_now: f64,
    last_anim_now: f64,
    last_progress_save: f64,
    last_lrts_status: String,
    last_xm_status: String,
    last_qd_status: String,
    last_player_err: Option<String>,

    // 液态玻璃 & 动态/静态壁纸状态
    pub bg_phase: f64,
    pub custom_bg_image: Option<Image>,
    pub custom_bg_video: Option<Player>,
    pub wallpaper_status: String,

    // 下载进度任务队列（跨平台实时进度与错误详情）
    pub download_tasks: Vec<DownloadTaskRecord>,
    /// 按专辑分组时已收起的专辑 key 集合
    pub collapsed_download_albums: std::collections::HashSet<String>,
    pub download_sort_key: DownloadSortKey,
    pub download_sort_asc: bool,
    pub download_filter: DownloadFilter,

    // 概览统计（后台扫描）
    pub local_audio_count: usize,
    pub local_audio_bytes: u64,
    pub cache_entries: usize,
    pub recent_files: Vec<(String, String, u64)>,

    // 懒人听书状态
    pub lrts_search_input: TextEdit,
    pub lrts_range_start: TextEdit,
    pub lrts_range_end: TextEdit,
    pub lrts_quality: i32, // 1=标准 2=高清 3=极致
    pub lrts_searching: bool,
    pub lrts_loading_album: bool,
    pub lrts_results: Vec<LrtsSearchItem>,
    pub lrts_selected_result: Option<usize>,
    pub lrts_album_id: String,
    pub lrts_album_title: String,
    pub lrts_album_cover: String,
    pub lrts_tracks: Vec<LrtsTrack>,
    pub lrts_current_track: Option<usize>,
    pub lrts_page: usize,
    pub lrts_page_size: usize,
    pub lrts_status: String,
    // 懒人听书登录弹窗
    pub lrts_login_open: bool,
    pub lrts_login_mode: LrtsLoginMode,
    pub lrts_auth_edit: TextEdit,
    pub lrts_wechat_cookie_edit: TextEdit,
    // 懒人听书全部下载音质确认弹窗
    pub lrts_download_all_open: bool,
    pub lrts_download_all_quality: i32,
    pub lrts_pending_download_all: Option<i32>,

    // 喜马拉雅状态
    pub xm_url_input: TextEdit,
    pub xm_quality: i32, // 1=标准 2=高清 3=超高 4=无损（默认最高音质）
    pub xm_download_all_open: bool,
    pub xm_download_all_quality: i32,
    pub xm_pending_download_all: Option<i32>,
    pub xm_searching: bool,
    pub xm_last_search_guest: bool,
    pub xm_results: Vec<XimalayaSearchItem>,
    pub xm_selected_result: Option<usize>,
    pub xm_loading: bool,
    pub xm_album_id: String,
    pub xm_album_title: String,
    pub xm_album_cover: String,
    pub xm_album_intro: String,
    pub xm_tracks: Vec<XimalayaTrack>,
    pub xm_page: usize,
    pub xm_page_size: usize,
    pub xm_range_start: TextEdit,
    pub xm_range_end: TextEdit,
    pub xm_show_all: bool,
    pub xm_current_track: Option<usize>,
    pub xm_status: String,
    pub xm_login_open: bool,
    pub xm_login_tab: XimalayaLoginTab,
    pub xm_cookie_edit: TextEdit,
    pub xm_capture_edit: TextEdit,
    pub xm_qr_image: Option<Image>,
    pub xm_qr_id: String,
    pub xm_qr_status: String,
    pub xm_qr_loading: bool,
    pub xm_qr_cancel: Arc<AtomicBool>,
    pub xm_user_name: String,

    // 起点状态
    pub qd_search_input: TextEdit,
    pub qd_searching: bool,
    pub qd_loading_book: bool,
    pub qd_books: Vec<QidianBook>,
    pub qd_selected_book: Option<usize>,
    pub qd_current_adid: String,
    pub qd_current_title: String,
    pub qd_current_cover: String,
    pub qd_chapters: Vec<QidianChapter>,
    pub qd_page: usize,
    pub qd_page_size: usize,
    pub qd_show_all: bool,
    pub qd_current_chapter: Option<usize>,
    pub qd_status: String,
    pub qd_login_open: bool,
    pub qd_login_mode: QidianLoginMode,
    pub qd_cookie_edit: TextEdit,
    pub qd_auth_edit: TextEdit,
    pub qd_login_status: String,

    // 设置页状态（弹出式模态框）
    pub settings_open: bool,
    pub settings_cat: SettingsCategory,
    pub save_dir_edit: TextEdit,
    pub cache_dir_edit: TextEdit,
    pub settings_status: String,
    // 音频转码工具（支持通用音频 + QQ 音乐 / 酷狗 / 酷我 / 网易云加密格式解密转码）
    pub convert_dir_edit: TextEdit,
    pub convert_out_dir_edit: TextEdit,
    pub convert_platform_filter: String,
    pub convert_qmc_ekey_edit: TextEdit,
    pub convert_format_idx: usize,
    pub convert_quality_idx: usize,
    pub convert_speed_idx: usize,
    pub convert_running: bool,
    pub convert_drop_hover: bool,
    pub convert_status: String,
    pub convert_logs: Vec<String>,
    // 环境检测与依赖自动下载
    pub env_ffmpeg_edit: TextEdit,
    pub env_checking: bool,
    pub env_report: Option<EnvCheckReport>,
    pub env_downloading_ffmpeg: bool,
    pub env_status: String,
    // 检查更新状态
    pub update_checking: bool,
    pub update_info: Option<UpdateCheckInfo>,
    pub update_status: String,
}

impl AppState {
    pub fn new() -> Self {
        let mut config = settings::load_config();
        if config.lrts_mode == "web" {
            config.lrts_mode = "wechat".into();
        }
        let appearance = match config.dark_mode {
            1 => ColorScheme::Light,
            2 => ColorScheme::Dark,
            _ => ColorScheme::System,
        };
        let lrts_auth_text = if config.lrts_auth.is_empty() {
            String::new()
        } else {
            serde_json::to_string_pretty(&config.lrts_auth).unwrap_or_default()
        };
        let lrts_login_mode = match config.lrts_mode.as_str() {
            "app" => LrtsLoginMode::App,
            _ => LrtsLoginMode::Wechat,
        };
        let save_dir = config.save_dir.clone();
        let cache_dir = config.cache_dir.clone();
        let ffmpeg_path = config.ffmpeg_path.clone();
        let lrts_cookie = config.lrts_cookie.clone();
        let xm_cookie = config.ximalaya_cookie.clone();
        let xm_nickname = config.ximalaya_nickname.clone();
        let qd_cookie = config.qidian_cookie.clone();
        let qd_auth_text = if config.qidian_auth.is_empty() {
            String::new()
        } else {
            serde_json::to_string_pretty(&config.qidian_auth).unwrap_or_default()
        };
        let qd_login_mode = if config.qidian_mode == "app" {
            QidianLoginMode::App
        } else {
            QidianLoginMode::WebQr
        };
        let show_disclaimer_modal = !config.disclaimer_acked;
        let show_onboarding = config.disclaimer_acked && !config.onboarding_done;

        let mut player = AudioPlayer::new();
        player.set_rate(config.playback_rate);

        Self {
            config,
            worker: Worker::new(),
            player,
            global_hotkeys: GlobalHotkeyManager::new(),
            icons: None,

            local_album_title: String::new(),
            local_album_dir: String::new(),
            local_tracks: Vec::new(),
            local_current_track: None,
            playlist_open: false,

            page: NavPage::Overview,
            nav_back: Vec::new(),
            nav_forward: Vec::new(),
            recording_shortcut: None,
            overview_tab: OverviewTab::Recent,
            bookshelf_filter: String::new(),
            bookshelf_edit_pose: false,
            bookshelf_pose_target: None,
            bookshelf_context_menu: None,
            bookshelf_hovered: None,
            bookshelf_hover_t: HashMap::new(),
            bookshelf_drag: None,
            bookshelf_settings_open: false,
            bookshelf_remove_confirm: None,
            book_covers: HashMap::new(),
            book_cover_inflight: HashSet::new(),
            book_spine_images: HashMap::new(),
            book_spine_inflight: HashSet::new(),
            book_edit_index: None,
            book_editor_pos: [856.0, 56.0],
            book_editor_drag_start: [856.0, 56.0],
            book_edit_title: TextEdit::new(""),
            book_edit_subtitle: TextEdit::new(""),
            book_edit_cover_url: TextEdit::new(""),
            book_edit_spine_url: TextEdit::new(""),
            window_focused: true,
            appearance,
            show_disclaimer_modal,
            show_onboarding,
            onboarding_step: 0,
            guide_doc: GuideDoc::QuickStart,
            guide_collapsed: HashSet::new(),
            guide_images: HashMap::new(),
            login_cfg_open: false,
            login_cfg_platform: LoginConfigPlatform::LrtsApp,
            login_cfg_smart_input: TextEdit::new(""),
            login_cfg_fields: Vec::new(),
            login_cfg_status: String::new(),
            track_title_col_w: 440.0,
            track_title_col_drag_start: 440.0,
            track_dur_col_w: 72.0,
            track_dur_col_drag_start: 72.0,
            select_all_hover: None,
            lrts_sort: TrackSort::default(),
            xm_sort: TrackSort::default(),
            qd_sort: TrackSort::default(),
            open_select: None,

            toast: None,
            toast_seq: 0,
            last_now: 0.0,
            last_anim_now: 0.0,
            last_progress_save: 0.0,
            last_lrts_status: "就绪".into(),
            last_xm_status: "就绪".into(),
            last_qd_status: "就绪".into(),
            last_player_err: None,

            bg_phase: 0.0,
            custom_bg_image: None,
            custom_bg_video: None,
            wallpaper_status: String::new(),

            download_tasks: settings::load_download_history(),
            collapsed_download_albums: std::collections::HashSet::new(),
            download_sort_key: DownloadSortKey::Order,
            download_sort_asc: true,
            download_filter: DownloadFilter::All,

            local_audio_count: 0,
            local_audio_bytes: 0,
            cache_entries: 0,
            recent_files: Vec::new(),

            lrts_search_input: TextEdit::new(""),
            lrts_range_start: TextEdit::new(""),
            lrts_range_end: TextEdit::new(""),
            lrts_quality: 1,
            lrts_searching: false,
            lrts_loading_album: false,
            lrts_results: Vec::new(),
            lrts_selected_result: None,
            lrts_album_id: String::new(),
            lrts_album_title: String::new(),
            lrts_album_cover: String::new(),
            lrts_tracks: Vec::new(),
            lrts_current_track: None,
            lrts_page: 1,
            lrts_page_size: 50,
            lrts_status: "就绪".into(),
            lrts_login_open: false,
            lrts_login_mode,
            lrts_auth_edit: TextEdit::new(&lrts_auth_text),
            lrts_wechat_cookie_edit: TextEdit::new(&lrts_cookie),
            lrts_download_all_open: false,
            lrts_download_all_quality: 1,
            lrts_pending_download_all: None,

            xm_url_input: TextEdit::new(""),
            xm_quality: 4,
            xm_download_all_open: false,
            xm_download_all_quality: 4,
            xm_pending_download_all: None,
            xm_searching: false,
            xm_last_search_guest: false,
            xm_results: Vec::new(),
            xm_selected_result: None,
            xm_loading: false,
            xm_album_id: String::new(),
            xm_album_title: String::new(),
            xm_album_cover: String::new(),
            xm_album_intro: String::new(),
            xm_tracks: Vec::new(),
            xm_page: 1,
            xm_page_size: 50,
            xm_range_start: TextEdit::new(""),
            xm_range_end: TextEdit::new(""),
            xm_show_all: false,
            xm_current_track: None,
            xm_status: "就绪".into(),
            xm_login_open: false,
            xm_login_tab: XimalayaLoginTab::ClientCapture,
            xm_cookie_edit: TextEdit::new(&xm_cookie),
            xm_capture_edit: TextEdit::new(""),
            xm_qr_image: None,
            xm_qr_id: String::new(),
            xm_qr_status: String::new(),
            xm_qr_loading: false,
            xm_qr_cancel: Arc::new(AtomicBool::new(true)),
            xm_user_name: xm_nickname,

            qd_search_input: TextEdit::new(""),
            qd_searching: false,
            qd_loading_book: false,
            qd_books: Vec::new(),
            qd_selected_book: None,
            qd_current_adid: String::new(),
            qd_current_title: String::new(),
            qd_current_cover: String::new(),
            qd_chapters: Vec::new(),
            qd_page: 1,
            qd_page_size: 50,
            qd_show_all: false,
            qd_current_chapter: None,
            qd_status: "就绪".into(),
            qd_login_open: false,
            qd_login_mode,
            qd_cookie_edit: TextEdit::new(&qd_cookie),
            qd_auth_edit: TextEdit::new(&qd_auth_text),
            qd_login_status: "在浏览器通过账密或短信验证码登录后，复制起点 Cookie 粘贴应用".into(),

            settings_open: false,
            settings_cat: SettingsCategory::General,
            save_dir_edit: TextEdit::new(&save_dir),
            cache_dir_edit: TextEdit::new(&cache_dir),
            settings_status: String::new(),
            convert_dir_edit: TextEdit::new(&save_dir),
            convert_out_dir_edit: TextEdit::new(""),
            convert_platform_filter: "all".to_string(),
            convert_qmc_ekey_edit: TextEdit::new(""),
            convert_format_idx: 2, // M4A (.m4a)
            convert_quality_idx: 0, // 跟随原码率（自动）
            convert_speed_idx: 2,   // 1.0倍
            convert_running: false,
            convert_drop_hover: false,
            convert_status: String::new(),
            convert_logs: Vec::new(),
            env_ffmpeg_edit: TextEdit::new(&ffmpeg_path),
            env_checking: false,
            env_report: None,
            env_downloading_ffmpeg: false,
            env_status: String::new(),
            update_checking: false,
            update_info: None,
            update_status: String::new(),
        }
    }

    pub fn setup(&mut self, waker: Waker) {
        self.worker.set_waker(waker.clone());
        self.player.set_waker(waker.clone());
        self.global_hotkeys.set_waker(waker.clone());
        self.sync_global_hotkeys();
        self.icons = Some(AppIcons::load(waker));
        // 启动时恢复自定义壁纸（静态图片或动态视频）
        if self.config.wallpaper_mode == "image" && !self.config.wallpaper_image_path.is_empty() {
            let p = self.config.wallpaper_image_path.clone();
            self.load_custom_image_wallpaper(p, false);
        } else if self.config.wallpaper_mode == "video" && !self.config.wallpaper_video_path.is_empty() {
            let p = self.config.wallpaper_video_path.clone();
            self.load_custom_video_wallpaper(p, false);
        }
        self.worker.scan_local_library(self.config.save_dir.clone());
        self.ensure_bookshelf_covers();
    }

    /// 为书架中所有书籍加载本地相册/本地缓存封面与自定义书脊图，缺失时在后台静默拉取并缓存。
    pub fn ensure_bookshelf_covers(&mut self) {
        let items: Vec<(String, String, String, String, String, String)> = self
            .config
            .bookshelf
            .iter()
            .map(|b| {
                (
                    b.platform.clone(),
                    b.album_id.clone(),
                    b.cover_url.clone(),
                    b.cover_local_path.clone(),
                    b.spine_url.clone(),
                    b.spine_local_path.clone(),
                )
            })
            .collect();
        for (platform, album_id, cover_url, cover_local, spine_url, spine_local) in items {
            let key = cover_cache_key(&platform, &album_id);
            // 1. 封面图：优先本地相册（自动缩放防 8192px 超限）-> 缓存文件 -> 网络链接 / 自动回填
            if !self.book_covers.contains_key(&key) {
                let mut loaded = false;
                if !cover_local.trim().is_empty() && std::path::Path::new(cover_local.trim()).is_file() {
                    let cached_local = local_cover_cache_path(&platform, &album_id);
                    if cached_local.is_file()
                        && std::fs::metadata(&cached_local).map(|m| m.len() > 128).unwrap_or(false)
                    {
                        if let (Some(icons), Ok(bytes)) = (&self.icons, std::fs::read(&cached_local)) {
                            self.book_covers.insert(key.clone(), icons.cache.load(bytes));
                            loaded = true;
                        }
                    } else if self.book_cover_inflight.insert(key.clone()) {
                        self.worker.prepare_local_book_image(
                            platform.clone(),
                            album_id.clone(),
                            cover_local.trim().to_string(),
                            false,
                            false,
                        );
                        loaded = true;
                    }
                }
                if !loaded {
                    let local_path = cover_cache_path(&platform, &album_id);
                    if local_path.is_file()
                        && std::fs::metadata(&local_path).map(|m| m.len() > 128).unwrap_or(false)
                    {
                        if let (Some(icons), Ok(bytes)) = (&self.icons, std::fs::read(&local_path)) {
                            self.book_covers.insert(key.clone(), icons.cache.load(bytes));
                            loaded = true;
                        }
                    }
                }
                if !loaded && self.book_cover_inflight.insert(key.clone()) {
                    self.worker.fetch_book_cover(
                        self.config.clone(),
                        platform.clone(),
                        album_id.clone(),
                        cover_url,
                        false,
                    );
                }
            }

            // 2. 自定义书脊图：优先书脊本地相册（自动缩放防 8192px 超限）-> 缓存文件 -> 书脊网络链接
            if !self.book_spine_images.contains_key(&key) {
                let mut loaded = false;
                if !spine_local.trim().is_empty() && std::path::Path::new(spine_local.trim()).is_file() {
                    let cached_local = local_spine_cache_path(&platform, &album_id);
                    if cached_local.is_file()
                        && std::fs::metadata(&cached_local).map(|m| m.len() > 128).unwrap_or(false)
                    {
                        if let (Some(icons), Ok(bytes)) = (&self.icons, std::fs::read(&cached_local)) {
                            self.book_spine_images.insert(key.clone(), icons.cache.load(bytes));
                            loaded = true;
                        }
                    } else if self.book_spine_inflight.insert(key.clone()) {
                        self.worker.prepare_local_book_image(
                            platform.clone(),
                            album_id.clone(),
                            spine_local.trim().to_string(),
                            true,
                            false,
                        );
                        loaded = true;
                    }
                }
                if !loaded && !spine_url.trim().is_empty() {
                    let local_path = spine_cache_path(&platform, &album_id);
                    if local_path.is_file()
                        && std::fs::metadata(&local_path).map(|m| m.len() > 128).unwrap_or(false)
                    {
                        if let (Some(icons), Ok(bytes)) = (&self.icons, std::fs::read(&local_path)) {
                            self.book_spine_images.insert(key.clone(), icons.cache.load(bytes));
                            loaded = true;
                        }
                    }
                }
                if !loaded && !spine_url.trim().is_empty() && self.book_spine_inflight.insert(key) {
                    self.worker
                        .fetch_book_spine_image(platform, album_id, spine_url, false);
                }
            }
        }
    }

    /// 为搜索结果或专辑页加载/缓存专辑封面（缓存命中直接读取，重新搜索时 force_refresh 刷新覆盖，与书架共享缓存）
    pub fn ensure_search_covers(
        &mut self,
        platform: &str,
        items: &[(String, String)],
        force_refresh: bool,
    ) {
        for (album_id, cover_url) in items.iter().take(40) {
            if album_id.trim().is_empty() {
                continue;
            }
            let key = cover_cache_key(platform, album_id);
            if !force_refresh {
                if self.book_covers.contains_key(&key) {
                    continue;
                }
                let local_path = cover_cache_path(platform, album_id);
                if local_path.is_file()
                    && std::fs::metadata(&local_path)
                        .map(|m| m.len() > 128)
                        .unwrap_or(false)
                {
                    if let (Some(icons), Ok(bytes)) = (&self.icons, std::fs::read(&local_path)) {
                        self.book_covers.insert(key, icons.cache.load(bytes));
                        continue;
                    }
                }
            }
            if !cover_url.trim().is_empty() && self.book_cover_inflight.insert(key) {
                self.worker.fetch_book_cover(
                    self.config.clone(),
                    platform.to_string(),
                    album_id.clone(),
                    cover_url.clone(),
                    force_refresh,
                );
            }
        }
    }

    pub fn open_book_editor(&mut self, idx: usize) {
        let Some(item) = self.config.bookshelf.get(idx).cloned() else {
            return;
        };
        self.book_edit_index = Some(idx);
        self.book_edit_title = TextEdit::new(&item.title);
        self.book_edit_subtitle = TextEdit::new(&item.subtitle);
        self.book_edit_cover_url = TextEdit::new(&item.cover_url);
        self.book_edit_spine_url = TextEdit::new(&item.spine_url);
    }

    pub fn save_book_editor(&mut self) {
        let Some(idx) = self.book_edit_index else {
            return;
        };
        let Some(item) = self.config.bookshelf.get_mut(idx) else {
            self.book_edit_index = None;
            return;
        };
        let new_title = self.book_edit_title.text.trim().to_string();
        if !new_title.is_empty() {
            item.title = new_title;
        }
        item.subtitle = self.book_edit_subtitle.text.trim().to_string();

        let new_cover_url = self.book_edit_cover_url.text.trim().to_string();
        let cover_url_changed = new_cover_url != item.cover_url;
        item.cover_url = new_cover_url.clone();

        let new_spine_url = self.book_edit_spine_url.text.trim().to_string();
        let spine_url_changed = new_spine_url != item.spine_url;
        item.spine_url = new_spine_url.clone();
        if spine_url_changed && !new_spine_url.is_empty() && item.spine_style.is_empty() {
            item.spine_style = "custom_image".to_string();
        }

        let platform = item.platform.clone();
        let album_id = item.album_id.clone();
        let cover_local = item.cover_local_path.clone();
        let spine_local = item.spine_local_path.clone();
        let display_title = item.title.clone();

        let key = cover_cache_key(&platform, &album_id);
        if cover_url_changed && cover_local.is_empty() {
            self.book_covers.remove(&key);
            self.book_cover_inflight.remove(&key);
            if !new_cover_url.is_empty() {
                self.book_cover_inflight.insert(key.clone());
                self.worker.fetch_book_cover(
                    self.config.clone(),
                    platform.clone(),
                    album_id.clone(),
                    new_cover_url,
                    true,
                );
            }
        }
        if spine_url_changed && spine_local.is_empty() {
            self.book_spine_images.remove(&key);
            self.book_spine_inflight.remove(&key);
            if !new_spine_url.is_empty() {
                self.book_spine_inflight.insert(key);
                self.worker
                    .fetch_book_spine_image(platform, album_id, new_spine_url, true);
            }
        }

        self.worker.save_config_async(self.config.clone());
        self.book_edit_index = None;
        self.push_toast_now(format!("已保存书籍信息：{display_title}"));
    }

    pub fn set_book_cover_local(&mut self, idx: usize, path: String) {
        let Some(item) = self.config.bookshelf.get_mut(idx) else {
            return;
        };
        let platform = item.platform.clone();
        let album_id = item.album_id.clone();
        let key = cover_cache_key(&platform, &album_id);
        item.cover_local_path = path.clone();
        if !path.is_empty() && (item.spine_style.is_empty() || item.spine_style == "auto") {
            item.spine_style = "cover".to_string();
        }
        self.book_covers.remove(&key);
        self.book_cover_inflight.remove(&key);
        self.worker.save_config_async(self.config.clone());
        if !path.is_empty() {
            self.book_cover_inflight.insert(key);
            self.worker
                .prepare_local_book_image(platform, album_id, path, false, true);
        } else {
            let _ = std::fs::remove_file(local_cover_cache_path(&platform, &album_id));
            self.ensure_bookshelf_covers();
        }
    }

    pub fn set_book_spine_local(&mut self, idx: usize, path: String) {
        let Some(item) = self.config.bookshelf.get_mut(idx) else {
            return;
        };
        let platform = item.platform.clone();
        let album_id = item.album_id.clone();
        let key = cover_cache_key(&platform, &album_id);
        item.spine_local_path = path.clone();
        if !path.is_empty() {
            item.spine_style = "custom_image".to_string();
        }
        self.book_spine_images.remove(&key);
        self.book_spine_inflight.remove(&key);
        self.worker.save_config_async(self.config.clone());
        if !path.is_empty() {
            self.book_spine_inflight.insert(key);
            self.worker
                .prepare_local_book_image(platform, album_id, path, true, true);
        } else {
            let _ = std::fs::remove_file(local_spine_cache_path(&platform, &album_id));
            self.ensure_bookshelf_covers();
        }
    }

    pub fn set_book_spine_style(&mut self, idx: usize, style: &str) {
        if let Some(item) = self.config.bookshelf.get_mut(idx) {
            item.spine_style = style.to_string();
            self.worker.save_config_async(self.config.clone());
        }
    }

    pub fn set_book_custom_size(
        &mut self,
        idx: usize,
        spine_width: Option<f32>,
        cover_width: Option<f32>,
        height: Option<f32>,
        save: bool,
    ) {
        if let Some(item) = self.config.bookshelf.get_mut(idx) {
            item.custom_width = spine_width.map(|v| v.round().clamp(20.0, 76.0));
            item.custom_cover_width = cover_width.map(|v| v.round().clamp(84.0, 200.0));
            item.custom_height = height.map(|v| v.round().clamp(110.0, 260.0));
            if save {
                self.worker.save_config_async(self.config.clone());
            }
        }
    }

    pub fn set_wallpaper_preset(&mut self, preset: usize) {
        self.config.wallpaper_mode = "dynamic".into();
        self.config.wallpaper_preset = preset.min(3);
        if let Some(v) = self.custom_bg_video.take() {
            v.pause();
        }
        self.wallpaper_status = "已切换内置动态壁纸".into();
        self.worker.save_config_async(self.config.clone());
    }

    pub fn cycle_wallpaper_preset(&mut self) {
        let next = (self.config.wallpaper_preset + 1) % 4;
        self.set_wallpaper_preset(next);
    }

    pub fn load_custom_image_wallpaper(&mut self, path: String, persist: bool) {
        if let Some(v) = self.custom_bg_video.take() {
            v.pause();
        }
        if let Some(icons) = &self.icons {
            self.custom_bg_image = Some(icons.cache.file(&path, 1920.0, 1.0));
        }
        self.config.wallpaper_mode = "image".into();
        self.config.wallpaper_image_path = path.clone();
        self.wallpaper_status = format!("已应用静态壁纸：{path}");
        if persist {
            self.worker.save_config_async(self.config.clone());
        }
    }

    pub fn load_custom_video_wallpaper(&mut self, path: String, persist: bool) {
        if let Some(v) = self.custom_bg_video.take() {
            v.pause();
        }
        let clip = Player::file(&path);
        clip.set_looping(true);
        clip.set_muted(true);
        clip.play();
        self.custom_bg_video = Some(clip);
        self.config.wallpaper_mode = "video".into();
        self.config.wallpaper_video_path = path.clone();
        self.wallpaper_status = format!("已应用动态视频壁纸：{path}");
        if persist {
            self.worker.save_config_async(self.config.clone());
        }
    }

    pub fn set_glass_blur(&mut self, depth: f32, save: bool) {
        self.config.glass_blur = depth.clamp(0.0, 100.0);
        self.config.theme_preset = "custom".to_string();
        if save {
            self.worker.save_config_async(self.config.clone());
        }
    }

    pub fn resolved_window_backdrop(&self) -> rune::WindowBackdrop {
        if self.config.glass_backdrop != "system" {
            return rune::WindowBackdrop::None;
        }
        match self.config.windows_backdrop_style.as_str() {
            "accent" => rune::WindowBackdrop::Blur,
            "mica" => rune::WindowBackdrop::Mica,
            "mica-alt" => rune::WindowBackdrop::MicaAlt,
            _ => rune::WindowBackdrop::Acrylic,
        }
    }

    pub fn set_glass_backdrop(&mut self, mode: &str, tx: &mut Tx) {
        let normalized = if mode == "system" { "system" } else { "transparent" };
        self.config.glass_backdrop = normalized.to_string();
        self.config.theme_preset = "custom".to_string();
        tx.set_window_backdrop(self.resolved_window_backdrop());
        self.worker.save_config_async(self.config.clone());
    }

    pub fn set_windows_backdrop_style(&mut self, style: &str, tx: &mut Tx) {
        let normalized = match style {
            "accent" => "accent",
            "mica" => "mica",
            "mica-alt" => "mica-alt",
            _ => "acrylic",
        };
        self.config.windows_backdrop_style = normalized.to_string();
        self.config.glass_backdrop = "system".to_string();
        self.config.theme_preset = "custom".to_string();
        tx.set_window_backdrop(self.resolved_window_backdrop());
        self.worker.save_config_async(self.config.clone());
    }

    pub fn clear_wallpaper_image(&mut self) {
        self.custom_bg_image = None;
        self.config.wallpaper_image_path.clear();
        if self.config.wallpaper_mode == "image" {
            self.config.wallpaper_mode = "dynamic".to_string();
            self.config.wallpaper_preset = 3;
        }
        self.wallpaper_status = "已清除背景图片".to_string();
        self.worker.save_config_async(self.config.clone());
    }

    #[allow(dead_code)]
    pub fn set_glass_opacity(&mut self, alpha: f32, save: bool) {
        self.config.glass_opacity = alpha.clamp(0.04, 0.36);
        if save {
            self.worker.save_config_async(self.config.clone());
        }
    }

    pub fn set_wallpaper_dim(&mut self, dim: f32, save: bool) {
        self.config.wallpaper_dim = dim.clamp(0.0, 0.65);
        self.config.theme_preset = "custom".to_string();
        if save {
            self.worker.save_config_async(self.config.clone());
        }
    }

    pub fn set_glass_material(&mut self, material: &str) {
        self.config.glass_material = match material {
            "acrylic" => "acrylic".to_string(),
            _ => "liquid_glass".to_string(),
        };
        self.config.theme_preset = "custom".to_string();
        self.worker.save_config_async(self.config.clone());
    }

    pub fn set_window_opacity(&mut self, opacity: f32, save: bool) {
        let clamped = opacity.clamp(0.0, 1.0);
        self.config.window_opacity = clamped;
        self.config.page_opacity = clamped;
        self.config.theme_preset = "custom".to_string();
        if save {
            self.worker.save_config_async(self.config.clone());
        }
    }

    pub fn apply_theme_preset(&mut self, preset_id: &str, tx: &mut Tx) {
        if !self.config.apply_theme_preset(preset_id) {
            return;
        }
        let scheme = match self.config.dark_mode {
            1 => ColorScheme::Light,
            2 => ColorScheme::Dark,
            _ => ColorScheme::System,
        };
        self.appearance = scheme;
        tx.set_color_scheme(scheme);
        tx.set_window_backdrop(self.resolved_window_backdrop());
        tx.color_motion(rune::tok::motion::CALM);
        self.worker.save_config_async(self.config.clone());
        if let Some(info) = crate::core::settings::THEME_PRESETS
            .iter()
            .find(|p| p.id == preset_id)
        {
            self.wallpaper_status = format!("已应用主题预设：{}", info.name);
            self.push_toast(format!("已切换主题预设：{}", info.name), self.bg_phase);
        }
    }

    pub fn handle_book_editor_drag(&mut self, d: &Drag, tx: &mut Tx) {
        match d.phase {
            Phase::Down => {
                self.book_editor_drag_start = self.book_editor_pos;
            }
            Phase::Move => {
                let x = (self.book_editor_drag_start[0] + d.dx).clamp(16.0, 1280.0);
                let y = (self.book_editor_drag_start[1] + d.dy).clamp(12.0, 560.0);
                self.book_editor_pos = [x, y];
                tx.instant();
            }
            Phase::Up => {
                if d.cancelled() {
                    self.book_editor_pos = self.book_editor_drag_start;
                    tx.instant();
                }
            }
        }
    }

    pub fn handle_track_title_col_resize(&mut self, d: &Drag, tx: &mut Tx) {
        match d.phase {
            Phase::Down => {
                self.track_title_col_drag_start = self.track_title_col_w;
            }
            Phase::Move => {
                self.track_title_col_w = (self.track_title_col_drag_start + d.dx).clamp(180.0, 1400.0);
                tx.instant();
            }
            Phase::Up => {
                if d.cancelled() {
                    self.track_title_col_w = self.track_title_col_drag_start;
                    tx.instant();
                }
            }
        }
    }

    pub fn handle_track_dur_col_resize(&mut self, d: &Drag, tx: &mut Tx) {
        match d.phase {
            Phase::Down => {
                self.track_dur_col_drag_start = self.track_dur_col_w;
            }
            Phase::Move => {
                self.track_dur_col_w = (self.track_dur_col_drag_start + d.dx).clamp(56.0, 160.0);
                tx.instant();
            }
            Phase::Up => {
                if d.cancelled() {
                    self.track_dur_col_w = self.track_dur_col_drag_start;
                    tx.instant();
                }
            }
        }
    }

    pub fn reset_track_col_widths(&mut self) {
        self.track_title_col_w = 440.0;
        self.track_dur_col_w = 72.0;
    }

    pub fn select_guide_doc(&mut self, doc: GuideDoc) {
        self.guide_doc = doc;
        self.ensure_guide_images(doc);
    }

    pub fn ensure_guide_images(&mut self, doc: GuideDoc) {
        let Some(icons) = &self.icons else {
            return;
        };
        let md = doc.load_markdown();
        let base_dir = settings::app_root_dir().join("docs").join("guide");
        for rel in crate::ui::guide::extract_markdown_image_paths(&md) {
            if self.guide_images.contains_key(&rel) {
                continue;
            }
            let normalized = rel.trim_start_matches("./").replace('/', std::path::MAIN_SEPARATOR_STR);
            let full = base_dir.join(&normalized);
            if full.is_file() {
                if let Ok(bytes) = std::fs::read(&full) {
                    self.guide_images.insert(rel, icons.cache.load(bytes));
                }
            }
        }
    }

    pub fn toggle_guide_group(&mut self, group_id: &str) {
        if !self.guide_collapsed.remove(group_id) {
            self.guide_collapsed.insert(group_id.to_string());
        }
    }

    pub fn toggle_track_sort(&mut self, platform: Platform, field: TrackSortField) {
        let sort = match platform {
            Platform::Lrts => &mut self.lrts_sort,
            Platform::Ximalaya => &mut self.xm_sort,
            Platform::Qidian => &mut self.qd_sort,
            Platform::Local => return,
        };
        if sort.field == field {
            sort.asc = !sort.asc;
        } else {
            sort.field = field;
            sort.asc = true;
        }
        if platform == Platform::Lrts {
            self.lrts_page = 1;
        }
    }

    pub fn lrts_sorted_indices(&self) -> Vec<usize> {
        let mut indices: Vec<usize> = (0..self.lrts_tracks.len()).collect();
        match self.lrts_sort.field {
            TrackSortField::Index => {
                if !self.lrts_sort.asc {
                    indices.reverse();
                }
            }
            TrackSortField::Duration => {
                indices.sort_by(|&a, &b| {
                    let ord = self.lrts_tracks[a]
                        .duration_sec
                        .cmp(&self.lrts_tracks[b].duration_sec)
                        .then_with(|| a.cmp(&b));
                    if self.lrts_sort.asc { ord } else { ord.reverse() }
                });
            }
        }
        indices
    }

    pub fn xm_sorted_indices(&self) -> Vec<usize> {
        let mut indices: Vec<usize> = (0..self.xm_tracks.len()).collect();
        match self.xm_sort.field {
            TrackSortField::Index => {
                if !self.xm_sort.asc {
                    indices.reverse();
                }
            }
            TrackSortField::Duration => {
                indices.sort_by(|&a, &b| {
                    let ord = self.xm_tracks[a]
                        .duration_sec
                        .cmp(&self.xm_tracks[b].duration_sec)
                        .then_with(|| a.cmp(&b));
                    if self.xm_sort.asc { ord } else { ord.reverse() }
                });
            }
        }
        indices
    }

    pub fn qd_sorted_indices(&self) -> Vec<usize> {
        let mut indices: Vec<usize> = (0..self.qd_chapters.len()).collect();
        if !self.qd_sort.asc {
            indices.reverse();
        }
        indices
    }

    pub fn move_bookshelf_item(&mut self, from_idx: usize, to_idx: usize) {
        let len = self.config.bookshelf.len();
        if from_idx >= len || to_idx >= len || from_idx == to_idx {
            return;
        }
        let item = self.config.bookshelf.remove(from_idx);
        self.config.bookshelf.insert(to_idx, item);

        let remap = |cur: Option<usize>| -> Option<usize> {
            cur.map(|idx| {
                if idx == from_idx {
                    to_idx
                } else if from_idx < to_idx && idx > from_idx && idx <= to_idx {
                    idx - 1
                } else if to_idx < from_idx && idx >= to_idx && idx < from_idx {
                    idx + 1
                } else {
                    idx
                }
            })
        };
        self.bookshelf_pose_target = remap(self.bookshelf_pose_target);
        self.bookshelf_context_menu = self
            .bookshelf_context_menu
            .and_then(|(idx, x, y)| remap(Some(idx)).map(|ni| (ni, x, y)));
        self.book_edit_index = remap(self.book_edit_index);
        self.bookshelf_hovered = None;
        self.bookshelf_hover_t.clear();
        self.worker.save_config_async(self.config.clone());
    }

    /// 处理书架书本拖拽排序（位移 < 6px 保持原点击打开/选中姿态语义，>= 6px 启动拖拽自定义摆放）。
    /// `layout` 为当前可见书本的 `(真实索引, 所在行号, 槽位中心X)` 列表。
    pub fn handle_bookshelf_drag(
        &mut self,
        item_idx: usize,
        layout: &[(usize, usize, f32)],
        row_stride_y: f32,
        edit_mode: bool,
        d: &Drag,
        tx: &mut Tx,
    ) {
        match d.phase {
            Phase::Down => {
                self.close_bookshelf_context_menu();
                self.bookshelf_drag = Some(BookshelfDrag {
                    from_idx: item_idx,
                    to_idx: item_idx,
                    dx: 0.0,
                    dy: 0.0,
                    active: false,
                });
            }
            Phase::Move => {
                let mut activate_now = false;
                let mut is_active = false;
                if let Some(drag) = self.bookshelf_drag.as_mut() {
                    if drag.from_idx != item_idx {
                        return;
                    }
                    if !drag.active && d.dx.hypot(d.dy) >= 6.0 {
                        drag.active = true;
                        activate_now = true;
                    }
                    if drag.active {
                        is_active = true;
                        drag.dx = d.dx;
                        drag.dy = d.dy;
                        if let Some(&(_, orig_row, orig_cx)) =
                            layout.iter().find(|&&(ri, _, _)| ri == item_idx)
                        {
                            let max_row = layout.iter().map(|&(_, r, _)| r).max().unwrap_or(0);
                            let row_delta = if row_stride_y > 1.0 {
                                (d.dy / row_stride_y).round() as isize
                            } else {
                                0
                            };
                            let target_row =
                                (orig_row as isize + row_delta).clamp(0, max_row as isize) as usize;
                            let cur_cx = orig_cx + d.dx;
                            if let Some(&(best_idx, _, _)) = layout
                                .iter()
                                .filter(|&&(_, r, _)| r == target_row)
                                .min_by(|a, b| {
                                    (a.2 - cur_cx)
                                        .abs()
                                        .partial_cmp(&(b.2 - cur_cx).abs())
                                        .unwrap_or(std::cmp::Ordering::Equal)
                                })
                            {
                                drag.to_idx = best_idx;
                            }
                        }
                    }
                }
                if activate_now {
                    self.bookshelf_hovered = None;
                }
                if is_active {
                    tx.instant();
                }
            }
            Phase::Up => {
                let drag = self.bookshelf_drag.take();
                if d.cancelled() {
                    tx.instant();
                    return;
                }
                if let Some(drag) = drag {
                    if drag.active {
                        if drag.from_idx != drag.to_idx {
                            self.move_bookshelf_item(drag.from_idx, drag.to_idx);
                            self.push_toast_now("已调整书本摆放顺序");
                        }
                        tx.instant();
                        return;
                    }
                }
                // 未超过拖拽阈值：保留原点击交互
                if edit_mode {
                    self.bookshelf_pose_target = Some(item_idx);
                } else {
                    self.open_bookshelf_item(item_idx);
                }
            }
        }
    }

    pub fn set_accent_index(&mut self, idx: usize) {
        self.config.accent_index = idx.min(crate::ui::glass::ACCENT_PRESETS.len().saturating_sub(1));
        self.config.theme_preset = "custom".to_string();
        self.worker.save_config_async(self.config.clone());
    }

    pub fn set_appearance(&mut self, scheme: ColorScheme, tx: &mut Tx) {
        self.appearance = scheme;
        self.config.dark_mode = match scheme {
            ColorScheme::System => 0,
            ColorScheme::Light => 1,
            ColorScheme::Dark => 2,
        };
        self.config.theme_preset = "custom".to_string();
        tx.set_color_scheme(scheme);
        tx.color_motion(rune::tok::motion::CALM);
        self.worker.save_config_async(self.config.clone());
    }

    pub fn toggle_dark(&mut self, is_dark: bool, tx: &mut Tx) {
        let next = if is_dark { ColorScheme::Light } else { ColorScheme::Dark };
        self.set_appearance(next, tx);
    }

    pub fn acknowledge_disclaimer(&mut self) {
        self.show_disclaimer_modal = false;
        self.config.disclaimer_acked = true;
        self.worker.save_config_async(self.config.clone());
        if !self.config.onboarding_done {
            self.start_onboarding();
        }
    }

    pub fn start_onboarding(&mut self) {
        self.settings_open = false;
        self.bookshelf_settings_open = false;
        self.book_edit_index = None;
        self.show_onboarding = true;
        self.set_onboarding_step(0);
    }

    pub fn set_onboarding_step(&mut self, step: usize) {
        let clamped = step.min(crate::ui::guide::ONBOARDING_TOTAL_STEPS - 1);
        self.onboarding_step = clamped;
        let target = crate::ui::guide::page_for_onboarding_step(clamped);
        if self.page != target {
            self.page = target;
            if target == NavPage::Bookshelf {
                self.ensure_bookshelf_covers();
            }
        }
    }

    pub fn next_onboarding_step(&mut self) {
        if self.onboarding_step + 1 >= crate::ui::guide::ONBOARDING_TOTAL_STEPS {
            self.finish_onboarding();
        } else {
            self.set_onboarding_step(self.onboarding_step + 1);
        }
    }

    pub fn prev_onboarding_step(&mut self) {
        if self.onboarding_step > 0 {
            self.set_onboarding_step(self.onboarding_step - 1);
        }
    }

    pub fn finish_onboarding(&mut self) {
        self.show_onboarding = false;
        if !self.config.onboarding_done {
            self.config.onboarding_done = true;
            self.worker.save_config_async(self.config.clone());
        }
    }

    pub fn push_toast(&mut self, message: impl Into<String>, now: f64) {
        let msg = message.into();
        let trimmed = msg.trim();
        if trimmed.is_empty() || trimmed == "就绪" {
            return;
        }
        let is_error = trimmed.contains("失败")
            || trimmed.contains("无效")
            || trimmed.contains("错误")
            || trimmed.contains("异常")
            || trimmed.contains("未找到")
            || trimmed.contains("尚未");
        self.toast_seq = self.toast_seq.wrapping_add(1);
        let duration = if is_error { 7.0 } else { 4.5 };
        self.toast = Some(ToastItem {
            id: self.toast_seq,
            message: trimmed.to_string(),
            is_error,
            expires_at: now + duration,
            copied: false,
        });
    }

    #[allow(dead_code)]
    pub fn copy_toast(&mut self, tx: &mut Tx) {
        if let Some(t) = self.toast.as_mut() {
            tx.copy(t.message.clone());
            t.copied = true;
            t.expires_at = self.last_now + 2.5;
        }
    }

    pub fn dismiss_toast(&mut self) {
        self.toast = None;
    }

    pub fn push_toast_now(&mut self, message: impl Into<String>) {
        let now = self.last_now;
        self.push_toast(message, now);
    }

    pub fn track_key_for(&self, platform: Platform, track_index: usize) -> String {
        match platform {
            Platform::Lrts => {
                if let Some(t) = self.lrts_tracks.get(track_index) {
                    format!("lrts:{}:{}", self.lrts_album_id, t.section)
                } else {
                    format!("lrts:{}:{track_index}", self.lrts_album_id)
                }
            }
            Platform::Ximalaya => {
                if let Some(t) = self.xm_tracks.get(track_index) {
                    format!("ximalaya:{}:{}", self.xm_album_id, t.id)
                } else {
                    format!("ximalaya:{}:{track_index}", self.xm_album_id)
                }
            }
            Platform::Qidian => {
                if let Some(ch) = self.qd_chapters.get(track_index) {
                    format!("qidian:{}:{}", self.qd_current_adid, ch.acid)
                } else {
                    format!("qidian:{}:{track_index}", self.qd_current_adid)
                }
            }
            Platform::Local => {
                if let Some(t) = self.local_tracks.get(track_index) {
                    format!("local:{}", t.path.to_string_lossy())
                } else {
                    format!("local:{}:{track_index}", self.local_album_dir)
                }
            }
        }
    }

    pub fn save_current_playback_progress(&mut self, force: bool) {
        if self.player.track_key.is_empty() {
            return;
        }
        let pos = self.player.position_sec;
        if pos < 1.0 {
            return;
        }
        if !force && (self.last_now - self.last_progress_save).abs() < 5.0 {
            return;
        }
        let prev = self
            .config
            .playback_positions
            .get(&self.player.track_key)
            .copied()
            .unwrap_or(-1.0);
        if !force && (pos - prev).abs() < 2.0 {
            return;
        }
        self.last_progress_save = self.last_now;
        self.config
            .playback_positions
            .insert(self.player.track_key.clone(), pos);
        if self.config.playback_positions.len() > 300 {
            if let Some(oldest_key) = self
                .config
                .playback_positions
                .keys()
                .find(|k| k.as_str() != self.player.track_key.as_str())
                .cloned()
            {
                self.config.playback_positions.remove(&oldest_key);
            }
        }
        self.worker.save_config_async(self.config.clone());
    }

    // ------------------------------------------------------------------ //
    // 书架操作
    // ------------------------------------------------------------------ //
    pub fn navigate_to(&mut self, page: NavPage) {
        self.open_select = None;
        if page != self.page {
            self.nav_back.push(self.page);
            if self.nav_back.len() > 50 {
                self.nav_back.remove(0);
            }
            self.nav_forward.clear();
            self.page = page;
        }
        if page == NavPage::Bookshelf {
            self.ensure_bookshelf_covers();
        } else if page == NavPage::Guide {
            self.ensure_guide_images(self.guide_doc);
        } else if page == NavPage::LoginConfig && self.login_cfg_fields.is_empty() {
            self.reload_login_config_fields();
        }
    }

    pub fn navigate_back(&mut self) {
        self.open_select = None;
        if self.show_onboarding {
            self.finish_onboarding();
            return;
        }
        if self.book_edit_index.is_some() {
            self.book_edit_index = None;
            return;
        }
        if self.bookshelf_remove_confirm.is_some() {
            self.bookshelf_remove_confirm = None;
            return;
        }
        if self.bookshelf_settings_open {
            self.bookshelf_settings_open = false;
            return;
        }
        if self.playlist_open {
            self.playlist_open = false;
            return;
        }
        if self.login_cfg_open {
            self.login_cfg_open = false;
            return;
        }
        if self.settings_open {
            self.settings_open = false;
            self.recording_shortcut = None;
            return;
        }
        if self.lrts_login_open {
            self.lrts_login_open = false;
            return;
        }
        if self.xm_login_open {
            self.xm_close_login();
            return;
        }
        if self.qd_login_open {
            self.qd_login_open = false;
            return;
        }
        if self.lrts_download_all_open {
            self.lrts_download_all_open = false;
            return;
        }
        if let Some(prev) = self.nav_back.pop() {
            self.nav_forward.push(self.page);
            self.page = prev;
            if prev == NavPage::Bookshelf {
                self.ensure_bookshelf_covers();
            }
        }
    }

    pub fn navigate_forward(&mut self) {
        self.open_select = None;
        if let Some(next) = self.nav_forward.pop() {
            self.nav_back.push(self.page);
            self.page = next;
            if next == NavPage::Bookshelf {
                self.ensure_bookshelf_covers();
            }
        }
    }

    pub fn shortcut_code(&self, action: ShortcutAction) -> &str {
        let sc = &self.config.shortcuts;
        match action {
            ShortcutAction::GlobalPlayPause => &sc.global_play_pause,
            ShortcutAction::GlobalPrevTrack => &sc.global_prev_track,
            ShortcutAction::GlobalNextTrack => &sc.global_next_track,
            ShortcutAction::NavBack => &sc.nav_back,
            ShortcutAction::NavForward => &sc.nav_forward,
            ShortcutAction::PlayPause => &sc.play_pause,
            ShortcutAction::PrevTrack => &sc.prev_track,
            ShortcutAction::NextTrack => &sc.next_track,
            ShortcutAction::OpenSettings => &sc.open_settings,
            ShortcutAction::GoBookshelf => &sc.go_bookshelf,
            ShortcutAction::ToggleTheme => &sc.toggle_theme,
        }
    }

    pub fn sync_global_hotkeys(&self) {
        let sc = &self.config.shortcuts;
        self.global_hotkeys.sync(GlobalHotkeyBindings {
            play_pause: sc.global_play_pause.clone(),
            prev_track: sc.global_prev_track.clone(),
            next_track: sc.global_next_track.clone(),
        });
    }

    pub fn set_shortcut(&mut self, action: ShortcutAction, code: String) {
        if action.is_global()
            && !code.trim().is_empty()
            && crate::core::global_hotkey::parse_win32_hotkey(&code).is_none()
        {
            self.recording_shortcut = None;
            self.push_toast_now("全局快捷键不支持鼠标侧键，请按下键盘按键或组合键（如 Ctrl+Alt+Space）");
            return;
        }
        let sc = &mut self.config.shortcuts;
        match action {
            ShortcutAction::GlobalPlayPause => sc.global_play_pause = code.clone(),
            ShortcutAction::GlobalPrevTrack => sc.global_prev_track = code.clone(),
            ShortcutAction::GlobalNextTrack => sc.global_next_track = code.clone(),
            ShortcutAction::NavBack => sc.nav_back = code.clone(),
            ShortcutAction::NavForward => sc.nav_forward = code.clone(),
            ShortcutAction::PlayPause => sc.play_pause = code.clone(),
            ShortcutAction::PrevTrack => sc.prev_track = code.clone(),
            ShortcutAction::NextTrack => sc.next_track = code.clone(),
            ShortcutAction::OpenSettings => sc.open_settings = code.clone(),
            ShortcutAction::GoBookshelf => sc.go_bookshelf = code.clone(),
            ShortcutAction::ToggleTheme => sc.toggle_theme = code.clone(),
        }
        self.recording_shortcut = None;
        if action.is_global() {
            self.sync_global_hotkeys();
        }
        self.worker.save_config_async(self.config.clone());
        self.push_toast_now(format!(
            "已绑定「{}」：{}",
            action.label(),
            format_shortcut_label(&code)
        ));
    }

    pub fn reset_shortcuts(&mut self) {
        self.config.shortcuts = ShortcutSettings::default();
        self.recording_shortcut = None;
        self.sync_global_hotkeys();
        self.worker.save_config_async(self.config.clone());
        self.push_toast_now("已恢复全部默认快捷键（全局快捷键默认未设置）");
    }

    pub fn trigger_shortcut_action(&mut self, action: ShortcutAction, tx: &mut Tx) {
        match action {
            ShortcutAction::GlobalPlayPause | ShortcutAction::PlayPause => {
                let was_playing = self.player.is_playing;
                self.player.toggle();
                if was_playing {
                    self.save_current_playback_progress(true);
                }
            }
            ShortcutAction::GlobalPrevTrack | ShortcutAction::PrevTrack => self.step_active_track(-1),
            ShortcutAction::GlobalNextTrack | ShortcutAction::NextTrack => self.step_active_track(1),
            ShortcutAction::NavBack => self.navigate_back(),
            ShortcutAction::NavForward => self.navigate_forward(),
            ShortcutAction::OpenSettings => {
                self.settings_open = !self.settings_open;
                self.open_select = None;
                self.recording_shortcut = None;
            }
            ShortcutAction::GoBookshelf => {
                self.settings_open = false;
                self.navigate_to(NavPage::Bookshelf);
            }
            ShortcutAction::ToggleTheme => {
                let next = if self.appearance == ColorScheme::Dark {
                    ColorScheme::Light
                } else {
                    ColorScheme::Dark
                };
                self.set_appearance(next, tx);
            }
        }
    }

    pub fn step_active_track(&mut self, delta: isize) {
        match self.player.platform {
            Some(Platform::Local) => {
                if let Some(cur) = self.player.track_index {
                    let next = cur as isize + delta;
                    if next >= 0 && (next as usize) < self.local_tracks.len() {
                        self.local_play_track(next as usize);
                    }
                }
            }
            Some(Platform::Lrts) => {
                if let Some(cur) = self.player.track_index {
                    let next = cur as isize + delta;
                    if next >= 0 && (next as usize) < self.lrts_tracks.len() {
                        let idx = next as usize;
                        self.lrts_page = (idx / self.lrts_page_size) + 1;
                        self.lrts_play_track(idx);
                    }
                }
            }
            Some(Platform::Ximalaya) => {
                if let Some(cur) = self.player.track_index {
                    let next = cur as isize + delta;
                    if next >= 0 && (next as usize) < self.xm_tracks.len() {
                        self.xm_play_track(next as usize);
                    }
                }
            }
            Some(Platform::Qidian) => {
                if let Some(cur) = self.player.track_index {
                    let next = cur as isize + delta;
                    if next >= 0 && (next as usize) < self.qd_chapters.len() {
                        self.qd_play_chapter(next as usize);
                    }
                }
            }
            None => {}
        }
    }

    pub fn handle_global_mouse_button(&mut self, btn: PointerButton, tx: &mut Tx) {
        let code = match btn {
            PointerButton::Back => "MouseBack",
            PointerButton::Forward => "MouseForward",
            PointerButton::Middle => "MouseMiddle",
            _ => return,
        };
        if let Some(target) = self.recording_shortcut {
            self.set_shortcut(target, code.to_string());
            return;
        }
        for action in ShortcutAction::LOCAL {
            if self.shortcut_code(action).eq_ignore_ascii_case(code) {
                self.trigger_shortcut_action(action, tx);
                return;
            }
        }
    }

    pub fn handle_global_key(&mut self, ev: &KeyEvent, tx: &mut Tx) -> bool {
        if let Some(target) = self.recording_shortcut {
            if ev.key == Key::Escape {
                self.recording_shortcut = None;
                return true;
            }
            if let Some(code) = key_event_to_shortcut_code(ev) {
                self.set_shortcut(target, code);
                return true;
            }
            return false;
        }
        let Some(code) = key_event_to_shortcut_code(ev) else {
            return false;
        };
        // 避免单字符键干扰输入框打字（除非带修饰键或为浏览器前进/后退专用键）
        let is_plain_text = matches!(ev.key, Key::Text(_)) && !ev.mods.ctrl && !ev.mods.cmd && !ev.mods.alt;
        if is_plain_text {
            return false;
        }
        for action in ShortcutAction::LOCAL {
            if self.shortcut_code(action).eq_ignore_ascii_case(&code) {
                self.trigger_shortcut_action(action, tx);
                return true;
            }
        }
        false
    }

    pub fn set_bookshelf_hovered(&mut self, idx: usize, is_in: bool, tx: &mut Tx) {
        if is_in {
            self.bookshelf_hovered = Some(idx);
            self.bookshelf_hover_t.entry(idx).or_insert(0.0);
            tx.wake_after(Duration::from_millis(16));
        } else if self.bookshelf_hovered == Some(idx) {
            self.bookshelf_hovered = None;
            self.bookshelf_hover_t.entry(idx).or_insert(1.0);
            tx.wake_after(Duration::from_millis(16));
        }
    }

    pub fn bookshelf_pull_progress(&self, idx: usize) -> f32 {
        self.bookshelf_hover_t.get(&idx).copied().unwrap_or(0.0).clamp(0.0, 1.0)
    }

    pub fn is_in_bookshelf(&self, platform: &str, album_id: &str) -> bool {
        !album_id.is_empty()
            && self
                .config
                .bookshelf
                .iter()
                .any(|b| b.platform == platform && b.album_id == album_id)
    }

    pub fn toggle_bookshelf(
        &mut self,
        platform: &str,
        album_id: String,
        title: String,
        subtitle: String,
        cover_url: String,
    ) {
        if album_id.trim().is_empty() {
            self.push_toast_now("请先打开要收藏的专辑");
            return;
        }
        if let Some(pos) = self
            .config
            .bookshelf
            .iter()
            .position(|b| b.platform == platform && b.album_id == album_id)
        {
            let removed = self.config.bookshelf.remove(pos);
            self.worker.save_config_async(self.config.clone());
            self.push_toast_now(format!("已从书架移除：{}", removed.title));
        } else {
            let added_at = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
            let display_title = if title.trim().is_empty() {
                album_id.clone()
            } else {
                title
            };
            self.config.bookshelf.insert(
                0,
                BookshelfItem {
                    platform: platform.to_string(),
                    album_id,
                    title: display_title.clone(),
                    subtitle,
                    added_at,
                    pose: "upright".to_string(),
                    cover_url,
                    cover_local_path: String::new(),
                    spine_url: String::new(),
                    spine_local_path: String::new(),
                    spine_style: "auto".to_string(),
                    custom_width: None,
                    custom_cover_width: None,
                    custom_height: None,
                },
            );
            self.worker.save_config_async(self.config.clone());
            self.ensure_bookshelf_covers();
            self.push_toast_now(format!("已加入书架：{display_title}"));
        }
    }

    pub fn request_remove_from_bookshelf(&mut self, platform: &str, album_id: &str) {
        if let Some(item) = self
            .config
            .bookshelf
            .iter()
            .find(|b| b.platform == platform && b.album_id == album_id)
        {
            self.bookshelf_remove_confirm =
                Some((item.platform.clone(), item.album_id.clone(), item.title.clone()));
        }
    }

    #[allow(dead_code)]
    pub fn remove_from_bookshelf(&mut self, platform: &str, album_id: &str) {
        let delete_local = self.config.bookshelf_settings.delete_local_on_remove;
        self.remove_from_bookshelf_with_option(platform, album_id, delete_local);
    }

    pub fn remove_from_bookshelf_with_option(
        &mut self,
        platform: &str,
        album_id: &str,
        delete_local: bool,
    ) {
        self.bookshelf_remove_confirm = None;
        if let Some(pos) = self
            .config
            .bookshelf
            .iter()
            .position(|b| b.platform == platform && b.album_id == album_id)
        {
            let removed = self.config.bookshelf.remove(pos);
            self.close_bookshelf_context_menu();
            let save_dir = self.config.save_dir.clone();
            self.worker.save_config_async(self.config.clone());
            if delete_local {
                let target_dir = if removed.platform == "local" {
                    std::path::PathBuf::from(&removed.album_id)
                } else {
                    resolve_download_dir(&save_dir, &removed.title)
                };
                let base_dir = resolve_download_dir(&save_dir, "");
                if target_dir != base_dir && target_dir.is_dir() {
                    match std::fs::remove_dir_all(&target_dir) {
                        Ok(_) => {
                            self.push_toast_now(format!(
                                "已从书架移除并删除本地文件：{}",
                                removed.title
                            ));
                            self.worker.scan_local_library(save_dir);
                            return;
                        }
                        Err(e) => {
                            self.push_toast_now(format!(
                                "已从书架移除「{}」，但删除本地文件失败：{e}",
                                removed.title
                            ));
                            return;
                        }
                    }
                }
            }
            self.push_toast_now(format!("已从书架移除：{}", removed.title));
        }
    }

    pub fn open_bookshelf_context_menu(&mut self, idx: usize, x: f32, y: f32) {
        if idx < self.config.bookshelf.len() {
            self.bookshelf_pose_target = Some(idx);
            self.bookshelf_context_menu = Some((idx, x, y));
            self.bookshelf_hover_t.entry(idx).or_insert(0.0);
        }
    }

    pub fn close_bookshelf_context_menu(&mut self) {
        self.bookshelf_context_menu = None;
        self.bookshelf_pose_target = None;
    }

    pub fn set_bookshelf_item_pose(&mut self, idx: usize, pose: &str) {
        if let Some(item) = self.config.bookshelf.get_mut(idx) {
            item.pose = pose.to_string();
            self.worker.save_config_async(self.config.clone());
        }
    }

    pub fn set_all_bookshelf_pose(&mut self, pose: &str) {
        for item in &mut self.config.bookshelf {
            item.pose = pose.to_string();
        }
        self.worker.save_config_async(self.config.clone());
    }

    pub fn open_bookshelf_item(&mut self, idx: usize) {
        self.close_bookshelf_context_menu();
        let Some(item) = self.config.bookshelf.get(idx).cloned() else {
            return;
        };
        match item.platform.as_str() {
            "lrts" => {
                self.navigate_to(NavPage::Lrts);
                self.lrts_tracks.clear();
                self.lrts_current_track = None;
                self.lrts_album_id = item.album_id.clone();
                self.lrts_album_title = item.title.clone();
                self.lrts_loading_album = true;
                self.lrts_status = format!("正在加载书架专辑：{}...", item.title);
                self.worker
                    .load_album_lrts(self.config.clone(), item.album_id, LrtsLoadMode::Cached);
            }
            "ximalaya" => {
                self.navigate_to(NavPage::Ximalaya);
                self.xm_url_input = TextEdit::new(&item.album_id);
                self.xm_do_parse(false);
            }
            "qidian" => {
                self.navigate_to(NavPage::Qidian);
                self.qd_current_adid = item.album_id.clone();
                self.qd_current_title = item.title.clone();
                self.qd_chapters.clear();
                self.qd_current_chapter = None;
                self.qd_loading_book = true;
                self.qd_status = format!("正在加载书架书籍：{}...", item.title);
                self.worker
                    .load_book_qidian(self.config.clone(), item.album_id);
            }
            "local" => {
                let dir = std::path::PathBuf::from(&item.album_id);
                let title = item.title.clone();
                if self.load_local_audiobook_dir(&dir, &title) {
                    self.local_play_track(0);
                    self.playlist_open = true;
                } else {
                    self.push_toast_now(format!("未在目录中找到可播放音频：{}", item.album_id));
                }
            }
            _ => {}
        }
    }

    /// 扫描本地音频文件夹并返回按自然顺序排列的曲目列表。
    fn scan_local_audio_files(dir: &std::path::Path) -> Vec<LocalAudioTrack> {
        let mut items: Vec<LocalAudioTrack> = Vec::new();
        let Ok(entries) = std::fs::read_dir(dir) else {
            return items;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_default();
            if matches!(
                ext.as_str(),
                "mp3" | "m4a" | "m4b" | "aac" | "wav" | "flac" | "ogg" | "opus" | "wma"
            ) {
                let title = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("未命名音轨")
                    .to_string();
                items.push(LocalAudioTrack { title, path });
            }
        }
        // 自然序排序（按数字片段比较，确保 第2集 排在 第10集 之前）
        items.sort_by(|a, b| nat_cmp(&a.title, &b.title));
        items
    }

    pub fn load_local_audiobook_dir(&mut self, dir: &std::path::Path, title: &str) -> bool {
        let tracks = Self::scan_local_audio_files(dir);
        if tracks.is_empty() {
            return false;
        }
        self.local_album_title = title.to_string();
        self.local_album_dir = dir.to_string_lossy().to_string();
        self.local_tracks = tracks;
        self.local_current_track = None;
        true
    }

    /// 从书架点击「导入」导入本地有声书文件夹，自动扫描音频集数与封面并加入书架。
    pub fn import_local_audiobook(&mut self, dir: std::path::PathBuf) {
        let tracks = Self::scan_local_audio_files(&dir);
        if tracks.is_empty() {
            self.push_toast_now("所选文件夹中没有可识别的音频文件（支持 mp3/m4a/m4b/flac/wav/aac/ogg）");
            return;
        }
        let title = dir
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("本地有声书")
            .to_string();
        let album_id = dir.to_string_lossy().to_string();
        let subtitle = format!("本地导入 · {} 集", tracks.len());

        // 自动检测文件夹内常见封面文件
        let cover_local_path = ["cover.jpg", "cover.png", "cover.webp", "folder.jpg", "folder.png"]
            .iter()
            .map(|f| dir.join(f))
            .find(|p| p.is_file())
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();

        if let Some(existing) = self
            .config
            .bookshelf
            .iter_mut()
            .find(|b| b.platform == "local" && b.album_id == album_id)
        {
            existing.title = title.clone();
            existing.subtitle = subtitle.clone();
            if existing.cover_local_path.is_empty() && !cover_local_path.is_empty() {
                existing.cover_local_path = cover_local_path;
            }
        } else {
            self.config.bookshelf.insert(
                0,
                BookshelfItem {
                    platform: "local".into(),
                    album_id: album_id.clone(),
                    title: title.clone(),
                    subtitle: subtitle.clone(),
                    added_at: chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(),
                    pose: "upright".into(),
                    cover_url: String::new(),
                    cover_local_path,
                    spine_url: String::new(),
                    spine_local_path: String::new(),
                    spine_style: "auto".into(),
                    custom_width: None,
                    custom_cover_width: None,
                    custom_height: None,
                },
            );
        }

        self.local_album_title = title.clone();
        self.local_album_dir = album_id;
        self.local_tracks = tracks;
        self.local_current_track = None;
        self.ensure_bookshelf_covers();
        self.worker.save_config_async(self.config.clone());
        self.push_toast_now(format!(
            "已导入本地有声书《{}》（共 {} 集），点击书本即可播放",
            title,
            self.local_tracks.len()
        ));
    }

    pub fn local_play_track(&mut self, idx: usize) {
        let Some(track) = self.local_tracks.get(idx).cloned() else {
            return;
        };
        self.local_current_track = Some(idx);
        let key = format!("local:{}", track.path.to_string_lossy());
        let resume = self.config.playback_positions.get(&key).copied().unwrap_or(0.0);
        self.player.play_file(
            Platform::Local,
            idx,
            key,
            track.title,
            track.path,
            resume,
        );
    }

    #[allow(dead_code)]
    pub fn local_play_relative(&mut self, delta: isize) {
        let cur = self.local_current_track.unwrap_or(0) as isize;
        let next = cur + delta;
        if next >= 0 && (next as usize) < self.local_tracks.len() {
            self.local_play_track(next as usize);
        }
    }

    // ------------------------------------------------------------------ //
    // 懒人听书操作
    // ------------------------------------------------------------------ //
    pub fn lrts_do_search(&mut self, force_refresh: bool) {
        let kw = self.lrts_search_input.text.trim().to_string();
        if kw.is_empty() {
            self.lrts_status = "请输入搜索关键字".into();
            return;
        }
        self.lrts_searching = true;
        self.lrts_status = if force_refresh { "刷新搜索中..." } else { "搜索中..." }.into();
        self.worker.search_lrts(self.config.clone(), kw, force_refresh);
    }

    pub fn lrts_select_book(&mut self, idx: usize) {
        let Some(item) = self.lrts_results.get(idx) else { return };
        self.lrts_selected_result = Some(idx);
        let book_id = item.book_id.clone();
        self.lrts_album_id = book_id.clone();
        self.lrts_album_title = item.title.clone();
        self.lrts_tracks.clear();
        self.lrts_current_track = None;
        self.lrts_loading_album = true;
        self.lrts_status = "正在加载曲目...".into();
        self.worker.load_album_lrts(self.config.clone(), book_id, LrtsLoadMode::Cached);
    }

    pub fn lrts_update_episodes(&mut self) {
        if self.lrts_album_id.is_empty() {
            self.lrts_status = "请先搜索并选择专辑".into();
            return;
        }
        self.lrts_loading_album = true;
        self.lrts_status = "正在基于缓存更新集数...".into();
        self.worker.load_album_lrts(
            self.config.clone(),
            self.lrts_album_id.clone(),
            LrtsLoadMode::UpdateEpisodes,
        );
    }

    pub fn lrts_refetch_all(&mut self) {
        if self.lrts_album_id.is_empty() {
            self.lrts_status = "请先搜索并选择专辑".into();
            return;
        }
        self.lrts_loading_album = true;
        self.lrts_status = "正在全量重新获取全部集数...".into();
        self.worker.load_album_lrts(
            self.config.clone(),
            self.lrts_album_id.clone(),
            LrtsLoadMode::RefetchAll,
        );
    }

    pub fn lrts_total_pages(&self) -> usize {
        (self.lrts_tracks.len().max(1) + self.lrts_page_size - 1) / self.lrts_page_size
    }

    pub fn lrts_page_range(&self) -> std::ops::Range<usize> {
        let start = (self.lrts_page.saturating_sub(1)) * self.lrts_page_size;
        let end = (start + self.lrts_page_size).min(self.lrts_tracks.len());
        start..end
    }

    pub fn lrts_is_page_all_checked(&self) -> bool {
        let r = self.lrts_page_range();
        if r.is_empty() {
            return false;
        }
        self.lrts_tracks[r].iter().all(|t| t.checked)
    }

    pub fn lrts_toggle_page_checked(&mut self) {
        let target = !self.lrts_is_page_all_checked();
        let r = self.lrts_page_range();
        for t in &mut self.lrts_tracks[r] {
            t.checked = target;
        }
    }

    pub fn lrts_play_track(&mut self, idx: usize) {
        let Some(t) = self.lrts_tracks.get(idx) else {
            self.lrts_status = "请先选择曲目".into();
            return;
        };
        self.lrts_current_track = Some(idx);
        self.lrts_status = format!("获取播放地址：{}...", t.title);
        self.worker.get_play_url_lrts(
            self.config.clone(),
            t.track_id.clone(),
            t.res_id.clone(),
            t.section,
            self.lrts_album_id.clone(),
            t.title.clone(),
            self.lrts_quality,
            idx,
        );
    }

    pub fn lrts_play_relative(&mut self, delta: isize) {
        let cur = self.lrts_current_track.unwrap_or(0) as isize;
        let next = cur + delta;
        if next >= 0 && (next as usize) < self.lrts_tracks.len() {
            self.lrts_play_track(next as usize);
        }
    }

    pub fn lrts_download_selected(&mut self) {
        let sections: Vec<LrtsSectionReq> = self
            .lrts_tracks
            .iter()
            .filter(|t| t.checked)
            .map(|t| LrtsSectionReq {
                section: t.section,
                res_id: t.res_id.clone(),
                track_id: t.track_id.clone(),
                name: t.title.clone(),
                duration_sec: t.duration_sec,
            })
            .collect();
        if sections.is_empty() {
            self.lrts_status = "请先勾选要下载的曲目".into();
            return;
        }
        self.lrts_status = format!("准备下载选中曲目 {} 集...", sections.len());
        self.worker.download_batch_lrts(
            self.config.clone(),
            self.lrts_album_id.clone(),
            self.lrts_album_title.clone(),
            sections,
            self.lrts_quality,
        );
    }

    pub fn lrts_open_download_all_dialog(&mut self) {
        if self.lrts_tracks.is_empty() {
            self.lrts_status = "请先搜索并加载专辑".into();
            return;
        }
        self.lrts_download_all_quality = self.lrts_quality.clamp(1, 3);
        self.lrts_download_all_open = true;
    }

    pub fn lrts_download_all(&mut self) {
        if self.lrts_tracks.is_empty() && self.lrts_album_id.is_empty() {
            self.lrts_status = "请先搜索并加载专辑".into();
            return;
        }
        if !self.lrts_album_id.is_empty() {
            // 先自动增量拉取该专辑全部剩余集数，完成后在 LrtsAlbumLoaded 中直接启动全集下载
            self.lrts_pending_download_all = Some(self.lrts_quality);
            self.lrts_loading_album = true;
            self.lrts_status = "正在拉取该专辑全部剩余集数，完成后自动启动全集下载...".into();
            self.worker.load_album_lrts(
                self.config.clone(),
                self.lrts_album_id.clone(),
                LrtsLoadMode::UpdateEpisodes,
            );
            return;
        }
        self.lrts_start_download_all_loaded(self.lrts_quality);
    }

    fn lrts_start_download_all_loaded(&mut self, quality: i32) {
        if self.lrts_tracks.is_empty() {
            self.lrts_status = "请先搜索并加载专辑".into();
            return;
        }
        let sections: Vec<LrtsSectionReq> = self
            .lrts_tracks
            .iter()
            .map(|t| LrtsSectionReq {
                section: t.section,
                res_id: t.res_id.clone(),
                track_id: t.track_id.clone(),
                name: t.title.clone(),
                duration_sec: t.duration_sec,
            })
            .collect();
        self.lrts_status = format!("已拉取全集共 {} 集，开始全部下载...", sections.len());
        self.worker.download_batch_lrts(
            self.config.clone(),
            self.lrts_album_id.clone(),
            self.lrts_album_title.clone(),
            sections,
            quality,
        );
    }

    pub fn lrts_download_range(&mut self) {
        let Ok(start) = self.lrts_range_start.text.trim().parse::<i64>() else {
            self.lrts_status = "请输入有效的起始集和结束集".into();
            return;
        };
        let Ok(end) = self.lrts_range_end.text.trim().parse::<i64>() else {
            self.lrts_status = "请输入有效的起始集和结束集".into();
            return;
        };
        if start > end {
            self.lrts_status = "起始集不能大于结束集".into();
            return;
        }
        let sections: Vec<LrtsSectionReq> = self
            .lrts_tracks
            .iter()
            .filter(|t| t.section >= start && t.section <= end)
            .map(|t| LrtsSectionReq {
                section: t.section,
                res_id: t.res_id.clone(),
                track_id: t.track_id.clone(),
                name: t.title.clone(),
                duration_sec: t.duration_sec,
            })
            .collect();
        if sections.is_empty() {
            self.lrts_status = "指定范围内没有章节".into();
            return;
        }
        self.lrts_status = format!("准备分区下载 {} 集（{} - {}）...", sections.len(), start, end);
        self.worker.download_batch_lrts(
            self.config.clone(),
            self.lrts_album_id.clone(),
            self.lrts_album_title.clone(),
            sections,
            self.lrts_quality,
        );
    }

    pub fn lrts_apply_login(&mut self) {
        match self.lrts_login_mode {
            LrtsLoginMode::App => {
                let raw = self.lrts_auth_edit.text.trim().to_string();
                if raw.is_empty() {
                    self.lrts_status = "请输入 App 认证 JSON".into();
                    return;
                }
                match serde_json::from_str::<Value>(&raw) {
                    Ok(Value::Object(map)) => {
                        if !map.get("token").and_then(Value::as_str).map(|s| !s.is_empty()).unwrap_or(false) {
                            self.lrts_status = "App 认证参数缺少 token".into();
                            return;
                        }
                        if let Ok(pretty) = serde_json::to_string_pretty(&map) {
                            self.lrts_auth_edit = TextEdit::new(&pretty);
                        }
                        self.config.lrts_auth = map.clone();
                        self.config.lrts_mode = "app".into();
                        let cfg = self.config.clone();
                        std::thread::spawn(move || {
                            write_lrts_auth_file(&map);
                            settings::save_config(&cfg);
                        });
                        self.lrts_status = "App 端签名参数已应用并保存".into();
                        self.lrts_login_open = false;
                    }
                    Ok(_) => self.lrts_status = "认证 JSON 必须为对象格式".into(),
                    Err(e) => self.lrts_status = format!("认证 JSON 解析失败：{e}"),
                }
            }
            LrtsLoginMode::Wechat => {
                let raw = self.lrts_wechat_cookie_edit.text.trim();
                if raw.is_empty() {
                    self.lrts_status = "请输入微信小程序 Cookie".into();
                    return;
                }
                let normalized = normalize_cookie(raw);
                self.config.lrts_cookie = normalized;
                self.config.lrts_mode = "wechat".into();
                self.worker.save_config_async(self.config.clone());
                self.lrts_status = "微信小程序 Cookie 已应用并保存".into();
                self.lrts_login_open = false;
            }
        }
    }

    pub fn open_download_dir(&self, album_title: &str, tx: &mut Tx) {
        let dir = resolve_download_dir(&self.config.save_dir, album_title);
        let dir_clone = dir.clone();
        std::thread::spawn(move || ensure_dir(&dir_clone));
        let _ = tx.open_path(&dir);
    }

    pub fn open_cache_dir(&self, tx: &mut Tx) {
        let dir = settings::tmp_play_dir_with_custom(&self.config.cache_dir);
        let dir_clone = dir.clone();
        std::thread::spawn(move || ensure_dir(&dir_clone));
        let _ = tx.open_path(&dir);
    }

    pub fn clear_cache_dir(&mut self) {
        let dir = settings::tmp_play_dir_with_custom(&self.config.cache_dir);
        let mut removed = 0usize;
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for entry in rd.flatten() {
                let p = entry.path();
                if p.is_file() && std::fs::remove_file(&p).is_ok() {
                    removed += 1;
                }
            }
        }
        self.settings_status = format!("已清理临时缓存目录中的 {removed} 个文件");
        self.push_toast_now(self.settings_status.clone());
    }

    pub fn toggle_download_album_collapsed(&mut self, album_key: &str) {
        if !self.collapsed_download_albums.remove(album_key) {
            self.collapsed_download_albums.insert(album_key.to_string());
        }
    }

    pub fn set_all_download_albums_collapsed(&mut self, collapsed: bool) {
        if collapsed {
            let keys: Vec<String> = self
                .download_tasks
                .iter()
                .map(|t| t.album_key.clone())
                .collect();
            for k in keys {
                self.collapsed_download_albums.insert(k);
            }
        } else {
            self.collapsed_download_albums.clear();
        }
    }

    pub fn toggle_album_download_pause(&mut self, album_key: &str) {
        let Some(paused) = self.worker.toggle_album_download_pause(album_key) else {
            self.push_toast_now("该专辑下载已结束");
            return;
        };
        for t in &mut self.download_tasks {
            if t.album_key == album_key {
                if paused && t.status == "下载中" {
                    t.status = "已暂停".into();
                } else if !paused && t.status == "已暂停" {
                    t.status = "下载中".into();
                }
            }
        }
        self.push_toast_now(if paused {
            "已暂停该专辑下载（当前集完成后生效，点击「继续」可恢复）"
        } else {
            "已继续该专辑下载"
        });
    }

    pub fn persist_download_history(&self) {
        self.worker
            .save_download_history_async(self.download_tasks.clone());
    }

    pub fn stop_album_download(&mut self, album_key: &str) {
        self.worker.stop_album_download(album_key);
        for t in &mut self.download_tasks {
            if t.album_key == album_key && (t.status == "下载中" || t.status == "已暂停" || t.status.starts_with("重试")) {
                t.status = "已停止".into();
            }
        }
        self.persist_download_history();
        self.push_toast_now("已停止该专辑下载任务");
    }

    pub fn toggle_download_sort(&mut self, key: DownloadSortKey) {
        if self.download_sort_key == key {
            self.download_sort_asc = !self.download_sort_asc;
        } else {
            self.download_sort_key = key;
            self.download_sort_asc = true;
        }
    }

    pub fn retry_download_task(&mut self, task_key: &str) {
        let Some(rec) = self
            .download_tasks
            .iter()
            .find(|t| t.key == task_key)
            .cloned()
        else {
            return;
        };
        self.dispatch_retry_tasks(vec![rec]);
    }

    pub fn retry_album_failed_downloads(&mut self, album_key: &str) {
        let tasks: Vec<DownloadTaskRecord> = self
            .download_tasks
            .iter()
            .filter(|t| t.album_key == album_key && (t.status == "失败" || t.status == "已停止"))
            .cloned()
            .collect();
        self.dispatch_retry_tasks(tasks);
    }

    pub fn retry_all_failed_downloads(&mut self) {
        let tasks: Vec<DownloadTaskRecord> = self
            .download_tasks
            .iter()
            .filter(|t| t.status == "失败" || t.status == "已停止")
            .cloned()
            .collect();
        self.dispatch_retry_tasks(tasks);
    }

    fn dispatch_retry_tasks(&mut self, tasks: Vec<DownloadTaskRecord>) {
        if tasks.is_empty() {
            self.push_toast_now("没有可重试的失败任务");
            return;
        }
        let total = tasks.len();
        let retry_keys: HashSet<String> = tasks.iter().map(|t| t.key.clone()).collect();
        for t in &mut self.download_tasks {
            if retry_keys.contains(&t.key) {
                t.status = "重试中".into();
                t.error_msg.clear();
            }
        }

        // 按专辑分组重新派发，使用当前最新配置与凭据
        let mut by_album: HashMap<String, Vec<DownloadTaskRecord>> = HashMap::new();
        for t in tasks {
            by_album.entry(t.album_key.clone()).or_default().push(t);
        }

        let cfg = self.config.clone();
        for (_akey, mut group) in by_album {
            group.sort_by_key(|t| t.section);
            let Some(first) = group.first() else { continue };
            match first.platform {
                Platform::Ximalaya => {
                    let album_title = first.album_title.clone();
                    let quality = first.quality.clamp(1, 4);
                    let items: Vec<(usize, String, String, u64)> = group
                        .into_iter()
                        .filter(|t| !t.track_id.is_empty())
                        .map(|t| (t.section.max(1) as usize, t.track_id, t.track_title, t.duration_sec))
                        .collect();
                    if !items.is_empty() {
                        self.worker
                            .download_ximalaya_tracks(cfg.clone(), album_title, items, quality);
                    }
                }
                Platform::Lrts => {
                    let album_id = first.album_id.clone();
                    let album_title = first.album_title.clone();
                    let quality = first.quality.clamp(1, 3);
                    let sections: Vec<LrtsSectionReq> = group
                        .into_iter()
                        .map(|t| LrtsSectionReq {
                            section: t.section,
                            res_id: t.res_id,
                            track_id: t.track_id,
                            name: t.track_title,
                            duration_sec: t.duration_sec,
                        })
                        .collect();
                    if !sections.is_empty() {
                        self.worker.download_batch_lrts(
                            cfg.clone(),
                            album_id,
                            album_title,
                            sections,
                            quality,
                        );
                    }
                }
                _ => {}
            }
        }
        self.push_toast_now(format!("已重新开始下载 {total} 个失败任务"));
    }

    // ------------------------------------------------------------------ //
    // 喜马拉雅操作（支持免登录搜索 + 账号登录搜索 + 专辑网址/ID 直解析）
    // ------------------------------------------------------------------ //
    pub fn xm_do_guest_search(&mut self) {
        let input = self.xm_url_input.text.trim().to_string();
        if input.is_empty() {
            self.xm_status = "请输入要免登录搜索的喜马拉雅关键词".into();
            return;
        }
        self.xm_searching = true;
        self.xm_last_search_guest = true;
        self.xm_status = "正在免登录搜索喜马拉雅专辑...".into();
        self.worker
            .search_ximalaya(self.config.clone(), input, false, true);
    }

    pub fn xm_do_parse(&mut self, force_refresh: bool) {
        let input = self.xm_url_input.text.trim().to_string();
        if input.is_empty() {
            self.xm_status = "请输入搜索关键词，或粘贴喜马拉雅专辑网址 / ID".into();
            return;
        }
        if XimalayaClient::extract_album_id(&input).is_ok() {
            self.xm_loading = true;
            self.xm_status = if force_refresh { "全量重新获取中..." } else { "分析中..." }.into();
            self.worker.parse_ximalaya_album(
                self.config.clone(),
                input,
                if force_refresh {
                    XimalayaLoadMode::RefetchAll
                } else {
                    XimalayaLoadMode::Cached
                },
            );
        } else {
            let has_cookie = !self.config.ximalaya_cookie.trim().is_empty();
            self.xm_searching = true;
            self.xm_last_search_guest = !has_cookie;
            self.xm_status = match (has_cookie, force_refresh) {
                (true, true) => "正在使用登录态重新搜索喜马拉雅专辑...",
                (true, false) => "正在使用登录态搜索喜马拉雅专辑...",
                (false, true) => "正在重新搜索喜马拉雅专辑（未登录）...",
                (false, false) => "正在搜索喜马拉雅专辑（未登录）...",
            }
            .into();
            self.worker
                .search_ximalaya(self.config.clone(), input, force_refresh, false);
        }
    }

    pub fn xm_open_login(&mut self) {
        self.xm_login_open = true;
        self.xm_login_tab = XimalayaLoginTab::ClientCapture;
        self.xm_qr_cancel.store(true, Ordering::Relaxed);
        self.xm_qr_loading = false;
    }

    pub fn xm_switch_login_tab(&mut self, tab: XimalayaLoginTab) {
        if self.xm_login_tab == tab {
            return;
        }
        self.xm_login_tab = tab;
        self.xm_qr_cancel.store(true, Ordering::Relaxed);
        match tab {
            XimalayaLoginTab::PcQr => self.xm_refresh_qr(),
            XimalayaLoginTab::ClientCapture => {
                self.xm_qr_loading = false;
                self.xm_qr_status.clear();
            }
        }
    }

    pub fn xm_close_login(&mut self) {
        self.xm_login_open = false;
        self.xm_qr_cancel.store(true, Ordering::Relaxed);
    }

    pub fn xm_refresh_qr(&mut self) {
        self.xm_qr_cancel.store(true, Ordering::Relaxed);
        self.xm_qr_image = None;
        self.xm_qr_id.clear();
        self.xm_qr_loading = true;
        self.xm_qr_status = "正在生成喜马拉雅 PC 客户端扫码二维码...".into();
        self.worker.ximalaya_qr_generate(true);
    }

    #[allow(dead_code)]
    pub fn xm_refresh_wechat_qr(&mut self) {
        self.xm_qr_cancel.store(true, Ordering::Relaxed);
        self.xm_qr_image = None;
        self.xm_qr_id.clear();
        self.xm_qr_loading = true;
        self.xm_qr_status = "正在生成微信官方授权登录二维码...".into();
        self.worker.ximalaya_wechat_qr_generate();
    }

    #[allow(dead_code)]
    pub fn xm_open_thirdparty_browser(&mut self, provider: XimalayaThirdParty) {
        self.xm_qr_status = format!("正在获取喜马拉雅 {} 官方授权页...", provider.label());
        self.worker.ximalaya_fetch_thirdparty_url(provider);
    }

    pub fn xm_apply_capture_or_cookie(&mut self, raw: &str, pc_client: bool) {
        let (clean_cookie, auth) = parse_ximalaya_capture(raw);
        if clean_cookie.is_empty() {
            self.xm_status = "未识别到有效喜马拉雅 Cookie（请粘贴包含 1&_token=... 的内容或抓包请求）".into();
            self.push_toast_now(self.xm_status.clone());
            return;
        }
        self.config.ximalaya_cookie = clean_cookie.clone();
        self.config.ximalaya_mode = if pc_client || clean_cookie.contains("1&_device=win32&") {
            "pc_client".into()
        } else {
            "web".into()
        };
        if !auth.is_empty() {
            self.config.ximalaya_auth = auth.clone();
            write_ximalaya_auth_file(&auth);
        }
        self.xm_cookie_edit = TextEdit::new(&clean_cookie);
        self.xm_capture_edit = TextEdit::new("");
        self.worker.save_config_async(self.config.clone());
        self.worker.ximalaya_verify_login(self.config.clone());
        self.xm_status = if self.config.ximalaya_mode == "pc_client" {
            "喜马拉雅 PC 客户端登录凭证已保存，正在校验昵称...".into()
        } else {
            "喜马拉雅 Cookie 已保存，正在校验昵称...".into()
        };
        self.push_toast_now(self.xm_status.clone());
        self.xm_close_login();
    }

    pub fn xm_select_album(&mut self, idx: usize) {
        let Some(item) = self.xm_results.get(idx).cloned() else {
            return;
        };
        self.xm_selected_result = Some(idx);
        self.xm_album_id = item.album_id.clone();
        self.xm_album_title = item.title;
        self.xm_album_cover = item.cover;
        self.xm_album_intro = item.intro;
        self.xm_tracks.clear();
        self.xm_page = 1;
        self.xm_current_track = None;
        self.xm_loading = true;
        self.xm_status = format!("正在加载专辑：{}...", self.xm_album_title);
        self.worker
            .parse_ximalaya_album(self.config.clone(), item.album_id, XimalayaLoadMode::Cached);
    }

    pub fn xm_update_episodes(&mut self) {
        if self.xm_album_id.is_empty() {
            self.xm_status = "请先搜索并选择专辑".into();
            return;
        }
        self.xm_loading = true;
        self.xm_status = "正在基于缓存更新集数...".into();
        self.worker.parse_ximalaya_album(
            self.config.clone(),
            self.xm_album_id.clone(),
            XimalayaLoadMode::UpdateEpisodes,
        );
    }

    pub fn xm_refetch_album(&mut self) {
        if self.xm_album_id.is_empty() {
            self.xm_status = "请先搜索并选择专辑".into();
            return;
        }
        self.xm_loading = true;
        self.xm_status = "正在全量重新获取全部节目...".into();
        self.worker.parse_ximalaya_album(
            self.config.clone(),
            self.xm_album_id.clone(),
            XimalayaLoadMode::RefetchAll,
        );
    }

    pub fn xm_total_pages(&self) -> usize {
        (self.xm_tracks.len().max(1) + self.xm_page_size - 1) / self.xm_page_size
    }

    pub fn xm_page_range(&self) -> std::ops::Range<usize> {
        let start = (self.xm_page.saturating_sub(1)) * self.xm_page_size;
        let end = (start + self.xm_page_size).min(self.xm_tracks.len());
        start..end
    }

    pub fn xm_is_page_all_checked(&self) -> bool {
        let r = self.xm_page_range();
        if r.is_empty() {
            return false;
        }
        let sorted = self.xm_sorted_indices();
        sorted[r].iter().all(|&idx| self.xm_tracks[idx].checked)
    }

    pub fn xm_toggle_page_checked(&mut self) {
        let target = !self.xm_is_page_all_checked();
        let r = self.xm_page_range();
        let sorted = self.xm_sorted_indices();
        for &idx in &sorted[r] {
            if let Some(t) = self.xm_tracks.get_mut(idx) {
                t.checked = target;
            }
        }
    }

    pub fn xm_download_range(&mut self) {
        let Ok(start) = self.xm_range_start.text.trim().parse::<usize>() else {
            self.xm_status = "请输入有效的起始集和结束集".into();
            return;
        };
        let Ok(end) = self.xm_range_end.text.trim().parse::<usize>() else {
            self.xm_status = "请输入有效的起始集和结束集".into();
            return;
        };
        if start == 0 || start > end {
            self.xm_status = "起始集须大于 0 且不能大于结束集".into();
            return;
        }
        let selected: Vec<(usize, String, String, u64)> = self
            .xm_tracks
            .iter()
            .enumerate()
            .filter(|(i, _)| {
                let ep = i + 1;
                ep >= start && ep <= end
            })
            .map(|(i, t)| (i + 1, t.id.clone(), t.title.clone(), t.duration_sec))
            .collect();
        if selected.is_empty() {
            self.xm_status = "指定范围内没有节目".into();
            return;
        }
        let title = if self.xm_album_title.is_empty() {
            self.xm_album_id.clone()
        } else {
            self.xm_album_title.clone()
        };
        self.xm_status = format!("准备分区下载 {} 集（{} - {}）...", selected.len(), start, end);
        self.worker
            .download_ximalaya_tracks(self.config.clone(), title, selected, self.xm_quality);
    }

    pub fn xm_open_download_all_dialog(&mut self) {
        if self.xm_tracks.is_empty() {
            self.xm_status = "当前没有可下载的节目".into();
            return;
        }
        self.xm_download_all_quality = self.xm_quality.clamp(1, 4);
        self.xm_download_all_open = true;
    }

    pub fn xm_download_all(&mut self) {
        if self.xm_tracks.is_empty() && self.xm_album_id.is_empty() {
            self.xm_status = "当前没有可下载的节目".into();
            return;
        }
        if !self.xm_album_id.is_empty() {
            // 先自动增量拉取该专辑全部剩余集数，完成后在 XimalayaAlbumLoaded 中直接启动全集下载
            self.xm_pending_download_all = Some(self.xm_quality);
            self.xm_loading = true;
            self.xm_status = "正在拉取该专辑全部剩余集数，完成后自动启动全集下载...".into();
            self.worker.parse_ximalaya_album(
                self.config.clone(),
                self.xm_album_id.clone(),
                XimalayaLoadMode::UpdateEpisodes,
            );
            return;
        }
        self.xm_start_download_all_loaded(self.xm_quality);
    }

    fn xm_start_download_all_loaded(&mut self, quality: i32) {
        if self.xm_tracks.is_empty() {
            self.xm_status = "当前没有可下载的节目".into();
            return;
        }
        let selected: Vec<(usize, String, String, u64)> = self
            .xm_tracks
            .iter()
            .enumerate()
            .map(|(i, t)| (i + 1, t.id.clone(), t.title.clone(), t.duration_sec))
            .collect();
        let title = if self.xm_album_title.is_empty() {
            self.xm_album_id.clone()
        } else {
            self.xm_album_title.clone()
        };
        self.xm_status = format!("已拉取全集共 {} 集，开始全部下载...", selected.len());
        self.worker
            .download_ximalaya_tracks(self.config.clone(), title, selected, quality);
    }

    pub fn xm_play_track(&mut self, idx: usize) {
        let Some(t) = self.xm_tracks.get(idx) else { return };
        self.xm_current_track = Some(idx);
        self.xm_status = format!("获取播放地址：{}...", t.title);
        self.worker.get_play_url_ximalaya(
            self.config.clone(),
            t.id.clone(),
            t.title.clone(),
            self.xm_quality,
            idx,
        );
    }

    pub fn xm_play_relative(&mut self, delta: isize) {
        let cur = self.xm_current_track.unwrap_or(0) as isize;
        let next = cur + delta;
        if next >= 0 && (next as usize) < self.xm_tracks.len() {
            self.xm_play_track(next as usize);
        }
    }

    pub fn xm_download_selected(&mut self) {
        let selected: Vec<(usize, String, String, u64)> = self
            .xm_tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| t.checked)
            .map(|(i, t)| (i + 1, t.id.clone(), t.title.clone(), t.duration_sec))
            .collect();
        if selected.is_empty() {
            self.xm_status = "请先勾选要下载的喜马拉雅曲目".into();
            return;
        }
        let title = if self.xm_album_title.is_empty() {
            self.xm_album_id.clone()
        } else {
            self.xm_album_title.clone()
        };
        self.xm_status = format!("准备下载选中 {} 集...", selected.len());
        self.worker.download_ximalaya_tracks(self.config.clone(), title, selected, self.xm_quality);
    }

    // ------------------------------------------------------------------ //
    // 起点操作
    // ------------------------------------------------------------------ //
    pub fn qd_do_search(&mut self, force_refresh: bool) {
        let kw = self.qd_search_input.text.trim().to_string();
        if kw.is_empty() {
            self.qd_status = "请输入搜索关键字".into();
            return;
        }
        self.qd_searching = true;
        self.qd_status = if force_refresh { "刷新搜索中..." } else { "搜索中..." }.into();
        self.worker.search_qidian(self.config.clone(), kw, force_refresh);
    }

    pub fn qd_select_book(&mut self, idx: usize) {
        let Some(book) = self.qd_books.get(idx) else { return };
        self.qd_selected_book = Some(idx);
        let adid = book.adid.clone();
        self.qd_page = 1;
        self.qd_loading_book = true;
        self.qd_status = "正在加载节目列表...".into();
        self.worker.load_book_qidian(self.config.clone(), adid);
    }

    pub fn qd_refetch_book(&mut self) {
        if self.qd_current_adid.is_empty() {
            self.qd_status = "请先搜索并选择专辑".into();
            return;
        }
        self.qd_loading_book = true;
        self.qd_status = "正在重新获取节目列表...".into();
        self.worker
            .load_book_qidian(self.config.clone(), self.qd_current_adid.clone());
    }

    pub fn qd_total_pages(&self) -> usize {
        (self.qd_chapters.len().max(1) + self.qd_page_size - 1) / self.qd_page_size
    }

    pub fn qd_page_range(&self) -> std::ops::Range<usize> {
        let start = (self.qd_page.saturating_sub(1)) * self.qd_page_size;
        let end = (start + self.qd_page_size).min(self.qd_chapters.len());
        start..end
    }

    pub fn qd_is_page_all_checked(&self) -> bool {
        let r = self.qd_page_range();
        if r.is_empty() {
            return false;
        }
        let sorted = self.qd_sorted_indices();
        sorted[r].iter().all(|&idx| self.qd_chapters[idx].checked)
    }

    pub fn qd_toggle_page_checked(&mut self) {
        let target = !self.qd_is_page_all_checked();
        let r = self.qd_page_range();
        let sorted = self.qd_sorted_indices();
        for &idx in &sorted[r] {
            if let Some(ch) = self.qd_chapters.get_mut(idx) {
                ch.checked = target;
            }
        }
    }

    pub fn is_page_all_checked(&self, platform: Platform) -> bool {
        match platform {
            Platform::Lrts => self.lrts_is_page_all_checked(),
            Platform::Ximalaya => self.xm_is_page_all_checked(),
            Platform::Qidian => self.qd_is_page_all_checked(),
            Platform::Local => false,
        }
    }

    pub fn toggle_page_all_checked(&mut self, platform: Platform) {
        match platform {
            Platform::Lrts => self.lrts_toggle_page_checked(),
            Platform::Ximalaya => self.xm_toggle_page_checked(),
            Platform::Qidian => self.qd_toggle_page_checked(),
            Platform::Local => {}
        }
    }

    pub fn qd_play_chapter(&mut self, idx: usize) {
        let Some(ch) = self.qd_chapters.get(idx) else { return };
        self.qd_current_chapter = Some(idx);
        self.qd_status = format!("获取播放地址：{}...", ch.title);
        self.worker.get_play_url_qidian(
            self.config.clone(),
            ch.adid.clone(),
            ch.acid.clone(),
            ch.title.clone(),
            idx,
        );
    }

    pub fn qd_play_relative(&mut self, delta: isize) {
        let cur = self.qd_current_chapter.unwrap_or(0) as isize;
        let next = cur + delta;
        if next >= 0 && (next as usize) < self.qd_chapters.len() {
            self.qd_play_chapter(next as usize);
        }
    }

    pub fn qd_apply_cookie(&mut self) {
        if self.qd_login_mode == QidianLoginMode::App {
            let raw = self.qd_auth_edit.text.trim().to_string();
            if raw.is_empty() {
                self.qd_login_status = "请输入起点 App 认证 JSON（或点击右侧「智能解析」）".into();
                return;
            }
            match serde_json::from_str::<Value>(&raw) {
                Ok(Value::Object(map)) => {
                    if map.is_empty() {
                        self.qd_login_status = "起点 App 认证 JSON 不能为空".into();
                        return;
                    }
                    if let Ok(pretty) = serde_json::to_string_pretty(&map) {
                        self.qd_auth_edit = TextEdit::new(&pretty);
                    }
                    self.config.qidian_auth = map.clone();
                    self.config.qidian_mode = "app".into();
                    write_qidian_auth_file(&map);
                    self.worker.save_config_async(self.config.clone());
                    self.qd_login_status = "起点 App 认证参数已应用并保存".into();
                    self.qd_status = self.qd_login_status.clone();
                    self.push_toast_now(self.qd_login_status.clone());
                    self.qd_login_open = false;
                }
                Ok(_) => self.qd_login_status = "起点 App 认证 JSON 必须为对象格式".into(),
                Err(e) => self.qd_login_status = format!("起点 App 认证 JSON 解析失败：{e}"),
            }
            return;
        }
        let raw = self.qd_cookie_edit.text.trim();
        if raw.is_empty() {
            self.qd_login_status = "请输入起点 Cookie".into();
            return;
        }
        let normalized = normalize_cookie(raw);
        self.config.qidian_cookie = normalized;
        self.config.qidian_mode = "web".into();
        self.worker.save_config_async(self.config.clone());
        self.qd_login_status = "起点 Cookie 已应用并保存".into();
        self.qd_status = self.qd_login_status.clone();
        self.qd_login_open = false;
    }

    // ------------------------------------------------------------------ //
    // 平台登录配置（使用说明入口：智能解析 + 手动键值对替换目标 JSON）
    // ------------------------------------------------------------------ //
    pub fn open_login_config(&mut self, platform: Option<LoginConfigPlatform>) {
        self.login_cfg_platform =
            platform.unwrap_or_else(|| LoginConfigPlatform::from_guide_doc(self.guide_doc));
        self.login_cfg_smart_input = TextEdit::new("");
        self.login_cfg_status.clear();
        self.reload_login_config_fields();
        self.settings_open = false;
        self.login_cfg_open = false;
        self.navigate_to(NavPage::LoginConfig);
    }

    pub fn switch_login_config_platform(&mut self, platform: LoginConfigPlatform) {
        if self.login_cfg_platform == platform && !self.login_cfg_fields.is_empty() {
            return;
        }
        self.login_cfg_platform = platform;
        self.login_cfg_status.clear();
        self.reload_login_config_fields();
    }

    pub fn reload_login_config_fields(&mut self) {
        let platform = self.login_cfg_platform;
        if platform == LoginConfigPlatform::LrtsApp {
            if let Some(file_auth) = settings::read_lrts_auth_file() {
                if !file_auth.is_empty() {
                    self.config.lrts_auth = file_auth;
                }
            }
        } else if platform == LoginConfigPlatform::XimalayaClient {
            if let Some(xm_auth) = settings::read_ximalaya_auth_file() {
                if !xm_auth.is_empty() {
                    self.config.ximalaya_auth = xm_auth;
                }
            }
        } else if platform == LoginConfigPlatform::QidianApp {
            if let Some(qd_auth) = settings::read_qidian_auth_file() {
                if !qd_auth.is_empty() {
                    self.config.qidian_auth = qd_auth;
                }
            }
        }
        let mut fields = Vec::with_capacity(platform.fields().len());
        for spec in platform.fields() {
            let val = match platform {
                LoginConfigPlatform::LrtsApp => self
                    .config
                    .lrts_auth
                    .get(spec.key)
                    .map(|v| match v {
                        Value::String(s) => s.clone(),
                        Value::Number(n) => n.to_string(),
                        Value::Bool(b) => b.to_string(),
                        _ => String::new(),
                    })
                    .unwrap_or_default(),
                LoginConfigPlatform::LrtsWechat => match spec.key {
                    "lrts_cookie" => self.config.lrts_cookie.clone(),
                    "lrts_mode" => self.config.lrts_mode.clone(),
                    _ => String::new(),
                },
                LoginConfigPlatform::Ximalaya => match spec.key {
                    "ximalaya_cookie" => self.config.ximalaya_cookie.clone(),
                    _ => String::new(),
                },
                LoginConfigPlatform::XimalayaClient => self
                    .config
                    .ximalaya_auth
                    .get(spec.key)
                    .map(|v| match v {
                        Value::String(s) => s.clone(),
                        Value::Number(n) => n.to_string(),
                        Value::Bool(b) => b.to_string(),
                        _ => String::new(),
                    })
                    .unwrap_or_default(),
                LoginConfigPlatform::Qidian => match spec.key {
                    "qidian_cookie" => self.config.qidian_cookie.clone(),
                    _ => String::new(),
                },
                LoginConfigPlatform::QidianApp => self
                    .config
                    .qidian_auth
                    .get(spec.key)
                    .map(|v| match v {
                        Value::String(s) => s.clone(),
                        Value::Number(n) => n.to_string(),
                        Value::Bool(b) => b.to_string(),
                        _ => String::new(),
                    })
                    .unwrap_or_default(),
            };
            fields.push(TextEdit::new(&val));
        }
        self.login_cfg_fields = fields;
    }

    pub fn run_login_config_smart_parse(&mut self) {
        let raw = self.login_cfg_smart_input.text.clone();
        if raw.trim().is_empty() {
            self.login_cfg_status = "请先在上方文本框粘贴抓包 JSON / cURL / 请求头 / Cookie".into();
            self.push_toast_now(self.login_cfg_status.clone());
            return;
        }
        let platform = self.login_cfg_platform;
        if self.login_cfg_fields.len() != platform.fields().len() {
            self.reload_login_config_fields();
        }
        let parsed = smart_parse_login_input(platform, &raw);
        let mut matched = 0usize;
        for (idx, spec) in platform.fields().iter().enumerate() {
            if let Some(val) = parsed.get(spec.key) {
                if let Some(slot) = self.login_cfg_fields.get_mut(idx) {
                    *slot = TextEdit::new(val);
                    matched += 1;
                }
            }
        }
        if matched > 0 {
            self.login_cfg_status = format!("智能解析成功：已自动填充 {matched} 个字段，核对后点击保存即可替换目标 JSON");
        } else {
            self.login_cfg_status = "未能识别到当前平台的有效字段，请检查所选平台或粘贴完整请求头/JSON".into();
        }
        self.push_toast_now(self.login_cfg_status.clone());
    }

    pub fn save_login_config(&mut self) {
        let platform = self.login_cfg_platform;
        let specs = platform.fields();
        match platform {
            LoginConfigPlatform::LrtsApp => {
                let mut map = self.config.lrts_auth.clone();
                let mut updated = 0usize;
                for (idx, spec) in specs.iter().enumerate() {
                    let val = self
                        .login_cfg_fields
                        .get(idx)
                        .map(|e| e.text.trim().to_string())
                        .unwrap_or_default();
                    if val.is_empty() {
                        map.remove(spec.key);
                    } else {
                        map.insert(spec.key.to_string(), Value::String(val));
                        updated += 1;
                    }
                }
                if !map
                    .get("token")
                    .and_then(Value::as_str)
                    .map(|s| !s.is_empty())
                    .unwrap_or(false)
                {
                    self.login_cfg_status = "保存失败：懒人听书 App 认证缺少 token（登录令牌）".into();
                    self.push_toast_now(self.login_cfg_status.clone());
                    return;
                }
                if let Ok(pretty) = serde_json::to_string_pretty(&map) {
                    self.lrts_auth_edit = TextEdit::new(&pretty);
                }
                self.config.lrts_auth = map.clone();
                self.config.lrts_mode = "app".into();
                write_lrts_auth_file(&map);
                let cfg = self.config.clone();
                self.worker.save_config_async(cfg);
                self.login_cfg_status = format!(
                    "已保存并替换 {}（共 {} 项），已自动切换为懒人 App 模式",
                    platform.target_file_label(),
                    updated
                );
                self.lrts_status = self.login_cfg_status.clone();
                self.push_toast_now(self.login_cfg_status.clone());
            }
            LoginConfigPlatform::LrtsWechat => {
                let raw_cookie = self
                    .login_cfg_fields
                    .first()
                    .map(|e| e.text.trim().to_string())
                    .unwrap_or_default();
                let normalized = normalize_cookie(&raw_cookie);
                let mode = self
                    .login_cfg_fields
                    .get(1)
                    .map(|e| e.text.trim().to_string())
                    .filter(|m| m == "app" || m == "wechat")
                    .unwrap_or_else(|| "wechat".into());
                self.config.lrts_cookie = normalized.clone();
                self.config.lrts_mode = mode;
                self.lrts_wechat_cookie_edit = TextEdit::new(&normalized);
                self.worker.save_config_async(self.config.clone());
                self.login_cfg_status = format!("已保存并替换 {} 中的 lrts_cookie", platform.target_file_label());
                self.lrts_status = self.login_cfg_status.clone();
                self.push_toast_now(self.login_cfg_status.clone());
            }
            LoginConfigPlatform::Ximalaya => {
                let raw_cookie = self
                    .login_cfg_fields
                    .first()
                    .map(|e| e.text.trim().to_string())
                    .unwrap_or_default();
                let normalized = normalize_cookie(&raw_cookie);
                self.config.ximalaya_cookie = normalized.clone();
                self.config.ximalaya_mode = "web".into();
                self.xm_cookie_edit = TextEdit::new(&normalized);
                self.worker.save_config_async(self.config.clone());
                if !normalized.is_empty() {
                    self.worker.ximalaya_verify_login(self.config.clone());
                }
                self.login_cfg_status = format!("已保存并替换 {} 中的 ximalaya_cookie", platform.target_file_label());
                self.xm_status = self.login_cfg_status.clone();
                self.push_toast_now(self.login_cfg_status.clone());
            }
            LoginConfigPlatform::XimalayaClient => {
                let mut map = self.config.ximalaya_auth.clone();
                let mut updated = 0usize;
                for (idx, spec) in specs.iter().enumerate() {
                    let val = self
                        .login_cfg_fields
                        .get(idx)
                        .map(|e| e.text.trim().to_string())
                        .unwrap_or_default();
                    if val.is_empty() {
                        map.remove(spec.key);
                    } else {
                        map.insert(spec.key.to_string(), Value::String(val));
                        updated += 1;
                    }
                }
                if updated == 0 {
                    self.login_cfg_status = "保存失败：请至少填写一项喜马拉雅 PC 客户端认证字段".into();
                    self.push_toast_now(self.login_cfg_status.clone());
                    return;
                }
                let eff_cookie = build_effective_ximalaya_cookie("", "pc_client", &map);
                if !eff_cookie.is_empty() {
                    self.config.ximalaya_cookie = eff_cookie.clone();
                    self.xm_cookie_edit = TextEdit::new(&eff_cookie);
                }
                self.config.ximalaya_auth = map.clone();
                self.config.ximalaya_mode = "pc_client".into();
                write_ximalaya_auth_file(&map);
                self.worker.save_config_async(self.config.clone());
                if !self.config.ximalaya_cookie.is_empty() {
                    self.worker.ximalaya_verify_login(self.config.clone());
                }
                self.login_cfg_status = format!(
                    "已保存并替换 {}（共 {} 项），已自动切换为喜马拉雅 PC 客户端模式",
                    platform.target_file_label(),
                    updated
                );
                self.xm_status = self.login_cfg_status.clone();
                self.push_toast_now(self.login_cfg_status.clone());
            }
            LoginConfigPlatform::Qidian => {
                let raw_cookie = self
                    .login_cfg_fields
                    .first()
                    .map(|e| e.text.trim().to_string())
                    .unwrap_or_default();
                let normalized = normalize_cookie(&raw_cookie);
                self.config.qidian_cookie = normalized.clone();
                self.config.qidian_mode = "web".into();
                self.qd_cookie_edit = TextEdit::new(&normalized);
                self.worker.save_config_async(self.config.clone());
                self.login_cfg_status = format!("已保存并替换 {} 中的 qidian_cookie", platform.target_file_label());
                self.qd_status = self.login_cfg_status.clone();
                self.push_toast_now(self.login_cfg_status.clone());
            }
            LoginConfigPlatform::QidianApp => {
                let mut map = self.config.qidian_auth.clone();
                let mut updated = 0usize;
                for (idx, spec) in specs.iter().enumerate() {
                    let val = self
                        .login_cfg_fields
                        .get(idx)
                        .map(|e| e.text.trim().to_string())
                        .unwrap_or_default();
                    if val.is_empty() {
                        map.remove(spec.key);
                    } else {
                        map.insert(spec.key.to_string(), Value::String(val));
                        updated += 1;
                    }
                }
                if updated == 0 {
                    self.login_cfg_status = "保存失败：请至少填写一项起点 App 认证字段".into();
                    self.push_toast_now(self.login_cfg_status.clone());
                    return;
                }
                if let Ok(pretty) = serde_json::to_string_pretty(&map) {
                    self.qd_auth_edit = TextEdit::new(&pretty);
                }
                self.config.qidian_auth = map.clone();
                self.config.qidian_mode = "app".into();
                write_qidian_auth_file(&map);
                self.worker.save_config_async(self.config.clone());
                self.login_cfg_status = format!(
                    "已保存并替换 {}（共 {} 项），已自动切换为起点 App 模式",
                    platform.target_file_label(),
                    updated
                );
                self.qd_status = self.login_cfg_status.clone();
                self.push_toast_now(self.login_cfg_status.clone());
            }
        }
    }

    // ------------------------------------------------------------------ //
    // 设置与音频转码
    // ------------------------------------------------------------------ //
    pub fn handle_convert_drop_files(&mut self, files: &[std::path::PathBuf]) {
        self.convert_drop_hover = false;
        if let Some(first) = files.first() {
            let p = first.to_string_lossy().to_string();
            self.convert_dir_edit = TextEdit::new(&p);
            let name = first
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| p.clone());
            let kind = if first.is_dir() { "文件夹" } else { "文件" };
            self.push_toast_now(format!("已拖入{kind}：{name}"));
        }
    }

    pub fn start_convert_folder(&mut self) {
        let folder = self.convert_dir_edit.text.trim().to_string();
        if folder.is_empty() {
            self.convert_status = "请先选择或拖入要转换的音频文件/目录".into();
            return;
        }
        let out_dir_str = self.convert_out_dir_edit.text.trim().to_string();
        let out_dir = if out_dir_str.is_empty() {
            None
        } else {
            Some(std::path::PathBuf::from(out_dir_str))
        };
        let target_format = CONVERT_FORMAT_OPTIONS
            .get(self.convert_format_idx)
            .map(|(_, f)| (*f).to_string())
            .unwrap_or_else(|| "m4a".into());
        let bitrate = QUALITY_OPTIONS
            .get(self.convert_quality_idx)
            .map(|(_, b)| (*b).to_string())
            .unwrap_or_else(|| "320k".into());
        let speed = SPEED_OPTIONS
            .get(self.convert_speed_idx)
            .map(|(_, s)| (*s).to_string())
            .unwrap_or_else(|| "1.0".into());
        let platform_filter = self.convert_platform_filter.clone();
        let manual_ekey = self.convert_qmc_ekey_edit.text.trim().to_string();
        self.convert_running = true;
        self.convert_logs.clear();
        self.convert_status = if target_format == "original" {
            "正在批量解密加密音频（保持原容器无损直出）...".into()
        } else {
            format!("正在批量解密/转码为 .{target_format} ...")
        };
        self.worker.convert_folder(
            folder.into(),
            out_dir,
            target_format,
            bitrate,
            speed,
            platform_filter,
            manual_ekey,
        );
    }

    pub fn run_env_check(&mut self) {
        self.env_checking = true;
        self.env_status = "正在检测运行环境与 FFmpeg 依赖...".into();
        self.worker.check_environment(self.config.clone());
    }

    pub fn save_ffmpeg_path(&mut self) {
        let raw = self.env_ffmpeg_edit.text.trim().to_string();
        self.config.ffmpeg_path = raw.clone();
        self.worker.save_config_async(self.config.clone());
        self.env_status = if raw.is_empty() {
            "已恢复为自动检测 FFmpeg 路径，正在重新检测...".into()
        } else {
            format!("已保存 FFmpeg 路径：{raw}，正在验证...")
        };
        self.run_env_check();
    }

    pub fn auto_detect_ffmpeg(&mut self) {
        if let Some(found) = crate::core::converter::auto_detect_ffmpeg_path() {
            self.env_ffmpeg_edit = TextEdit::new(&found);
            self.config.ffmpeg_path = found.clone();
            self.worker.save_config_async(self.config.clone());
            self.env_status = format!("自动检测到 FFmpeg：{found}");
            self.push_toast_now(format!("已自动检测到 FFmpeg：{found}"));
        } else {
            self.env_status = "未在常见路径或系统 PATH 中找到 ffmpeg.exe，可点击「自动下载 FFmpeg」一键安装".into();
            self.push_toast_now("未检测到本机 FFmpeg，可点击「自动下载 FFmpeg」");
        }
        self.run_env_check();
    }

    pub fn start_download_ffmpeg(&mut self) {
        if self.env_downloading_ffmpeg {
            return;
        }
        self.env_downloading_ffmpeg = true;
        self.env_status = "准备自动下载 FFmpeg 依赖...".into();
        self.worker.download_ffmpeg_dependency();
    }

    pub fn check_for_updates(&mut self) {
        if self.update_checking {
            return;
        }
        self.update_checking = true;
        self.update_status = "正在连接 GitHub Releases 检查最新版本...".into();
        self.worker.check_for_updates();
    }

    // ------------------------------------------------------------------ //
    // 后台事件轮询（在 Rune poll 中调用）
    // ------------------------------------------------------------------ //
    pub fn poll(&mut self, now: f64, tx: &mut Tx) -> bool {
        let dt = if self.last_anim_now > 0.0 {
            (now - self.last_anim_now).clamp(0.001, 0.05) as f32
        } else {
            0.016
        };
        self.last_anim_now = now;
        self.last_now = now;
        let mut changed = self.player.poll(tx);

        // 响应 Windows 系统级全局快捷键（窗口最小化/后台同样生效）
        for act in self.global_hotkeys.drain() {
            changed = true;
            match act {
                GlobalHotkeyAction::PlayPause => {
                    let was_playing = self.player.is_playing;
                    self.player.toggle();
                    if was_playing {
                        self.save_current_playback_progress(true);
                    }
                }
                GlobalHotkeyAction::PrevTrack => self.step_active_track(-1),
                GlobalHotkeyAction::NextTrack => self.step_active_track(1),
            }
        }
        if let Some(err) = self.global_hotkeys.take_error() {
            self.push_toast_now(err);
            changed = true;
        }

        // 驱动 3D 书架悬停/选中抽书的 60fps 平滑过渡动画（静止时零唤醒开销）
        if let Some(h) = self.bookshelf_hovered {
            self.bookshelf_hover_t.entry(h).or_insert(0.0);
        }
        if let Some(sel) = self.bookshelf_pose_target {
            self.bookshelf_hover_t.entry(sel).or_insert(0.0);
        }
        if !self.bookshelf_hover_t.is_empty() {
            let alpha = 1.0 - (-15.0 * dt).exp();
            let mut any_animating = false;
            let hovered = self.bookshelf_hovered;
            let selected = self.bookshelf_pose_target;
            let mut to_remove = Vec::new();
            for (&idx, val) in self.bookshelf_hover_t.iter_mut() {
                let target = if hovered == Some(idx) || selected == Some(idx) {
                    1.0f32
                } else {
                    0.0f32
                };
                let diff = target - *val;
                if diff.abs() < 0.004 {
                    if (*val - target).abs() > f32::EPSILON {
                        *val = target;
                        changed = true;
                    }
                    if target == 0.0 {
                        to_remove.push(idx);
                    }
                } else {
                    *val = (*val + diff * alpha).clamp(0.0, 1.0);
                    changed = true;
                    any_animating = true;
                }
            }
            for idx in to_remove {
                self.bookshelf_hover_t.remove(&idx);
            }
            if any_animating {
                tx.wake_after(Duration::from_millis(16));
            }
        }

        if let Some(ended_key) = self.player.ended_track_key.take() {
            if self.config.playback_positions.remove(&ended_key).is_some() {
                self.worker.save_config_async(self.config.clone());
            }
            // 当前集播完自动连播下一集（全平台 + 本地导入支持，懒人听书跨页时自动翻页）
            match self.player.platform {
                Some(Platform::Local) => {
                    if let Some(cur) = self.player.track_index {
                        let next = cur + 1;
                        if next < self.local_tracks.len() {
                            self.local_play_track(next);
                            changed = true;
                        }
                    }
                }
                Some(Platform::Lrts) => {
                    if let Some(cur) = self.player.track_index {
                        let next = cur + 1;
                        if next < self.lrts_tracks.len() {
                            self.lrts_page = (next / self.lrts_page_size) + 1;
                            self.lrts_play_track(next);
                            changed = true;
                        }
                    }
                }
                Some(Platform::Ximalaya) => {
                    if let Some(cur) = self.player.track_index {
                        let next = cur + 1;
                        if next < self.xm_tracks.len() {
                            self.xm_play_track(next);
                            changed = true;
                        }
                    }
                }
                Some(Platform::Qidian) => {
                    if let Some(cur) = self.player.track_index {
                        let next = cur + 1;
                        if next < self.qd_chapters.len() {
                            self.qd_play_chapter(next);
                            changed = true;
                        }
                    }
                }
                None => {}
            }
        } else if self.player.is_playing {
            self.save_current_playback_progress(false);
        }

        // 动态壁纸与音频律动条平滑驱动（仅在动态壁纸或播放音频时以 30fps 更新，静止时零开销）
        let needs_anim = self.player.is_playing
            || (self.config.wallpaper_mode == "dynamic" && self.config.wallpaper_preset < 3);
        if needs_anim {
            if (now - self.bg_phase).abs() >= 0.032 {
                self.bg_phase = now;
                changed = true;
            }
            tx.wake_after(Duration::from_millis(33));
        } else if self.config.wallpaper_mode == "video" && self.custom_bg_video.is_some() {
            tx.wake_after(Duration::from_millis(33));
        }
        for ev in self.worker.drain() {
            changed = true;
            match ev {
                WorkerEvent::DownloadTaskUpdate(rec) => {
                    let should_persist = rec.status.starts_with("已完成")
                        || rec.status == "失败"
                        || rec.status == "已停止";
                    if let Some(slot) = self.download_tasks.iter_mut().find(|t| t.key == rec.key) {
                        *slot = rec;
                    } else {
                        self.download_tasks.push(rec);
                        if self.download_tasks.len() > 10_000 {
                            self.download_tasks.remove(0);
                        }
                    }
                    if should_persist {
                        self.persist_download_history();
                    }
                }
                WorkerEvent::AlbumDownloadAutoPaused { album_key, reason } => {
                    for t in &mut self.download_tasks {
                        if t.album_key == album_key && t.status == "下载中" {
                            t.status = "已暂停".into();
                        }
                    }
                    if album_key.starts_with("xm:") {
                        self.xm_status = reason.clone();
                    } else if album_key.starts_with("lrts:") {
                        self.lrts_status = reason.clone();
                    }
                    self.persist_download_history();
                    self.push_toast_now(&reason);
                }
                WorkerEvent::LrtsSearchDone(res) => {
                    self.lrts_searching = false;
                    match res {
                        Ok((items, cached)) => {
                            let n = items.len();
                            let cover_pairs: Vec<(String, String)> = items
                                .iter()
                                .map(|it| (it.book_id.clone(), it.cover.clone()))
                                .collect();
                            self.lrts_results = items;
                            self.lrts_selected_result = None;
                            self.ensure_search_covers("lrts", &cover_pairs, !cached);
                            self.lrts_status = format!(
                                "搜索完成：{n} 条{}",
                                if cached { "（缓存）" } else { "" }
                            );
                        }
                        Err(e) => self.lrts_status = format!("搜索失败：{e}"),
                    }
                }
                WorkerEvent::LrtsAlbumLoaded(res) => {
                    self.lrts_loading_album = false;
                    match res {
                        Ok((album, tag)) => {
                            self.lrts_album_id = album.album_id.clone();
                            if !album.album_title.trim().is_empty() {
                                self.lrts_album_title = album.album_title;
                            } else if let Some(found) = self
                                .lrts_results
                                .iter()
                                .find(|r| r.book_id == album.album_id)
                            {
                                self.lrts_album_title = found.title.clone();
                            }
                            if !album.cover.trim().is_empty() {
                                self.lrts_album_cover = album.cover;
                            } else if let Some(found) = self
                                .lrts_results
                                .iter()
                                .find(|r| r.book_id == album.album_id)
                            {
                                self.lrts_album_cover = found.cover.clone();
                            }
                            let count = album.tracks.len();
                            self.lrts_tracks = album.tracks;
                            self.lrts_page = self.lrts_page.min(self.lrts_total_pages()).max(1);
                            self.lrts_status = format!(
                                "加载完成：{} 共 {count} 集{tag}",
                                self.lrts_album_title
                            );
                            if let Some(q) = self.lrts_pending_download_all.take() {
                                self.lrts_start_download_all_loaded(q);
                            }
                        }
                        Err(e) => {
                            self.lrts_pending_download_all = None;
                            self.lrts_status = format!("加载专辑失败：{e}");
                        }
                    }
                }
                WorkerEvent::LrtsTrackStatus { section, status } => {
                    if let Some(t) = self.lrts_tracks.iter_mut().find(|t| t.section == section) {
                        t.status = status;
                    }
                }
                WorkerEvent::LrtsDownloadFinished(msg) => {
                    self.lrts_status = msg;
                    self.persist_download_history();
                }
                WorkerEvent::XimalayaSearchDone(res) => {
                    self.xm_searching = false;
                    match res {
                        Ok((items, cached)) => {
                            let n = items.len();
                            let cover_pairs: Vec<(String, String)> = items
                                .iter()
                                .map(|it| (it.album_id.clone(), it.cover.clone()))
                                .collect();
                            self.xm_results = items;
                            self.xm_selected_result = None;
                            self.ensure_search_covers("ximalaya", &cover_pairs, !cached);
                            self.xm_status = format!(
                                "搜索完成：{n} 条{}",
                                if cached {
                                    "（缓存）"
                                } else if self.xm_last_search_guest {
                                    "（免登录搜索）"
                                } else {
                                    "（已登录）"
                                }
                            );
                        }
                        Err(e) => self.xm_status = format!("喜马拉雅搜索失败：{e}"),
                    }
                }
                WorkerEvent::XimalayaQrReady(res) => {
                    self.xm_qr_loading = false;
                    match res {
                        Ok(qr) => {
                            if let Some(icons) = &self.icons {
                                self.xm_qr_image = Some(icons.cache.load(qr.png_bytes));
                            }
                            self.xm_qr_id = qr.qr_id.clone();
                            self.xm_qr_status = if qr.pc_client {
                                "请使用手机「喜马拉雅」App 扫码登录（PC 客户端模式）".into()
                            } else {
                                "请使用手机「喜马拉雅」App 扫码登录".into()
                            };
                            if self.xm_login_open && self.xm_login_tab == XimalayaLoginTab::PcQr {
                                let cancel = Arc::new(AtomicBool::new(false));
                                self.xm_qr_cancel = Arc::clone(&cancel);
                                self.worker.ximalaya_qr_poll(
                                    qr.qr_id,
                                    qr.pc_client,
                                    qr.device_cookie,
                                    cancel,
                                );
                            }
                        }
                        Err(e) => {
                            self.xm_qr_status = format!("二维码获取失败：{e}");
                        }
                    }
                }
                WorkerEvent::XimalayaWeChatQrReady(_) => {
                    self.xm_qr_loading = false;
                }
                WorkerEvent::XimalayaThirdPartyUrlReady(res) => match res {
                    Ok((label, url)) => {
                        let _ = tx.open_url(&url);
                        self.xm_qr_status = format!(
                            "已在浏览器打开喜马拉雅 {label} 官方授权页；完成登录后可复制浏览器/抓包 Cookie 粘贴至下方自动解析保存。"
                        );
                        self.push_toast_now(format!("已打开喜马拉雅 {label} 官方登录页"));
                    }
                    Err(e) => {
                        self.xm_qr_status = e.clone();
                        self.push_toast_now(e);
                    }
                },
                WorkerEvent::XimalayaNicknameVerified(res) => match res {
                    Ok(nick) => {
                        self.xm_user_name = nick.clone();
                        self.config.ximalaya_nickname = nick.clone();
                        self.worker.save_config_async(self.config.clone());
                        self.xm_status = format!("喜马拉雅已登录：{nick}");
                        self.push_toast_now(format!("喜马拉雅登录校验成功：{nick}"));
                    }
                    Err(e) => {
                        self.xm_status = format!("Cookie 已保存（昵称校验未通过：{e}）");
                    }
                },
                WorkerEvent::XimalayaQrPolled(res) => match res {
                    Ok(XimalayaQrStatus::Waiting) => {
                        self.xm_qr_status = "请使用手机「喜马拉雅」App 扫码登录（PC 客户端模式）".into();
                    }
                    Ok(XimalayaQrStatus::Scanned) => {
                        self.xm_qr_status = "已扫码，请在手机端点击「确认登录」...".into();
                    }
                    Ok(XimalayaQrStatus::Expired) => {
                        self.xm_qr_status = "二维码已过期，请点击「刷新二维码」重试".into();
                    }
                    Ok(XimalayaQrStatus::Success { cookie, nickname }) => {
                        self.xm_qr_cancel.store(true, Ordering::Relaxed);
                        if !cookie.is_empty() {
                            let (clean_cookie, auth) = parse_ximalaya_capture(&cookie);
                            let final_cookie = if clean_cookie.is_empty() {
                                cookie.clone()
                            } else {
                                clean_cookie
                            };
                            self.config.ximalaya_cookie = final_cookie.clone();
                            self.xm_cookie_edit = TextEdit::new(&final_cookie);
                            if !auth.is_empty() {
                                self.config.ximalaya_auth = auth.clone();
                                write_ximalaya_auth_file(&auth);
                            }
                        }
                        self.config.ximalaya_mode = "pc_client".into();
                        self.config.ximalaya_nickname = nickname.clone();
                        self.worker.save_config_async(self.config.clone());
                        self.xm_user_name = nickname.clone();
                        self.xm_login_open = false;
                        self.xm_status = format!("喜马拉雅扫码登录成功（{nickname}）");
                        self.push_toast_now(format!("喜马拉雅登录成功（{nickname}），已持久化保存并自动关闭窗口"));
                    }
                    Err(e) => {
                        self.xm_qr_status = format!("轮询异常：{e}");
                    }
                },
                WorkerEvent::XimalayaAlbumLoaded(res) => {
                    self.xm_loading = false;
                    match res {
                        Ok((album, tag)) => {
                            let cached = tag == "（缓存）";
                            let cover_pair = [(album.album_id.clone(), album.cover.clone())];
                            self.xm_album_id = album.album_id;
                            self.xm_album_title = album.title;
                            self.xm_album_cover = album.cover;
                            self.xm_album_intro = album.intro;
                            let count = album.tracks.len();
                            self.xm_tracks = album.tracks;
                            self.xm_page = self.xm_page.min(self.xm_total_pages()).max(1);
                            self.xm_show_all = false;
                            self.ensure_search_covers("ximalaya", &cover_pair, !cached);
                            self.xm_status = format!(
                                "加载完成：{} 共 {count} 集{tag}",
                                self.xm_album_title
                            );
                            if let Some(q) = self.xm_pending_download_all.take() {
                                self.xm_start_download_all_loaded(q);
                            }
                        }
                        Err(e) => {
                            self.xm_pending_download_all = None;
                            self.xm_status = format!("解析失败：{e}");
                        }
                    }
                }
                WorkerEvent::XimalayaTrackStatus { track_id, status } => {
                    if let Some(t) = self.xm_tracks.iter_mut().find(|t| t.id == track_id) {
                        t.status = status;
                    }
                }
                WorkerEvent::XimalayaPlayStatus(msg) => {
                    self.xm_status = msg.clone();
                    self.push_toast_now(&msg);
                }
                WorkerEvent::XimalayaDownloadFinished(msg) => {
                    self.xm_status = msg;
                    self.persist_download_history();
                }
                WorkerEvent::QidianSearchDone(res) => {
                    self.qd_searching = false;
                    match res {
                        Ok((books, cached)) => {
                            let n = books.len();
                            let cover_pairs: Vec<(String, String)> = books
                                .iter()
                                .map(|b| (b.adid.clone(), b.cover.clone()))
                                .collect();
                            self.qd_books = books;
                            self.qd_selected_book = None;
                            self.ensure_search_covers("qidian", &cover_pairs, !cached);
                            self.qd_status = format!(
                                "搜索完成：{n} 本{}",
                                if cached { "（缓存）" } else { "" }
                            );
                        }
                        Err(e) => self.qd_status = format!("搜索失败：{e}"),
                    }
                }
                WorkerEvent::QidianBookLoaded(res) => {
                    self.qd_loading_book = false;
                    match res {
                        Ok((book, cached)) => {
                            self.qd_current_adid = book.adid;
                            self.qd_current_title = book.title;
                            self.qd_current_cover = book.cover;
                            let count = book.chapters.len();
                            self.qd_chapters = book.chapters;
                            self.qd_page = self.qd_page.min(self.qd_total_pages()).max(1);
                            self.qd_show_all = false;
                            self.qd_status = format!(
                                "加载完成：{} 共 {count} 章{}",
                                self.qd_current_title,
                                if cached { "（缓存）" } else { "" }
                            );
                        }
                        Err(e) => self.qd_status = format!("加载失败：{e}"),
                    }
                }
                WorkerEvent::PlayUrlReady {
                    platform,
                    track_index,
                    title,
                    quality,
                    result,
                } => match result {
                    Ok(url) => {
                        self.save_current_playback_progress(true);
                        let track_key = self.track_key_for(platform, track_index);
                        let resume_sec = self
                            .config
                            .playback_positions
                            .get(&track_key)
                            .copied()
                            .unwrap_or(0.0);
                        let as_path = std::path::PathBuf::from(&url);
                        if !url.starts_with("http://")
                            && !url.starts_with("https://")
                            && as_path.is_file()
                        {
                            self.player.play_file(
                                platform,
                                track_index,
                                track_key,
                                title.clone(),
                                as_path,
                                resume_sec,
                            );
                        } else {
                            self.player.play_url(
                                platform,
                                track_index,
                                track_key,
                                title.clone(),
                                url,
                                quality,
                                resume_sec,
                            );
                        }
                        let resume_note = if resume_sec > 2.0 {
                            format!(" · 续播 {}", crate::player::format_seconds(resume_sec))
                        } else {
                            String::new()
                        };
                        let q_name = match quality {
                            2 => "高清",
                            3 => "极致",
                            _ => "标准",
                        };
                        match platform {
                            Platform::Lrts => {
                                self.lrts_status =
                                    format!("正在播放：{title}（{q_name}音质{resume_note}）");
                            }
                            Platform::Ximalaya => {
                                self.xm_status = format!("正在播放：{title}{resume_note}");
                            }
                            Platform::Qidian => {
                                self.qd_status = format!("正在播放：{title}{resume_note}");
                            }
                            Platform::Local => {}
                        }
                    }
                    Err(err) => {
                        logger::warn("ui", &format!("获取播放地址失败 [{platform:?}]：{err}"));
                        match platform {
                            Platform::Lrts => {
                                if let Some(t) = self.lrts_tracks.get_mut(track_index) {
                                    t.status = "无权限".into();
                                }
                                self.lrts_status = format!("获取播放地址失败：{err}");
                            }
                            Platform::Ximalaya => {
                                self.xm_status = format!("获取播放地址失败：{err}");
                            }
                            Platform::Qidian => {
                                self.qd_status = format!("获取播放地址失败：{err}");
                            }
                            Platform::Local => {}
                        }
                    }
                },
                WorkerEvent::ConvertProgress(msg) => {
                    if self.convert_logs.len() >= 500 {
                        self.convert_logs.remove(0);
                    }
                    self.convert_logs.push(msg.clone());
                    self.convert_status = msg;
                }
                WorkerEvent::ConvertFinished(msg) => {
                    self.convert_running = false;
                    if self.convert_logs.len() >= 500 {
                        self.convert_logs.remove(0);
                    }
                    self.convert_logs.push(msg.clone());
                    self.convert_status = msg;
                    self.worker.scan_local_library(self.config.save_dir.clone());
                }
                WorkerEvent::EnvCheckDone(report) => {
                    self.env_checking = false;
                    self.env_status = if report.ffmpeg_ok {
                        format!("检测完成：FFmpeg 已就绪（{}）", report.ffmpeg_source)
                    } else {
                        "检测完成：未检测到 FFmpeg，可指定路径或点击「自动下载 FFmpeg」".into()
                    };
                    self.env_report = Some(report);
                }
                WorkerEvent::FfmpegDownloadProgress(msg) => {
                    self.env_status = msg;
                }
                WorkerEvent::FfmpegDownloadDone(res) => {
                    self.env_downloading_ffmpeg = false;
                    match res {
                        Ok(exe_path) => {
                            self.env_ffmpeg_edit = TextEdit::new(&exe_path);
                            self.config.ffmpeg_path = exe_path.clone();
                            self.worker.save_config_async(self.config.clone());
                            self.env_status = format!("FFmpeg 自动下载并配置成功：{exe_path}");
                            self.push_toast_now("FFmpeg 自动下载完成，已可正常使用音频转码");
                            self.run_env_check();
                        }
                        Err(e) => {
                            self.env_status = format!("自动下载 FFmpeg 失败：{e}");
                            self.push_toast_now(format!("FFmpeg 下载失败：{e}"));
                        }
                    }
                }
                WorkerEvent::UpdateCheckDone(res) => {
                    self.update_checking = false;
                    match res {
                        Ok(info) => {
                            if info.has_update {
                                self.update_status = format!(
                                    "发现新版本 v{}（当前 v{}）",
                                    info.latest_version, info.current_version
                                );
                                self.push_toast_now(self.update_status.clone());
                            } else {
                                self.update_status = format!(
                                    "当前已是最新版本 v{}（远程最新 v{}）",
                                    info.current_version, info.latest_version
                                );
                                self.push_toast_now("当前已是最新版本");
                            }
                            self.update_info = Some(info);
                        }
                        Err(e) => {
                            self.update_status = e.clone();
                            self.push_toast_now(format!("检查更新失败：{e}"));
                        }
                    }
                }
                WorkerEvent::LocalLibraryScanned {
                    file_count,
                    total_bytes,
                    cache_entries,
                    recent_files,
                } => {
                    self.local_audio_count = file_count;
                    self.local_audio_bytes = total_bytes;
                    self.cache_entries = cache_entries;
                    self.recent_files = recent_files;
                }
                WorkerEvent::CoverReady {
                    platform,
                    album_id,
                    cover_url,
                    local_path,
                } => {
                    let key = cover_cache_key(&platform, &album_id);
                    self.book_cover_inflight.remove(&key);
                    if let (Some(icons), Ok(bytes)) = (&self.icons, std::fs::read(&local_path)) {
                        self.book_covers.insert(key, icons.cache.load(bytes));
                    }
                    if !cover_url.is_empty() {
                        let mut updated = false;
                        for b in &mut self.config.bookshelf {
                            if b.platform == platform && b.album_id == album_id && b.cover_url.is_empty() {
                                b.cover_url = cover_url.clone();
                                updated = true;
                            }
                        }
                        if updated {
                            self.worker.save_config_async(self.config.clone());
                        }
                    }
                }
                WorkerEvent::SpineImageReady {
                    platform,
                    album_id,
                    spine_url: _,
                    local_path,
                } => {
                    let key = cover_cache_key(&platform, &album_id);
                    self.book_spine_inflight.remove(&key);
                    if let (Some(icons), Ok(bytes)) = (&self.icons, std::fs::read(&local_path)) {
                        self.book_spine_images.insert(key, icons.cache.load(bytes));
                    }
                }
            }
        }

        // 监听各页面状态与播放错误变化，弹出左下角可复制自动消失弹窗
        if self.player.error_message != self.last_player_err {
            self.last_player_err = self.player.error_message.clone();
            if let Some(err) = self.last_player_err.clone() {
                self.push_toast(format!("播放失败：{err}"), now);
                changed = true;
            }
        }
        if self.lrts_status != self.last_lrts_status {
            let msg = self.lrts_status.clone();
            self.last_lrts_status = msg.clone();
            self.push_toast(msg, now);
            changed = true;
        }
        if self.xm_status != self.last_xm_status {
            let msg = self.xm_status.clone();
            self.last_xm_status = msg.clone();
            self.push_toast(msg, now);
            changed = true;
        }
        if self.qd_status != self.last_qd_status {
            let msg = self.qd_status.clone();
            self.last_qd_status = msg.clone();
            self.push_toast(msg, now);
            changed = true;
        }

        if let Some(t) = &self.toast {
            if now >= t.expires_at {
                self.toast = None;
                changed = true;
            } else {
                let remain_ms = ((t.expires_at - now) * 1000.0).clamp(50.0, 400.0) as u64;
                tx.wake_after(Duration::from_millis(remain_ms));
            }
        }

        changed
    }
}

/// 自然顺序字符串比较（按数字片段数值大小排序，使 `第2集` 排在 `第10集` 之前）。
fn nat_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let mut ia = a.chars().peekable();
    let mut ib = b.chars().peekable();
    loop {
        match (ia.peek(), ib.peek()) {
            (None, None) => return std::cmp::Ordering::Equal,
            (None, Some(_)) => return std::cmp::Ordering::Less,
            (Some(_), None) => return std::cmp::Ordering::Greater,
            (Some(&ca), Some(&cb)) if ca.is_ascii_digit() && cb.is_ascii_digit() => {
                let mut na = String::new();
                while let Some(&c) = ia.peek() {
                    if c.is_ascii_digit() {
                        na.push(c);
                        ia.next();
                    } else {
                        break;
                    }
                }
                let mut nb = String::new();
                while let Some(&c) = ib.peek() {
                    if c.is_ascii_digit() {
                        nb.push(c);
                        ib.next();
                    } else {
                        break;
                    }
                }
                let va = na.parse::<u128>().unwrap_or(0);
                let vb = nb.parse::<u128>().unwrap_or(0);
                let ord = va.cmp(&vb).then_with(|| na.len().cmp(&nb.len()));
                if ord != std::cmp::Ordering::Equal {
                    return ord;
                }
            }
            (Some(&ca), Some(&cb)) => {
                let ord = ca.to_ascii_lowercase().cmp(&cb.to_ascii_lowercase());
                if ord != std::cmp::Ordering::Equal {
                    return ord;
                }
                ia.next();
                ib.next();
            }
        }
    }
}
