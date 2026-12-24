//! CLI çıktı katmanı: düz metin veya global `--json` bayrağı ile makinece okunabilir zarf.
//!
//! `--json` modunda tüm komutlar tek bir JSON nesnesi üretir:
//! `{"ok": true, "command": "hash", "data": {...} | null, "text": "...", "error": null}`.
//! Uzun süren / akış komutları (`watch`, `serve`, `tail -f`, `proxy` ...) `set_streaming(true)`
//! çağırarak her satırı anında NDJSON (`{"type":"line","text":"..."}`) olarak yazabilir.

use serde::Serialize;
use serde_json::{json, Value};
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

static JSON_MODE: AtomicBool = AtomicBool::new(false);
static STREAMING: AtomicBool = AtomicBool::new(false);
static LINES: Mutex<Vec<String>> = Mutex::new(Vec::new());
static PARTIAL: Mutex<String> = Mutex::new(String::new());
static DATA: Mutex<Option<Value>> = Mutex::new(None);

/// Global `--json` modunu açar/kapatır.
pub fn set_json_mode(on: bool) {
    JSON_MODE.store(on, Ordering::SeqCst);
}

/// `--json` modu etkin mi?
pub fn is_json() -> bool {
    JSON_MODE.load(Ordering::SeqCst)
}

/// Akış modunu açar: JSON modunda satırlar biriktirilmez, NDJSON olarak hemen yazılır.
pub fn set_streaming(on: bool) {
    STREAMING.store(on, Ordering::SeqCst);
}

fn is_streaming() -> bool {
    STREAMING.load(Ordering::SeqCst)
}

fn push_line(line: String) {
    if is_streaming() {
        println!("{}", json!({ "type": "line", "text": line }));
        let _ = std::io::stdout().flush();
    } else if let Ok(mut lines) = LINES.lock() {
        lines.push(line);
    }
}

/// Tek satır çıktı (`println!` karşılığı).
pub fn emit_line(line: String) {
    if !is_json() {
        println!("{}", line);
        return;
    }
    let pending = PARTIAL
        .lock()
        .map(|mut p| std::mem::take(&mut *p))
        .unwrap_or_default();
    let full = format!("{}{}", pending, line);
    for l in full.split('\n') {
        push_line(l.to_string());
    }
}

/// Satır sonu olmadan çıktı (`print!` karşılığı).
pub fn emit_text(text: String) {
    if !is_json() {
        print!("{}", text);
        let _ = std::io::stdout().flush();
        return;
    }
    let mut buf = PARTIAL
        .lock()
        .map(|mut p| std::mem::take(&mut *p))
        .unwrap_or_default();
    buf.push_str(&text);
    let mut parts: Vec<&str> = buf.split('\n').collect();
    let rest = parts.pop().unwrap_or_default().to_string();
    for l in parts {
        push_line(l.to_string());
    }
    if let Ok(mut p) = PARTIAL.lock() {
        *p = rest;
    }
}

/// Yapılandırılmış veri kaydeder; yalnızca `--json` modunda zarfın `data` alanına yazılır.
/// Düz metin modunda etkisizdir (insan okunur metin ayrıca `out!` ile yazılmalıdır).
pub fn emit_data<T: Serialize>(data: &T) {
    if !is_json() {
        return;
    }
    if let Ok(v) = serde_json::to_value(data) {
        if is_streaming() {
            println!("{}", json!({ "type": "data", "data": v }));
            let _ = std::io::stdout().flush();
        } else if let Ok(mut d) = DATA.lock() {
            *d = Some(v);
        }
    }
}

/// Komut bitişinde çağrılır; çıkış kodunu döndürür.
pub fn finish(command: &str, result: anyhow::Result<()>) -> i32 {
    if !is_json() {
        return match result {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("Hata: {:#}", e);
                1
            }
        };
    }
    let pending = PARTIAL
        .lock()
        .map(|mut p| std::mem::take(&mut *p))
        .unwrap_or_default();
    if !pending.is_empty() {
        push_line(pending);
    }
    let lines = LINES
        .lock()
        .map(|mut l| std::mem::take(&mut *l))
        .unwrap_or_default();
    let text = lines.join("\n");
    let data = DATA.lock().ok().and_then(|mut d| d.take()).or_else(|| {
        serde_json::from_str::<Value>(text.trim())
            .ok()
            .filter(|v| v.is_object() || v.is_array())
    });
    let (ok, error) = match &result {
        Ok(()) => (true, Value::Null),
        Err(e) => (false, Value::String(format!("{:#}", e))),
    };
    let envelope = if is_streaming() {
        json!({ "type": "end", "ok": ok, "command": command, "error": error })
    } else {
        json!({
            "ok": ok,
            "command": command,
            "data": data.unwrap_or(Value::Null),
            "text": text,
            "error": error,
        })
    };
    match serde_json::to_string_pretty(&envelope) {
        Ok(s) if !is_streaming() => println!("{}", s),
        _ => println!("{}", envelope),
    }
    if ok {
        0
    } else {
        1
    }
}
