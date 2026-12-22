use anyhow::Result;
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::tools::devtools::{base64_decode, format_unix_utc};

// ---------- 1. URL Ayrıştırıcı ----------

pub fn run_url_parse(raw: &str) -> Result<String> {
    let parsed = reqwest::Url::parse(raw.trim())
        .map_err(|e| anyhow::anyhow!("Geçersiz URL: {}", e))?;

    let mut lines = vec![
        format!("Tam URL  : {}", parsed.as_str()),
        format!("Scheme   : {}", parsed.scheme()),
        format!("Host     : {}", parsed.host_str().unwrap_or("-")),
        format!(
            "Port     : {}",
            parsed
                .port()
                .map(|p| p.to_string())
                .unwrap_or_else(|| "(varsayılan)".to_string())
        ),
        format!("Path     : {}", parsed.path()),
        format!("Fragment : {}", parsed.fragment().unwrap_or("-")),
    ];

    if !parsed.username().is_empty() {
        lines.push(format!("Kullanıcı: {}", parsed.username()));
    }

    let pairs: Vec<(String, String)> = parsed
        .query_pairs()
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    if pairs.is_empty() {
        lines.push("\nQuery Parametreleri: (yok)".to_string());
    } else {
        lines.push(format!("\nQuery Parametreleri ({}):", pairs.len()));
        for (k, v) in pairs {
            lines.push(format!("  {} = {}", k, v));
        }
    }
    Ok(lines.join("\n"))
}

// ---------- 2. Yerel X.509 Sertifika İnceleyici (PEM / DER) ----------

pub fn run_cert_inspect(path: &str) -> Result<String> {
    let raw = fs::read(path)
        .map_err(|e| anyhow::anyhow!("Sertifika dosyası okunamadı ({}): {}", path, e))?;
    let der = extract_cert_der(&raw)?;
    inspect_cert_der(path, &der)
}

fn extract_cert_der(raw: &[u8]) -> Result<Vec<u8>> {
    if let Ok(text) = std::str::from_utf8(raw) {
        if let Some(start) = text.find("-----BEGIN CERTIFICATE-----") {
            let after_start = &text[start + "-----BEGIN CERTIFICATE-----".len()..];
            let end = after_start
                .find("-----END CERTIFICATE-----")
                .ok_or_else(|| anyhow::anyhow!("PEM sertifika bitiş etiketi bulunamadı."))?;
            let b64 = &after_start[..end];
            return base64_decode(b64);
        }
    }
    Ok(raw.to_vec())
}

fn inspect_cert_der(source: &str, der: &[u8]) -> Result<String> {
    let (_, cert) = x509_parser::parse_x509_certificate(der)
        .map_err(|e| anyhow::anyhow!("X.509 sertifika ayrıştırılamadı: {}", e))?;

    let not_before_ts = cert.validity().not_before.timestamp();
    let not_after_ts = cert.validity().not_after.timestamp();
    let now_ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    let days_remaining = (not_after_ts - now_ts) / 86_400;

    let status = if days_remaining < 0 {
        format!("SÜRESİ DOLMUŞ ({} gün önce)", -days_remaining)
    } else {
        format!("Geçerli ({} gün kaldı)", days_remaining)
    };

    let mut lines = vec![
        format!("Dosya      : {}", source),
        format!("Durum      : {}", status),
        format!("Subject    : {}", cert.subject()),
        format!("Issuer     : {}", cert.issuer()),
        format!("Başlangıç  : {} UTC", format_unix_utc(not_before_ts)),
        format!("Bitiş      : {} UTC", format_unix_utc(not_after_ts)),
        format!("Seri No    : {}", cert.raw_serial_as_string()),
        format!("İmza Alg.  : {}", cert.signature_algorithm.algorithm),
    ];

    if let Ok(Some(san)) = cert.subject_alternative_name() {
        let names: Vec<String> = san
            .value
            .general_names
            .iter()
            .map(|n| format!("{}", n))
            .collect();
        if !names.is_empty() {
            lines.push(format!("SAN        : {}", names.join(", ")));
        }
    }

    Ok(lines.join("\n"))
}

// ---------- 3. Birim Dönüştürücü ----------

pub fn run_unit_convert(value: f64, from: &str, to: &str) -> Result<String> {
    let f = from.trim();
    let t = to.trim();
    if f.is_empty() || t.is_empty() {
        anyhow::bail!("Kaynak ve hedef birimi belirtin (ör. mb -> gb, c -> f, s -> ms).");
    }

    if let (Some(fb), Some(tb)) = (data_unit_factor(f), data_unit_factor(t)) {
        let bytes = value * fb;
        let out = bytes / tb;
        return Ok(format!("{} {} = {} {}", value, f, trim_zeros(out), t));
    }
    if let (Some(fs), Some(ts)) = (time_unit_factor(f), time_unit_factor(t)) {
        let secs = value * fs;
        let out = secs / ts;
        return Ok(format!("{} {} = {} {}", value, f, trim_zeros(out), t));
    }
    if let (Some(fm), Some(tm)) = (length_unit_factor(f), length_unit_factor(t)) {
        let meters = value * fm;
        let out = meters / tm;
        return Ok(format!("{} {} = {} {}", value, f, trim_zeros(out), t));
    }
    if let Some(temp) = convert_temp(value, f, t) {
        return Ok(format!(
            "{} {} = {} {}",
            value,
            f.to_uppercase(),
            trim_zeros(temp),
            t.to_uppercase()
        ));
    }

    anyhow::bail!(
        "Desteklenmeyen veya uyumsuz birimler: {} -> {}\nVeri: B, KB, KiB, MB, MiB, GB, GiB, TB, TiB\nSüre: ms, s, m, h, d\nUzunluk: mm, cm, m, km, in, ft, mi\nSıcaklık: C, F, K",
        f,
        t
    )
}

