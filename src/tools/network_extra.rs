use anyhow::Result;
use std::fs;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpStream, ToSocketAddrs, UdpSocket};
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::watch;

use crate::tools::devtools::format_unix_utc;
use crate::tools::files::format_bytes;

// ---------- SSL / TLS Sertifika Kontrolü ----------

#[derive(Debug, Clone)]
pub struct TlsCertInfo {
    pub host: String,
    pub port: u16,
    pub subject: String,
    pub issuer: String,
    pub not_before: String,
    pub not_after: String,
    pub days_remaining: i64,
    pub serial: String,
}

pub fn run_tls_check(host: &str, port: u16) -> Result<TlsCertInfo> {
    let host = host.trim();
    if host.is_empty() {
        anyhow::bail!("Lütfen geçerli bir alan adı girin.");
    }
    let addr = format!("{}:{}", host, port)
        .to_socket_addrs()?
        .next()
        .ok_or_else(|| anyhow::anyhow!("Host çözümlenemedi: {}", host))?;

    let stream = TcpStream::connect_timeout(&addr, Duration::from_secs(5))?;
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    stream.set_write_timeout(Some(Duration::from_secs(5)))?;

    let connector = native_tls::TlsConnector::new()?;
    let tls_stream = connector
        .connect(host, stream)
        .map_err(|e| anyhow::anyhow!("TLS el sıkışması başarısız: {}", e))?;

    let peer_cert = tls_stream
        .peer_certificate()?
        .ok_or_else(|| anyhow::anyhow!("Sunucu sertifika döndürmedi."))?;
    let der = peer_cert.to_der()?;

    let (_, cert) = x509_parser::parse_x509_certificate(&der)
        .map_err(|e| anyhow::anyhow!("X.509 sertifika çözümlenemedi: {}", e))?;

    let not_before_ts = cert.validity().not_before.timestamp();
    let not_after_ts = cert.validity().not_after.timestamp();
    let now_ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    let days_remaining = (not_after_ts - now_ts) / 86_400;

    Ok(TlsCertInfo {
        host: host.to_string(),
        port,
        subject: cert.subject().to_string(),
        issuer: cert.issuer().to_string(),
        not_before: format!("{} UTC", format_unix_utc(not_before_ts)),
        not_after: format!("{} UTC", format_unix_utc(not_after_ts)),
        days_remaining,
        serial: cert.raw_serial_as_string(),
    })
}

pub fn format_tls_report(info: &TlsCertInfo) -> String {
    let status = if info.days_remaining < 0 {
        format!("SÜRESİ DOLMUŞ ({} gün önce)", -info.days_remaining)
    } else if info.days_remaining <= 14 {
        format!("YAKINDA DOLUYOR ({} gün kaldı)", info.days_remaining)
    } else {
        format!("Geçerli ({} gün kaldı)", info.days_remaining)
    };
    format!(
        "Hedef      : {}:{}\nDurum      : {}\nSubject    : {}\nIssuer     : {}\nBaşlangıç  : {}\nBitiş      : {}\nSeri No    : {}",
        info.host,
        info.port,
        status,
        info.subject,
        info.issuer,
        info.not_before,
        info.not_after,
        info.serial
    )
}

// ---------- HTTP Başlık & Yönlendirme İnceleyici ----------

#[derive(Debug, Clone)]
pub struct RedirectHop {
    pub url: String,
    pub status: u16,
    pub status_display: String,
    pub elapsed_ms: u128,
    pub location: Option<String>,
    pub headers: Vec<(String, String)>,
}

#[derive(Debug, Clone)]
pub struct HeadersReport {
    pub hops: Vec<RedirectHop>,
    pub security_notes: Vec<String>,
}

