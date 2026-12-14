//! 多平台加密音乐格式纯 Rust 解密引擎（零外部依赖）。
//!
//! 借鉴 MusicKey 与开源 unlock-music 规范，支持：
//! - **QQ 音乐 (QMC v1/v2)**：`.qmc0` / `.qmc2` / `.qmc3` / `.qmc4` / `.qmc6` / `.qmc8` /
//!   `.qmcflac` / `.qmcogg` / `.mflac` / `.mflac0` / `.mgg` / `.mgg0` / `.mgg1` / `.mggl` /
//!   `.mmp4` / `.tkm` / `.bkc*` / `.666c6163` / `.6d3461` / `.6d7033` / `.6f6767` / `.776176`
//! - **酷狗音乐 (KGM / KGMA / VPR)**：`.kgm` / `.kgma` / `.vpr` / `.kgm.flac` / `.vpr.flac`
//! - **酷我音乐 (KWM)**：`.kwm`
//! - **网易云音乐 (NCM)**：`.ncm`

use crate::core::decrypt::aes128_ecb_decrypt_pkcs7;
use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64_STD;
use std::path::{Path, PathBuf};

/// 支持的加密平台分类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EncryptedPlatform {
    QqMusic,
    Kugou,
    Kuwo,
    Netease,
}

impl EncryptedPlatform {
    pub fn key(self) -> &'static str {
        match self {
            Self::QqMusic => "qmc",
            Self::Kugou => "kgm",
            Self::Kuwo => "kwm",
            Self::Netease => "ncm",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::QqMusic => "QQ 音乐",
            Self::Kugou => "酷狗音乐",
            Self::Kuwo => "酷我音乐",
            Self::Netease => "网易云音乐",
        }
    }
}

/// 根据文件路径/后缀识别加密音乐平台（支持 `.kgm.flac` / `.vpr.flac` 双后缀）。
pub fn detect_encrypted_platform(path: &Path) -> Option<EncryptedPlatform> {
    let fname = path.file_name()?.to_str()?.to_ascii_lowercase();
    if fname.ends_with(".kgm.flac")
        || fname.ends_with(".vpr.flac")
        || fname.ends_with(".kgm")
        || fname.ends_with(".kgma")
        || fname.ends_with(".vpr")
    {
        return Some(EncryptedPlatform::Kugou);
    }
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "ncm" => Some(EncryptedPlatform::Netease),
        "kwm" => Some(EncryptedPlatform::Kuwo),
        "qmc0" | "qmc2" | "qmc3" | "qmc4" | "qmc6" | "qmc8" | "qmcflac" | "qmcogg" | "mflac"
        | "mflac0" | "mgg" | "mgg0" | "mgg1" | "mggl" | "mmp4" | "tkm" | "bkcape" | "bkcflac"
        | "bkcm4a" | "bkcmp3" | "bkcogg" | "bkcwav" | "bkcwma" | "666c6163" | "6d3461"
        | "6d7033" | "6f6767" | "776176" => Some(EncryptedPlatform::QqMusic),
        _ => None,
    }
}

pub fn is_encrypted_music_file(path: &Path) -> bool {
    detect_encrypted_platform(path).is_some()
}

/// 去除双后缀（如 `foo.kgm.flac` -> `foo`）以获得干净的输出文件主名。
pub fn clean_output_stem(path: &Path) -> String {
    let fname = path.file_name().and_then(|s| s.to_str()).unwrap_or("output");
    let lower = fname.to_ascii_lowercase();
    for double_ext in [".kgm.flac", ".vpr.flac"] {
        if lower.ends_with(double_ext) && fname.len() > double_ext.len() {
            return fname[..fname.len() - double_ext.len()].to_string();
        }
    }
    path.file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("output")
        .to_string()
}

