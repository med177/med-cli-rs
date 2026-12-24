use anyhow::Result;
use clap::ValueEnum;
use qrcode::render::svg;
use qrcode::QrCode;
use regex::RegexBuilder;
use serde_json::{Map, Value};
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::devtools::{format_unix_utc, run_time_now};
use crate::tools::resolve_absolute_path;

// ---------- Regex Test Edici ----------

pub fn run_regex_test(pattern: &str, text: &str, case_insensitive: bool) -> Result<String> {
    if pattern.is_empty() {
        anyhow::bail!("Lütfen bir regex deseni girin.");
    }
    let re = RegexBuilder::new(pattern)
        .case_insensitive(case_insensitive)
        .multi_line(true)
        .build()
        .map_err(|e| anyhow::anyhow!("Geçersiz regex deseni: {}", e))?;

    let mut lines = Vec::new();
    let mut match_count = 0usize;
    for caps in re.captures_iter(text) {
        if let Some(m) = caps.get(0) {
            match_count += 1;
            let line_no = text[..m.start()].bytes().filter(|&b| b == b'\n').count() + 1;
            lines.push(format!(
                "#{:<3} satır {:<3} [{}..{}]: \"{}\"",
                match_count,
                line_no,
                m.start(),
                m.end(),
                m.as_str()
            ));
            for i in 1..caps.len() {
                if let Some(g) = caps.get(i) {
                    lines.push(format!("     grup {}: \"{}\"", i, g.as_str()));
                }
            }
            if match_count >= 200 {
                lines.push("... (ilk 200 eşleşme gösterildi)".to_string());
                break;
            }
        }
    }

    if match_count == 0 {
        Ok("Eşleşme bulunamadı.".to_string())
    } else {
        Ok(format!(
            "Toplam {} eşleşme bulundu:\n\n{}",
            match_count,
            lines.join("\n")
        ))
    }
}

// ---------- Metin / Dosya Farkı (LCS diff) ----------

pub fn run_diff_texts(left: &str, right: &str) -> String {
    let a: Vec<&str> = left.lines().collect();
    let b: Vec<&str> = right.lines().collect();
    let n = a.len();
    let m = b.len();

    // Çok büyük girdilerde bellek koruması
    if n * m > 4_000_000 {
        return format!(
            "Girdiler satır satır LCS için çok büyük ({} vs {} satır). Lütfen daha küçük metin/dosya seçin.",
            n, m
        );
    }

    let mut dp = vec![vec![0usize; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            dp[i][j] = if a[i] == b[j] {
                dp[i + 1][j + 1] + 1
            } else {
                dp[i + 1][j].max(dp[i][j + 1])
            };
        }
    }

    let mut out = Vec::new();
    let (mut i, mut j) = (0, 0);
    let (mut added, mut removed) = (0usize, 0usize);
    while i < n && j < m {
        if a[i] == b[j] {
            out.push(format!("  {}", a[i]));
            i += 1;
            j += 1;
        } else if dp[i + 1][j] >= dp[i][j + 1] {
            out.push(format!("- {}", a[i]));
            removed += 1;
            i += 1;
        } else {
            out.push(format!("+ {}", b[j]));
            added += 1;
            j += 1;
        }
    }
    while i < n {
        out.push(format!("- {}", a[i]));
        removed += 1;
        i += 1;
    }
    while j < m {
        out.push(format!("+ {}", b[j]));
        added += 1;
        j += 1;
    }

    if added == 0 && removed == 0 {
        "İçerikler tamamen aynı (fark yok).".to_string()
    } else {
        format!(
            "Özet: +{} eklenen, -{} silinen\n\n{}",
            added,
            removed,
            out.join("\n")
        )
    }
}

pub fn run_diff_files(left_path: &str, right_path: &str) -> Result<String> {
    let left = fs::read_to_string(left_path)
        .map_err(|e| anyhow::anyhow!("İlk dosya okunamadı ({}): {}", left_path, e))?;
    let right = fs::read_to_string(right_path)
        .map_err(|e| anyhow::anyhow!("İkinci dosya okunamadı ({}): {}", right_path, e))?;
    Ok(format!(
        "--- {}\n+++ {}\n{}",
        left_path,
        right_path,
        run_diff_texts(&left, &right)
    ))
}

