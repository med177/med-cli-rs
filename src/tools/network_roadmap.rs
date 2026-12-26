//! Ağ & Güvenlik yol haritası araçları:
//! `traceroute`, `scan`, `speedtest`, `mail-check`, `proxy`, `graphql`.

use anyhow::{anyhow, bail, Context, Result};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::net::{IpAddr, SocketAddr, TcpStream, ToSocketAddrs};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream as TokioTcpStream};
use tokio::sync::{watch, Semaphore};

use crate::tools::network::{parse_ports, run_dns, DnsRecordType};
use crate::tools::network_extra::run_subnet;

// =========================================================================
// 1. TRACEROUTE
// =========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TracerouteHop {
    pub hop: u32,
    pub host: String,
    pub rtt_ms: Option<f64>,
    pub raw: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TracerouteReport {
    pub target: String,
    pub max_hops: u32,
    pub method: String,
    pub hops: Vec<TracerouteHop>,
}

/// Hedefe giden hop-hop yolu analiz eder.
/// Önce sistem `tracert` (Windows) / `traceroute` (Unix) komutunu dener; yoksa
/// TCP bağlantı tabanlı hızlı erişilebilirlik ölçümüyle geri düşüş yapar.
pub fn run_traceroute(target: &str, max_hops: u32, timeout_ms: u64) -> Result<TracerouteReport> {
    let target = target.trim();
    if target.is_empty() {
        bail!("Hedef host boş olamaz.");
    }
    let max_hops = max_hops.clamp(1, 64);
    let timeout_ms = timeout_ms.clamp(200, 10_000);

    #[cfg(target_os = "windows")]
    let sys_out = Command::new("tracert")
        .args([
            "-d",
            "-h",
            &max_hops.to_string(),
            "-w",
            &timeout_ms.to_string(),
            target,
        ])
        .output();

    #[cfg(not(target_os = "windows"))]
    let sys_out = Command::new("traceroute")
        .args([
            "-n",
            "-m",
            &max_hops.to_string(),
            "-w",
            &std::cmp::max(1, timeout_ms / 1000).to_string(),
            target,
        ])
        .output();

    if let Ok(out) = sys_out {
        let stdout = String::from_utf8_lossy(&out.stdout);
        let hops = parse_traceroute_output(&stdout);
        if !hops.is_empty() {
            return Ok(TracerouteReport {
                target: target.to_string(),
                max_hops,
                method: if cfg!(target_os = "windows") {
                    "tracert".to_string()
                } else {
                    "traceroute".to_string()
                },
                hops,
            });
        }
    }

    // Fallback: doğrudan DNS + TCP RTT ölçümü (raw socket izni veya traceroute binary yoksa)
    let resolved = resolve_first_ip(target)?;
    let start = Instant::now();
    let probe_ports = [443u16, 80, 22];
    let mut reached = None;
    for port in probe_ports {
        let addr = SocketAddr::new(resolved, port);
        if TcpStream::connect_timeout(&addr, Duration::from_millis(timeout_ms)).is_ok() {
            reached = Some((port, start.elapsed().as_secs_f64() * 1000.0));
            break;
        }
    }
    let hops = match reached {
        Some((port, ms)) => vec![TracerouteHop {
            hop: 1,
            host: format!("{} (TCP/{})", resolved, port),
            rtt_ms: Some(ms),
            raw: format!(
                "Sistem traceroute bulunamadı; doğrudan TCP/{} erişimi {:.2} ms",
                port, ms
            ),
        }],
        None => vec![TracerouteHop {
            hop: 1,
            host: "*".to_string(),
            rtt_ms: None,
            raw: format!(
                "Sistem traceroute bulunamadı ve {} için TCP 443/80/22 yanıt vermedi.",
                resolved
            ),
        }],
    };
    Ok(TracerouteReport {
        target: target.to_string(),
        max_hops,
        method: "tcp-fallback".to_string(),
        hops,
    })
}

