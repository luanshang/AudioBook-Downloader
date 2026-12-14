//! QQ 音乐 hook 解码 launcher。
//!
//! 替代 parse_musicfile 的 `hook_qq_music.exe`：用 Frida 注入**正在运行的 QQ 音乐进程**，
//! 调用 `QQMusicCommon.dll` 导出的 `EncAndDesMediaFile::Open / GetSize / Read`
//! 把明文音频读出来。解密逻辑本身在 [`hook_qq_music.js`]（Frida 脚本，编译期内嵌）。
//!
//! 命令行与 `hook_qq_music.exe` 保持一致，主程序无需改动调用方式：
//!
//! ```text
//! qq-hook-launcher -i <加密文件> -o <输出目录>
//! ```
//!
//! 产物写到 `<输出目录>/<源文件名主干>.<映射后缀>`。

use frida::{Frida, Message, ScriptHandler};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::LazyLock;

static FRIDA: LazyLock<Frida> = LazyLock::new(|| unsafe { Frida::obtain() });

/// Frida 脚本：实际解密逻辑（内嵌，launcher 单文件自包含）。
const HOOK_SCRIPT: &str = include_str!("../hook_qq_music.js");

/// QQ 音乐主进程名（不含扩展名），大小写不敏感匹配。
const TARGET_PROCESS: &str = "qqmusic";

struct Args {
    input: PathBuf,
    out_dir: PathBuf,
    timeout_secs: u64,
}

fn parse_args() -> Result<Args, String> {
    let mut input: Option<PathBuf> = None;
    let mut out_dir: Option<PathBuf> = None;
    let mut timeout_secs: u64 = 300;
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "-i" | "--input" => input = it.next().map(PathBuf::from),
            "-o" | "--output" => out_dir = it.next().map(PathBuf::from),
            "-t" | "--timeout" => {
                timeout_secs = it
                    .next()
                    .and_then(|v| v.parse().ok())
                    .ok_or("--timeout 需要一个整数秒数")?;
            }
            "-h" | "--help" => {
                println!("用法: qq-hook-launcher -i <加密文件> -o <输出目录> [-t <超时秒数，默认 300>]");
                std::process::exit(0);
            }
            other => return Err(format!("未知参数：{other}")),
        }
    }
    let input = input.ok_or("缺少 -i <加密文件>")?;
    let out_dir = out_dir.ok_or("缺少 -o <输出目录>")?;
    if !input.is_file() {
        return Err(format!("输入文件不存在：{}", input.display()));
    }
    Ok(Args {
        input,
        out_dir,
        timeout_secs,
    })
}

/// 看门狗：frida-rust 0.17.2 的 `Exports::call` 在收到 RPC **错误回复**时
/// 反序列化失败（`invalid length 7, expected 4 elements`），消息进不了内部通道，
/// 其 `rx.recv()` 会永久阻塞。这里用独立线程兜底，超时直接终止进程，
/// 避免主程序在解密失败时被无限期挂住。
fn spawn_watchdog(timeout_secs: u64) {
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(timeout_secs));
        eprintln!(
            "QQ 音乐 hook 解码超时（{timeout_secs}s）。常见原因：JS 侧抛出错误导致 RPC 回复无法解析；\
             详见上方 [js] 日志。"
        );
        std::process::exit(3);
    });
}

/// 源后缀 → 产物后缀（与 unlock-music 的 HandlerMap 一致）。
fn output_ext(src: &Path) -> &'static str {
    let ext = src
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "mflac" | "mflac0" | "qmcflac" => "flac",
        "tkm" | "bkcm4a" | "6d3461" => "m4a",
        "mmp4" => "mp4",
        "qmc0" | "qmc3" | "bkcmp3" | "6d7033" => "mp3",
        _ => "ogg",
    }
}

struct Handler;

impl ScriptHandler for Handler {
    fn on_message(&mut self, message: Message, _data: Option<Vec<u8>>) {
        match message {
            Message::Log(msg) => eprintln!("[js] {:?}: {}", msg.level, msg.payload),
            Message::Error(err) => eprintln!("[js] 脚本错误：{err:?}"),
            other => eprintln!("[js] {other:?}"),
        }
    }
}

/// 找一个**纯 ASCII** 的可写目录供 Frida 的 File API 落地。
///
/// Frida 的 `new File(path, mode)` 遇到含非 ASCII 字符的路径会抛
/// `Illegal byte sequence`，因此不能直接把带中文的最终文件名交给 JS。
fn ascii_work_dir(preferred: &Path) -> Result<PathBuf, String> {
    let mut candidates: Vec<PathBuf> = vec![std::env::temp_dir(), preferred.to_path_buf()];
    candidates.push(PathBuf::from(r"C:\Windows\Temp"));
    for dir in candidates {
        let s = dir.to_string_lossy();
        if !s.is_ascii() {
            continue;
        }
        if std::fs::create_dir_all(&dir).is_ok() {
            return Ok(dir);
        }
    }
    Err("找不到纯 ASCII 的可写临时目录（Frida File API 不支持非 ASCII 路径）".to_string())
}