// ---------- Sayı Tabanı & Renk Dönüştürücü ----------

pub fn run_convert_number(input: &str) -> Result<String> {
    let raw = input.trim().replace('_', "");
    if raw.is_empty() {
        anyhow::bail!("Lütfen bir sayı girin (ör. 255, 0xff, 0b1010, 0o77).");
    }
    let (negative, rest) = if let Some(r) = raw.strip_prefix('-') {
        (true, r)
    } else {
        (false, raw.as_str())
    };

    let parsed: u128 =
        if let Some(hex) = rest.strip_prefix("0x").or_else(|| rest.strip_prefix("0X")) {
            u128::from_str_radix(hex, 16)
        } else if let Some(bin) = rest.strip_prefix("0b").or_else(|| rest.strip_prefix("0B")) {
            u128::from_str_radix(bin, 2)
        } else if let Some(oct) = rest.strip_prefix("0o").or_else(|| rest.strip_prefix("0O")) {
            u128::from_str_radix(oct, 8)
        } else {
            rest.parse::<u128>()
        }
        .map_err(|_| anyhow::anyhow!("Geçersiz sayı biçimi: {}", input))?;

    let sign = if negative && parsed != 0 { "-" } else { "" };
    Ok(format!(
        "DEC (10) : {}{}\nHEX (16) : {}0x{:X}\nOCT (8)  : {}0o{:o}\nBIN (2)  : {}0b{:b}",
        sign, parsed, sign, parsed, sign, parsed, sign, parsed
    ))
}

/// Renk dizesini (`#hex`, `rgb(...)`, `hsl(...)`) `(r, g, b)` üçlüsüne çözer.
pub fn parse_color_to_rgb(input: &str) -> Result<(u8, u8, u8)> {
    let s = input.trim();
    if let Some(hex) = s.strip_prefix('#') {
        parse_hex_rgb(hex)
    } else if let Some(inner) = s
        .to_ascii_lowercase()
        .strip_prefix("rgb(")
        .and_then(|v| v.strip_suffix(')'))
    {
        let parts: Vec<&str> = inner.split(',').collect();
        if parts.len() != 3 {
            anyhow::bail!("RGB biçimi: rgb(255, 128, 0)");
        }
        Ok((
            parts[0].trim().parse::<u8>()?,
            parts[1].trim().parse::<u8>()?,
            parts[2].trim().parse::<u8>()?,
        ))
    } else if let Some(inner) = s
        .to_ascii_lowercase()
        .strip_prefix("hsl(")
        .and_then(|v| v.strip_suffix(')'))
    {
        let parts: Vec<&str> = inner.split(',').collect();
        if parts.len() != 3 {
            anyhow::bail!("HSL biçimi: hsl(120, 100%, 50%)");
        }
        let h: f64 = parts[0].trim().parse()?;
        let sat: f64 = parts[1].trim().trim_end_matches('%').parse::<f64>()? / 100.0;
        let l: f64 = parts[2].trim().trim_end_matches('%').parse::<f64>()? / 100.0;
        Ok(hsl_to_rgb(h, sat.clamp(0.0, 1.0), l.clamp(0.0, 1.0)))
    } else {
        parse_hex_rgb(s)
    }
}

pub fn run_convert_color(input: &str) -> Result<String> {
    let (r, g, b) = parse_color_to_rgb(input)?;

    let (h, sat, l) = rgb_to_hsl(r, g, b);
    Ok(format!(
        "HEX : #{:02X}{:02X}{:02X}\nRGB : rgb({}, {}, {})\nHSL : hsl({:.0}, {:.0}%, {:.0}%)",
        r,
        g,
        b,
        r,
        g,
        b,
        h,
        sat * 100.0,
        l * 100.0
    ))
}

fn parse_hex_rgb(hex: &str) -> Result<(u8, u8, u8)> {
    let h = hex.trim();
    match h.len() {
        3 => {
            let r = u8::from_str_radix(&h[0..1], 16)? * 17;
            let g = u8::from_str_radix(&h[1..2], 16)? * 17;
            let b = u8::from_str_radix(&h[2..3], 16)? * 17;
            Ok((r, g, b))
        }
        6 => {
            let r = u8::from_str_radix(&h[0..2], 16)?;
            let g = u8::from_str_radix(&h[2..4], 16)?;
            let b = u8::from_str_radix(&h[4..6], 16)?;
            Ok((r, g, b))
        }
        _ => anyhow::bail!("Geçersiz HEX renk: #{} (3 veya 6 karakter bekleniyor)", h),
    }
}

