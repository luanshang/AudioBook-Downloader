//! 喜马拉雅客户端：专辑解析、加密链接解密、单曲播放地址。

use crate::core::decrypt::{
    build_mpay_audio_url, decrypt_ximalaya_download_url, get_sound_crypt_link,
};
use crate::core::settings::{normalize_cookie, parse_cookie_parts};
use base64::Engine as _;
use regex::Regex;
use reqwest::blocking::Client;
use reqwest::header::{COOKIE, HeaderMap, HeaderValue, ORIGIN, REFERER, SET_COOKIE, USER_AGENT};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const PC_BASE: &str = "https://pc.ximalaya.com";
const WWW_BASE: &str = "https://www.ximalaya.com";
const SEARCH_BASE: &str = "https://searchwsa.ximalaya.com";
const PASSPORT_BASE: &str = "https://passport.ximalaya.com";
const PC_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36";
pub const PC_CLIENT_UA: &str = "Mozilla/5.0 (Windows NT 10.0; WOW64) AppleWebKit/537.36 (KHTML, like Gecko) ximalaya/4.0.15 Chrome/102.0.5005.167 Electron/19.1.1 Safari/537.36 4.0.15";

#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum XimalayaThirdParty {
    /// QQ 第三方登录（official thirdparty id = 2）
    Qq,
    /// 微信第三方登录（official thirdparty id = 12）
    WeChat,
    /// 新浪微博第三方登录（official thirdparty id = 1）
    Weibo,
}

#[allow(dead_code)]
impl XimalayaThirdParty {
    pub fn id(self) -> u32 {
        match self {
            Self::Qq => 2,
            Self::WeChat => 12,
            Self::Weibo => 1,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Qq => "QQ",
            Self::WeChat => "微信",
            Self::Weibo => "微博",
        }
    }
}

#[derive(Clone, Debug)]
pub struct XimalayaQrGen {
    pub qr_id: String,
    pub png_bytes: Vec<u8>,
    pub pc_client: bool,
    pub device_cookie: String,
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct XimalayaWeChatQrGen {
    pub uuid: String,
    pub redirect_uri: String,
    pub state: String,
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
    user_agent: String,
    pc_client: bool,
    xm_sign: String,
}

impl XimalayaClient {
    pub fn new(cookie: String) -> Self {
        let pc_client = cookie.contains("1&_device=win32&");
        let client = Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(20))
            .build()
            .unwrap_or_else(|_| Client::new());
        Self {
            client,
            cookie,
            user_agent: if pc_client {
                PC_CLIENT_UA.to_string()
            } else {
                PC_UA.to_string()
            },
            pc_client,
            xm_sign: String::new(),
        }
    }