/// Sistem `tracert` veya `traceroute` çıktısındaki hop satırlarını ayrıştırır.
pub fn parse_traceroute_output(raw: &str) -> Vec<TracerouteHop> {
    let mut hops = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        let mut parts = trimmed.split_whitespace();
        let Some(first) = parts.next() else {
            continue;
        };
        let Ok(hop_num) = first.parse::<u32>() else {
            continue;
        };
        if hop_num == 0 || hop_num > 128 {
            continue;
        }
        let tokens: Vec<&str> = parts.collect();
        if tokens.is_empty() {
            continue;
        }
        // İlk IP/host token'ını ve ilk ms değerini bul
        let mut rtt_ms: Option<f64> = None;
        let mut host = "*".to_string();
        for (idx, tok) in tokens.iter().enumerate() {
            if rtt_ms.is_none() {
                if *tok == "ms" && idx > 0 {
                    let prev = tokens[idx - 1].trim_start_matches('<');
                    if let Ok(v) = prev.parse::<f64>() {
                        rtt_ms = Some(v);
                    }
                } else if let Some(num) = tok.strip_suffix("ms") {
                    if let Ok(v) = num.trim_start_matches('<').parse::<f64>() {
                        rtt_ms = Some(v);
                    }
                }
            }
            if host == "*" && tok.parse::<IpAddr>().is_ok() {
                host = tok.to_string();
            }
        }
        if host == "*" {
            if let Some(candidate) = tokens
                .iter()
                .find(|t| t.contains('.') && !t.ends_with("ms") && t.parse::<f64>().is_err())
            {
                host = candidate
                    .trim_matches(|c| c == '(' || c == ')' || c == '[' || c == ']')
                    .to_string();
            }
        }
        hops.push(TracerouteHop {
            hop: hop_num,
            host,
            rtt_ms,
            raw: trimmed.to_string(),
        });
    }
    hops
}

pub fn format_traceroute_report(report: &TracerouteReport) -> String {
    let mut out = format!(
        "Traceroute: {} (yöntem: {}, maks. hop: {})\n",
        report.target, report.method, report.max_hops
    );
    out.push_str(&format!(
        "{:<5} {:<24} {:<12} Detay\n",
        "Hop", "Host", "RTT"
    ));
    for h in &report.hops {
        let rtt = h
            .rtt_ms
            .map(|v| format!("{:.2} ms", v))
            .unwrap_or_else(|| "*".to_string());
        out.push_str(&format!(
            "{:<5} {:<24} {:<12} {}\n",
            h.hop, h.host, rtt, h.raw
        ));
    }
    out.trim_end().to_string()
}

fn resolve_first_ip(host: &str) -> Result<IpAddr> {
    if let Ok(ip) = host.parse::<IpAddr>() {
        return Ok(ip);
    }
    let addrs = (host, 80)
        .to_socket_addrs()
        .with_context(|| format!("Host çözümlenemedi: {}", host))?;
    addrs
        .map(|a| a.ip())
        .next()
        .ok_or_else(|| anyhow!("Host için IP adresi bulunamadı: {}", host))
}

// =========================================================================
// 2. SCAN (CIDR host + port tarayıcı)
// =========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanHostResult {
    pub ip: String,
    pub open_ports: Vec<u16>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanReport {
    pub cidr: String,
    pub ports_checked: Vec<u16>,
    pub hosts_scanned: usize,
    pub active_hosts: Vec<ScanHostResult>,
    pub elapsed_ms: u128,
}

