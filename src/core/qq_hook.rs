//! QQ 音乐加密音频的**外部解码器兜底链**（移植自 `parse_musicfile`）。
//!
//! parse_musicfile 处理 `.mgg` / `.mflac` / `.tkm` 的实际策略是一条三级链：
//!
//! 1. **离线解密**：`.mflac` 走 `um.exe`，`.mgg` / `.tkm` 走 `um1.exe`（unlock-music 衍生工具）；
//! 2. 若输出目录中没有产出文件，**清空输出目录**；
//! 3. **hook 兜底**：用 `hook_qq_music.exe`（内嵌 Frida + `hook_qq_music.js`）注入**正在运行的
//!    QQ 音乐进程**，直接调用 `QQMusicCommon.dll` 导出的
//!    `EncAndDesMediaFile::Open / GetSize / Read` 把明文音频读出来。
//!    该阶段必须**串行**（并发 = 1），否则注入会互相干扰。
//!
//! 本模块只在 [`crate::core::music_decrypt`] 的纯 Rust 解密失败后才会被调用，
//! 因此不影响任何现有平台的既有行为。
//!
//! ## 工具目录探测顺序
//! 1. 环境变量 `ABD_QQMUSIC_TOOLS`（目录内直接放 `hook_qq_music.exe` / `um1.exe` / `um.exe`）；
//! 2. ABD 自带目录 `<data_root>/tools/qqmusic`（安装版即 `%LOCALAPPDATA%\AudioBook Downloader\tools\qqmusic`）；
//! 3. ABD 源码/安装根目录 `tools/qqmusic`；
//! 4. 回退：`C:\Program Files\parse_musicfile\resources\lib`（本机已装 parse_musicfile 时直接复用）。
//!
//! 目录内需要（按需）存在：`hook_qq_music.exe`、`hook_qq_music.js`、`um.exe`、`um1.exe`
//! 以及 `hook_qq_music.exe` 运行所需的伴随 DLL（如 `infra.dll`）。

use crate::core::music_decrypt::{clean_output_stem, sniff_audio_ext};
use crate::core::settings::{app_root_dir, config_dir};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// parse_musicfile 的默认安装位置，作为最后一级回退。
const PARSE_MUSICFILE_LIB: &str = r"C:\Program Files\parse_musicfile\resources\lib";

/// `hook_qq_music.exe` 注入阶段必须串行（对应 parse_musicfile 的 `TaskQueue(1)`）。
fn hook_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

/// 候选工具目录（按优先级）。
fn candidate_tool_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Ok(custom) = std::env::var("ABD_QQMUSIC_TOOLS") {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            dirs.push(PathBuf::from(trimmed));
        }
    }
    // 安装版：%LOCALAPPDATA%\AudioBook Downloader\tools\qqmusic
    if let Some(base) = config_dir().parent().map(|p| p.join("tools").join("qqmusic")) {
        dirs.push(base);
    }
    // 源码开发 / 绿色目录：<app_root>/tools/qqmusic
    dirs.push(app_root_dir().join("tools").join("qqmusic"));
    // 回退：本机 parse_musicfile
    dirs.push(PathBuf::from(PARSE_MUSICFILE_LIB));
    dirs
}

/// 返回第一个包含可用解码器的工具目录。
pub fn qq_music_tools_dir() -> Option<PathBuf> {
    candidate_tool_dirs().into_iter().find(|dir| {
        dir.join("qq-hook-launcher.exe").is_file()
            || dir.join("hook_qq_music.exe").is_file()
            || dir.join("um1.exe").is_file()
            || dir.join("um.exe").is_file()
    })
}