fn rgb_to_hsl(r: u8, g: u8, b: u8) -> (f64, f64, f64) {
    let rf = r as f64 / 255.0;
    let gf = g as f64 / 255.0;
    let bf = b as f64 / 255.0;
    let max = rf.max(gf).max(bf);
    let min = rf.min(gf).min(bf);
    let l = (max + min) / 2.0;
    if (max - min).abs() < f64::EPSILON {
        return (0.0, 0.0, l);
    }
    let d = max - min;
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let h = if (max - rf).abs() < f64::EPSILON {
        ((gf - bf) / d) + if gf < bf { 6.0 } else { 0.0 }
    } else if (max - gf).abs() < f64::EPSILON {
        ((bf - rf) / d) + 2.0
    } else {
        ((rf - gf) / d) + 4.0
    };
    (h * 60.0, s, l)
}

fn hsl_to_rgb(h: f64, s: f64, l: f64) -> (u8, u8, u8) {
    let h = ((h % 360.0) + 360.0) % 360.0;
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = l - c / 2.0;
    let (r1, g1, b1) = match h {
        h if h < 60.0 => (c, x, 0.0),
        h if h < 120.0 => (x, c, 0.0),
        h if h < 180.0 => (0.0, c, x),
        h if h < 240.0 => (0.0, x, c),
        h if h < 300.0 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    (
        ((r1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((g1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((b1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
    )
}

// ---------- Cron İfade Açıklayıcı (5 alan) ----------

pub fn run_cron_explain(expr: &str, next_count: usize) -> Result<String> {
    let fields: Vec<&str> = expr.split_whitespace().collect();
    if fields.len() != 5 {
        anyhow::bail!("Geçersiz cron ifadesi. 5 alan bekleniyor (ör. '*/15 9-17 * * 1-5').");
    }
    let minutes = parse_cron_field(fields[0], 0, 59)?;
    let hours = parse_cron_field(fields[1], 0, 23)?;
    let doms = parse_cron_field(fields[2], 1, 31)?;
    let months = parse_cron_field(fields[3], 1, 12)?;
    let dows = parse_cron_field(fields[4], 0, 6)?;

    let summary = format!(
        "Dakika: {} | Saat: {} | Gün: {} | Ay: {} | Haftanın Günü: {}",
        describe_field(fields[0], "her dakika"),
        describe_field(fields[1], "her saat"),
        describe_field(fields[2], "her gün"),
        describe_field(fields[3], "her ay"),
        describe_field(fields[4], "haftanın her günü")
    );

    let now = run_time_now().unix_seconds;
    let mut ts = (now / 60 + 1) * 60;
    let limit = next_count.clamp(1, 20);
    let mut upcoming = Vec::new();
    let max_scan = 525_600 * 2; // 2 yıl (dakika)

    for _ in 0..max_scan {
        let (month, day, dow, hour, min) = decompose_utc_cron(ts);
        if months.contains(&month)
            && doms.contains(&day)
            && dows.contains(&dow)
            && hours.contains(&hour)
            && minutes.contains(&min)
        {
            upcoming.push(format!("{} UTC", format_unix_utc(ts)));
            if upcoming.len() >= limit {
                break;
            }
        }
        ts += 60;
    }

    let mut out = format!("İfade: {}\nAçıklama: {}\n", expr.trim(), summary);
    if upcoming.is_empty() {
        out.push_str("\nÖnümüzdeki 2 yıl içinde eşleşen zaman bulunamadı.");
    } else {
        out.push_str(&format!("\nSonraki {} çalışma zamanı:\n", upcoming.len()));
        for u in upcoming {
            out.push_str(&format!("  - {}\n", u));
        }
    }
    Ok(out)
}

fn describe_field(field: &str, any_label: &str) -> String {
    if field == "*" {
        any_label.to_string()
    } else if let Some(step) = field.strip_prefix("*/") {
        format!("her {} birimde bir", step)
    } else {
        field.to_string()
    }
}

fn parse_cron_field(field: &str, min: u32, max: u32) -> Result<Vec<u32>> {
    let mut vals = Vec::new();
    for part in field.split(',') {
        let (range_part, step) = if let Some((r, s)) = part.split_once('/') {
            let step: u32 = s
                .parse()
                .map_err(|_| anyhow::anyhow!("Geçersiz cron adımı: {}", s))?;
            if step == 0 {
                anyhow::bail!("Cron adımı 0 olamaz.");
            }
            (r, step)
        } else {
            (part, 1)
        };

        let (start, end) = if range_part == "*" {
            (min, max)
        } else if let Some((a, b)) = range_part.split_once('-') {
            let a: u32 = a.parse()?;
            let b: u32 = b.parse()?;
            (a, b)
        } else {
            let single: u32 = range_part.parse()?;
            (single, single)
        };

        if start < min || end > max || start > end {
            anyhow::bail!(
                "Cron alanı aralık dışında: {} (izin verilen: {}-{})",
                part,
                min,
                max
            );
        }
        let mut v = start;
        while v <= end {
            vals.push(v);
            v += step;
        }
    }
    vals.sort_unstable();
    vals.dedup();
    Ok(vals)
}

fn decompose_utc_cron(secs: i64) -> (u32, u32, u32, u32, u32) {
    let days = secs.div_euclid(86_400);
    let day_secs = secs.rem_euclid(86_400);
    let hour = (day_secs / 3_600) as u32;
    let min = ((day_secs % 3_600) / 60) as u32;
    // 1970-01-01 Perşembe (4)
    let dow = (days + 4).rem_euclid(7) as u32;

    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (month, day, dow, hour, min)
}

// ---------- Veri Dönüştürücü (JSON / TOML / YAML / CSV) ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum DataFormat {
    Json,
    Toml,
    Yaml,
    Csv,
}

impl DataFormat {
    pub fn as_str(&self) -> &'static str {
        match self {
            DataFormat::Json => "JSON",
            DataFormat::Toml => "TOML",
            DataFormat::Yaml => "YAML",
            DataFormat::Csv => "CSV",
        }
    }
}

pub fn run_format_convert(input: &str, from: DataFormat, to: DataFormat) -> Result<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        anyhow::bail!("Lütfen dönüştürülecek veriyi girin.");
    }

    let value: Value =
        match from {
            DataFormat::Json => serde_json::from_str(trimmed)
                .map_err(|e| anyhow::anyhow!("Geçersiz JSON: {}", e))?,
            DataFormat::Toml => {
                let tv: toml::Value =
                    toml::from_str(trimmed).map_err(|e| anyhow::anyhow!("Geçersiz TOML: {}", e))?;
                serde_json::to_value(tv)?
            }
            DataFormat::Yaml => serde_yaml_ng::from_str(trimmed)
                .map_err(|e| anyhow::anyhow!("Geçersiz YAML: {}", e))?,
            DataFormat::Csv => csv_to_json_value(trimmed)?,
        };

    match to {
        DataFormat::Json => Ok(serde_json::to_string_pretty(&value)?),
        DataFormat::Toml => {
            let tv: toml::Value = serde_json::from_value(value)
                .map_err(|e| anyhow::anyhow!("TOML dönüştürme hatası: {}", e))?;
            toml::to_string_pretty(&tv)
                .map_err(|e| anyhow::anyhow!("TOML serileştirme hatası: {}", e))
        }
        DataFormat::Yaml => serde_yaml_ng::to_string(&value)
            .map_err(|e| anyhow::anyhow!("YAML serileştirme hatası: {}", e)),
        DataFormat::Csv => json_value_to_csv(&value),
    }
}

fn csv_to_json_value(input: &str) -> Result<Value> {
    let rows = parse_csv_rows(input);
    if rows.is_empty() {
        anyhow::bail!("CSV verisi boş.");
    }
    let headers = &rows[0];
    let mut items = Vec::new();
    for row in rows.iter().skip(1) {
        let mut obj = Map::new();
        for (idx, h) in headers.iter().enumerate() {
            let cell = row.get(idx).cloned().unwrap_or_default();
            obj.insert(h.clone(), Value::String(cell));
        }
        items.push(Value::Object(obj));
    }
    Ok(Value::Array(items))
}

fn parse_csv_rows(input: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut cell = String::new();
    let mut in_quotes = false;
    let mut chars = input.chars().peekable();

    while let Some(c) = chars.next() {
        match c {
            '"' if in_quotes => {
                if chars.peek() == Some(&'"') {
                    cell.push('"');
                    chars.next();
                } else {
                    in_quotes = false;
                }
            }
            '"' => in_quotes = true,
            ',' if !in_quotes => {
                row.push(cell.trim().to_string());
                cell.clear();
            }
            '\n' if !in_quotes => {
                row.push(cell.trim().to_string());
                cell.clear();
                if row.iter().any(|s| !s.is_empty()) {
                    rows.push(std::mem::take(&mut row));
                } else {
                    row.clear();
                }
            }
            '\r' if !in_quotes => {}
            other => cell.push(other),
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell.trim().to_string());
        if row.iter().any(|s| !s.is_empty()) {
            rows.push(row);
        }
    }
    rows
}

fn json_value_to_csv(value: &Value) -> Result<String> {
    let arr = value
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("CSV çıkışı için bir JSON nesne dizisi gereklidir."))?;
    if arr.is_empty() {
        return Ok(String::new());
    }
    let mut headers = Vec::new();
    for item in arr {
        if let Some(obj) = item.as_object() {
            for k in obj.keys() {
                if !headers.contains(k) {
                    headers.push(k.clone());
                }
            }
        }
    }
    if headers.is_empty() {
        anyhow::bail!("CSV çıkışı için nesne alanları bulunamadı.");
    }

    let mut lines = vec![headers
        .iter()
        .map(|h| escape_csv_cell(h))
        .collect::<Vec<_>>()
        .join(",")];
    for item in arr {
        let obj = item.as_object();
        let row: Vec<String> = headers
            .iter()
            .map(|h| {
                let raw = match obj.and_then(|o| o.get(h)) {
                    Some(Value::String(s)) => s.clone(),
                    Some(Value::Null) | None => String::new(),
                    Some(other) => other.to_string(),
                };
                escape_csv_cell(&raw)
            })
            .collect();
        lines.push(row.join(","));
    }
    Ok(lines.join("\n"))
}

fn escape_csv_cell(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

// ---------- QR Kod Üretici (Unicode terminal + vektör matris + opsiyonel SVG) ----------

#[derive(Debug, Clone)]
pub struct QrPreview {
    pub width: usize,
    pub modules: Vec<bool>,
    pub saved_path: Option<PathBuf>,
    pub ascii: String,
}

pub fn run_qr_detailed(content: &str, svg_output: Option<&str>) -> Result<QrPreview> {
    let text = content.trim();
    if text.is_empty() {
        anyhow::bail!("Lütfen QR kod için bir metin veya URL girin.");
    }
    let code =
        QrCode::new(text.as_bytes()).map_err(|e| anyhow::anyhow!("QR kod üretilemedi: {}", e))?;

    let width = code.width();
    let modules: Vec<bool> = code
        .to_colors()
        .into_iter()
        .map(|c| c == qrcode::Color::Dark)
        .collect();

    let ascii = code
        .render::<char>()
        .quiet_zone(true)
        .module_dimensions(2, 1)
        .dark_color('█')
        .light_color(' ')
        .build();

    let saved_path = if let Some(path_str) = svg_output.map(str::trim).filter(|s| !s.is_empty()) {
        let svg_data = code
            .render()
            .min_dimensions(320, 320)
            .dark_color(svg::Color("#000000"))
            .light_color(svg::Color("#ffffff"))
            .build();
        let out_path = Path::new(path_str);
        if let Some(parent) = out_path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        fs::write(out_path, svg_data)?;
        Some(resolve_absolute_path(out_path))
    } else {
        None
    };

    Ok(QrPreview {
        width,
        modules,
        saved_path,
        ascii,
    })
}

pub fn run_qr(content: &str, svg_output: Option<&str>) -> Result<String> {
    let preview = run_qr_detailed(content, svg_output)?;
    if let Some(path) = preview.saved_path {
        Ok(format!(
            "✓ QR SVG kaydedildi: {}\n\n{}",
            path.display(),
            preview.ascii
        ))
    } else {
        Ok(preview.ascii)
    }
}

// ---------- Lorem Ipsum / Sahte Veri Üretici ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum MockKind {
    Lorem,
    UsersJson,
    Emails,
    Ips,
}

impl MockKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            MockKind::Lorem => "Lorem Ipsum",
            MockKind::UsersJson => "Kullanıcı JSON",
            MockKind::Emails => "E-posta",
            MockKind::Ips => "IPv4",
        }
    }
}

