//! 喜马拉雅客户端：专辑解析、加密链接解密、单曲播放地址。

use crate::core::decrypt::get_sound_crypt_link;
use crate::core::settings::normalize_cookie;
use base64::Engine as _;
use regex::Regex;
use reqwest::blocking::Client;
use reqwest::header::{COOKIE, HeaderMap, HeaderValue, REFERER, SET_COOKIE, USER_AGENT};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const PC_BASE: &str = "https://pc.ximalaya.com";
const WWW_BASE: &str = "https://www.ximalaya.com";
const SEARCH_BASE: &str = "https://searchwsa.ximalaya.com";
const PASSPORT_BASE: &str = "https://passport.ximalaya.com";
const PC_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36";

#[derive(Clone, Debug)]
pub struct XimalayaQrGen {
    pub qr_id: String,
    pub png_bytes: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum XimalayaQrStatus {
    Waiting,
    Scanned,
    Expired,
    Success { cookie: String, nickname: String },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct XimalayaSearchItem {
    pub album_id: String,
    pub title: String,
    pub anchor: String,
    pub tracks_count: u64,
    pub play_count: u64,
    pub is_paid: bool,
    #[serde(default)]
    pub cover: String,
    #[serde(default)]
    pub intro: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct XimalayaTrack {
    pub id: String,
    pub title: String,
    pub duration_sec: u64,
    pub play_count: u64,
    #[serde(default)]
    pub checked: bool,
    #[serde(default)]
    pub status: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct XimalayaAlbumResult {
    pub album_id: String,
    pub title: String,
    pub intro: String,
    pub tracks: Vec<XimalayaTrack>,
    #[serde(default)]
    pub cover: String,
}

pub struct XimalayaClient {
    client: Client,
    cookie: String,
}

impl XimalayaClient {
    pub fn new(cookie: String) -> Self {
        let client = Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(20))
            .build()
            .unwrap_or_else(|_| Client::new());
        Self { client, cookie }
    }

    fn headers(&self) -> HeaderMap {
        let mut h = HeaderMap::new();
        h.insert(USER_AGENT, HeaderValue::from_static(PC_UA));
        h.insert("Accept", HeaderValue::from_static("application/json"));
        h.insert(REFERER, HeaderValue::from_static("https://www.ximalaya.com/"));
        let clean_cookie: String = self
            .cookie
            .trim()
            .chars()
            .filter(|&c| c.is_ascii() && !c.is_ascii_control())
            .collect();
        if !clean_cookie.is_empty() {
            if let Ok(v) = HeaderValue::from_str(&clean_cookie) {
                h.insert(COOKIE, v);
            }
        }
        h
    }

    pub fn extract_album_id(url_or_id: &str) -> Result<String, String> {
        let s = url_or_id.trim();
        if let Ok(re) = Regex::new(r"/album/(\d+)") {
            if let Some(cap) = re.captures(s) {
                if let Some(m) = cap.get(1) {
                    return Ok(m.as_str().to_string());
                }
            }
        }
        if !s.is_empty() && s.chars().all(|c| c.is_ascii_digit()) {
            return Ok(s.to_string());
        }
        Err("无法识别专辑网址/ID".into())
    }

    /// 公开/登录态搜索喜马拉雅专辑：
    /// 优先调用 `www.ximalaya.com/revision/search`（完整返回含 VIP 与免费在内的全部专辑且按官方相关性排序），
    /// 若不可用则自动回退至 `searchwsa.ximalaya.com/front/v1`（显式关闭 `paidFilter=false` 避免过滤掉付费/VIP 专辑）。
    pub fn search_albums(&self, keyword: &str, page: usize, rows: usize) -> Result<Vec<XimalayaSearchItem>, String> {
        let kw = keyword.trim();
        if kw.is_empty() {
            return Ok(Vec::new());
        }
        let page_s = page.max(1).to_string();
        let rows_s = rows.clamp(1, 30).to_string();

        // 1. 主接口：www.ximalaya.com/revision/search
        let primary_url = format!("{WWW_BASE}/revision/search");
        if let Ok(resp) = self
            .client
            .get(&primary_url)
            .query(&[
                ("core", "album".to_string()),
                ("kw", kw.to_string()),
                ("page", page_s.clone()),
                ("rows", rows_s.clone()),
            ])
            .headers(self.headers())
            .send()
        {
            if resp.status().is_success() {
                if let Ok(data) = resp.json::<Value>() {
                    if let Some(docs) = data
                        .pointer("/data/result/response/docs")
                        .and_then(Value::as_array)
                    {
                        let parsed = Self::parse_search_docs(docs);
                        if !parsed.is_empty() {
                            return Ok(parsed);
                        }
                    }
                }
            }
        }

        // 2. 备用接口：searchwsa.ximalaya.com/front/v1（paidFilter=false 不过滤 VIP 专辑）
        let fallback_url = format!("{SEARCH_BASE}/front/v1");
        let resp = self
            .client
            .get(&fallback_url)
            .query(&[
                ("kw", kw.to_string()),
                ("core", "album".into()),
                ("page", page_s),
                ("rows", rows_s),
                ("device", "android".into()),
                ("paidFilter", "false".into()),
                ("spellchecker", "true".into()),
                ("condition", "relation".into()),
            ])
            .headers(self.headers())
            .send()
            .map_err(|e| format!("网络请求失败：{e}"))?;
        if !resp.status().is_success() {
            return Err(format!("HTTP {}", resp.status()));
        }
        let data: Value = resp.json().map_err(|e| format!("解析搜索结果 JSON 失败：{e}"))?;
        let docs = data
            .pointer("/response/docs")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        Ok(Self::parse_search_docs(&docs))
    }

    fn parse_search_docs(docs: &[Value]) -> Vec<XimalayaSearchItem> {
        let mut out = Vec::with_capacity(docs.len());
        for doc in docs {
            let album_id = match doc.get("id") {
                Some(Value::Number(n)) => n.to_string(),
                Some(Value::String(s)) => s.clone(),
                _ => String::new(),
            };
            if album_id.is_empty() {
                continue;
            }
            let title = doc
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            let anchor = doc
                .get("nickname")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            let tracks_count = doc.get("tracks").and_then(Value::as_u64).unwrap_or(0);
            let play_count = doc.get("play").and_then(Value::as_u64).unwrap_or(0);
            let is_paid = doc.get("is_paid").and_then(Value::as_bool).unwrap_or(false);
            let cover = normalize_xima_cover(
                doc.get("cover_path").and_then(Value::as_str).unwrap_or(""),
            );
            let intro = doc
                .get("intro")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            out.push(XimalayaSearchItem {
                album_id,
                title,
                anchor,
                tracks_count,
                play_count,
                is_paid,
                cover,
                intro,
            });
        }
        out
    }

    /// 生成喜马拉雅官方网页扫码登录二维码（返回 `qrId` 与 PNG 图片字节）。
    pub fn qr_generate(&self) -> Result<XimalayaQrGen, String> {
        let url = format!("{PASSPORT_BASE}/web/qrCode/gen?level=L");
        let resp = self
            .client
            .get(&url)
            .header(USER_AGENT, PC_UA)
            .header(REFERER, "https://www.ximalaya.com/")
            .send()
            .map_err(|e| format!("获取二维码失败：{e}"))?;
        if !resp.status().is_success() {
            return Err(format!("获取二维码 HTTP {}", resp.status()));
        }
        let data: Value = resp.json().map_err(|e| format!("解析二维码响应失败：{e}"))?;
        if data.get("ret").and_then(Value::as_i64) != Some(0) {
            let msg = data.get("msg").and_then(Value::as_str).unwrap_or("未知错误");
            return Err(format!("生成二维码失败：{msg}"));
        }
        let qr_id = data
            .get("qrId")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        let img_b64 = data
            .get("img")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        let raw_b64 = img_b64
            .split_once("base64,")
            .map(|(_, s)| s)
            .unwrap_or(img_b64);
        let png_bytes = base64::engine::general_purpose::STANDARD
            .decode(raw_b64)
            .map_err(|e| format!("解码二维码图片失败：{e}"))?;
        if qr_id.is_empty() || png_bytes.is_empty() {
            return Err("服务器返回的二维码数据为空".into());
        }
        Ok(XimalayaQrGen { qr_id, png_bytes })
    }

    /// 轮询喜马拉雅扫码状态；登录成功时自动提取 `Set-Cookie` 与昵称。
    pub fn qr_check(&self, qr_id: &str) -> Result<XimalayaQrStatus, String> {
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let url = format!("{PASSPORT_BASE}/web/qrCode/check/{qr_id}/{ts}");
        let resp = self
            .client
            .get(&url)
            .header(USER_AGENT, PC_UA)
            .header(REFERER, "https://www.ximalaya.com/")
            .send()
            .map_err(|e| format!("轮询扫码状态失败：{e}"))?;

        let mut cookie_parts: Vec<String> = Vec::new();
        for val in resp.headers().get_all(SET_COOKIE) {
            if let Ok(s) = val.to_str() {
                if let Some(pair) = s.split(';').next() {
                    let p = pair.trim();
                    if p.contains('=') {
                        cookie_parts.push(p.to_string());
                    }
                }
            }
        }

        let data: Value = resp.json().map_err(|e| format!("解析扫码状态失败：{e}"))?;
        let ret = data.get("ret").and_then(Value::as_i64).unwrap_or(-1);
        match ret {
            32000 => Ok(XimalayaQrStatus::Waiting),
            32002 => Ok(XimalayaQrStatus::Scanned),
            32001 => Ok(XimalayaQrStatus::Expired),
            0 => {
                let mut cookie = normalize_cookie(&cookie_parts.join("; "));
                if cookie.is_empty() {
                    let uid = data
                        .get("uid")
                        .map(|v| match v {
                            Value::Number(n) => n.to_string(),
                            Value::String(s) => s.clone(),
                            _ => String::new(),
                        })
                        .unwrap_or_default();
                    let tok = data
                        .get("token")
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    if !uid.is_empty() && !tok.is_empty() {
                        cookie = format!("1&_token={uid}&{tok}");
                    }
                }
                let nickname = data
                    .get("nickname")
                    .or_else(|| data.get("mobileMask"))
                    .and_then(Value::as_str)
                    .unwrap_or("喜马拉雅用户")
                    .to_string();
                Ok(XimalayaQrStatus::Success { cookie, nickname })
            }
            other => {
                let msg = data.get("msg").and_then(Value::as_str).unwrap_or("未知状态");
                Err(format!("扫码状态异常（ret={other}）：{msg}"))
            }
        }
    }

    pub fn parse_album(&self, url_or_id: &str) -> Result<XimalayaAlbumResult, String> {
        let album_id = Self::extract_album_id(url_or_id)?;
        let url = format!("{PC_BASE}/simple-revision-for-pc/album/v1/getTracksList");

        let resp = self
            .client
            .get(&url)
            .query(&[
                ("albumId", album_id.as_str()),
                ("pageNum", "1"),
                ("pageSize", "30"),
                ("sort", "0"),
            ])
            .headers(self.headers())
            .send()
            .map_err(|e| format!("网络请求失败：{e}"))?;
        if !resp.status().is_success() {
            return Err(format!("HTTP {}", resp.status()));
        }
        let data: Value = resp.json().map_err(|e| format!("解析 JSON 失败：{e}"))?;
        if data.get("ret").and_then(Value::as_i64) != Some(0) {
            let msg = data.get("msg").and_then(Value::as_str).unwrap_or("解析失败");
            return Err(msg.to_string());
        }

        let title = data
            .pointer("/data/album/title")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let intro = data
            .pointer("/data/album/intro")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let cover = normalize_xima_cover(
            data.pointer("/data/album/cover")
                .or_else(|| data.pointer("/data/album/coverLarge"))
                .or_else(|| data.pointer("/data/album/coverMiddle"))
                .or_else(|| data.pointer("/data/album/coverUrl"))
                .and_then(Value::as_str)
                .unwrap_or(""),
        );

        let mut tracks = Vec::new();
        Self::collect_tracks(&data, &mut tracks);

        let mut page = 2usize;
        while tracks.len() < 300 && page <= 10 {
            let page_str = page.to_string();
            let Ok(resp2) = self
                .client
                .get(&url)
                .query(&[
                    ("albumId", album_id.as_str()),
                    ("pageNum", page_str.as_str()),
                    ("pageSize", "30"),
                    ("sort", "0"),
                ])
                .headers(self.headers())
                .send()
            else {
                break;
            };
            let Ok(d2) = resp2.json::<Value>() else {
                break;
            };
            let before = tracks.len();
            Self::collect_tracks(&d2, &mut tracks);
            if tracks.len() == before {
                break;
            }
            page += 1;
        }

        Ok(XimalayaAlbumResult {
            album_id,
            title,
            intro,
            tracks,
            cover,
        })
    }

    pub fn fetch_cover_url(&self, album_id: &str) -> Result<String, String> {
        let url = format!("{PC_BASE}/simple-revision-for-pc/album/v1/getTracksList");
        let resp = self
            .client
            .get(&url)
            .query(&[
                ("albumId", album_id),
                ("pageNum", "1"),
                ("pageSize", "1"),
                ("sort", "0"),
            ])
            .headers(self.headers())
            .send()
            .map_err(|e| format!("网络请求失败：{e}"))?;
        let data: Value = resp.json().map_err(|e| format!("解析 JSON 失败：{e}"))?;
        let raw = data
            .pointer("/data/album/cover")
            .or_else(|| data.pointer("/data/album/coverLarge"))
            .or_else(|| data.pointer("/data/album/coverMiddle"))
            .or_else(|| data.pointer("/data/album/coverUrl"))
            .and_then(Value::as_str)
            .unwrap_or("");
        Ok(normalize_xima_cover(raw))
    }

    fn collect_tracks(data: &Value, out: &mut Vec<XimalayaTrack>) {
        let Some(list) = data.pointer("/data/tracks").and_then(Value::as_array) else {
            return;
        };
        for t in list {
            let id = match t.get("id") {
                Some(Value::String(s)) => s.clone(),
                Some(Value::Number(n)) => n.to_string(),
                _ => String::new(),
            };
            out.push(XimalayaTrack {
                id,
                title: t.get("title").and_then(Value::as_str).unwrap_or("").to_string(),
                duration_sec: t.get("duration").and_then(Value::as_u64).unwrap_or(0),
                play_count: t.get("playCount").and_then(Value::as_u64).unwrap_or(0),
                checked: false,
                status: String::new(),
            });
        }
    }

    pub fn get_track_url(&self, track_id: &str, quality: i32, auto_downgrade: bool) -> Result<String, String> {
        let url = format!("{WWW_BASE}/mobile-playpage/track/v3/baseInfo/{track_id}");
        let resp = self
            .client
            .get(&url)
            .headers(self.headers())
            .send()
            .map_err(|e| format!("网络请求失败：{e}"))?;
        if !resp.status().is_success() {
            return Err(format!("HTTP {}", resp.status()));
        }
        let data: Value = resp.json().map_err(|e| format!("解析 JSON 失败：{e}"))?;
        let play_paths = data
            .pointer("/data/playPathList")
            .and_then(Value::as_array)
            .ok_or_else(|| "未找到播放路径".to_string())?;
        if play_paths.is_empty() {
            return Err("未找到播放路径".into());
        }

        let mut candidates: Vec<&Value> = Vec::new();
        if auto_downgrade {
            // 优先匹配目标音质，若为加密或无法解密则按音质由高到低自动降级
            let mut lower_or_eq: Vec<&Value> = play_paths
                .iter()
                .filter(|p| p.get("quality").and_then(Value::as_i64).unwrap_or(0) <= quality as i64)
                .collect();
            lower_or_eq.sort_by(|a, b| {
                let qa = a.get("quality").and_then(Value::as_i64).unwrap_or(0);
                let qb = b.get("quality").and_then(Value::as_i64).unwrap_or(0);
                qb.cmp(&qa)
            });
            candidates.extend(lower_or_eq);
            for p in play_paths {
                if p.get("quality").and_then(Value::as_i64).unwrap_or(0) > quality as i64 {
                    candidates.push(p);
                }
            }
        } else {
            let chosen = play_paths
                .iter()
                .find(|p| p.get("quality").and_then(Value::as_i64) == Some(quality as i64))
                .unwrap_or(&play_paths[0]);
            candidates.push(chosen);
        }

        for chosen in candidates {
            let raw_url = chosen.get("url").and_then(Value::as_str).unwrap_or("");
            if raw_url.is_empty() {
                continue;
            }
            let resolved = if raw_url.starts_with("http") {
                raw_url.to_string()
            } else {
                get_sound_crypt_link(raw_url)
            };
            if resolved.is_empty() {
                continue;
            }
            let lower = resolved.to_ascii_lowercase();
            let is_encrypted = lower.contains(".xm") || lower.contains(".mgg") || lower.contains(".qmc");
            if is_encrypted {
                if auto_downgrade {
                    continue;
                }
                return Err("该音质为加密音频（可在设置中开启自动降级）".into());
            }
            return Ok(resolved);
        }
        Err("音频链接解密失败或均为加密音频".into())
    }
}

fn normalize_xima_cover(raw: &str) -> String {
    let s = raw.trim();
    if s.is_empty() {
        return String::new();
    }
    if s.starts_with("https://") {
        s.to_string()
    } else if let Some(rest) = s.strip_prefix("http://") {
        format!("https://{rest}")
    } else if s.starts_with("//") {
        format!("https:{s}")
    } else {
        format!("https://imagev2.xmcdn.com/{}", s.trim_start_matches('/'))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_album_id_from_url_and_digits() {
        assert_eq!(
            XimalayaClient::extract_album_id("https://www.ximalaya.com/album/12345678").unwrap(),
            "12345678"
        );
        assert_eq!(XimalayaClient::extract_album_id("987654").unwrap(), "987654");
        assert!(XimalayaClient::extract_album_id("not-an-album").is_err());
    }
}
