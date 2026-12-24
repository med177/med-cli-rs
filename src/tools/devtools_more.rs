use anyhow::Result;
use clap::ValueEnum;
use serde_json::Value;
use std::collections::BTreeSet;
use std::fs;

use crate::tools::devtools::{base64_encode, base64url_decode};
use crate::tools::network_more::{constant_time_eq, hmac_sha256};

// ---------- 1. JSON Sorgu / Filtre (jq benzeri path) ----------

/// JSON üzerinde nokta/indeks/joker yol sorgusu yapar (ör. `users[0].email`, `items.*.id`, `items.length`).
pub fn run_jq(json_input: &str, query: &str) -> Result<String> {
    let root: Value = serde_json::from_str(json_input.trim())
        .map_err(|e| anyhow::anyhow!("Geçersiz JSON: {}", e))?;
    let q = query.trim().trim_start_matches('.').trim();
    if q.is_empty() {
        return Ok(serde_json::to_string_pretty(&root)?);
    }

    let tokens = parse_jq_tokens(q)?;
    let mut current = vec![root];

    for tok in tokens {
        let mut next = Vec::new();
        for val in current {
            match &tok {
                JqToken::Key(k) => match val {
                    Value::Object(map) => {
                        if let Some(v) = map.get(k) {
                            next.push(v.clone());
                        }
                    }
                    Value::Array(arr) if k == "length" => {
                        next.push(Value::Number(arr.len().into()));
                    }
                    Value::String(s) if k == "length" => {
                        next.push(Value::Number(s.chars().count().into()));
                    }
                    _ => {}
                },
                JqToken::Index(i) => {
                    if let Value::Array(arr) = val {
                        if let Some(v) = arr.get(*i) {
                            next.push(v.clone());
                        }
                    }
                }
                JqToken::Wildcard => match val {
                    Value::Array(arr) => next.extend(arr),
                    Value::Object(map) => next.extend(map.into_values()),
                    _ => {}
                },
            }
        }
        current = next;
    }

    if current.is_empty() {
        anyhow::bail!("Sorgu eşleşen sonuç döndürmedi: {}", query);
    }
    if current.len() == 1 {
        Ok(serde_json::to_string_pretty(&current[0])?)
    } else {
        Ok(serde_json::to_string_pretty(&Value::Array(current))?)
    }
}

enum JqToken {
    Key(String),
    Index(usize),
    Wildcard,
}

fn parse_jq_tokens(query: &str) -> Result<Vec<JqToken>> {
    let mut tokens = Vec::new();
    let mut buf = String::new();
    let mut chars = query.chars().peekable();

    while let Some(c) = chars.next() {
        match c {
            '.' => {
                if !buf.is_empty() {
                    let s = std::mem::take(&mut buf);
                    if s == "*" {
                        tokens.push(JqToken::Wildcard);
                    } else {
                        tokens.push(JqToken::Key(s));
                    }
                }
            }
            '[' => {
                if !buf.is_empty() {
                    let s = std::mem::take(&mut buf);
                    if s == "*" {
                        tokens.push(JqToken::Wildcard);
                    } else {
                        tokens.push(JqToken::Key(s));
                    }
                }
                let mut idx_buf = String::new();
                for inner in chars.by_ref() {
                    if inner == ']' {
                        break;
                    }
                    idx_buf.push(inner);
                }
                let idx_s = idx_buf.trim();
                if idx_s == "*" || idx_s.is_empty() {
                    tokens.push(JqToken::Wildcard);
                } else {
                    let idx: usize = idx_s
                        .parse()
                        .map_err(|_| anyhow::anyhow!("Geçersiz dizi indeksi: [{}]", idx_s))?;
                    tokens.push(JqToken::Index(idx));
                }
            }
            _ => buf.push(c),
        }
    }
    if !buf.is_empty() {
        if buf == "*" {
            tokens.push(JqToken::Wildcard);
        } else {
            tokens.push(JqToken::Key(buf));
        }
    }
    Ok(tokens)
}

