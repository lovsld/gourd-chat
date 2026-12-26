//! 本地诊断日志（M5 计划 2.8）：文件轮转 + 写盘前脱敏。
//!
//! 只记录启动、认证事件、网络/聊天错误的分类和用户可见文案，用于排查问题。
//! 业务代码不允许拼接 Token、Refresh Token、Cookie、授权码、密码；`scrub`
//! 在写盘前对常见凭据形态再做一层兜底掩码。

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use tauri::Manager;

/// 单个日志文件上限，超过后轮转
const MAX_FILE_BYTES: u64 = 5 * 1024 * 1024;
/// 轮转保留的旧文件个数（gourdchat.log.1 … .3）
const MAX_OLD_FILES: usize = 3;
const FILE_NAME: &str = "gourdchat.log";

struct Sink {
    path: PathBuf,
    file: Option<File>,
    written: u64,
}

static SINK: Mutex<Option<Sink>> = Mutex::new(None);

/// 启动时调用：定位日志目录、必要时轮转、安装 panic 钩子。失败只提示，不影响应用。
pub fn init(app: &tauri::App) {
    let dir = match app.path().app_log_dir() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("无法定位日志目录：{e}");
            return;
        }
    };
    if let Err(e) = std::fs::create_dir_all(&dir) {
        eprintln!("无法创建日志目录：{e}");
        return;
    }
    let path = dir.join(FILE_NAME);
    let written = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    if written >= MAX_FILE_BYTES {
        rotate(&path);
    }
    let file = OpenOptions::new().create(true).append(true).open(&path).ok();
    *SINK.lock().unwrap_or_else(|e| e.into_inner()) = Some(Sink { path, file, written });
    write("INFO ", format!("应用启动，版本 {}", app.package_info().version));
    install_panic_hook();
}

fn rotate(path: &Path) {
    let oldest = path.with_extension(format!("log.{MAX_OLD_FILES}"));
    let _ = std::fs::remove_file(&oldest);
    for i in (1..MAX_OLD_FILES).rev() {
        let from = path.with_extension(format!("log.{i}"));
        let to = path.with_extension(format!("log.{}", i + 1));
        let _ = std::fs::rename(&from, &to);
    }
    let _ = std::fs::rename(path, path.with_extension("log.1"));
}

fn install_panic_hook() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let location = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "未知位置".into());
        let payload = if let Some(s) = info.payload().downcast_ref::<&str>() {
            (*s).to_owned()
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            "未知崩溃".into()
        };
        let backtrace = std::backtrace::Backtrace::force_capture();
        write("ERROR", format!("崩溃：位置 {location}，原因 {payload}。{backtrace}"));
        // 崩溃记录落盘后再走默认钩子（stderr）；release 下 panic=abort 随之发生
        default(info);
    }));
}

/// 日志目录，供"打开日志目录"命令使用
pub fn log_dir() -> Option<PathBuf> {
    SINK
        .lock()
        .ok()
        .and_then(|g| g.as_ref().and_then(|s| s.path.parent().map(Path::to_path_buf)))
}

pub fn write(level: &str, message: String) {
    let millis = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let line = format!("[{millis} {level}] {}\n", scrub(&message));
    let mut guard = SINK.lock().unwrap_or_else(|e| e.into_inner());
    let Some(sink) = guard.as_mut() else { return };
    if sink.written + line.len() as u64 > MAX_FILE_BYTES {
        rotate(&sink.path.clone());
        sink.file = OpenOptions::new().create(true).append(true).open(&sink.path).ok();
        sink.written = 0;
    }
    if let Some(file) = sink.file.as_mut() {
        let _ = file.write_all(line.as_bytes());
        let _ = file.flush();
        sink.written += line.len() as u64;
    }
}

/// 写盘前的兜底脱敏：把常见凭据形态替换成掩码（sk- 与 Bearer 保留末 4 位便于对照）。
fn scrub(text: &str) -> String {
    const MARKERS: [&str; 8] = [
        "sk-", "Bearer ", "new_api_refresh=", "refresh_token", "code_verifier", "password", "Cookie:", "code=",
    ];
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < bytes.len() {
        let matched = MARKERS.iter().find(|m| bytes[i..].starts_with(m.as_bytes())).copied();
        match matched {
            None => {
                let ch = text[i..].chars().next().unwrap_or('\0');
                out.push(ch);
                i += ch.len_utf8();
            }
            Some(marker) => {
                let rest = &text[i + marker.len()..];
                let end = rest
                    .find(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | ',' | ';' | '&' | ')' | ']'))
                    .unwrap_or(rest.len());
                let value = &rest[..end];
                out.push_str(marker);
                if value.is_empty() {
                    // 标记后没有值（如行尾 "sk-"），原样保留
                } else if marker == "sk-" || marker == "Bearer " {
                    let keep: String = value.chars().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect();
                    out.push_str(&format!("****{keep}"));
                } else {
                    out.push_str("****");
                }
                i += marker.len() + end;
            }
        }
    }
    out
}

#[macro_export]
macro_rules! log_info {
    ($($arg:tt)*) => { $crate::log::write("INFO ", format!($($arg)*)) };
}

#[macro_export]
macro_rules! log_warn {
    ($($arg:tt)*) => { $crate::log::write("WARN ", format!($($arg)*)) };
}

#[macro_export]
macro_rules! log_error {
    ($($arg:tt)*) => { $crate::log::write("ERROR", format!($($arg)*)) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scrub_masks_credentials_and_keeps_context() {
        let s = scrub("token sk-abcdefghijklmnop 结束");
        assert!(!s.contains("abcdefghijklmnop"), "{s}");
        assert!(s.contains("sk-****mnop"), "{s}");
        assert!(s.starts_with("token "), "{s}");

        let s = scrub("Bearer xyz1234");
        assert_eq!(s, "Bearer ****1234");

        let s = scrub(r#"Cookie: new_api_refresh=sid.secret; Path=/"#);
        assert!(!s.contains("sid.secret"), "{s}");
        assert!(s.contains("Cookie:"), "{s}");

        let s = scrub("password=hunter2 code=abc");
        assert!(!s.contains("hunter2") && !s.contains("abc"), "{s}");

        assert_eq!(scrub("登录成功，用户 7"), "登录成功，用户 7");
        // 多字节字符不被切断
        assert_eq!(scrub("中文 sk-abcdefgh12345678 结束"), "中文 sk-****5678 结束");
    }

    #[test]
    fn scrub_handles_edge_shapes() {
        assert_eq!(scrub("sk-"), "sk-");
        assert_eq!(scrub("Bearer"), "Bearer");
        assert_eq!(scrub(""), "");
        assert_eq!(scrub("code= 后面是空格"), "code= 后面是空格");
        assert_eq!(scrub("code=abc, more"), "code=****, more");
    }
}