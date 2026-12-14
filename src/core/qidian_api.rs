//! 起点听书客户端：搜索书籍、加载详情与章节列表、获取播放地址。

use reqwest::blocking::Client;
use reqwest::header::{COOKIE, HeaderMap, HeaderName, HeaderValue, REFERER, USER_AGENT};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::time::Duration;

const QDCG_BASE: &str = "https://qdcg.qidian.com";
const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0 Safari/537.36";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct QidianBook {
    pub title: String,
    pub author: String,
    pub adid: String,
    #[serde(default)]
    pub cover: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct QidianChapter {
    pub title: String,
    pub adid: String,
    pub acid: String,
    #[serde(default)]
    pub checked: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct QidianBookResult {
    pub adid: String,
    pub title: String,
    pub chapters: Vec<QidianChapter>,
    #[serde(default)]
    pub cover: String,
}

pub struct QidianClient {
    client: Client,
    cookie: String,
    mode: String,
    auth: Map<String, Value>,
}

impl QidianClient {
    #[allow(dead_code)]
    pub fn new(cookie: String) -> Self {
        Self::with_auth(cookie, "web".into(), Map::new())
    }

    pub fn with_auth(cookie: String, mode: String, auth: Map<String, Value>) -> Self {
        let client = Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(20))
            .build()
            .unwrap_or_else(|_| Client::new());
        Self {
            client,
            cookie,
            mode: if mode.is_empty() { "web".into() } else { mode },
            auth,
        }
    }

    fn auth_str(&self, key: &str) -> String {
        self.auth
            .get(key)
            .and_then(|v| match v {
                Value::String(s) => Some(s.clone()),
                Value::Number(n) => Some(n.to_string()),
                _ => None,
            })
            .unwrap_or_default()
            .trim()
            .to_string()
    }

    fn headers(&self) -> HeaderMap {
        let mut h = HeaderMap::new();
        let ua = if self.mode == "app" && !self.auth_str("User-Agent").is_empty() {
            self.auth_str("User-Agent")
        } else {
            UA.to_string()
        };
        if let Ok(v) = HeaderValue::from_str(&ua) {
            h.insert(USER_AGENT, v);
        }
        h.insert("Accept", HeaderValue::from_static("*/*"));
        let referer = if self.mode == "app" && !self.auth_str("Referer").is_empty() {
            self.auth_str("Referer")
        } else {
            "https://my.qidian.com/".to_string()
        };
        if let Ok(v) = HeaderValue::from_str(&referer) {
            h.insert(REFERER, v);
        }

        let raw_cookie = if self.mode == "app" && !self.auth_str("Cookie").is_empty() {
            self.auth_str("Cookie")
        } else {
            self.cookie.clone()
        };
        let clean_cookie: String = raw_cookie
            .trim()
            .chars()
            .filter(|&c| c.is_ascii() && !c.is_ascii_control())
            .collect();
        if !clean_cookie.is_empty() {
            if let Ok(v) = HeaderValue::from_str(&clean_cookie) {
                h.insert(COOKIE, v);
            }
        }

        if self.mode == "app" {
            for key in ["Authorization", "QIMEI36", "YWGuid", "token", "appId", "_csrfToken"] {
                let val = self.auth_str(key);
                if !val.is_empty() {
                    if let (Ok(name), Ok(hv)) = (
                        HeaderName::from_bytes(key.as_bytes()),
                        HeaderValue::from_str(&val),
                    ) {
                        h.insert(name, hv);
                    }
                }
            }
        }
        h
    }

    fn get(&self, path: &str, params: &[(&str, String)]) -> Result<Value, String> {
        let url = format!("{QDCG_BASE}{path}");
        let resp = self
            .client
            .get(&url)
            .query(params)
            .headers(self.headers())
            .send()
            .map_err(|e| format!("网络请求失败：{e}"))?;
        if !resp.status().is_success() {
            return Err(format!("HTTP {}", resp.status()));
        }
        resp.json::<Value>().map_err(|e| format!("解析 JSON 失败：{e}"))
    }

    pub fn search(&self, keyword: &str, page: usize, page_size: usize) -> Result<Vec<QidianBook>, String> {
        let data = self.get(
            "/api/search/list",
            &[
                ("pageIndex", page.to_string()),
                ("pageSize", page_size.to_string()),
                ("site", "3".into()),
                ("model", "1".into()),
                ("key", keyword.to_string()),
            ],
        )?;
        let list = data
            .get("list")
            .or_else(|| data.get("items"))
            .or_else(|| data.get("data"))
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();

        Ok(list
            .iter()
            .map(|b| QidianBook {
                title: str_any(b, &["title", "bookName"]),
                author: str_any(b, &["author"]),
                adid: id_any(b, &["adid", "id"]),
                cover: normalize_qidian_cover(&str_any(b, &["cover", "coverUrl", "bookCover", "img", "pic"])),
            })
            .collect())
    }

    pub fn load_book(&self, adid: &str) -> Result<QidianBookResult, String> {
        let detail_raw = self.get("/api/audio/detail", &[("adid", adid.to_string())])?;
        let detail = detail_raw.get("data").unwrap_or(&detail_raw);
        let book_title = str_any(detail, &["title", "bookName"]);
        let cover = normalize_qidian_cover(&str_any(detail, &["cover", "coverUrl", "bookCover", "img", "pic"]));
        let resolved_adid = {
            let d = id_any(detail, &["adid", "id"]);
            if d.is_empty() { adid.to_string() } else { d }
        };

        let ch_raw = self.get(
            "/api/audio/chapter-list",
            &[("page", "1".into()), ("adid", adid.to_string())],
        )?;
        let items = ch_raw
            .get("Items")
            .or_else(|| ch_raw.get("items"))
            .or_else(|| ch_raw.get("list"))
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();

        let chapters = items
            .iter()
            .map(|c| QidianChapter {
                title: str_any(c, &["title", "chapterName"]),
                adid: resolved_adid.clone(),
                acid: id_any(c, &["acid", "id"]),
                checked: false,
            })
            .collect();

        Ok(QidianBookResult {
            adid: resolved_adid,
            title: book_title,
            chapters,
            cover,
        })
    }

    pub fn fetch_cover_url(&self, adid: &str) -> Result<String, String> {
        let detail_raw = self.get("/api/audio/detail", &[("adid", adid.to_string())])?;
        let detail = detail_raw.get("data").unwrap_or(&detail_raw);
        Ok(normalize_qidian_cover(&str_any(
            detail,
            &["cover", "coverUrl", "bookCover", "img", "pic"],
        )))
    }

    pub fn play_url(&self, adid: &str, acid: &str, auto_downgrade: bool) -> Result<String, String> {
        let data = self.get(
            "/api/audio/play",
            &[("adid", adid.to_string()), ("acid", acid.to_string())],
        )?;
        let url = str_any(&data, &["url", "playUrl", "audioUrl"]);
        let ekey = str_any(&data, &["ekey", "eKey"]);
        let is_encrypted = |u: &str, ek: &str| {
            let l = u.to_ascii_lowercase();
            !ek.trim().is_empty() || l.contains(".mgg") || l.contains(".qmc") || l.contains(".xm")
        };
        if !url.is_empty() && !is_encrypted(&url, &ekey) {
            return Ok(url);
        }
        if !url.is_empty() && is_encrypted(&url, &ekey) {
            if !auto_downgrade {
                return Err("该音频为加密格式（可在设置中开启自动降级）".into());
            }
            // 优先尝试响应内的低音质/标准明文字段
            let fallback = str_any(&data, &["standardUrl", "lowUrl", "mp3Url", "freeUrl"]);
            if !fallback.is_empty() && !is_encrypted(&fallback, "") {
                return Ok(fallback);
            }
            // 尝试以标准音质重新请求
            if let Ok(low_data) = self.get(
                "/api/audio/play",
                &[
                    ("adid", adid.to_string()),
                    ("acid", acid.to_string()),
                    ("quality", "1".into()),
                ],
            ) {
                let low_url = str_any(&low_data, &["url", "playUrl", "audioUrl"]);
                let low_ekey = str_any(&low_data, &["ekey", "eKey"]);
                if !low_url.is_empty() && !is_encrypted(&low_url, &low_ekey) {
                    return Ok(low_url);
                }
            }
            return Err("该音频为加密格式，自动降级后仍无可用明文音质".into());
        }
        Err("未返回有效播放地址（可能需要配置起点 Cookie）".into())
    }
}

fn str_any(v: &Value, keys: &[&str]) -> String {
    for k in keys {
        if let Some(s) = v.get(*k).and_then(Value::as_str) {
            if !s.is_empty() {
                return s.to_string();
            }
        }
    }
    String::new()
}

fn id_any(v: &Value, keys: &[&str]) -> String {
    for k in keys {
        match v.get(*k) {
            Some(Value::String(s)) if !s.is_empty() => return s.clone(),
            Some(Value::Number(n)) => return n.to_string(),
            _ => {}
        }
    }
    String::new()
}

fn normalize_qidian_cover(raw: &str) -> String {
    let s = raw.trim();
    if s.is_empty() {
        return String::new();
    }
    if s.starts_with("http://") || s.starts_with("https://") {
        s.to_string()
    } else if s.starts_with("//") {
        format!("https:{s}")
    } else {
        format!("https://bookcover.yuewen.com/{}", s.trim_start_matches('/'))
    }
}
