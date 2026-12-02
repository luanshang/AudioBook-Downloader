//! 喜马拉雅客户端：专辑解析、加密链接解密、单曲播放地址。

use crate::core::decrypt::get_sound_crypt_link;
use regex::Regex;
use reqwest::blocking::Client;
use reqwest::header::{COOKIE, HeaderMap, HeaderValue, REFERER, USER_AGENT};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Duration;

const PC_BASE: &str = "https://pc.ximalaya.com";
const WWW_BASE: &str = "https://www.ximalaya.com";
const PC_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Chrome/120.0";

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
        if !self.cookie.trim().is_empty() {
            if let Ok(v) = HeaderValue::from_str(self.cookie.trim()) {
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
        })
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

    pub fn get_track_url(&self, track_id: &str, quality: i32) -> Result<String, String> {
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

        let chosen = play_paths
            .iter()
            .find(|p| p.get("quality").and_then(Value::as_i64) == Some(quality as i64))
            .unwrap_or(&play_paths[0]);

        let raw_url = chosen.get("url").and_then(Value::as_str).unwrap_or("");
        if raw_url.starts_with("http") {
            return Ok(raw_url.to_string());
        }
        if !raw_url.is_empty() {
            let dec = get_sound_crypt_link(raw_url);
            if !dec.is_empty() {
                return Ok(dec);
            }
        }
        Err("音频链接解密失败".into())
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
