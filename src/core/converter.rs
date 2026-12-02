//! 音频格式转换器（调用 ffmpeg 将 M4A/M4B/AAC 转为 MP3，支持码率与倍速）。

use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub const QUALITY_OPTIONS: &[(&str, &str)] = &[
    ("低音质 (96k)", "96k"),
    ("中音质 (128k)", "128k"),
    ("高音质 (192k)", "192k"),
    ("超高音质 (320k)", "320k"),
];

pub const SPEED_OPTIONS: &[(&str, &str)] = &[
    ("0.5倍", "0.5"),
    ("0.8倍", "0.8"),
    ("1.0倍", "1.0"),
    ("1.25倍", "1.25"),
    ("1.5倍", "1.5"),
    ("2.0倍", "2.0"),
];

pub struct Converter {
    pub bitrate: String,
    pub speed: String,
    pub ffmpeg_path: String,
}

impl Converter {
    pub fn new(bitrate: &str, speed: &str) -> Self {
        Self {
            bitrate: bitrate.to_string(),
            speed: speed.to_string(),
            ffmpeg_path: resolve_ffmpeg(),
        }
    }

    pub fn find_m4a(folder: &Path) -> Vec<PathBuf> {
        let mut files = Vec::new();
        if let Ok(entries) = std::fs::read_dir(folder) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_file() {
                    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                        let lower = ext.to_ascii_lowercase();
                        if matches!(lower.as_str(), "m4a" | "m4b" | "aac") {
                            files.push(path);
                        }
                    }
                }
            }
        }
        files.sort();
        files
    }

    pub fn convert_file<F: FnMut(&str)>(
        &self,
        src: &Path,
        out_dir: Option<&Path>,
        mut progress_cb: Option<&mut F>,
    ) -> Result<PathBuf, String> {
        let stem = src.file_stem().and_then(|s| s.to_str()).unwrap_or("output");
        let dir = out_dir.or_else(|| src.parent()).unwrap_or_else(|| Path::new("."));
        let target = dir.join(format!("{stem}.mp3"));

        if std::fs::metadata(&target).map(|m| m.len() > 0).unwrap_or(false) {
            if let Some(cb) = progress_cb.as_deref_mut() {
                cb(&format!("跳过 {}（已存在）", src.file_name().unwrap_or_default().to_string_lossy()));
            }
            return Ok(target);
        }

        let mut cmd = Command::new(&self.ffmpeg_path);
        cmd.arg("-y").arg("-i").arg(src);
        if self.speed != "1.0" {
            let speed_val: f32 = self.speed.parse().unwrap_or(1.0);
            let filter = if speed_val > 2.0 {
                format!("atempo=2.0,atempo={:.2}", speed_val / 2.0)
            } else {
                format!("atempo={}", self.speed)
            };
            cmd.arg("-af").arg(filter);
        }
        cmd.arg("-b:a").arg(&self.bitrate).arg("-vn").arg(&target);

        #[cfg(target_os = "windows")]
        cmd.creation_flags(CREATE_NO_WINDOW);

        if let Some(cb) = progress_cb.as_deref_mut() {
            cb(&format!("转换中 {} ...", src.file_name().unwrap_or_default().to_string_lossy()));
        }

        let output = cmd.output().map_err(|e| format!("无法启动 ffmpeg（{}）：{e}", self.ffmpeg_path))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let tail: String = stderr.chars().rev().take(400).collect::<String>().chars().rev().collect();
            return Err(format!("ffmpeg 转换失败：{tail}"));
        }

        if let Some(cb) = progress_cb.as_deref_mut() {
            cb(&format!("完成 {}", target.file_name().unwrap_or_default().to_string_lossy()));
        }
        Ok(target)
    }

    pub fn convert_folder<F: FnMut(&str)>(
        &self,
        folder: &Path,
        mut progress_cb: Option<&mut F>,
    ) -> (usize, usize, usize) {
        let files = Self::find_m4a(folder);
        let (mut ok, mut skipped, mut failed) = (0, 0, 0);
        for f in files {
            let target = f.with_extension("mp3");
            if std::fs::metadata(&target).map(|m| m.len() > 0).unwrap_or(false) {
                skipped += 1;
                if let Some(cb) = progress_cb.as_deref_mut() {
                    cb(&format!("跳过 {}", f.file_name().unwrap_or_default().to_string_lossy()));
                }
                continue;
            }
            match self.convert_file(&f, None, progress_cb.as_deref_mut()) {
                Ok(_) => ok += 1,
                Err(e) => {
                    failed += 1;
                    if let Some(cb) = progress_cb.as_deref_mut() {
                        cb(&format!("失败 {}：{e}", f.file_name().unwrap_or_default().to_string_lossy()));
                    }
                }
            }
        }
        (ok, skipped, failed)
    }
}

pub fn resolve_ffmpeg() -> String {
    if let Ok(cwd) = std::env::current_dir() {
        for rel in ["app/resources/ffmpeg.exe", "assets/ffmpeg.exe", "ffmpeg.exe"] {
            let p = cwd.join(rel);
            if p.is_file() {
                return p.to_string_lossy().to_string();
            }
        }
    }
    "ffmpeg".to_string()
}
