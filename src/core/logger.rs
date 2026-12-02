//! 应用日志：写入 `logs/app.log` 并同时输出到 stderr。

use chrono::Local;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

struct Logger {
    dir: PathBuf,
    file: Mutex<Option<File>>,
}

static LOGGER: OnceLock<Logger> = OnceLock::new();

fn resolve_log_dir() -> PathBuf {
    let candidate = crate::core::settings::app_root_dir().join("logs");
    if std::fs::create_dir_all(&candidate).is_ok() {
        return candidate;
    }
    if let Some(base) = dirs::data_local_dir() {
        let candidate = base.join("有声书下载器").join("logs");
        let _ = std::fs::create_dir_all(&candidate);
        return candidate;
    }
    PathBuf::from("logs")
}

fn instance() -> &'static Logger {
    LOGGER.get_or_init(|| {
        let dir = resolve_log_dir();
        let _ = std::fs::create_dir_all(&dir);
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(dir.join("app.log"))
            .ok();
        Logger {
            dir,
            file: Mutex::new(file),
        }
    })
}

pub fn init() {
    let l = instance();
    info("logger", &format!("日志系统初始化完成，日志目录：{}", l.dir.display()));
}

pub fn log_dir() -> PathBuf {
    instance().dir.clone()
}

fn write_line(level: &str, module: &str, msg: &str) {
    let ts = Local::now().format("%Y-%m-%d %H:%M:%S");
    let line = format!("{ts} | {level:<7} | {module} | {msg}\n");
    eprint!("{line}");
    if let Ok(mut guard) = instance().file.lock() {
        if let Some(f) = guard.as_mut() {
            let _ = f.write_all(line.as_bytes());
        }
    }
}

pub fn info(module: &str, msg: &str) {
    write_line("INFO", module, msg);
}

pub fn warn(module: &str, msg: &str) {
    write_line("WARNING", module, msg);
}

pub fn error(module: &str, msg: &str) {
    write_line("ERROR", module, msg);
}
