use anyhow::Result;
use clap::{CommandFactory, Parser, Subcommand};
use clap_complete::{generate, Shell};
use med_cli_rs::{
    format_bench_report, format_bytes, format_dedup_report, format_headers_report,
    format_ip_report, format_rename_plan, format_subnet_report, format_tls_report, run_archive,
    run_batch_rename, run_bench, run_cert_inspect, run_chmod, run_clean_scan, run_clip_read,
    run_clip_write, run_convert_color, run_convert_number, run_copy, run_cron_explain,
    run_curl_parse, run_dedup, run_diff_files, run_diff_texts, run_dns, run_download, run_du,
    run_encode, run_env_check, run_eol, run_escape, run_format_convert, run_gen_password,
    run_gen_uuid, run_gitignore, run_hash_file, run_hash_text, run_headers_inspect,
    run_hexdump_file, run_hmac_sha256_hex, run_ip_info, run_join_files, run_jq, run_json,
    run_jwt_decode, run_jwt_sign, run_jwt_verify, run_loc, run_lookup, run_mac_format,
    run_mac_generate, run_markdown_to_html, run_mock, run_password_strength,
    run_pbkdf2_sha256_hex, run_ping_with_callback, run_port_check, run_probe, run_ps, run_qr,
    run_regex_test, run_request, run_search, run_semver_compare, run_serve, run_split_file,
    run_sql_format, run_subnet, run_sysinfo, run_text_tool, run_time_from_datetime,
    run_time_from_timestamp, run_time_now, run_tls_check, run_unit_convert, run_url_parse,
    run_watch_polling, run_whois, run_ws_send, ArchiveAction, DataFormat, DnsRecordType,
    EncodeAction, EncodeKind, EolMode, EscapeKind, HashAlgorithm, HttpMethod, JsonAction, MockKind,
    PasswordOptions, RenameOptions, SearchOptions, TextAction,
};
use std::path::PathBuf;
use tokio::sync::watch;