/// 嗅探解密后音频流的真实容器格式后缀。
pub fn sniff_audio_ext(data: &[u8], fallback: &'static str) -> &'static str {
    if data.len() >= 4 {
        if &data[..4] == b"fLaC" {
            return "flac";
        }
        if &data[..4] == b"OggS" {
            return "ogg";
        }
        if &data[..4] == b"RIFF" {
            return "wav";
        }
        if &data[..4] == b"MAC " {
            return "ape";
        }
        if &data[..4] == b"FRM8" {
            return "dff";
        }
    }
    if data.len() >= 8 && &data[4..8] == b"ftyp" {
        return "m4a";
    }
    if data.len() >= 3 && &data[..3] == b"ID3" {
        return "mp3";
    }
    if data.len() >= 16
        && data[..16]
            == [
                0x30, 0x26, 0xb2, 0x75, 0x8e, 0x66, 0xcf, 0x11, 0xa6, 0xd9, 0x00, 0xaa, 0x00, 0x62,
                0xce, 0x6c,
            ]
    {
        return "wma";
    }
    if data.len() >= 2 && data[0] == 0xff {
        if (data[1] & 0xf6) == 0xf0 {
            return "aac";
        }
        if (data[1] & 0xe0) == 0xe0 {
            return "mp3";
        }
    }
    fallback
}

/// 解密单个加密音频文件，写出到 `out_dir/<stem>.<ext>`，返回 `(输出路径, 真实格式后缀, 平台名)`。
pub fn decrypt_music_file(
    src: &Path,
    out_dir: &Path,
    manual_ekey: Option<&str>,
) -> Result<(PathBuf, &'static str, &'static str), String> {
    let platform = detect_encrypted_platform(src)
        .ok_or_else(|| format!("不支持的加密格式：{}", src.display()))?;
    let raw = std::fs::read(src).map_err(|e| format!("读取文件失败：{e}"))?;
    let ext_hint = src
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    let (decrypted, out_ext) = match platform {
        EncryptedPlatform::Netease => decrypt_ncm_bytes(&raw)?,
        EncryptedPlatform::Kuwo => decrypt_kwm_bytes(&raw)?,
        EncryptedPlatform::Kugou => {
            let is_vpr = src
                .file_name()
                .and_then(|s| s.to_str())
                .map(|n| {
                    let l = n.to_ascii_lowercase();
                    l.ends_with(".vpr") || l.ends_with(".vpr.flac")
                })
                .unwrap_or(false);
            decrypt_kgm_bytes(&raw, is_vpr)?
        }
        EncryptedPlatform::QqMusic => match decrypt_qmc_bytes(&raw, &ext_hint, manual_ekey) {
            Ok(res) => res,
            Err(pure_err) => {
                // 纯 Rust 失败（新版 mgg / 缺 EKey 等）→ 走 parse_musicfile 的外部兜底链
                // （um / um1 离线解密 → hook_qq_music.exe 注入 QQ 音乐进程）。
                if crate::core::qq_hook::needs_external_fallback(src) {
                    match crate::core::qq_hook::decrypt_qq_music_via_tools(src, out_dir) {
                        Ok((path, ext)) => {
                            return Ok((path, ext, platform.label()));
                        }
                        Err(hook_err) => {
                            return Err(format!("{pure_err}；外部解码器亦失败：{hook_err}"));
                        }
                    }
                }
                return Err(pure_err);
            }
        },
    };

    std::fs::create_dir_all(out_dir).map_err(|e| format!("创建输出目录失败：{e}"))?;
    let stem = clean_output_stem(src);
    let out_path = out_dir.join(format!("{stem}.{out_ext}"));
    std::fs::write(&out_path, &decrypted).map_err(|e| format!("写入解密文件失败：{e}"))?;
    Ok((out_path, out_ext, platform.label()))
}

// ========================================================================= //
// 1. 网易云音乐 NCM (.ncm)
// ========================================================================= //

const NCM_MAGIC: &[u8; 8] = b"CTENFDAM";
const NCM_CORE_KEY: [u8; 16] = [
    0x68, 0x7a, 0x48, 0x52, 0x41, 0x6d, 0x73, 0x6f, 0x35, 0x6b, 0x49, 0x6e, 0x62, 0x61, 0x78, 0x57,
];
const NCM_META_KEY: [u8; 16] = [
    0x23, 0x31, 0x34, 0x6c, 0x6a, 0x6b, 0x5f, 0x21, 0x5c, 0x5d, 0x26, 0x30, 0x55, 0x3c, 0x27, 0x28,
];

pub fn decrypt_ncm_bytes(data: &[u8]) -> Result<(Vec<u8>, &'static str), String> {
    if data.len() < 14 || &data[..8] != NCM_MAGIC {
        return Err("不是有效的网易云 NCM 文件".into());
    }
    let mut off = 10usize;

    // 1. 核心 RC4 密钥
    let key_len = u32::from_le_bytes(data[off..off + 4].try_into().unwrap()) as usize;
    off += 4;
    if key_len == 0 || off + key_len > data.len() {
        return Err("NCM 密钥长度非法".into());
    }
    let key_cipher: Vec<u8> = data[off..off + key_len].iter().map(|b| b ^ 0x64).collect();
    off += key_len;

    let key_plain = aes128_ecb_decrypt_pkcs7(&NCM_CORE_KEY, &key_cipher)
        .map_err(|e| format!("NCM 核心密钥解密失败：{e}"))?;
    if key_plain.len() <= 17 {
        return Err("NCM 核心密钥内容异常".into());
    }
    let key_data = &key_plain[17..];

    // 构造 256 字节 NCM 密钥盒
    let mut s = [0u8; 256];
    for (i, slot) in s.iter_mut().enumerate() {
        *slot = i as u8;
    }
    let mut j: usize = 0;
    for i in 0..256 {
        j = (s[i] as usize + j + key_data[i % key_data.len()] as usize) & 0xff;
        s.swap(i, j);
    }
    let mut key_box = [0u8; 256];
    for i in 0..256 {
        let idx = (i + 1) & 0xff;
        let si = s[idx] as usize;
        let sj = s[(idx + si) & 0xff] as usize;
        key_box[i] = s[(si + sj) & 0xff];
    }

    // 2. 元数据（提取可选 format 提示）
    if off + 4 > data.len() {
        return Err("NCM 元数据头截断".into());
    }
    let meta_len = u32::from_le_bytes(data[off..off + 4].try_into().unwrap()) as usize;
    off += 4;
    let mut meta_format: Option<&'static str> = None;
    if meta_len > 0 {
        if off + meta_len > data.len() {
            return Err("NCM 元数据长度非法".into());
        }
        let meta_xor: Vec<u8> = data[off..off + meta_len].iter().map(|b| b ^ 0x63).collect();
        off += meta_len;
        if meta_xor.len() > 22 {
            if let Ok(b64_raw) = B64_STD.decode(&meta_xor[22..]) {
                if let Ok(plain) = aes128_ecb_decrypt_pkcs7(&NCM_META_KEY, &b64_raw) {
                    if let Ok(text) = std::str::from_utf8(&plain) {
                        if let Some((_, json_part)) = text.split_once(':') {
                            if let Ok(val) = serde_json::from_str::<serde_json::Value>(json_part) {
                                let fmt = val
                                    .get("format")
                                    .or_else(|| val.get("mainMusic").and_then(|m| m.get("format")))
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("");
                                meta_format = match fmt.to_ascii_lowercase().as_str() {
                                    "flac" => Some("flac"),
                                    "mp3" => Some("mp3"),
                                    _ => None,
                                };
                            }
                        }
                    }
                }
            }
        }
    }

    // 3. 跳过 CRC32 (4B) + 保留 (5B) + 封面图片 (4B + img_len)
    if off + 9 > data.len() {
        return Err("NCM 音频偏移截断".into());
    }
    let img_len = u32::from_le_bytes(data[off + 5..off + 9].try_into().unwrap()) as usize;
    off = off.saturating_add(13).saturating_add(img_len);
    if off >= data.len() {
        return Err("NCM 音频数据为空".into());
    }

    let mut audio = data[off..].to_vec();
    for (i, b) in audio.iter_mut().enumerate() {
        *b ^= key_box[i & 0xff];
    }
    let ext = meta_format.unwrap_or_else(|| sniff_audio_ext(&audio, "mp3"));
    Ok((audio, ext))
}

// ========================================================================= //
// 2. 酷我音乐 KWM (.kwm)
// ========================================================================= //

const KWM_MAGIC_1: &[u8; 16] = b"yeelion-kuwo-tme";
const KWM_MAGIC_2: &[u8; 16] = b"yeelion-kuwo\x00\x00\x00\x00";
const KWM_PREDEFINED_KEY: &[u8; 32] = b"MoOtOiTvINGwd2E6n0E1i7L5t2IoOoNk";

pub fn decrypt_kwm_bytes(data: &[u8]) -> Result<(Vec<u8>, &'static str), String> {
    if data.len() < 16 {
        return Err("KWM 文件过短".into());
    }
    let has_magic = &data[..16] == KWM_MAGIC_1 || &data[..16] == KWM_MAGIC_2;
    if !has_magic {
        if sniff_audio_ext(data, "") == "aac" {
            return Ok((data.to_vec(), "aac"));
        }
        return Err("不是有效的酷我 KWM 文件".into());
    }
    if data.len() <= 0x400 {
        return Err("KWM 文件头不完整".into());
    }
    let file_key_num = u64::from_le_bytes(data[0x18..0x20].try_into().unwrap());
    let key_str = file_key_num.to_string();
    let key_bytes = key_str.as_bytes();
    let mut mask = [0u8; 32];
    for i in 0..32 {
        mask[i] = KWM_PREDEFINED_KEY[i] ^ key_bytes[i % key_bytes.len()];
    }
    let mut audio = data[0x400..].to_vec();
    for (i, b) in audio.iter_mut().enumerate() {
        *b ^= mask[i & 31];
    }
    let ext = sniff_audio_ext(&audio, "flac");
    Ok((audio, ext))
}

// ========================================================================= //
// 3. 酷狗音乐 KGM / KGMA / VPR (.kgm / .kgma / .vpr)
// ========================================================================= //

const KGM_HEADER: [u8; 16] = [
    0x7c, 0xd5, 0x32, 0xeb, 0x86, 0x02, 0x7f, 0x4b, 0xa8, 0xaf, 0xa6, 0x8e, 0x0f, 0xff, 0x99, 0x14,
];
const VPR_HEADER: [u8; 16] = [
    0x05, 0x28, 0xbc, 0x96, 0xe9, 0xe4, 0x5a, 0x43, 0x91, 0xaa, 0xbd, 0xd0, 0x7a, 0xf5, 0x36, 0x31,
];
const VPR_MASK_DIFF: [u8; 17] = [
    0x25, 0xdf, 0xe8, 0xa6, 0x75, 0x1e, 0x75, 0x0e, 0x2f, 0x80, 0xf3, 0x2d, 0xb8, 0xb6, 0xe3, 0x11,
    0x00,
];

const KGM_MASK_V2_PREDEF: [u8; 272] = [
    0xb8, 0xd5, 0x3d, 0xb2, 0xe9, 0xaf, 0x78, 0x8c, 0x83, 0x33, 0x71, 0x51, 0x76, 0xa0, 0xcd, 0x37,
    0x2f, 0x3e, 0x35, 0x8d, 0xa9, 0xbe, 0x98, 0xb7, 0xe7, 0x8c, 0x22, 0xce, 0x5a, 0x61, 0xdf, 0x68,
    0x69, 0x89, 0xfe, 0xa5, 0xb6, 0xde, 0xa9, 0x77, 0xfc, 0xc8, 0xbd, 0xbd, 0xe5, 0x6d, 0x3e, 0x5a,
    0x36, 0xef, 0x69, 0x4e, 0xbe, 0xe1, 0xe9, 0x66, 0x1c, 0xf3, 0xd9, 0x02, 0xb6, 0xf2, 0x12, 0x9b,
    0x44, 0xd0, 0x6f, 0xb9, 0x35, 0x89, 0xb6, 0x46, 0x6d, 0x73, 0x82, 0x06, 0x69, 0xc1, 0xed, 0xd7,
    0x85, 0xc2, 0x30, 0xdf, 0xa2, 0x62, 0xbe, 0x79, 0x2d, 0x62, 0x62, 0x3d, 0x0d, 0x7e, 0xbe, 0x48,
    0x89, 0x23, 0x02, 0xa0, 0xe4, 0xd5, 0x75, 0x51, 0x32, 0x02, 0x53, 0xfd, 0x16, 0x3a, 0x21, 0x3b,
    0x16, 0x0f, 0xc3, 0xb2, 0xbb, 0xb3, 0xe2, 0xba, 0x3a, 0x3d, 0x13, 0xec, 0xf6, 0x01, 0x45, 0x84,
    0xa5, 0x70, 0x0f, 0x93, 0x49, 0x0c, 0x64, 0xcd, 0x31, 0xd5, 0xcc, 0x4c, 0x07, 0x01, 0x9e, 0x00,
    0x1a, 0x23, 0x90, 0xbf, 0x88, 0x1e, 0x3b, 0xab, 0xa6, 0x3e, 0xc4, 0x73, 0x47, 0x10, 0x7e, 0x3b,
    0x5e, 0xbc, 0xe3, 0x00, 0x84, 0xff, 0x09, 0xd4, 0xe0, 0x89, 0x0f, 0x5b, 0x58, 0x70, 0x4f, 0xfb,
    0x65, 0xd8, 0x5c, 0x53, 0x1b, 0xd3, 0xc8, 0xc6, 0xbf, 0xef, 0x98, 0xb0, 0x50, 0x4f, 0x0f, 0xea,
    0xe5, 0x83, 0x58, 0x8c, 0x28, 0x2c, 0x84, 0x67, 0xcd, 0xd0, 0x9e, 0x47, 0xdb, 0x27, 0x50, 0xca,
    0xf4, 0x63, 0x63, 0xe8, 0x97, 0x7f, 0x1b, 0x4b, 0x0c, 0xc2, 0xc1, 0x21, 0x4c, 0xcc, 0x58, 0xf5,
    0x94, 0x52, 0xa3, 0xf3, 0xd3, 0xe0, 0x68, 0xf4, 0x00, 0x23, 0xf3, 0x5e, 0x0a, 0x7b, 0x93, 0xdd,
    0xab, 0x12, 0xb2, 0x13, 0xe8, 0x84, 0xd7, 0xa7, 0x9f, 0x0f, 0x32, 0x4c, 0x55, 0x1d, 0x04, 0x36,
    0x52, 0xdc, 0x03, 0xf3, 0xf9, 0x4e, 0x42, 0xe9, 0x3d, 0x61, 0xef, 0x7c, 0xb6, 0xb3, 0x93, 0x50,
];

const KGM_TABLE1: [u8; 272] = [
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x01, 0x21, 0x01, 0x61, 0x01, 0x21, 0x01, 0xe1, 0x01, 0x21, 0x01, 0x61, 0x01, 0x21, 0x01,
    0xd2, 0x23, 0x02, 0x02, 0x42, 0x42, 0x02, 0x02, 0xc2, 0xc2, 0x02, 0x02, 0x42, 0x42, 0x02, 0x02,
    0xd3, 0xd3, 0x02, 0x03, 0x63, 0x43, 0x63, 0x03, 0xe3, 0xc3, 0xe3, 0x03, 0x63, 0x43, 0x63, 0x03,
    0x94, 0xb4, 0x94, 0x65, 0x04, 0x04, 0x04, 0x04, 0x84, 0x84, 0x84, 0x84, 0x04, 0x04, 0x04, 0x04,
    0x95, 0x95, 0x95, 0x95, 0x04, 0x05, 0x25, 0x05, 0xe5, 0x85, 0xa5, 0x85, 0xe5, 0x05, 0x25, 0x05,
    0xd6, 0xb6, 0x96, 0xb6, 0xd6, 0x27, 0x06, 0x06, 0xc6, 0xc6, 0x86, 0x86, 0xc6, 0xc6, 0x06, 0x06,
    0xd7, 0xd7, 0x97, 0x97, 0xd7, 0xd7, 0x06, 0x07, 0xe7, 0xc7, 0xe7, 0x87, 0xe7, 0xc7, 0xe7, 0x07,
    0x18, 0x38, 0x18, 0x78, 0x18, 0x38, 0x18, 0xe9, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08,
    0x19, 0x19, 0x19, 0x19, 0x19, 0x19, 0x19, 0x19, 0x08, 0x09, 0x29, 0x09, 0x69, 0x09, 0x29, 0x09,
    0xda, 0x3a, 0x1a, 0x3a, 0x5a, 0x3a, 0x1a, 0x3a, 0xda, 0x2b, 0x0a, 0x0a, 0x4a, 0x4a, 0x0a, 0x0a,
    0xdb, 0xdb, 0x1b, 0x1b, 0x5b, 0x5b, 0x1b, 0x1b, 0xdb, 0xdb, 0x0a, 0x0b, 0x6b, 0x4b, 0x6b, 0x0b,
    0x9c, 0xbc, 0x9c, 0x7c, 0x1c, 0x3c, 0x1c, 0x7c, 0x9c, 0xbc, 0x9c, 0x6d, 0x0c, 0x0c, 0x0c, 0x0c,
    0x9d, 0x9d, 0x9d, 0x9d, 0x1d, 0x1d, 0x1d, 0x1d, 0x9d, 0x9d, 0x9d, 0x9d, 0x0c, 0x0d, 0x2d, 0x0d,
    0xde, 0xbe, 0x9e, 0xbe, 0xde, 0x3e, 0x1e, 0x3e, 0xde, 0xbe, 0x9e, 0xbe, 0xde, 0x2f, 0x0e, 0x0e,
    0xdf, 0xdf, 0x9f, 0x9f, 0xdf, 0xdf, 0x1f, 0x1f, 0xdf, 0xdf, 0x9f, 0x9f, 0xdf, 0xdf, 0x0e, 0x0f,
    0x00, 0x20, 0x00, 0x60, 0x00, 0x20, 0x00, 0xe0, 0x00, 0x20, 0x00, 0x60, 0x00, 0x20, 0x00, 0xf1,
];

const KGM_TABLE2: [u8; 272] = [
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x01, 0x23, 0x01, 0x67, 0x01, 0x23, 0x01, 0xef, 0x01, 0x23, 0x01, 0x67, 0x01, 0x23, 0x01,
    0xdf, 0x21, 0x02, 0x02, 0x46, 0x46, 0x02, 0x02, 0xce, 0xce, 0x02, 0x02, 0x46, 0x46, 0x02, 0x02,
    0xde, 0xde, 0x02, 0x03, 0x65, 0x47, 0x65, 0x03, 0xed, 0xcf, 0xed, 0x03, 0x65, 0x47, 0x65, 0x03,
    0x9d, 0xbf, 0x9d, 0x63, 0x04, 0x04, 0x04, 0x04, 0x8c, 0x8c, 0x8c, 0x8c, 0x04, 0x04, 0x04, 0x04,
    0x9c, 0x9c, 0x9c, 0x9c, 0x04, 0x05, 0x27, 0x05, 0xeb, 0x8d, 0xaf, 0x8d, 0xeb, 0x05, 0x27, 0x05,
    0xdb, 0xbd, 0x9f, 0xbd, 0xdb, 0x25, 0x06, 0x06, 0xca, 0xca, 0x8e, 0x8e, 0xca, 0xca, 0x06, 0x06,
    0xda, 0xda, 0x9e, 0x9e, 0xda, 0xda, 0x06, 0x07, 0xe9, 0xcb, 0xe9, 0x8f, 0xe9, 0xcb, 0xe9, 0x07,
    0x19, 0x3b, 0x19, 0x7f, 0x19, 0x3b, 0x19, 0xe7, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08,
    0x18, 0x18, 0x18, 0x18, 0x18, 0x18, 0x18, 0x18, 0x08, 0x09, 0x2b, 0x09, 0x6f, 0x09, 0x2b, 0x09,
    0xd7, 0x39, 0x1b, 0x39, 0x5f, 0x39, 0x1b, 0x39, 0xd7, 0x29, 0x0a, 0x0a, 0x4e, 0x4e, 0x0a, 0x0a,
    0xd6, 0xd6, 0x1a, 0x1a, 0x5e, 0x5e, 0x1a, 0x1a, 0xd6, 0xd6, 0x0a, 0x0b, 0x6d, 0x4f, 0x6d, 0x0b,
    0x95, 0xb7, 0x95, 0x7b, 0x1d, 0x3f, 0x1d, 0x7b, 0x95, 0xb7, 0x95, 0x6b, 0x0c, 0x0c, 0x0c, 0x0c,
    0x94, 0x94, 0x94, 0x94, 0x1c, 0x1c, 0x1c, 0x1c, 0x94, 0x94, 0x94, 0x94, 0x0c, 0x0d, 0x2f, 0x0d,
    0xd3, 0xb5, 0x97, 0xb5, 0xd3, 0x3d, 0x1f, 0x3d, 0xd3, 0xb5, 0x97, 0xb5, 0xd3, 0x2d, 0x0e, 0x0e,
    0xd2, 0xd2, 0x96, 0x96, 0xd2, 0xd2, 0x1e, 0x1e, 0xd2, 0xd2, 0x96, 0x96, 0xd2, 0xd2, 0x0e, 0x0f,
    0x00, 0x22, 0x00, 0x66, 0x00, 0x22, 0x00, 0xee, 0x00, 0x22, 0x00, 0x66, 0x00, 0x22, 0x00, 0xfe,
];

#[inline]
fn kgm_pub_key_byte(mut o: usize) -> u8 {
    let mut v = 0u8;
    while o >= 0x11 {
        v ^= KGM_TABLE1[o % 272];
        o >>= 4;
        v ^= KGM_TABLE2[o % 272];
        o >>= 4;
    }
    v
}

#[inline]
fn kgm_scramble(x: u8) -> u8 {
    x ^ ((x & 0x0f) << 4)
}

pub fn decrypt_kgm_bytes(data: &[u8], is_vpr_hint: bool) -> Result<(Vec<u8>, &'static str), String> {
    if data.len() < 0x3c {
        return Err("KGM/VPR 文件过短".into());
    }
    let is_vpr = if data[..16] == VPR_HEADER {
        true
    } else if data[..16] == KGM_HEADER {
        false
    } else {
        return Err(if is_vpr_hint {
            "不是有效的酷狗 VPR 文件".into()
        } else {
            "不是有效的酷狗 KGM/KGMA 文件".into()
        });
    };

    let audio_offset = u32::from_le_bytes(data[0x10..0x14].try_into().unwrap()) as usize;
    let crypto_ver = u32::from_le_bytes(data[0x14..0x18].try_into().unwrap());
    if crypto_ver == 5 {
        return Err("酷狗 KGG (v5) 需要客户端本地密钥库，暂不支持直接解密".into());
    }
    if audio_offset >= data.len() {
        return Err(format!("KGM 音频偏移非法：{audio_offset}"));
    }

    let mut own_key = [0u8; 17];
    own_key[..16].copy_from_slice(&data[0x1c..0x2c]);
    own_key[16] = 0x00;

    let mut audio = data[audio_offset..].to_vec();
    for (pos, b) in audio.iter_mut().enumerate() {
        let med8 = kgm_scramble(own_key[pos % 17] ^ *b);
        let mask_v2 = kgm_scramble(KGM_MASK_V2_PREDEF[pos % 272] ^ kgm_pub_key_byte(pos >> 4));
        let mut out = med8 ^ mask_v2;
        if is_vpr {
            out ^= VPR_MASK_DIFF[pos % 17];
        }
        *b = out;
    }

    let ext = sniff_audio_ext(&audio, "mp3");
    Ok((audio, ext))
}

// ========================================================================= //
// 4. QQ 音乐 QMC v1 / v2 (.qmc* / .mflac* / .mgg* / .tkm / .bkc*)
// ========================================================================= //

const QMC1_STATIC_KEY: [u8; 128] = [
    0xc3, 0x4a, 0xd6, 0xca, 0x90, 0x67, 0xf7, 0x52, 0xd8, 0xa1, 0x66, 0x62, 0x9f, 0x5b, 0x09, 0x00,
    0xc3, 0x5e, 0x95, 0x23, 0x9f, 0x13, 0x11, 0x7e, 0xd8, 0x92, 0x3f, 0xbc, 0x90, 0xbb, 0x74, 0x0e,
    0xc3, 0x47, 0x74, 0x3d, 0x90, 0xaa, 0x3f, 0x51, 0xd8, 0xf4, 0x11, 0x84, 0x9f, 0xde, 0x95, 0x1d,
    0xc3, 0xc6, 0x09, 0xd5, 0x9f, 0xfa, 0x66, 0xf9, 0xd8, 0xf0, 0xf7, 0xa0, 0x90, 0xa1, 0xd6, 0xf3,
    0xc3, 0xf3, 0xd6, 0xa1, 0x90, 0xa0, 0xf7, 0xf0, 0xd8, 0xf9, 0x66, 0xfa, 0x9f, 0xd5, 0x09, 0xc6,
    0xc3, 0x1d, 0x95, 0xde, 0x9f, 0x84, 0x11, 0xf4, 0xd8, 0x51, 0x3f, 0xaa, 0x90, 0x3d, 0x74, 0x47,
    0xc3, 0x0e, 0x74, 0xbb, 0x90, 0xbc, 0x3f, 0x92, 0xd8, 0x7e, 0x11, 0x13, 0x9f, 0x23, 0x95, 0x5e,
    0xc3, 0x00, 0x09, 0x5b, 0x9f, 0x62, 0x66, 0xa1, 0xd8, 0x52, 0xf7, 0x67, 0x90, 0xca, 0xd6, 0x4a,
];

const QMC2_ENC_V2_PREFIX: &[u8] = b"QQMusic EncV2,Key:";
const QMC2_ENC_V2_KEY1: [u8; 16] = [
    0x33, 0x38, 0x36, 0x5a, 0x4a, 0x59, 0x21, 0x40, 0x23, 0x2a, 0x24, 0x25, 0x5e, 0x26, 0x29, 0x28,
];
const QMC2_ENC_V2_KEY2: [u8; 16] = [
    0x2a, 0x2a, 0x23, 0x21, 0x28, 0x23, 0x24, 0x25, 0x26, 0x5e, 0x61, 0x31, 0x63, 0x5a, 0x2c, 0x54,
];

fn qmc1_decrypt_in_place(buf: &mut [u8]) {
    for (pos, b) in buf.iter_mut().enumerate() {
        let idx = if pos > 0x7fff {
            (pos % 0x7fff) & 0x7f
        } else {
            pos & 0x7f
        };
        *b ^= QMC1_STATIC_KEY[idx];
    }
}

fn tea_decrypt_block(v: [u32; 2], k: [u32; 4]) -> [u32; 2] {
    const DELTA: u32 = 0x9e37_79b9;
    let mut v0 = v[0];
    let mut v1 = v[1];
    let mut sum = DELTA.wrapping_mul(16); // Tencent TEA: 16 rounds
    for _ in 0..16 {
        v1 = v1.wrapping_sub(
            ((v0 << 4).wrapping_add(k[2]))
                ^ v0.wrapping_add(sum)
                ^ ((v0 >> 5).wrapping_add(k[3])),
        );
        v0 = v0.wrapping_sub(
            ((v1 << 4).wrapping_add(k[0]))
                ^ v1.wrapping_add(sum)
                ^ ((v1 >> 5).wrapping_add(k[1])),
        );
        sum = sum.wrapping_sub(DELTA);
    }
    [v0, v1]
}

fn tea_cbc_decrypt(ciphertext: &[u8], key16: &[u8; 16]) -> Result<Vec<u8>, String> {
    if ciphertext.len() < 16 || ciphertext.len() % 8 != 0 {
        return Err(format!("TEA 密文长度非法：{}", ciphertext.len()));
    }
    let k = [
        u32::from_be_bytes(key16[0..4].try_into().unwrap()),
        u32::from_be_bytes(key16[4..8].try_into().unwrap()),
        u32::from_be_bytes(key16[8..12].try_into().unwrap()),
        u32::from_be_bytes(key16[12..16].try_into().unwrap()),
    ];
    let mut plain = vec![0u8; ciphertext.len()];
    let mut prev_dec = [0u32; 2];
    let mut prev_cipher = [0u32; 2];

    for (blk_idx, chunk) in ciphertext.chunks_exact(8).enumerate() {
        let c0 = u32::from_be_bytes(chunk[0..4].try_into().unwrap());
        let c1 = u32::from_be_bytes(chunk[4..8].try_into().unwrap());
        let dec = tea_decrypt_block([c0 ^ prev_dec[0], c1 ^ prev_dec[1]], k);
        let p0 = dec[0] ^ prev_cipher[0];
        let p1 = dec[1] ^ prev_cipher[1];
        plain[blk_idx * 8..blk_idx * 8 + 4].copy_from_slice(&p0.to_be_bytes());
        plain[blk_idx * 8 + 4..blk_idx * 8 + 8].copy_from_slice(&p1.to_be_bytes());
        prev_dec = dec;
        prev_cipher = [c0, c1];
    }

    let pad_len = (plain[0] & 0x7) as usize;
    let start = pad_len + 3;
    if start + 7 > plain.len() {
        return Err("TEA 填充长度非法".into());
    }
    if plain[plain.len() - 7..].iter().any(|&b| b != 0) {
        return Err("TEA 尾部 7 字节校验失败".into());
    }
    Ok(plain[start..plain.len() - 7].to_vec())
}

fn simple_make_key(salt: u8, len: usize) -> Vec<u8> {
    (0..len)
        .map(|i| {
            let tmp = (salt as f64 + (i as f64) * 0.1).tan();
            (tmp.abs() * 100.0) as u8
        })
        .collect()
}

fn derive_qmc2_ekey_v1(raw_b64: &[u8]) -> Result<Vec<u8>, String> {
    let raw = B64_STD
        .decode(raw_b64)
        .map_err(|e| format!("QMC EKey Base64 解码失败：{e}"))?;
    if raw.len() < 16 {
        return Err("QMC EKey 解码后过短".into());
    }
    let simple = simple_make_key(106, 8);
    let mut tea_key = [0u8; 16];
    for i in 0..8 {
        tea_key[i * 2] = simple[i];
        tea_key[i * 2 + 1] = raw[i];
    }
    let dec = tea_cbc_decrypt(&raw[8..], &tea_key)?;
    let mut out = Vec::with_capacity(8 + dec.len());
    out.extend_from_slice(&raw[..8]);
    out.extend_from_slice(&dec);
    Ok(out)
}

pub fn derive_qmc2_master_key(ekey: &str) -> Result<Vec<u8>, String> {
    let trimmed = ekey.trim().as_bytes();
    if trimmed.is_empty() {
        return Err("QMC EKey 为空".into());
    }
    if let Some(rest) = trimmed.strip_prefix(QMC2_ENC_V2_PREFIX) {
        let raw = B64_STD
            .decode(rest)
            .map_err(|e| format!("EncV2 EKey Base64 解码失败：{e}"))?;
        let mid = tea_cbc_decrypt(&raw, &QMC2_ENC_V2_KEY1)?;
        let v1_b64 = tea_cbc_decrypt(&mid, &QMC2_ENC_V2_KEY2)?;
        derive_qmc2_ekey_v1(&v1_b64)
    } else {
        derive_qmc2_ekey_v1(trimmed)
    }
}

fn qmc2_map_decrypt(buf: &mut [u8], key: &[u8]) -> Result<(), String> {
    if key.is_empty() {
        return Err("QMC2 Map 密钥为空".into());
    }
    let n = key.len();
    for (pos, b) in buf.iter_mut().enumerate() {
        let idx = if pos > 0x7fff { pos % 0x7fff } else { pos };
        let i = (idx.wrapping_mul(idx).wrapping_add(71214)) % n;
        let v = key[i];
        let shift = ((i & 7) + 4) & 7;
        let mask = v.wrapping_shl(shift as u32) | v.wrapping_shr(shift as u32);
        *b ^= mask;
    }
    Ok(())
}

fn qmc2_rc4_hash(key: &[u8]) -> u32 {
    let mut hash: u32 = 1;
    for &b in key {
        if b == 0 {
            continue;
        }
        let next = hash.wrapping_mul(b as u32);
        if next == 0 || next <= hash {
            break;
        }
        hash = next;
    }
    hash
}

fn qmc2_segment_key(seg_id: usize, seed: u8, hash_base: u32) -> usize {
    if seed == 0 {
        return 0;
    }
    let denom = ((seg_id as u64).wrapping_add(1)).wrapping_mul(seed as u64) as f64;
    ((hash_base as f64) / denom * 100.0) as usize
}

fn qmc2_rc4_decrypt(buf: &mut [u8], key: &[u8]) -> Result<(), String> {
    if key.is_empty() {
        return Err("QMC2 RC4 密钥为空".into());
    }
    let n = key.len();
    let hash_base = qmc2_rc4_hash(key);

    // 初始化原始 RC4 S-box（长度为 key.len()）
    let mut s_init: Vec<u8> = (0..n).map(|i| (i & 0xff) as u8).collect();
    let mut j: usize = 0;
    for i in 0..n {
        j = (j + s_init[i] as usize + key[i] as usize) % n;
        s_init.swap(i, j);
    }

    // 首段 128 字节特殊映射解密
    let first_end = buf.len().min(128);
    for pos in 0..first_end {
        let seg_k = qmc2_segment_key(pos, key[pos % n], hash_base);
        buf[pos] ^= key[seg_k % n];
    }

    // 后续按 5120 字节分段 RC4 解密
    const SEG_SIZE: usize = 5120;
    let mut offset = first_end;
    while offset < buf.len() {
        let seg_id = offset / SEG_SIZE;
        let seg_start = seg_id * SEG_SIZE;
        let seg_end = (seg_start + SEG_SIZE).min(buf.len());
        let in_seg_off = offset - seg_start;

        let mut s = s_init.clone();
        let skip = (qmc2_segment_key(seg_id, key[seg_id % n], hash_base) & 0x1ff) + in_seg_off;
        let mut i: usize = 0;
        let mut j: usize = 0;
        for _ in 0..skip {
            i = (i + 1) % n;
            j = (j + s[i] as usize) % n;
            s.swap(i, j);
        }
        for b in &mut buf[offset..seg_end] {
            i = (i + 1) % n;
            j = (j + s[i] as usize) % n;
            s.swap(i, j);
            let k = s[(s[i] as usize + s[j] as usize) % n];
            *b ^= k;
        }
        offset = seg_end;
    }
    Ok(())
}

struct QmcFooter {
    tail_size: usize,
    ekey: Option<String>,
    kind: &'static str,
}

fn is_valid_b64_bytes(b: &[u8]) -> bool {
    !b.is_empty()
        && b.iter()
            .all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'+' | b'/' | b'=' | b'-' | b'_'))
}

