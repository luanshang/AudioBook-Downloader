//! 后台工作线程池 + `cpui::Waker` 事件通道。
//! 所有网络请求、文件下载、缓存读写、FFmpeg 转码均在后台线程执行，绝不阻塞 UI 线程。

use crate::core::converter::{Converter, normalize_download_format};
use crate::core::downloader::{download_file, file_exists_non_empty};
use crate::core::logger;
use crate::core::lrts_api::{LrtsAlbumResult, LrtsClient, LrtsSearchItem, LrtsSectionReq};
use crate::core::qidian_api::{QidianBook, QidianBookResult, QidianClient};
use crate::core::settings::{
    self, AppConfig, load_search_cache, resolve_download_dir, sanitize_name, save_search_cache,
};
use crate::core::ximalaya_api::{
    XimalayaAlbumResult, XimalayaClient, XimalayaQrGen, XimalayaQrStatus, XimalayaSearchItem,
    XimalayaThirdParty, XimalayaWeChatQrGen,
};
use cpui::Waker;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Platform {
    Local,
    Lrts,
    Ximalaya,
    Qidian,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LrtsLoadMode {
    /// 优先使用缓存（无缓存则加载首页）
    Cached,
    /// 基于上次缓存增量更新新增集数
    UpdateEpisodes,
    /// 忽略缓存，全量重新获取全部集数
    RefetchAll,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum XimalayaLoadMode {
    /// 优先使用缓存（无缓存则仅加载第 1 页 30 集）
    Cached,
    /// 基于上次缓存增量更新新增集数
    UpdateEpisodes,
    /// 忽略缓存，全量重新获取全部集数
    RefetchAll,
}

#[derive(Clone, Debug, Default)]
pub struct UpdateCheckInfo {
    pub current_version: String,
    pub latest_version: String,
    pub has_update: bool,
    pub release_url: String,
    pub release_notes: String,
    pub published_at: String,
    pub lite_download_url: String,
    pub full_download_url: String,
}

#[derive(Clone, Debug, Default)]
pub struct EnvCheckReport {
    pub ffmpeg_ok: bool,
    pub ffmpeg_path: String,
    pub ffmpeg_version: String,
    pub ffmpeg_source: String,
    pub config_dir: String,
    pub config_writable: bool,
    pub download_dir: String,
    pub download_writable: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct DownloadTaskRecord {
    pub key: String,
    pub album_key: String,
    pub platform: Platform,
    pub album_id: String,
    pub album_title: String,
    pub track_id: String,
    pub res_id: String,
    pub section: i64,
    pub duration_sec: u64,
    pub quality: i32,
    pub track_title: String,
    pub quality_label: String,
    pub status: String,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub error_msg: String,
}

impl Default for DownloadTaskRecord {
    fn default() -> Self {
        Self {
            key: String::new(),
            album_key: String::new(),
            platform: Platform::Ximalaya,
            album_id: String::new(),
            album_title: String::new(),
            track_id: String::new(),
            res_id: String::new(),
            section: 0,
            duration_sec: 0,
            quality: 1,
            track_title: String::new(),
            quality_label: String::new(),
            status: String::new(),
            downloaded_bytes: 0,
            total_bytes: 0,
            error_msg: String::new(),
        }
    }
}

#[derive(Clone)]
pub struct DownloadControl {
    pub active: Arc<AtomicBool>,
    pub paused: Arc<AtomicBool>,
    pub cancelled: Arc<AtomicBool>,
}

impl DownloadControl {
    pub fn new() -> Self {
        Self {
            active: Arc::new(AtomicBool::new(true)),
            paused: Arc::new(AtomicBool::new(false)),
            cancelled: Arc::new(AtomicBool::new(false)),
        }
    }
}

struct AlbumControlGuard(DownloadControl);

impl Drop for AlbumControlGuard {
    fn drop(&mut self) {
        self.0.active.store(false, Ordering::Relaxed);
        self.0.paused.store(false, Ordering::Relaxed);
    }
}

pub fn album_download_key(platform: Platform, album_title: &str) -> String {
    format!("{platform:?}::{}", album_title.trim())
}

#[derive(Debug)]
pub enum WorkerEvent {
    DownloadTaskUpdate(DownloadTaskRecord),
    AlbumDownloadAutoPaused { album_key: String, reason: String },
    LrtsSearchDone(Result<(Vec<LrtsSearchItem>, bool), String>),
    LrtsAlbumLoaded(Result<(LrtsAlbumResult, String), String>),
    LrtsTrackStatus { section: i64, status: String },
    LrtsDownloadFinished(String),

    XimalayaSearchDone(Result<(Vec<XimalayaSearchItem>, bool), String>),
    XimalayaQrReady(Result<XimalayaQrGen, String>),
    #[allow(dead_code)]
    XimalayaWeChatQrReady(Result<XimalayaWeChatQrGen, String>),
    #[allow(dead_code)]
    XimalayaQrPolled(Result<XimalayaQrStatus, String>),
    #[allow(dead_code)]
    XimalayaThirdPartyUrlReady(Result<(String, String), String>),
    XimalayaNicknameVerified(Result<String, String>),
    XimalayaAlbumLoaded(Result<(XimalayaAlbumResult, String), String>),
    XimalayaTrackStatus { track_id: String, status: String },
    XimalayaPlayStatus(String),
    XimalayaDownloadFinished(String),

    QidianSearchDone(Result<(Vec<QidianBook>, bool), String>),
    QidianBookLoaded(Result<(QidianBookResult, bool), String>),

    PlayUrlReady {
        platform: Platform,
        track_index: usize,
        title: String,
        quality: i32,
        result: Result<String, String>,
    },

    ConvertProgress(String),
    ConvertFinished(String),

    EnvCheckDone(EnvCheckReport),
    FfmpegDownloadProgress(String),
    FfmpegDownloadDone(Result<String, String>),
    UpdateCheckDone(Result<UpdateCheckInfo, String>),

    LocalLibraryScanned {
        file_count: usize,
        total_bytes: u64,
        cache_entries: usize,
        recent_files: Vec<(String, String, u64)>, // (name, album_folder, size_bytes)
    },

    CoverReady {
        platform: String,
        album_id: String,
        cover_url: String,
        local_path: PathBuf,
    },

    SpineImageReady {
        platform: String,
        album_id: String,
        #[allow(dead_code)]
        spine_url: String,
        local_path: PathBuf,
    },
}

pub struct Worker {
    tx: Sender<WorkerEvent>,
    rx: Receiver<WorkerEvent>,
    waker: Arc<Mutex<Option<Waker>>>,
    cache: Arc<Mutex<HashMap<String, Value>>>,
    download_controls: Arc<Mutex<HashMap<String, DownloadControl>>>,
}

impl Worker {
    pub fn new() -> Self {
        let (tx, rx) = channel();
        let cache = Arc::new(Mutex::new(load_search_cache()));
        Self {
            tx,
            rx,
            waker: Arc::new(Mutex::new(None)),
            cache,
            download_controls: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    fn register_album_control(&self, album_key: &str) -> DownloadControl {
        let ctrl = DownloadControl::new();
        if let Ok(mut map) = self.download_controls.lock() {
            map.insert(album_key.to_string(), ctrl.clone());
        }
        ctrl
    }

    pub fn toggle_album_download_pause(&self, album_key: &str) -> Option<bool> {
        if let Ok(map) = self.download_controls.lock() {
            if let Some(ctrl) = map.get(album_key) {
                if !ctrl.active.load(Ordering::Relaxed) || ctrl.cancelled.load(Ordering::Relaxed) {
                    return None;
                }
                let next = !ctrl.paused.load(Ordering::Relaxed);
                ctrl.paused.store(next, Ordering::Relaxed);
                return Some(next);
            }
        }
        None
    }

    pub fn stop_album_download(&self, album_key: &str) {
        if let Ok(map) = self.download_controls.lock() {
            if let Some(ctrl) = map.get(album_key) {
                ctrl.paused.store(false, Ordering::Relaxed);
                ctrl.cancelled.store(true, Ordering::Relaxed);
            }
        }
    }

    pub fn is_album_download_active(&self, album_key: &str) -> bool {
        if let Ok(map) = self.download_controls.lock() {
            if let Some(ctrl) = map.get(album_key) {
                return ctrl.active.load(Ordering::Relaxed) && !ctrl.cancelled.load(Ordering::Relaxed);
            }
        }
        false
    }

    pub fn is_album_download_paused(&self, album_key: &str) -> bool {
        if let Ok(map) = self.download_controls.lock() {
            if let Some(ctrl) = map.get(album_key) {
                return ctrl.active.load(Ordering::Relaxed)
                    && !ctrl.cancelled.load(Ordering::Relaxed)
                    && ctrl.paused.load(Ordering::Relaxed);
            }
        }
        false
    }

    pub fn set_waker(&self, waker: Waker) {
        if let Ok(mut guard) = self.waker.lock() {
            *guard = Some(waker);
        }
    }

    pub fn drain(&self) -> Vec<WorkerEvent> {
        let mut events = Vec::new();
        while let Ok(ev) = self.rx.try_recv() {
            events.push(ev);
        }
        events
    }

    fn emit(tx: &Sender<WorkerEvent>, waker: &Arc<Mutex<Option<Waker>>>, ev: WorkerEvent) {
        let _ = tx.send(ev);
        if let Ok(guard) = waker.lock() {
            if let Some(w) = guard.as_ref() {
                w.wake();
            }
        }
    }

    fn spawn<F>(&self, f: F)
    where
        F: FnOnce(Sender<WorkerEvent>, Arc<Mutex<Option<Waker>>>, Arc<Mutex<HashMap<String, Value>>>)
            + Send
            + 'static,
    {
        let tx = self.tx.clone();
        let waker = Arc::clone(&self.waker);
        let cache = Arc::clone(&self.cache);
        thread::spawn(move || f(tx, waker, cache));
    }

    pub fn save_config_async(&self, cfg: AppConfig) {
        thread::spawn(move || settings::save_config(&cfg));
    }

    pub fn save_download_history_async(&self, tasks: Vec<DownloadTaskRecord>) {
        thread::spawn(move || settings::save_download_history(&tasks));
    }

    // ------------------------------------------------------------------ //
    // 懒人听书
    // ------------------------------------------------------------------ //
    pub fn search_lrts(&self, cfg: AppConfig, keyword: String, force_refresh: bool) {
        let cache_key = format!("lrts\x1f{}", keyword.trim().to_lowercase());
        self.spawn(move |tx, waker, cache| {
            if force_refresh {
                if let Ok(mut c) = cache.lock() {
                    c.remove(&cache_key);
                    save_search_cache(&c);
                }
            } else if let Ok(c) = cache.lock() {
                if let Some(val) = c.get(&cache_key) {
                    if let Ok(items) = serde_json::from_value::<Vec<LrtsSearchItem>>(val.clone()) {
                        if !items.is_empty() {
                            Self::emit(&tx, &waker, WorkerEvent::LrtsSearchDone(Ok((items, true))));
                            return;
                        }
                    }
                }
            }

            let client = LrtsClient::new(cfg.lrts_cookie, cfg.lrts_mode, cfg.lrts_auth);
            let res = client.search(&keyword, 40);
            if let Ok(ref items) = res {
                if !items.is_empty() {
                    if let (Ok(mut c), Ok(v)) = (cache.lock(), serde_json::to_value(items)) {
                        c.insert(cache_key, v);
                        save_search_cache(&c);
                    }
                }
            }
            Self::emit(&tx, &waker, WorkerEvent::LrtsSearchDone(res.map(|items| (items, false))));
        });
    }

    pub fn load_album_lrts(&self, cfg: AppConfig, book_id: String, mode: LrtsLoadMode) {
        let cache_key = format!("lrts_album\x1f{}", book_id.trim());
        self.spawn(move |tx, waker, cache| {
            let cached_album = cache
                .lock()
                .ok()
                .and_then(|c| c.get(&cache_key).cloned())
                .and_then(|val| serde_json::from_value::<LrtsAlbumResult>(val).ok())
                .filter(|a| !a.tracks.is_empty());

            if mode == LrtsLoadMode::Cached {
                if let Some(album) = cached_album {
                    Self::emit(
                        &tx,
                        &waker,
                        WorkerEvent::LrtsAlbumLoaded(Ok((album, "（缓存）".into()))),
                    );
                    return;
                }
            }

            let client = LrtsClient::new(cfg.lrts_cookie, cfg.lrts_mode, cfg.lrts_auth);
            let res: Result<(LrtsAlbumResult, String), String> = match mode {
                LrtsLoadMode::Cached => client
                    .load_album(&book_id, false)
                    .map(|a| (a, String::new())),
                LrtsLoadMode::RefetchAll => client
                    .load_album(&book_id, true)
                    .map(|a| (a, "（全量重新获取）".into())),
                LrtsLoadMode::UpdateEpisodes => {
                    if let Some(mut base) = cached_album {
                        let old_count = base.tracks.len();
                        let start_page = (old_count / 60).max(1);
                        match client.load_album_from_page(&book_id, start_page, true) {
                            Ok(tail) => {
                                if base.album_title.trim().is_empty() && !tail.album_title.trim().is_empty() {
                                    base.album_title = tail.album_title;
                                }
                                if tail.total_sections > base.total_sections {
                                    base.total_sections = tail.total_sections;
                                }
                                let mut by_sec: HashMap<i64, crate::core::lrts_api::LrtsTrack> =
                                    base.tracks.into_iter().map(|t| (t.section, t)).collect();
                                for t in tail.tracks {
                                    by_sec.entry(t.section).or_insert(t);
                                }
                                let mut merged: Vec<_> = by_sec.into_values().collect();
                                merged.sort_by_key(|t| t.section);
                                let added = merged.len().saturating_sub(old_count);
                                base.tracks = merged;
                                let tag = if added > 0 {
                                    format!("（新增 {added} 集）")
                                } else {
                                    "（已是最新）".into()
                                };
                                Ok((base, tag))
                            }
                            Err(e) => Err(e),
                        }
                    } else {
                        client
                            .load_album(&book_id, true)
                            .map(|a| (a, "（无缓存，已全量获取）".into()))
                    }
                }
            };

            if let Ok((ref album, _)) = res {
                if !album.tracks.is_empty() {
                    if let (Ok(mut c), Ok(v)) = (cache.lock(), serde_json::to_value(album)) {
                        c.insert(cache_key, v);
                        save_search_cache(&c);
                    }
                }
            }
            Self::emit(&tx, &waker, WorkerEvent::LrtsAlbumLoaded(res));
        });
    }

    pub fn get_play_url_lrts(
        &self,
        cfg: AppConfig,
        track_id: String,
        res_id: String,
        section: i64,
        album_id: String,
        title: String,
        quality: i32,
        track_index: usize,
    ) {
        self.spawn(move |tx, waker, _| {
            let mode = cfg.lrts_mode.clone();
            // 在线试听始终优先非加密可直播音质（避免格式转换耗时）；批量下载仍按设置中的独立降级开关执行
            let auto_downgrade = true;
            let client = LrtsClient::new(cfg.lrts_cookie, cfg.lrts_mode, cfg.lrts_auth);
            let (result, resolved_q) = if mode == "app" {
                let req = LrtsSectionReq {
                    section,
                    res_id,
                    track_id,
                    name: title.clone(),
                    duration_sec: 0,
                };
                match client.app_batch_listen_path(&album_id, &[req], quality, 1, auto_downgrade) {
                    Ok(paths) if !paths.is_empty() && !paths[0].path.is_empty() => {
                        (Ok(paths[0].path.clone()), paths[0].quality)
                    }
                    Ok(_) => (Err("该章节没有可用的音质播放地址".into()), quality),
                    Err(e) => (Err(e), quality),
                }
            } else if mode == "wechat" {
                (
                    client.weapp_get_listen_path(&album_id, &res_id, section, &track_id, quality, auto_downgrade),
                    quality,
                )
            } else {
                (client.get_listen_path(&track_id, &album_id, 1, quality), quality)
            };

            let result = result.map_err(|mut err| {
                let lower = err.to_lowercase();
                if err.contains("status=118") || err.contains("请验证") {
                    err = "服务端返回 118：需要验证（不等同于 Token 过期）。请前往懒人听书 App 完成验证并刷新 App 认证参数。".into();
                } else if lower.contains("token expired")
                    || err.contains("token 过期")
                    || err.contains("token失效")
                    || err.contains("令牌过期")
                {
                    err = "Token 已过期或失效，请前往懒人听书 App 重新认证并更新 App 认证参数。".into();
                }
                if quality >= 2 {
                    err.push_str("；当前为高清/极致音质，可能是 MGG 加密或认证过期，请刷新 App 认证或切换标准音质。");
                }
                err
            });

            Self::emit(
                &tx,
                &waker,
                WorkerEvent::PlayUrlReady {
                    platform: Platform::Lrts,
                    track_index,
                    title,
                    quality: resolved_q,
                    result,
                },
            );
        });
    }

    pub fn download_batch_lrts(
        &self,
        cfg: AppConfig,
        album_id: String,
        album_title: String,
        sections: Vec<LrtsSectionReq>,
        quality: i32,
    ) {
        let pre_folder = if album_title.trim().is_empty() {
            album_id.clone()
        } else {
            album_title.clone()
        };
        let pre_album_key = album_download_key(Platform::Lrts, &pre_folder);
        let self_ctrl = self.register_album_control(&pre_album_key);
        self.spawn(move |tx, waker, _| {
            let _guard = AlbumControlGuard(self_ctrl.clone());
            if sections.is_empty() {
                Self::emit(&tx, &waker, WorkerEvent::LrtsDownloadFinished("章节列表为空".into()));
                return;
            }

            let mode = cfg.lrts_mode.clone();
            let delay_mode = cfg.lrts_download_delay.clone();
            let auto_downgrade = cfg.lrts_auto_downgrade;
            let target_fmt = normalize_download_format(&cfg.default_download_format);
            let folder_title = if album_title.trim().is_empty() {
                album_id.clone()
            } else {
                album_title.clone()
            };
            let album_key = album_download_key(Platform::Lrts, &folder_title);
            let ctrl = self_ctrl;
            let download_dir = resolve_download_dir(&cfg.save_dir, &folder_title);
            let _ = std::fs::create_dir_all(&download_dir);

            let mut client = LrtsClient::new(cfg.lrts_cookie, cfg.lrts_mode, cfg.lrts_auth);
            let total = sections.len();
            let ok_count = AtomicUsize::new(0);
            let attempted = AtomicUsize::new(0);
            let consecutive_failures = AtomicUsize::new(0);
            let failed_sections: Mutex<Vec<i64>> = Mutex::new(Vec::new());
            let has_delay = !delay_mode.is_empty() && delay_mode != "0";
            let concurrency = cfg.lrts_download_concurrency.clamp(1, 8);
            let chunk_size = if mode != "app" && has_delay && concurrency == 1 {
                1
            } else {
                concurrency.max(5)
            };

            for chunk in sections.chunks(chunk_size) {
                if ctrl.cancelled.load(Ordering::Relaxed) {
                    break;
                }
                let mut outer_paused = false;
                while ctrl.paused.load(Ordering::Relaxed) && !ctrl.cancelled.load(Ordering::Relaxed) {
                    outer_paused = true;
                    thread::sleep(std::time::Duration::from_millis(200));
                }
                if ctrl.cancelled.load(Ordering::Relaxed) {
                    break;
                }
                if outer_paused {
                    let fresh = settings::load_config();
                    client = LrtsClient::new(fresh.lrts_cookie, fresh.lrts_mode, fresh.lrts_auth);
                    consecutive_failures.store(0, Ordering::Relaxed);
                }
                let mut pending = Vec::new();
                for s in chunk {
                    let prefix = format!("{:04}", s.section);
                    let already = find_existing_with_prefix(&download_dir, &prefix, &s.name);
                    if already {
                        Self::emit(
                            &tx,
                            &waker,
                            WorkerEvent::LrtsTrackStatus {
                                section: s.section,
                                status: "已完成".into(),
                            },
                        );
                        ok_count.fetch_add(1, Ordering::Relaxed);
                    } else {
                        Self::emit(
                            &tx,
                            &waker,
                            WorkerEvent::LrtsTrackStatus {
                                section: s.section,
                                status: "下载中".into(),
                            },
                        );
                        pending.push(s.clone());
                    }
                }
                if pending.is_empty() {
                    continue;
                }
                let cur_attempted = attempted.load(Ordering::Relaxed);
                if cur_attempted > 0 && has_delay {
                    sleep_download_delay(&delay_mode, cur_attempted, &ctrl);
                }

                let paths = if mode == "app" {
                    match client.app_batch_listen_path(&album_id, &pending, quality, 1, auto_downgrade) {
                        Ok(p) => p,
                        Err(e) => {
                            logger::warn("worker", &format!("[批量下载] 获取地址失败：{e}"));
                            for s in &pending {
                                Self::emit(
                                    &tx,
                                    &waker,
                                    WorkerEvent::LrtsTrackStatus {
                                        section: s.section,
                                        status: "无权限".into(),
                                    },
                                );
                                if let Ok(mut fs) = failed_sections.lock() {
                                    fs.push(s.section);
                                }
                                record_consecutive_failure(
                                    &consecutive_failures,
                                    &ctrl,
                                    &album_key,
                                    &tx,
                                    &waker,
                                );
                            }
                            continue;
                        }
                    }
                } else {
                    let mut resolved = Vec::new();
                    for s in &pending {
                        let url_res = if mode == "wechat" {
                            client.weapp_get_listen_path(&album_id, &s.res_id, s.section, &s.track_id, quality, auto_downgrade)
                        } else {
                            client.get_listen_path(&s.track_id, &album_id, 1, quality)
                        };
                        match url_res {
                            Ok(path) => resolved.push(crate::core::lrts_api::LrtsListenPath {
                                section: s.section,
                                res_id: s.res_id.clone(),
                                path,
                                ekey: String::new(),
                                quality,
                            }),
                            Err(e) => {
                                logger::warn("worker", &format!("[批量下载] 第{}集获取地址失败：{e}", s.section));
                            }
                        }
                    }
                    resolved
                };

                let mut jobs: VecDeque<(usize, LrtsSectionReq, crate::core::lrts_api::LrtsListenPath)> =
                    VecDeque::new();
                for (idx_in_chunk, s) in pending.iter().enumerate() {
                    let Some(p) = paths.iter().find(|item| item.section == s.section) else {
                        Self::emit(
                            &tx,
                            &waker,
                            WorkerEvent::LrtsTrackStatus {
                                section: s.section,
                                status: "无权限".into(),
                            },
                        );
                        if let Ok(mut fs) = failed_sections.lock() {
                            fs.push(s.section);
                        }
                        attempted.fetch_add(1, Ordering::Relaxed);
                        record_consecutive_failure(
                            &consecutive_failures,
                            &ctrl,
                            &album_key,
                            &tx,
                            &waker,
                        );
                        continue;
                    };
                    jobs.push_back((idx_in_chunk, s.clone(), p.clone()));
                }
                if jobs.is_empty() {
                    continue;
                }

                let worker_count = concurrency.min(jobs.len()).max(1);
                let jobs_q = Mutex::new(jobs);
                thread::scope(|scope| {
                    for _ in 0..worker_count {
                        scope.spawn(|| {
                            loop {
                                if ctrl.cancelled.load(Ordering::Relaxed) {
                                    break;
                                }
                                while ctrl.paused.load(Ordering::Relaxed)
                                    && !ctrl.cancelled.load(Ordering::Relaxed)
                                {
                                    thread::sleep(std::time::Duration::from_millis(200));
                                }
                                if ctrl.cancelled.load(Ordering::Relaxed) {
                                    break;
                                }
                                let next_job = jobs_q.lock().ok().and_then(|mut q| q.pop_front());
                                let Some((idx_in_chunk, s, p)) = next_job else {
                                    break;
                                };

                                let ext = if !p.ekey.is_empty() {
                                    ".mgg"
                                } else if p.path.contains(".m4a") {
                                    ".m4a"
                                } else {
                                    ".mp3"
                                };
                                let clean_name = sanitize_name(&s.name, "");
                                let fname = if clean_name.is_empty() {
                                    format!("{:04}{ext}", p.section)
                                } else {
                                    format!("{:04} {clean_name}{ext}", p.section)
                                };
                                let dest = download_dir.join(fname);
                                if file_exists_non_empty(&dest) {
                                    Self::emit(
                                        &tx,
                                        &waker,
                                        WorkerEvent::LrtsTrackStatus {
                                            section: p.section,
                                            status: "已完成".into(),
                                        },
                                    );
                                    ok_count.fetch_add(1, Ordering::Relaxed);
                                    continue;
                                }

                                let step = attempted.fetch_add(1, Ordering::Relaxed);
                                if idx_in_chunk > 0 && mode == "app" && has_delay {
                                    sleep_download_delay(&delay_mode, step, &ctrl);
                                }
                                if ctrl.cancelled.load(Ordering::Relaxed) {
                                    break;
                                }
                                let lrts_q_label = match quality {
                                    2 => "高清音质",
                                    3 => "极致音质",
                                    _ => "标准音质",
                                };
                                let lrts_task_key = format!("lrts:{}:{}", album_id, p.section);
                                let lrts_track_title = if s.name.trim().is_empty() {
                                    format!("第 {:04} 集", p.section)
                                } else {
                                    s.name.clone()
                                };
                                Self::emit(
                                    &tx,
                                    &waker,
                                    WorkerEvent::DownloadTaskUpdate(DownloadTaskRecord {
                                        key: lrts_task_key.clone(),
                                        album_key: album_key.clone(),
                                        platform: Platform::Lrts,
                                        album_id: album_id.clone(),
                                        album_title: folder_title.clone(),
                                        track_id: s.track_id.clone(),
                                        res_id: s.res_id.clone(),
                                        section: p.section,
                                        duration_sec: s.duration_sec,
                                        quality,
                                        track_title: lrts_track_title.clone(),
                                        quality_label: lrts_q_label.into(),
                                        status: "下载中".into(),
                                        downloaded_bytes: 0,
                                        total_bytes: 0,
                                        error_msg: String::new(),
                                    }),
                                );
                                let mut last_reported = 0u64;
                                let tx_p = tx.clone();
                                let waker_p = Arc::clone(&waker);
                                let key_p = lrts_task_key.clone();
                                let akey_p = album_key.clone();
                                let aid_p = album_id.clone();
                                let album_p = folder_title.clone();
                                let tid_p = s.track_id.clone();
                                let rid_p = s.res_id.clone();
                                let sec_p = p.section;
                                let dur_p = s.duration_sec;
                                let title_p = lrts_track_title.clone();
                                let mut progress = |dl: u64, tot: u64| {
                                    if dl.saturating_sub(last_reported) >= 128 * 1024
                                        || (tot > 0 && dl >= tot)
                                    {
                                        last_reported = dl;
                                        Self::emit(
                                            &tx_p,
                                            &waker_p,
                                            WorkerEvent::DownloadTaskUpdate(DownloadTaskRecord {
                                                key: key_p.clone(),
                                                album_key: akey_p.clone(),
                                                platform: Platform::Lrts,
                                                album_id: aid_p.clone(),
                                                album_title: album_p.clone(),
                                                track_id: tid_p.clone(),
                                                res_id: rid_p.clone(),
                                                section: sec_p,
                                                duration_sec: dur_p,
                                                quality,
                                                track_title: title_p.clone(),
                                                quality_label: lrts_q_label.into(),
                                                status: "下载中".into(),
                                                downloaded_bytes: dl,
                                                total_bytes: tot,
                                                error_msg: String::new(),
                                            }),
                                        );
                                    }
                                };
                                let mut dl_res = download_file(
                                    &p.path,
                                    &dest,
                                    &[],
                                    Some(&ctrl.cancelled),
                                    Some(&mut progress),
                                );
                                for retry_idx in 1..=3usize {
                                    match &dl_res {
                                        Ok(_) => break,
                                        Err(e) if e == "已取消" || ctrl.cancelled.load(Ordering::Relaxed) => break,
                                        Err(e) => {
                                            logger::warn(
                                                "worker",
                                                &format!("懒人听书第 {} 集下载失败，准备第 {retry_idx}/3 次自动重试：{e}", p.section),
                                            );
                                            let retry_status = format!("重试 {retry_idx}/3");
                                            Self::emit(
                                                &tx,
                                                &waker,
                                                WorkerEvent::LrtsTrackStatus {
                                                    section: p.section,
                                                    status: retry_status.clone(),
                                                },
                                            );
                                            Self::emit(
                                                &tx,
                                                &waker,
                                                WorkerEvent::DownloadTaskUpdate(DownloadTaskRecord {
                                                    key: lrts_task_key.clone(),
                                                    album_key: album_key.clone(),
                                                    platform: Platform::Lrts,
                                                    album_id: album_id.clone(),
                                                    album_title: folder_title.clone(),
                                                    track_id: s.track_id.clone(),
                                                    res_id: s.res_id.clone(),
                                                    section: p.section,
                                                    duration_sec: s.duration_sec,
                                                    quality,
                                                    track_title: lrts_track_title.clone(),
                                                    quality_label: lrts_q_label.into(),
                                                    status: retry_status,
                                                    downloaded_bytes: 0,
                                                    total_bytes: 0,
                                                    error_msg: String::new(),
                                                }),
                                            );
                                            sleep_retry_backoff(retry_idx, &ctrl);
                                            if ctrl.cancelled.load(Ordering::Relaxed) {
                                                break;
                                            }
                                            dl_res = download_file(
                                                &p.path,
                                                &dest,
                                                &[],
                                                Some(&ctrl.cancelled),
                                                Some(&mut progress),
                                            );
                                        }
                                    }
                                }
                                match dl_res {
                                    Ok(bytes) => {
                                        let mut final_status = "已完成".to_string();
                                        let mut warn_msg = String::new();
                                        if target_fmt != "original" {
                                            let src_ext = dest
                                                .extension()
                                                .and_then(|e| e.to_str())
                                                .map(|s| s.to_ascii_lowercase())
                                                .unwrap_or_default();
                                            if src_ext != target_fmt {
                                                Self::emit(
                                                    &tx,
                                                    &waker,
                                                    WorkerEvent::LrtsTrackStatus {
                                                        section: p.section,
                                                        status: format!("转码 .{target_fmt}"),
                                                    },
                                                );
                                                let conv = Converter::with_format(
                                                    "192k",
                                                    "1.0",
                                                    target_fmt,
                                                );
                                                if let Err(e) = conv
                                                    .convert_file_with_options::<fn(&str)>(
                                                        &dest, None, true, None,
                                                    )
                                                {
                                                    logger::warn(
                                                        "worker",
                                                        &format!(
                                                            "懒人听书第 {} 集自动转码失败（已保留原文件）：{e}",
                                                            p.section
                                                        ),
                                                    );
                                                    final_status = "已完成(原格式)".into();
                                                    warn_msg = format!(
                                                        "已保存原文件，但转码 .{target_fmt} 失败：{e}"
                                                    );
                                                }
                                            }
                                        }
                                        ok_count.fetch_add(1, Ordering::Relaxed);
                                        consecutive_failures.store(0, Ordering::Relaxed);
                                        Self::emit(
                                            &tx,
                                            &waker,
                                            WorkerEvent::LrtsTrackStatus {
                                                section: p.section,
                                                status: final_status.clone(),
                                            },
                                        );
                                        Self::emit(
                                            &tx,
                                            &waker,
                                            WorkerEvent::DownloadTaskUpdate(DownloadTaskRecord {
                                                key: lrts_task_key,
                                                album_key: album_key.clone(),
                                                platform: Platform::Lrts,
                                                album_id: album_id.clone(),
                                                album_title: folder_title.clone(),
                                                track_id: s.track_id.clone(),
                                                res_id: s.res_id.clone(),
                                                section: p.section,
                                                duration_sec: s.duration_sec,
                                                quality,
                                                track_title: lrts_track_title,
                                                quality_label: lrts_q_label.into(),
                                                status: final_status,
                                                downloaded_bytes: bytes,
                                                total_bytes: bytes,
                                                error_msg: warn_msg,
                                            }),
                                        );
                                    }
                                    Err(e) => {
                                        let is_stopped =
                                            e == "已取消" || ctrl.cancelled.load(Ordering::Relaxed);
                                        if !is_stopped {
                                            logger::warn(
                                                "worker",
                                                &format!("下载第 {} 集失败：{e}", p.section),
                                            );
                                            if let Ok(mut fs) = failed_sections.lock() {
                                                fs.push(p.section);
                                            }
                                            record_consecutive_failure(
                                                &consecutive_failures,
                                                &ctrl,
                                                &album_key,
                                                &tx,
                                                &waker,
                                            );
                                        }
                                        Self::emit(
                                            &tx,
                                            &waker,
                                            WorkerEvent::LrtsTrackStatus {
                                                section: p.section,
                                                status: if is_stopped {
                                                    "已停止".into()
                                                } else {
                                                    "无权限".into()
                                                },
                                            },
                                        );
                                        Self::emit(
                                            &tx,
                                            &waker,
                                            WorkerEvent::DownloadTaskUpdate(DownloadTaskRecord {
                                                key: lrts_task_key,
                                                album_key: album_key.clone(),
                                                platform: Platform::Lrts,
                                                album_id: album_id.clone(),
                                                album_title: folder_title.clone(),
                                                track_id: s.track_id.clone(),
                                                res_id: s.res_id.clone(),
                                                section: p.section,
                                                duration_sec: s.duration_sec,
                                                quality,
                                                track_title: lrts_track_title,
                                                quality_label: lrts_q_label.into(),
                                                status: if is_stopped {
                                                    "已停止".into()
                                                } else {
                                                    "失败".into()
                                                },
                                                downloaded_bytes: 0,
                                                total_bytes: 0,
                                                error_msg: if is_stopped {
                                                    String::new()
                                                } else {
                                                    e
                                                },
                                            }),
                                        );
                                        if is_stopped {
                                            break;
                                        }
                                    }
                                }
                            }
                        });
                    }
                });
            }

            let ok_count = ok_count.load(Ordering::Relaxed);
            let failed_sections = failed_sections
                .into_inner()
                .unwrap_or_default();

            let q_name = match quality {
                2 => "高清",
                3 => "极致",
                _ => "标准",
            };
            let mut msg = format!("批量下载完成：{ok_count}/{total} 集（{q_name}音质）");
            if !failed_sections.is_empty() {
                let sample = failed_sections
                    .iter()
                    .take(8)
                    .map(|n| n.to_string())
                    .collect::<Vec<_>>()
                    .join(", ");
                msg.push_str(&format!("；失败集数：{sample}"));
                if quality >= 2 {
                    msg.push_str("。高清/极致音频可能为 MGG 加密格式，请刷新 App 认证或改用标准音质。");
                }
            }
            Self::emit(&tx, &waker, WorkerEvent::LrtsDownloadFinished(msg));
        });
    }

    // ------------------------------------------------------------------ //
    // 喜马拉雅
    // ------------------------------------------------------------------ //
    pub fn ximalaya_qr_generate(&self, pc_client: bool) {
        self.spawn(move |tx, waker, _| {
            let client = XimalayaClient::new(String::new());
            let res = client.qr_generate_with_mode(pc_client);
            Self::emit(&tx, &waker, WorkerEvent::XimalayaQrReady(res));
        });
    }

    pub fn ximalaya_qr_poll(
        &self,
        qr_id: String,
        pc_client: bool,
        device_cookie: String,
        cancel: Arc<AtomicBool>,
    ) {
        self.spawn(move |tx, waker, _| {
            let client = XimalayaClient::new(String::new());
            let mut last_status: Option<XimalayaQrStatus> = None;
            for _ in 0..120 {
                if cancel.load(Ordering::Relaxed) {
                    return;
                }
                thread::sleep(std::time::Duration::from_millis(1500));
                if cancel.load(Ordering::Relaxed) {
                    return;
                }
                match client.qr_check_with_mode(&qr_id, pc_client, &device_cookie) {
                    Ok(st) => {
                        let done = matches!(
                            st,
                            XimalayaQrStatus::Success { .. } | XimalayaQrStatus::Expired
                        );
                        if last_status.as_ref() != Some(&st) || done {
                            last_status = Some(st.clone());
                            Self::emit(&tx, &waker, WorkerEvent::XimalayaQrPolled(Ok(st)));
                        }
                        if done {
                            return;
                        }
                    }
                    Err(e) => {
                        Self::emit(&tx, &waker, WorkerEvent::XimalayaQrPolled(Err(e)));
                        return;
                    }
                }
            }
            if !cancel.load(Ordering::Relaxed) {
                Self::emit(
                    &tx,
                    &waker,
                    WorkerEvent::XimalayaQrPolled(Ok(XimalayaQrStatus::Expired)),
                );
            }
        });
    }

    #[allow(dead_code)]
    pub fn ximalaya_wechat_qr_generate(&self) {
        self.spawn(move |tx, waker, _| {
            let client = XimalayaClient::new(String::new());
            let res = client.wechat_qr_generate();
            Self::emit(&tx, &waker, WorkerEvent::XimalayaWeChatQrReady(res));
        });
    }

    #[allow(dead_code)]
    pub fn ximalaya_wechat_qr_poll(
        &self,
        uuid: String,
        redirect_uri: String,
        state: String,
        cancel: Arc<AtomicBool>,
    ) {
        self.spawn(move |tx, waker, _| {
            let client = XimalayaClient::new(String::new());
            let mut last_status: Option<XimalayaQrStatus> = None;
            for _ in 0..40 {
                if cancel.load(Ordering::Relaxed) {
                    return;
                }
                match client.wechat_qr_check(&uuid, &redirect_uri, &state) {
                    Ok(st) => {
                        if cancel.load(Ordering::Relaxed) {
                            return;
                        }
                        let done = matches!(
                            st,
                            XimalayaQrStatus::Success { .. } | XimalayaQrStatus::Expired
                        );
                        if last_status.as_ref() != Some(&st) || done {
                            last_status = Some(st.clone());
                            Self::emit(&tx, &waker, WorkerEvent::XimalayaQrPolled(Ok(st)));
                        }
                        if done {
                            return;
                        }
                        thread::sleep(std::time::Duration::from_millis(600));
                    }
                    Err(e) => {
                        if !cancel.load(Ordering::Relaxed) {
                            Self::emit(&tx, &waker, WorkerEvent::XimalayaQrPolled(Err(e)));
                        }
                        return;
                    }
                }
            }
            if !cancel.load(Ordering::Relaxed) {
                Self::emit(
                    &tx,
                    &waker,
                    WorkerEvent::XimalayaQrPolled(Ok(XimalayaQrStatus::Expired)),
                );
            }
        });
    }

    #[allow(dead_code)]
    pub fn ximalaya_fetch_thirdparty_url(&self, provider: XimalayaThirdParty) {
        self.spawn(move |tx, waker, _| {
            let client = XimalayaClient::new(String::new());
            let res = client
                .thirdparty_authorize_url(provider)
                .map(|url| (provider.label().to_string(), url));
            Self::emit(&tx, &waker, WorkerEvent::XimalayaThirdPartyUrlReady(res));
        });
    }

    pub fn ximalaya_verify_login(&self, cfg: AppConfig) {
        self.spawn(move |tx, waker, _| {
            let client = XimalayaClient::from_config(
                &cfg.ximalaya_cookie,
                &cfg.ximalaya_mode,
                &cfg.ximalaya_auth,
            );
            let res = client.fetch_current_user_nickname();
            Self::emit(&tx, &waker, WorkerEvent::XimalayaNicknameVerified(res));
        });
    }

    pub fn search_ximalaya(
        &self,
        cfg: AppConfig,
        keyword: String,
        force_refresh: bool,
        guest_only: bool,
    ) {
        let mode_tag = if guest_only || (cfg.ximalaya_cookie.trim().is_empty() && cfg.ximalaya_auth.is_empty()) {
            "guest"
        } else if cfg.ximalaya_mode == "pc_client" {
            "pc_auth"
        } else {
            "auth"
        };
        let cache_key = format!("ximalaya_search_v2\x1f{mode_tag}\x1f{}", keyword.trim().to_lowercase());
        self.spawn(move |tx, waker, cache| {
            if !force_refresh {
                if let Ok(guard) = cache.lock() {
                    if let Some(val) = guard.get(&cache_key) {
                        if let Ok(items) = serde_json::from_value::<Vec<XimalayaSearchItem>>(val.clone()) {
                            Self::emit(&tx, &waker, WorkerEvent::XimalayaSearchDone(Ok((items, true))));
                            return;
                        }
                    }
                }
            }
            let client = if guest_only {
                XimalayaClient::new(String::new())
            } else {
                XimalayaClient::from_config(
                    &cfg.ximalaya_cookie,
                    &cfg.ximalaya_mode,
                    &cfg.ximalaya_auth,
                )
            };
            let res = client.search_albums(&keyword, 1, 20).map(|items| {
                if let Ok(val) = serde_json::to_value(&items) {
                    if let Ok(mut guard) = cache.lock() {
                        guard.insert(cache_key, val);
                        save_search_cache(&guard);
                    }
                }
                (items, false)
            });
            Self::emit(&tx, &waker, WorkerEvent::XimalayaSearchDone(res));
        });
    }

    pub fn parse_ximalaya_album(&self, cfg: AppConfig, url_or_id: String, mode: XimalayaLoadMode) {
        let cache_key = format!("ximalaya_v3\x1f{}", url_or_id.trim().to_lowercase());
        self.spawn(move |tx, waker, cache| {
            let cached_album = if let Ok(c) = cache.lock() {
                c.get(&cache_key)
                    .and_then(|v| serde_json::from_value::<XimalayaAlbumResult>(v.clone()).ok())
            } else {
                None
            };

            if mode == XimalayaLoadMode::Cached {
                if let Some(album) = cached_album {
                    Self::emit(
                        &tx,
                        &waker,
                        WorkerEvent::XimalayaAlbumLoaded(Ok((album, "（缓存）".into()))),
                    );
                    return;
                }
            }

            let client = XimalayaClient::from_config(
                &cfg.ximalaya_cookie,
                &cfg.ximalaya_mode,
                &cfg.ximalaya_auth,
            );

            let res: Result<(XimalayaAlbumResult, String), String> = match mode {
                XimalayaLoadMode::Cached => {
                    // 默认首次点开只读取第 1 页（30 集）
                    client.parse_album(&url_or_id).map(|a| (a, String::new()))
                }
                XimalayaLoadMode::UpdateEpisodes => {
                    if let Some(mut base) = cached_album {
                        let start_page = (base.tracks.len() / 30).max(1);
                        let mut existing_ids: std::collections::HashSet<String> =
                            base.tracks.iter().map(|t| t.id.clone()).collect();
                        match client.parse_album_with_pages(&url_or_id, start_page, 200) {
                            Ok(more) => {
                                let mut added = 0usize;
                                for t in more.tracks {
                                    if existing_ids.insert(t.id.clone()) {
                                        base.tracks.push(t);
                                        added += 1;
                                    }
                                }
                                if base.title.is_empty() {
                                    base.title = more.title;
                                }
                                if base.cover.is_empty() {
                                    base.cover = more.cover;
                                }
                                if base.intro.is_empty() {
                                    base.intro = more.intro;
                                }
                                let tag = if added > 0 {
                                    format!("（已更新 +{added} 集）")
                                } else {
                                    "（已是最新）".to_string()
                                };
                                Ok((base, tag))
                            }
                            Err(e) => Err(e),
                        }
                    } else {
                        client
                            .parse_album_all(&url_or_id)
                            .map(|a| (a, "（已更新全部）".into()))
                    }
                }
                XimalayaLoadMode::RefetchAll => {
                    if let Ok(mut c) = cache.lock() {
                        c.remove(&cache_key);
                        save_search_cache(&c);
                    }
                    client
                        .parse_album_all(&url_or_id)
                        .map(|a| (a, "（已全量重新获取）".into()))
                }
            };

            if let Ok((ref album, _)) = res {
                if let (Ok(mut c), Ok(v)) = (cache.lock(), serde_json::to_value(album)) {
                    c.insert(cache_key, v);
                    save_search_cache(&c);
                }
            }
            Self::emit(&tx, &waker, WorkerEvent::XimalayaAlbumLoaded(res));
        });
    }

    pub fn get_play_url_ximalaya(
        &self,
        cfg: AppConfig,
        track_id: String,
        title: String,
        quality: i32,
        track_index: usize,
    ) {
        self.spawn(move |tx, waker, _| {
            let tmp_dir = settings::tmp_play_dir_with_custom(&cfg.cache_dir);
            let clean_id = sanitize_name(&track_id, "track");
            // 若 tmp 目录已存在转换/缓冲好的 m4a/mp3，直接秒播
            for ext in ["m4a", "mp3"] {
                let cached = tmp_dir.join(format!("xm_{clean_id}.{ext}"));
                if file_exists_non_empty(&cached) {
                    Self::emit(
                        &tx,
                        &waker,
                        WorkerEvent::PlayUrlReady {
                            platform: Platform::Ximalaya,
                            track_index,
                            title,
                            quality,
                            result: Ok(cached.to_string_lossy().to_string()),
                        },
                    );
                    return;
                }
            }

            let client = XimalayaClient::from_config(
                &cfg.ximalaya_cookie,
                &cfg.ximalaya_mode,
                &cfg.ximalaya_auth,
            );
            // 先尝试获取非加密音质，若失败再尝试不降级获取（含 .xm 等格式，随后交由 FFmpeg 转 m4a）
            let url_res = client
                .get_track_url(&track_id, quality, true)
                .or_else(|_| client.get_track_url(&track_id, quality, false));

            let result = match url_res {
                Ok(url) => {
                    let url_path = url.split('?').next().unwrap_or(&url).to_ascii_lowercase();
                    let ext = if url_path.ends_with(".xm") {
                        "xm"
                    } else if url_path.ends_with(".flac") {
                        "flac"
                    } else if url_path.ends_with(".mp3") {
                        "mp3"
                    } else {
                        "m4a"
                    };
                    let raw_dest = tmp_dir.join(format!("xm_{clean_id}.{ext}"));
                    let dl_headers = vec![
                        (
                            "User-Agent".to_string(),
                            crate::core::ximalaya_api::PC_CLIENT_UA.to_string(),
                        ),
                        ("Referer".to_string(), "https://www.ximalaya.com/".to_string()),
                    ];
                    Self::emit(
                        &tx,
                        &waker,
                        WorkerEvent::XimalayaPlayStatus(format!("正在缓冲喜马拉雅音频：{title}...")),
                    );
                    match download_file(&url, &raw_dest, &dl_headers, None, None) {
                        Ok(_) => {
                            let final_res = if ext == "xm" || ext == "flac" {
                                Self::emit(
                                    &tx,
                                    &waker,
                                    WorkerEvent::XimalayaPlayStatus(format!(
                                        "正在转换格式（{} → M4A）：{title}...",
                                        ext.to_ascii_uppercase()
                                    )),
                                );
                                let conv = Converter::with_format("192k", "1.0", "m4a");
                                match conv.convert_file_with_options::<fn(&str)>(
                                    &raw_dest,
                                    Some(&tmp_dir),
                                    true,
                                    None,
                                ) {
                                    Ok(m4a_path) => Ok(m4a_path.to_string_lossy().to_string()),
                                    Err(e) => {
                                        let _ = std::fs::remove_file(&raw_dest);
                                        Err(format!(
                                            "音频格式转换失败（若为加密 XM 请开启降级或检查「设置 → 环境检测」中的 FFmpeg）：{e}"
                                        ))
                                    }
                                }
                            } else {
                                Ok(raw_dest.to_string_lossy().to_string())
                            };
                            cleanup_old_tmp_files(&tmp_dir, 30);
                            final_res
                        }
                        Err(e) => Err(format!("缓冲喜马拉雅音频失败：{e}")),
                    }
                }
                Err(e) => Err(e),
            };

            Self::emit(
                &tx,
                &waker,
                WorkerEvent::PlayUrlReady {
                    platform: Platform::Ximalaya,
                    track_index,
                    title,
                    quality,
                    result,
                },
            );
        });
    }

    pub fn download_ximalaya_tracks(
        &self,
        cfg: AppConfig,
        album_title: String,
        tracks: Vec<(usize, String, String, u64)>, // (index_1based, track_id, title, duration_sec)
        quality: i32,
    ) {
        let album_key = album_download_key(Platform::Ximalaya, &album_title);
        let ctrl = self.register_album_control(&album_key);
        self.spawn(move |tx, waker, _| {
            let _guard = AlbumControlGuard(ctrl.clone());
            let delay_mode = cfg.ximalaya_download_delay.clone();
            let auto_downgrade = cfg.ximalaya_auto_downgrade;
            let target_fmt = normalize_download_format(&cfg.default_download_format);
            let has_delay = !delay_mode.is_empty() && delay_mode != "0";
            let download_dir = resolve_download_dir(&cfg.save_dir, &album_title);
            let _ = std::fs::create_dir_all(&download_dir);
            let q_label = match quality {
                1 => "标准音质",
                2 => "高清音质",
                3 => "超高音质",
                _ => "无损音质",
            };
            let dl_headers = vec![
                (
                    "User-Agent".to_string(),
                    crate::core::ximalaya_api::PC_CLIENT_UA.to_string(),
                ),
                ("Referer".to_string(), "https://www.ximalaya.com/".to_string()),
            ];
            let total = tracks.len();
            let concurrency = cfg
                .ximalaya_download_concurrency
                .clamp(1, 8)
                .min(total.max(1));
            let ok = AtomicUsize::new(0);
            let attempted = AtomicUsize::new(0);
            let consecutive_failures = AtomicUsize::new(0);
            let fail_reasons: Mutex<Vec<String>> = Mutex::new(Vec::new());
            let queue = Mutex::new(VecDeque::from(tracks));
            let xm_cookie = cfg.ximalaya_cookie.clone();
            let xm_mode = cfg.ximalaya_mode.clone();
            let xm_auth = cfg.ximalaya_auth.clone();

            thread::scope(|scope| {
                for _ in 0..concurrency {
                    scope.spawn(|| {
                        let mut client = XimalayaClient::from_config(&xm_cookie, &xm_mode, &xm_auth);
                        loop {
                            if ctrl.cancelled.load(Ordering::Relaxed) {
                                break;
                            }
                            let mut was_paused = false;
                            while ctrl.paused.load(Ordering::Relaxed)
                                && !ctrl.cancelled.load(Ordering::Relaxed)
                            {
                                was_paused = true;
                                thread::sleep(std::time::Duration::from_millis(200));
                            }
                            if ctrl.cancelled.load(Ordering::Relaxed) {
                                break;
                            }
                            if was_paused {
                                let fresh = settings::load_config();
                                client = XimalayaClient::from_config(
                                    &fresh.ximalaya_cookie,
                                    &fresh.ximalaya_mode,
                                    &fresh.ximalaya_auth,
                                );
                                consecutive_failures.store(0, Ordering::Relaxed);
                            }
                            let next_item = queue.lock().ok().and_then(|mut q| q.pop_front());
                            let Some((idx, track_id, title, duration_sec)) = next_item else {
                                break;
                            };
                            let prefix = format!("{idx:04}");
                            if find_existing_with_prefix(&download_dir, &prefix, &title) {
                                ok.fetch_add(1, Ordering::Relaxed);
                                consecutive_failures.store(0, Ordering::Relaxed);
                                Self::emit(
                                    &tx,
                                    &waker,
                                    WorkerEvent::XimalayaTrackStatus {
                                        track_id,
                                        status: "已完成".into(),
                                    },
                                );
                                continue;
                            }
                            let task_key = format!("xm:{track_id}");
                            let step = attempted.fetch_add(1, Ordering::Relaxed);
                            if step > 0 && has_delay {
                                sleep_download_delay(&delay_mode, step, &ctrl);
                            }
                            if ctrl.cancelled.load(Ordering::Relaxed) {
                                break;
                            }
                            Self::emit(
                                &tx,
                                &waker,
                                WorkerEvent::XimalayaTrackStatus {
                                    track_id: track_id.clone(),
                                    status: "下载中".into(),
                                },
                            );
                            Self::emit(
                                &tx,
                                &waker,
                                WorkerEvent::DownloadTaskUpdate(DownloadTaskRecord {
                                    key: task_key.clone(),
                                    album_key: album_key.clone(),
                                    platform: Platform::Ximalaya,
                                    album_id: String::new(),
                                    album_title: album_title.clone(),
                                    track_id: track_id.clone(),
                                    res_id: String::new(),
                                    section: idx as i64,
                                    duration_sec,
                                    quality,
                                    track_title: title.clone(),
                                    quality_label: q_label.into(),
                                    status: "下载中".into(),
                                    downloaded_bytes: 0,
                                    total_bytes: 0,
                                    error_msg: String::new(),
                                }),
                            );
                            let mut url_res = client.get_track_url(&track_id, quality, auto_downgrade);
                            for retry_idx in 1..=3usize {
                                match &url_res {
                                    Ok(_) => break,
                                    Err(_) if ctrl.cancelled.load(Ordering::Relaxed) => break,
                                    Err(e) => {
                                        logger::warn(
                                            "worker",
                                            &format!("喜马拉雅获取链接失败 {track_id}，准备第 {retry_idx}/3 次自动重试：{e}"),
                                        );
                                        let retry_status = format!("重试 {retry_idx}/3");
                                        Self::emit(
                                            &tx,
                                            &waker,
                                            WorkerEvent::XimalayaTrackStatus {
                                                track_id: track_id.clone(),
                                                status: retry_status.clone(),
                                            },
                                        );
                                        Self::emit(
                                            &tx,
                                            &waker,
                                            WorkerEvent::DownloadTaskUpdate(DownloadTaskRecord {
                                                key: task_key.clone(),
                                                album_key: album_key.clone(),
                                                platform: Platform::Ximalaya,
                                                album_id: String::new(),
                                                album_title: album_title.clone(),
                                                track_id: track_id.clone(),
                                                res_id: String::new(),
                                                section: idx as i64,
                                                duration_sec,
                                                quality,
                                                track_title: title.clone(),
                                                quality_label: q_label.into(),
                                                status: retry_status,
                                                downloaded_bytes: 0,
                                                total_bytes: 0,
                                                error_msg: String::new(),
                                            }),
                                        );
                                        sleep_retry_backoff(retry_idx, &ctrl);
                                        if ctrl.cancelled.load(Ordering::Relaxed) {
                                            break;
                                        }
                                        url_res = client.get_track_url(&track_id, quality, auto_downgrade);
                                    }
                                }
                            }
                            let url = match url_res {
                                Ok(u) => u,
                                Err(e) => {
                                    logger::warn(
                                        "worker",
                                        &format!("喜马拉雅获取链接失败 {track_id}：{e}"),
                                    );
                                    if let Ok(mut fr) = fail_reasons.lock() {
                                        if fr.len() < 3 {
                                            fr.push(format!("{title}（{e}）"));
                                        }
                                    }
                                    record_consecutive_failure(
                                        &consecutive_failures,
                                        &ctrl,
                                        &album_key,
                                        &tx,
                                        &waker,
                                    );
                                    Self::emit(
                                        &tx,
                                        &waker,
                                        WorkerEvent::XimalayaTrackStatus {
                                            track_id: track_id.clone(),
                                            status: "失败".into(),
                                        },
                                    );
                                    Self::emit(
                                        &tx,
                                        &waker,
                                        WorkerEvent::DownloadTaskUpdate(DownloadTaskRecord {
                                            key: task_key,
                                            album_key: album_key.clone(),
                                            platform: Platform::Ximalaya,
                                            album_id: String::new(),
                                            album_title: album_title.clone(),
                                            track_id,
                                            res_id: String::new(),
                                            section: idx as i64,
                                            duration_sec,
                                            quality,
                                            track_title: title,
                                            quality_label: q_label.into(),
                                            status: "失败".into(),
                                            downloaded_bytes: 0,
                                            total_bytes: 0,
                                            error_msg: e,
                                        }),
                                    );
                                    continue;
                                }
                            };
                            let url_path = url.split('?').next().unwrap_or(&url).to_ascii_lowercase();
                            let ext = if url_path.ends_with(".xm") {
                                ".xm"
                            } else if url_path.ends_with(".flac") {
                                ".flac"
                            } else if url_path.ends_with(".mp3") {
                                ".mp3"
                            } else {
                                ".m4a"
                            };
                            let clean = sanitize_name(&title, &track_id);
                            let final_ext = if target_fmt != "original" {
                                format!(".{target_fmt}")
                            } else {
                                ext.to_string()
                            };
                            let final_dest = download_dir.join(format!("{idx:04} {clean}{final_ext}"));
                            let dest = download_dir.join(format!("{idx:04} {clean}{ext}"));
                            if file_exists_non_empty(&final_dest)
                                || (target_fmt == "original" && file_exists_non_empty(&dest))
                            {
                                let existing_len = std::fs::metadata(&final_dest)
                                    .or_else(|_| std::fs::metadata(&dest))
                                    .map(|m| m.len())
                                    .unwrap_or(0);
                                ok.fetch_add(1, Ordering::Relaxed);
                                consecutive_failures.store(0, Ordering::Relaxed);
                                Self::emit(
                                    &tx,
                                    &waker,
                                    WorkerEvent::XimalayaTrackStatus {
                                        track_id: track_id.clone(),
                                        status: "已完成".into(),
                                    },
                                );
                                Self::emit(
                                    &tx,
                                    &waker,
                                    WorkerEvent::DownloadTaskUpdate(DownloadTaskRecord {
                                        key: task_key,
                                        album_key: album_key.clone(),
                                        platform: Platform::Ximalaya,
                                        album_id: String::new(),
                                        album_title: album_title.clone(),
                                        track_id,
                                        res_id: String::new(),
                                        section: idx as i64,
                                        duration_sec,
                                        quality,
                                        track_title: title,
                                        quality_label: q_label.into(),
                                        status: "已完成（已存在）".into(),
                                        downloaded_bytes: existing_len,
                                        total_bytes: existing_len,
                                        error_msg: String::new(),
                                    }),
                                );
                                continue;
                            }
                            let mut last_reported = 0u64;
                            let tx_p = tx.clone();
                            let waker_p = Arc::clone(&waker);
                            let key_p = task_key.clone();
                            let akey_p = album_key.clone();
                            let album_p = album_title.clone();
                            let tid_p = track_id.clone();
                            let title_p = title.clone();
                            let mut progress = |dl: u64, tot: u64| {
                                if dl.saturating_sub(last_reported) >= 128 * 1024
                                    || (tot > 0 && dl >= tot)
                                {
                                    last_reported = dl;
                                    Self::emit(
                                        &tx_p,
                                        &waker_p,
                                        WorkerEvent::DownloadTaskUpdate(DownloadTaskRecord {
                                            key: key_p.clone(),
                                            album_key: akey_p.clone(),
                                            platform: Platform::Ximalaya,
                                            album_id: String::new(),
                                            album_title: album_p.clone(),
                                            track_id: tid_p.clone(),
                                            res_id: String::new(),
                                            section: idx as i64,
                                            duration_sec,
                                            quality,
                                            track_title: title_p.clone(),
                                            quality_label: q_label.into(),
                                            status: "下载中".into(),
                                            downloaded_bytes: dl,
                                            total_bytes: tot,
                                            error_msg: String::new(),
                                        }),
                                    );
                                }
                            };
                            let mut xm_dl_res = download_file(
                                &url,
                                &dest,
                                &dl_headers,
                                Some(&ctrl.cancelled),
                                Some(&mut progress),
                            );
                            for retry_idx in 1..=3usize {
                                match &xm_dl_res {
                                    Ok(_) => break,
                                    Err(e) if e == "已取消" || ctrl.cancelled.load(Ordering::Relaxed) => break,
                                    Err(e) => {
                                        logger::warn(
                                            "worker",
                                            &format!("喜马拉雅下载失败 {track_id}，准备第 {retry_idx}/3 次自动重试：{e}"),
                                        );
                                        let retry_status = format!("重试 {retry_idx}/3");
                                        Self::emit(
                                            &tx,
                                            &waker,
                                            WorkerEvent::XimalayaTrackStatus {
                                                track_id: track_id.clone(),
                                                status: retry_status.clone(),
                                            },
                                        );
                                        Self::emit(
                                            &tx,
                                            &waker,
                                            WorkerEvent::DownloadTaskUpdate(DownloadTaskRecord {
                                                key: task_key.clone(),
                                                album_key: album_key.clone(),
                                                platform: Platform::Ximalaya,
                                                album_id: String::new(),
                                                album_title: album_title.clone(),
                                                track_id: track_id.clone(),
                                                res_id: String::new(),
                                                section: idx as i64,
                                                duration_sec,
                                                quality,
                                                track_title: title.clone(),
                                                quality_label: q_label.into(),
                                                status: retry_status,
                                                downloaded_bytes: 0,
                                                total_bytes: 0,
                                                error_msg: String::new(),
                                            }),
                                        );
                                        sleep_retry_backoff(retry_idx, &ctrl);
                                        if ctrl.cancelled.load(Ordering::Relaxed) {
                                            break;
                                        }
                                        xm_dl_res = download_file(
                                            &url,
                                            &dest,
                                            &dl_headers,
                                            Some(&ctrl.cancelled),
                                            Some(&mut progress),
                                        );
                                    }
                                }
                            }
                            match xm_dl_res {
                                Ok(bytes) => {
                                    let mut final_status = "已完成".to_string();
                                    let mut warn_msg = String::new();
                                    if target_fmt != "original" {
                                        let src_ext = dest
                                            .extension()
                                            .and_then(|e| e.to_str())
                                            .map(|s| s.to_ascii_lowercase())
                                            .unwrap_or_default();
                                        if src_ext != target_fmt && src_ext != "xm" {
                                            Self::emit(
                                                &tx,
                                                &waker,
                                                WorkerEvent::XimalayaTrackStatus {
                                                    track_id: track_id.clone(),
                                                    status: format!("转码 .{target_fmt}"),
                                                },
                                            );
                                            Self::emit(
                                                &tx,
                                                &waker,
                                                WorkerEvent::DownloadTaskUpdate(DownloadTaskRecord {
                                                    key: task_key.clone(),
                                                    album_key: album_key.clone(),
                                                    platform: Platform::Ximalaya,
                                                    album_id: String::new(),
                                                    album_title: album_title.clone(),
                                                    track_id: track_id.clone(),
                                                    res_id: String::new(),
                                                    section: idx as i64,
                                                    duration_sec,
                                                    quality,
                                                    track_title: title.clone(),
                                                    quality_label: q_label.into(),
                                                    status: format!("转码 .{target_fmt}"),
                                                    downloaded_bytes: bytes,
                                                    total_bytes: bytes,
                                                    error_msg: String::new(),
                                                }),
                                            );
                                            let conv =
                                                Converter::with_format("192k", "1.0", target_fmt);
                                            if let Err(e) = conv
                                                .convert_file_with_options::<fn(&str)>(
                                                    &dest, None, true, None,
                                                )
                                            {
                                                logger::warn(
                                                    "worker",
                                                    &format!(
                                                        "喜马拉雅自动转码失败 {track_id}（已保留原文件）：{e}"
                                                    ),
                                                );
                                                final_status = "已完成(原格式)".into();
                                                warn_msg = format!(
                                                    "已保存原文件，但转码 .{target_fmt} 失败：{e}"
                                                );
                                            }
                                        }
                                    }
                                    ok.fetch_add(1, Ordering::Relaxed);
                                    consecutive_failures.store(0, Ordering::Relaxed);
                                    Self::emit(
                                        &tx,
                                        &waker,
                                        WorkerEvent::XimalayaTrackStatus {
                                            track_id: track_id.clone(),
                                            status: final_status.clone(),
                                        },
                                    );
                                    Self::emit(
                                        &tx,
                                        &waker,
                                        WorkerEvent::DownloadTaskUpdate(DownloadTaskRecord {
                                            key: task_key,
                                            album_key: album_key.clone(),
                                            platform: Platform::Ximalaya,
                                            album_id: String::new(),
                                            album_title: album_title.clone(),
                                            track_id,
                                            res_id: String::new(),
                                            section: idx as i64,
                                            duration_sec,
                                            quality,
                                            track_title: title,
                                            quality_label: q_label.into(),
                                            status: final_status,
                                            downloaded_bytes: bytes,
                                            total_bytes: bytes,
                                            error_msg: warn_msg,
                                        }),
                                    );
                                }
                                Err(e) => {
                                    let is_stopped =
                                        e == "已取消" || ctrl.cancelled.load(Ordering::Relaxed);
                                    if !is_stopped {
                                        logger::warn(
                                            "worker",
                                            &format!("喜马拉雅下载失败 {track_id}：{e}"),
                                        );
                                        if let Ok(mut fr) = fail_reasons.lock() {
                                            if fr.len() < 3 {
                                                fr.push(format!("{title}（{e}）"));
                                            }
                                        }
                                        record_consecutive_failure(
                                            &consecutive_failures,
                                            &ctrl,
                                            &album_key,
                                            &tx,
                                            &waker,
                                        );
                                    }
                                    Self::emit(
                                        &tx,
                                        &waker,
                                        WorkerEvent::XimalayaTrackStatus {
                                            track_id: track_id.clone(),
                                            status: if is_stopped {
                                                "已停止".into()
                                            } else {
                                                "失败".into()
                                            },
                                        },
                                    );
                                    Self::emit(
                                        &tx,
                                        &waker,
                                        WorkerEvent::DownloadTaskUpdate(DownloadTaskRecord {
                                            key: task_key,
                                            album_key: album_key.clone(),
                                            platform: Platform::Ximalaya,
                                            album_id: String::new(),
                                            album_title: album_title.clone(),
                                            track_id,
                                            res_id: String::new(),
                                            section: idx as i64,
                                            duration_sec,
                                            quality,
                                            track_title: title,
                                            quality_label: q_label.into(),
                                            status: if is_stopped {
                                                "已停止".into()
                                            } else {
                                                "失败".into()
                                            },
                                            downloaded_bytes: 0,
                                            total_bytes: 0,
                                            error_msg: if is_stopped {
                                                String::new()
                                            } else {
                                                e
                                            },
                                        }),
                                    );
                                    if is_stopped {
                                        break;
                                    }
                                }
                            }
                        }
                    });
                }
            });
            let ok = ok.load(Ordering::Relaxed);
            let fail_reasons = fail_reasons.into_inner().unwrap_or_default();
            let summary = if ctrl.cancelled.load(Ordering::Relaxed) {
                format!("喜马拉雅下载已停止：已完成 {ok}/{total} 集")
            } else if fail_reasons.is_empty() {
                format!("喜马拉雅下载完成：{ok}/{total} 集")
            } else {
                format!(
                    "喜马拉雅下载完成：{ok}/{total} 集；失败原因：{}",
                    fail_reasons.join("；")
                )
            };
            Self::emit(&tx, &waker, WorkerEvent::XimalayaDownloadFinished(summary));
        });
    }

    // ------------------------------------------------------------------ //
    // 起点听书
    // ------------------------------------------------------------------ //
    pub fn search_qidian(&self, cfg: AppConfig, keyword: String, force_refresh: bool) {
        let cache_key = format!("qidian\x1f{}", keyword.trim().to_lowercase());
        self.spawn(move |tx, waker, cache| {
            if force_refresh {
                if let Ok(mut c) = cache.lock() {
                    c.remove(&cache_key);
                    save_search_cache(&c);
                }
            } else if let Ok(c) = cache.lock() {
                if let Some(val) = c.get(&cache_key) {
                    if let Ok(books) = serde_json::from_value::<Vec<QidianBook>>(val.clone()) {
                        Self::emit(&tx, &waker, WorkerEvent::QidianSearchDone(Ok((books, true))));
                        return;
                    }
                }
            }

            let client = QidianClient::with_auth(cfg.qidian_cookie, cfg.qidian_mode, cfg.qidian_auth);
            let res = client.search(&keyword, 1, 50);
            if let Ok(ref books) = res {
                if let (Ok(mut c), Ok(v)) = (cache.lock(), serde_json::to_value(books)) {
                    c.insert(cache_key, v);
                    save_search_cache(&c);
                }
            }
            Self::emit(&tx, &waker, WorkerEvent::QidianSearchDone(res.map(|b| (b, false))));
        });
    }

    pub fn load_book_qidian(&self, cfg: AppConfig, adid: String) {
        let cache_key = format!("qidian_book\x1f{}", adid.trim());
        self.spawn(move |tx, waker, cache| {
            if let Ok(c) = cache.lock() {
                if let Some(val) = c.get(&cache_key) {
                    if let Ok(book) = serde_json::from_value::<QidianBookResult>(val.clone()) {
                        Self::emit(&tx, &waker, WorkerEvent::QidianBookLoaded(Ok((book, true))));
                        return;
                    }
                }
            }

            let client = QidianClient::with_auth(cfg.qidian_cookie, cfg.qidian_mode, cfg.qidian_auth);
            let res = client.load_book(&adid);
            if let Ok(ref book) = res {
                if let (Ok(mut c), Ok(v)) = (cache.lock(), serde_json::to_value(book)) {
                    c.insert(cache_key, v);
                    save_search_cache(&c);
                }
            }
            Self::emit(&tx, &waker, WorkerEvent::QidianBookLoaded(res.map(|b| (b, false))));
        });
    }

    pub fn get_play_url_qidian(
        &self,
        cfg: AppConfig,
        adid: String,
        acid: String,
        title: String,
        chapter_index: usize,
    ) {
        self.spawn(move |tx, waker, _| {
            let client = QidianClient::with_auth(cfg.qidian_cookie, cfg.qidian_mode, cfg.qidian_auth);
            // 在线试听始终优先非加密可直播音质
            let result = client.play_url(&adid, &acid, true);
            Self::emit(
                &tx,
                &waker,
                WorkerEvent::PlayUrlReady {
                    platform: Platform::Qidian,
                    track_index: chapter_index,
                    title,
                    quality: 1,
                    result,
                },
            );
        });
    }

    // ------------------------------------------------------------------ //
    // FFmpeg 音频格式转换
    // ------------------------------------------------------------------ //
    pub fn convert_folder(
        &self,
        folder: PathBuf,
        out_dir: Option<PathBuf>,
        target_format: String,
        bitrate: String,
        speed: String,
        platform_filter: String,
        manual_ekey: String,
    ) {
        self.spawn(move |tx, waker, _| {
            let conv = Converter::with_format(&bitrate, &speed, &target_format);
            let mut cb = |msg: &str| {
                Self::emit(&tx, &waker, WorkerEvent::ConvertProgress(msg.to_string()));
            };
            let ekey_opt = {
                let t = manual_ekey.trim();
                if t.is_empty() { None } else { Some(t) }
            };
            let (ok, skipped, failed) = conv.convert_folder_with_platform(
                &folder,
                out_dir.as_deref(),
                &platform_filter,
                ekey_opt,
                Some(&mut cb),
            );
            Self::emit(
                &tx,
                &waker,
                WorkerEvent::ConvertFinished(format!(
                    "处理完成：成功 {ok} 个，跳过 {skipped} 个，失败 {failed} 个"
                )),
            );
        });
    }

    // ------------------------------------------------------------------ //
    // 环境检测与依赖自动下载（FFmpeg + 目录权限）
    // ------------------------------------------------------------------ //
    pub fn check_environment(&self, cfg: AppConfig) {
        self.spawn(move |tx, waker, _| {
            let probe = crate::core::converter::probe_ffmpeg(&cfg.ffmpeg_path);
            let cfg_dir = settings::config_dir();
            let dl_dir = resolve_download_dir(&cfg.save_dir, "");

            fn test_dir_writable(dir: &std::path::Path) -> bool {
                if std::fs::create_dir_all(dir).is_err() {
                    return false;
                }
                let probe_file = dir.join(".write_probe.tmp");
                let ok = std::fs::write(&probe_file, b"ok").is_ok();
                let _ = std::fs::remove_file(&probe_file);
                ok
            }

            let report = EnvCheckReport {
                ffmpeg_ok: probe.available,
                ffmpeg_path: probe.resolved_path,
                ffmpeg_version: probe.version,
                ffmpeg_source: probe.source,
                config_dir: cfg_dir.to_string_lossy().to_string(),
                config_writable: test_dir_writable(&cfg_dir),
                download_dir: dl_dir.to_string_lossy().to_string(),
                download_writable: test_dir_writable(&dl_dir),
            };
            Self::emit(&tx, &waker, WorkerEvent::EnvCheckDone(report));
        });
    }

    pub fn download_ffmpeg_dependency(&self) {
        self.spawn(move |tx, waker, _| {
            let res = crate::core::converter::download_and_install_ffmpeg(|msg| {
                Self::emit(
                    &tx,
                    &waker,
                    WorkerEvent::FfmpegDownloadProgress(msg.to_string()),
                );
            })
            .map(|p| p.to_string_lossy().to_string());
            Self::emit(&tx, &waker, WorkerEvent::FfmpegDownloadDone(res));
        });
    }

    pub fn check_for_updates(&self) {
        self.spawn(move |tx, waker, _| {
            let current = env!("CARGO_PKG_VERSION").to_string();
            let res = fetch_latest_github_release(&current);
            Self::emit(&tx, &waker, WorkerEvent::UpdateCheckDone(res));
        });
    }

    pub fn scan_local_library(&self, save_dir: String) {
        self.spawn(move |tx, waker, cache| {
            let root = resolve_download_dir(&save_dir, "");
            let mut file_count = 0usize;
            let mut total_bytes = 0u64;
            let mut items: Vec<(std::time::SystemTime, String, String, u64)> = Vec::new();

            fn walk(
                dir: &std::path::Path,
                root: &std::path::Path,
                depth: usize,
                file_count: &mut usize,
                total_bytes: &mut u64,
                items: &mut Vec<(std::time::SystemTime, String, String, u64)>,
            ) {
                if depth > 3 {
                    return;
                }
                let Ok(rd) = std::fs::read_dir(dir) else { return };
                for entry in rd.flatten() {
                    let p = entry.path();
                    if p.is_dir() {
                        walk(&p, root, depth + 1, file_count, total_bytes, items);
                    } else if p.is_file() {
                        let ext = p
                            .extension()
                            .and_then(|e| e.to_str())
                            .unwrap_or("")
                            .to_ascii_lowercase();
                        if matches!(ext.as_str(), "mp3" | "m4a" | "m4b" | "aac" | "mgg" | "wav" | "flac" | "ogg") {
                            if let Ok(meta) = entry.metadata() {
                                let len = meta.len();
                                let mtime = meta.modified().unwrap_or(std::time::UNIX_EPOCH);
                                *file_count += 1;
                                *total_bytes += len;
                                let album = dir
                                    .strip_prefix(root)
                                    .ok()
                                    .and_then(|r| r.to_str())
                                    .filter(|s| !s.is_empty())
                                    .unwrap_or("默认目录")
                                    .to_string();
                                let name = entry.file_name().to_string_lossy().to_string();
                                items.push((mtime, name, album, len));
                            }
                        }
                    }
                }
            }

            walk(&root, &root, 0, &mut file_count, &mut total_bytes, &mut items);
            items.sort_by(|a, b| b.0.cmp(&a.0));
            let recent_files = items
                .into_iter()
                .take(12)
                .map(|(_, name, album, len)| (name, album, len))
                .collect();
            let cache_entries = cache.lock().map(|c| c.len()).unwrap_or(0);
            Self::emit(
                &tx,
                &waker,
                WorkerEvent::LocalLibraryScanned {
                    file_count,
                    total_bytes,
                    cache_entries,
                    recent_files,
                },
            );
        });
    }

    /// 异步下载或回填书架专辑封面到本地 `config/covers/`，完成后通知 UI 载入 GPU 纹理。
    pub fn fetch_book_cover(
        &self,
        cfg: AppConfig,
        platform: String,
        album_id: String,
        cover_url: String,
        force: bool,
    ) {
        self.spawn(move |tx, waker, _cache| {
            let local_path = settings::cover_cache_path(&platform, &album_id);
            if !force && file_exists_non_empty(&local_path) {
                Self::emit(
                    &tx,
                    &waker,
                    WorkerEvent::CoverReady {
                        platform,
                        album_id,
                        cover_url,
                        local_path,
                    },
                );
                return;
            }

            let mut resolved_url = cover_url.trim().to_string();
            if resolved_url.is_empty() {
                resolved_url = match platform.as_str() {
                    "lrts" => {
                        let client = LrtsClient::new(cfg.lrts_mode, cfg.lrts_cookie, cfg.lrts_auth);
                        client.fetch_cover_url(&album_id).unwrap_or_default()
                    }
                    "ximalaya" => {
                        let client = XimalayaClient::new(cfg.ximalaya_cookie);
                        client.fetch_cover_url(&album_id).unwrap_or_default()
                    }
                    "qidian" => {
                        let client = QidianClient::with_auth(cfg.qidian_cookie, cfg.qidian_mode, cfg.qidian_auth);
                        client.fetch_cover_url(&album_id).unwrap_or_default()
                    }
                    _ => String::new(),
                };
            }
            if resolved_url.is_empty() {
                return;
            }

            if download_image_to(&resolved_url, &platform, &local_path) {
                Self::emit(
                    &tx,
                    &waker,
                    WorkerEvent::CoverReady {
                        platform,
                        album_id,
                        cover_url: resolved_url,
                        local_path,
                    },
                );
            }
        });
    }

    /// 异步下载用户自定义的「书脊网络链接」图片到本地缓存。
    pub fn fetch_book_spine_image(
        &self,
        platform: String,
        album_id: String,
        #[allow(dead_code)]
        spine_url: String,
        force: bool,
    ) {
        self.spawn(move |tx, waker, _cache| {
            let local_path = settings::spine_cache_path(&platform, &album_id);
            if !force && file_exists_non_empty(&local_path) {
                Self::emit(
                    &tx,
                    &waker,
                    WorkerEvent::SpineImageReady {
                        platform,
                        album_id,
                        spine_url,
                        local_path,
                    },
                );
                return;
            }
            let url = spine_url.trim().to_string();
            if url.is_empty() {
                return;
            }
            if download_image_to(&url, &platform, &local_path) {
                Self::emit(
                    &tx,
                    &waker,
                    WorkerEvent::SpineImageReady {
                        platform,
                        album_id,
                        spine_url: url,
                        local_path,
                    },
                );
            }
        });
    }

    /// 处理本地相册图片：解除 8192px 像素上限，自动将超大分辨率（如 4K/8K/12K）等比缩放并缓存为快速纹理文件。
    pub fn prepare_local_book_image(
        &self,
        platform: String,
        album_id: String,
        src_path: String,
        is_spine: bool,
        force: bool,
    ) {
        self.spawn(move |tx, waker, _cache| {
            let dst_path = if is_spine {
                settings::local_spine_cache_path(&platform, &album_id)
            } else {
                settings::local_cover_cache_path(&platform, &album_id)
            };
            if !force && file_exists_non_empty(&dst_path) {
                let ev = if is_spine {
                    WorkerEvent::SpineImageReady {
                        platform,
                        album_id,
                        spine_url: String::new(),
                        local_path: dst_path,
                    }
                } else {
                    WorkerEvent::CoverReady {
                        platform,
                        album_id,
                        cover_url: String::new(),
                        local_path: dst_path,
                    }
                };
                Self::emit(&tx, &waker, ev);
                return;
            }
            if transcode_and_fit_image(&std::path::PathBuf::from(&src_path), &dst_path, 1280) {
                let ev = if is_spine {
                    WorkerEvent::SpineImageReady {
                        platform,
                        album_id,
                        spine_url: String::new(),
                        local_path: dst_path,
                    }
                } else {
                    WorkerEvent::CoverReady {
                        platform,
                        album_id,
                        cover_url: String::new(),
                        local_path: dst_path,
                    }
                };
                Self::emit(&tx, &waker, ev);
            }
        });
    }
}

/// 将任意尺寸/格式的本地图片（含 12K 超高清大图）安全解码并等比缩放到 `<= max_side` 像素保存，避免超出 GPU/Rune 8192px 纹理上限。
fn transcode_and_fit_image(src: &std::path::Path, dst: &std::path::Path, max_side: u32) -> bool {
    let mut reader = match image::ImageReader::open(src) {
        Ok(r) => match r.with_guessed_format() {
            Ok(r) => r,
            Err(e) => {
                logger::warn("worker", &format!("识别本地图片格式失败 ({}): {e}", src.display()));
                return false;
            }
        },
        Err(e) => {
            logger::warn("worker", &format!("读取本地图片失败 ({}): {e}", src.display()));
            return false;
        }
    };
    reader.limits(image::Limits::no_limits());
    let img = match reader.decode() {
        Ok(i) => i,
        Err(e) => {
            logger::warn("worker", &format!("解码本地图片失败 ({}): {e}", src.display()));
            return false;
        }
    };
    let (w, h) = (img.width(), img.height());
    let resized = if w > max_side || h > max_side {
        img.resize(max_side, max_side, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    if let Some(parent) = dst.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let rgb = resized.to_rgb8();
    if let Err(e) = rgb.save_with_format(dst, image::ImageFormat::Jpeg) {
        logger::warn("worker", &format!("保存缩放封面失败 ({}): {e}", dst.display()));
        return false;
    }
    logger::info(
        "worker",
        &format!(
            "本地封面已处理：{} ({w}x{h} -> {}x{})",
            src.display(),
            rgb.width(),
            rgb.height()
        ),
    );
    true
}

fn download_image_to(url: &str, platform: &str, local_path: &PathBuf) -> bool {
    let client = reqwest::blocking::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(8))
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .unwrap_or_else(|_| reqwest::blocking::Client::new());
    let referer = match platform {
        "lrts" => "https://m.lrts.me/",
        "ximalaya" => "https://www.ximalaya.com/",
        "qidian" => "https://my.qidian.com/",
        _ => "",
    };
    let mut req = client.get(url).header(
        reqwest::header::USER_AGENT,
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
    );
    if !referer.is_empty() {
        req = req.header(reqwest::header::REFERER, referer);
    }
    match req.send() {
        Ok(resp) if resp.status().is_success() => {
            if let Ok(bytes) = resp.bytes() {
                if bytes.len() > 128 {
                    if let Some(parent) = local_path.parent() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                    return std::fs::write(local_path, &bytes).is_ok();
                }
            }
            false
        }
        Ok(resp) => {
            logger::warn("worker", &format!("图片下载 HTTP {}：{url}", resp.status()));
            false
        }
        Err(e) => {
            logger::warn("worker", &format!("图片下载失败 ({url})：{e}"));
            false
        }
    }
}

fn parse_semver_tuple(raw: &str) -> (u64, u64, u64) {
    let clean = raw.trim().trim_start_matches(['v', 'V']);
    let core = clean.split(['-', '+']).next().unwrap_or(clean);
    let mut parts = core.split('.').map(|p| p.parse::<u64>().unwrap_or(0));
    let major = parts.next().unwrap_or(0);
    let minor = parts.next().unwrap_or(0);
    let patch = parts.next().unwrap_or(0);
    (major, minor, patch)
}

pub fn is_newer_version(latest: &str, current: &str) -> bool {
    parse_semver_tuple(latest) > parse_semver_tuple(current)
}

fn fetch_latest_github_release(current: &str) -> Result<UpdateCheckInfo, String> {
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .user_agent(format!("AudioBook-Downloader/{current}"))
        .build()
        .map_err(|e| format!("初始化网络客户端失败：{e}"))?;

    let resp = client
        .get("https://api.github.com/repos/luanshang/AudioBook-Downloader/releases/latest")
        .header("Accept", "application/vnd.github+json")
        .send()
        .map_err(|e| format!("连接 GitHub 检查更新失败：{e}"))?;

    if !resp.status().is_success() {
        return Err(format!(
            "GitHub Releases 返回 HTTP {}（若尚未发布 Release 或遇到限流，可点击右侧按钮在浏览器查看）",
            resp.status().as_u16()
        ));
    }

    let json: Value = resp
        .json()
        .map_err(|e| format!("解析更新信息失败：{e}"))?;

    let tag = json
        .get("tag_name")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    if tag.is_empty() {
        return Err("未在 GitHub Releases 中找到有效版本号".into());
    }
    let latest_version = tag.trim_start_matches(['v', 'V']).to_string();
    let release_url = json
        .get("html_url")
        .and_then(Value::as_str)
        .unwrap_or("https://github.com/luanshang/AudioBook-Downloader/releases/latest")
        .to_string();
    let release_notes = json
        .get("body")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let published_at = json
        .get("published_at")
        .and_then(Value::as_str)
        .unwrap_or("")
        .chars()
        .take(10)
        .collect::<String>();

    let mut lite_download_url = String::new();
    let mut full_download_url = String::new();
    if let Some(assets) = json.get("assets").and_then(Value::as_array) {
        for a in assets {
            let name = a.get("name").and_then(Value::as_str).unwrap_or("");
            let dl = a
                .get("browser_download_url")
                .and_then(Value::as_str)
                .unwrap_or("");
            let lower = name.to_ascii_lowercase();
            if !lower.ends_with(".exe") || dl.is_empty() {
                continue;
            }
            if lower.contains("full") || lower.contains("ffmpeg") {
                full_download_url = dl.to_string();
            } else if lite_download_url.is_empty() {
                lite_download_url = dl.to_string();
            }
        }
    }

    Ok(UpdateCheckInfo {
        current_version: current.to_string(),
        has_update: is_newer_version(&latest_version, current),
        latest_version,
        release_url,
        release_notes,
        published_at,
        lite_download_url,
        full_download_url,
    })
}

fn cleanup_old_tmp_files(dir: &std::path::Path, keep: usize) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<(std::time::SystemTime, PathBuf)> = rd
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if !p.is_file() {
                return None;
            }
            let mtime = e
                .metadata()
                .ok()
                .and_then(|m| m.modified().ok())
                .unwrap_or(std::time::UNIX_EPOCH);
            Some((mtime, p))
        })
        .collect();
    if entries.len() <= keep {
        return;
    }
    entries.sort_by(|a, b| b.0.cmp(&a.0));
    for (_, p) in entries.into_iter().skip(keep) {
        let _ = std::fs::remove_file(p);
    }
}

fn find_existing_with_prefix(dir: &PathBuf, prefix: &str, name: &str) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    let clean = sanitize_name(name, "");
    for entry in entries.flatten() {
        let path = entry.path();
        if !file_exists_non_empty(&path) {
            continue;
        }
        let fname = entry.file_name().to_string_lossy().to_string();
        let lower = fname.to_ascii_lowercase();
        if lower.ends_with(".part") || lower.ends_with(".tmp") {
            continue;
        }
        if fname.starts_with(prefix)
            && (clean.is_empty() || fname.contains(&clean) || fname.contains(name))
        {
            return true;
        }
    }
    false
}

fn record_consecutive_failure(
    consecutive_failures: &AtomicUsize,
    ctrl: &DownloadControl,
    album_key: &str,
    tx: &Sender<WorkerEvent>,
    waker: &Arc<Mutex<Option<Waker>>>,
) {
    let n = consecutive_failures.fetch_add(1, Ordering::Relaxed) + 1;
    if n >= 3 && !ctrl.cancelled.load(Ordering::Relaxed) {
        if !ctrl.paused.swap(true, Ordering::Relaxed) {
            consecutive_failures.store(0, Ordering::Relaxed);
            Worker::emit(
                tx,
                waker,
                WorkerEvent::AlbumDownloadAutoPaused {
                    album_key: album_key.to_string(),
                    reason: "连续失败 3 集，已自动暂停下载（更新登录凭据后点击「继续」可恢复）".into(),
                },
            );
        }
    }
}

fn sleep_retry_backoff(attempt: usize, ctrl: &DownloadControl) {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos() as u64)
        .unwrap_or(0);
    let mixed = nanos
        .wrapping_mul(6364136223846793005)
        .wrapping_add((attempt as u64).wrapping_mul(1442695040888963407));
    // 随机等待 2~5 秒，支持中途暂停或停止即时响应
    let ms = 2000 + (mixed % 3001);
    let mut elapsed = 0u64;
    while elapsed < ms {
        if ctrl.cancelled.load(Ordering::Relaxed) {
            return;
        }
        while ctrl.paused.load(Ordering::Relaxed) && !ctrl.cancelled.load(Ordering::Relaxed) {
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
        if ctrl.cancelled.load(Ordering::Relaxed) {
            return;
        }
        let step = (ms - elapsed).min(100);
        std::thread::sleep(std::time::Duration::from_millis(step));
        elapsed += step;
    }
}

fn sleep_download_delay(mode: &str, step_index: usize, ctrl: &DownloadControl) {
    let ms: u64 = match mode {
        "1" => 1000,
        "2" => 2000,
        "3" => 3000,
        "random" => {
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.subsec_nanos() as u64)
                .unwrap_or(0);
            let mixed = nanos.wrapping_mul(6364136223846793005).wrapping_add(step_index as u64 * 1442695040888963407);
            1000 + (mixed % 2001)
        }
        _ => return,
    };
    let mut elapsed = 0u64;
    while elapsed < ms {
        if ctrl.cancelled.load(Ordering::Relaxed) {
            return;
        }
        let step = (ms - elapsed).min(100);
        std::thread::sleep(std::time::Duration::from_millis(step));
        elapsed += step;
    }
}