#[derive(Parser)]
#[command(name = "med-cli-rs", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    // Ağ & Güvenlik
    Request {
        #[clap(short, long)]
        url: String,
        #[clap(short, long, value_enum, default_value = "get")]
        method: HttpMethod,
        #[clap(long)]
        body: Option<String>,
        #[clap(short, long)]
        header: Vec<String>,
    },
    Ping {
        host: String,
        #[clap(short, long, default_value = "4")]
        count: u32,
    },
    Port {
        host: String,
        #[clap(short, long)]
        ports: String,
        #[clap(short, long, default_value = "500")]
        timeout_ms: u64,
    },
    Download {
        #[clap(short, long)]
        url: String,
        #[clap(short, long)]
        output: String,
    },
    Dns {
        domain: String,
        #[clap(short = 't', long = "type", value_enum, default_value = "a")]
        record_type: DnsRecordType,
        #[clap(short, long)]
        server: Option<String>,
    },
    Tls {
        host: String,
        #[clap(short, long, default_value = "443")]
        port: u16,
    },
    Headers {
        url: String,
        #[clap(short, long, default_value = "10")]
        max_redirects: usize,
    },
    Ip {
        #[clap(long)]
        public: bool,
    },
    Subnet {
        cidr: String,
    },
    Whois {
        query: String,
        #[clap(short, long)]
        server: Option<String>,
    },
    Serve {
        #[clap(short, long, default_value = ".")]
        dir: String,
        #[clap(short, long, default_value = "127.0.0.1")]
        bind: String,
        #[clap(short, long, default_value = "8080")]
        port: u16,
    },
    Bench {
        url: String,
        #[clap(short = 'n', long, default_value = "20")]
        requests: usize,
        #[clap(short, long, default_value = "5")]
        concurrency: usize,
    },
    Lookup {
        code: String,
    },
    Mac {
        input: Option<String>,
        #[clap(short, long, default_value = "1")]
        count: usize,
    },
    Probe {
        urls: Vec<String>,
    },
    Ws {
        url: String,
        #[clap(short, long, default_value = "")]
        message: String,
        #[clap(short, long, default_value = "5")]
        wait_secs: u64,
    },
    Crypto {
        #[clap(subcommand)]
        target: CryptoTarget,
    },
    // Dosya & Sistem
    Copy {
        #[clap(short, long)]
        source: String,
        #[clap(short, long)]
        destination: String,
        #[clap(short, long)]
        recursive: bool,
    },
    Hash {
        #[clap(short, long, value_enum, default_value = "sha256")]
        algorithm: HashAlgorithm,
        #[clap(short, long, conflicts_with = "text")]
        file: Option<String>,
        #[clap(short, long, conflicts_with = "file")]
        text: Option<String>,
        #[clap(short, long)]
        expected: Option<String>,
    },
    Search {
        #[clap(short, long, default_value = ".")]
        root: String,
        #[clap(short, long)]
        name: Option<String>,
        #[clap(short, long)]
        content: Option<String>,
        #[clap(short = 'i', long)]
        case_sensitive: bool,
        #[clap(short, long, default_value = "100")]
        max_results: usize,
    },
    Du {
        #[clap(default_value = ".")]
        path: String,
        #[clap(short, long, default_value = "25")]
        max_items: usize,
    },
    Archive {
        #[clap(value_enum)]
        action: ArchiveAction,
        #[clap(short, long)]
        source: String,
        #[clap(short, long)]
        destination: String,
    },
    Dedup {
        #[clap(default_value = ".")]
        dir: String,
    },
    Rename {
        #[clap(short, long, default_value = ".")]
        dir: String,
        #[clap(long, default_value = "")]
        prefix: String,
        #[clap(long, default_value = "")]
        suffix: String,
        #[clap(long, default_value = "")]
        find: String,
        #[clap(long, default_value = "")]
        replace: String,
        #[clap(long)]
        numbered: bool,
        #[clap(long)]
        apply: bool,
    },
    Watch {
        #[clap(default_value = ".")]
        path: String,
        #[clap(short, long, default_value = "1000")]
        interval_ms: u64,
        #[clap(short, long, default_value = "0")]
        max_events: usize,
    },
    Sysinfo,
    Env {
        #[clap(default_value = ".env")]
        file: String,
        #[clap(short, long)]
        example: Option<String>,
    },
    Eol {
        file: String,
        #[clap(short, long, value_enum, default_value = "detect")]
        mode: EolMode,
    },
    Loc {
        #[clap(default_value = ".")]
        dir: String,
    },
    Split {
        #[clap(subcommand)]
        target: SplitTarget,
    },
    Ps {
        #[clap(short, long)]
        filter: Option<String>,
        #[clap(short, long, default_value = "30")]
        limit: usize,
    },
    Clean {
        #[clap(default_value = ".")]
        dir: String,
        #[clap(long)]
        apply: bool,
    },
    Clip {
        /// Yazılacak metin; boş bırakılırsa pano okunur
        text: Option<String>,
    },
    // Geliştirici Araçları
    Json {
        input: String,
        #[clap(short, long, value_enum, default_value = "format")]
        action: JsonAction,
    },
    Encode {
        input: String,
        #[clap(short, long, value_enum, default_value = "base64")]
        kind: EncodeKind,
        #[clap(short, long, value_enum, default_value = "encode")]
        action: EncodeAction,
    },
    Jwt {
        token: String,
    },
    JwtSign {
        #[clap(subcommand)]
        target: JwtSignTarget,
    },
    Gen {
        #[clap(subcommand)]
        target: GenTarget,
    },
    Time {
        input: Option<String>,
    },
    Regex {
        pattern: String,
        text: String,
        #[clap(short = 'i', long)]
        ignore_case: bool,
    },
    Diff {
        left: String,
        right: String,
        #[clap(short, long)]
        files: bool,
    },
    Convert {
        #[clap(subcommand)]
        target: ConvertTarget,
    },
    Cron {
        expression: String,
        #[clap(short, long, default_value = "5")]
        next: usize,
    },
    Format {
        input: String,
        #[clap(short, long, value_enum)]
        from: DataFormat,
        #[clap(short, long, value_enum)]
        to: DataFormat,
    },
    Qr {
        content: String,
        #[clap(short, long)]
        svg: Option<String>,
    },
    Mock {
        #[clap(short, long, value_enum, default_value = "lorem")]
        kind: MockKind,
        #[clap(short, long, default_value = "3")]
        count: usize,
    },
    Jq {
        json: String,
        query: String,
    },
    Sql {
        query: String,
        #[clap(long)]
        minify: bool,
    },
    Curl {
        command: String,
    },
    Escape {
        input: String,
        #[clap(short, long, value_enum, default_value = "json")]
        kind: EscapeKind,
        #[clap(short, long)]
        unescape: bool,
    },
    Text {
        input: String,
        #[clap(short, long, value_enum, default_value = "stats")]
        action: TextAction,
    },
    Md {
        markdown: String,
    },
    Chmod {
        value: String,
    },
    Semver {
        version: String,
        other_or_range: String,
    },
    Hexdump {
        file: String,
        #[clap(short, long, default_value = "512")]
        max_bytes: usize,
    },
    Url {
        url: String,
    },
    Cert {
        file: String,
    },
    Unit {
        value: f64,
        from: String,
        to: String,
    },
    Gitignore {
        templates: String,
    },
    Completions {
        shell: Shell,
    },
}