// ---------- 2. SQL Formatlayıcı ----------

pub fn run_sql_format(sql: &str, minify: bool) -> String {
    let normalized = sql.split_whitespace().collect::<Vec<_>>().join(" ");
    if minify {
        return normalized;
    }

    const UPPER_KEYWORDS: [&str; 32] = [
        "SELECT", "FROM", "WHERE", "AND", "OR", "INSERT", "INTO", "VALUES", "UPDATE", "SET",
        "DELETE", "JOIN", "INNER", "LEFT", "RIGHT", "FULL", "OUTER", "CROSS", "ON", "GROUP", "BY",
        "ORDER", "HAVING", "LIMIT", "OFFSET", "UNION", "ALL", "AS", "DISTINCT", "CREATE", "TABLE",
        "DROP",
    ];
    const NEWLINE_CLAUSES: [&str; 14] = [
        "SELECT",
        "FROM",
        "WHERE",
        "GROUP BY",
        "ORDER BY",
        "HAVING",
        "LIMIT",
        "OFFSET",
        "INNER JOIN",
        "LEFT JOIN",
        "RIGHT JOIN",
        "FULL JOIN",
        "UNION ALL",
        "UNION",
    ];

    // String literalleri koruyarak anahtar kelimeleri büyüt
    let mut result = String::new();
    let mut token = String::new();
    let mut in_single = false;
    let mut in_double = false;

    let flush_word = |tok: &mut String, out: &mut String| {
        if tok.is_empty() {
            return;
        }
        let upper = tok.to_ascii_uppercase();
        if UPPER_KEYWORDS.contains(&upper.as_str()) {
            out.push_str(&upper);
        } else {
            out.push_str(tok);
        }
        tok.clear();
    };

    for ch in normalized.chars() {
        if ch == '\'' && !in_double {
            flush_word(&mut token, &mut result);
            in_single = !in_single;
            result.push(ch);
        } else if ch == '"' && !in_single {
            flush_word(&mut token, &mut result);
            in_double = !in_double;
            result.push(ch);
        } else if in_single || in_double {
            result.push(ch);
        } else if ch.is_ascii_alphanumeric() || ch == '_' {
            token.push(ch);
        } else {
            flush_word(&mut token, &mut result);
            result.push(ch);
        }
    }
    flush_word(&mut token, &mut result);

    let mut formatted = result;
    for clause in NEWLINE_CLAUSES {
        let needle = format!(" {}", clause);
        let replacement = format!("\n{}", clause);
        formatted = formatted.replace(&needle, &replacement);
    }
    formatted = formatted
        .replace(" AND ", "\n  AND ")
        .replace(" OR ", "\n  OR ")
        .replace(", ", ",\n  ");
    formatted.trim().to_string()
}

// ---------- 3. cURL → zez / HTTP Taslak Çevirici ----------