pub async fn run_headers_inspect(url: &str, max_redirects: usize) -> Result<HeadersReport> {
    let client = crate::tools::network::shared_http_client(false)?;

    let mut current_url = url.trim().to_string();
    if current_url.is_empty() {
        anyhow::bail!("Lütfen geçerli bir URL girin.");
    }
    let mut hops = Vec::new();
    let max_hops = max_redirects.clamp(1, 20);

    for _ in 0..max_hops {
        let start = Instant::now();
        let resp = client
            .get(&current_url)
            .timeout(Duration::from_secs(10))
            .send()
            .await?;
        let elapsed_ms = start.elapsed().as_millis();
        let status = resp.status();
        let status_code = status.as_u16();
        let status_display = status.to_string();

        let mut headers = Vec::new();
        let mut location = None;
        for (name, value) in resp.headers() {
            let val = value.to_str().unwrap_or("<ikili>").to_string();
            if name.as_str().eq_ignore_ascii_case("location") {
                location = Some(val.clone());
            }
            headers.push((name.to_string(), val));
        }

        let next_url = if status.is_redirection() {
            location.as_ref().and_then(|loc| {
                reqwest::Url::parse(&current_url)
                    .ok()
                    .and_then(|base| base.join(loc).ok())
                    .map(|u| u.to_string())
            })
        } else {
            None
        };

        hops.push(RedirectHop {
            url: current_url.clone(),
            status: status_code,
            status_display,
            elapsed_ms,
            location,
            headers,
        });

        match next_url {
            Some(next) => current_url = next,
            None => break,
        }
    }

    let security_keys = [
        "strict-transport-security",
        "content-security-policy",
        "x-frame-options",
        "x-content-type-options",
        "referrer-policy",
        "access-control-allow-origin",
    ];
    let mut security_notes = Vec::new();
    if let Some(last) = hops.last() {
        for key in security_keys {
            if let Some((_, val)) = last
                .headers
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(key))
            {
                security_notes.push(format!("✓ {}: {}", key, val));
            } else {
                security_notes.push(format!("– {}: (yok)", key));
            }
        }
    }

    Ok(HeadersReport {
        hops,
        security_notes,
    })
}

pub fn format_headers_report(report: &HeadersReport) -> String {
    let mut lines = Vec::new();
    for (idx, hop) in report.hops.iter().enumerate() {
        lines.push(format!(
            "[{}] {}  ->  {} ({} ms)",
            idx + 1,
            hop.url,
            hop.status_display,
            hop.elapsed_ms
        ));
        if let Some(loc) = &hop.location {
            lines.push(format!("    Location: {}", loc));
        }
        if idx + 1 == report.hops.len() {
            lines.push("    Yanıt Başlıkları:".to_string());
            for (k, v) in &hop.headers {
                lines.push(format!("      {}: {}", k, v));
            }
        }
    }
    if !report.security_notes.is_empty() {
        lines.push("\nGüvenlik Başlıkları Özeti:".to_string());
        for note in &report.security_notes {
            lines.push(format!("  {}", note));
        }
    }
    lines.join("\n")
}

// ---------- Yerel IP & Ağ Arayüzleri ----------

#[derive(Debug, Clone)]
pub struct IpReport {
    pub local_ip: Option<String>,
    pub public_ip: Option<String>,
    pub interfaces: Vec<String>,
}

