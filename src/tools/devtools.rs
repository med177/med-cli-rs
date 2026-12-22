use anyhow::Result;
use clap::ValueEnum;
use serde_json::Value;
use std::time::{SystemTime, UNIX_EPOCH};

// ---------- JSON Formatla / Minify / Doğrula ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum JsonAction {
    Format,
    Minify,
    Validate,
}

impl JsonAction {
    pub fn as_str(&self) -> &'static str {
        match self {
            JsonAction::Format => "Formatla",
            JsonAction::Minify => "Minify",
            JsonAction::Validate => "Doğrula",
        }
    }
}

pub fn run_json(input: &str, action: JsonAction) -> Result<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        anyhow::bail!("Lütfen bir JSON metni girin.");
    }
    let value: Value =
        serde_json::from_str(trimmed).map_err(|e| anyhow::anyhow!("Geçersiz JSON: {}", e))?;

    match action {
        JsonAction::Format => Ok(serde_json::to_string_pretty(&value)?),
        JsonAction::Minify => Ok(serde_json::to_string(&value)?),
        JsonAction::Validate => {
            let kind = match &value {
                Value::Object(m) => format!("Nesne ({} anahtar)", m.len()),
                Value::Array(a) => format!("Dizi ({} eleman)", a.len()),
                Value::String(_) => "Metin (string)".to_string(),
                Value::Number(_) => "Sayı (number)".to_string(),
                Value::Bool(_) => "Mantıksal (boolean)".to_string(),
                Value::Null => "Null".to_string(),
            };
            Ok(format!("✓ Geçerli JSON — Tür: {}", kind))
        }
    }
}

// ---------- Base64 / URL Encode-Decode ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum EncodeKind {
    Base64,
    Base64Url,
    Url,
}

impl EncodeKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            EncodeKind::Base64 => "Base64",
            EncodeKind::Base64Url => "Base64URL",
            EncodeKind::Url => "URL",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum EncodeAction {
    Encode,
    Decode,
}

impl EncodeAction {
    pub fn as_str(&self) -> &'static str {
        match self {
            EncodeAction::Encode => "Kodla",
            EncodeAction::Decode => "Çöz",
        }
    }
}

pub fn run_encode(input: &str, kind: EncodeKind, action: EncodeAction) -> Result<String> {
    match (kind, action) {
        (EncodeKind::Base64, EncodeAction::Encode) => Ok(base64_encode(input.as_bytes(), false)),
        (EncodeKind::Base64Url, EncodeAction::Encode) => Ok(base64_encode(input.as_bytes(), true)),
        (EncodeKind::Base64, EncodeAction::Decode) => {
            let bytes = base64_decode_inner(input, false)?;
            String::from_utf8(bytes)
                .map_err(|e| anyhow::anyhow!("Çözülen veri geçerli UTF-8 değil: {}", e))
        }
        (EncodeKind::Base64Url, EncodeAction::Decode) => {
            let bytes = base64_decode_inner(input, true)?;
            String::from_utf8(bytes)
                .map_err(|e| anyhow::anyhow!("Çözülen veri geçerli UTF-8 değil: {}", e))
        }
        (EncodeKind::Url, EncodeAction::Encode) => Ok(url_encode(input)),
        (EncodeKind::Url, EncodeAction::Decode) => url_decode(input),
    }
}

pub fn base64_encode(input: &[u8], url_safe: bool) -> String {
    const STD_ALPHABET: &[u8; 64] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    const URL_ALPHABET: &[u8; 64] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let alphabet = if url_safe {
        URL_ALPHABET
    } else {
        STD_ALPHABET
    };

    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0];
        let b1 = if chunk.len() > 1 { chunk[1] } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] } else { 0 };

        out.push(alphabet[(b0 >> 2) as usize] as char);
        out.push(alphabet[(((b0 & 0x03) << 4) | (b1 >> 4)) as usize] as char);
        if chunk.len() > 1 {
            out.push(alphabet[(((b1 & 0x0F) << 2) | (b2 >> 6)) as usize] as char);
        } else if !url_safe {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(alphabet[(b2 & 0x3F) as usize] as char);
        } else if !url_safe {
            out.push('=');
        }
    }
    out
}