fn parse_qmc_footer(data: &[u8]) -> Option<QmcFooter> {
    let len = data.len();
    if len < 8 {
        return None;
    }
    let magic4 = &data[len - 4..];

    // 1. QTag: <payload><u32_be(payload_len)>"QTag"
    if magic4 == b"QTag" {
        let payload_len = u32::from_be_bytes(data[len - 8..len - 4].try_into().ok()?) as usize;
        let tail_size = payload_len + 8;
        if payload_len > 0 && tail_size <= len {
            let payload = &data[len - tail_size..len - 8];
            let text = std::str::from_utf8(payload).ok()?;
            let ekey = text.split(',').next().unwrap_or("").trim();
            if !ekey.is_empty() {
                return Some(QmcFooter {
                    tail_size,
                    ekey: Some(ekey.to_string()),
                    kind: "QTag",
                });
            }
        }
        return None;
    }

    // 2. STag: <payload><u32_be(payload_len)>"STag"（无内嵌密钥）
    if magic4 == b"STag" {
        let payload_len = u32::from_be_bytes(data[len - 8..len - 4].try_into().ok()?) as usize;
        let tail_size = payload_len + 8;
        if tail_size <= len {
            return Some(QmcFooter {
                tail_size,
                ekey: None,
                kind: "STag",
            });
        }
        return None;
    }

    // 3. musicex\0（新版客户端尾包，无内嵌密钥）
    if len >= 16 && &data[len - 8..] == b"musicex\x00" {
        let tag_size = u32::from_le_bytes(data[len - 16..len - 12].try_into().ok()?) as usize;
        if tag_size >= 16 && tag_size <= len {
            return Some(QmcFooter {
                tail_size: tag_size,
                ekey: None,
                kind: "MusicEx",
            });
        }
    }

    // 4. PcV1Legacy: <ekey_ascii><u32_le(ekey_len)>
    let ekey_len = u32::from_le_bytes(magic4.try_into().ok()?) as usize;
    if ekey_len >= 16 && ekey_len <= 1024 && ekey_len + 4 <= len {
        let raw_ekey = &data[len - 4 - ekey_len..len - 4];
        if is_valid_b64_bytes(raw_ekey) || raw_ekey.starts_with(QMC2_ENC_V2_PREFIX) {
            if let Ok(s) = std::str::from_utf8(raw_ekey) {
                return Some(QmcFooter {
                    tail_size: ekey_len + 4,
                    ekey: Some(s.to_string()),
                    kind: "PcV1Legacy",
                });
            }
        }
    }

    None
}