pub fn run_curl_parse(cmd: &str) -> Result<String> {
    let args = tokenize_shell_like(cmd);
    if args.is_empty() {
        anyhow::bail!("Lütfen bir curl komutu girin.");
    }

    let mut method: Option<String> = None;
    let mut url: Option<String> = None;
    let mut headers = Vec::new();
    let mut data: Option<String> = None;

    let mut i = if args[0].eq_ignore_ascii_case("curl") {
        1
    } else {
        0
    };
    while i < args.len() {
        match args[i].as_str() {
            "-X" | "--request" => {
                if let Some(m) = args.get(i + 1) {
                    method = Some(m.to_ascii_uppercase());
                    i += 2;
                    continue;
                }
            }
            "-H" | "--header" => {
                if let Some(h) = args.get(i + 1) {
                    headers.push(h.clone());
                    i += 2;
                    continue;
                }
            }
            "-d" | "--data" | "--data-raw" | "--data-binary" => {
                if let Some(d) = args.get(i + 1) {
                    data = Some(d.clone());
                    i += 2;
                    continue;
                }
            }
            "--url" => {
                if let Some(u) = args.get(i + 1) {
                    url = Some(u.clone());
                    i += 2;
                    continue;
                }
            }
            s if s.starts_with("http://") || s.starts_with("https://") => {
                url = Some(s.to_string());
            }
            _ => {}
        }
        i += 1;
    }

    let url = url.ok_or_else(|| anyhow::anyhow!("cURL komutunda URL bulunamadı."))?;
    let final_method = method.unwrap_or_else(|| {
        if data.is_some() {
            "POST".to_string()
        } else {
            "GET".to_string()
        }
    });

    let mut cli_cmd = format!(
        "zez request --method {} --url \"{}\"",
        final_method.to_ascii_lowercase(),
        url
    );
    for h in &headers {
        cli_cmd.push_str(&format!(" -H \"{}\"", h.replace('"', "\\\"")));
    }
    if let Some(d) = &data {
        cli_cmd.push_str(&format!(" --body '{}'", d));
    }

    let mut http_raw = format!("{} {}\n", final_method, url);
    for h in &headers {
        http_raw.push_str(&format!("{}\n", h));
    }
    if let Some(d) = &data {
        http_raw.push_str(&format!("\n{}", d));
    }

    Ok(format!(
        "zez komutu:\n{}\n\nHTTP Özeti:\n{}",
        cli_cmd, http_raw
    ))
}

fn tokenize_shell_like(input: &str) -> Vec<String> {
    let cleaned = input.replace("\\\r\n", " ").replace("\\\n", " ");
    let mut tokens = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut chars = cleaned.chars().peekable();

    while let Some(c) = chars.next() {
        match quote {
            Some(q) if c == q => quote = None,
            Some('\\') if quote == Some('"') => {
                if let Some(next) = chars.next() {
                    cur.push(next);
                }
            }
            Some(_) => cur.push(c),
            None => match c {
                '\'' | '"' => quote = Some(c),
                '\\' => {
                    if let Some(next) = chars.next() {
                        cur.push(next);
                    }
                }
                ch if ch.is_whitespace() => {
                    if !cur.is_empty() {
                        tokens.push(std::mem::take(&mut cur));
                    }
                }
                other => cur.push(other),
            },
        }
    }
    if !cur.is_empty() {
        tokens.push(cur);
    }
    tokens
}

// ---------- 4. Escape / Unescape (JSON / HTML / Unicode) ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum EscapeKind {
    Json,
    Html,
    Unicode,
}

impl EscapeKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            EscapeKind::Json => "JSON",
            EscapeKind::Html => "HTML",
            EscapeKind::Unicode => "Unicode",
        }
    }
}

pub fn run_escape(input: &str, kind: EscapeKind, unescape: bool) -> Result<String> {
    match (kind, unescape) {
        (EscapeKind::Json, false) => {
            let quoted = serde_json::to_string(input)?;
            Ok(quoted
                .strip_prefix('"')
                .and_then(|s| s.strip_suffix('"'))
                .unwrap_or(&quoted)
                .to_string())
        }
        (EscapeKind::Json, true) => {
            let wrapped = format!("\"{}\"", input);
            let s: String = serde_json::from_str(&wrapped)
                .map_err(|e| anyhow::anyhow!("JSON unescape hatası: {}", e))?;
            Ok(s)
        }
        (EscapeKind::Html, false) => Ok(input
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
            .replace('\'', "&#39;")),
        (EscapeKind::Html, true) => Ok(input
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .replace("&#39;", "'")
            .replace("&apos;", "'")
            .replace("&amp;", "&")),
        (EscapeKind::Unicode, false) => {
            let mut out = String::new();
            for ch in input.chars() {
                if ch.is_ascii() {
                    out.push(ch);
                } else {
                    for unit in ch.encode_utf16(&mut [0u16; 2]) {
                        use std::fmt::Write;
                        let _ = write!(&mut out, "\\u{:04x}", unit);
                    }
                }
            }
            Ok(out)
        }
        (EscapeKind::Unicode, true) => unescape_unicode(input),
    }
}

