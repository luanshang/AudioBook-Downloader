//! 多格式音频转换器（调用 ffmpeg 支持 MP3 / M4A / FLAC / WAV / WMA / AAC / OGG / OPUS 互转，支持码率与倍速）。

use crate::core::settings::app_root_dir;
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// 下载完成后自动转码的「默认下载格式」可选项。
pub const DOWNLOAD_FORMAT_OPTIONS: &[(&str, &str)] = &[
    ("原格式（不转码）", "original"),
    ("MP3 (.mp3)", "mp3"),
    ("M4A (.m4a)", "m4a"),
    ("FLAC 无损 (.flac)", "flac"),
    ("WAV 无损 (.wav)", "wav"),
    ("WMA (.wma)", "wma"),
    ("AAC (.aac)", "aac"),
    ("OGG (.ogg)", "ogg"),
    ("OPUS (.opus)", "opus"),
];

/// 手动批量转码器输出格式可选项（不含「原格式」）。
pub const CONVERT_FORMAT_OPTIONS: &[(&str, &str)] = &[
    ("MP3 (.mp3)", "mp3"),
    ("M4A (.m4a)", "m4a"),
    ("FLAC 无损 (.flac)", "flac"),
    ("WAV 无损 (.wav)", "wav"),
    ("WMA (.wma)", "wma"),
    ("AAC (.aac)", "aac"),
    ("OGG (.ogg)", "ogg"),
    ("OPUS (.opus)", "opus"),
];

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

/// 规范化格式后缀（统一小写，未知值回退为 `"original"`）。
pub fn normalize_download_format(fmt: &str) -> &'static str {
    match fmt.trim().to_ascii_lowercase().as_str() {
        "mp3" => "mp3",
        "m4a" => "m4a",
        "flac" => "flac",
        "wav" => "wav",
        "wma" => "wma",
        "aac" => "aac",
        "ogg" => "ogg",
        "opus" => "opus",
        _ => "original",
    }
}

/// 返回目标格式对应的 FFmpeg 音频编码参数（无损格式不附加有损码率参数）。
pub fn format_codec_args(target_format: &str, bitrate: &str) -> Vec<String> {
    match normalize_download_format(target_format) {
        "flac" => vec!["-c:a".into(), "flac".into()],
        "wav" => vec!["-c:a".into(), "pcm_s16le".into()],
        "m4a" => vec!["-c:a".into(), "aac".into(), "-b:a".into(), bitrate.into()],
        "aac" => vec!["-c:a".into(), "aac".into(), "-b:a".into(), bitrate.into()],
        "wma" => vec!["-c:a".into(), "wmav2".into(), "-b:a".into(), bitrate.into()],
        "ogg" => vec!["-c:a".into(), "libvorbis".into(), "-b:a".into(), bitrate.into()],
        "opus" => vec!["-c:a".into(), "libopus".into(), "-b:a".into(), bitrate.into()],
        _ => vec!["-c:a".into(), "libmp3lame".into(), "-b:a".into(), bitrate.into()],
    }
}

pub struct Converter {
    pub bitrate: String,
    pub speed: String,
    pub target_format: String,
    pub ffmpeg_path: String,
}

impl Converter {
    pub fn new(bitrate: &str, speed: &str) -> Self {
        Self::with_format(bitrate, speed, "mp3")
    }

    pub fn with_format(bitrate: &str, speed: &str, target_format: &str) -> Self {
        let fmt = normalize_download_format(target_format);
        let fmt = if fmt == "original" { "mp3" } else { fmt };
        Self {
            bitrate: bitrate.to_string(),
            speed: speed.to_string(),
            target_format: fmt.to_string(),
            ffmpeg_path: resolve_ffmpeg(),
        }
    }