    pub fn from_config(cookie: &str, mode: &str, auth: &Map<String, Value>) -> Self {
        let merged_cookie = build_effective_ximalaya_cookie(cookie, mode, auth);
        let pc_client = mode.eq_ignore_ascii_case("pc_client")
            || merged_cookie.contains("1&_device=win32&")
            || auth.contains_key("1&_device");
        let custom_ua = auth
            .get("User-Agent")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty() && s.is_ascii())
            .map(str::to_string);
        let xm_sign = auth
            .get("xm-sign")
            .or_else(|| auth.get("xm_sign"))
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or("")
            .to_string();
        let user_agent = custom_ua.unwrap_or_else(|| {
            if pc_client {
                PC_CLIENT_UA.to_string()
            } else {
                PC_UA.to_string()
            }
        });
        let client = Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(20))
            .build()
            .unwrap_or_else(|_| Client::new());
        Self {
            client,
            cookie: merged_cookie,
            user_agent,
            pc_client,
            xm_sign,
        }
    }

    fn headers(&self) -> HeaderMap {
        let mut h = HeaderMap::new();
        let ua_val = HeaderValue::from_str(&self.user_agent)
            .unwrap_or_else(|_| HeaderValue::from_static(PC_UA));
        h.insert(USER_AGENT, ua_val);
        h.insert("Accept", HeaderValue::from_static("application/json, text/plain, */*"));
        h.insert(REFERER, HeaderValue::from_static("https://www.ximalaya.com/"));
        if self.pc_client {
            h.insert(ORIGIN, HeaderValue::from_static("https://www.ximalaya.com"));
        }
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

    /// 生成喜马拉雅官方扫码登录二维码（支持网页版与 PC 客户端版 `source=喜马拉雅电脑版`）。
    #[allow(dead_code)]
    pub fn qr_generate(&self) -> Result<XimalayaQrGen, String> {
        self.qr_generate_with_mode(true)
    }

    pub fn qr_generate_with_mode(&self, pc_client: bool) -> Result<XimalayaQrGen, String> {
        let device_cookie = if pc_client {
            format!("1&_device=win32&{}&4.0.15", generate_device_uuid())
        } else {
            String::new()
        };
        let url = if pc_client {
            format!("{PASSPORT_BASE}/web/qrCode/gen?level=L&source=%E5%96%9C%E9%A9%AC%E6%8B%89%E9%9B%85%E7%94%B5%E8%84%91%E7%89%88")
        } else {
            format!("{PASSPORT_BASE}/web/qrCode/gen?level=L")
        };
        let mut req = self
            .client
            .get(&url)
            .header(USER_AGENT, if pc_client { PC_CLIENT_UA } else { PC_UA })
            .header("Accept", "application/json, text/plain, */*")
            .header(
                REFERER,
                if pc_client {
                    "https://passport.ximalaya.com"
                } else {
                    "https://www.ximalaya.com/"
                },
            );
        if pc_client {
            req = req
                .header(ORIGIN, "https://passport.ximalaya.com")
                .header(COOKIE, &device_cookie);
        }
        let resp = req
            .send()
            .map_err(|e| format!("获取二维码失败：{e}"))?;
        if !resp.status().is_success() {
            return Err(format!("获取二维码 HTTP {}", resp.status()));
        }
        let mut merged_device = device_cookie;
        for val in resp.headers().get_all(SET_COOKIE) {
            if let Ok(s) = val.to_str() {
                if let Some(pair) = s.split(';').next() {
                    let p = pair.trim();
                    if p.contains('=') {
                        if merged_device.is_empty() {
                            merged_device = p.to_string();
                        } else {
                            merged_device.push_str("; ");
                            merged_device.push_str(p);
                        }
                    }
                }
            }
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
        Ok(XimalayaQrGen {
            qr_id,
            png_bytes,
            pc_client,
            device_cookie: normalize_cookie(&merged_device),
        })
    }

    /// 轮询喜马拉雅扫码状态；登录成功时自动提取 `Set-Cookie` 与昵称。
    #[allow(dead_code)]
    pub fn qr_check(&self, qr_id: &str) -> Result<XimalayaQrStatus, String> {
        self.qr_check_with_mode(qr_id, false, "")
    }

    pub fn qr_check_with_mode(
        &self,
        qr_id: &str,
        pc_client: bool,
        device_cookie: &str,
    ) -> Result<XimalayaQrStatus, String> {
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let url = format!("{PASSPORT_BASE}/web/qrCode/check/{qr_id}/{ts}");
        let mut req = self
            .client
            .get(&url)
            .header(USER_AGENT, if pc_client { PC_CLIENT_UA } else { PC_UA })
            .header("Accept", "application/json, text/plain, */*")
            .header(
                REFERER,
                if pc_client {
                    "https://passport.ximalaya.com"
                } else {
                    "https://www.ximalaya.com/"
                },
            );
        if pc_client {
            req = req.header(ORIGIN, "https://passport.ximalaya.com");
            if !device_cookie.trim().is_empty() {
                req = req.header(COOKIE, device_cookie.trim());
            }
        }
        let resp = req
            .send()
            .map_err(|e| format!("轮询扫码状态失败：{e}"))?;

        let mut cookie_parts: Vec<String> = Vec::new();
        if !device_cookie.trim().is_empty() {
            cookie_parts.push(device_cookie.trim().to_string());
        }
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
                if !cookie.contains("1&_token=") {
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
                        if cookie.is_empty() {
                            cookie = format!("1&_token={uid}&{tok}");
                        } else {
                            cookie = normalize_cookie(&format!("{cookie}; 1&_token={uid}&{tok}"));
                        }
                    }
                }
                let mut nickname = data
                    .get("nickname")
                    .or_else(|| data.get("mobileMask"))
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim()
                    .to_string();
                if nickname.is_empty() && !cookie.is_empty() {
                    let verify_client = XimalayaClient::new(cookie.clone());
                    if let Ok(nick) = verify_client.fetch_current_user_nickname() {
                        nickname = nick;
                    }
                }
                if nickname.is_empty() {
                    nickname = if pc_client {
                        "喜马拉雅 PC 用户".to_string()
                    } else {
                        "喜马拉雅用户".to_string()
                    };
                }
                Ok(XimalayaQrStatus::Success { cookie, nickname })
            }
            other => {
                let msg = data.get("msg").and_then(Value::as_str).unwrap_or("未知状态");
                Err(format!("扫码状态异常（ret={other}）：{msg}"))
            }
        }
    }

    /// 获取喜马拉雅官方第三方登录授权页地址（QQ=2、微信=12、微博=1）。
    #[allow(dead_code)]
    pub fn thirdparty_authorize_url(&self, provider: XimalayaThirdParty) -> Result<String, String> {
        let url = format!(
            "{PASSPORT_BASE}/thirdparty-web/v1/auth/{}/authorize?next=login",
            provider.id()
        );
        let resp = self
            .client
            .get(&url)
            .header(USER_AGENT, PC_CLIENT_UA)
            .header(ORIGIN, "https://passport.ximalaya.com")
            .header(REFERER, "https://passport.ximalaya.com/")
            .send()
            .map_err(|e| format!("获取{}登录授权地址失败：{e}", provider.label()))?;
        if !resp.status().is_success() {
            return Err(format!(
                "获取{}授权地址 HTTP {}",
                provider.label(),
                resp.status()
            ));
        }
        let data: Value = resp
            .json()
            .map_err(|e| format!("解析{}授权响应失败：{e}", provider.label()))?;
        if data.get("ret").and_then(Value::as_i64) != Some(0) {
            let msg = data.get("msg").and_then(Value::as_str).unwrap_or("未知错误");
            return Err(format!("获取{}授权失败：{msg}", provider.label()));
        }
        let auth_url = data
            .get("url")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        if auth_url.is_empty() {
            return Err(format!("{}授权地址为空", provider.label()));
        }
        Ok(auth_url)
    }

    /// 生成喜马拉雅微信第三方登录二维码（直接拉取微信开放平台 `qrconnect` 官方二维码）。
    #[allow(dead_code)]
    pub fn wechat_qr_generate(&self) -> Result<XimalayaWeChatQrGen, String> {
        let wx_url = self.thirdparty_authorize_url(XimalayaThirdParty::WeChat)?;
        let redirect_uri = extract_query_param(&wx_url, "redirect_uri")
            .map(|v| percent_decode(&v))
            .filter(|v| !v.is_empty())
            .ok_or_else(|| "未解析到微信回调地址".to_string())?;
        let state = extract_query_param(&wx_url, "state").unwrap_or_else(|| "null".to_string());

        let html = self
            .client
            .get(&wx_url)
            .header(USER_AGENT, PC_UA)
            .send()
            .map_err(|e| format!("加载微信登录页失败：{e}"))?
            .text()
            .map_err(|e| format!("读取微信登录页失败：{e}"))?;

        let re = Regex::new(r"/connect/qrcode/([a-zA-Z0-9_-]+)").map_err(|e| e.to_string())?;
        let uuid = re
            .captures(&html)
            .and_then(|c| c.get(1))
            .map(|m| m.as_str().to_string())
            .ok_or_else(|| "未能提取微信二维码 UUID".to_string())?;

        let qr_img_url = format!("https://open.weixin.qq.com/connect/qrcode/{uuid}");
        let png_bytes = self
            .client
            .get(&qr_img_url)
            .header(USER_AGENT, PC_UA)
            .header(REFERER, &wx_url)
            .send()
            .map_err(|e| format!("下载微信二维码失败：{e}"))?
            .bytes()
            .map_err(|e| format!("读取微信二维码字节失败：{e}"))?
            .to_vec();
        if png_bytes.is_empty() {
            return Err("微信二维码图片为空".into());
        }
        Ok(XimalayaWeChatQrGen {
            uuid,
            redirect_uri,
            state,
            png_bytes,
        })
    }

    /// 轮询微信 OAuth2 扫码状态；扫码确认后自动回调喜马拉雅换取 `1&_token` Cookie 与昵称。
    #[allow(dead_code)]
    pub fn wechat_qr_check(
        &self,
        uuid: &str,
        redirect_uri: &str,
        state: &str,
    ) -> Result<XimalayaQrStatus, String> {
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let poll_url = format!(
            "https://long.open.weixin.qq.com/connect/l/qrconnect?uuid={uuid}&_={ts}"
        );
        let poll_client = Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(30))
            .build()
            .unwrap_or_else(|_| Client::new());
        let body = poll_client
            .get(&poll_url)
            .header(USER_AGENT, PC_UA)
            .header(REFERER, "https://open.weixin.qq.com/")
            .send()
            .map_err(|e| format!("轮询微信扫码状态失败：{e}"))?
            .text()
            .map_err(|e| format!("读取微信扫码响应失败：{e}"))?;

        let (errcode, wx_code) = parse_wechat_qr_poll(&body);
        match errcode {
            408 => Ok(XimalayaQrStatus::Waiting),
            404 => Ok(XimalayaQrStatus::Scanned),
            402 | 403 | 500 => Ok(XimalayaQrStatus::Expired),
            405 => {
                let code = wx_code.ok_or_else(|| "微信授权成功但未返回 code".to_string())?;
                self.complete_thirdparty_callback(redirect_uri, &code, state, "微信用户")
            }
            other => Err(format!("微信扫码状态异常（errcode={other}）")),
        }
    }

    /// 跟踪第三方 OAuth 回调链，提取喜马拉雅 `1&_token` Cookie，并在需要时调用 `/web/login/thirdparty/v1`。
    #[allow(dead_code)]
    fn complete_thirdparty_callback(
        &self,
        redirect_uri: &str,
        code: &str,
        state: &str,
        fallback_nick: &str,
    ) -> Result<XimalayaQrStatus, String> {
        let sep = if redirect_uri.contains('?') { '&' } else { '?' };
        let mut next_url = format!("{redirect_uri}{sep}code={code}&state={state}");
        let device_cookie = format!("1&_device=win32&{}&4.0.15", generate_device_uuid());
        let mut cookie_jar: Vec<String> = vec![device_cookie];

        let no_redirect_client = Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(20))
            .build()
            .unwrap_or_else(|_| Client::new());

        let mut thirdparty_key: Option<String> = None;
        for _ in 0..8 {
            let cookie_header = normalize_cookie(&cookie_jar.join("; "));
            let resp = no_redirect_client
                .get(&next_url)
                .header(USER_AGENT, PC_CLIENT_UA)
                .header(COOKIE, &cookie_header)
                .send()
                .map_err(|e| format!("回调喜马拉雅授权失败：{e}"))?;

            for val in resp.headers().get_all(SET_COOKIE) {
                if let Ok(s) = val.to_str() {
                    if let Some(pair) = s.split(';').next() {
                        let p = pair.trim();
                        if p.contains('=') {
                            cookie_jar.push(p.to_string());
                        }
                    }
                }
            }

            if let Some(loc) = resp.headers().get(reqwest::header::LOCATION).and_then(|v| v.to_str().ok()) {
                let resolved = if loc.starts_with("http://") || loc.starts_with("https://") {
                    loc.to_string()
                } else if loc.starts_with("//") {
                    format!("https:{loc}")
                } else if loc.starts_with('/') {
                    format!("{PASSPORT_BASE}{loc}")
                } else {
                    loc.to_string()
                };
                if let Some(k) = extract_query_param(&resolved, "key") {
                    if !k.is_empty() {
                        thirdparty_key = Some(percent_decode(&k));
                    }
                }
                next_url = resolved;
            } else {
                break;
            }
        }

        let mut final_cookie = normalize_cookie(&cookie_jar.join("; "));
        if !final_cookie.contains("1&_token=") {
            if let Some(key) = thirdparty_key {
                let resp = self
                    .client
                    .post(format!("{PASSPORT_BASE}/web/login/thirdparty/v1"))
                    .header(USER_AGENT, PC_CLIENT_UA)
                    .header(ORIGIN, "https://passport.ximalaya.com")
                    .header(REFERER, "https://passport.ximalaya.com/")
                    .header(COOKIE, &final_cookie)
                    .json(&serde_json::json!({ "key": key }))
                    .send()
                    .map_err(|e| format!("换取喜马拉雅第三方登录凭证失败：{e}"))?;
                for val in resp.headers().get_all(SET_COOKIE) {
                    if let Ok(s) = val.to_str() {
                        if let Some(pair) = s.split(';').next() {
                            let p = pair.trim();
                            if p.contains('=') {
                                cookie_jar.push(p.to_string());
                            }
                        }
                    }
                }
                final_cookie = normalize_cookie(&cookie_jar.join("; "));
            }
        }

        if !final_cookie.contains("1&_token=") {
            return Err("第三方授权已返回，但未获取到 1&_token（可能该微信/QQ 尚未绑定手机号或需在浏览器完成绑定）".into());
        }

        let verify_client = XimalayaClient::new(final_cookie.clone());
        let nickname = verify_client
            .fetch_current_user_nickname()
            .unwrap_or_else(|_| fallback_nick.to_string());
        Ok(XimalayaQrStatus::Success {
            cookie: final_cookie,
            nickname,
        })
    }

    /// 联网校验当前登录态并获取喜马拉雅用户昵称。
    pub fn fetch_current_user_nickname(&self) -> Result<String, String> {
        if self.cookie.trim().is_empty() {
            return Err("未提供 Cookie".into());
        }
        // 1. PC 客户端用户信息接口
        let pc_url = format!("{PC_BASE}/simple-revision-for-pc/explore/getUserSummaryInfo");
        if let Ok(resp) = self.client.get(&pc_url).headers(self.headers()).send() {
            if resp.status().is_success() {
                if let Ok(data) = resp.json::<Value>() {
                    if data.get("ret").and_then(Value::as_i64) == Some(0) {
                        for ptr in ["/data/nickname", "/data/nickName", "/data/userInfo/nickname"] {
                            if let Some(nick) = data.pointer(ptr).and_then(Value::as_str) {
                                let t = nick.trim();
                                if !t.is_empty() {
                                    return Ok(t.to_string());
                                }
                            }
                        }
                    }
                }
            }
        }
        // 2. 网页版当前用户信息接口
        let web_url = format!("{WWW_BASE}/revision/main/getCurrentUserInfo");
        let resp = self
            .client
            .get(&web_url)
            .headers(self.headers())
            .send()
            .map_err(|e| format!("校验用户信息失败：{e}"))?;
        if !resp.status().is_success() {
            return Err(format!("校验用户信息 HTTP {}", resp.status()));
        }
        let data: Value = resp.json().map_err(|e| format!("解析用户信息失败：{e}"))?;
        if data.get("ret").and_then(Value::as_i64) == Some(200)
            || data.get("ret").and_then(Value::as_i64) == Some(0)
        {
            for ptr in ["/data/nickname", "/data/nickName", "/data/userName"] {
                if let Some(nick) = data.pointer(ptr).and_then(Value::as_str) {
                    let t = nick.trim();
                    if !t.is_empty() {
                        return Ok(t.to_string());
                    }
                }
            }
        }
        Err("未获取到已登录用户昵称（Cookie 可能已失效）".into())
    }

    /// 解析喜马拉雅专辑（默认仅拉取第 1 页共 30 集，快速打开）。
    pub fn parse_album(&self, url_or_id: &str) -> Result<XimalayaAlbumResult, String> {
        self.parse_album_with_pages(url_or_id, 1, 1)
    }

    /// 全量解析喜马拉雅专辑所有节目分页。
    pub fn parse_album_all(&self, url_or_id: &str) -> Result<XimalayaAlbumResult, String> {
        self.parse_album_with_pages(url_or_id, 1, 200)
    }

    /// 按起始页与最大页数分页解析喜马拉雅专辑（每页 30 集）。
    pub fn parse_album_with_pages(
        &self,
        url_or_id: &str,
        start_page: usize,
        max_pages: usize,
    ) -> Result<XimalayaAlbumResult, String> {
        let album_id = Self::extract_album_id(url_or_id)?;
        let start_page = start_page.max(1);
        let end_page = start_page.saturating_add(max_pages.max(1)).saturating_sub(1);

        // 1. 主接口：www.ximalaya.com/revision/play/v1/show（免费与 VIP 专辑均可分页返回节目列表）
        let show_url = format!("{WWW_BASE}/revision/play/v1/show");
        let mut title = String::new();
        let mut intro = String::new();
        let mut cover = String::new();
        let mut tracks: Vec<XimalayaTrack> = Vec::new();

        for page in start_page..=end_page {
            let page_str = page.to_string();
            let Ok(resp) = self
                .client
                .get(&show_url)
                .query(&[
                    ("id", album_id.as_str()),
                    ("num", page_str.as_str()),
                    ("sort", "0"),
                    ("size", "30"),
                    ("ptype", "0"),
                ])
                .headers(self.headers())
                .send()
            else {
                break;
            };
            if !resp.status().is_success() {
                break;
            }
            let Ok(data) = resp.json::<Value>() else {
                break;
            };
            let ret = data.get("ret").and_then(Value::as_i64).unwrap_or(-1);
            if ret != 200 && ret != 0 {
                break;
            }
            let before = tracks.len();
            if let Some(list) = data.pointer("/data/tracksAudioPlay").and_then(Value::as_array) {
                for t in list {
                    let id = match t.get("trackId").or_else(|| t.get("id")) {
                        Some(Value::String(s)) => s.clone(),
                        Some(Value::Number(n)) => n.to_string(),
                        _ => String::new(),
                    };
                    if id.is_empty() {
                        continue;
                    }
                    if title.is_empty() {
                        if let Some(aname) = t.get("albumName").and_then(Value::as_str) {
                            if !aname.trim().is_empty() {
                                title = aname.trim().to_string();
                            }
                        }
                    }
                    if cover.is_empty() {
                        let raw_cov = t
                            .get("albumCoverPath")
                            .or_else(|| t.get("trackCoverPath"))
                            .and_then(Value::as_str)
                            .unwrap_or("");
                        let norm = normalize_xima_cover(raw_cov);
                        if !norm.is_empty() {
                            cover = norm;
                        }
                    }
                    tracks.push(XimalayaTrack {
                        id,
                        title: t
                            .get("trackName")
                            .or_else(|| t.get("title"))
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_string(),
                        duration_sec: t.get("duration").and_then(Value::as_u64).unwrap_or(0),
                        play_count: t.get("playCount").and_then(Value::as_u64).unwrap_or(0),
                        checked: false,
                        status: String::new(),
                    });
                }
            }
            let has_more = data
                .pointer("/data/hasMore")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            if tracks.len() == before || !has_more {
                break;
            }
        }

        // 补充专辑标题 / 简介 / 封面（来自官方 PC 专辑基础信息接口）
        if title.is_empty() || cover.is_empty() || intro.is_empty() {
            let info_url = format!("{PC_BASE}/simple-revision-for-pc/album/v1/simple");
            if let Ok(resp) = self
                .client
                .get(&info_url)
                .query(&[("albumId", album_id.as_str())])
                .headers(self.headers())
                .send()
            {
                if let Ok(info) = resp.json::<Value>() {
                    if title.is_empty() {
                        if let Some(t) = info
                            .pointer("/data/albumPageMainInfo/albumTitle")
                            .and_then(Value::as_str)
                        {
                            title = t.trim().to_string();
                        }
                    }
                    if intro.is_empty() {
                        if let Some(s) = info
                            .pointer("/data/albumPageMainInfo/richIntro")
                            .or_else(|| info.pointer("/data/albumPageMainInfo/shortIntro"))
                            .and_then(Value::as_str)
                        {
                            intro = s.trim().to_string();
                        }
                    }
                    if cover.is_empty() {
                        if let Some(c) = info
                            .pointer("/data/albumPageMainInfo/cover")
                            .and_then(Value::as_str)
                        {
                            cover = normalize_xima_cover(c);
                        }
                    }
                }
            }
        }

        if !tracks.is_empty() {
            return Ok(XimalayaAlbumResult {
                album_id,
                title,
                intro,
                tracks,
                cover,
            });
        }

        // 2. 备用接口：pc.ximalaya.com/simple-revision-for-pc/album/v1/getTracksList（兼容 ret=200 与 ret=0）
        let url = format!("{PC_BASE}/simple-revision-for-pc/album/v1/getTracksList");
        let first_page_str = start_page.to_string();
        let resp = self
            .client
            .get(&url)
            .query(&[
                ("albumId", album_id.as_str()),
                ("pageNum", first_page_str.as_str()),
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
        let ret = data.get("ret").and_then(Value::as_i64).unwrap_or(-1);
        if ret != 0 && ret != 200 {
            let msg = data.get("msg").and_then(Value::as_str).unwrap_or("接口返回异常");
            return Err(format!("{msg}（ret={ret}）"));
        }

        if title.is_empty() {
            title = data
                .pointer("/data/album/title")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
        }
        if intro.is_empty() {
            intro = data
                .pointer("/data/album/intro")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
        }
        if cover.is_empty() {
            cover = normalize_xima_cover(
                data.pointer("/data/album/cover")
                    .or_else(|| data.pointer("/data/album/coverLarge"))
                    .or_else(|| data.pointer("/data/album/coverMiddle"))
                    .or_else(|| data.pointer("/data/album/coverUrl"))
                    .and_then(Value::as_str)
                    .unwrap_or(""),
            );
        }

        Self::collect_tracks(&data, &mut tracks);

        let mut page = start_page + 1;
        while page <= end_page {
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

        if tracks.is_empty() {
            return Err("该专辑暂未获取到可显示节目（可能需登录后查看或已下架）".into());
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
        let url = format!("{PC_BASE}/simple-revision-for-pc/album/v1/simple");
        let resp = self
            .client
            .get(&url)
            .query(&[("albumId", album_id)])
            .headers(self.headers())
            .send()
            .map_err(|e| format!("网络请求失败：{e}"))?;
        let data: Value = resp.json().map_err(|e| format!("解析 JSON 失败：{e}"))?;
        let raw = data
            .pointer("/data/albumPageMainInfo/cover")
            .or_else(|| data.pointer("/data/album/cover"))
            .or_else(|| data.pointer("/data/album/coverLarge"))
            .and_then(Value::as_str)
            .unwrap_or("");
        Ok(normalize_xima_cover(raw))
    }

    fn collect_tracks(data: &Value, out: &mut Vec<XimalayaTrack>) {
        let Some(list) = data.pointer("/data/tracks").and_then(Value::as_array) else {
            return;
        };
        for t in list {
            let id = match t.get("trackId").or_else(|| t.get("id")) {
                Some(Value::String(s)) => s.clone(),
                Some(Value::Number(n)) => n.to_string(),
                _ => String::new(),
            };
            if id.is_empty() {
                continue;
            }
            out.push(XimalayaTrack {
                id,
                title: t
                    .get("title")
                    .or_else(|| t.get("trackName"))
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                duration_sec: t.get("duration").and_then(Value::as_u64).unwrap_or(0),
                play_count: t.get("playCount").and_then(Value::as_u64).unwrap_or(0),
                checked: false,
                status: String::new(),
            });
        }
    }

    pub fn get_track_url(&self, track_id: &str, quality: i32, auto_downgrade: bool) -> Result<String, String> {
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);

        // 0. 官方 PC 客户端下载接口：mobile.ximalaya.com/mobile/download/v2/track/{trackId}/ts-{ts}
        // 支持已登录 VIP 全四档音质（0=标准 24k, 1=高清 64k, 2=超高 128k, 3=无损 256k），需要抓包请求头中的 xm-sign
        let mut dl_v2_err: Option<String> = None;
        if !self.xm_sign.is_empty() {
            let target_q = (quality.clamp(1, 4) - 1) as usize;
            let levels: Vec<usize> = if auto_downgrade {
                (0..=target_q).rev().collect()
            } else {
                vec![target_q]
            };
            for ql in levels {
                let ql_str = ql.to_string();
                let dl_url = format!(
                    "https://mobile.ximalaya.com/mobile/download/v2/track/{track_id}/ts-{ts}"
                );
                let mut h = self.headers();
                h.insert(ORIGIN, HeaderValue::from_static("https://mobile.ximalaya.com"));
                h.insert(REFERER, HeaderValue::from_static("https://mobile.ximalaya.com"));
                if let Ok(v) = HeaderValue::from_str(&self.xm_sign) {
                    h.insert("xm-sign", v);
                }
                match self
                    .client
                    .get(&dl_url)
                    .query(&[
                        ("trackId", track_id),
                        ("device", "win32"),
                        ("trackQualityLevel", ql_str.as_str()),
                    ])
                    .headers(h)
                    .send()
                {
                    Ok(resp) if resp.status().is_success() => {
                        if let Ok(data) = resp.json::<Value>() {
                            if data.get("ret").and_then(Value::as_i64) == Some(0) {
                                let raw = data
                                    .pointer("/data/downloadAacUrl")
                                    .or_else(|| data.pointer("/data/downloadUrl"))
                                    .and_then(Value::as_str)
                                    .unwrap_or("");
                                let decoded = decrypt_ximalaya_download_url(raw);
                                if decoded.starts_with("http://") || decoded.starts_with("https://") {
                                    if !auto_downgrade || !is_encrypted_audio_url(&decoded) {
                                        return Ok(decoded);
                                    }
                                    dl_v2_err = Some("当前档位返回加密音频，正在尝试降级".into());
                                    continue;
                                }
                            } else {
                                let ret = data.get("ret").and_then(Value::as_i64).unwrap_or(-1);
                                let msg = data.get("msg").and_then(Value::as_str).unwrap_or("未知错误");
                                dl_v2_err = Some(format!("download/v2 返回 ret={ret}：{msg}"));
                            }
                        }
                    }
                    Ok(resp) => {
                        dl_v2_err = Some(format!("download/v2 HTTP {}", resp.status()));
                    }
                    Err(e) => {
                        dl_v2_err = Some(format!("请求 download/v2 失败：{e}"));
                    }
                }
            }
        }

        // 1. 尝试 PC 客户端免费音频接口（直接返回清晰直链）
        let pc_audio_url = format!("{PC_BASE}/simple-revision-for-pc/play/v1/audio");
        if let Ok(resp) = self
            .client
            .get(&pc_audio_url)
            .query(&[("id", track_id), ("ptype", "1")])
            .headers(self.headers())
            .send()
        {
            if resp.status().is_success() {
                if let Ok(data) = resp.json::<Value>() {
                    if let Some(src) = data.pointer("/data/src").and_then(Value::as_str) {
                        let s = src.trim();
                        if s.starts_with("http://") || s.starts_with("https://") {
                            return Ok(s.to_string());
                        }
                    }
                }
            }
        }

        // 2. 官方 PC 客户端 mpay 接口（支持免费试听与部分授权音频）
        let ts_str = ts.to_string();
        let mpay_err: Option<String>;
        let mpay_url = format!("https://mpay.ximalaya.com/mobile/track/pay/{track_id}/{ts}");
        match self
            .client
            .get(&mpay_url)
            .query(&[
                ("device", "pc"),
                ("isBackend", "true"),
                ("_", ts_str.as_str()),
            ])
            .headers(self.headers())
            .send()
        {
            Ok(resp) => {
                let status = resp.status();
                if status.is_success() {
                    match resp.json::<Value>() {
                        Ok(data) => {
                            let ret = data.get("ret").and_then(Value::as_i64).unwrap_or(-1);
                            if ret == 0 {
                                let raw_domain =
                                    data.get("domain").and_then(Value::as_str).unwrap_or("");
                                let domain = if raw_domain == "http://audiopay.cos.xmcdn.com" {
                                    "https://audiopay.cos.xmcdn.com"
                                } else if raw_domain.contains("audio.pay.xmcdn.com") {
                                    "https://vod.xmcdn.com"
                                } else {
                                    raw_domain
                                };
                                let api_ver = data
                                    .get("apiVersion")
                                    .and_then(Value::as_str)
                                    .unwrap_or("1.0.0");
                                let seed = data.get("seed").and_then(Value::as_u64).unwrap_or(0);
                                let file_id =
                                    data.get("fileId").and_then(Value::as_str).unwrap_or("");
                                let ep = data.get("ep").and_then(Value::as_str).unwrap_or("");
                                let duration =
                                    data.get("duration").and_then(Value::as_u64).unwrap_or(0);
                                if let Some(url) = build_mpay_audio_url(
                                    domain, api_ver, seed, file_id, ep, duration,
                                ) {
                                    if !auto_downgrade || !is_encrypted_audio_url(&url) {
                                        return Ok(url);
                                    }
                                    mpay_err = Some(
                                        "mpay 返回加密音频，已开启自动降级尝试备用音质".into(),
                                    );
                                } else {
                                    let auth = data
                                        .get("isAuthorized")
                                        .and_then(Value::as_bool)
                                        .unwrap_or(false);
                                    mpay_err = Some(format!(
                                        "mpay 未返回可用音频地址（isAuthorized={auth}, fileId为空={}）",
                                        file_id.is_empty()
                                    ));
                                }
                            } else {
                                let msg = data
                                    .get("msg")
                                    .and_then(Value::as_str)
                                    .unwrap_or("未知错误");
                                mpay_err = Some(format!("mpay 返回 ret={ret}：{msg}"));
                            }
                        }
                        Err(e) => mpay_err = Some(format!("解析 mpay 响应失败：{e}")),
                    }
                } else {
                    mpay_err = Some(format!("mpay HTTP {status}"));
                }
            }
            Err(e) => mpay_err = Some(format!("请求 mpay 失败：{e}")),
        }

        // 3. 备用接口：mobile-playpage/track/v3/baseInfo/{ts}?device=web&trackId={track_id}&trackQualityLevel={0..=3}
        // 注：官方 trackQualityLevel 从 0 开始（0=标准24k, 1=高清64k, 2=超高128k, 3=无损256k）
        let q_level = (quality.clamp(1, 4) - 1).to_string();
        let url = format!("{WWW_BASE}/mobile-playpage/track/v3/baseInfo/{ts}");
        let resp = self
            .client
            .get(&url)
            .query(&[
                ("device", "web"),
                ("trackId", track_id),
                ("trackQualityLevel", q_level.as_str()),
            ])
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
            .ok_or_else(|| {
                let base_msg = data
                    .get("msg")
                    .and_then(Value::as_str)
                    .unwrap_or("未找到播放路径");
                let mut parts = Vec::new();
                if let Some(de) = dl_v2_err {
                    parts.push(de);
                }
                if let Some(me) = mpay_err {
                    parts.push(me);
                }
                parts.push(format!("备用接口：{base_msg}"));
                if self.xm_sign.is_empty() {
                    parts.push("提示：下载/播放 VIP 音频请在「登录配置 → 喜马拉雅 (PC 客户端)」粘贴含 xm-sign 请求头的 cURL".into());
                }
                parts.join("；")
            })?;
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
            let is_encrypted = is_encrypted_audio_url(&resolved);
            if is_encrypted && auto_downgrade {
                continue;
            }
            return Ok(resolved);
        }
        Err("音频链接解密失败或均为加密音频".into())
    }
}

fn is_encrypted_audio_url(url: &str) -> bool {
    let path = url
        .split('?')
        .next()
        .unwrap_or(url)
        .split('#')
        .next()
        .unwrap_or(url)
        .to_ascii_lowercase();
    path.ends_with(".xm")
        || path.ends_with(".x2m")
        || path.ends_with(".mgg")
        || path.ends_with(".qmc")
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

/// 将 `ximalaya_cookie` 与 PC 客户端认证 JSON 合并为最终发送的 Cookie 字符串。
pub fn build_effective_ximalaya_cookie(
    cookie: &str,
    mode: &str,
    auth: &Map<String, Value>,
) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(auth_cookie) = auth.get("Cookie").and_then(Value::as_str) {
        if !auth_cookie.trim().is_empty() {
            parts.push(auth_cookie.trim().to_string());
        }
    }
    if !cookie.trim().is_empty() {
        parts.push(cookie.trim().to_string());
    }
    for key in ["1&_device", "1&remember_me", "1&_token", "1_l_flag"] {
        if let Some(v) = auth.get(key).and_then(Value::as_str) {
            let trimmed = v.trim();
            if !trimmed.is_empty() {
                parts.push(format!("{key}={trimmed}"));
            }
        }
    }
    let merged = normalize_cookie(&parts.join("; "));
    if mode.eq_ignore_ascii_case("pc_client")
        && !merged.is_empty()
        && !merged.contains("1&_device=")
    {
        return normalize_cookie(&format!(
            "1&_device=win32&{}&4.0.15; {merged}",
            generate_device_uuid()
        ));
    }
    merged
}

/// 智能解析喜马拉雅 PC 客户端 / 浏览器 / Reqable 抓包文本，返回 `(规范化 Cookie, 认证参数 Map)`。
pub fn parse_ximalaya_capture(raw: &str) -> (String, Map<String, Value>) {
    let text = raw.trim();
    let mut auth = Map::new();
    if text.is_empty() {
        return (String::new(), auth);
    }

    // 1. JSON 格式直接读取
    if let Ok(Value::Object(obj)) = serde_json::from_str::<Value>(text) {
        let mut cookie_raw = String::new();
        for (k, v) in obj {
            let val = match v {
                Value::String(s) => s,
                Value::Number(n) => n.to_string(),
                Value::Bool(b) => b.to_string(),
                _ => continue,
            };
            let trimmed = val.trim().to_string();
            if trimmed.is_empty() {
                continue;
            }
            if k.eq_ignore_ascii_case("cookie") || k == "ximalaya_cookie" {
                cookie_raw = trimmed;
            } else {
                auth.insert(k, Value::String(trimmed));
            }
        }
        let eff = build_effective_ximalaya_cookie(&cookie_raw, "pc_client", &auth);
        if !eff.is_empty() {
            auth.insert("Cookie".into(), Value::String(eff.clone()));
        }
        return (eff, auth);
    }

    // 2. 原始 HTTP 请求 / cURL 提取 Cookie、User-Agent 与 xm-sign
    let mut cookie_line = String::new();
    let mut ua_line = String::new();
    let mut xm_sign_line = String::new();
    for line in text.lines() {
        let l = line.trim();
        // 兼容 cURL `-H 'Key: Val'` 行
        let stripped = l
            .trim_start_matches("-H")
            .trim_start_matches("--header")
            .trim()
            .trim_end_matches('^')
            .trim_end_matches('\\')
            .trim()
            .trim_matches('\'')
            .trim_matches('"');
        if let Some((name, val)) = stripped.split_once(':') {
            let k = name.trim();
            let v = val.trim().trim_matches('"').trim_matches('\'');
            if k.eq_ignore_ascii_case("cookie") && !v.is_empty() {
                cookie_line = v.to_string();
            } else if k.eq_ignore_ascii_case("user-agent") && !v.is_empty() {
                ua_line = v.to_string();
            } else if k.eq_ignore_ascii_case("xm-sign") && !v.is_empty() {
                xm_sign_line = v.to_string();
            }
        }
    }
    if cookie_line.is_empty() {
        // 兼容 cURL `-H 'Cookie: ...'` / `-b '...'`
        if let Ok(re) = Regex::new(r#"(?i)(?:-b|--cookie|-H\s+['"]cookie:\s*)([^'"]+)"#) {
            if let Some(cap) = re.captures(text).and_then(|c| c.get(1)) {
                cookie_line = cap.as_str().trim().to_string();
            }
        }
    }
    if xm_sign_line.is_empty() {
        if let Ok(re) = Regex::new(r#"(?i)-H\s+['"]xm-sign:\s*([^'"]+)"#) {
            if let Some(cap) = re.captures(text).and_then(|c| c.get(1)) {
                xm_sign_line = cap.as_str().trim().to_string();
            }
        }
    }
    if cookie_line.is_empty() && text.contains('=') {
        cookie_line = text.to_string();
    }

    let parts = parse_cookie_parts(&cookie_line);
    let mut kv_map: HashMap<String, String> = HashMap::new();
    let mut filtered_parts: Vec<String> = Vec::new();
    for (k, v) in parts {
        // 只保留喜马拉雅核心会话字段与必要网关字段，剔除第三方跳转残留噪声（如 QQ 临时 Cookie）
        let is_xm_key = matches!(
            k.as_str(),
            "1&_token"
                | "1&_device"
                | "1_l_flag"
                | "1&remember_me"
                | "_xmLog"
                | "x_xmly_traffic"
                | "HWWAFSESID"
                | "HWWAFSESTIME"
                | "v1"
                | "xmPageViewCached"
                | "device_id"
        );
        if is_xm_key {
            kv_map.insert(k.clone(), v.clone());
            filtered_parts.push(format!("{k}={v}"));
        }
    }
    let clean_cookie = if !filtered_parts.is_empty() {
        normalize_cookie(&filtered_parts.join("; "))
    } else {
        normalize_cookie(&cookie_line)
    };

    for key in ["1&_token", "1&_device", "1_l_flag", "1&remember_me"] {
        if let Some(v) = kv_map.get(key) {
            auth.insert(key.to_string(), Value::String(v.clone()));
        }
    }
    if !ua_line.is_empty() && ua_line.is_ascii() {
        auth.insert("User-Agent".into(), Value::String(ua_line));
    }
    if !xm_sign_line.is_empty() && xm_sign_line.is_ascii() {
        auth.insert("xm-sign".into(), Value::String(xm_sign_line));
    }
    if !clean_cookie.is_empty() {
        auth.insert("Cookie".into(), Value::String(clean_cookie.clone()));
    }
    (clean_cookie, auth)
}

fn generate_device_uuid() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0x9626_b8f6_1bd9_4811);
    let a = (nanos & 0xffff_ffff) as u32;
    let b = ((nanos >> 32) & 0xffff) as u16;
    let c = (((nanos >> 48) & 0x0fff) as u16) | 0x4000;
    let d = (((nanos >> 60) & 0x3fff) as u16) | 0x8000;
    let e = (nanos.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407)
        & 0xffff_ffff_ffff) as u64;
    format!("{a:08x}-{b:04x}-{c:04x}-{d:04x}-{e:012x}")
}

