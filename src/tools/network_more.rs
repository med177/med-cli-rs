use anyhow::Result;
use futures_util::{SinkExt, StreamExt};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::Semaphore;
use tokio_tungstenite::tungstenite::Message;

// ---------- 1. HTTP Yük / Benchmark Testi ----------

#[derive(Debug, Clone)]
pub struct BenchReport {
    pub total: usize,
    pub success: usize,
    pub failed: usize,
    pub elapsed_ms: u128,
    pub rps: f64,
    pub min_ms: u128,
    pub avg_ms: f64,
    pub p95_ms: u128,
    pub max_ms: u128,
    pub status_counts: BTreeMap<u16, usize>,
}

pub async fn run_bench(url: &str, total: usize, concurrency: usize) -> Result<BenchReport> {
    let url = url.trim().to_string();
    if url.is_empty() {
        anyhow::bail!("Lütfen bir URL girin.");
    }
    let total = total.clamp(1, 5000);
    let concurrency = concurrency.clamp(1, 200);

    let client = crate::tools::network::shared_http_client(true)?;
    let sem = Arc::new(Semaphore::new(concurrency));
    let started = Instant::now();
    let mut handles = Vec::with_capacity(total);

    for _ in 0..total {
        let client = client.clone();
        let sem = sem.clone();
        let target = url.clone();
        handles.push(tokio::spawn(async move {
            let _permit = sem.acquire_owned().await.ok()?;
            let t0 = Instant::now();
            match client
                .get(&target)
                .timeout(Duration::from_secs(15))
                .send()
                .await
            {
                Ok(resp) => Some((Ok(resp.status().as_u16()), t0.elapsed().as_millis())),
                Err(_) => Some((Err(()), t0.elapsed().as_millis())),
            }
        }));
    }

    let mut latencies = Vec::with_capacity(total);
    let mut status_counts = BTreeMap::new();
    let mut success = 0usize;
    let mut failed = 0usize;

    for h in handles {
        if let Ok(Some((res, ms))) = h.await {
            latencies.push(ms);
            match res {
                Ok(code) => {
                    *status_counts.entry(code).or_insert(0) += 1;
                    if code < 400 {
                        success += 1;
                    } else {
                        failed += 1;
                    }
                }
                Err(()) => failed += 1,
            }
        } else {
            failed += 1;
        }
    }

    let elapsed_ms = started.elapsed().as_millis().max(1);
    latencies.sort_unstable();
    let min_ms = latencies.first().copied().unwrap_or(0);
    let max_ms = latencies.last().copied().unwrap_or(0);
    let avg_ms = if latencies.is_empty() {
        0.0
    } else {
        latencies.iter().sum::<u128>() as f64 / latencies.len() as f64
    };
    let p95_idx = ((latencies.len() as f64) * 0.95).ceil() as usize;
    let p95_ms = latencies
        .get(p95_idx.saturating_sub(1))
        .copied()
        .unwrap_or(max_ms);
    let rps = (total as f64) / (elapsed_ms as f64 / 1000.0);

    Ok(BenchReport {
        total,
        success,
        failed,
        elapsed_ms,
        rps,
        min_ms,
        avg_ms,
        p95_ms,
        max_ms,
        status_counts,
    })
}

pub fn format_bench_report(r: &BenchReport) -> String {
    let statuses = r
        .status_counts
        .iter()
        .map(|(k, v)| format!("{}: {}", k, v))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "Toplam İstek : {} (Başarılı: {}, Başarısız: {})\nToplam Süre  : {} ms\nHız (RPS)    : {:.2} istek/sn\nGecikme (ms) : min={} | ort={:.1} | p95={} | maks={}\nHTTP Kodları : {}",
        r.total,
        r.success,
        r.failed,
        r.elapsed_ms,
        r.rps,
        r.min_ms,
        r.avg_ms,
        r.p95_ms,
        r.max_ms,
        if statuses.is_empty() { "-" } else { &statuses }
    )
}

// ---------- 2. HTTP Durum Kodu & Yaygın Port Sözlüğü ----------

