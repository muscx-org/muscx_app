//! A bounded log of event codes and panic source locations. Never logs panic
//! payloads, application messages, URLs or credentials.
use std::io::Write;
pub fn record(code: &str) {
    let dir = crate::state_store::state_directory();
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let path = dir.join("desktop-diagnostics.log");
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > 1024 * 1024) {
        let _ = std::fs::rename(&path, dir.join("desktop-diagnostics.previous.log"));
    }
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(path)
    {
        let _ = writeln!(file, "{} {code}", crate::session::now());
    }
}
pub fn install() {
    record("application-start");
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        record("application-panic");
        if let Some(location) = info.location() {
            record(&format!(
                "panic-source {}:{}:{}",
                location.file(),
                location.line(),
                location.column()
            ));
        }
        // Opt-in console diagnostics retain Rust's normal message/backtrace.
        // They are deliberately excluded from the persistent application log.
        if std::env::var_os("MUSCX_DEBUG_PANICS").is_some_and(|value| value == "1") {
            default_hook(info);
        }
    }));
}
pub fn code(message: &str, error: bool) -> &'static str {
    if !error {
        return "application-update";
    }
    if message.contains("timed out") || message.contains("deadline") {
        "request-timeout"
    } else if message.contains("audio") || message.contains("Stream") {
        "playback-error"
    } else if message.contains("Relay") || message.contains("relay") || message.contains("Handoff")
    {
        "connect-error"
    } else if message.contains("saved") || message.contains("settings") {
        "persistence-error"
    } else {
        "request-error"
    }
}
