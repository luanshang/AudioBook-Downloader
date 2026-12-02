//! 应用全局状态、事件处理与后台轮询。

use crate::core::converter::{QUALITY_OPTIONS, SPEED_OPTIONS};
use crate::core::logger;
use crate::core::lrts_api::{LrtsSearchItem, LrtsSectionReq, LrtsTrack};
use crate::core::qidian_api::{QidianBook, QidianChapter};
use crate::core::settings::{
    self, AppConfig, ensure_dir, normalize_cookie, parse_cookie_parts, resolve_download_dir,
    write_lrts_auth_file,
};
use crate::core::ximalaya_api::XimalayaTrack;
use crate::player::AudioPlayer;
use crate::worker::{Platform, Worker, WorkerEvent};
use rune::{ColorScheme, Image, ImageCache, Player, TextEdit, Tx, Waker};
use serde_json::Value;
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavPage {
    Overview,
    Lrts,
    Ximalaya,
    Qidian,
    Wallpaper,
    Settings,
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
    Disclaimer,
    About,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LrtsLoginMode {
    App,
    Wechat,
    Web,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QidianLoginMode {
    WebQr,
    Cookie,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenSelect {
    LrtsQuality,
    LrtsPage,
    XimalayaQuality,
    Theme,
    ConvertQuality,
    ConvertSpeed,
}

pub struct AppIcons {
    pub cache: ImageCache,
    pub lrts: Image,
    pub ximalaya: Image,
    pub qidian: Image,
    pub settings: Image,
    pub about: Image,
}

impl AppIcons {
    pub fn load(waker: Waker) -> Self {
        let cache = ImageCache::new(waker);
        let lrts = cache.svg(include_bytes!("../../assets/platform-lrts.svg").as_slice(), 24.0, 2.0);
        let ximalaya = cache.svg(include_bytes!("../../assets/platform-ximalaya.svg").as_slice(), 24.0, 2.0);
        let qidian = cache.svg(include_bytes!("../../assets/platform-qidian.svg").as_slice(), 24.0, 2.0);
        let settings = cache.svg(include_bytes!("../../assets/settings.svg").as_slice(), 24.0, 2.0);
        let about = cache.svg(include_bytes!("../../assets/about.svg").as_slice(), 24.0, 2.0);
        Self {
            cache,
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
    pub icons: Option<AppIcons>,

    // 导航与主题
    pub page: NavPage,
    pub overview_tab: OverviewTab,
    pub appearance: ColorScheme,
    pub show_disclaimer_modal: bool,
    pub open_select: Option<OpenSelect>,

    // 液态玻璃 & 动态/静态壁纸状态
    pub bg_phase: f64,
    pub custom_bg_image: Option<Image>,
    pub custom_bg_video: Option<Player>,
    pub wallpaper_status: String,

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
    pub lrts_web_cookie_edit: TextEdit,

    // 喜马拉雅状态
    pub xm_url_input: TextEdit,
    pub xm_quality: i32, // 1=标准 2=高清
    pub xm_loading: bool,
    pub xm_album_id: String,
    pub xm_album_title: String,
    pub xm_album_intro: String,
    pub xm_tracks: Vec<XimalayaTrack>,
    pub xm_show_all: bool,
    pub xm_current_track: Option<usize>,
    pub xm_status: String,
    pub xm_login_open: bool,
    pub xm_cookie_edit: TextEdit,

    // 起点状态
    pub qd_search_input: TextEdit,
    pub qd_searching: bool,
    pub qd_loading_book: bool,
    pub qd_books: Vec<QidianBook>,
    pub qd_selected_book: Option<usize>,
    pub qd_current_adid: String,
    pub qd_current_title: String,
    pub qd_chapters: Vec<QidianChapter>,
    pub qd_show_all: bool,
    pub qd_current_chapter: Option<usize>,
    pub qd_status: String,
    pub qd_login_open: bool,
    pub qd_login_mode: QidianLoginMode,
    pub qd_cookie_edit: TextEdit,
    pub qd_login_status: String,

    // 设置页状态
    pub settings_cat: SettingsCategory,
    pub save_dir_edit: TextEdit,
    pub settings_status: String,
    // 音频转码工具
    pub convert_dir_edit: TextEdit,
    pub convert_quality_idx: usize,
    pub convert_speed_idx: usize,
    pub convert_running: bool,
    pub convert_status: String,
}

impl AppState {
    pub fn new() -> Self {
        let config = settings::load_config();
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
            "wechat" => LrtsLoginMode::Wechat,
            "web" => LrtsLoginMode::Web,
            _ => LrtsLoginMode::App,
        };
        let save_dir = config.save_dir.clone();
        let lrts_cookie = config.lrts_cookie.clone();
        let xm_cookie = config.ximalaya_cookie.clone();
        let qd_cookie = config.qidian_cookie.clone();
        let show_disclaimer_modal = !config.disclaimer_acked;

        Self {
            config,
            worker: Worker::new(),
            player: AudioPlayer::new(),
            icons: None,

            page: NavPage::Overview,
            overview_tab: OverviewTab::Recent,
            appearance,
            show_disclaimer_modal,
            open_select: None,

            bg_phase: 0.0,
            custom_bg_image: None,
            custom_bg_video: None,
            wallpaper_status: String::new(),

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
            lrts_tracks: Vec::new(),
            lrts_current_track: None,
            lrts_page: 1,
            lrts_page_size: 50,
            lrts_status: "就绪".into(),
            lrts_login_open: false,
            lrts_login_mode,
            lrts_auth_edit: TextEdit::new(&lrts_auth_text),
            lrts_wechat_cookie_edit: TextEdit::new(&lrts_cookie),
            lrts_web_cookie_edit: TextEdit::new(&lrts_cookie),

            xm_url_input: TextEdit::new(""),
            xm_quality: 1,
            xm_loading: false,
            xm_album_id: String::new(),
            xm_album_title: String::new(),
            xm_album_intro: String::new(),
            xm_tracks: Vec::new(),
            xm_show_all: false,
            xm_current_track: None,
            xm_status: "就绪".into(),
            xm_login_open: false,
            xm_cookie_edit: TextEdit::new(&xm_cookie),

            qd_search_input: TextEdit::new(""),
            qd_searching: false,
            qd_loading_book: false,
            qd_books: Vec::new(),
            qd_selected_book: None,
            qd_current_adid: String::new(),
            qd_current_title: String::new(),
            qd_chapters: Vec::new(),
            qd_show_all: false,
            qd_current_chapter: None,
            qd_status: "就绪".into(),
            qd_login_open: false,
            qd_login_mode: QidianLoginMode::WebQr,
            qd_cookie_edit: TextEdit::new(&qd_cookie),
            qd_login_status: "在浏览器扫码后可复制起点 Cookie 粘贴应用".into(),

            settings_cat: SettingsCategory::General,
            save_dir_edit: TextEdit::new(&save_dir),
            settings_status: String::new(),
            convert_dir_edit: TextEdit::new(&save_dir),
            convert_quality_idx: 2, // 高音质 192k
            convert_speed_idx: 2,   // 1.0倍
            convert_running: false,
            convert_status: String::new(),
        }
    }

    pub fn setup(&mut self, waker: Waker) {
        self.worker.set_waker(waker.clone());
        self.player.set_waker(waker.clone());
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

    pub fn set_glass_blur(&mut self, sigma: f32, save: bool) {
        self.config.glass_blur = sigma.clamp(0.0, 36.0);
        if save {
            self.worker.save_config_async(self.config.clone());
        }
    }

    pub fn set_glass_opacity(&mut self, alpha: f32, save: bool) {
        self.config.glass_opacity = alpha.clamp(0.04, 0.36);
        if save {
            self.worker.save_config_async(self.config.clone());
        }
    }

    pub fn set_wallpaper_dim(&mut self, dim: f32, save: bool) {
        self.config.wallpaper_dim = dim.clamp(0.0, 0.65);
        if save {
            self.worker.save_config_async(self.config.clone());
        }
    }

    pub fn set_accent_index(&mut self, idx: usize) {
        self.config.accent_index = idx.min(4);
        self.worker.save_config_async(self.config.clone());
    }

    pub fn set_appearance(&mut self, scheme: ColorScheme, tx: &mut Tx) {
        self.appearance = scheme;
        self.config.dark_mode = match scheme {
            ColorScheme::System => 0,
            ColorScheme::Light => 1,
            ColorScheme::Dark => 2,
        };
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
        self.lrts_tracks.clear();
        self.lrts_current_track = None;
        self.lrts_loading_album = true;
        self.lrts_status = "正在加载曲目...".into();
        self.worker.load_album_lrts(self.config.clone(), book_id, false);
    }

    pub fn lrts_load_all(&mut self) {
        if self.lrts_album_id.is_empty() {
            self.lrts_status = "请先搜索并选择专辑".into();
            return;
        }
        self.lrts_loading_album = true;
        self.lrts_status = "正在加载全部曲目...".into();
        self.worker.load_album_lrts(self.config.clone(), self.lrts_album_id.clone(), true);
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

    pub fn lrts_download_all(&mut self) {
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
            })
            .collect();
        self.lrts_status = format!("准备全部下载 {} 集...", sections.len());
        self.worker.download_batch_lrts(
            self.config.clone(),
            self.lrts_album_id.clone(),
            self.lrts_album_title.clone(),
            sections,
            self.lrts_quality,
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
            LrtsLoginMode::Wechat | LrtsLoginMode::Web => {
                let raw = if self.lrts_login_mode == LrtsLoginMode::Wechat {
                    self.lrts_wechat_cookie_edit.text.trim()
                } else {
                    self.lrts_web_cookie_edit.text.trim()
                };
                if raw.is_empty() {
                    self.lrts_status = "请输入对应模式的 Cookie".into();
                    return;
                }
                let normalized = normalize_cookie(raw);
                self.config.lrts_cookie = normalized;
                self.config.lrts_mode = if self.lrts_login_mode == LrtsLoginMode::Wechat {
                    "wechat".into()
                } else {
                    "web".into()
                };
                self.worker.save_config_async(self.config.clone());
                self.lrts_status = "Cookie 已应用并保存，可点击检测登录状态".into();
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

    // ------------------------------------------------------------------ //
    // 喜马拉雅操作
    // ------------------------------------------------------------------ //
    pub fn xm_do_parse(&mut self, force_refresh: bool) {
        let input = self.xm_url_input.text.trim().to_string();
        if input.is_empty() {
            self.xm_status = "请输入喜马拉雅专辑网址或 ID".into();
            return;
        }
        self.xm_loading = true;
        self.xm_status = if force_refresh { "刷新分析中..." } else { "分析中..." }.into();
        self.worker.parse_ximalaya_album(self.config.clone(), input, force_refresh);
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
        let selected: Vec<(usize, String, String)> = self
            .xm_tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| t.checked)
            .map(|(i, t)| (i + 1, t.id.clone(), t.title.clone()))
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
        self.qd_loading_book = true;
        self.qd_status = "正在加载章节...".into();
        self.worker.load_book_qidian(self.config.clone(), adid);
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
        let raw = self.qd_cookie_edit.text.trim();
        if raw.is_empty() {
            self.qd_login_status = "请输入起点 Cookie".into();
            return;
        }
        let normalized = normalize_cookie(raw);
        self.config.qidian_cookie = normalized;
        self.worker.save_config_async(self.config.clone());
        self.qd_login_status = "起点 Cookie 已应用并保存，可点击检测登录状态".into();
        self.qd_status = self.qd_login_status.clone();
        self.qd_login_open = false;
    }

    pub fn qd_check_login(&mut self) {
        if self.config.qidian_cookie.trim().is_empty() {
            self.qd_login_status = "起点登录检测失败：尚未应用起点 Cookie".into();
        } else {
            let n = parse_cookie_parts(&self.config.qidian_cookie).len();
            self.qd_login_status = format!("已配置起点 Cookie（{n} 项）；账号及章节权限以实际播放结果为准");
        }
        self.qd_status = self.qd_login_status.clone();
    }

    // ------------------------------------------------------------------ //
    // 设置与音频转码
    // ------------------------------------------------------------------ //
    pub fn start_convert_folder(&mut self) {
        let folder = self.convert_dir_edit.text.trim().to_string();
        if folder.is_empty() {
            self.convert_status = "请先选择要转换的音频目录".into();
            return;
        }
        let bitrate = QUALITY_OPTIONS
            .get(self.convert_quality_idx)
            .map(|(_, b)| (*b).to_string())
            .unwrap_or_else(|| "192k".into());
        let speed = SPEED_OPTIONS
            .get(self.convert_speed_idx)
            .map(|(_, s)| (*s).to_string())
            .unwrap_or_else(|| "1.0".into());
        self.convert_running = true;
        self.convert_status = "正在调用 ffmpeg 批量转换...".into();
        self.worker.convert_folder(folder.into(), bitrate, speed);
    }

    // ------------------------------------------------------------------ //
    // 后台事件轮询（在 Rune poll 中调用）
    // ------------------------------------------------------------------ //
    pub fn poll(&mut self, now: f64, tx: &mut Tx) -> bool {
        let mut changed = self.player.poll(tx);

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
                WorkerEvent::LrtsSearchDone(res) => {
                    self.lrts_searching = false;
                    match res {
                        Ok((items, cached)) => {
                            let n = items.len();
                            self.lrts_results = items;
                            self.lrts_selected_result = None;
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
                        Ok((album, cached)) => {
                            self.lrts_album_id = album.album_id;
                            self.lrts_album_title = album.album_title;
                            let count = album.tracks.len();
                            self.lrts_tracks = album.tracks;
                            self.lrts_page = 1;
                            self.lrts_status = format!(
                                "分析完成：{} 共 {count} 集{}",
                                self.lrts_album_title,
                                if cached { "（缓存）" } else { "" }
                            );
                        }
                        Err(e) => self.lrts_status = format!("加载专辑失败：{e}"),
                    }
                }
                WorkerEvent::LrtsTrackStatus { section, status } => {
                    if let Some(t) = self.lrts_tracks.iter_mut().find(|t| t.section == section) {
                        t.status = status;
                    }
                }
                WorkerEvent::LrtsDownloadFinished(msg) => {
                    self.lrts_status = msg;
                }
                WorkerEvent::LrtsLoginStatus(msg) => {
                    self.lrts_status = msg;
                }
                WorkerEvent::XimalayaAlbumLoaded(res) => {
                    self.xm_loading = false;
                    match res {
                        Ok((album, cached)) => {
                            self.xm_album_id = album.album_id;
                            self.xm_album_title = album.title;
                            self.xm_album_intro = album.intro;
                            let count = album.tracks.len();
                            self.xm_tracks = album.tracks;
                            self.xm_show_all = false;
                            self.xm_status = format!(
                                "分析完成：{} 共 {count} 集{}",
                                self.xm_album_title,
                                if cached { "（缓存）" } else { "" }
                            );
                        }
                        Err(e) => self.xm_status = format!("解析失败：{e}"),
                    }
                }
                WorkerEvent::XimalayaTrackStatus { track_id, status } => {
                    if let Some(t) = self.xm_tracks.iter_mut().find(|t| t.id == track_id) {
                        t.status = status;
                    }
                }
                WorkerEvent::XimalayaDownloadFinished(msg) => {
                    self.xm_status = msg;
                }
                WorkerEvent::QidianSearchDone(res) => {
                    self.qd_searching = false;
                    match res {
                        Ok((books, cached)) => {
                            let n = books.len();
                            self.qd_books = books;
                            self.qd_selected_book = None;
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
                            let count = book.chapters.len();
                            self.qd_chapters = book.chapters;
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
                        self.player.play_url(platform, track_index, title.clone(), url, quality);
                        let q_name = match quality {
                            2 => "高清",
                            3 => "极致",
                            _ => "标准",
                        };
                        match platform {
                            Platform::Lrts => {
                                self.lrts_status = format!("正在播放：{title}（{q_name}音质）");
                            }
                            Platform::Ximalaya => {
                                self.xm_status = format!("正在播放：{title}");
                            }
                            Platform::Qidian => {
                                self.qd_status = format!("正在播放：{title}");
                            }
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
                        }
                    }
                },
                WorkerEvent::ConvertProgress(msg) => {
                    self.convert_status = msg;
                }
                WorkerEvent::ConvertFinished(msg) => {
                    self.convert_running = false;
                    self.convert_status = msg;
                    self.worker.scan_local_library(self.config.save_dir.clone());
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
            }
        }
        changed
    }
}
