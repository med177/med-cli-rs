use anyhow::Result;
use clap::ValueEnum;
use futures_util::StreamExt;
use std::collections::HashMap;
use std::fs;
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use tokio::sync::Semaphore;

/// Paylaşılan `reqwest::Client` havuzu (TCP keep-alive ve TLS oturumlarını yeniden kullanır).
/// Farklı Tokio çalışma zamanları arasında bayat reactor/IOCP tanıtıcısı oluşmaması için
/// istemciler `(follow_redirects, runtime_id)` anahtarıyla ayrılır.
pub fn shared_http_client(follow_redirects: bool) -> Result<reqwest::Client> {
    type ClientPoolKey = (bool, Option<tokio::runtime::Id>);
    static POOL: OnceLock<Mutex<HashMap<ClientPoolKey, reqwest::Client>>> = OnceLock::new();

    let rt_id = tokio::runtime::Handle::try_current().ok().map(|h| h.id());
    let key = (follow_redirects, rt_id);
    let pool = POOL.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = pool.lock() {
        if let Some(client) = guard.get(&key) {
            return Ok(client.clone());
        }
    }

    let mut builder = reqwest::Client::builder();
    if !follow_redirects {
        builder = builder.redirect(reqwest::redirect::Policy::none());
    }
    let client = builder
        .build()
        .map_err(|e| anyhow::anyhow!("HTTP istemcisi oluşturulamadı: {}", e))?;

    if let Ok(mut guard) = pool.lock() {
        return Ok(guard.entry(key).or_insert_with(|| client.clone()).clone());
    }
    Ok(client)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum HttpMethod {
    Get,
    Post,
    Put,
    Delete,
}

impl HttpMethod {
    pub fn as_str(&self) -> &'static str {
        match self {
            HttpMethod::Get => "GET",
            HttpMethod::Post => "POST",
            HttpMethod::Put => "PUT",
            HttpMethod::Delete => "DELETE",
        }
    }
}

#[derive(Debug, Clone)]
pub struct RequestResponse {
    pub status: u16,
    pub status_display: String,
    pub body: String,
}

pub async fn run_request(
    url: &str,
    method: HttpMethod,
    body: Option<String>,
    headers: Vec<String>,
) -> Result<RequestResponse> {
    let client = shared_http_client(true)?;
    let mut request = match method {
        HttpMethod::Get => client.get(url),
        HttpMethod::Post => client.post(url),
        HttpMethod::Put => client.put(url),
        HttpMethod::Delete => client.delete(url),
    };

    let mut has_content_type = false;
    for h in headers {
        let trimmed = h.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut parts = trimmed.splitn(2, ':');
        if let (Some(key), Some(value)) = (parts.next(), parts.next()) {
            let key = key.trim();
            if key.eq_ignore_ascii_case("content-type") {
                has_content_type = true;
            }
            request = request.header(key, value.trim());
        }
    }

    if let Some(b) = body {
        if !has_content_type {
            request = request.header("Content-Type", "application/json");
        }
        request = request.body(b);
    }

    let response = request.send().await?;
    let status = response.status();
    let status_display = status.to_string();
    let status_code = status.as_u16();
    let body = response.text().await.unwrap_or_default();

    Ok(RequestResponse {
        status: status_code,
        status_display,
        body,
    })
}

pub fn run_ping(host: &str, count: u32) -> Result<Vec<String>> {
    let mut lines = Vec::new();
    run_ping_with_callback(host, count, |line| lines.push(line))?;
    Ok(lines)
}

pub fn run_ping_with_callback(
    host: &str,
    count: u32,
    mut on_line: impl FnMut(String),
) -> Result<()> {
    let addr = (host, 0u16)
        .to_socket_addrs()?
        .next()
        .ok_or_else(|| anyhow::anyhow!("Host çözümlenemedi: {}", host))?
        .ip();

    let timeout = Some(Duration::from_secs(1));
    for i in 1..=count {
        match ping::ping(addr, timeout, None, None, None, None) {
            Ok(()) => on_line(format!("Yanıt {} adresinden alındı", addr)),
            Err(e) => on_line(format!("İstek {} başarısız: {}", i, e)),
        }
    }
    Ok(())
}