fn trim_zeros(val: f64) -> String {
    let s = format!("{:.6}", val);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() {
        "0".to_string()
    } else {
        s.to_string()
    }
}

fn data_unit_factor(u: &str) -> Option<f64> {
    match u {
        "B" | "b" => Some(1.0),
        "KB" | "kb" => Some(1_000.0),
        "KiB" | "kib" => Some(1_024.0),
        "MB" | "mb" => Some(1_000_000.0),
        "MiB" | "mib" => Some(1_024.0 * 1_024.0),
        "GB" | "gb" => Some(1_000_000_000.0),
        "GiB" | "gib" => Some(1_024.0_f64.powi(3)),
        "TB" | "tb" => Some(1_000_000_000_000.0),
        "TiB" | "tib" => Some(1_024.0_f64.powi(4)),
        _ => None,
    }
}

fn time_unit_factor(u: &str) -> Option<f64> {
    match u.to_ascii_lowercase().as_str() {
        "ms" => Some(0.001),
        "s" | "sn" | "sec" => Some(1.0),
        "m" | "dk" | "min" => Some(60.0),
        "h" | "sa" | "hr" => Some(3_600.0),
        "d" | "gun" | "day" => Some(86_400.0),
        _ => None,
    }
}

fn length_unit_factor(u: &str) -> Option<f64> {
    match u.to_ascii_lowercase().as_str() {
        "mm" => Some(0.001),
        "cm" => Some(0.01),
        "m" => Some(1.0),
        "km" => Some(1_000.0),
        "in" => Some(0.0254),
        "ft" => Some(0.3048),
        "mi" => Some(1_609.344),
        _ => None,
    }
}

fn convert_temp(v: f64, from: &str, to: &str) -> Option<f64> {
    let f = from.to_ascii_lowercase();
    let t = to.to_ascii_lowercase();
    let celsius = match f.as_str() {
        "c" => v,
        "f" => (v - 32.0) * 5.0 / 9.0,
        "k" => v - 273.15,
        _ => return None,
    };
    match t.as_str() {
        "c" => Some(celsius),
        "f" => Some(celsius * 9.0 / 5.0 + 32.0),
        "k" => Some(celsius + 273.15),
        _ => None,
    }
}

// ---------- 4. .gitignore Şablon Üretici ----------

pub fn available_gitignore_templates() -> &'static [&'static str] {
    &[
        "rust",
        "node",
        "python",
        "go",
        "csharp",
        "windows",
        "macos",
        "linux",
        "vscode",
        "jetbrains",
    ]
}

pub fn run_gitignore(templates_csv: &str) -> Result<String> {
    let names: Vec<String> = templates_csv
        .split([',', ' '])
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .collect();
    if names.is_empty() {
        anyhow::bail!(
            "En az bir şablon adı girin. Mevcut: {}",
            available_gitignore_templates().join(", ")
        );
    }

    let mut sections = Vec::new();
    for name in names {
        let body = match name.as_str() {
            "rust" => "/target/\n**/*.rs.bk\n*.pdb\n",
            "node" => "node_modules/\ndist/\n.next/\n.env\n.env.local\n*.log\n",
            "python" => "__pycache__/\n*.py[cod]\n.venv/\nvenv/\n.pytest_cache/\ndist/\nbuild/\n",
            "go" => "bin/\n*.exe\n*.test\n*.out\nvendor/\n",
            "csharp" => "bin/\nobj/\n*.user\n*.suo\n.vs/\n",
            "windows" => "Thumbs.db\nDesktop.ini\n$RECYCLE.BIN/\n*.lnk\n",
            "macos" => ".DS_Store\n.AppleDouble\n._*\n",
            "linux" => "*~\n.directory\n.Trash-*\n",
            "vscode" => ".vscode/*\n!.vscode/settings.json\n!.vscode/tasks.json\n!.vscode/launch.json\n!.vscode/extensions.json\n",
            "jetbrains" => ".idea/\n*.iml\n",
            other => anyhow::bail!(
                "Bilinmeyen şablon: '{}'. Mevcut: {}",
                other,
                available_gitignore_templates().join(", ")
            ),
        };
        sections.push(format!("# === {} ===\n{}", name, body));
    }

    Ok(sections.join("\n"))
}
