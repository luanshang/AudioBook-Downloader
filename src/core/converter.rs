//! 多格式音频转换器（调用 ffmpeg 支持 MP3 / M4A / FLAC / WAV / WMA / AAC / OGG / OPUS 互转，支持码率与倍速）。

use crate::core::music_decrypt::{
    clean_output_stem, decrypt_music_file, detect_encrypted_platform, is_encrypted_music_file,
};
use crate::core::settings::{app_root_dir, ffmpeg_tools_dir};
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

/// 手动批量转码器输出格式可选项（含「保持原容器（仅解密）」供 QQ/酷狗/酷我/网易云无损直出）。
pub const CONVERT_FORMAT_OPTIONS: &[(&str, &str)] = &[
    ("保持原容器（仅解密）", "original"),
    ("MP3 (.mp3)", "mp3"),
    ("M4A (.m4a)", "m4a"),
    ("FLAC 无损 (.flac)", "flac"),
    ("WAV 无损 (.wav)", "wav"),
    ("WMA (.wma)", "wma"),
    ("AAC (.aac)", "aac"),
    ("OGG (.ogg)", "ogg"),
    ("OPUS (.opus)", "opus"),
];

/// 转码页面「来源平台」筛选选项 `(显示名, filter_key, 支持后缀说明)`。
pub const CONVERT_PLATFORM_OPTIONS: &[(&str, &str, &str)] = &[
    (
        "全部格式",
        "all",
        "通用音频（MP3/M4A/FLAC/WAV/WMA/AAC/OGG/OPUS）+ QQ 音乐 / 酷狗 / 酷我 / 网易云加密音频",
    ),
    (
        "通用音频",
        "standard",
        "MP3 / M4A / M4B / FLAC / WAV / WMA / AAC / OGG / OPUS / APE",
    ),
    (
        "QQ 音乐",
        "qmc",
        ".mflac / .mflac0 / .mgg / .mgg0~1 / .qmc0~8 / .qmcflac / .qmcogg / .mmp4 / .tkm / .bkc*",
    ),
    (
        "酷狗音乐",
        "kgm",
        ".kgm / .kgma / .vpr / .kgm.flac / .vpr.flac（支持 v3/v4 无损流式解密）",
    ),
    (
        "酷我音乐",
        "kwm",
        ".kwm（自动识别 1024 字节加密头与未加密 AAC 音频）",
    ),
    (
        "网易云音乐",
        "ncm",
        ".ncm（自动解密并还原 MP3 / FLAC 原始音频）",
    ),
];