pub fn run_lookup(query: &str) -> Result<String> {
    let code: u16 = query
        .trim()
        .parse()
        .map_err(|_| anyhow::anyhow!("Lütfen geçerli bir sayı girin (ör. 404 veya 5432)."))?;

    let http = match code {
        100 => Some("Continue — İstek başlığı alındı, gövde bekleniyor"),
        101 => Some("Switching Protocols — Protokol değiştiriliyor (ör. WebSocket)"),
        200 => Some("OK — İstek başarılı"),
        201 => Some("Created — Yeni kaynak oluşturuldu"),
        204 => Some("No Content — Başarılı, yanıt gövdesi yok"),
        301 => Some("Moved Permanently — Kalıcı yönlendirme"),
        302 => Some("Found — Geçici yönlendirme"),
        304 => Some("Not Modified — Önbellekteki sürüm güncel"),
        307 => Some("Temporary Redirect — Metod korunarak geçici yönlendirme"),
        308 => Some("Permanent Redirect — Metod korunarak kalıcı yönlendirme"),
        400 => Some("Bad Request — Hatalı istek sözdizimi"),
        401 => Some("Unauthorized — Kimlik doğrulama gerekiyor"),
        403 => Some("Forbidden — Yetkisiz erişim"),
        404 => Some("Not Found — Kaynak bulunamadı"),
        405 => Some("Method Not Allowed — HTTP metodu desteklenmiyor"),
        408 => Some("Request Timeout — İstek zaman aşımına uğradı"),
        409 => Some("Conflict — Durum çakışması"),
        413 => Some("Payload Too Large — İstek gövdesi çok büyük"),
        415 => Some("Unsupported Media Type — Desteklenmeyen Content-Type"),
        422 => Some("Unprocessable Entity — Doğrulama hatası"),
        429 => Some("Too Many Requests — Hız limiti (rate limit) aşıldı"),
        500 => Some("Internal Server Error — Sunucu içi hata"),
        502 => Some("Bad Gateway — Yukarı akış (upstream) geçersiz yanıt"),
        503 => Some("Service Unavailable — Servis geçici olarak kullanılamıyor"),
        504 => Some("Gateway Timeout — Yukarı akış zaman aşımı"),
        _ => None,
    };

    let port = match code {
        20 | 21 => Some("FTP — Dosya Aktarım Protokolü"),
        22 => Some("SSH / SFTP — Güvenli kabuk"),
        23 => Some("Telnet — Şifresiz uzak bağlantı"),
        25 => Some("SMTP — E-posta gönderimi"),
        53 => Some("DNS — Alan adı çözümleme"),
        67 | 68 => Some("DHCP — Dinamik IP atama"),
        80 => Some("HTTP — Şifresiz web"),
        110 => Some("POP3 — E-posta alma"),
        123 => Some("NTP — Saat eşitleme"),
        143 => Some("IMAP — E-posta erişimi"),
        443 => Some("HTTPS — TLS şifreli web"),
        465 | 587 => Some("SMTPS / Submission — Güvenli e-posta gönderimi"),
        993 => Some("IMAPS — Güvenli IMAP"),
        1433 => Some("Microsoft SQL Server"),
        27017 => Some("MongoDB"),
        3000 => Some("Yaygın Node.js / geliştirme sunucusu"),
        3306 => Some("MySQL / MariaDB"),
        3389 => Some("RDP — Windows Uzak Masaüstü"),
        5000 => Some("Yaygın Flask / geliştirme API portu"),
        5432 => Some("PostgreSQL"),
        6379 => Some("Redis"),
        8080 => Some("Alternatif HTTP / proxy / geliştirme sunucusu"),
        8443 => Some("Alternatif HTTPS"),
        9000 => Some("SonarQube / MinIO / PHP-FPM"),
        _ => None,
    };

    let mut lines = Vec::new();
    if let Some(desc) = http {
        lines.push(format!("HTTP {} : {}", code, desc));
    }
    if let Some(desc) = port {
        lines.push(format!("PORT {} : {}", code, desc));
    }
    if lines.is_empty() {
        lines.push(format!(
            "{} için çevrimdışı sözlükte kayıt bulunamadı.",
            code
        ));
    }
    Ok(lines.join("\n"))
}