fn unescape_unicode(input: &str) -> Result<String> {
    let mut out = String::new();
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' && chars.peek() == Some(&'u') {
            chars.next();
            let mut hex = String::with_capacity(4);
            for _ in 0..4 {
                if let Some(h) = chars.next() {
                    hex.push(h);
                }
            }
            let code = u32::from_str_radix(&hex, 16)
                .map_err(|_| anyhow::anyhow!("Geçersiz Unicode kaçışı: \\u{}", hex))?;
            if let Some(ch) = char::from_u32(code) {
                out.push(ch);
            } else {
                out.push_str(&format!("\\u{}", hex));
            }
        } else {
            out.push(c);
        }
    }
    Ok(out)
}

// ---------- 5. Metin İstatistikleri & Dönüştürücü ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum TextAction {
    Stats,
    Sort,
    Uniq,
    Reverse,
    Trim,
    Upper,
    Lower,
    Snake,
    Camel,
    Kebab,
    Pascal,
}

impl TextAction {
    pub fn as_str(&self) -> &'static str {
        match self {
            TextAction::Stats => "İstatistik",
            TextAction::Sort => "Sırala",
            TextAction::Uniq => "Tekrarsız",
            TextAction::Reverse => "Ters Çevir",
            TextAction::Trim => "Trim",
            TextAction::Upper => "BÜYÜK",
            TextAction::Lower => "küçük",
            TextAction::Snake => "snake_case",
            TextAction::Camel => "camelCase",
            TextAction::Kebab => "kebab-case",
            TextAction::Pascal => "PascalCase",
        }
    }
}

pub fn run_text_tool(input: &str, action: TextAction) -> String {
    match action {
        TextAction::Stats => {
            let lines = input.lines().count();
            let words = input.split_whitespace().count();
            let chars = input.chars().count();
            let bytes = input.len();
            format!(
                "Satır    : {}\nKelime   : {}\nKarakter : {}\nByte     : {}",
                lines, words, chars, bytes
            )
        }
        TextAction::Sort => {
            let mut lines: Vec<&str> = input.lines().collect();
            lines.sort_unstable();
            lines.join("\n")
        }
        TextAction::Uniq => {
            let mut seen = BTreeSet::new();
            let mut out = Vec::new();
            for line in input.lines() {
                if seen.insert(line) {
                    out.push(line);
                }
            }
            out.join("\n")
        }
        TextAction::Reverse => {
            let mut lines: Vec<&str> = input.lines().collect();
            lines.reverse();
            lines.join("\n")
        }
        TextAction::Trim => input.lines().map(str::trim).collect::<Vec<_>>().join("\n"),
        TextAction::Upper => input.to_uppercase(),
        TextAction::Lower => input.to_lowercase(),
        TextAction::Snake => split_words_for_case(input)
            .into_iter()
            .map(|w| w.to_lowercase())
            .collect::<Vec<_>>()
            .join("_"),
        TextAction::Kebab => split_words_for_case(input)
            .into_iter()
            .map(|w| w.to_lowercase())
            .collect::<Vec<_>>()
            .join("-"),
        TextAction::Pascal => split_words_for_case(input)
            .into_iter()
            .map(|w| capitalize_word(&w))
            .collect::<Vec<_>>()
            .join(""),
        TextAction::Camel => {
            let words = split_words_for_case(input);
            words
                .into_iter()
                .enumerate()
                .map(|(i, w)| {
                    if i == 0 {
                        w.to_lowercase()
                    } else {
                        capitalize_word(&w)
                    }
                })
                .collect::<Vec<_>>()
                .join("")
        }
    }
}