pub const QUALITY_OPTIONS: &[(&str, &str)] = &[
    ("跟随原码率（自动）", "auto"),
    ("极低音质 (64k)", "64k"),
    ("低音质 (96k)", "96k"),
    ("中音质 (128k)", "128k"),
    ("标准音质 (160k)", "160k"),
    ("高音质 (192k)", "192k"),
    ("极高音质 (256k)", "256k"),
    ("超高音质 (320k)", "320k"),
    ("发烧音质 (384k)", "384k"),
    ("母带级有损 (512k)", "512k"),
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

/// 返回目标格式允许的最大有损码率上限（kbps），避免编码器因超出规范而报错。
fn max_lossy_bitrate_kbps(target_format: &str) -> u32 {
    match normalize_download_format(target_format) {
        "m4a" | "aac" => 512,
        "opus" => 510,
        "ogg" => 500,
        "mp3" | "wma" => 320,
        _ => 320,
    }
}

/// 从 `ffmpeg -i` stderr 文本中解析音频流或容器的平均码率（kbps）。
pub fn parse_ffmpeg_bitrate_kbps(stderr: &str) -> Option<u32> {
    let parse_kb = |line: &str| -> Option<u32> {
        for part in line.split(',') {
            let trimmed = part.trim();
            if let Some(num_str) = trimmed.strip_suffix("kb/s") {
                let num_str = num_str.trim().rsplit(' ').next().unwrap_or("").trim();
                if let Ok(v) = num_str.parse::<u32>() {
                    if v > 0 {
                        return Some(v);
                    }
                }
            }
        }
        None
    };

    // 优先读取 Audio 流自身码率
    for line in stderr.lines() {
        if line.contains("Audio:") {
            if let Some(v) = parse_kb(line) {
                return Some(v);
            }
        }
    }
    // 回退读取 Duration 行的总码率
    for line in stderr.lines() {
        if line.contains("bitrate:") {
            if let Some(after) = line.split("bitrate:").nth(1) {
                if let Some(num_str) = after.trim().split_whitespace().next() {
                    if let Ok(v) = num_str.parse::<u32>() {
                        if v > 0 {
                            return Some(v);
                        }
                    }
                }
            }
        }
    }
    None
}

/// 调用 `ffmpeg -i <src>` 探测源文件码率（kbps，无需额外 ffprobe）。
pub fn probe_audio_bitrate_kbps(ffmpeg_path: &str, src: &Path) -> Option<u32> {
    let mut cmd = Command::new(ffmpeg_path);
    cmd.arg("-hide_banner").arg("-i").arg(src);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let output = cmd.output().ok()?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    parse_ffmpeg_bitrate_kbps(&stderr)
}

/// 解析最终生效的目标码率字符串：
/// - `requested == "auto"`：跟随原音频码率（无损高码率源转为有损时封顶 320k，探测失败回退 192k）
/// - 显式码率（如 `512k`）：自动按目标编码器上限安全钳位（如 MP3 最高 320k）。
pub fn resolve_effective_bitrate(
    target_format: &str,
    requested: &str,
    src_kbps: Option<u32>,
) -> String {
    let cap = max_lossy_bitrate_kbps(target_format);
    if requested.trim().eq_ignore_ascii_case("auto") {
        let kbps = match src_kbps {
            Some(v) if v >= 500 => 320.min(cap),
            Some(v) => v.clamp(64, cap),
            None => 192.min(cap),
        };
        return format!("{kbps}k");
    }
    let digits: String = requested.chars().filter(|c| c.is_ascii_digit()).collect();
    if let Ok(v) = digits.parse::<u32>() {
        if v > 0 {
            return format!("{}k", v.clamp(32, cap));
        }
    }
    format!("{}k", 192.min(cap))
}

/// 返回目标格式对应的 FFmpeg 音频编码参数（无损格式不附加有损码率参数）。
pub fn format_codec_args(target_format: &str, bitrate: &str) -> Vec<String> {
    let safe_br = resolve_effective_bitrate(target_format, bitrate, None);
    match normalize_download_format(target_format) {
        "flac" => vec!["-c:a".into(), "flac".into()],
        "wav" => vec!["-c:a".into(), "pcm_s16le".into()],
        "m4a" => vec!["-c:a".into(), "aac".into(), "-b:a".into(), safe_br],
        "aac" => vec!["-c:a".into(), "aac".into(), "-b:a".into(), safe_br],
        "wma" => vec!["-c:a".into(), "wmav2".into(), "-b:a".into(), safe_br],
        "ogg" => vec!["-c:a".into(), "libvorbis".into(), "-b:a".into(), safe_br],
        "opus" => vec!["-c:a".into(), "libopus".into(), "-b:a".into(), safe_br],
        _ => vec!["-c:a".into(), "libmp3lame".into(), "-b:a".into(), safe_br],
    }
}

pub struct Converter {
    pub bitrate: String,
    pub speed: String,
    pub target_format: String,
    pub ffmpeg_path: String,
}

impl Converter {
    #[allow(dead_code)]
    pub fn new(bitrate: &str, speed: &str) -> Self {
        Self::with_format(bitrate, speed, "mp3")
    }

    pub fn with_format(bitrate: &str, speed: &str, target_format: &str) -> Self {
        let fmt = normalize_download_format(target_format);
        Self {
            bitrate: bitrate.to_string(),
            speed: speed.to_string(),
            target_format: fmt.to_string(),
            ffmpeg_path: resolve_ffmpeg(),
        }
    }

    #[allow(dead_code)]
    pub fn find_audio_files(folder: &Path, exclude_ext: &str) -> Vec<PathBuf> {
        Self::find_convertible_files(folder, exclude_ext, "all")
    }

    pub fn find_convertible_files(
        folder: &Path,
        exclude_ext: &str,
        platform_filter: &str,
    ) -> Vec<PathBuf> {
        let mut files = Vec::new();
        let ex = exclude_ext.trim().to_ascii_lowercase();
        let pf = platform_filter.trim().to_ascii_lowercase();
        if let Ok(entries) = std::fs::read_dir(folder) {
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_file() {
                    continue;
                }
                if let Some(enc_plat) = detect_encrypted_platform(&path) {
                    if pf.is_empty() || pf == "all" || pf == enc_plat.key() {
                        files.push(path);
                    }
                    continue;
                }
                if pf.is_empty() || pf == "all" || pf == "standard" {
                    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                        let lower = ext.to_ascii_lowercase();
                        if matches!(
                            lower.as_str(),
                            "m4a"
                                | "m4b"
                                | "aac"
                                | "mp3"
                                | "flac"
                                | "wav"
                                | "wma"
                                | "ogg"
                                | "opus"
                                | "ape"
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

        let is_lossless_target = matches!(
            normalize_download_format(&self.target_format),
            "flac" | "wav"
        );
        let probed_kbps = if !is_lossless_target && self.bitrate.eq_ignore_ascii_case("auto") {
            probe_audio_bitrate_kbps(&self.ffmpeg_path, src)
        } else {
            None
        };
        let effective_br = resolve_effective_bitrate(&self.target_format, &self.bitrate, probed_kbps);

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
        for arg in format_codec_args(&self.target_format, &effective_br) {
            cmd.arg(arg);
        }
        cmd.arg(&target);

        #[cfg(target_os = "windows")]
        cmd.creation_flags(CREATE_NO_WINDOW);

        if let Some(cb) = progress_cb.as_deref_mut() {
            let br_tag = if is_lossless_target {
                "无损".to_string()
            } else {
                effective_br.clone()
            };
            cb(&format!(
                "转换中 {} -> .{} ({br_tag}) ...",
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

    #[allow(dead_code)]
    pub fn convert_folder<F: FnMut(&str)>(
        &self,
        folder: &Path,
        out_dir: Option<&Path>,
        progress_cb: Option<&mut F>,
    ) -> (usize, usize, usize) {
        self.convert_folder_with_platform(folder, out_dir, "all", None, progress_cb)
    }

    pub fn convert_folder_with_platform<F: FnMut(&str)>(
        &self,
        folder: &Path,
        out_dir: Option<&Path>,
        platform_filter: &str,
        manual_ekey: Option<&str>,
        mut progress_cb: Option<&mut F>,
    ) -> (usize, usize, usize) {
        let is_single_file = folder.is_file();
        let base_dir = if is_single_file {
            folder.parent().unwrap_or_else(|| Path::new("."))
        } else {
            folder
        };
        let resolved_out = out_dir.filter(|d| !d.as_os_str().is_empty() && *d != base_dir);
        if let Some(d) = resolved_out {
            let _ = std::fs::create_dir_all(d);
        }
        let keep_original = self.target_format == "original";
        let exclude = if keep_original || resolved_out.is_some() || self.speed != "1.0" {
            ""
        } else {
            &self.target_format
        };
        let files = if is_single_file {
            vec![folder.to_path_buf()]
        } else {
            Self::find_convertible_files(folder, exclude, platform_filter)
        };
        let dest_dir = resolved_out.unwrap_or(base_dir);
        let (mut ok, mut skipped, mut failed) = (0, 0, 0);

        for f in files {
            let fname = f.file_name().unwrap_or_default().to_string_lossy().to_string();

            if is_encrypted_music_file(&f) {
                if keep_original && self.speed == "1.0" {
                    if let Some(cb) = progress_cb.as_deref_mut() {
                        cb(&format!("解密中 {fname} ..."));
                    }
                    match decrypt_music_file(&f, dest_dir, manual_ekey) {
                        Ok((dec_path, ext, plat)) => {
                            ok += 1;
                            if let Some(cb) = progress_cb.as_deref_mut() {
                                cb(&format!(
                                    "[{plat}] 解密完成 {} (.{ext})",
                                    dec_path.file_name().unwrap_or_default().to_string_lossy()
                                ));
                            }
                        }
                        Err(e) => {
                            failed += 1;
                            if let Some(cb) = progress_cb.as_deref_mut() {
                                cb(&format!("解密失败 {fname}：{e}"));
                            }
                        }
                    }
                    continue;
                }

                // 解密后交由 FFmpeg 转码为目标格式（或变速）
                let stem = clean_output_stem(&f);
                let final_ext = if keep_original { "m4a" } else { self.target_format.as_str() };
                let final_target = dest_dir.join(format!("{stem}.{final_ext}"));
                if std::fs::metadata(&final_target).map(|m| m.len() > 0).unwrap_or(false) {
                    skipped += 1;
                    if let Some(cb) = progress_cb.as_deref_mut() {
                        cb(&format!("跳过 {fname}（目标文件已存在）"));
                    }
                    continue;
                }

                let tmp_dir = std::env::temp_dir().join("audiobook_downloader_decrypt");
                if let Some(cb) = progress_cb.as_deref_mut() {
                    cb(&format!("解密并转码 {fname} -> .{final_ext} ..."));
                }
                match decrypt_music_file(&f, &tmp_dir, manual_ekey) {
                    Ok((dec_path, dec_ext, plat)) => {
                        let res = if dec_ext == final_ext && self.speed == "1.0" {
                            std::fs::copy(&dec_path, &final_target)
                                .map(|_| final_target.clone())
                                .map_err(|e| format!("写出目标文件失败：{e}"))
                        } else {
                            let conv = if keep_original {
                                Converter {
                                    bitrate: self.bitrate.clone(),
                                    speed: self.speed.clone(),
                                    target_format: dec_ext.to_string(),
                                    ffmpeg_path: self.ffmpeg_path.clone(),
                                }
                            } else {
                                Converter {
                                    bitrate: self.bitrate.clone(),
                                    speed: self.speed.clone(),
                                    target_format: self.target_format.clone(),
                                    ffmpeg_path: self.ffmpeg_path.clone(),
                                }
                            };
                            conv.convert_file_with_options(
                                &dec_path,
                                Some(dest_dir),
                                false,
                                progress_cb.as_deref_mut(),
                            )
                        };
                        let _ = std::fs::remove_file(&dec_path);
                        match res {
                            Ok(out_p) => {
                                ok += 1;
                                if let Some(cb) = progress_cb.as_deref_mut() {
                                    cb(&format!(
                                        "[{plat}] 完成 {}",
                                        out_p.file_name().unwrap_or_default().to_string_lossy()
                                    ));
                                }
                            }
                            Err(e) => {
                                failed += 1;
                                if let Some(cb) = progress_cb.as_deref_mut() {
                                    cb(&format!("[{plat}] 转码失败 {fname}：{e}"));
                                }
                            }
                        }
                    }
                    Err(e) => {
                        failed += 1;
                        if let Some(cb) = progress_cb.as_deref_mut() {
                            cb(&format!("解密失败 {fname}：{e}"));
                        }
                    }
                }
                continue;
            }

            // 通用音频文件
            if keep_original && self.speed == "1.0" {
                skipped += 1;
                continue;
            }
            let stem = f.file_stem().and_then(|s| s.to_str()).unwrap_or("output");
            let eff_fmt = if keep_original {
                f.extension()
                    .and_then(|e| e.to_str())
                    .map(|s| s.to_ascii_lowercase())
                    .unwrap_or_else(|| "mp3".into())
            } else {
                self.target_format.clone()
            };
            let target = dest_dir.join(format!("{stem}.{eff_fmt}"));
            if target != f && std::fs::metadata(&target).map(|m| m.len() > 0).unwrap_or(false) {
                skipped += 1;
                if let Some(cb) = progress_cb.as_deref_mut() {
                    cb(&format!("跳过 {fname}"));
                }
                continue;
            }
            let conv = Converter {
                bitrate: self.bitrate.clone(),
                speed: self.speed.clone(),
                target_format: eff_fmt,
                ffmpeg_path: self.ffmpeg_path.clone(),
            };
            match conv.convert_file_with_options(&f, resolved_out, false, progress_cb.as_deref_mut()) {
                Ok(_) => ok += 1,
                Err(e) => {
                    failed += 1;
                    if let Some(cb) = progress_cb.as_deref_mut() {
                        cb(&format!("失败 {fname}：{e}"));
                    }
                }
            }
        }
        (ok, skipped, failed)
    }
}

#[derive(Clone, Debug, Default)]
pub struct FfmpegProbeResult {
    pub available: bool,
    pub resolved_path: String,
    pub version: String,
    pub source: String,
}

pub fn resolve_ffmpeg_with_custom(custom: &str) -> (String, &'static str) {
    let trimmed = custom.trim();
    if !trimmed.is_empty() {
        let p = Path::new(trimmed);
        if p.is_file() {
            return (trimmed.to_string(), "用户指定");
        }
        // 允许用户直接填写目录，自动补全 ffmpeg.exe
        let in_dir = p.join("ffmpeg.exe");
        if in_dir.is_file() {
            return (in_dir.to_string_lossy().to_string(), "用户指定");
        }
    }

    let managed = ffmpeg_tools_dir().join("ffmpeg.exe");
    if managed.is_file() {
        return (managed.to_string_lossy().to_string(), "内置自动下载目录");
    }

    let roots = [Some(app_root_dir()), std::env::current_dir().ok()];
    for root in roots.into_iter().flatten() {
        for rel in ["assets/ffmpeg.exe", "ffmpeg.exe"] {
            let p = root.join(rel);
            if p.is_file() {
                return (p.to_string_lossy().to_string(), "软件目录");
            }
        }
    }
    ("ffmpeg".to_string(), "系统 PATH")
}

pub fn resolve_ffmpeg() -> String {
    let custom = crate::core::settings::load_config().ffmpeg_path;
    resolve_ffmpeg_with_custom(&custom).0
}

pub fn auto_detect_ffmpeg_path() -> Option<String> {
    let (candidate, source) = resolve_ffmpeg_with_custom("");
    if source != "系统 PATH" && Path::new(&candidate).is_file() {
        return Some(candidate);
    }

    // 检查常见 Windows 安装路径
    for common in [
        r"C:\ffmpeg\bin\ffmpeg.exe",
        r"C:\Program Files\ffmpeg\bin\ffmpeg.exe",
        r"C:\Program Files (x86)\ffmpeg\bin\ffmpeg.exe",
    ] {
        if Path::new(common).is_file() {
            return Some(common.to_string());
        }
    }

    // 尝试通过 Windows `where ffmpeg` 查找系统 PATH 中的实际路径
    let mut cmd = Command::new("where");
    cmd.arg("ffmpeg");
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);
    if let Ok(out) = cmd.output() {
        if out.status.success() {
            let stdout = String::from_utf8_lossy(&out.stdout);
            for line in stdout.lines() {
                let p = line.trim();
                if !p.is_empty() && Path::new(p).is_file() {
                    return Some(p.to_string());
                }
            }
        }
    }
    None
}

pub fn probe_ffmpeg(custom: &str) -> FfmpegProbeResult {
    let (mut resolved, source) = resolve_ffmpeg_with_custom(custom);
    let mut cmd = Command::new(&resolved);
    cmd.arg("-version");
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);

    match cmd.output() {
        Ok(out) if out.status.success() => {
            let stdout = String::from_utf8_lossy(&out.stdout);
            let version = stdout
                .lines()
                .next()
                .unwrap_or("ffmpeg")
                .trim()
                .to_string();
            if source == "系统 PATH" {
                if let Some(full) = auto_detect_ffmpeg_path() {
                    resolved = full;
                }
            }
            FfmpegProbeResult {
                available: true,
                resolved_path: resolved,
                version,
                source: source.to_string(),
            }
        }
        _ => FfmpegProbeResult {
            available: false,
            resolved_path: if custom.trim().is_empty() {
                "未找到 ffmpeg.exe".to_string()
            } else {
                format!("{}（无效或不可执行）", custom.trim())
            },
            version: String::new(),
            source: "未检测到".to_string(),
        },
    }
}

/// 自动下载 Windows 版 FFmpeg 精简构建并解压出 `ffmpeg.exe` 到 `tools/ffmpeg/` 目录。
pub fn download_and_install_ffmpeg<F: FnMut(&str)>(mut progress: F) -> Result<PathBuf, String> {
    let tools_dir = ffmpeg_tools_dir();
    std::fs::create_dir_all(&tools_dir).map_err(|e| format!("创建工具目录失败：{e}"))?;
    let zip_path = tools_dir.join("ffmpeg-essentials.zip");
    let target_exe = tools_dir.join("ffmpeg.exe");

    let urls = [
        (
            "Gyan.dev 官方源",
            "https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip",
        ),
        (
            "GitHub 镜像加速源",
            "https://ghfast.top/https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip",
        ),
        (
            "GitHub BtbN 备用源",
            "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip",
        ),
    ];

    let mut last_err = String::new();
    let mut downloaded_ok = false;
    for (name, url) in urls {
        progress(&format!("正在连接 {name} 下载 FFmpeg..."));
        let mut last_mb = 0u64;
        let mut dl_cb = |dl: u64, tot: u64| {
            let mb = dl / (1024 * 1024);
            if mb > last_mb || (tot > 0 && dl >= tot) {
                last_mb = mb;
                if tot > 0 {
                    let pct = (dl as f64 / tot as f64 * 100.0).clamp(0.0, 100.0);
                    progress(&format!(
                        "正在从 {name} 下载 FFmpeg：{:.1} MB / {:.1} MB ({:.0}%)",
                        dl as f64 / (1024.0 * 1024.0),
                        tot as f64 / (1024.0 * 1024.0),
                        pct
                    ));
                } else {
                    progress(&format!(
                        "正在从 {name} 下载 FFmpeg：{:.1} MB",
                        dl as f64 / (1024.0 * 1024.0)
                    ));
                }
            }
        };
        match crate::core::downloader::download_file(url, &zip_path, &[], None, Some(&mut dl_cb)) {
            Ok(_) => {
                downloaded_ok = true;
                break;
            }
            Err(e) => {
                last_err = format!("{name} 下载失败：{e}");
                let _ = std::fs::remove_file(&zip_path);
            }
        }
    }

    if !downloaded_ok {
        return Err(if last_err.is_empty() {
            "下载 FFmpeg 失败".to_string()
        } else {
            last_err
        });
    }

    progress("下载完成，正在解压 ffmpeg.exe...");
    let zip_s = zip_path.to_string_lossy().replace('\'', "''");
    let exe_s = target_exe.to_string_lossy().replace('\'', "''");
    let ps_script = format!(
        "Add-Type -AssemblyName System.IO.Compression.FileSystem; \
         $zip = [System.IO.Compression.ZipFile]::OpenRead('{zip_s}'); \
         try {{ \
           $entry = $zip.Entries | Where-Object {{ $_.FullName -match '(/|\\\\)ffmpeg\\.exe$' -or $_.Name -eq 'ffmpeg.exe' }} | Select-Object -First 1; \
           if (-not $entry) {{ throw '压缩包内未找到 ffmpeg.exe' }} \
           [System.IO.Compression.ZipFileExtensions]::ExtractToFile($entry, '{exe_s}', $true); \
         }} finally {{ $zip.Dispose() }}"
    );

    let mut cmd = Command::new("powershell");
    cmd.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &ps_script]);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let out = cmd
        .output()
        .map_err(|e| format!("调用 PowerShell 解压失败：{e}"))?;
    let _ = std::fs::remove_file(&zip_path);

    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!("解压 ffmpeg.exe 失败：{}", stderr.trim()));
    }

    let probe = probe_ffmpeg(&target_exe.to_string_lossy());
    if !probe.available {
        return Err("解压完成但无法运行 ffmpeg.exe，请检查杀毒软件拦截或手动指定路径".to_string());
    }
    Ok(target_exe)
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

    #[test]
    fn auto_and_clamped_bitrates_resolve_safely() {
        let sample_stderr = "\
Input #0, ogg, from 'demo.ogg':
  Duration: 00:03:45.12, start: 0.000000, bitrate: 131 kb/s
  Stream #0:0: Audio: vorbis, 44100 Hz, stereo, fltp, 128 kb/s
";
        assert_eq!(parse_ffmpeg_bitrate_kbps(sample_stderr), Some(128));
        assert_eq!(resolve_effective_bitrate("m4a", "auto", Some(128)), "128k");
        assert_eq!(resolve_effective_bitrate("m4a", "auto", Some(960)), "320k");
        assert_eq!(resolve_effective_bitrate("mp3", "512k", None), "320k");
        assert_eq!(resolve_effective_bitrate("m4a", "512k", None), "512k");
        assert_eq!(resolve_effective_bitrate("opus", "512k", None), "510k");
        assert_eq!(resolve_effective_bitrate("m4a", "auto", None), "192k");
    }
}