// ---------- Port Kontrolü ----------

#[derive(Debug, Clone)]
pub struct PortStatus {
    pub port: u16,
    pub open: bool,
}

/// Virgül ve aralık destekli port listesini çözer (ör. "22,80,443,8000-8005").
pub fn parse_ports(spec: &str) -> Result<Vec<u16>> {
    let mut ports = Vec::new();
    for part in spec.split(',') {
        let trimmed = part.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some((start_s, end_s)) = trimmed.split_once('-') {
            let start: u16 = start_s
                .trim()
                .parse()
                .map_err(|_| anyhow::anyhow!("Geçersiz başlangıç portu: {}", start_s.trim()))?;
            let end: u16 = end_s
                .trim()
                .parse()
                .map_err(|_| anyhow::anyhow!("Geçersiz bitiş portu: {}", end_s.trim()))?;
            if start == 0 || end == 0 || start > end {
                anyhow::bail!("Geçersiz port aralığı: {}", trimmed);
            }
            if u32::from(end - start) + 1 > 1024 {
                anyhow::bail!("Tek seferde en fazla 1024 port taranabilir: {}", trimmed);
            }
            for p in start..=end {
                ports.push(p);
            }
        } else {
            let port: u16 = trimmed
                .parse()
                .map_err(|_| anyhow::anyhow!("Geçersiz port: {}", trimmed))?;
            if port == 0 {
                anyhow::bail!("Port numarası 1-65535 aralığında olmalıdır.");
            }
            ports.push(port);
        }
    }

    ports.sort_unstable();
    ports.dedup();

    if ports.is_empty() {
        anyhow::bail!("En az bir geçerli port belirtin (ör. 80,443 veya 8000-8005).");
    }
    Ok(ports)
}

/// Belirtilen portları `Semaphore(64)` sınırlı eşzamanlılıkla asenkron tarar.
pub async fn run_port_check_async(
    host: &str,
    ports_spec: &str,
    timeout_ms: u64,
) -> Result<Vec<PortStatus>> {
    let ports = parse_ports(ports_spec)?;
    let ip = (host, 0u16)
        .to_socket_addrs()?
        .next()
        .ok_or_else(|| anyhow::anyhow!("Host çözümlenemedi: {}", host))?
        .ip();

    let timeout = Duration::from_millis(timeout_ms.max(50));
    let sem = Arc::new(Semaphore::new(64));
    let mut handles = Vec::with_capacity(ports.len());
    for port in ports {
        let sem_c = sem.clone();
        handles.push(tokio::spawn(async move {
            let _permit = sem_c.acquire().await.ok();
            let addr = SocketAddr::new(ip, port);
            let open = tokio::time::timeout(timeout, tokio::net::TcpStream::connect(addr))
                .await
                .is_ok_and(|res| res.is_ok());
            PortStatus { port, open }
        }));
    }

    let mut results = Vec::with_capacity(handles.len());
    for h in handles {
        if let Ok(status) = h.await {
            results.push(status);
        }
    }
    Ok(results)
}

pub fn run_port_check(host: &str, ports_spec: &str, timeout_ms: u64) -> Result<Vec<PortStatus>> {
    // Mevcut bir Tokio runtime içinden çağrılırsa `block_on` paniklememesi için ayrı iş parçacığı kullan.
    if tokio::runtime::Handle::try_current().is_ok() {
        let host_owned = host.to_string();
        let ports_owned = ports_spec.to_string();
        let handle = std::thread::spawn(move || -> Result<Vec<PortStatus>> {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_io()
                .enable_time()
                .build()?;
            rt.block_on(run_port_check_async(&host_owned, &ports_owned, timeout_ms))
        });
        return handle.join().map_err(|_| {
            anyhow::anyhow!("Port tarama iş parçacığı beklenmedik şekilde sonlandı.")
        })?;
    }

    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_io()
        .enable_time()
        .build()?;
    rt.block_on(run_port_check_async(host, ports_spec, timeout_ms))
}