pub async fn run_ip_info(include_public: bool) -> Result<IpReport> {
    let local_ip = UdpSocket::bind("0.0.0.0:0")
        .and_then(|sock| {
            sock.connect("8.8.8.8:80")?;
            sock.local_addr()
        })
        .ok()
        .map(|addr| addr.ip().to_string());

    let mut interfaces = Vec::new();
    let networks = sysinfo::Networks::new_with_refreshed_list();
    for (name, data) in &networks {
        let mac = data.mac_address().to_string();
        let rx = format_bytes(data.total_received());
        let tx = format_bytes(data.total_transmitted());
        let ips: Vec<String> = data
            .ip_networks()
            .iter()
            .map(|n| format!("{}/{}", n.addr, n.prefix))
            .collect();
        let ip_text = if ips.is_empty() {
            "-".to_string()
        } else {
            ips.join(", ")
        };
        interfaces.push(format!(
            "{} | MAC: {} | IP: {} | RX: {} / TX: {}",
            name, mac, ip_text, rx, tx
        ));
    }
    interfaces.sort();

    let public_ip = if include_public {
        let client = crate::tools::network::shared_http_client(true)?;
        match client
            .get("https://api.ipify.org")
            .timeout(Duration::from_secs(5))
            .send()
            .await
        {
            Ok(resp) if resp.status().is_success() => {
                Some(resp.text().await.unwrap_or_default().trim().to_string())
            }
            _ => None,
        }
    } else {
        None
    };

    Ok(IpReport {
        local_ip,
        public_ip,
        interfaces,
    })
}

pub fn format_ip_report(report: &IpReport) -> String {
    let mut lines = Vec::new();
    lines.push(format!(
        "Varsayılan Yerel IP : {}",
        report.local_ip.as_deref().unwrap_or("bulunamadı")
    ));
    if let Some(pub_ip) = &report.public_ip {
        lines.push(format!("Genel (Public) IP   : {}", pub_ip));
    }
    lines.push("\nAğ Arayüzleri:".to_string());
    if report.interfaces.is_empty() {
        lines.push("  (arayüz bulunamadı)".to_string());
    } else {
        for iface in &report.interfaces {
            lines.push(format!("  - {}", iface));
        }
    }
    lines.join("\n")
}

// ---------- CIDR / Alt Ağ Hesaplayıcı (IPv4) ----------

#[derive(Debug, Clone)]
pub struct SubnetInfo {
    pub cidr: String,
    pub network: Ipv4Addr,
    pub broadcast: Ipv4Addr,
    pub netmask: Ipv4Addr,
    pub wildcard: Ipv4Addr,
    pub first_usable: Ipv4Addr,
    pub last_usable: Ipv4Addr,
    pub total_addresses: u64,
    pub usable_hosts: u64,
    pub prefix: u8,
}

pub fn run_subnet(cidr: &str) -> Result<SubnetInfo> {
    let trimmed = cidr.trim();
    let (ip_str, prefix_str) = trimmed
        .split_once('/')
        .ok_or_else(|| anyhow::anyhow!("Geçersiz CIDR biçimi. Beklenen: 192.168.1.0/24"))?;
    let ip: Ipv4Addr = ip_str
        .trim()
        .parse()
        .map_err(|_| anyhow::anyhow!("Geçersiz IPv4 adresi: {}", ip_str.trim()))?;
    let prefix: u8 = prefix_str
        .trim()
        .parse()
        .map_err(|_| anyhow::anyhow!("Geçersiz prefix uzunluğu: {}", prefix_str.trim()))?;
    if prefix > 32 {
        anyhow::bail!("Prefix uzunluğu 0-32 aralığında olmalıdır.");
    }

    let ip_u32 = u32::from(ip);
    let mask_u32 = if prefix == 0 {
        0
    } else {
        u32::MAX << (32 - prefix)
    };
    let wildcard_u32 = !mask_u32;
    let net_u32 = ip_u32 & mask_u32;
    let bcast_u32 = net_u32 | wildcard_u32;
    let total = 1u64 << (32 - prefix);

    let (first_u32, last_u32, usable) = match prefix {
        32 => (net_u32, net_u32, 1),
        31 => (net_u32, bcast_u32, 2),
        _ => (net_u32 + 1, bcast_u32 - 1, total - 2),
    };

    Ok(SubnetInfo {
        cidr: format!("{}/{}", Ipv4Addr::from(net_u32), prefix),
        network: Ipv4Addr::from(net_u32),
        broadcast: Ipv4Addr::from(bcast_u32),
        netmask: Ipv4Addr::from(mask_u32),
        wildcard: Ipv4Addr::from(wildcard_u32),
        first_usable: Ipv4Addr::from(first_u32),
        last_usable: Ipv4Addr::from(last_u32),
        total_addresses: total,
        usable_hosts: usable,
        prefix,
    })
}