fn split_words_for_case(input: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut cur = String::new();
    let mut prev_lower = false;

    for ch in input.chars() {
        if !ch.is_alphanumeric() {
            if !cur.is_empty() {
                words.push(std::mem::take(&mut cur));
            }
            prev_lower = false;
        } else if ch.is_uppercase() && prev_lower && !cur.is_empty() {
            words.push(std::mem::take(&mut cur));
            cur.push(ch);
            prev_lower = false;
        } else {
            prev_lower = ch.is_lowercase();
            cur.push(ch);
        }
    }
    if !cur.is_empty() {
        words.push(cur);
    }
    words
}

fn capitalize_word(w: &str) -> String {
    let mut chars = w.chars();
    match chars.next() {
        None => String::new(),
        Some(first) => first.to_uppercase().to_string() + &chars.as_str().to_lowercase(),
    }
}

// ---------- 6. Markdown → HTML Çevirici (saf Rust) ----------

pub fn run_markdown_to_html(md: &str) -> String {
    let mut html = Vec::new();
    let mut in_code_block = false;
    let mut in_list = false;

    for line in md.lines() {
        let trimmed = line.trim_end();
        if trimmed.starts_with("```") {
            if in_list {
                html.push("</ul>".to_string());
                in_list = false;
            }
            if in_code_block {
                html.push("</code></pre>".to_string());
                in_code_block = false;
            } else {
                html.push("<pre><code>".to_string());
                in_code_block = true;
            }
            continue;
        }
        if in_code_block {
            html.push(escape_html_basic(line));
            continue;
        }

        if let Some(rest) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
        {
            if !in_list {
                html.push("<ul>".to_string());
                in_list = true;
            }
            html.push(format!("  <li>{}</li>", format_inline_md(rest)));
            continue;
        } else if in_list {
            html.push("</ul>".to_string());
            in_list = false;
        }

        if trimmed.is_empty() {
            continue;
        } else if let Some(h) = trimmed.strip_prefix("### ") {
            html.push(format!("<h3>{}</h3>", format_inline_md(h)));
        } else if let Some(h) = trimmed.strip_prefix("## ") {
            html.push(format!("<h2>{}</h2>", format_inline_md(h)));
        } else if let Some(h) = trimmed.strip_prefix("# ") {
            html.push(format!("<h1>{}</h1>", format_inline_md(h)));
        } else if let Some(q) = trimmed.strip_prefix("> ") {
            html.push(format!("<blockquote>{}</blockquote>", format_inline_md(q)));
        } else {
            html.push(format!("<p>{}</p>", format_inline_md(trimmed)));
        }
    }

    if in_list {
        html.push("</ul>".to_string());
    }
    if in_code_block {
        html.push("</code></pre>".to_string());
    }
    html.join("\n")
}

