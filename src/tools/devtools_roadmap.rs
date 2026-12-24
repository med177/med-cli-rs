//! Geliştirici Araçları yol haritası:
//! `csv`, `bits`, `fake`, `snippet`, `git`, `env-diff`, `docker`.

use anyhow::{anyhow, bail, Context, Result};
use clap::ValueEnum;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::process::Command;

use crate::tools::devtools::run_gen_uuid;
use crate::tools::devtools_extra::{run_convert_number, run_mock, MockKind};

// =========================================================================
// 1. CSV (görüntüleme, filtreleme, JSON dönüştürme)
// =========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CsvReport {
    pub headers: Vec<String>,
    pub total_rows: usize,
    pub rows: Vec<Vec<String>>,
}

/// CSV içeriğini ayrıştırır, isteğe bağlı alt dize filtresi ve satır sınırı uygular.
pub fn run_csv_parse(
    input: &str,
    delimiter: char,
    filter: Option<&str>,
    limit: usize,
) -> Result<CsvReport> {
    let mut rdr = csv::ReaderBuilder::new()
        .delimiter(delimiter as u8)
        .has_headers(true)
        .from_reader(input.as_bytes());
    let headers: Vec<String> = rdr.headers()?.iter().map(|s| s.to_string()).collect();
    let needle = filter.map(|s| s.to_lowercase()).filter(|s| !s.is_empty());
    let mut rows = Vec::new();
    let mut total_rows = 0usize;

    for rec in rdr.records() {
        let rec = rec?;
        let vals: Vec<String> = rec.iter().map(|s| s.to_string()).collect();
        if let Some(ref q) = needle {
            if !vals.iter().any(|v| v.to_lowercase().contains(q)) {
                continue;
            }
        }
        total_rows += 1;
        if limit == 0 || rows.len() < limit {
            rows.push(vals);
        }
    }
    Ok(CsvReport {
        headers,
        total_rows,
        rows,
    })
}

pub fn format_csv_table(r: &CsvReport) -> String {
    if r.headers.is_empty() {
        return "CSV başlığı bulunamadı.".to_string();
    }
    let mut out = format!("| {} |\n", r.headers.join(" | "));
    out.push_str(&format!(
        "| {} |\n",
        r.headers
            .iter()
            .map(|_| "---")
            .collect::<Vec<_>>()
            .join(" | ")
    ));
    for row in &r.rows {
        out.push_str(&format!("| {} |\n", row.join(" | ")));
    }
    if r.total_rows > r.rows.len() {
        out.push_str(&format!(
            "\n({}/{} satır gösteriliyor)",
            r.rows.len(),
            r.total_rows
        ));
    }
    out.trim_end().to_string()
}

pub fn csv_to_json(r: &CsvReport) -> Value {
    let arr: Vec<Value> = r
        .rows
        .iter()
        .map(|row| {
            let mut obj = serde_json::Map::new();
            for (i, h) in r.headers.iter().enumerate() {
                let val = row.get(i).cloned().unwrap_or_default();
                obj.insert(h.clone(), Value::String(val));
            }
            Value::Object(obj)
        })
        .collect();
    Value::Array(arr)
}

// =========================================================================
// 2. BITS (sayı tabanları ve bit maskesi işlemleri)
// =========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BitsReport {
    pub input: String,
    pub value_u64: u64,
    pub binary_grouped: String,
    pub set_bits: Vec<u32>,
    pub popcount: u32,
    pub number_summary: String,
    pub operation: Option<String>,
    pub result_u64: Option<u64>,
}

fn parse_u64_auto(raw: &str) -> Result<u64> {
    let s = raw.trim().replace('_', "");
    if let Some(h) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        u64::from_str_radix(h, 16).map_err(|e| anyhow!("Geçersiz hex sayı: {}", e))
    } else if let Some(b) = s.strip_prefix("0b").or_else(|| s.strip_prefix("0B")) {
        u64::from_str_radix(b, 2).map_err(|e| anyhow!("Geçersiz binary sayı: {}", e))
    } else if let Some(o) = s.strip_prefix("0o").or_else(|| s.strip_prefix("0O")) {
        u64::from_str_radix(o, 8).map_err(|e| anyhow!("Geçersiz octal sayı: {}", e))
    } else {
        s.parse::<u64>()
            .map_err(|e| anyhow!("Geçersiz tam sayı: {}", e))
    }
}