// ---------- 3. MAC Adresi Üretici & Biçimlendirici ----------

pub fn run_mac_generate(count: usize) -> Result<String> {
    let n = count.clamp(1, 50);
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        let mut b = [0u8; 6];
        getrandom::fill(&mut b).map_err(|e| anyhow::anyhow!("Rastgele veri üretilemedi: {}", e))?;
        // Unicast + locally administered bitleri
        b[0] = (b[0] & 0xFC) | 0x02;
        out.push(format!(
            "{:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X}",
            b[0], b[1], b[2], b[3], b[4], b[5]
        ));
    }
    Ok(out.join("\n"))
}

pub fn run_mac_format(input: &str) -> Result<String> {
    let hex: String = input
        .chars()
        .filter(|c| c.is_ascii_hexdigit())
        .collect::<String>()
        .to_ascii_uppercase();
    if hex.len() != 12 {
        anyhow::bail!(
            "Geçersiz MAC adresi (12 hex karakter bekleniyor): {}",
            input
        );
    }
    let pairs: Vec<&str> = (0..6).map(|i| &hex[i * 2..i * 2 + 2]).collect();
    let lower = hex.to_ascii_lowercase();
    Ok(format!(
        "IEEE (:)   : {}\nTire (-)   : {}\nCisco (.)  : {}.{}.{}\nDüz        : {}",
        pairs.join(":"),
        pairs.join("-"),
        &lower[0..4],
        &lower[4..8],
        &lower[8..12],
        hex
    ))
}

// ---------- 4. Toplu URL Sağlık / Durum Kontrolü (probe) ----------

pub async fn run_probe(urls_raw: &str) -> Result<String> {
    let urls: Vec<String> = urls_raw
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(ToOwned::to_owned)
        .collect();
    if urls.is_empty() {
        anyhow::bail!("En az bir URL girin (her satıra bir URL).");
    }

    let client = crate::tools::network::shared_http_client(true)?;
    let sem = Arc::new(Semaphore::new(16));
    let mut handles = Vec::with_capacity(urls.len());
    for url in urls {
        let client = client.clone();
        let sem = sem.clone();
        handles.push(tokio::spawn(async move {
            let _permit = sem.acquire_owned().await.ok();
            let t0 = Instant::now();
            match client
                .get(&url)
                .timeout(Duration::from_secs(8))
                .send()
                .await
            {
                Ok(resp) => format!(
                    "[{}] {:>5} ms  {}",
                    resp.status(),
                    t0.elapsed().as_millis(),
                    url
                ),
                Err(err) => format!(
                    "[HATA] {:>4} ms  {} ({})",
                    t0.elapsed().as_millis(),
                    url,
                    err
                ),
            }
        }));
    }

    let mut lines = Vec::with_capacity(handles.len());
    for h in handles {
        if let Ok(line) = h.await {
            lines.push(line);
        }
    }
    Ok(lines.join("\n"))
}

// ---------- 5. WebSocket Test İstemcisi ----------

pub async fn run_ws_send(url: &str, message: &str, wait_secs: u64) -> Result<String> {
    let url = url.trim();
    if !(url.starts_with("ws://") || url.starts_with("wss://")) {
        anyhow::bail!("WebSocket URL 'ws://' veya 'wss://' ile başlamalıdır.");
    }
    let (mut ws_stream, resp) = tokio_tungstenite::connect_async(url)
        .await
        .map_err(|e| anyhow::anyhow!("WebSocket bağlantısı başarısız: {}", e))?;

    let mut logs = vec![format!("Bağlandı: {} (HTTP {})", url, resp.status())];
    if !message.is_empty() {
        ws_stream
            .send(Message::Text(message.to_string().into()))
            .await
            .map_err(|e| anyhow::anyhow!("Mesaj gönderilemedi: {}", e))?;
        logs.push(format!("-> Gönderildi: {}", message));
    }

    let wait = Duration::from_secs(wait_secs.clamp(1, 15));
    match tokio::time::timeout(wait, ws_stream.next()).await {
        Ok(Some(Ok(msg))) => logs.push(format!("<- Alındı: {}", msg)),
        Ok(Some(Err(e))) => logs.push(format!("Hata: {}", e)),
        Ok(None) => logs.push("Bağlantı sunucu tarafından kapatıldı.".to_string()),
        Err(_) => logs.push(format!("{} sn içinde yanıt alınmadı.", wait.as_secs())),
    }
    let _ = ws_stream.close(None).await;
    Ok(logs.join("\n"))
}