pub fn base64_decode(input: &str) -> Result<Vec<u8>> {
    base64_decode_inner(input, false)
}

pub fn base64url_decode(input: &str) -> Result<Vec<u8>> {
    base64_decode_inner(input, true)
}

fn base64_decode_inner(input: &str, url_safe: bool) -> Result<Vec<u8>> {
    let cleaned: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    if cleaned.is_empty() {
        return Ok(Vec::new());
    }

    let mut vals = Vec::with_capacity(cleaned.len());
    for b in cleaned {
        if b == b'=' {
            continue;
        }
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' if !url_safe => 62,
            b'/' if !url_safe => 63,
            b'-' if url_safe => 62,
            b'_' if url_safe => 63,
            _ => anyhow::bail!("Geçersiz Base64 karakteri: '{}'", b as char),
        };
        vals.push(val);
    }

    if vals.len() % 4 == 1 {
        anyhow::bail!("Geçersiz Base64 uzunluğu.");
    }

    let mut out = Vec::with_capacity(vals.len() * 3 / 4);
    for chunk in vals.chunks(4) {
        let a = chunk[0];
        let b = chunk[1];
        out.push((a << 2) | (b >> 4));
        if chunk.len() > 2 {
            let c = chunk[2];
            out.push((b << 4) | (c >> 2));
            if chunk.len() > 3 {
                let d = chunk[3];
                out.push((c << 6) | d);
            }
        }
    }
    Ok(out)
}

pub fn url_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            use std::fmt::Write;
            let _ = write!(&mut out, "%{:02X}", b);
        }
    }
    out
}

pub fn url_decode(input: &str) -> Result<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' => {
                if i + 2 >= bytes.len() {
                    anyhow::bail!("Eksik URL kaçış dizisi.");
                }
                let hi = hex_val(bytes[i + 1])?;
                let lo = hex_val(bytes[i + 2])?;
                out.push((hi << 4) | lo);
                i += 3;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8(out).map_err(|e| anyhow::anyhow!("Çözülen URL geçerli UTF-8 değil: {}", e))
}

fn hex_val(b: u8) -> Result<u8> {
    match b {
        b'0'..=b'9' => Ok(b - b'0'),
        b'a'..=b'f' => Ok(b - b'a' + 10),
        b'A'..=b'F' => Ok(b - b'A' + 10),
        _ => anyhow::bail!("Geçersiz hex karakteri: '{}'", b as char),
    }
}

// ---------- JWT Çözücü (imza doğrulaması yapmadan yerel inceleme) ----------

#[derive(Debug, Clone)]
pub struct JwtDecoded {
    pub header_pretty: String,
    pub payload_pretty: String,
    pub signature: String,
    pub time_notes: Vec<String>,
}

pub fn run_jwt_decode(token: &str) -> Result<JwtDecoded> {
    let clean = token
        .trim()
        .strip_prefix("Bearer ")
        .or_else(|| token.trim().strip_prefix("bearer "))
        .unwrap_or_else(|| token.trim());

    let parts: Vec<&str> = clean.split('.').collect();
    if parts.len() != 3 {
        anyhow::bail!("Geçersiz JWT biçimi. 3 bölüm (header.payload.signature) bekleniyor.");
    }

    let header_bytes = base64url_decode(parts[0])?;
    let payload_bytes = base64url_decode(parts[1])?;

    let header_val: Value = serde_json::from_slice(&header_bytes)
        .map_err(|e| anyhow::anyhow!("JWT header JSON çözülemedi: {}", e))?;
    let payload_val: Value = serde_json::from_slice(&payload_bytes)
        .map_err(|e| anyhow::anyhow!("JWT payload JSON çözülemedi: {}", e))?;

    let mut time_notes = Vec::new();
    let now_secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;

    if let Some(obj) = payload_val.as_object() {
        for (key, label) in [
            ("iat", "Oluşturulma (iat)"),
            ("nbf", "Geçerlilik başlangıcı (nbf)"),
            ("exp", "Son kullanma (exp)"),
        ] {
            if let Some(ts) = obj.get(key).and_then(Value::as_i64) {
                let formatted = format_unix_utc(ts);
                if key == "exp" {
                    let state = if ts < now_secs {
                        "SÜRESİ DOLMUŞ"
                    } else {
                        "Geçerli"
                    };
                    time_notes.push(format!("{}: {} UTC [{}]", label, formatted, state));
                } else {
                    time_notes.push(format!("{}: {} UTC", label, formatted));
                }
            }
        }
    }

    Ok(JwtDecoded {
        header_pretty: serde_json::to_string_pretty(&header_val)?,
        payload_pretty: serde_json::to_string_pretty(&payload_val)?,
        signature: parts[2].to_string(),
        time_notes,
    })
}