#[derive(Subcommand)]
enum GenTarget {
    Uuid {
        #[clap(short, long, default_value = "1")]
        count: usize,
    },
    Password {
        #[clap(short, long, default_value = "20")]
        length: usize,
        #[clap(short, long, default_value = "1")]
        count: usize,
        #[clap(long)]
        no_symbols: bool,
    },
}

#[derive(Subcommand)]
enum ConvertTarget {
    Number { value: String },
    Color { value: String },
}

#[derive(Subcommand)]
enum CryptoTarget {
    Hmac { secret: String, message: String },
    Pbkdf2 {
        password: String,
        salt: String,
        #[clap(short, long, default_value = "10000")]
        iterations: u32,
    },
    Strength { password: String },
}

#[derive(Subcommand)]
enum SplitTarget {
    Split {
        file: String,
        #[clap(short, long, default_value = "1024")]
        chunk_kb: u64,
        #[clap(short, long, default_value = ".")]
        output_dir: String,
    },
    Join {
        first_part: String,
        output_file: String,
    },
}

#[derive(Subcommand)]
enum JwtSignTarget {
    Sign { payload_json: String, secret: String },
    Verify { token: String, secret: String },
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Commands::Copy { source, destination, recursive } => {
            println!("{}", run_copy(&source, &destination, recursive)?);
        }
        Commands::Request { url, method, body, header } => {
            let response = run_request(&url, method, body, header).await?;
            println!("Status: {}", response.status_display);
            println!("Body:\n{}", response.body);
        }
        Commands::Ping { host, count } => {
            run_ping_with_callback(&host, count, |line| println!("{}", line))?;
        }
        Commands::Port { host, ports, timeout_ms } => {
            for item in run_port_check(&host, &ports, timeout_ms)? {
                println!("{}:{} -> {}", host, item.port, if item.open { "AÇIK" } else { "KAPALI" });
            }
        }
        Commands::Download { url, output } => {
            let res = run_download(&url, &output).await?;
            println!("✓ İndirildi (HTTP {}): {} ({})", res.status_display, res.path.display(), format_bytes(res.bytes));
        }
        Commands::Dns { domain, record_type, server } => {
            for r in run_dns(&domain, record_type, server.as_deref())? {
                if let Some(ttl) = r.ttl {
                    println!("{}\tTTL={}s\t{}", r.record_type, ttl, r.value);
                } else {
                    println!("{}\t{}", r.record_type, r.value);
                }
            }
        }
        Commands::Tls { host, port } => println!("{}", format_tls_report(&run_tls_check(&host, port)?)),
        Commands::Headers { url, max_redirects } => {
            println!("{}", format_headers_report(&run_headers_inspect(&url, max_redirects).await?));
        }
        Commands::Ip { public } => println!("{}", format_ip_report(&run_ip_info(public).await?)),
        Commands::Subnet { cidr } => println!("{}", format_subnet_report(&run_subnet(&cidr)?)),
        Commands::Whois { query, server } => println!("{}", run_whois(&query, server.as_deref())?),
        Commands::Serve { dir, bind, port } => {
            let (_tx, rx) = watch::channel(false);
            run_serve(PathBuf::from(dir), &bind, port, rx, |line| println!("{}", line)).await?;
        }
        Commands::Bench { url, requests, concurrency } => {
            println!("{}", format_bench_report(&run_bench(&url, requests, concurrency).await?));
        }
        Commands::Lookup { code } => println!("{}", run_lookup(&code)?),
        Commands::Mac { input, count } => match input {
            Some(raw) => println!("{}", run_mac_format(&raw)?),
            None => println!("{}", run_mac_generate(count)?),
        },
        Commands::Probe { urls } => println!("{}", run_probe(&urls.join("\n")).await?),
        Commands::Ws { url, message, wait_secs } => {
            println!("{}", run_ws_send(&url, &message, wait_secs).await?);
        }
        Commands::Crypto { target } => match target {
            CryptoTarget::Hmac { secret, message } => {
                println!("HMAC-SHA256: {}", run_hmac_sha256_hex(&secret, &message));
            }
            CryptoTarget::Pbkdf2 { password, salt, iterations } => {
                println!("PBKDF2-HMAC-SHA256: {}", run_pbkdf2_sha256_hex(&password, &salt, iterations));
            }
            CryptoTarget::Strength { password } => println!("{}", run_password_strength(&password)),
        },
        Commands::Hash { algorithm, file, text, expected } => {
            let res = if let Some(path) = file {
                run_hash_file(&path, algorithm, expected.as_deref())?
            } else if let Some(t) = text {
                run_hash_text(&t, algorithm, expected.as_deref())
            } else {
                anyhow::bail!("--file veya --text argümanlarından birini belirtin.");
            };
            println!("{}: {}", res.algorithm.as_str(), res.digest);
            if let Some(ok) = res.matches {
                println!("Doğrulama: {}", if ok { "✓ Eşleşiyor" } else { "✗ Eşleşmiyor" });
            }
        }
        Commands::Search { root, name, content, case_sensitive, max_results } => {
            let matches = run_search(&SearchOptions {
                root, name_query: name, content_query: content, case_sensitive, max_results,
            })?;
            if matches.is_empty() {
                println!("Eşleşen sonuç bulunamadı.");
            } else {
                for m in matches {
                    if let (Some(line_no), Some(line_txt)) = (m.line_number, m.line_text) {
                        println!("{}:{}: {}", m.path.display(), line_no, line_txt);
                    } else {
                        println!("{}", m.path.display());
                    }
                }
            }
        }
        Commands::Du { path, max_items } => {
            let report = run_du(&path, max_items)?;
            println!("Toplam ({}): {}", report.root.display(), format_bytes(report.total_bytes));
            for entry in report.entries {
                println!("{:>10}  {}  {}", format_bytes(entry.bytes), if entry.is_dir { "[DIR]" } else { "     " }, entry.name);
            }
        }
        Commands::Archive { action, source, destination } => println!("{}", run_archive(action, &source, &destination)?),
        Commands::Dedup { dir } => println!("{}", format_dedup_report(&run_dedup(&dir)?)),
        Commands::Rename { dir, prefix, suffix, find, replace, numbered, apply } => {
            let plan = run_batch_rename(&RenameOptions { dir, prefix, suffix, find, replace, numbered, apply })?;
            println!("{}", format_rename_plan(&plan, apply));
        }
        Commands::Watch { path, interval_ms, max_events } => {
            run_watch_polling(&path, interval_ms, max_events, |line| println!("{}", line))?;
        }
        Commands::Sysinfo => println!("{}", run_sysinfo()),
        Commands::Env { file, example } => println!("{}", run_env_check(&file, example.as_deref())?),
        Commands::Eol { file, mode } => println!("{}", run_eol(&file, mode)?),
        Commands::Loc { dir } => println!("{}", run_loc(&dir)?),
        Commands::Split { target } => match target {
            SplitTarget::Split { file, chunk_kb, output_dir } => println!("{}", run_split_file(&file, chunk_kb, &output_dir)?),
            SplitTarget::Join { first_part, output_file } => println!("{}", run_join_files(&first_part, &output_file)?),
        },
        Commands::Ps { filter, limit } => println!("{}", run_ps(filter.as_deref(), limit)),
        Commands::Clean { dir, apply } => println!("{}", run_clean_scan(&dir, apply)?),
        Commands::Clip { text } => match text {
            Some(t) => println!("{}", run_clip_write(&t)?),
            None => println!("{}", run_clip_read()?),
        },
        Commands::Json { input, action } => println!("{}", run_json(&input, action)?),
        Commands::Encode { input, kind, action } => println!("{}", run_encode(&input, kind, action)?),
        Commands::Jwt { token } => {
            let decoded = run_jwt_decode(&token)?;
            println!("Header:\n{}\n\nPayload:\n{}", decoded.header_pretty, decoded.payload_pretty);
            if !decoded.time_notes.is_empty() {
                println!("\nZaman Bilgisi:");
                for note in decoded.time_notes {
                    println!("- {}", note);
                }
            }
            println!("\nSignature:\n{}", decoded.signature);
        }
        Commands::JwtSign { target } => match target {
            JwtSignTarget::Sign { payload_json, secret } => println!("{}", run_jwt_sign(&payload_json, &secret)?),
            JwtSignTarget::Verify { token, secret } => {
                println!("İmza: {}", if run_jwt_verify(&token, &secret)? { "✓ Geçerli" } else { "✗ Geçersiz" });
            }
        },
        Commands::Gen { target } => match target {
            GenTarget::Uuid { count } => {
                for id in run_gen_uuid(count)? {
                    println!("{}", id);
                }
            }
            GenTarget::Password { length, count, no_symbols } => {
                for pw in run_gen_password(&PasswordOptions {
                    length, uppercase: true, lowercase: true, digits: true, symbols: !no_symbols, count,
                })? {
                    println!("{}", pw);
                }
            }
        },
        Commands::Time { input } => {
            let res = match input.as_deref() {
                None => run_time_now(),
                Some(raw) if raw.trim().parse::<i64>().is_ok() => run_time_from_timestamp(raw)?,
                Some(raw) => run_time_from_datetime(raw)?,
            };
            println!("Unix (sn): {}\nUnix (ms): {}\nUTC ISO  : {}\nUTC      : {}", res.unix_seconds, res.unix_millis, res.utc_iso, res.utc_readable);
        }
        Commands::Regex { pattern, text, ignore_case } => println!("{}", run_regex_test(&pattern, &text, ignore_case)?),
        Commands::Diff { left, right, files } => {
            if files {
                println!("{}", run_diff_files(&left, &right)?);
            } else {
                println!("{}", run_diff_texts(&left, &right));
            }
        }
        Commands::Convert { target } => match target {
            ConvertTarget::Number { value } => println!("{}", run_convert_number(&value)?),
            ConvertTarget::Color { value } => println!("{}", run_convert_color(&value)?),
        },
        Commands::Cron { expression, next } => println!("{}", run_cron_explain(&expression, next)?),
        Commands::Format { input, from, to } => println!("{}", run_format_convert(&input, from, to)?),
        Commands::Qr { content, svg } => println!("{}", run_qr(&content, svg.as_deref())?),
        Commands::Mock { kind, count } => println!("{}", run_mock(kind, count)?),
        Commands::Jq { json, query } => println!("{}", run_jq(&json, &query)?),
        Commands::Sql { query, minify } => println!("{}", run_sql_format(&query, minify)),
        Commands::Curl { command } => println!("{}", run_curl_parse(&command)?),
        Commands::Escape { input, kind, unescape } => println!("{}", run_escape(&input, kind, unescape)?),
        Commands::Text { input, action } => println!("{}", run_text_tool(&input, action)),
        Commands::Md { markdown } => println!("{}", run_markdown_to_html(&markdown)),
        Commands::Chmod { value } => println!("{}", run_chmod(&value)?),
        Commands::Semver { version, other_or_range } => println!("{}", run_semver_compare(&version, &other_or_range)?),
        Commands::Hexdump { file, max_bytes } => println!("{}", run_hexdump_file(&file, max_bytes)?),
        Commands::Url { url } => println!("{}", run_url_parse(&url)?),
        Commands::Cert { file } => println!("{}", run_cert_inspect(&file)?),
        Commands::Unit { value, from, to } => println!("{}", run_unit_convert(value, &from, &to)?),
        Commands::Gitignore { templates } => println!("{}", run_gitignore(&templates)?),
        Commands::Completions { shell } => {
            let mut cmd = Cli::command();
            generate(shell, &mut cmd, "med-cli-rs", &mut std::io::stdout());
        }
    }
    Ok(())
}