// ---------- 6. Kripto: HMAC-SHA256, PBKDF2 & Şifre Gücü ----------

pub fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; 32] {
    const BLOCK_SIZE: usize = 64;
    let mut k_block = [0u8; BLOCK_SIZE];
    if key.len() > BLOCK_SIZE {
        let hashed = Sha256::digest(key);
        k_block[..32].copy_from_slice(&hashed);
    } else {
        k_block[..key.len()].copy_from_slice(key);
    }

    let mut ipad = [0x36u8; BLOCK_SIZE];
    let mut opad = [0x5cu8; BLOCK_SIZE];
    for i in 0..BLOCK_SIZE {
        ipad[i] ^= k_block[i];
        opad[i] ^= k_block[i];
    }

    let mut inner = Sha256::new();
    inner.update(ipad);
    inner.update(message);
    let inner_hash = inner.finalize();

    let mut outer = Sha256::new();
    outer.update(opad);
    outer.update(inner_hash);
    let outer_hash = outer.finalize();

    let mut out = [0u8; 32];
    out.copy_from_slice(&outer_hash);
    out
}

pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

pub fn run_hmac_sha256_hex(secret: &str, message: &str) -> String {
    let mac = hmac_sha256(secret.as_bytes(), message.as_bytes());
    let mut out = String::with_capacity(64);
    for b in mac {
        use std::fmt::Write;
        let _ = write!(&mut out, "{:02x}", b);
    }
    out
}

pub fn run_pbkdf2_sha256_hex(password: &str, salt: &str, iterations: u32) -> String {
    let iters = iterations.clamp(1, 200_000);
    let mut salt_block = salt.as_bytes().to_vec();
    salt_block.extend_from_slice(&1u32.to_be_bytes());
    let mut u = hmac_sha256(password.as_bytes(), &salt_block);
    let mut t = u;
    for _ in 1..iters {
        u = hmac_sha256(password.as_bytes(), &u);
        for i in 0..32 {
            t[i] ^= u[i];
        }
    }
    let mut out = String::with_capacity(64);
    for b in t {
        use std::fmt::Write;
        let _ = write!(&mut out, "{:02x}", b);
    }
    out
}

pub fn run_password_strength(password: &str) -> String {
    let len = password.chars().count();
    let has_lower = password.chars().any(|c| c.is_ascii_lowercase());
    let has_upper = password.chars().any(|c| c.is_ascii_uppercase());
    let has_digit = password.chars().any(|c| c.is_ascii_digit());
    let has_sym = password.chars().any(|c| !c.is_alphanumeric());

    let mut pool = 0f64;
    if has_lower {
        pool += 26.0;
    }
    if has_upper {
        pool += 26.0;
    }
    if has_digit {
        pool += 10.0;
    }
    if has_sym {
        pool += 32.0;
    }
    let entropy = if len > 0 && pool > 0.0 {
        len as f64 * pool.log2()
    } else {
        0.0
    };
    let rating = match entropy {
        e if e < 28.0 => "Çok Zayıf",
        e if e < 45.0 => "Zayıf",
        e if e < 65.0 => "Orta",
        e if e < 85.0 => "Güçlü",
        _ => "Çok Güçlü",
    };
    format!(
        "Uzunluk   : {} karakter\nEntropi   : {:.1} bit\nDeğerlendirme: {}\nKümeler   : küçük={} büyük={} rakam={} sembol={}",
        len,
        entropy,
        rating,
        if has_lower { "var" } else { "yok" },
        if has_upper { "var" } else { "yok" },
        if has_digit { "var" } else { "yok" },
        if has_sym { "var" } else { "yok" }
    )
}