pub fn format_subnet_report(info: &SubnetInfo) -> String {
    format!(
        "CIDR                 : {}\nAğ Adresi (Network)  : {}\nBroadcast Adresi     : {}\nAlt Ağ Maskesi       : {}\nWildcard Maskesi     : {}\nİlk Kullanılabilir   : {}\nSon Kullanılabilir   : {}\nToplam Adres         : {}\nKullanılabilir Host  : {}",
        info.cidr,
        info.network,
        info.broadcast,
        info.netmask,
        info.wildcard,
        info.first_usable,
        info.last_usable,
        info.total_addresses,
        info.usable_hosts
    )
}

// ---------- WHOIS Sorgulama (TCP 43 + IANA yönlendirmesi) ----------

pub fn run_whois(query: &str, server: Option<&str>) -> Result<String> {
    let query = query.trim();
    if query.is_empty() {
        anyhow::bail!("Lütfen bir alan adı veya IP adresi girin.");
    }

    if let Some(srv) = server.map(str::trim).filter(|s| !s.is_empty()) {
        return whois_query_server(srv, query);
    }

    let iana_response = whois_query_server("whois.iana.org", query)?;
    let referral = iana_response.lines().find_map(|line| {
        let lower = line.to_ascii_lowercase();
        if lower.starts_with("refer:") || lower.starts_with("whois:") {
            line.split_once(':')
                .map(|(_, v)| v.trim().to_string())
                .filter(|v| !v.is_empty())
        } else {
            None
        }
    });

    match referral {
        Some(ref_srv) => {
            let detailed = whois_query_server(&ref_srv, query)?;
            Ok(format!("[Sunucu: {}]\n\n{}", ref_srv, detailed))
        }
        None => Ok(format!("[Sunucu: whois.iana.org]\n\n{}", iana_response)),
    }
}

fn whois_query_server(server: &str, query: &str) -> Result<String> {
    let target = if server.contains(':') {
        server.to_string()
    } else {
        format!("{}:43", server)
    };
    let addr = target
        .to_socket_addrs()?
        .next()
        .ok_or_else(|| anyhow::anyhow!("WHOIS sunucusu çözümlenemedi: {}", target))?;

    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(5))?;
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    stream.set_write_timeout(Some(Duration::from_secs(5)))?;

    stream.write_all(format!("{}\r\n", query).as_bytes())?;
    let mut response = String::new();
    let _ = stream.read_to_string(&mut response);
    if response.trim().is_empty() {
        anyhow::bail!("{} boş yanıt döndürdü.", target);
    }
    Ok(response)
}

// ---------- Hızlı Yerel Statik HTTP Sunucusu ----------

fn guess_mime(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("html" | "htm") => "text/html; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("js" | "mjs") => "application/javascript; charset=utf-8",
        Some("json") => "application/json; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("ico") => "image/x-icon",
        Some("txt" | "md" | "log" | "rs" | "toml" | "yaml" | "yml" | "csv") => {
            "text/plain; charset=utf-8"
        }
        Some("wasm") => "application/wasm",
        Some("pdf") => "application/pdf",
        _ => "application/octet-stream",
    }
}

fn safe_join(root: &Path, req_path: &str) -> Option<PathBuf> {
    let decoded = crate::tools::devtools::url_decode(req_path).ok()?;
    let trimmed = decoded.split('?').next().unwrap_or("");
    let mut target = root.to_path_buf();
    for comp in Path::new(trimmed).components() {
        match comp {
            Component::Normal(part) => target.push(part),
            Component::RootDir | Component::CurDir => {}
            Component::ParentDir | Component::Prefix(_) => return None,
        }
    }
    Some(target)
}