    pub fn find_audio_files(folder: &Path, exclude_ext: &str) -> Vec<PathBuf> {
        let mut files = Vec::new();
        let ex = exclude_ext.trim().to_ascii_lowercase();
        if let Ok(entries) = std::fs::read_dir(folder) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_file() {
                    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                        let lower = ext.to_ascii_lowercase();
                        if matches!(
                            lower.as_str(),
                            "m4a" | "m4b" | "aac" | "mp3" | "flac" | "wav" | "wma" | "ogg" | "opus"
                        ) && lower != ex
                        {
                            files.push(path);
                        }
                    }
                }
            }
        }
        files.sort();
        files
    }

    /// 将单个音频文件转为 `self.target_format`（可选在转换成功后删除源文件）。
    pub fn convert_file_with_options<F: FnMut(&str)>(
        &self,
        src: &Path,
        out_dir: Option<&Path>,
        delete_src_on_success: bool,
        mut progress_cb: Option<&mut F>,
    ) -> Result<PathBuf, String> {
        let src_ext = src
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();
        let same_dir = out_dir
            .map(|d| src.parent().map(|p| p == d).unwrap_or(false))
            .unwrap_or(true);
        if src_ext == self.target_format && self.speed == "1.0" && same_dir {
            return Ok(src.to_path_buf());
        }

        let stem = src.file_stem().and_then(|s| s.to_str()).unwrap_or("output");
        let dir = out_dir.or_else(|| src.parent()).unwrap_or_else(|| Path::new("."));
        if let Some(d) = out_dir {
            let _ = std::fs::create_dir_all(d);
        }
        let target = dir.join(format!("{stem}.{}", self.target_format));

        if target != src && std::fs::metadata(&target).map(|m| m.len() > 0).unwrap_or(false) {
            if let Some(cb) = progress_cb.as_deref_mut() {
                cb(&format!("跳过 {}（已存在）", src.file_name().unwrap_or_default().to_string_lossy()));
            }
            if delete_src_on_success {
                let _ = std::fs::remove_file(src);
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
        cmd.arg("-vn");
        for arg in format_codec_args(&self.target_format, &self.bitrate) {
            cmd.arg(arg);
        }
        cmd.arg(&target);

        #[cfg(target_os = "windows")]
        cmd.creation_flags(CREATE_NO_WINDOW);

        if let Some(cb) = progress_cb.as_deref_mut() {
            cb(&format!(
                "转换中 {} -> .{} ...",
                src.file_name().unwrap_or_default().to_string_lossy(),
                self.target_format
            ));
        }

        let output = cmd.output().map_err(|e| format!("无法启动 ffmpeg（{}）：{e}", self.ffmpeg_path))?;
        if !output.status.success() {
            let _ = std::fs::remove_file(&target);
            let stderr = String::from_utf8_lossy(&output.stderr);
            let tail: String = stderr.chars().rev().take(400).collect::<String>().chars().rev().collect();
            return Err(format!("ffmpeg 转换失败：{tail}"));
        }

        if delete_src_on_success && target != src && std::fs::metadata(&target).map(|m| m.len() > 0).unwrap_or(false) {
            let _ = std::fs::remove_file(src);
        }

        if let Some(cb) = progress_cb.as_deref_mut() {
            cb(&format!("完成 {}", target.file_name().unwrap_or_default().to_string_lossy()));
        }
        Ok(target)
    }

    pub fn convert_folder<F: FnMut(&str)>(
        &self,
        folder: &Path,
        out_dir: Option<&Path>,
        mut progress_cb: Option<&mut F>,
    ) -> (usize, usize, usize) {
        let resolved_out = out_dir.filter(|d| !d.as_os_str().is_empty() && *d != folder);
        if let Some(d) = resolved_out {
            let _ = std::fs::create_dir_all(d);
        }
        let exclude = if resolved_out.is_some() || self.speed != "1.0" {
            ""
        } else {
            &self.target_format
        };
        let files = Self::find_audio_files(folder, exclude);
        let (mut ok, mut skipped, mut failed) = (0, 0, 0);
        for f in files {
            let stem = f.file_stem().and_then(|s| s.to_str()).unwrap_or("output");
            let dest_dir = resolved_out.unwrap_or(folder);
            let target = dest_dir.join(format!("{stem}.{}", self.target_format));
            if target != f && std::fs::metadata(&target).map(|m| m.len() > 0).unwrap_or(false) {
                skipped += 1;
                if let Some(cb) = progress_cb.as_deref_mut() {
                    cb(&format!("跳过 {}", f.file_name().unwrap_or_default().to_string_lossy()));
                }
                continue;
            }
            match self.convert_file_with_options(&f, resolved_out, false, progress_cb.as_deref_mut()) {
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
    let roots = [
        Some(app_root_dir()),
        std::env::current_dir().ok(),
    ];
    for root in roots.into_iter().flatten() {
        for rel in ["assets/ffmpeg.exe", "app/resources/ffmpeg.exe", "ffmpeg.exe"] {
            let p = root.join(rel);
            if p.is_file() {
                return p.to_string_lossy().to_string();
            }
        }
    }
    "ffmpeg".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_codec_args_covers_lossless_and_lossy() {
        assert_eq!(format_codec_args("flac", "192k"), vec!["-c:a", "flac"]);
        assert_eq!(format_codec_args("wav", "192k"), vec!["-c:a", "pcm_s16le"]);
        assert_eq!(format_codec_args("mp3", "192k"), vec!["-c:a", "libmp3lame", "-b:a", "192k"]);
        assert_eq!(format_codec_args("wma", "192k"), vec!["-c:a", "wmav2", "-b:a", "192k"]);
        assert_eq!(format_codec_args("m4a", "192k"), vec!["-c:a", "aac", "-b:a", "192k"]);
        assert_eq!(format_codec_args("ogg", "192k"), vec!["-c:a", "libvorbis", "-b:a", "192k"]);
        assert_eq!(format_codec_args("opus", "192k"), vec!["-c:a", "libopus", "-b:a", "192k"]);
        assert_eq!(normalize_download_format("FLAC"), "flac");
        assert_eq!(normalize_download_format("unknown"), "original");
    }
}