fn group_binary(val: u64) -> String {
    let bin = format!("{:b}", val);
    let pad = (4 - (bin.len() % 4)) % 4;
    let padded = format!("{}{}", "0".repeat(pad), bin);
    padded
        .as_bytes()
        .chunks(4)
        .map(|c| std::str::from_utf8(c).unwrap_or(""))
        .collect::<Vec<_>>()
        .join("_")
}

/// Sayı taban dönüşümünü ve isteğe bağlı bit maskesi işlemini (`and`, `or`, `xor`, `shl`, `shr`, `not`) yapar.
pub fn run_bits(value: &str, op: Option<&str>, operand: Option<&str>) -> Result<BitsReport> {
    let v = parse_u64_auto(value)?;
    let number_summary = run_convert_number(value).unwrap_or_else(|_| format!("DEC: {}", v));
    let (op_label, result_u64) = match op.map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw_op) => {
            let op_lc = raw_op.to_ascii_lowercase();
            let res = match op_lc.as_str() {
                "not" => !v,
                "and" | "&" => v & parse_u64_auto(operand.unwrap_or("0"))?,
                "or" | "|" => v | parse_u64_auto(operand.unwrap_or("0"))?,
                "xor" | "^" => v ^ parse_u64_auto(operand.unwrap_or("0"))?,
                "shl" | "<<" => v.wrapping_shl(parse_u64_auto(operand.unwrap_or("0"))? as u32),
                "shr" | ">>" => v.wrapping_shr(parse_u64_auto(operand.unwrap_or("0"))? as u32),
                _ => bail!(
                    "Desteklenmeyen bit işlemi: '{}' (and, or, xor, shl, shr, not)",
                    raw_op
                ),
            };
            (Some(op_lc), Some(res))
        }
        None => (None, None),
    };

    let target = result_u64.unwrap_or(v);
    let set_bits: Vec<u32> = (0..64).filter(|i| (target >> i) & 1 == 1).collect();

    Ok(BitsReport {
        input: value.trim().to_string(),
        value_u64: v,
        binary_grouped: group_binary(target),
        popcount: target.count_ones(),
        set_bits,
        number_summary,
        operation: op_label,
        result_u64,
    })
}

pub fn format_bits_report(r: &BitsReport) -> String {
    let mut out = format!("{}\n", r.number_summary);
    if let (Some(op), Some(res)) = (&r.operation, r.result_u64) {
        out.push_str(&format!(
            "İşlem ({}) sonucu: {} (0x{:X} | 0o{:o})\n",
            op, res, res, res
        ));
    }
    out.push_str(&format!(
        "Bitler   : 0b{}\nAçık bit : {:?} (toplam {})",
        r.binary_grouped, r.set_bits, r.popcount
    ));
    out
}

// =========================================================================
// 3. FAKE (Türkçe destekli sahte veri üretici)
// =========================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum FakeKind {
    Person,
    Email,
    Phone,
    Address,
    Company,
    Iban,
    Uuid,
    Lorem,
}

const TR_FIRST: &[&str] = &[
    "Ahmet", "Mehmet", "Ayşe", "Fatma", "Elif", "Zeynep", "Emre", "Can", "Deniz", "Selin", "Burak",
    "Kerem", "Merve", "Ece", "Hakan", "Yusuf", "İrem", "Derya", "Oğuz", "Sena",
];
const TR_LAST: &[&str] = &[
    "Yılmaz", "Kaya", "Demir", "Çelik", "Şahin", "Yıldız", "Aydın", "Öztürk", "Arslan", "Doğan",
    "Kılıç", "Aslan", "Çetin", "Kara", "Koç", "Kurt", "Özkan", "Şimşek", "Polat", "Acar",
];
const TR_CITIES: &[&str] = &[
    "İstanbul",
    "Ankara",
    "İzmir",
    "Bursa",
    "Antalya",
    "Adana",
    "Konya",
    "Gaziantep",
    "Trabzon",
    "Eskişehir",
];
const TR_DISTRICTS: &[&str] = &[
    "Kadıköy",
    "Çankaya",
    "Konak",
    "Nilüfer",
    "Muratpaşa",
    "Seyhan",
    "Selçuklu",
    "Şehitkamil",
    "Ortahisar",
    "Odunpazarı",
];
const TR_COMPANIES: &[&str] = &[
    "Anadolu Yazılım A.Ş.",
    "Boğaziçi Teknoloji Ltd.",
    "Ege Bilişim Sistemleri",
    "Marmara Veri Çözümleri",
    "Kuzey Bulut Teknolojileri",
    "Toros Dijital A.Ş.",
];