pub fn run_mock(kind: MockKind, count: usize) -> Result<String> {
    let n = count.clamp(1, 50);
    const FIRST_NAMES: [&str; 12] = [
        "Ahmet", "Mehmet", "Ayşe", "Fatma", "Deniz", "Emre", "Elif", "Zeynep", "Can", "Selin",
        "Mert", "Ece",
    ];
    const LAST_NAMES: [&str; 10] = [
        "Yılmaz", "Kaya", "Demir", "Şahin", "Çelik", "Yıldız", "Aydın", "Öztürk", "Arslan", "Koç",
    ];
    const DOMAINS: [&str; 4] = ["ornek.com", "example.org", "test.local", "demo.dev"];
    const LOREM: &str = "Lorem ipsum dolor sit amet, consectetur adipiscing elit. Sed do eiusmod tempor incididunt ut labore et dolore magna aliqua. Ut enim ad minim veniam, quis nostrud exercitation ullamco laboris nisi ut aliquip ex ea commodo consequat.";

    match kind {
        MockKind::Lorem => Ok((0..n).map(|_| LOREM).collect::<Vec<_>>().join("\n\n")),
        MockKind::Emails => {
            let mut out = Vec::with_capacity(n);
            for _ in 0..n {
                let f = FIRST_NAMES[rand_index(FIRST_NAMES.len())?].to_lowercase();
                let l = LAST_NAMES[rand_index(LAST_NAMES.len())?].to_lowercase();
                let d = DOMAINS[rand_index(DOMAINS.len())?];
                let num = 10 + rand_index(90)?;
                out.push(format!(
                    "{}.{}{}@{}",
                    ascii_slug(&f),
                    ascii_slug(&l),
                    num,
                    d
                ));
            }
            Ok(out.join("\n"))
        }
        MockKind::Ips => {
            let mut out = Vec::with_capacity(n);
            for _ in 0..n {
                let mut b = [0u8; 4];
                getrandom::fill(&mut b)
                    .map_err(|e| anyhow::anyhow!("Rastgele veri üretilemedi: {}", e))?;
                let first = if b[0] == 0 { 1 } else { b[0] };
                out.push(format!("{}.{}.{}.{}", first, b[1], b[2], b[3]));
            }
            Ok(out.join("\n"))
        }
        MockKind::UsersJson => {
            let mut users = Vec::with_capacity(n);
            for i in 1..=n {
                let fname = FIRST_NAMES[rand_index(FIRST_NAMES.len())?];
                let lname = LAST_NAMES[rand_index(LAST_NAMES.len())?];
                let d = DOMAINS[rand_index(DOMAINS.len())?];
                let email = format!(
                    "{}.{}@{}",
                    ascii_slug(&fname.to_lowercase()),
                    ascii_slug(&lname.to_lowercase()),
                    d
                );
                let mut obj = Map::new();
                obj.insert("id".to_string(), Value::Number(i.into()));
                obj.insert(
                    "ad".to_string(),
                    Value::String(format!("{} {}", fname, lname)),
                );
                obj.insert("email".to_string(), Value::String(email));
                obj.insert("aktif".to_string(), Value::Bool(rand_index(2)? == 1));
                users.push(Value::Object(obj));
            }
            Ok(serde_json::to_string_pretty(&Value::Array(users))?)
        }
    }
}

fn rand_index(len: usize) -> Result<usize> {
    let mut b = [0u8; 4];
    getrandom::fill(&mut b).map_err(|e| anyhow::anyhow!("Rastgele veri üretilemedi: {}", e))?;
    Ok((u32::from_le_bytes(b) as usize) % len)
}

fn ascii_slug(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'ş' => 's',
            'ğ' => 'g',
            'ü' => 'u',
            'ö' => 'o',
            'ı' => 'i',
            'ç' => 'c',
            other => other,
        })
        .collect()
}