/// CIDR aralığındaki IPv4 adreslerini sınırlı eşzamanlılıkla tarar.
pub async fn run_cidr_scan(
    cidr: &str,
    ports_spec: &str,
    timeout_ms: u64,
    concurrency: usize,
    max_hosts: usize,
) -> Result<ScanReport> {
    let info = run_subnet(cidr)?;
    let ports = parse_ports(ports_spec)?;
    let start_ip = info.network;
    let end_ip = info.broadcast;

    let start_u = u32::from(start_ip);
    let end_u = u32::from(end_ip);
    let first_u = if end_u > start_u + 1 {
        start_u + 1
    } else {
        start_u
    };
    let last_u = if end_u > start_u + 1 {
        end_u - 1
    } else {
        end_u
    };

    let limit = max_hosts.clamp(1, 4096);
    let mut ips = Vec::new();
    for v in first_u..=last_u {
        if ips.len() >= limit {
            break;
        }
        ips.push(std::net::Ipv4Addr::from(v));
    }

    let timeout = Duration::from_millis(timeout_ms.clamp(50, 10_000));
    let sem = Arc::new(Semaphore::new(concurrency.clamp(1, 512)));
    let started = Instant::now();
    let mut handles = Vec::with_capacity(ips.len() * ports.len());

    for ip in &ips {
        for &port in &ports {
            let sem_c = sem.clone();
            let ip_c = *ip;
            handles.push(tokio::spawn(async move {
                let _permit = sem_c.acquire().await.ok()?;
                let addr = SocketAddr::new(IpAddr::V4(ip_c), port);
                let ok = tokio::time::timeout(timeout, TokioTcpStream::connect(addr))
                    .await
                    .ok()?
                    .is_ok();
                if ok {
                    Some((ip_c, port))
                } else {
                    None
                }
            }));
        }
    }

    let mut found: std::collections::BTreeMap<std::net::Ipv4Addr, Vec<u16>> =
        std::collections::BTreeMap::new();
    for h in handles {
        if let Ok(Some((ip, port))) = h.await {
            found.entry(ip).or_default().push(port);
        }
    }

    let active_hosts = found
        .into_iter()
        .map(|(ip, mut open_ports)| {
            open_ports.sort_unstable();
            ScanHostResult {
                ip: ip.to_string(),
                open_ports,
            }
        })
        .collect();

    Ok(ScanReport {
        cidr: cidr.trim().to_string(),
        ports_checked: ports,
        hosts_scanned: ips.len(),
        active_hosts,
        elapsed_ms: started.elapsed().as_millis(),
    })
}

pub fn format_scan_report(report: &ScanReport) -> String {
    let ports_s: Vec<String> = report.ports_checked.iter().map(|p| p.to_string()).collect();
    let mut out = format!(
        "CIDR Tarama: {} | Portlar: {} | Taranan host: {} | Aktif: {} | Süre: {} ms\n",
        report.cidr,
        ports_s.join(","),
        report.hosts_scanned,
        report.active_hosts.len(),
        report.elapsed_ms
    );
    if report.active_hosts.is_empty() {
        out.push_str("Açık port bulunan host tespit edilmedi.");
    } else {
        for h in &report.active_hosts {
            let open_s: Vec<String> = h.open_ports.iter().map(|p| p.to_string()).collect();
            out.push_str(&format!(
                "  {} -> açık portlar: {}\n",
                h.ip,
                open_s.join(", ")
            ));
        }
    }
    out.trim_end().to_string()
}

// =========================================================================
// 3. SPEEDTEST
// =========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpeedtestReport {
    pub download_url: String,
    pub download_bytes: u64,
    pub download_ms: f64,
    pub download_mbps: f64,
    pub upload_url: Option<String>,
    pub upload_bytes: u64,
    pub upload_ms: Option<f64>,
    pub upload_mbps: Option<f64>,
}