fn rand_u64() -> u64 {
    let mut b = [0u8; 8];
    let _ = getrandom::fill(&mut b);
    u64::from_le_bytes(b)
}

fn pick_str(list: &[&'static str]) -> &'static str {
    list[(rand_u64() as usize) % list.len()]
}

fn slug_tr(s: &str) -> String {
    s.to_lowercase()
        .replace('ç', "c")
        .replace('ğ', "g")
        .replace('ı', "i")
        .replace('ö', "o")
        .replace('ş', "s")
        .replace('ü', "u")
        .replace('İ', "i")
}

/// Türkçe destekli sahte test verileri üretir.
pub fn run_fake(kind: FakeKind, count: usize) -> Result<Vec<String>> {
    let n = count.clamp(1, 500);
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        let item = match kind {
            FakeKind::Person => format!("{} {}", pick_str(TR_FIRST), pick_str(TR_LAST)),
            FakeKind::Email => {
                let f = slug_tr(pick_str(TR_FIRST));
                let l = slug_tr(pick_str(TR_LAST));
                format!("{}.{}{}@ornek.com.tr", f, l, rand_u64() % 99)
            }
            FakeKind::Phone => {
                let op = [532, 533, 535, 542, 544, 553, 555][(rand_u64() as usize) % 7];
                format!(
                    "+90 {} {:03} {:02} {:02}",
                    op,
                    rand_u64() % 1000,
                    rand_u64() % 100,
                    rand_u64() % 100
                )
            }
            FakeKind::Address => {
                format!(
                    "{} Mah. {}. Sok. No:{}, {}/{}",
                    pick_str(TR_LAST),
                    (rand_u64() % 90) + 10,
                    (rand_u64() % 120) + 1,
                    pick_str(TR_DISTRICTS),
                    pick_str(TR_CITIES)
                )
            }
            FakeKind::Company => pick_str(TR_COMPANIES).to_string(),
            FakeKind::Iban => {
                let mut digits = String::new();
                for _ in 0..22 {
                    digits.push_str(&(rand_u64() % 10).to_string());
                }
                format!("TR{:02} {}", (rand_u64() % 89) + 10, digits)
            }
            FakeKind::Uuid => run_gen_uuid(1)?.into_iter().next().unwrap_or_default(),
            FakeKind::Lorem => {
                if n == 1 {
                    return Ok(vec![run_mock(MockKind::Lorem, 1)?]);
                }
                "Geliştirici araçları, günlük mühendislik iş akışlarını hızlandırmak için tasarlanmıştır.".to_string()
            }
        };
        out.push(item);
    }
    Ok(out)
}

// =========================================================================
// 4. HTTP-SNIPPET (cURL -> Rust / Python / JS / Go)
// =========================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SnippetLang {
    Rust,
    Python,
    Js,
    Go,
}

#[derive(Debug, Clone, Default)]
pub struct ParsedCurl {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<String>,
}

