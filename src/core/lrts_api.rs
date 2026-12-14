//! 懒人听书 API 客户端（Web H5 / 微信小程序 / 移动 App 三合一）。

use crate::core::logger;
use reqwest::blocking::Client;
use reqwest::header::{COOKIE, HeaderMap, HeaderName, HeaderValue, REFERER, USER_AGENT};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const WEB_BASE: &str = "https://m.lrts.me";
pub const APP_BASE: &str = "https://shapi.mting.info/yyting";

const WEB_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
const WECHAT_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/150.0.0.0 Safari/537.36 MicroMessenger/7.0.20.1781(0x6700143B) NetType/WIFI MiniProgramEnv/Windows WindowsWechat/WMPF WindowsWechat(0x63090a13) UnifiedPCWindowsWechat(0xf2542035) XWEB/26513";
const WECHAT_REFERER: &str = "https://servicewechat.com/wx9be17d381fb2ba8a/92/page-frame.html";
const APP_UA: &str = "Android15/yyting/vivo/V2284A/ch_vivo/8823/Android";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LrtsSearchItem {
    pub title: String,
    pub subtitle: String,
    pub book_id: String,
    pub is_anchor: bool,
    #[serde(default)]
    pub cover: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LrtsTrack {
    pub title: String,
    pub track_id: String,
    pub res_id: String,
    pub section: i64,
    pub duration_sec: u64,
    pub size: u64,
    #[serde(default)]
    pub checked: bool,
    #[serde(default)]
    pub status: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LrtsSectionReq {
    pub section: i64,
    pub res_id: String,
    pub track_id: String,
    pub name: String,
    #[serde(default)]
    pub duration_sec: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LrtsListenPath {
    pub section: i64,
    pub res_id: String,
    pub path: String,
    pub ekey: String,
    pub quality: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LrtsAlbumResult {
    pub album_id: String,
    pub album_title: String,
    pub tracks: Vec<LrtsTrack>,
    pub total_sections: usize,
    #[serde(default)]
    pub cover: String,
}

pub struct LrtsClient {
    client: Client,
    pub mode: String,
    pub cookie: String,
    pub auth: Map<String, Value>,
}

impl LrtsClient {
    pub fn new(cookie: String, mode: String, auth: Map<String, Value>) -> Self {
        let client = Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(35))
            .build()
            .unwrap_or_else(|_| Client::new());
        Self {
            client,
            mode: if mode.is_empty() { "app".into() } else { mode },
            cookie,
            auth,
        }
    }

    fn web_headers(&self) -> HeaderMap {
        let mut h = HeaderMap::new();
        if self.mode == "wechat" {
            h.insert("Accept", HeaderValue::from_static("*/*"));
            h.insert("Content-Type", HeaderValue::from_static("application/x-www-form-urlencoded"));
            h.insert("X-Custom-Info", HeaderValue::from_static("weapp"));
            h.insert("xweb_xhr", HeaderValue::from_static("1"));
            h.insert(USER_AGENT, HeaderValue::from_static(WECHAT_UA));
            h.insert(REFERER, HeaderValue::from_static(WECHAT_REFERER));
        } else {
            h.insert("Accept", HeaderValue::from_static("application/json, text/plain, */*"));
            h.insert("Accept-Language", HeaderValue::from_static("zh-CN,zh;q=0.9,en;q=0.8"));
            h.insert(USER_AGENT, HeaderValue::from_static(WEB_UA));
            h.insert(REFERER, HeaderValue::from_static("https://m.lrts.me/"));
        }
        let clean_cookie: String = self
            .cookie
            .trim()
            .chars()
            .filter(|&c| c.is_ascii() && !c.is_ascii_control())
            .collect();
        if !clean_cookie.is_empty() {
            if let Ok(val) = HeaderValue::from_str(&clean_cookie) {
                h.insert(COOKIE, val);
            }
        }
        h
    }

    fn web_get(&self, path: &str, params: &[(&str, String)]) -> Result<Value, String> {
        let url = format!("{WEB_BASE}{path}");
        let resp = self
            .client
            .get(&url)
            .query(params)
            .headers(self.web_headers())
            .send()
            .map_err(|e| format!("网络请求失败：{e}"))?;
        let status = resp.status();
        if !status.is_success() {
            logger::error("lrts_api", &format!("Web GET 失败 [{status}] {path}"));
            return Err(format!("HTTP {status}"));
        }
        resp.json::<Value>().map_err(|e| format!("解析 JSON 失败：{e}"))
    }

    fn auth_str(&self, key: &str, default: &str) -> String {
        self.auth
            .get(key)
            .and_then(|v| match v {
                Value::String(s) => Some(s.clone()),
                Value::Number(n) => Some(n.to_string()),
                _ => None,
            })
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| default.to_string())
    }

    fn app_base(&self) -> String {
        let base = self.auth_str("app_base", "");
        let base = if base.is_empty() { self.auth_str("base_url", "") } else { base };
        let base = if base.is_empty() {
            let host = self.auth_str("Host", "");
            if !host.is_empty() {
                format!("https://{}/yyting", host.trim())
            } else {
                APP_BASE.to_string()
            }
        } else {
            base
        };
        base.trim_end_matches('/').to_string()
    }

    fn now_ms() -> String {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis().to_string())
            .unwrap_or_else(|_| "0".into())
    }

    fn app_query(&self, extra: &[(&str, String)]) -> Vec<(String, String)> {
        let ts_default = Self::now_ms();
        let mut q = vec![
            ("token".into(), self.auth_str("token", "")),
            ("imei".into(), self.auth_str("imei", "")),
            ("nwt".into(), self.auth_str("nwt", "0")),
            ("q".into(), self.auth_str("q", "2218")),
            ("mode".into(), "0".into()),
            ("lrid".into(), self.auth_str("lrid", "")),
            ("ostar36".into(), self.auth_str("ostar36", "")),
            ("ts".into(), self.auth_str("ts", &ts_default)),
            ("userMode".into(), self.auth_str("userMode", "1097865")),
            ("duId".into(), self.auth_str("duId", "")),
            ("sc".into(), self.auth_str("sc", "")),
        ];
        for (k, v) in extra {
            if let Some(slot) = q.iter_mut().find(|(ek, _)| ek == k) {
                slot.1 = v.clone();
            } else {
                q.push(((*k).to_string(), v.clone()));
            }
        }
        q
    }

    fn app_headers(&self) -> HeaderMap {
        let mut h = HeaderMap::new();
        let ua = self.auth_str("User-Agent", APP_UA);
        if let Ok(val) = HeaderValue::from_str(&ua) {
            h.insert(USER_AGENT, val);
        }
        h.insert(REFERER, HeaderValue::from_static("yytingting.com"));
        let client_ver = self.auth_str("ClientVersion", "8.8.29");
        if let Ok(val) = HeaderValue::from_str(&client_ver) {
            h.insert("ClientVersion", val);
        }

        let ts_default = Self::now_ms();
        let ts = self.auth_str("ts", &ts_default);
        let qimei = {
            let v = self.auth_str("qimei36", "");
            if v.is_empty() { self.auth_str("ostar36", "") } else { v }
        };
        let model = self.auth_str("model", "V2284A");
        let shield_ver = self.auth_str("shield_version", "1_20250708");

        for (k, v) in [
            ("timestamp", ts),
            ("qimei36", qimei),
            ("model", model),
            ("shield_version", shield_ver),
        ] {
            if let (Ok(name), Ok(val)) = (HeaderName::from_bytes(k.as_bytes()), HeaderValue::from_str(&v)) {
                h.insert(name, val);
            }
        }

        let nonce = self.auth_str("nonce", "");
        if !nonce.is_empty() {
            if let Ok(val) = HeaderValue::from_str(&nonce) {
                h.insert("nonce", val);
            }
        }
        for key in ["shield_token", "Content-Type"] {
            let v = self.auth_str(key, "");
            if !v.is_empty() {
                if let (Ok(name), Ok(val)) = (HeaderName::from_bytes(key.as_bytes()), HeaderValue::from_str(&v)) {
                    h.insert(name, val);
                }
            }
        }
        h
    }

    #[allow(dead_code)]
    fn app_get(&self, path: &str, params: &[(&str, String)]) -> Result<Value, String> {
        let url = format!("{}{}", self.app_base(), path);
        let resp = self
            .client
            .get(&url)
            .query(&self.app_query(params))
            .headers(self.app_headers())
            .send()
            .map_err(|e| format!("App GET 失败：{e}"))?;
        let status = resp.status();
        if !status.is_success() {
            logger::error("lrts_api", &format!("App GET 失败 [{status}] {path}"));
            return Err(format!("HTTP {status}"));
        }
        let data = resp.json::<Value>().map_err(|e| format!("解析 JSON 失败：{e}"))?;
        let api_status = data.get("apiStatus").and_then(Value::as_i64);
        if let Some(code) = api_status {
            if code != 0 {
                logger::warn(
                    "lrts_api",
                    &format!("App GET apiStatus={code} msg={} path={path}", val_str(data.get("msg"))),
                );
            }
        }
        Ok(data)
    }

    fn app_post(&self, path: &str, body: &Value) -> Result<Value, String> {
        let url = format!("{}{}", self.app_base(), path);
        let mut headers = self.app_headers();
        headers.insert(
            "Content-Type",
            HeaderValue::from_static("application/json;charset=utf-8"),
        );
        let resp = self
            .client
            .post(&url)
            .query(&self.app_query(&[]))
            .headers(headers)
            .json(body)
            .send()
            .map_err(|e| format!("App POST 失败：{e}"))?;
        let status = resp.status();
        if !status.is_success() {
            logger::error("lrts_api", &format!("App POST 失败 [{status}] {path}"));
            return Err(format!("HTTP {status}"));
        }
        let data = resp.json::<Value>().map_err(|e| format!("解析 JSON 失败：{e}"))?;
        let api_status = data.get("apiStatus").and_then(Value::as_i64);
        if let Some(code) = api_status {
            if code != 0 {
                logger::warn(
                    "lrts_api",
                    &format!("App POST apiStatus={code} msg={} path={path}", val_str(data.get("msg"))),
                );
            }
        }
        Ok(data)
    }

    // ------------------------------------------------------------------ //
    // 搜索与专辑
    // ------------------------------------------------------------------ //
    pub fn search(&self, keyword: &str, page_size: usize) -> Result<Vec<LrtsSearchItem>, String> {
        let data = self.web_get(
            "/ajax/search",
            &[
                ("pageSize", page_size.to_string()),
                ("pageNum", "1".into()),
                ("searchOption", "1,2,4".into()),
                ("keyWord", keyword.to_string()),
            ],
        )?;
        let status = data.get("status").and_then(Value::as_i64).unwrap_or(0);
        let msg = val_str(data.get("msg"));
        if status == 485 || (status != 0 && status != 200 && !msg.is_empty()) {
            return Err(if msg.is_empty() {
                format!("搜索失败（status={status}，请先在「用户登录」中配置微信小程序 Cookie）")
            } else {
                format!("{msg}（status={status}，请先在「用户登录」中配置微信小程序 Cookie）")
            });
        }
        let d = data.get("data").unwrap_or(&Value::Null);
        let mut items = Vec::new();
        if let Some(books) = d.get("bookResult").and_then(|b| b.get("list")).and_then(Value::as_array) {
            for b in books {
                let raw_cover = val_str(b.get("cover").or_else(|| b.get("coverUrl")).or_else(|| b.get("imgUrl")));
                items.push(LrtsSearchItem {
                    title: val_str(b.get("name")),
                    subtitle: val_str(b.get("subTitle")),
                    book_id: val_id(b.get("id")),
                    is_anchor: false,
                    cover: normalize_lrts_cover(&raw_cover),
                });
            }
        }
        if let Some(anchors) = d.get("announcerResult").and_then(|a| a.get("list")).and_then(Value::as_array) {
            for a in anchors {
                let raw_cover = val_str(a.get("cover").or_else(|| a.get("headImg")).or_else(|| a.get("avatar")));
                items.push(LrtsSearchItem {
                    title: val_str(a.get("name")),
                    subtitle: val_str(a.get("description")),
                    book_id: val_id(a.get("userId")),
                    is_anchor: true,
                    cover: normalize_lrts_cover(&raw_cover),
                });
            }
        }
        Ok(items)
    }

    pub fn album_detail(&self, book_id: &str) -> Result<Value, String> {
        self.web_get("/ajax/getBookDetail", &[("bookId", book_id.to_string())])
    }

    pub fn fetch_cover_url(&self, book_id: &str) -> Result<String, String> {
        let detail = self.album_detail(book_id)?;
        let raw = detail
            .pointer("/data/bookDetail/cover")
            .or_else(|| detail.pointer("/data/bookDetail/coverUrl"))
            .or_else(|| detail.pointer("/data/cover"))
            .and_then(Value::as_str)
            .unwrap_or("");
        Ok(normalize_lrts_cover(raw))
    }

    pub fn album_menu(&self, book_id: &str, page: usize, page_size: usize) -> Result<Value, String> {
        self.web_get(
            "/ajax/getBookMenu",
            &[
                ("pageNum", page.to_string()),
                ("pageSize", page_size.to_string()),
                ("sortType", "0".into()),
                ("bookId", book_id.to_string()),
            ],
        )
    }

    pub fn load_album(&self, book_id: &str, load_all: bool) -> Result<LrtsAlbumResult, String> {
        self.load_album_from_page(book_id, 1, load_all)
    }

    /// 从指定页码开始拉取专辑目录（每页 60 集），用于「更新集数」增量拉取或「重新获取」全量拉取。
    pub fn load_album_from_page(
        &self,
        book_id: &str,
        start_page: usize,
        load_all: bool,
    ) -> Result<LrtsAlbumResult, String> {
        let detail = self.album_detail(book_id).unwrap_or(Value::Null);
        let album_title = detail
            .pointer("/data/bookDetail/name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let album_cover = normalize_lrts_cover(
            detail
                .pointer("/data/bookDetail/cover")
                .or_else(|| detail.pointer("/data/bookDetail/coverUrl"))
                .or_else(|| detail.pointer("/data/cover"))
                .and_then(Value::as_str)
                .unwrap_or(""),
        );

        let mut raw_tracks = Vec::new();
        let mut total_sections = 0usize;
        let mut page = start_page.max(1);
        let base_offset = (page - 1) * 60;
        loop {
            if load_all && page > start_page.max(1) {
                std::thread::sleep(Duration::from_millis(180));
            }
            let mut page_list: Option<Vec<Value>> = None;
            let mut last_err = String::new();
            for attempt in 0..5u32 {
                if attempt > 0 {
                    let wait_ms = 600u64 * (1u64 << (attempt - 1).min(3));
                    logger::warn(
                        "lrts_api",
                        &format!("专辑 {book_id} 第 {page} 页重试（第 {attempt} 次，等待 {wait_ms}ms）：{last_err}"),
                    );
                    std::thread::sleep(Duration::from_millis(wait_ms));
                }
                let menu = match self.album_menu(book_id, page, 60) {
                    Ok(m) => m,
                    Err(e) => {
                        last_err = e;
                        continue;
                    }
                };
                let status_ok = match menu.get("status") {
                    Some(Value::Number(n)) => matches!(n.as_i64(), Some(0) | Some(200)),
                    Some(Value::String(s)) => s == "0" || s == "200",
                    None => true,
                    _ => false,
                };
                if !status_ok {
                    let st = menu.get("status").map(|v| v.to_string()).unwrap_or_default();
                    let msg = val_str(menu.get("msg"));
                    last_err = format!("getBookMenu status={st} msg={msg}");
                    continue;
                }
                if let Some(sec) = menu.get("sections").and_then(Value::as_u64) {
                    if sec > 0 {
                        total_sections = sec as usize;
                    }
                }
                let list = menu
                    .get("list")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                if list.is_empty()
                    && total_sections > 0
                    && base_offset + raw_tracks.len() < total_sections
                {
                    last_err = format!(
                        "第 {page} 页返回空列表（已拉取 {}/{total_sections}）",
                        base_offset + raw_tracks.len()
                    );
                    continue;
                }
                page_list = Some(list);
                break;
            }

            let Some(list) = page_list else {
                if raw_tracks.is_empty() {
                    return Err(format!("获取专辑目录失败（第 {page} 页）：{last_err}"));
                }
                logger::warn(
                    "lrts_api",
                    &format!("专辑 {book_id} 第 {page} 页多次重试仍失败，已保留前 {} 集：{last_err}", raw_tracks.len()),
                );
                break;
            };

            let count = list.len();
            raw_tracks.extend(list);
            if !load_all
                || count < 60
                || (total_sections > 0 && base_offset + raw_tracks.len() >= total_sections)
            {
                break;
            }
            page += 1;
        }

        let tracks = raw_tracks
            .iter()
            .enumerate()
            .map(|(idx, t)| {
                let id = val_id(t.get("id"));
                let section_id = val_id(t.get("sectionId"));
                let tme_id = val_id(t.get("tmeId"));
                let res_id = if !id.is_empty() { id.clone() } else { section_id };
                let track_id = if !tme_id.is_empty() { tme_id } else { res_id.clone() };
                let section = t
                    .get("section")
                    .and_then(Value::as_i64)
                    .unwrap_or((base_offset + idx + 1) as i64);
                let title = val_str(t.get("name"));
                let duration_sec = t.get("length").and_then(Value::as_u64).unwrap_or(0);
                let size = t.get("size").and_then(Value::as_u64).unwrap_or(0);
                LrtsTrack {
                    title,
                    track_id,
                    res_id,
                    section,
                    duration_sec,
                    size,
                    checked: false,
                    status: String::new(),
                }
            })
            .collect();

        Ok(LrtsAlbumResult {
            album_id: book_id.to_string(),
            album_title,
            tracks,
            total_sections,
            cover: album_cover,
        })
    }

    // ------------------------------------------------------------------ //
    // 播放 / 下载地址
    // ------------------------------------------------------------------ //
    pub fn get_listen_path(
        &self,
        section: &str,
        entity_id: &str,
        entity_type: i32,
        quality: i32,
    ) -> Result<String, String> {
        if !section.chars().all(|c| c.is_ascii_digit()) || section.parse::<i64>().unwrap_or(0) <= 0 {
            return Err("音频 ID 为空或无效，请重新加载专辑".into());
        }
        if !entity_id.chars().all(|c| c.is_ascii_digit()) || entity_id.parse::<i64>().unwrap_or(0) <= 0 {
            return Err("专辑 ID 为空或无效，请重新加载专辑".into());
        }
        logger::info(
            "lrts_api",
            &format!("获取 Web 播放地址：mode={} entityId={entity_id} section={section} quality={quality}", self.mode),
        );
        let q = quality.clamp(1, 3);
        let data = self.web_get(
            "/ajax/getListenPath",
            &[
                ("type", "0".into()),
                ("section", section.into()),
                ("opType", "1".into()),
                ("entityType", entity_type.to_string()),
                ("sections", format!("[{section}]")),
                ("entityId", entity_id.into()),
                ("quality", q.to_string()),
            ],
        )?;
        let status = data.get("status").and_then(Value::as_i64).unwrap_or(-1);
        if status == 0 || status == 200 {
            if let Some(path) = data.pointer("/data/path").and_then(Value::as_str) {
                if !path.is_empty() {
                    return Ok(path.to_string());
                }
            }
        }
        let mut msg = val_str(data.get("msg"));
        if msg.is_empty() {
            msg = "获取播放地址失败".into();
        }
        if (status == 1 || status == 5 || status == 485) && (msg == "参数错误" || msg.contains("登录")) {
            msg = "登录会话无效或已过期，请重新登录并应用 Cookie".into();
        }
        Err(msg)
    }

    /// 微信小程序专用：与实机抓包一致的 `/ajax/getListenPath` 参数（支持完整专辑章节与批量下载）
    pub fn weapp_get_listen_path(
        &self,
        entity_id: &str,
        res_id: &str,
        section: i64,
        track_id: &str,
        quality: i32,
        auto_downgrade: bool,
    ) -> Result<String, String> {
        let q = quality.clamp(1, 3);
        let qualities: Vec<i32> = if auto_downgrade {
            (1..=q).rev().collect()
        } else {
            vec![q]
        };
        let mut last_err = String::new();
        let mut encrypted_fallback: Option<String> = None;

        for req_q in qualities {
            let mut params = vec![
                ("entityId", entity_id.to_string()),
                ("entityType", "1".into()),
                ("section", section.to_string()),
                ("opType", "0".into()),
                ("quality", req_q.to_string()),
            ];
            if !res_id.is_empty() {
                params.push(("resId", res_id.to_string()));
            }
            if !track_id.is_empty() {
                params.push(("trackId", track_id.to_string()));
            }
            logger::info(
                "lrts_api",
                &format!("获取小程序播放地址：entityId={entity_id} section={section} trackId={track_id} quality={req_q}"),
            );
            let data = match self.web_get("/ajax/getListenPath", &params) {
                Ok(d) => d,
                Err(e) => {
                    last_err = e;
                    continue;
                }
            };
            let status = data.get("status").and_then(Value::as_i64).unwrap_or(-1);
            let api_status = data.get("apiStatus").and_then(Value::as_i64).unwrap_or(status);
            if status == 0 || status == 200 || api_status == 0 {
                let path = data.pointer("/data/path").and_then(Value::as_str).unwrap_or("");
                let ekey = val_str(data.pointer("/data/ekey"));
                if !path.is_empty() {
                    if is_encrypted_audio(path, &ekey) && auto_downgrade && req_q > 1 {
                        logger::info(
                            "lrts_api",
                            &format!("第{section}集 quality={req_q} 返回加密音频，自动降级尝试更低音质"),
                        );
                        if encrypted_fallback.is_none() {
                            encrypted_fallback = Some(path.to_string());
                        }
                        continue;
                    }
                    return Ok(path.to_string());
                }
            }
            let mut msg = val_str(data.get("msg"));
            if msg.is_empty() {
                msg = format!("获取小程序音频地址失败（status={status}）");
            }
            if status == 485 || api_status == 485 {
                msg = format!("{msg}（请在微信中登录懒人听书小程序并复制最新 Cookie）");
            }
            last_err = msg;
        }
        if let Some(fb) = encrypted_fallback {
            return Ok(fb);
        }
        Err(if last_err.is_empty() {
            "获取小程序音频地址失败".into()
        } else {
            last_err
        })
    }

    #[allow(dead_code)]
    pub fn app_chapter_list(&self, book_id: &str, page: usize, page_size: usize) -> Result<Value, String> {
        self.app_get(
            "/bookclient/ClientGetBookResource.action",
            &[
                ("bookId", book_id.to_string()),
                ("isUp", "0".into()),
                ("pageNum", page.to_string()),
                ("pageSize", page_size.to_string()),
                ("sortType", "0".into()),
            ],
        )
    }

    pub fn app_batch_listen_path(
        &self,
        entity_id: &str,
        sections: &[LrtsSectionReq],
        quality: i32,
        scene: i32,
        auto_downgrade: bool,
    ) -> Result<Vec<LrtsListenPath>, String> {
        let entity_num = entity_id
            .parse::<i64>()
            .map_err(|_| "专辑 ID 无效".to_string())?;
        let mut pending: Vec<&LrtsSectionReq> = sections.iter().collect();
        let mut resolved: HashMap<i64, LrtsListenPath> = HashMap::new();
        let mut encrypted_fallbacks: HashMap<i64, LrtsListenPath> = HashMap::new();
        let mut last_error: Option<String> = None;

        let q = quality.clamp(1, 3);
        let qualities: Vec<i32> = if auto_downgrade {
            (1..=q).rev().collect()
        } else {
            vec![q]
        };

        for requested_quality in qualities {
            if pending.is_empty() {
                break;
            }
            let sections_str = pending
                .iter()
                .map(|s| format!("{}_{}", s.section, s.res_id))
                .collect::<Vec<_>>()
                .join(",");
            let track_ids = pending
                .iter()
                .map(|s| s.track_id.clone())
                .collect::<Vec<_>>()
                .join(",");

            let body = json!({
                "costInfo": "1791343473156-1791343475178-0",
                "effect": 0,
                "entityId": entity_num,
                "entityType": 1,
                "opType": 0,
                "quality": requested_quality,
                "scene": scene,
                "sections": sections_str,
                "trackIds": track_ids,
                "vid": "",
            });

            let resp = match self.app_post("/v3/gateway/batchGetListenPath", &body) {
                Ok(v) => v,
                Err(e) => {
                    last_error = Some(e);
                    continue;
                }
            };
            let api_status = resp.get("apiStatus").and_then(Value::as_i64).unwrap_or(-1);
            if api_status != 0 {
                last_error = Some(format!(
                    "batchGetListenPath status={api_status} msg={}",
                    val_str(resp.get("msg"))
                ));
                continue;
            }

            if let Some(list) = resp.pointer("/data/pathList").and_then(Value::as_array) {
                for item in list {
                    let path = val_str(item.get("path"));
                    if !path.is_empty() {
                        let sec = item.get("section").and_then(Value::as_i64).unwrap_or(0);
                        let ekey = val_str(item.get("ekey"));
                        let lp = LrtsListenPath {
                            section: sec,
                            res_id: val_id(item.get("resId")),
                            path,
                            ekey,
                            quality: item
                                .get("quality")
                                .and_then(Value::as_i64)
                                .unwrap_or(requested_quality as i64)
                                as i32,
                        };
                        if auto_downgrade && requested_quality > 1 && is_encrypted_audio(&lp.path, &lp.ekey) {
                            logger::info(
                                "lrts_api",
                                &format!("第{sec}集 quality={requested_quality} 为加密音频，自动降级尝试更低音质"),
                            );
                            encrypted_fallbacks.entry(sec).or_insert(lp);
                            continue;
                        }
                        resolved.insert(sec, lp);
                    }
                }
            }
            pending.retain(|s| !resolved.contains_key(&s.section));
        }

        for (sec, lp) in encrypted_fallbacks {
            resolved.entry(sec).or_insert(lp);
        }

        if !pending.is_empty() && resolved.is_empty() {
            if let Some(err) = last_error {
                return Err(err);
            }
        }
        Ok(sections
            .iter()
            .filter_map(|s| resolved.get(&s.section).cloned())
            .collect())
    }
}

fn is_encrypted_audio(url: &str, ekey: &str) -> bool {
    if !ekey.trim().is_empty() {
        return true;
    }
    let lower = url.to_ascii_lowercase();
    lower.contains(".mgg") || lower.contains(".qmc") || lower.contains(".xm")
}

fn val_str(v: Option<&Value>) -> String {
    v.and_then(Value::as_str).unwrap_or("").to_string()
}

fn val_id(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

fn normalize_lrts_cover(raw: &str) -> String {
    let s = raw.trim();
    if s.is_empty() {
        return String::new();
    }
    if s.starts_with("http://") || s.starts_with("https://") {
        s.to_string()
    } else if s.starts_with("//") {
        format!("https:{s}")
    } else if s.starts_with('/') {
        format!("https://img.lrts.me{s}")
    } else {
        format!("https://img.lrts.me/{s}")
    }
}