/// İndirme ve isteğe bağlı yükleme hızını Mbps cinsinden ölçer.
pub async fn run_speedtest(
    download_url: &str,
    upload_url: Option<&str>,
    upload_bytes: usize,
) -> Result<SpeedtestReport> {
    let dl_url = download_url.trim();
    if dl_url.is_empty() {
        bail!("İndirme URL'si boş olamaz.");
    }
    let client = crate::tools::network::shared_http_client(true)?;

    let dl_start = Instant::now();
    let resp = client
        .get(dl_url)
        .timeout(Duration::from_secs(60))
        .send()
        .await
        .with_context(|| format!("İndirme testi bağlantısı başarısız: {}", dl_url))?;
    if !resp.status().is_success() {
        bail!("İndirme testi HTTP {} döndürdü.", resp.status());
    }
    let mut stream = resp.bytes_stream();
    let mut dl_total: u64 = 0;
    while let Some(chunk) = stream.next().await {
        let bytes = chunk.context("İndirme akışı kesildi")?;
        dl_total += bytes.len() as u64;
    }
    let dl_ms = dl_start.elapsed().as_secs_f64() * 1000.0;
    let dl_mbps = if dl_ms > 0.0 {
        (dl_total as f64 * 8.0) / (dl_ms / 1000.0) / 1_000_000.0
    } else {
        0.0
    };

    let (ul_url_out, ul_bytes_out, ul_ms, ul_mbps) =
        if let Some(u) = upload_url.map(str::trim).filter(|s| !s.is_empty()) {
            let size = upload_bytes.clamp(1024, 50 * 1024 * 1024);
            let payload = vec![0x5Au8; size];
            let ul_start = Instant::now();
            let ul_resp = client
                .post(u)
                .timeout(Duration::from_secs(60))
                .header("Content-Type", "application/octet-stream")
                .body(payload)
                .send()
                .await
                .with_context(|| format!("Yükleme testi bağlantısı başarısız: {}", u))?;
            if !ul_resp.status().is_success() {
                bail!("Yükleme testi HTTP {} döndürdü.", ul_resp.status());
            }
            let ms = ul_start.elapsed().as_secs_f64() * 1000.0;
            let mbps = if ms > 0.0 {
                (size as f64 * 8.0) / (ms / 1000.0) / 1_000_000.0
            } else {
                0.0
            };
            (Some(u.to_string()), size as u64, Some(ms), Some(mbps))
        } else {
            (None, 0, None, None)
        };

    Ok(SpeedtestReport {
        download_url: dl_url.to_string(),
        download_bytes: dl_total,
        download_ms: dl_ms,
        download_mbps: dl_mbps,
        upload_url: ul_url_out,
        upload_bytes: ul_bytes_out,
        upload_ms: ul_ms,
        upload_mbps: ul_mbps,
    })
}

pub fn format_speedtest_report(r: &SpeedtestReport) -> String {
    let mut out = format!(
        "İndirme : {:.2} Mbps ({} bayt, {:.1} ms)\n  URL   : {}\n",
        r.download_mbps, r.download_bytes, r.download_ms, r.download_url
    );
    if let (Some(u), Some(ms), Some(mbps)) = (&r.upload_url, r.upload_ms, r.upload_mbps) {
        out.push_str(&format!(
            "Yükleme : {:.2} Mbps ({} bayt, {:.1} ms)\n  URL   : {}",
            mbps, r.upload_bytes, ms, u
        ));
    }
    out.trim_end().to_string()
}

// =========================================================================
// 4. MAIL-CHECK (MX, SPF, DKIM, DMARC)
// =========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MailCheckReport {
    pub domain: String,
    pub mx: Vec<String>,
    pub spf: Vec<String>,
    pub dmarc: Vec<String>,
    pub dkim_selector: Option<String>,
    pub dkim: Vec<String>,
    pub issues: Vec<String>,
}