fn qmc_fallback_ext(raw_ext: &str) -> &'static str {
    match raw_ext {
        "mflac" | "mflac0" | "qmcflac" | "bkcflac" | "666c6163" => "flac",
        "mgg" | "mgg0" | "mgg1" | "mggl" | "qmcogg" | "qmc2" | "qmc4" | "qmc6" | "qmc8"
        | "bkcogg" | "6f6767" => "ogg",
        "mmp4" | "tkm" | "bkcm4a" | "6d3461" => "m4a",
        "bkcwav" | "776176" => "wav",
        "bkcape" => "ape",
        "bkcwma" => "wma",
        _ => "mp3",
    }
}

pub fn decrypt_qmc_bytes(
    data: &[u8],
    raw_ext: &str,
    manual_ekey: Option<&str>,
) -> Result<(Vec<u8>, &'static str), String> {
    let fallback = qmc_fallback_ext(raw_ext);
    let manual = manual_ekey.map(|s| s.trim()).filter(|s| !s.is_empty());

    // 尝试解析 QMC v2 尾包
    if let Some(footer) = parse_qmc_footer(data) {
        let ekey = footer.ekey.as_deref().or(manual).ok_or_else(|| {
            format!(
                "QQ 音乐 {} 类型文件不含内嵌密钥，请在页面「QQ 音乐 EKey」栏填写对应 EKey 后重试",
                footer.kind
            )
        })?;
        let audio_len = data.len().saturating_sub(footer.tail_size);
        if audio_len == 0 {
            return Err("QMC 音频数据为空".into());
        }
        let master_key = derive_qmc2_master_key(ekey)?;
        let mut audio = data[..audio_len].to_vec();
        if master_key.len() > 300 {
            qmc2_rc4_decrypt(&mut audio, &master_key)?;
        } else {
            qmc2_map_decrypt(&mut audio, &master_key)?;
        }
        let ext = sniff_audio_ext(&audio, fallback);
        return Ok((audio, ext));
    }

    // 若用户显式提供了 EKey，按 QMC v2 解密整文件
    if let Some(ekey) = manual {
        let master_key = derive_qmc2_master_key(ekey)?;
        let mut audio = data.to_vec();
        if master_key.len() > 300 {
            qmc2_rc4_decrypt(&mut audio, &master_key)?;
        } else {
            qmc2_map_decrypt(&mut audio, &master_key)?;
        }
        let ext = sniff_audio_ext(&audio, fallback);
        return Ok((audio, ext));
    }

    // 回退 QMC v1 静态密钥解密
    let mut audio = data.to_vec();
    qmc1_decrypt_in_place(&mut audio);
    let ext = sniff_audio_ext(&audio, fallback);
    Ok((audio, ext))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_encrypted_platforms_covers_all_extensions() {
        assert_eq!(
            detect_encrypted_platform(Path::new("song.mflac")),
            Some(EncryptedPlatform::QqMusic)
        );
        assert_eq!(
            detect_encrypted_platform(Path::new("song.qmc0")),
            Some(EncryptedPlatform::QqMusic)
        );
        assert_eq!(
            detect_encrypted_platform(Path::new("song.kgm.flac")),
            Some(EncryptedPlatform::Kugou)
        );
        assert_eq!(
            detect_encrypted_platform(Path::new("song.vpr")),
            Some(EncryptedPlatform::Kugou)
        );
        assert_eq!(
            detect_encrypted_platform(Path::new("song.kwm")),
            Some(EncryptedPlatform::Kuwo)
        );
        assert_eq!(
            detect_encrypted_platform(Path::new("song.ncm")),
            Some(EncryptedPlatform::Netease)
        );
        assert_eq!(detect_encrypted_platform(Path::new("song.mp3")), None);
        assert_eq!(clean_output_stem(Path::new("demo.kgm.flac")), "demo");
    }

    #[test]
    fn kwm_roundtrip_decrypts_flac_stream() {
        let mut kwm = vec![0u8; 0x400 + 64];
        kwm[..16].copy_from_slice(KWM_MAGIC_1);
        let key_num: u64 = 123456789012345;
        kwm[0x18..0x20].copy_from_slice(&key_num.to_le_bytes());

        let key_str = key_num.to_string();
        let kb = key_str.as_bytes();
        let mut mask = [0u8; 32];
        for i in 0..32 {
            mask[i] = KWM_PREDEFINED_KEY[i] ^ kb[i % kb.len()];
        }
        let mut plain = vec![0x55u8; 64];
        plain[..4].copy_from_slice(b"fLaC");
        for i in 0..64 {
            kwm[0x400 + i] = plain[i] ^ mask[i & 31];
        }

        let (dec, ext) = decrypt_kwm_bytes(&kwm).expect("kwm decrypt should succeed");
        assert_eq!(ext, "flac");
        assert_eq!(dec, plain);
    }

    #[test]
    fn kgm_and_vpr_roundtrip_decrypt_mp3_and_flac() {
        let mut own_key = [0u8; 17];
        for i in 0..16 {
            own_key[i] = (i as u8).wrapping_mul(17).wrapping_add(3);
        }
        let mut plain = vec![0x42u8; 512];
        plain[..3].copy_from_slice(b"ID3");

        // 构造 KGM 密文（inv of scramble is scramble itself!）
        let mut kgm = vec![0u8; 0x40 + plain.len()];
        kgm[..16].copy_from_slice(&KGM_HEADER);
        kgm[0x10..0x14].copy_from_slice(&(0x40u32).to_le_bytes());
        kgm[0x14..0x18].copy_from_slice(&(3u32).to_le_bytes());
        kgm[0x1c..0x2c].copy_from_slice(&own_key[..16]);
        for (pos, &p) in plain.iter().enumerate() {
            let mask_v2 = kgm_scramble(KGM_MASK_V2_PREDEF[pos % 272] ^ kgm_pub_key_byte(pos >> 4));
            let med8 = p ^ mask_v2;
            kgm[0x40 + pos] = kgm_scramble(med8) ^ own_key[pos % 17];
        }
        let (dec, ext) = decrypt_kgm_bytes(&kgm, false).expect("kgm decrypt should succeed");
        assert_eq!(ext, "mp3");
        assert_eq!(dec, plain);

        // 构造 VPR 密文
        let mut vpr = vec![0u8; 0x40 + plain.len()];
        vpr[..16].copy_from_slice(&VPR_HEADER);
        vpr[0x10..0x14].copy_from_slice(&(0x40u32).to_le_bytes());
        vpr[0x14..0x18].copy_from_slice(&(3u32).to_le_bytes());
        vpr[0x1c..0x2c].copy_from_slice(&own_key[..16]);
        for (pos, &p) in plain.iter().enumerate() {
            let mask_v2 = kgm_scramble(KGM_MASK_V2_PREDEF[pos % 272] ^ kgm_pub_key_byte(pos >> 4));
            let med8 = (p ^ VPR_MASK_DIFF[pos % 17]) ^ mask_v2;
            vpr[0x40 + pos] = kgm_scramble(med8) ^ own_key[pos % 17];
        }
        let (dec_vpr, ext_vpr) = decrypt_kgm_bytes(&vpr, true).expect("vpr decrypt should succeed");
        assert_eq!(ext_vpr, "mp3");
        assert_eq!(dec_vpr, plain);
    }

    #[test]
    fn qmc_matches_unlock_music_testdata_if_present() {
        let base = Path::new("archive/unlock-music/testdata");
        if !base.is_dir() {
            return;
        }
        // 1. QMC1 static
        if let (Ok(raw), Ok(target)) = (
            std::fs::read(base.join("qmc0_static_raw.bin")),
            std::fs::read(base.join("qmc0_static_target.bin")),
        ) {
            let (dec, _) = decrypt_qmc_bytes(&raw, "qmc0", None).expect("qmc0 static");
            assert_eq!(dec, target, "qmc0_static mismatch");
        }
        // 2. QMC2 map (mflac_map & mgg_map)
        for name in ["mflac_map", "mgg_map", "mflac_rc4", "mflac0_rc4"] {
            let raw_p = base.join(format!("{name}_raw.bin"));
            let suf_p = base.join(format!("{name}_suffix.bin"));
            let tgt_p = base.join(format!("{name}_target.bin"));
            if let (Ok(mut raw), Ok(suf), Ok(target)) = (
                std::fs::read(&raw_p),
                std::fs::read(&suf_p),
                std::fs::read(&tgt_p),
            ) {
                raw.extend_from_slice(&suf);
                let ext = if name.starts_with("mgg") { "mgg" } else { "mflac" };
                let (dec, _) = decrypt_qmc_bytes(&raw, ext, None)
                    .unwrap_or_else(|e| panic!("{name} decrypt failed: {e}"));
                assert_eq!(dec, target, "{name} decrypted output mismatch");
            }
        }
    }
}