fn escape_html_basic(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn format_inline_md(text: &str) -> String {
    let mut s = escape_html_basic(text);
    // Inline code `...`
    s = replace_delimited(&s, "`", "<code>", "</code>");
    // Bold **...**
    s = replace_delimited(&s, "**", "<strong>", "</strong>");
    // Italic *...*
    s = replace_delimited(&s, "*", "<em>", "</em>");
    s
}

fn replace_delimited(input: &str, delim: &str, open: &str, close: &str) -> String {
    let mut out = String::new();
    let mut rest = input;
    let mut inside = false;
    while let Some(pos) = rest.find(delim) {
        out.push_str(&rest[..pos]);
        out.push_str(if inside { close } else { open });
        inside = !inside;
        rest = &rest[pos + delim.len()..];
    }
    out.push_str(rest);
    out
}

// ---------- 7. JWT HS256 İmzala & Doğrula ----------

pub fn run_jwt_sign(payload_json: &str, secret: &str) -> Result<String> {
    let payload_val: Value = serde_json::from_str(payload_json.trim())
        .map_err(|e| anyhow::anyhow!("Geçersiz payload JSON: {}", e))?;
    if secret.is_empty() {
        anyhow::bail!("Lütfen gizli anahtar (secret) girin.");
    }
    let header_b64 = base64_encode(br#"{"alg":"HS256","typ":"JWT"}"#, true);
    let payload_compact = serde_json::to_string(&payload_val)?;
    let payload_b64 = base64_encode(payload_compact.as_bytes(), true);
    let signing_input = format!("{}.{}", header_b64, payload_b64);
    let sig = hmac_sha256(secret.as_bytes(), signing_input.as_bytes());
    let sig_b64 = base64_encode(&sig, true);
    Ok(format!("{}.{}", signing_input, sig_b64))
}

pub fn run_jwt_verify(token: &str, secret: &str) -> Result<bool> {
    let clean = token
        .trim()
        .strip_prefix("Bearer ")
        .or_else(|| token.trim().strip_prefix("bearer "))
        .unwrap_or_else(|| token.trim());
    let parts: Vec<&str> = clean.split('.').collect();
    if parts.len() != 3 {
        anyhow::bail!("Geçersiz JWT biçimi.");
    }
    let signing_input = format!("{}.{}", parts[0], parts[1]);
    let expected = hmac_sha256(secret.as_bytes(), signing_input.as_bytes());
    let actual = base64url_decode(parts[2])?;
    Ok(constant_time_eq(&expected, &actual))
}

// ---------- 8. Chmod / Unix İzin Hesaplayıcı ----------

pub fn run_chmod(input: &str) -> Result<String> {
    let s = input.trim();
    let (owner, group, other) = if s.len() == 3 && s.chars().all(|c| ('0'..='7').contains(&c)) {
        let bytes = s.as_bytes();
        (bytes[0] - b'0', bytes[1] - b'0', bytes[2] - b'0')
    } else if s.len() == 9 {
        let b = s.as_bytes();
        (
            parse_rwx(&b[0..3])?,
            parse_rwx(&b[3..6])?,
            parse_rwx(&b[6..9])?,
        )
    } else if s.len() == 10 && matches!(s.as_bytes()[0], b'-' | b'd' | b'l') {
        let b = s.as_bytes();
        (
            parse_rwx(&b[1..4])?,
            parse_rwx(&b[4..7])?,
            parse_rwx(&b[7..10])?,
        )
    } else {
        anyhow::bail!("Geçersiz izin biçimi. Ör. '755' veya 'rwxr-xr-x' girin.");
    };

    let format_triad = |v: u8| -> String {
        format!(
            "{}{}{}",
            if v & 4 != 0 { 'r' } else { '-' },
            if v & 2 != 0 { 'w' } else { '-' },
            if v & 1 != 0 { 'x' } else { '-' }
        )
    };
    let describe_triad = |v: u8| -> String {
        let mut perms = Vec::new();
        if v & 4 != 0 {
            perms.push("okuma");
        }
        if v & 2 != 0 {
            perms.push("yazma");
        }
        if v & 1 != 0 {
            perms.push("çalıştırma");
        }
        if perms.is_empty() {
            "yok".to_string()
        } else {
            perms.join(", ")
        }
    };

    Ok(format!(
        "Sayısal   : {}{}{}\nSembolik  : {}{}{}\nSahip     : {}\nGrup      : {}\nDiğerleri : {}",
        owner,
        group,
        other,
        format_triad(owner),
        format_triad(group),
        format_triad(other),
        describe_triad(owner),
        describe_triad(group),
        describe_triad(other),
    ))
}

fn parse_rwx(triad: &[u8]) -> Result<u8> {
    let mut v = 0u8;
    v |= match triad[0] {
        b'r' => 4,
        b'-' => 0,
        _ => anyhow::bail!("Geçersiz okuma biti."),
    };
    v |= match triad[1] {
        b'w' => 2,
        b'-' => 0,
        _ => anyhow::bail!("Geçersiz yazma biti."),
    };
    v |= match triad[2] {
        b'x' => 1,
        b'-' => 0,
        _ => anyhow::bail!("Geçersiz çalıştırma biti."),
    };
    Ok(v)
}

// ---------- 9. SemVer Karşılaştırıcı ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct SemVer {
    major: u64,
    minor: u64,
    patch: u64,
}

fn parse_semver(raw: &str) -> Result<SemVer> {
    let s = raw.trim().trim_start_matches(['v', 'V']);
    let core = s.split(['-', '+']).next().unwrap_or(s);
    let parts: Vec<&str> = core.split('.').collect();
    if parts.is_empty() || parts.len() > 3 {
        anyhow::bail!("Geçersiz SemVer: {}", raw);
    }
    let major: u64 = parts[0].parse()?;
    let minor: u64 = parts.get(1).copied().unwrap_or("0").parse()?;
    let patch: u64 = parts.get(2).copied().unwrap_or("0").parse()?;
    Ok(SemVer {
        major,
        minor,
        patch,
    })
}

pub fn run_semver_compare(version: &str, other_or_range: &str) -> Result<String> {
    let v = parse_semver(version)?;
    let spec = other_or_range.trim();

    let (is_range, matches) = if let Some(rest) = spec.strip_prefix('^') {
        let base = parse_semver(rest)?;
        let ok = if base.major > 0 {
            v >= base && v.major == base.major
        } else if base.minor > 0 {
            v >= base && v.major == 0 && v.minor == base.minor
        } else {
            v == base
        };
        (true, ok)
    } else if let Some(rest) = spec.strip_prefix('~') {
        let base = parse_semver(rest)?;
        (
            true,
            v >= base && v.major == base.major && v.minor == base.minor,
        )
    } else if let Some(rest) = spec.strip_prefix(">=") {
        (true, v >= parse_semver(rest)?)
    } else if let Some(rest) = spec.strip_prefix("<=") {
        (true, v <= parse_semver(rest)?)
    } else if let Some(rest) = spec.strip_prefix('>') {
        (true, v > parse_semver(rest)?)
    } else if let Some(rest) = spec.strip_prefix('<') {
        (true, v < parse_semver(rest)?)
    } else if spec == "*" {
        (true, true)
    } else {
        (false, false)
    };

    if is_range {
        Ok(format!(
            "{}  vs  {}  ->  {}",
            version.trim(),
            spec,
            if matches { "✓ Uyumlu" } else { "✗ Uyumsuz" }
        ))
    } else {
        let b = parse_semver(spec)?;
        let cmp_txt = match v.cmp(&b) {
            std::cmp::Ordering::Less => "< (daha eski)",
            std::cmp::Ordering::Equal => "= (eşit)",
            std::cmp::Ordering::Greater => "> (daha yeni)",
        };
        Ok(format!("{}  {}  {}", version.trim(), cmp_txt, spec))
    }
}

// ---------- 10. HEX Dump Görüntüleyici ----------

pub fn run_hexdump_bytes(data: &[u8], max_bytes: usize) -> String {
    let limit = max_bytes.clamp(16, 65_536);
    let slice = &data[..data.len().min(limit)];
    let mut lines = Vec::new();

    for (i, chunk) in slice.chunks(16).enumerate() {
        let offset = i * 16;
        let mut hex = String::with_capacity(48);
        let mut ascii = String::with_capacity(16);
        for b in chunk {
            use std::fmt::Write;
            let _ = write!(&mut hex, "{:02x} ", b);
            ascii.push(if b.is_ascii_graphic() || *b == b' ' {
                *b as char
            } else {
                '.'
            });
        }
        lines.push(format!("{:08x}  {:<48} |{}|", offset, hex, ascii));
    }

    if data.len() > slice.len() {
        lines.push(format!(
            "\n... ({} byte'tan ilk {} byte gösterildi)",
            data.len(),
            slice.len()
        ));
    }
    lines.join("\n")
}

pub fn run_hexdump_file(path: &str, max_bytes: usize) -> Result<String> {
    let data = fs::read(path).map_err(|e| anyhow::anyhow!("Dosya okunamadı ({}): {}", path, e))?;
    Ok(format!(
        "Dosya: {} ({} byte)\n\n{}",
        path,
        data.len(),
        run_hexdump_bytes(&data, max_bytes)
    ))
}