/// Bir alan adının e-posta DNS kayıtlarını (MX, SPF, DMARC, opsiyonel DKIM) denetler.
pub fn run_mail_check(
    domain: &str,
    dkim_selector: Option<&str>,
    dns_server: Option<&str>,
) -> Result<MailCheckReport> {
    let domain = domain.trim().trim_end_matches('.');
    if domain.is_empty() {
        bail!("Alan adı boş olamaz.");
    }

    let mx = run_dns(domain, DnsRecordType::Mx, dns_server)
        .unwrap_or_default()
        .into_iter()
        .map(|r| r.value)
        .collect::<Vec<_>>();

    let spf = run_dns(domain, DnsRecordType::Txt, dns_server)
        .unwrap_or_default()
        .into_iter()
        .map(|r| r.value)
        .filter(|v| v.to_ascii_lowercase().contains("v=spf1"))
        .collect::<Vec<_>>();

    let dmarc_domain = format!("_dmarc.{}", domain);
    let dmarc = run_dns(&dmarc_domain, DnsRecordType::Txt, dns_server)
        .unwrap_or_default()
        .into_iter()
        .map(|r| r.value)
        .filter(|v| v.to_ascii_lowercase().contains("v=dmarc1"))
        .collect::<Vec<_>>();

    let selector = dkim_selector
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string());
    let dkim = if let Some(sel) = &selector {
        let dkim_domain = format!("{}._domainkey.{}", sel, domain);
        run_dns(&dkim_domain, DnsRecordType::Txt, dns_server)
            .unwrap_or_default()
            .into_iter()
            .map(|r| r.value)
            .collect()
    } else {
        Vec::new()
    };

    let issues = evaluate_mail_issues(&mx, &spf, &dmarc, selector.as_deref(), &dkim);
    Ok(MailCheckReport {
        domain: domain.to_string(),
        mx,
        spf,
        dmarc,
        dkim_selector: selector,
        dkim,
        issues,
    })
}

/// Ayrıştırılmış MX/SPF/DMARC/DKIM kayıtlarındaki yapılandırma sorunlarını raporlar.
pub fn evaluate_mail_issues(
    mx: &[String],
    spf: &[String],
    dmarc: &[String],
    selector: Option<&str>,
    dkim: &[String],
) -> Vec<String> {
    let mut issues = Vec::new();
    if mx.is_empty() {
        issues.push("MX kaydı bulunamadı.".to_string());
    }
    if spf.is_empty() {
        issues.push("SPF (v=spf1) TXT kaydı bulunamadı.".to_string());
    } else if spf.len() > 1 {
        issues
            .push("Birden fazla SPF kaydı mevcut (RFC 7208'e göre yalnızca 1 olmalı).".to_string());
    }
    if dmarc.is_empty() {
        issues.push("DMARC (_dmarc) TXT kaydı bulunamadı.".to_string());
    }
    if let Some(sel) = selector {
        if dkim.is_empty() {
            issues.push(format!(
                "DKIM seçicisi '{}' için TXT kaydı bulunamadı.",
                sel
            ));
        }
    }
    issues
}

pub fn format_mail_check_report(r: &MailCheckReport) -> String {
    let mut out = format!("E-posta DNS Kontrolü: {}\n", r.domain);
    out.push_str(&format!(
        "MX ({}): {}\n",
        r.mx.len(),
        if r.mx.is_empty() {
            "yok".to_string()
        } else {
            r.mx.join(", ")
        }
    ));
    out.push_str(&format!(
        "SPF ({}): {}\n",
        r.spf.len(),
        if r.spf.is_empty() {
            "yok".to_string()
        } else {
            r.spf.join(" | ")
        }
    ));
    out.push_str(&format!(
        "DMARC ({}): {}\n",
        r.dmarc.len(),
        if r.dmarc.is_empty() {
            "yok".to_string()
        } else {
            r.dmarc.join(" | ")
        }
    ));
    if let Some(sel) = &r.dkim_selector {
        out.push_str(&format!(
            "DKIM [{}] ({}): {}\n",
            sel,
            r.dkim.len(),
            if r.dkim.is_empty() {
                "yok".to_string()
            } else {
                r.dkim.join(" | ")
            }
        ));
    }
    if r.issues.is_empty() {
        out.push_str("Durum: ✓ Temel e-posta DNS kontrolleri başarılı.");
    } else {
        out.push_str("Uyarılar:\n");
        for issue in &r.issues {
            out.push_str(&format!("  - {}\n", issue));
        }
    }
    out.trim_end().to_string()
}