// ---------- Dosya İndirme ----------

#[derive(Debug, Clone)]
pub struct DownloadResult {
    pub path: PathBuf,
    pub bytes: u64,
    pub status_display: String,
}

pub async fn run_download(url: &str, output: &str) -> Result<DownloadResult> {
    let client = shared_http_client(true)?;
    let response = client.get(url).send().await?;
    let status = response.status();
    let status_display = status.to_string();
    if !status.is_success() {
        anyhow::bail!("İndirme başarısız (HTTP {}): {}", status_display, url);
    }

    let out_path = Path::new(output);
    let target_path = if out_path.is_dir() {
        let inferred = url
            .split('?')
            .next()
            .and_then(|u| u.rsplit('/').next())
            .filter(|name| !name.is_empty())
            .unwrap_or("indirilen_dosya");
        out_path.join(inferred)
    } else {
        if let Some(parent) = out_path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        out_path.to_path_buf()
    };

    // Tüm gövdeyi RAM'e almak yerine 128 KiB tamponlu akışla doğrudan diske yaz.
    let file = tokio::fs::File::create(&target_path).await?;
    let mut writer = tokio::io::BufWriter::with_capacity(128 * 1024, file);
    let mut stream = response.bytes_stream();
    let mut total_bytes: u64 = 0;

    while let Some(chunk_res) = stream.next().await {
        let chunk = match chunk_res {
            Ok(c) => c,
            Err(e) => {
                drop(writer);
                let _ = tokio::fs::remove_file(&target_path).await;
                return Err(e.into());
            }
        };
        if let Err(e) = writer.write_all(&chunk).await {
            drop(writer);
            let _ = tokio::fs::remove_file(&target_path).await;
            return Err(e.into());
        }
        total_bytes += chunk.len() as u64;
    }
    writer.flush().await?;
    let abs_path = crate::tools::resolve_absolute_path(&target_path);

    Ok(DownloadResult {
        path: abs_path,
        bytes: total_bytes,
        status_display,
    })
}

// ---------- DNS Sorgulama (RFC 1035 UDP + sistem fallback) ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum DnsRecordType {
    A,
    Aaaa,
    Cname,
    Mx,
    Txt,
    Ns,
}

impl DnsRecordType {
    pub fn as_str(&self) -> &'static str {
        match self {
            DnsRecordType::A => "A",
            DnsRecordType::Aaaa => "AAAA",
            DnsRecordType::Cname => "CNAME",
            DnsRecordType::Mx => "MX",
            DnsRecordType::Txt => "TXT",
            DnsRecordType::Ns => "NS",
        }
    }

    fn qtype(&self) -> u16 {
        match self {
            DnsRecordType::A => 1,
            DnsRecordType::Ns => 2,
            DnsRecordType::Cname => 5,
            DnsRecordType::Mx => 15,
            DnsRecordType::Txt => 16,
            DnsRecordType::Aaaa => 28,
        }
    }
}

#[derive(Debug, Clone)]
pub struct DnsRecord {
    pub record_type: String,
    pub value: String,
    pub ttl: Option<u32>,
}