#[allow(dead_code)]
fn extract_query_param(url: &str, key: &str) -> Option<String> {
    let query = url.split_once('?')?.1.split('#').next().unwrap_or("");
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == key {
                return Some(v.to_string());
            }
        }
    }
    None
}

#[allow(dead_code)]
fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(b) = u8::from_str_radix(hex, 16) {
                    out.push(b);
                    i += 3;
                    continue;
                }
            }
        } else if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[allow(dead_code)]
fn parse_wechat_qr_poll(body: &str) -> (i64, Option<String>) {
    let errcode = Regex::new(r"wx_errcode\s*=\s*(\d+)")
        .ok()
        .and_then(|re| re.captures(body))
        .and_then(|c| c.get(1))
        .and_then(|m| m.as_str().parse::<i64>().ok())
        .unwrap_or(-1);
    let code = Regex::new(r#"wx_code\s*=\s*['"]([^'"]+)['"]"#)
        .ok()
        .and_then(|re| re.captures(body))
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().to_string())
        .filter(|s| !s.is_empty());
    (errcode, code)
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

    #[test]
    fn parse_pc_client_capture_extracts_xm_tokens_and_filters_noise() {
        let raw = "GET /s HTTP/1.1\nHost: www.ximalaya.com\nCookie: 1&_device=win32&abc-123&4.0.15; pt_login_type=2; 1&remember_me=y; 1&_token=10001&FAKE_TOKEN_HEX; 1_l_flag=10001&FAKE_FLAG\nUser-Agent: Mozilla/5.0 Electron/19.1.1 4.0.15\n";
        let (cookie, auth) = parse_ximalaya_capture(raw);
        assert!(cookie.contains("1&_device=win32&abc-123&4.0.15"));
        assert!(cookie.contains("1&_token=10001&FAKE_TOKEN_HEX"));
        assert!(!cookie.contains("pt_login_type"));
        assert_eq!(
            auth.get("1&_token").and_then(Value::as_str),
            Some("10001&FAKE_TOKEN_HEX")
        );
        assert_eq!(
            auth.get("User-Agent").and_then(Value::as_str),
            Some("Mozilla/5.0 Electron/19.1.1 4.0.15")
        );
    }

    #[test]
    fn parse_wechat_qr_poll_handles_all_states() {
        assert_eq!(parse_wechat_qr_poll("window.wx_errcode=408;window.wx_code='';"), (408, None));
        assert_eq!(parse_wechat_qr_poll("window.wx_errcode=404;window.wx_code='';"), (404, None));
        assert_eq!(
            parse_wechat_qr_poll("window.wx_errcode=405;window.wx_code='abc123XYZ';"),
            (405, Some("abc123XYZ".to_string()))
        );
    }

    #[test]
    fn is_encrypted_audio_url_does_not_flag_xmcdn_domain() {
        assert!(!is_encrypted_audio_url(
            "http://audiopay.cos.tx.xmcdn.com/download/1.0.0/storages/foo.m4a?sign=abc"
        ));
        assert!(is_encrypted_audio_url(
            "https://aod.cos.tx.xmcdn.com/group1/foo.xm?sign=abc"
        ));
        assert!(is_encrypted_audio_url("https://cdn.example.com/track.mgg?k=1"));
    }
}
