//! Ağ & Güvenlik: yeni komutlar (`traceroute`, `scan`, `speedtest`, `mail-check`, `proxy`, `graphql`).

use super::prelude::*;
use tokio::sync::watch;

#[derive(Subcommand)]
pub enum NetCommands {
    /// Hedefe giden hop-hop ağ yolunu analiz eder
    Traceroute {
        target: String,
        #[arg(short = 'm', long, default_value = "20")]
        max_hops: u32,
        #[arg(short = 'w', long, default_value = "1500")]
        timeout_ms: u64,
    },
    /// CIDR aralığında host ve port taraması yapar
    Scan {
        cidr: String,
        #[arg(short, long, default_value = "80,443,22")]
        ports: String,
        #[arg(short, long, default_value = "400")]
        timeout_ms: u64,
        #[arg(short, long, default_value = "64")]
        concurrency: usize,
        #[arg(long, default_value = "256")]
        max_hosts: usize,
    },
    /// İndirme ve opsiyonel yükleme hız ölçümü (Mbps)
    Speedtest {
        #[arg(
            long,
            default_value = "https://speed.cloudflare.com/__down?bytes=5000000"
        )]
        download_url: String,
        #[arg(long)]
        upload_url: Option<String>,
        #[arg(long, default_value = "1048576")]
        upload_bytes: usize,
    },
    /// Alan adı için MX, SPF, DMARC ve opsiyonel DKIM DNS kayıtlarını denetler
    MailCheck {
        domain: String,
        #[arg(long)]
        dkim_selector: Option<String>,
        #[arg(short, long)]
        server: Option<String>,
    },
    /// İstek ve yanıtları loglayan basit HTTP geliştirici proxy'si başlatır
    Proxy {
        #[arg(long, default_value = "127.0.0.1")]
        bind: String,
        #[arg(short, long, default_value = "8888")]
        port: u16,
        #[arg(short, long)]
        upstream: String,
        #[arg(short = 'n', long, default_value = "0")]
        max_requests: usize,
    },
    /// GraphQL sorgusu veya şema introspection isteği gönderir
    Graphql {
        endpoint: String,
        #[arg(short, long)]
        query: Option<String>,
        #[arg(short, long)]
        file: Option<String>,
        #[arg(long)]
        variables: Option<String>,
        #[arg(short = 'H', long)]
        header: Vec<String>,
        #[arg(long)]
        introspect: bool,
    },
}

pub async fn run(cmd: NetCommands) -> Result<()> {
    match cmd {
        NetCommands::Traceroute {
            target,
            max_hops,
            timeout_ms,
        } => {
            let report = run_traceroute(&target, max_hops, timeout_ms)?;
            emit_data(&report);
            out!("{}", format_traceroute_report(&report));
        }
        NetCommands::Scan {
            cidr,
            ports,
            timeout_ms,
            concurrency,
            max_hosts,
        } => {
            let report = run_cidr_scan(&cidr, &ports, timeout_ms, concurrency, max_hosts).await?;
            emit_data(&report);
            out!("{}", format_scan_report(&report));
        }
        NetCommands::Speedtest {
            download_url,
            upload_url,
            upload_bytes,
        } => {
            let report = run_speedtest(&download_url, upload_url.as_deref(), upload_bytes).await?;
            emit_data(&report);
            out!("{}", format_speedtest_report(&report));
        }
        NetCommands::MailCheck {
            domain,
            dkim_selector,
            server,
        } => {
            let report = run_mail_check(&domain, dkim_selector.as_deref(), server.as_deref())?;
            emit_data(&report);
            out!("{}", format_mail_check_report(&report));
        }
        NetCommands::Proxy {
            bind,
            port,
            upstream,
            max_requests,
        } => {
            set_streaming(true);
            out!(
                "HTTP proxy dinliyor: http://{}:{} -> {} (durdurmak için Ctrl+C)",
                bind,
                port,
                upstream
            );
            let (tx, rx) = watch::channel(false);
            tokio::spawn(async move {
                let _ = tokio::signal::ctrl_c().await;
                let _ = tx.send(true);
            });
            let logs = run_http_proxy(&bind, port, &upstream, max_requests, rx, |e| {
                out!(
                    "[{}] {} {} -> {} ({} ms, {} B)",
                    e.index,
                    e.method,
                    e.target_url,
                    e.status,
                    e.elapsed_ms,
                    e.bytes
                );
            })
            .await?;
            emit_data(&logs);
        }
        NetCommands::Graphql {
            endpoint,
            query,
            file,
            variables,
            header,
            introspect,
        } => {
            let q = if introspect {
                String::new()
            } else {
                resolve_text_or_file(query, file.as_deref(), "GraphQL sorgusu")?
            };
            let resp =
                run_graphql(&endpoint, &q, variables.as_deref(), &header, introspect).await?;
            emit_data(&resp);
            out!(
                "HTTP {} ({} ms)\n{}",
                resp.status,
                resp.elapsed_ms,
                format_vector_pretty(&resp.body)?
            );
        }
    }
    Ok(())
}