/// Verilen alan adı için DNS kaydı sorgular.
/// `server` verilmezse A/AAAA için işletim sistemi çözümleyicisi, diğer kayıtlar için `1.1.1.1:53` kullanılır.
pub fn run_dns(
    domain: &str,
    record_type: DnsRecordType,
    server: Option<&str>,
) -> Result<Vec<DnsRecord>> {
    let domain = domain.trim().trim_end_matches('.');
    if domain.is_empty() {
        anyhow::bail!("Lütfen geçerli bir alan adı girin.");
    }

    if server.is_none() && matches!(record_type, DnsRecordType::A | DnsRecordType::Aaaa) {
        let mut records = Vec::new();
        for addr in (domain, 0u16).to_socket_addrs()? {
            let ip = addr.ip();
            match (record_type, ip) {
                (DnsRecordType::A, std::net::IpAddr::V4(v4)) => {
                    let val = v4.to_string();
                    if !records.iter().any(|r: &DnsRecord| r.value == val) {
                        records.push(DnsRecord {
                            record_type: "A".to_string(),
                            value: val,
                            ttl: None,
                        });
                    }
                }
                (DnsRecordType::Aaaa, std::net::IpAddr::V6(v6)) => {
                    let val = v6.to_string();
                    if !records.iter().any(|r: &DnsRecord| r.value == val) {
                        records.push(DnsRecord {
                            record_type: "AAAA".to_string(),
                            value: val,
                            ttl: None,
                        });
                    }
                }
                _ => {}
            }
        }
        if records.is_empty() {
            anyhow::bail!("{} için {} kaydı bulunamadı.", domain, record_type.as_str());
        }
        return Ok(records);
    }

    let dns_server = server
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("1.1.1.1");
    let server_addr = if dns_server.contains(':') {
        dns_server.to_string()
    } else {
        format!("{}:53", dns_server)
    };

    let packet = build_dns_query(domain, record_type.qtype())?;
    let socket = UdpSocket::bind("0.0.0.0:0")?;
    socket.set_read_timeout(Some(Duration::from_secs(3)))?;
    socket.set_write_timeout(Some(Duration::from_secs(3)))?;
    socket.send_to(&packet, &server_addr)?;

    let mut buf = [0u8; 4096];
    let (len, _) = socket.recv_from(&mut buf)?;
    let records = parse_dns_response(&buf[..len])?;
    if records.is_empty() {
        anyhow::bail!(
            "{} için {} kaydı bulunamadı (sunucu: {}).",
            domain,
            record_type.as_str(),
            server_addr
        );
    }
    Ok(records)
}

fn build_dns_query(domain: &str, qtype: u16) -> Result<Vec<u8>> {
    let mut pkt = Vec::with_capacity(64);
    let mut id_bytes = [0u8; 2];
    getrandom::fill(&mut id_bytes)
        .map_err(|e| anyhow::anyhow!("Rastgele sorgu kimliği üretilemedi: {}", e))?;

    // Header (12 byte)
    pkt.extend_from_slice(&id_bytes);
    pkt.extend_from_slice(&[0x01, 0x00]); // RD = 1 (özyinelemeli sorgu)
    pkt.extend_from_slice(&[0x00, 0x01]); // QDCOUNT = 1
    pkt.extend_from_slice(&[0x00, 0x00]); // ANCOUNT = 0
    pkt.extend_from_slice(&[0x00, 0x00]); // NSCOUNT = 0
    pkt.extend_from_slice(&[0x00, 0x00]); // ARCOUNT = 0

    for label in domain.split('.') {
        if label.is_empty() || label.len() > 63 {
            anyhow::bail!("Geçersiz alan adı etiketi: {}", label);
        }
        pkt.push(label.len() as u8);
        pkt.extend_from_slice(label.as_bytes());
    }
    pkt.push(0); // Kök etiketi
    pkt.extend_from_slice(&qtype.to_be_bytes());
    pkt.extend_from_slice(&1u16.to_be_bytes()); // QCLASS = IN
    Ok(pkt)
}