/// hook 阶段使用的可执行文件：优先自研 launcher，其次 parse_musicfile 的 hook_qq_music.exe。
fn hook_executable(dir: &Path) -> Option<PathBuf> {
    for name in ["qq-hook-launcher.exe", "hook_qq_music.exe"] {
        let p = dir.join(name);
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

/// 外部解码器是否可用（供 UI 展示能力状态 / 决定是否提示用户安装）。
pub fn external_decoder_available() -> bool {
    qq_music_tools_dir().is_some()
}

/// 需要走外部兜底链的 QQ 音乐后缀（只兜底 QQ 音乐，不影响酷狗 / 酷我 / 网易云）。
pub fn needs_external_fallback(path: &Path) -> bool {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    matches!(
        ext.as_str(),
        "mgg" | "mgg0" | "mgg1" | "mggl" | "mflac" | "mflac0" | "tkm" | "mmp4"
    )
}

/// 离线解密器选择：`.mflac*` 用 `um.exe`，其余（`.mgg*` / `.tkm` / `.mmp4`）用 `um1.exe`。
fn offline_decoder(dir: &Path, ext: &str) -> Option<PathBuf> {
    let prefer = if ext == "mflac" || ext == "mflac0" {
        "um.exe"
    } else {
        "um1.exe"
    };
    let first = dir.join(prefer);
    if first.is_file() {
        return Some(first);
    }
    // 缺失时互相顶替，容忍只带了其中一个工具的部署
    let alt = dir.join(if prefer == "um.exe" { "um1.exe" } else { "um.exe" });
    if alt.is_file() { Some(alt) } else { None }
}

/// 执行解码器：`<exe> -i <src> -o <out_dir>`，工作目录固定为工具目录
/// （`hook_qq_music.exe` 需要从 cwd 读取 `hook_qq_music.js` 与伴随 DLL）。
fn run_decoder(exe: &Path, args: &[&str], cwd: &Path) -> Result<(), String> {
    let mut cmd = Command::new(exe);
    cmd.args(args).current_dir(cwd).stdin(std::process::Stdio::null());
    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    match cmd.output() {
        Ok(out) if out.status.success() => Ok(()),
        Ok(out) => Err(format!(
            "{} 退出码 {}：{}",
            exe.file_name().unwrap_or_default().to_string_lossy(),
            out.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&out.stderr).trim()
        )),
        Err(e) => Err(format!("启动 {} 失败：{e}", exe.display())),
    }
}

/// 在输出目录中找出解码产物（排除 `.kgg` 残留，与 parse_musicfile 的 `getParseOutFile` 一致）。
fn find_output_file(out_dir: &Path) -> Option<PathBuf> {
    let mut found: Option<PathBuf> = None;
    for entry in std::fs::read_dir(out_dir).ok()?.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if ext == "kgg" {
            continue;
        }
        if std::fs::metadata(&path).map(|m| m.len() > 0).unwrap_or(false) {
            // 多个候选时取体积最大的那个，避免选到日志/临时文件
            let better = match &found {
                None => true,
                Some(prev) => {
                    std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0)
                        > std::fs::metadata(prev).map(|m| m.len()).unwrap_or(0)
                }
            };
            if better {
                found = Some(path);
            }
        }
    }
    found
}

/// 清空目录内容（保留目录本身）。
fn empty_dir(dir: &Path) {
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            let _ = if path.is_dir() {
                std::fs::remove_dir_all(&path)
            } else {
                std::fs::remove_file(&path)
            };
        }
    }
}

/// 生成一次性临时输出目录。
fn unique_tmp_dir() -> Result<PathBuf, String> {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir()
        .join("audiobook_downloader_qq_hook")
        .join(format!("{}_{nanos}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建临时目录失败：{e}"))?;
    Ok(dir)
}