/// 对单个目标进程执行注入解密；成功返回产物路径。
fn decrypt_via_pid(pid: u32, src: &str, dst: &str) -> Result<(), String> {
    let device_manager = frida::DeviceManager::obtain(&FRIDA);
    let device = device_manager
        .get_local_device()
        .map_err(|e| format!("获取本地设备失败：{e}"))?;

    let session = device
        .attach(pid)
        .map_err(|e| format!("attach pid={pid} 失败：{e}"))?;

    let mut script_option = frida::ScriptOption::default();
    let mut script = session
        .create_script(HOOK_SCRIPT, &mut script_option)
        .map_err(|e| format!("创建脚本失败：{e}"))?;

    script
        .handle_message(Handler)
        .map_err(|e| format!("注册消息回调失败：{e}"))?;

    script.load().map_err(|e| format!("脚本加载失败：{e}"))?;

    // rpc.exports.decrypt(srcFileName, tmpFileName)
    let result = script.exports.call("decrypt", Some(json!([src, dst])));

    let _ = script.unload();
    let _ = session.detach();

    match result {
        Ok(_) => Ok(()),
        Err(e) => Err(format!("JS 解密调用失败：{e}")),
    }
}

fn main() -> ExitCode {
    let args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("参数错误：{e}");
            return ExitCode::from(2);
        }
    };

    eprintln!("[*] Frida version: {}", Frida::version());
    spawn_watchdog(args.timeout_secs);

    // 1. 定位 QQ 音乐进程
    let device_manager = frida::DeviceManager::obtain(&FRIDA);
    let device = match device_manager.get_local_device() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("获取本地设备失败：{e}");
            return ExitCode::FAILURE;
        }
    };

    let candidates: Vec<(u32, String)> = device
        .enumerate_processes()
        .into_iter()
        .filter(|p| p.get_name().to_ascii_lowercase().contains(TARGET_PROCESS))
        .map(|p| (p.get_pid(), p.get_name().to_string()))
        .collect();

    if candidates.is_empty() {
        eprintln!("未找到正在运行的 QQ 音乐进程（需匹配 *{TARGET_PROCESS}*），请先启动并登录 QQ 音乐。");
        return ExitCode::FAILURE;
    }
    eprintln!("[*] 候选进程：{candidates:?}");

    // 2. 准备输出路径
    if let Err(e) = std::fs::create_dir_all(&args.out_dir) {
        eprintln!("创建输出目录失败：{e}");
        return ExitCode::FAILURE;
    }
    let stem = args
        .input
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("output");
    let dst_path = args.out_dir.join(format!("{stem}.{}", output_ext(&args.input)));
    let src_str = args.input.to_string_lossy().to_string();
    let dst_str = dst_path.to_string_lossy().to_string();

    // 3. Frida 的 File API 只接受纯 ASCII 路径（含中文会抛 "Illegal byte sequence"），
    //    因此先落地到 ASCII 临时路径，成功后再由 Rust 复制到最终文件名。
    let work_dir = match ascii_work_dir(&args.out_dir) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let js_dst = work_dir.join(format!("qqhook_{}_{}.bin", std::process::id(), nanos));
    let js_dst_str = js_dst.to_string_lossy().to_string();

    // 4. 逐个候选进程尝试（可能存在多个 QQMusic 相关进程）
    let mut last_err = String::new();
    for (pid, name) in candidates {
        eprintln!("[*] 尝试注入 {name} (pid={pid}) ...");
        match decrypt_via_pid(pid, &src_str, &js_dst_str) {
            Ok(()) => match std::fs::metadata(&js_dst) {
                Ok(m) if m.len() > 0 => {
                    match std::fs::copy(&js_dst, &dst_path) {
                        Ok(_) => {
                            let _ = std::fs::remove_file(&js_dst);
                            eprintln!(
                                "[+] 解密完成：{}（{} 字节）",
                                dst_path.display(),
                                m.len()
                            );
                            return ExitCode::SUCCESS;
                        }
                        Err(e) => {
                            eprintln!("[-] 写出最终文件失败：{e}");
                            return ExitCode::FAILURE;
                        }
                    }
                }
                _ => {
                    last_err = format!("pid={pid} 注入成功但未生成有效输出文件");
                }
            },
            Err(e) => {
                eprintln!("[-] pid={pid} 失败：{e}");
                last_err = e;
            }
        }
    }

    let _ = std::fs::remove_file(&js_dst);
    eprintln!("QQ 音乐 hook 解码失败：{last_err}");
    ExitCode::FAILURE
}