/// cURL komutunu yapılandırılmış HTTP isteğine ayrıştırır.
pub fn parse_curl_structured(cmd: &str) -> Result<ParsedCurl> {
    let mut method: Option<String> = None;
    let mut url: Option<String> = None;
    let mut headers = Vec::new();
    let mut body: Option<String> = None;

    let tokens = shell_split(cmd);
    if tokens.is_empty() {
        bail!("cURL komutu boş olamaz.");
    }
    let mut i = if tokens[0].eq_ignore_ascii_case("curl") {
        1
    } else {
        0
    };
    while i < tokens.len() {
        match tokens[i].as_str() {
            "-X" | "--request" => {
                if let Some(m) = tokens.get(i + 1) {
                    method = Some(m.to_ascii_uppercase());
                    i += 2;
                    continue;
                }
            }
            "-H" | "--header" => {
                if let Some(h) = tokens.get(i + 1) {
                    if let Some((k, v)) = h.split_once(':') {
                        headers.push((k.trim().to_string(), v.trim().to_string()));
                    }
                    i += 2;
                    continue;
                }
            }
            "-d" | "--data" | "--data-raw" | "--data-binary" => {
                if let Some(d) = tokens.get(i + 1) {
                    body = Some(d.clone());
                    i += 2;
                    continue;
                }
            }
            "--url" => {
                if let Some(u) = tokens.get(i + 1) {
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

    let url = url.ok_or_else(|| anyhow!("cURL komutunda URL bulunamadı."))?;
    let final_method = method.unwrap_or_else(|| {
        if body.is_some() {
            "POST".to_string()
        } else {
            "GET".to_string()
        }
    });
    Ok(ParsedCurl {
        method: final_method,
        url,
        headers,
        body,
    })
}

fn shell_split(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (None, '\'' | '"') => quote = Some(c),
            (Some(q), c) if c == q => quote = None,
            (None, '\\') => {
                if let Some(n) = chars.next() {
                    if n != '\n' && n != '\r' {
                        cur.push(n);
                    }
                }
            }
            (None, c) if c.is_whitespace() => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            _ => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// cURL komutunu seçilen dilde çalışan HTTP istemci koduna çevirir.
pub fn run_http_snippet(curl_cmd: &str, lang: SnippetLang) -> Result<String> {
    let req = parse_curl_structured(curl_cmd)?;
    let code = match lang {
        SnippetLang::Rust => {
            let mut s = format!(
                "let client = reqwest::Client::new();\nlet resp = client\n    .{}({:?})\n",
                req.method.to_ascii_lowercase(),
                req.url
            );
            for (k, v) in &req.headers {
                s.push_str(&format!("    .header({:?}, {:?})\n", k, v));
            }
            if let Some(b) = &req.body {
                s.push_str(&format!("    .body({:?})\n", b));
            }
            s.push_str("    .send()\n    .await?;\nprintln!(\"{}\", resp.text().await?);");
            s
        }
        SnippetLang::Python => {
            let mut s = "import requests\n\n".to_string();
            s.push_str("headers = {\n");
            for (k, v) in &req.headers {
                s.push_str(&format!("    {:?}: {:?},\n", k, v));
            }
            s.push_str("}\n");
            if let Some(b) = &req.body {
                s.push_str(&format!(
                    "resp = requests.request({:?}, {:?}, headers=headers, data={:?})\nprint(resp.text)",
                    req.method, req.url, b
                ));
            } else {
                s.push_str(&format!(
                    "resp = requests.request({:?}, {:?}, headers=headers)\nprint(resp.text)",
                    req.method, req.url
                ));
            }
            s
        }
        SnippetLang::Js => {
            let mut hdr = String::from("{");
            for (i, (k, v)) in req.headers.iter().enumerate() {
                if i > 0 {
                    hdr.push_str(", ");
                }
                hdr.push_str(&format!("{:?}: {:?}", k, v));
            }
            hdr.push('}');
            let body_line = req
                .body
                .as_ref()
                .map(|b| format!(",\n  body: {:?}", b))
                .unwrap_or_default();
            format!(
                "const resp = await fetch({:?}, {{\n  method: {:?},\n  headers: {}{}\n}});\nconsole.log(await resp.text());",
                req.url, req.method, hdr, body_line
            )
        }
        SnippetLang::Go => {
            let body_expr = match &req.body {
                Some(b) => format!("strings.NewReader({:?})", b),
                None => "nil".to_string(),
            };
            let mut s = format!(
                "req, _ := http.NewRequest({:?}, {:?}, {})\n",
                req.method, req.url, body_expr
            );
            for (k, v) in &req.headers {
                s.push_str(&format!("req.Header.Set({:?}, {:?})\n", k, v));
            }
            s.push_str("resp, _ := http.DefaultClient.Do(req)\ndefer resp.Body.Close()");
            s
        }
    };
    Ok(code)
}

// =========================================================================
// 5. GIT (commit istatistikleri ve büyük dosya tespiti)
// =========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitAuthorStat {
    pub author: String,
    pub commits: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitStatsReport {
    pub repo: String,
    pub total_commits: usize,
    pub top_authors: Vec<GitAuthorStat>,
    pub large_files: Vec<(String, u64)>,
}

/// Bir git deposunda katkı sağlayanların commit istatistiklerini ve büyük dosyaları raporlar.
pub fn run_git_stats(repo: &Path, top_n: usize, min_kb: u64) -> Result<GitStatsReport> {
    let out = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["shortlog", "-sn", "--all"])
        .output()
        .context("git komutu çalıştırılamadı (git PATH içinde mi?)")?;
    if !out.status.success() {
        bail!(
            "Git deposu okunamadı: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut authors = Vec::new();
    let mut total_commits = 0usize;
    for line in text.lines() {
        let trimmed = line.trim();
        let mut parts = trimmed.splitn(2, '\t');
        if let (Some(c_str), Some(name)) = (parts.next(), parts.next()) {
            if let Ok(c) = c_str.trim().parse::<usize>() {
                total_commits += c;
                authors.push(GitAuthorStat {
                    author: name.trim().to_string(),
                    commits: c,
                });
            }
        }
    }
    authors.truncate(top_n.max(1));

    // Büyük dosyalar: çalışma ağacındaki tracked dosyaları tara
    let mut large_files = Vec::new();
    let threshold = min_kb * 1024;
    if let Ok(ls) = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["ls-files"])
        .output()
    {
        if ls.status.success() {
            for rel in String::from_utf8_lossy(&ls.stdout).lines() {
                let p = repo.join(rel.trim());
                if let Ok(meta) = fs::metadata(&p) {
                    if meta.len() >= threshold {
                        large_files.push((rel.trim().to_string(), meta.len()));
                    }
                }
            }
        }
    }
    large_files.sort_by_key(|b| std::cmp::Reverse(b.1));
    large_files.truncate(top_n.max(10));

    Ok(GitStatsReport {
        repo: repo.to_string_lossy().to_string(),
        total_commits,
        top_authors: authors,
        large_files,
    })
}

pub fn format_git_stats(r: &GitStatsReport) -> String {
    let mut out = format!(
        "Git İstatistikleri: {} (toplam {} commit)\n",
        r.repo, r.total_commits
    );
    out.push_str("Katkıcılar:\n");
    for a in &r.top_authors {
        out.push_str(&format!("  {:>5}  {}\n", a.commits, a.author));
    }
    out.push_str(&format!("Büyük dosyalar ({} adet):\n", r.large_files.len()));
    for (p, sz) in &r.large_files {
        out.push_str(&format!("  {:>10} B  {}\n", sz, p));
    }
    out.trim_end().to_string()
}

// =========================================================================
// 6. ENV-DIFF (İki .env dosyasını karşılaştırma)
// =========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnvDiffReport {
    pub only_in_left: Vec<String>,
    pub only_in_right: Vec<String>,
    pub different: Vec<(String, String, String)>,
    pub identical_count: usize,
}

fn parse_env_map(content: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let trimmed = trimmed.strip_prefix("export ").unwrap_or(trimmed);
        if let Some((k, v)) = trimmed.split_once('=') {
            let key = k.trim().to_string();
            let val = v.trim().trim_matches('"').trim_matches('\'').to_string();
            if !key.is_empty() {
                map.insert(key, val);
            }
        }
    }
    map
}

fn mask_value(v: &str, mask: bool) -> String {
    if !mask {
        return v.to_string();
    }
    if v.len() <= 2 {
        "***".to_string()
    } else {
        format!("{}***", &v[..2])
    }
}

/// İki `.env` dosyasını anahtar ve değer bazında karşılaştırır.
pub fn run_env_diff(left_path: &Path, right_path: &Path, mask: bool) -> Result<EnvDiffReport> {
    let l_txt = fs::read_to_string(left_path)
        .with_context(|| format!("Sol .env okunamadı: {}", left_path.display()))?;
    let r_txt = fs::read_to_string(right_path)
        .with_context(|| format!("Sağ .env okunamadı: {}", right_path.display()))?;
    Ok(diff_env_contents(&l_txt, &r_txt, mask))
}

pub fn diff_env_contents(left_txt: &str, right_txt: &str, mask: bool) -> EnvDiffReport {
    let l = parse_env_map(left_txt);
    let r = parse_env_map(right_txt);
    let all_keys: BTreeSet<&String> = l.keys().chain(r.keys()).collect();
    let mut only_in_left = Vec::new();
    let mut only_in_right = Vec::new();
    let mut different = Vec::new();
    let mut identical_count = 0usize;

    for k in all_keys {
        match (l.get(k), r.get(k)) {
            (Some(_), None) => only_in_left.push(k.clone()),
            (None, Some(_)) => only_in_right.push(k.clone()),
            (Some(lv), Some(rv)) if lv == rv => identical_count += 1,
            (Some(lv), Some(rv)) => {
                different.push((k.clone(), mask_value(lv, mask), mask_value(rv, mask)));
            }
            (None, None) => {}
        }
    }
    EnvDiffReport {
        only_in_left,
        only_in_right,
        different,
        identical_count,
    }
}

pub fn format_env_diff(r: &EnvDiffReport) -> String {
    let mut out = format!(
        "Env Fark Özeti | Aynı: {} | Sadece solda: {} | Sadece sağda: {} | Farklı: {}\n",
        r.identical_count,
        r.only_in_left.len(),
        r.only_in_right.len(),
        r.different.len()
    );
    if !r.only_in_left.is_empty() {
        out.push_str(&format!(
            "\n[-] Sadece solda:\n  {}\n",
            r.only_in_left.join("\n  ")
        ));
    }
    if !r.only_in_right.is_empty() {
        out.push_str(&format!(
            "\n[+] Sadece sağda:\n  {}\n",
            r.only_in_right.join("\n  ")
        ));
    }
    if !r.different.is_empty() {
        out.push_str("\n[~] Farklı değerler:\n");
        for (k, lv, rv) in &r.different {
            out.push_str(&format!("  {}: '{}' != '{}'\n", k, lv, rv));
        }
    }
    out.trim_end().to_string()
}

// =========================================================================
// 7. DOCKER (container listesi ve loglar)
// =========================================================================

pub fn run_docker_ps(all: bool) -> Result<Value> {
    let mut cmd = Command::new("docker");
    cmd.args(["ps", "--format", "{{json .}}"]);
    if all {
        cmd.arg("-a");
    }
    let out = cmd
        .output()
        .context("docker CLI bulunamadı veya çalıştırılamadı.")?;
    if !out.status.success() {
        bail!(
            "docker ps hatası: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    let mut list = Vec::new();
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Ok(v) = serde_json::from_str::<Value>(trimmed) {
            list.push(v);
        } else {
            list.push(json!({ "raw": trimmed }));
        }
    }
    Ok(Value::Array(list))
}

pub fn run_docker_logs(container: &str, tail: usize) -> Result<String> {
    let c = container.trim();
    if c.is_empty() {
        bail!("Container adı veya ID boş olamaz.");
    }
    let out = Command::new("docker")
        .args(["logs", "--tail", &tail.to_string(), c])
        .output()
        .context("docker CLI bulunamadı veya çalıştırılamadı.")?;
    if !out.status.success() {
        bail!(
            "docker logs hatası: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    let mut combined = String::from_utf8_lossy(&out.stdout).to_string();
    let err = String::from_utf8_lossy(&out.stderr);
    if !err.is_empty() {
        combined.push_str(&err);
    }
    Ok(combined)
}
