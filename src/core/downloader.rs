//! 音频流式下载器：支持断点续传（Range + .part）、进度回调、取消与跳过已存在。

use crate::core::logger;
use reqwest::blocking::Client;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue, RANGE};
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

const CHUNK_SIZE: usize = 64 * 1024;

pub fn file_exists_non_empty(path: &Path) -> bool {
    std::fs::metadata(path).map(|m| m.is_file() && m.len() > 0).unwrap_or(false)
}

pub fn download_file(
    url: &str,
    dest: &Path,
    extra_headers: &[(String, String)],
    cancel: Option<&Arc<AtomicBool>>,
    mut progress_cb: Option<&mut dyn FnMut(u64, u64)>,
) -> Result<u64, String> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建目录失败：{e}"))?;
    }

    let mut part_os = dest.as_os_str().to_os_string();
    part_os.push(".part");
    let part = PathBuf::from(part_os);

    let offset = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);

    let client = Client::builder()
        .timeout(Duration::from_secs(60))
        .connect_timeout(Duration::from_secs(15))
        .build()
        .map_err(|e| format!("初始化 HTTP 客户端失败：{e}"))?;

    let mut headers = HeaderMap::new();
    for (k, v) in extra_headers {
        if let (Ok(name), Ok(val)) = (HeaderName::from_bytes(k.as_bytes()), HeaderValue::from_str(v)) {
            headers.insert(name, val);
        }
    }
    if offset > 0 {
        if let Ok(val) = HeaderValue::from_str(&format!("bytes={offset}-")) {
            headers.insert(RANGE, val);
        }
    }

    let mut resp = client
        .get(url)
        .headers(headers)
        .send()
        .map_err(|e| format!("请求失败：{e}"))?;

    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status()));
    }

    let content_len = resp.content_length().unwrap_or(0);
    let total = if offset > 0 && resp.status().as_u16() == 206 {
        offset + content_len
    } else {
        content_len
    };

    let resuming = offset > 0 && resp.status().as_u16() == 206;
    let mut file: File = if resuming {
        OpenOptions::new()
            .append(true)
            .open(&part)
            .map_err(|e| format!("打开临时文件失败：{e}"))?
    } else {
        File::create(&part).map_err(|e| format!("创建临时文件失败：{e}"))?
    };

    let mut downloaded: u64 = if resuming { offset } else { 0 };
    let mut buf = vec![0u8; CHUNK_SIZE];

    loop {
        if let Some(flag) = cancel {
            if flag.load(Ordering::Relaxed) {
                let _ = file.flush();
                logger::info("downloader", &format!("下载已取消：{url}"));
                return Err("已取消".to_string());
            }
        }
        let n = resp.read(&mut buf).map_err(|e| format!("读取响应流失败：{e}"))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).map_err(|e| format!("写入文件失败：{e}"))?;
        downloaded += n as u64;
        if let Some(cb) = progress_cb.as_deref_mut() {
            cb(downloaded, total);
        }
    }

    file.flush().map_err(|e| format!("刷新文件失败：{e}"))?;
    drop(file);

    if dest.exists() {
        let _ = std::fs::remove_file(dest);
    }
    std::fs::rename(&part, dest).map_err(|e| format!("重命名目标文件失败：{e}"))?;
    logger::info("downloader", &format!("下载完成：{}（{} 字节）", dest.display(), downloaded));
    Ok(downloaded)
}