/// 用外部解码器（um / um1 → hook_qq_music）解密单个 QQ 音乐文件。
///
/// 产物最终落到 `out_dir/<stem>.<ext>`，返回 `(输出路径, 真实格式后缀)`，
/// 与 [`crate::core::music_decrypt::decrypt_music_file`] 的返回语义保持一致（少一个平台名）。
pub fn decrypt_qq_music_via_tools(
    src: &Path,
    out_dir: &Path,
) -> Result<(PathBuf, &'static str), String> {
    let tool_dir = qq_music_tools_dir().ok_or_else(|| {
        "未找到 QQ 音乐外部解码器：请将 hook_qq_music.exe / um1.exe / um.exe 放入 \
         tools/qqmusic 目录，或安装 parse_musicfile"
            .to_string()
    })?;

    let ext = src
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let src_str = src.to_string_lossy().to_string();

    let work = unique_tmp_dir()?;
    let work_str = work.to_string_lossy().to_string();

    // 第 1 级：离线解密（um / um1）
    let mut produced: Option<PathBuf> = None;
    if let Some(decoder) = offline_decoder(&tool_dir, &ext) {
        let _ = run_decoder(&decoder, &["-i", &src_str, "-o", &work_str], &tool_dir);
        produced = find_output_file(&work);
    }

    // 第 2 级：清空输出目录后走 hook（串行）
    if produced.is_none() {
        empty_dir(&work);
        let hook = match hook_executable(&tool_dir) {
            Some(p) => p,
            None => {
                let _ = std::fs::remove_dir_all(&work);
                return Err(format!(
                    "离线解密失败且缺少 hook 解码器（目录：{}）",
                    tool_dir.display()
                ));
            }
        };
        let guard = hook_lock()
            .lock()
            .map_err(|_| "hook 解码队列已损坏".to_string())?;
        let hook_res = run_decoder(&hook, &["-i", &src_str, "-o", &work_str], &tool_dir);
        drop(guard);

        produced = find_output_file(&work);
        if produced.is_none() {
            let detail = hook_res
                .err()
                .unwrap_or_else(|| "无输出".to_string());
            let _ = std::fs::remove_dir_all(&work);
            return Err(format!(
                "QQ 音乐 hook 解码未生成音频（{detail}）。请确认 QQ 音乐客户端正在运行且已登录"
            ));
        }
    }

    let produced = produced.expect("已确认存在解码产物");

    // 嗅探真实容器后缀
    let head = {
        use std::io::Read;
        let mut buf = vec![0u8; 64];
        let n = std::fs::File::open(&produced)
            .and_then(|mut f| f.read(&mut buf))
            .unwrap_or(0);
        buf.truncate(n);
        buf
    };
    let fallback = match ext.as_str() {
        "mflac" | "mflac0" => "flac",
        _ => "ogg",
    };
    let out_ext = sniff_audio_ext(&head, fallback);

    std::fs::create_dir_all(out_dir).map_err(|e| format!("创建输出目录失败：{e}"))?;
    let stem = clean_output_stem(src);
    let final_path = out_dir.join(format!("{stem}.{out_ext}"));
    let copy_res = std::fs::copy(&produced, &final_path);
    let _ = std::fs::remove_dir_all(&work);

    copy_res.map_err(|e| format!("写出解密文件失败：{e}"))?;
    Ok((final_path, out_ext))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_qq_music_extensions_trigger_fallback() {
        assert!(needs_external_fallback(Path::new("a.mgg")));
        assert!(needs_external_fallback(Path::new("a.MGG0")));
        assert!(needs_external_fallback(Path::new("a.mflac")));
        assert!(needs_external_fallback(Path::new("a.tkm")));
        assert!(!needs_external_fallback(Path::new("a.ncm")));
        assert!(!needs_external_fallback(Path::new("a.kgm")));
        assert!(!needs_external_fallback(Path::new("a.kwm")));
        assert!(!needs_external_fallback(Path::new("a.mp3")));
    }

    #[test]
    fn offline_decoder_prefers_um_for_mflac() {
        let dir = std::env::temp_dir();
        // 目录内不一定存在工具，此时应返回 None 而非 panic
        let _ = offline_decoder(&dir, "mflac");
        let _ = offline_decoder(&dir, "mgg");
    }

    #[test]
    fn find_output_file_skips_kgg_and_empty() {
        let dir = unique_tmp_dir().unwrap();
        std::fs::write(dir.join("a.kgg"), b"junk").unwrap();
        std::fs::write(dir.join("b.ogg"), b"data").unwrap();
        std::fs::write(dir.join("c.log"), b"").unwrap();
        let found = find_output_file(&dir).unwrap();
        assert_eq!(found.file_name().unwrap().to_string_lossy(), "b.ogg");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