pub async fn run_serve(
    root: PathBuf,
    bind_addr: &str,
    port: u16,
    mut stop_rx: watch::Receiver<bool>,
    on_log: impl Fn(String) + Send + Sync + 'static,
) -> Result<()> {
    if !root.exists() || !root.is_dir() {
        anyhow::bail!("Sunulacak dizin bulunamadı: {}", root.display());
    }
    let addr = format!("{}:{}", bind_addr.trim(), port);
    let listener = TcpListener::bind(&addr).await?;
    on_log(format!(
        "Sunucu başlatıldı: http://{} (dizin: {})",
        addr,
        root.display()
    ));

    loop {
        tokio::select! {
            changed = stop_rx.changed() => {
                if changed.is_err() || *stop_rx.borrow() {
                    on_log("Sunucu durduruldu.".to_string());
                    break;
                }
            }
            accepted = listener.accept() => {
                let (mut socket, peer) = accepted?;
                let root = root.clone();
                let mut buf = [0u8; 4096];
                let n = socket.read(&mut buf).await.unwrap_or(0);
                if n == 0 {
                    continue;
                }
                let req_text = String::from_utf8_lossy(&buf[..n]);
                let first_line = req_text.lines().next().unwrap_or("");
                let mut parts = first_line.split_whitespace();
                let method = parts.next().unwrap_or("GET");
                let raw_path = parts.next().unwrap_or("/");

                let (status, content_type, body) = if method != "GET" && method != "HEAD" {
                    (
                        "405 Method Not Allowed",
                        "text/plain; charset=utf-8",
                        b"Sadece GET/HEAD desteklenir".to_vec(),
                    )
                } else if let Some(target) = safe_join(&root, raw_path) {
                    if target.is_file() {
                        match fs::read(&target) {
                            Ok(bytes) => ("200 OK", guess_mime(&target), bytes),
                            Err(_) => (
                                "500 Internal Server Error",
                                "text/plain; charset=utf-8",
                                b"Dosya okunamadi".to_vec(),
                            ),
                        }
                    } else if target.is_dir() {
                        let index_html = target.join("index.html");
                        if index_html.is_file() {
                            match fs::read(&index_html) {
                                Ok(bytes) => ("200 OK", "text/html; charset=utf-8", bytes),
                                Err(_) => (
                                    "500 Internal Server Error",
                                    "text/plain; charset=utf-8",
                                    b"index.html okunamadi".to_vec(),
                                ),
                            }
                        } else {
                            let html = build_dir_listing(&target, raw_path);
                            ("200 OK", "text/html; charset=utf-8", html.into_bytes())
                        }
                    } else {
                        (
                            "404 Not Found",
                            "text/plain; charset=utf-8",
                            b"Bulunamadi".to_vec(),
                        )
                    }
                } else {
                    (
                        "403 Forbidden",
                        "text/plain; charset=utf-8",
                        b"Erisim reddedildi".to_vec(),
                    )
                };

                on_log(format!("{} {} {} -> {}", peer, method, raw_path, status));
                let header = format!(
                    "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    status,
                    content_type,
                    body.len()
                );
                let _ = socket.write_all(header.as_bytes()).await;
                if method != "HEAD" {
                    let _ = socket.write_all(&body).await;
                }
            }
        }
    }
    Ok(())
}

fn build_dir_listing(dir: &Path, req_path: &str) -> String {
    let base = if req_path.ends_with('/') {
        req_path.to_string()
    } else {
        format!("{}/", req_path)
    };
    let mut items = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
            let display = if is_dir {
                format!("{}/", name)
            } else {
                name.clone()
            };
            let href = format!("{}{}", base, display);
            items.push(format!("<li><a href=\"{}\">{}</a></li>", href, display));
        }
    }
    items.sort();
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>{}</title></head><body><h2>{}</h2><ul>{}</ul></body></html>",
        req_path,
        req_path,
        items.join("")
    )
}