fn parse_dns_response(pkt: &[u8]) -> Result<Vec<DnsRecord>> {
    if pkt.len() < 12 {
        anyhow::bail!("Geçersiz DNS yanıtı (çok kısa).");
    }
    let rcode = pkt[3] & 0x0F;
    if rcode != 0 {
        let reason = match rcode {
            1 => "Format hatası",
            2 => "Sunucu hatası (SERVFAIL)",
            3 => "Alan adı bulunamadı (NXDOMAIN)",
            4 => "Desteklenmeyen sorgu",
            5 => "Reddedildi (REFUSED)",
            _ => "Bilinmeyen DNS hatası",
        };
        anyhow::bail!("DNS hatası (kod {}): {}", rcode, reason);
    }

    let qdcount = u16::from_be_bytes([pkt[4], pkt[5]]) as usize;
    let ancount = u16::from_be_bytes([pkt[6], pkt[7]]) as usize;
    let mut pos = 12;

    for _ in 0..qdcount {
        let _ = read_dns_name(pkt, pos, &mut pos)?;
        if pos + 4 > pkt.len() {
            anyhow::bail!("DNS soru bölümü kesik.");
        }
        pos += 4;
    }

    let mut records = Vec::new();
    for _ in 0..ancount {
        let _ = read_dns_name(pkt, pos, &mut pos)?;
        if pos + 10 > pkt.len() {
            break;
        }
        let rtype = u16::from_be_bytes([pkt[pos], pkt[pos + 1]]);
        let ttl = u32::from_be_bytes([pkt[pos + 4], pkt[pos + 5], pkt[pos + 6], pkt[pos + 7]]);
        let rdlength = u16::from_be_bytes([pkt[pos + 8], pkt[pos + 9]]) as usize;
        pos += 10;
        if pos + rdlength > pkt.len() {
            break;
        }
        let rdata_start = pos;
        let rdata = &pkt[rdata_start..rdata_start + rdlength];
        pos += rdlength;

        let (type_name, value) = match rtype {
            1 if rdata.len() == 4 => (
                "A".to_string(),
                Ipv4Addr::new(rdata[0], rdata[1], rdata[2], rdata[3]).to_string(),
            ),
            28 if rdata.len() == 16 => {
                let mut octets = [0u8; 16];
                octets.copy_from_slice(rdata);
                ("AAAA".to_string(), Ipv6Addr::from(octets).to_string())
            }
            2 | 5 => {
                let mut dummy = 0;
                let name = read_dns_name(pkt, rdata_start, &mut dummy)?;
                let t = if rtype == 2 { "NS" } else { "CNAME" };
                (t.to_string(), name)
            }
            15 if rdata.len() >= 3 => {
                let pref = u16::from_be_bytes([rdata[0], rdata[1]]);
                let mut dummy = 0;
                let exchange = read_dns_name(pkt, rdata_start + 2, &mut dummy)?;
                ("MX".to_string(), format!("{} {}", pref, exchange))
            }
            16 => {
                let mut txt_parts = Vec::new();
                let mut tp = 0;
                while tp < rdata.len() {
                    let len = rdata[tp] as usize;
                    tp += 1;
                    if tp + len > rdata.len() {
                        break;
                    }
                    txt_parts.push(String::from_utf8_lossy(&rdata[tp..tp + len]).into_owned());
                    tp += len;
                }
                ("TXT".to_string(), txt_parts.join(""))
            }
            other => (format!("TYPE{}", other), format!("{} byte", rdata.len())),
        };

        records.push(DnsRecord {
            record_type: type_name,
            value,
            ttl: Some(ttl),
        });
    }

    Ok(records)
}

fn read_dns_name(pkt: &[u8], start: usize, next_pos: &mut usize) -> Result<String> {
    let mut labels = Vec::new();
    let mut pos = start;
    let mut jumped = false;
    let mut hops = 0;

    loop {
        if pos >= pkt.len() || hops > 64 {
            anyhow::bail!("DNS ad çözümleme hatası.");
        }
        let len = pkt[pos];
        if len == 0 {
            if !jumped {
                *next_pos = pos + 1;
            }
            break;
        }
        if (len & 0xC0) == 0xC0 {
            if pos + 1 >= pkt.len() {
                anyhow::bail!("DNS sıkıştırma işaretçisi kesik.");
            }
            let offset = (((len & 0x3F) as usize) << 8) | (pkt[pos + 1] as usize);
            if !jumped {
                *next_pos = pos + 2;
                jumped = true;
            }
            pos = offset;
            hops += 1;
            continue;
        }
        let l = len as usize;
        pos += 1;
        if pos + l > pkt.len() {
            anyhow::bail!("DNS etiketi paket sınırını aşıyor.");
        }
        labels.push(String::from_utf8_lossy(&pkt[pos..pos + l]).into_owned());
        pos += l;
        hops += 1;
    }

    Ok(labels.join("."))
}