// ---------- UUID v4 & Güvenli Şifre / Token Üretici ----------

pub fn run_gen_uuid(count: usize) -> Result<Vec<String>> {
    let n = count.clamp(1, 100);
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        let mut bytes = [0u8; 16];
        getrandom::fill(&mut bytes)
            .map_err(|e| anyhow::anyhow!("Rastgele veri üretilemedi: {}", e))?;
        // RFC 9562 / 4122 UUID v4 bitleri
        bytes[6] = (bytes[6] & 0x0F) | 0x40;
        bytes[8] = (bytes[8] & 0x3F) | 0x80;
        out.push(format!(
            "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
            bytes[0], bytes[1], bytes[2], bytes[3],
            bytes[4], bytes[5],
            bytes[6], bytes[7],
            bytes[8], bytes[9],
            bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15]
        ));
    }
    Ok(out)
}

#[derive(Debug, Clone)]
pub struct PasswordOptions {
    pub length: usize,
    pub uppercase: bool,
    pub lowercase: bool,
    pub digits: bool,
    pub symbols: bool,
    pub count: usize,
}

pub fn run_gen_password(opts: &PasswordOptions) -> Result<Vec<String>> {
    let mut alphabet = Vec::new();
    if opts.uppercase {
        alphabet.extend_from_slice(b"ABCDEFGHIJKLMNOPQRSTUVWXYZ");
    }
    if opts.lowercase {
        alphabet.extend_from_slice(b"abcdefghijklmnopqrstuvwxyz");
    }
    if opts.digits {
        alphabet.extend_from_slice(b"0123456789");
    }
    if opts.symbols {
        alphabet.extend_from_slice(b"!@#$%^&*()-_=+[]{}:;,.?");
    }
    if alphabet.is_empty() {
        anyhow::bail!("En az bir karakter kümesi seçilmelidir.");
    }

    let length = opts.length.clamp(4, 256);
    let count = opts.count.clamp(1, 50);
    let max_unbiased = (256 / alphabet.len()) * alphabet.len();
    let mut out = Vec::with_capacity(count);

    for _ in 0..count {
        let mut pw = String::with_capacity(length);
        let mut buf = [0u8; 64];
        while pw.len() < length {
            getrandom::fill(&mut buf)
                .map_err(|e| anyhow::anyhow!("Rastgele veri üretilemedi: {}", e))?;
            for b in buf {
                if (b as usize) < max_unbiased {
                    let idx = (b as usize) % alphabet.len();
                    pw.push(alphabet[idx] as char);
                    if pw.len() == length {
                        break;
                    }
                }
            }
        }
        out.push(pw);
    }

    Ok(out)
}

// ---------- Zaman Damgası Dönüştürücü (saf Rust, UTC) ----------

#[derive(Debug, Clone)]
pub struct TimeResult {
    pub unix_seconds: i64,
    pub unix_millis: i64,
    pub utc_iso: String,
    pub utc_readable: String,
}

pub fn run_time_now() -> TimeResult {
    let dur = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let secs = dur.as_secs() as i64;
    let millis = dur.as_millis() as i64;
    build_time_result(secs, millis)
}