// =========================================================================
// 5. PROXY (Basit HTTP istek/yanıt loglayıcı geliştirici proxy)
// =========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProxyLogEntry {
    pub index: usize,
    pub method: String,
    pub target_url: String,
    pub status: u16,
    pub elapsed_ms: u128,
    pub bytes: usize,
}

/// Yerel HTTP ters proxy (reverse proxy) başlatır ve her istek/yanıtı geri çağrımla loglar.
pub async fn run_http_proxy<F>(
    bind: &str,
    port: u16,
    upstream: &str,
    max_requests: usize,
    mut shutdown: watch::Receiver<bool>,
    on_log: F,
) -> Result<Vec<ProxyLogEntry>>
where
    F: Fn(&ProxyLogEntry) + Send + Sync + 'static,
{
    let upstream_base = upstream.trim().trim_end_matches('/').to_string();
    if !(upstream_base.starts_with("http://") || upstream_base.starts_with("https://")) {
        bail!("Upstream URL http:// veya https:// ile başlamalıdır.");
    }
    let addr = format!("{}:{}", bind.trim(), port);
    let listener = TcpListener::bind(&addr)
        .await
        .with_context(|| format!("Proxy {} adresinde başlatılamadı", addr))?;
    let client = crate::tools::network::shared_http_client(false)?;
    let mut logs = Vec::new();
    let mut count = 0usize;

    loop {
        if max_requests > 0 && count >= max_requests {
            break;
        }
        let accepted = tokio::select! {
            res = listener.accept() => res?,
            _ = shutdown.changed() => {
                if *shutdown.borrow() {
                    break;
                }
                continue;
            }
        };
        let (mut stream, _) = accepted;
        count += 1;
        let idx = count;
        let mut buf = vec![0u8; 64 * 1024];
        let n = match tokio::time::timeout(Duration::from_secs(10), stream.read(&mut buf)).await {
            Ok(Ok(n)) if n > 0 => n,
            _ => continue,
        };
        let raw_req = &buf[..n];
        let header_end = raw_req
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .unwrap_or(raw_req.len());
        let header_str = String::from_utf8_lossy(&raw_req[..header_end]);
        let body_bytes = if header_end + 4 <= raw_req.len() {
            raw_req[header_end + 4..].to_vec()
        } else {
            Vec::new()
        };
        let mut lines = header_str.lines();
        let Some(req_line) = lines.next() else {
            continue;
        };
        let mut parts = req_line.split_whitespace();
        let method_str = parts.next().unwrap_or("GET");
        let path = parts.next().unwrap_or("/");
        let target_url = if path.starts_with("http://") || path.starts_with("https://") {
            path.to_string()
        } else {
            format!("{}{}", upstream_base, path)
        };
        let method =
            reqwest::Method::from_bytes(method_str.as_bytes()).unwrap_or(reqwest::Method::GET);

        let mut req_builder = client
            .request(method, &target_url)
            .timeout(Duration::from_secs(30));
        let skip_headers: HashSet<&str> = ["host", "connection", "content-length"]
            .into_iter()
            .collect();
        for hline in lines {
            if let Some((k, v)) = hline.split_once(':') {
                let kl = k.trim().to_ascii_lowercase();
                if !skip_headers.contains(kl.as_str()) {
                    req_builder = req_builder.header(k.trim(), v.trim());
                }
            }
        }
        if !body_bytes.is_empty() {
            req_builder = req_builder.body(body_bytes);
        }

        let started = Instant::now();
        let entry = match req_builder.send().await {
            Ok(resp) => {
                let status = resp.status();
                let mut resp_headers = String::new();
                for (k, v) in resp.headers() {
                    let kl = k.as_str().to_ascii_lowercase();
                    if kl == "transfer-encoding" || kl == "connection" || kl == "content-length" {
                        continue;
                    }
                    if let Ok(vs) = v.to_str() {
                        resp_headers.push_str(&format!("{}: {}\r\n", k.as_str(), vs));
                    }
                }
                let rbytes = resp.bytes().await.unwrap_or_default();
                let head = format!(
                    "HTTP/1.1 {} {}\r\n{}Content-Length: {}\r\nConnection: close\r\n\r\n",
                    status.as_u16(),
                    status.canonical_reason().unwrap_or(""),
                    resp_headers,
                    rbytes.len()
                );
                let _ = stream.write_all(head.as_bytes()).await;
                let _ = stream.write_all(&rbytes).await;
                ProxyLogEntry {
                    index: idx,
                    method: method_str.to_string(),
                    target_url,
                    status: status.as_u16(),
                    elapsed_ms: started.elapsed().as_millis(),
                    bytes: rbytes.len(),
                }
            }
            Err(e) => {
                let msg = format!("Bad Gateway: {}", e);
                let head = format!(
                    "HTTP/1.1 502 Bad Gateway\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    msg.len(),
                    msg
                );
                let _ = stream.write_all(head.as_bytes()).await;
                ProxyLogEntry {
                    index: idx,
                    method: method_str.to_string(),
                    target_url,
                    status: 502,
                    elapsed_ms: started.elapsed().as_millis(),
                    bytes: msg.len(),
                }
            }
        };
        on_log(&entry);
        logs.push(entry);
    }

    Ok(logs)
}