pub fn run_time_from_timestamp(raw: &str) -> Result<TimeResult> {
    let trimmed = raw.trim();
    let value: i64 = trimmed
        .parse()
        .map_err(|_| anyhow::anyhow!("Geçersiz zaman damgası: {}", trimmed))?;

    // 10^12 üstü değerler milisaniye kabul edilir
    let (secs, millis) = if value.abs() >= 1_000_000_000_000 {
        (value.div_euclid(1000), value)
    } else {
        (value, value.saturating_mul(1000))
    };
    Ok(build_time_result(secs, millis))
}

/// `YYYY-MM-DD HH:MM:SS` veya `YYYY-MM-DDTHH:MM:SS` (opsiyonel `Z`) biçimini UTC olarak çözer.
pub fn run_time_from_datetime(raw: &str) -> Result<TimeResult> {
    let trimmed = raw.trim().trim_end_matches('Z').trim_end_matches('z');
    let (date_part, time_part) = if let Some(pair) = trimmed.split_once('T') {
        pair
    } else if let Some(pair) = trimmed.split_once(' ') {
        pair
    } else {
        (trimmed, "00:00:00")
    };

    let d: Vec<&str> = date_part.split('-').collect();
    if d.len() != 3 {
        anyhow::bail!("Geçersiz tarih biçimi. Beklenen: YYYY-MM-DD [HH:MM:SS]");
    }
    let year: i64 = d[0]
        .parse()
        .map_err(|_| anyhow::anyhow!("Geçersiz yıl: {}", d[0]))?;
    let month: u32 = d[1]
        .parse()
        .map_err(|_| anyhow::anyhow!("Geçersiz ay: {}", d[1]))?;
    let day: u32 = d[2]
        .parse()
        .map_err(|_| anyhow::anyhow!("Geçersiz gün: {}", d[2]))?;

    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        anyhow::bail!("Ay (1-12) veya gün (1-31) aralık dışında.");
    }

    let t: Vec<&str> = time_part.split(':').collect();
    let hour: i64 = t
        .first()
        .unwrap_or(&"0")
        .parse()
        .map_err(|_| anyhow::anyhow!("Geçersiz saat."))?;
    let min: i64 = t
        .get(1)
        .unwrap_or(&"0")
        .parse()
        .map_err(|_| anyhow::anyhow!("Geçersiz dakika."))?;
    let sec: i64 = t
        .get(2)
        .unwrap_or(&"0")
        .split('.')
        .next()
        .unwrap_or("0")
        .parse()
        .map_err(|_| anyhow::anyhow!("Geçersiz saniye."))?;

    if !(0..=23).contains(&hour) || !(0..=59).contains(&min) || !(0..=59).contains(&sec) {
        anyhow::bail!("Saat/dakika/saniye aralık dışında.");
    }

    let days = days_from_civil(year, month, day);
    let secs = days * 86_400 + hour * 3_600 + min * 60 + sec;
    Ok(build_time_result(secs, secs.saturating_mul(1000)))
}

fn build_time_result(secs: i64, millis: i64) -> TimeResult {
    let readable = format_unix_utc(secs);
    let iso = format!("{}Z", readable.replace(' ', "T"));
    TimeResult {
        unix_seconds: secs,
        unix_millis: millis,
        utc_iso: iso,
        utc_readable: readable,
    }
}

pub fn format_unix_utc(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    let day_secs = secs.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour = day_secs / 3_600;
    let min = (day_secs % 3_600) / 60;
    let sec = day_secs % 60;
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        year, month, day, hour, min, sec
    )
}

// Howard Hinnant takvim algoritmaları
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = year - if month <= 2 { 1 } else { 0 };
    let era = y.div_euclid(400);
    let yoe = (y - era * 400) as u64;
    let m = month as u64;
    let d = day as u64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe as i64 - 719_468
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = y + if m <= 2 { 1 } else { 0 };
    (year, m, d)
}