// =========================================================================
// 6. GRAPHQL
// =========================================================================

pub const GRAPHQL_INTROSPECTION_QUERY: &str = r#"query IntrospectionQuery {
  __schema {
    queryType { name }
    mutationType { name }
    subscriptionType { name }
    types {
      kind
      name
      description
      fields(includeDeprecated: true) {
        name
        description
      }
    }
  }
}"#;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphqlResponse {
    pub status: u16,
    pub elapsed_ms: u128,
    pub body: Value,
}

/// GraphQL sorgusu veya şema introspection isteği gönderir.
pub async fn run_graphql(
    endpoint: &str,
    query: &str,
    variables_json: Option<&str>,
    headers: &[String],
    introspect: bool,
) -> Result<GraphqlResponse> {
    let url = endpoint.trim();
    if url.is_empty() {
        bail!("GraphQL endpoint URL boş olamaz.");
    }
    let final_query = if introspect {
        GRAPHQL_INTROSPECTION_QUERY
    } else {
        query.trim()
    };
    if final_query.is_empty() {
        bail!("GraphQL sorgusu boş olamaz (veya --introspect kullanın).");
    }

    let variables: Value = match variables_json.map(str::trim).filter(|s| !s.is_empty()) {
        Some(v) => serde_json::from_str(v)
            .map_err(|e| anyhow!("GraphQL variables JSON geçersiz: {}", e))?,
        None => json!({}),
    };

    let client = crate::tools::network::shared_http_client(true)?;
    let mut req = client
        .post(url)
        .timeout(Duration::from_secs(30))
        .header("Content-Type", "application/json")
        .json(&json!({
            "query": final_query,
            "variables": variables,
        }));
    for h in headers {
        if let Some((k, v)) = h.split_once(':') {
            req = req.header(k.trim(), v.trim());
        }
    }

    let started = Instant::now();
    let resp = req
        .send()
        .await
        .with_context(|| format!("GraphQL sunucusuna bağlanılamadı: {}", url))?;
    let status = resp.status().as_u16();
    let text = resp.text().await?;
    let body: Value = serde_json::from_str(&text).unwrap_or_else(|_| json!({ "raw": text }));

    Ok(GraphqlResponse {
        status,
        elapsed_ms: started.elapsed().as_millis(),
        body,
    })
}
