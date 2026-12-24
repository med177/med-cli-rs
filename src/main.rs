use anyhow::Result;
use clap::{CommandFactory, Parser, Subcommand};
use clap_complete::{generate, Shell};
use med_cli_rs::{
    format_bench_report, format_bytes, format_dedup_report, format_headers_report,
    format_ip_report, format_port_proc_report, format_rename_plan, format_secrets_report,
    format_subnet_report, format_tls_report,
    resolve_text_or_file, run_archive,
    run_batch_rename, run_bench, run_cert_inspect, run_chmod, run_clean_scan, run_clip_read,
    run_clip_write, run_convert_color, run_convert_number, run_copy, run_cron_explain,
    run_curl_parse, run_dedup, run_diff_files, run_diff_texts, run_dns, run_download, run_du,
    run_encode, run_env_check, run_eol, run_escape, run_format_convert, run_gen_password,
    run_gen_uuid, run_gitignore, run_hash_file, run_hash_text, run_headers_inspect,
    run_hexdump_file, run_hmac_sha256_hex, run_ip_info, run_join_files, run_jq, run_json,
    run_jwt_decode, run_jwt_sign, run_jwt_verify, run_kill_pid, run_loc, run_lookup,
    run_mac_format,
    run_mac_generate, run_markdown_to_html, run_mock, run_password_strength,
    run_pbkdf2_sha256_hex, run_ping_with_callback, run_port_check, run_port_proc_find, run_probe,
    run_ps, run_qr,
    run_regex_test, run_request, run_search, run_secrets_scan, run_semver_compare, run_serve,
    run_split_file, run_tail_follow, run_tail_snapshot,
    create_sample_plugin, default_plugins_dir, discover_plugins, find_plugin,
    format_plugins_list, run_plugin,
    run_sql_format, run_subnet, run_sysinfo, run_text_tool, run_time_from_datetime,
    run_time_from_timestamp, run_time_now, run_tls_check, run_unit_convert, run_url_parse,
    run_watch_polling, run_whois, run_ws_send, chunk_text_structured, embed_texts,
    format_chunks_jsonl, format_vector_json, format_vector_pretty, list_openai_models,
    parse_float_vector, parse_points_input, parse_vector_ids, qdrant_collection_info,
    qdrant_create_collection, qdrant_delete_by_source, qdrant_delete_collection,
    qdrant_delete_points, qdrant_get_points, qdrant_ingest_dir, qdrant_ingest_text_ex,
    qdrant_list_collections, qdrant_list_sources, qdrant_scroll_points, qdrant_search,
    qdrant_search_text, qdrant_upsert_points, rag_ask, ArchiveAction, ChatConfig, DataFormat,
    DnsRecordType, EmbeddingConfig, EncodeAction, EncodeKind, EolMode, EscapeKind, HashAlgorithm,
    HttpMethod, JsonAction, MockKind, PasswordOptions, QdrantConfig, RenameOptions, SearchOptions,
    TailOptions, TextAction, VectorDistance, DEFAULT_CHAT_MODEL, DEFAULT_CHAT_URL, DEFAULT_EMBEDDING_MODEL,
    DEFAULT_EMBEDDING_URL, DEFAULT_INGEST_EXTENSIONS, DEFAULT_QDRANT_URL,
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
        #[clap(long)]
        body_file: Option<String>,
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
        #[clap(short, long)]
        file: Option<String>,
    },
    Ws {
        url: String,
        #[clap(short, long)]
        message: Option<String>,
        #[clap(long)]
        message_file: Option<String>,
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
        #[clap(short, long)]
        file: Option<String>,
    },
    // Geliştirici Araçları
    Json {
        input: Option<String>,
        #[clap(short, long)]
        file: Option<String>,
        #[clap(short, long, value_enum, default_value = "format")]
        action: JsonAction,
    },
    Encode {
        input: Option<String>,
        #[clap(short, long)]
        file: Option<String>,
        #[clap(short, long, value_enum, default_value = "base64")]
        kind: EncodeKind,
        #[clap(short, long, value_enum, default_value = "encode")]
        action: EncodeAction,
    },
    Jwt {
        token: Option<String>,
        #[clap(short, long)]
        file: Option<String>,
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
        text: Option<String>,
        #[clap(short, long)]
        file: Option<String>,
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
        input: Option<String>,
        #[clap(short, long)]
        file: Option<String>,
        #[clap(short, long, value_enum)]
        from: DataFormat,
        #[clap(short, long, value_enum)]
        to: DataFormat,
    },
    Qr {
        content: Option<String>,
        #[clap(short, long)]
        file: Option<String>,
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
        /// JSON metni (veya --file kullanıldığında doğrudan sorgu)
        json_or_query: String,
        /// Sorgu (JSON doğrudan argüman olarak verildiğinde)
        query: Option<String>,
        #[clap(short, long)]
        file: Option<String>,
    },
    Sql {
        query: Option<String>,
        #[clap(short, long)]
        file: Option<String>,
        #[clap(long)]
        minify: bool,
    },
    Curl {
        command: Option<String>,
        #[clap(short, long)]
        file: Option<String>,
    },
    Escape {
        input: Option<String>,
        #[clap(short, long)]
        file: Option<String>,
        #[clap(short, long, value_enum, default_value = "json")]
        kind: EscapeKind,
        #[clap(short, long)]
        unescape: bool,
    },
    Text {
        input: Option<String>,
        #[clap(short, long)]
        file: Option<String>,
        #[clap(short, long, value_enum, default_value = "stats")]
        action: TextAction,
    },
    Md {
        markdown: Option<String>,
        #[clap(short, long)]
        file: Option<String>,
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
    /// Qdrant vektör DB ve OpenAI uyumlu embedding işlemleri
    Vector {
        /// Qdrant REST URL (varsayılan: QDRANT_URL veya http://localhost:6333)
        #[clap(long, global = true)]
        url: Option<String>,
        /// Qdrant API anahtarı (varsayılan: QDRANT_API_KEY)
        #[clap(long, global = true)]
        api_key: Option<String>,
        #[clap(subcommand)]
        target: Box<VectorTarget>,
    },
    Secrets {
        #[clap(default_value = ".")]
        path: String,
        #[clap(short, long, default_value = "100")]
        max_findings: usize,
        #[clap(long)]
        json: bool,
    },
    PortProc {
        port: u16,
        #[clap(long)]
        kill_pid: Option<u32>,
        #[clap(long)]
        apply: bool,
        #[clap(long)]
        json: bool,
    },
    Tail {
        file: String,
        #[clap(short = 'n', long, default_value = "50")]
        lines: usize,
        #[clap(short, long)]
        filter: Option<String>,
        #[clap(short = 'i', long)]
        ignore_case: bool,
        #[clap(short = 'f', long)]
        follow: bool,
        #[clap(long, default_value = "500")]
        interval_ms: u64,
        #[clap(long, default_value = "0")]
        max_events: usize,
    },
    Plugin {
        #[command(subcommand)]
        action: PluginAction,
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
    Hmac {
        secret: String,
        message: Option<String>,
        #[clap(short, long)]
        file: Option<String>,
    },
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
    Sign {
        secret: String,
        payload_json: Option<String>,
        #[clap(short, long)]
        file: Option<String>,
    },
    Verify {
        secret: String,
        token: Option<String>,
        #[clap(short, long)]
        file: Option<String>,
    },
}

#[derive(Subcommand)]
enum PluginAction {
    List,
    Dir,
    Info {
        id: String,
    },
    InitSample,
    Run {
        id: String,
        #[clap(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
}

#[derive(Subcommand)]
enum VectorTarget {
    /// Qdrant'taki koleksiyonları listeler
    Collections,
    /// Bir koleksiyonun detay bilgisini getirir
    Info { collection: String },
    /// Yeni koleksiyon oluşturur
    Create {
        collection: String,
        #[clap(short = 's', long)]
        size: usize,
        #[clap(short = 'd', long, value_enum, default_value = "cosine")]
        distance: VectorDistance,
    },
    /// Koleksiyonu siler
    DeleteCollection { collection: String },
    /// JSON veya JSONL vektör noktalarını koleksiyona yazar (upsert)
    Upsert {
        collection: String,
        input: Option<String>,
        #[clap(short, long)]
        file: Option<String>,
        #[clap(long, default_value = "100")]
        batch_size: usize,
    },
    /// ID ile noktaları okur
    Get {
        collection: String,
        #[clap(long)]
        ids: String,
        #[clap(long)]
        with_vector: bool,
    },
    /// Koleksiyondaki noktaları sayfalı listeler
    Scroll {
        collection: String,
        #[clap(short, long, default_value = "10")]
        limit: usize,
        #[clap(long)]
        offset: Option<String>,
        #[clap(long)]
        filter: Option<String>,
        #[clap(long)]
        with_vector: bool,
    },
    /// ID ile noktaları siler
    DeletePoints {
        collection: String,
        #[clap(long)]
        ids: String,
    },
    /// Vektör veya metin (OpenAI uyumlu embedding) ile benzerlik araması yapar
    Search(Box<VectorSearchArgs>),
    /// OpenAI uyumlu API ile metni vektöre (embedding) dönüştürür
    Embed {
        text: Option<String>,
        #[clap(short, long)]
        file: Option<String>,
        #[clap(long)]
        embed_url: Option<String>,
        #[clap(long)]
        embed_model: Option<String>,
        #[clap(long)]
        embed_key: Option<String>,
    },
    /// Metni çevrimdışı olarak parçalara (chunk) böler ve JSONL üretir
    Chunk {
        text: Option<String>,
        #[clap(short, long)]
        file: Option<String>,
        #[clap(long, default_value = "800")]
        chunk_size: usize,
        #[clap(long, default_value = "100")]
        overlap: usize,
        #[clap(long)]
        source: Option<String>,
        #[clap(short, long)]
        output: Option<String>,
    },
    /// Metni chunk'layıp OpenAI uyumlu embedding alır ve Qdrant'a yükler
    Ingest(Box<VectorIngestArgs>),
    /// Bir klasördeki desteklenen dosyaları toplu olarak Qdrant'a indeksler
    IngestDir(Box<VectorIngestDirArgs>),
    /// Koleksiyonda yüklü kaynakları ve chunk sayılarını listeler
    Sources {
        collection: String,
        #[clap(long, default_value = "5000")]
        max_points: usize,
    },
    /// Koleksiyondan belirli bir kaynağa (dosyaya) ait tüm chunk'ları siler
    DeleteSource {
        collection: String,
        #[clap(long)]
        source: String,
    },
    /// OpenAI uyumlu /v1/models ile kurulu modelleri listeler (Ollama, LM Studio, OpenAI)
    Models {
        #[clap(long)]
        embed_url: Option<String>,
        #[clap(long)]
        embed_key: Option<String>,
    },
    /// RAG: Qdrant'tan ilgili kaynakları getirir ve isteğe bağlı LLM ile yanıt üretir
    Ask(Box<VectorAskArgs>),
}

#[derive(clap::Args)]
struct VectorIngestDirArgs {
    collection: String,
    dir: String,
    #[clap(long, default_value = DEFAULT_INGEST_EXTENSIONS)]
    extensions: String,
    #[clap(long, default_value = "800")]
    chunk_size: usize,
    #[clap(long, default_value = "100")]
    overlap: usize,
    #[clap(long, default_value = "32")]
    batch_size: usize,
    #[clap(long)]
    auto_create: bool,
    #[clap(long)]
    replace_source: bool,
    #[clap(short = 'd', long, value_enum, default_value = "cosine")]
    distance: VectorDistance,
    #[clap(long)]
    embed_url: Option<String>,
    #[clap(long)]
    embed_model: Option<String>,
    #[clap(long)]
    embed_key: Option<String>,
}

#[derive(clap::Args)]
struct VectorAskArgs {
    collection: String,
    question: String,
    #[clap(short, long, default_value = "5")]
    limit: usize,
    #[clap(long, default_value = "0.0")]
    min_score: f32,
    #[clap(long)]
    source: Option<String>,
    #[clap(long)]
    context_only: bool,
    #[clap(long)]
    chat_url: Option<String>,
    #[clap(long)]
    chat_model: Option<String>,
    #[clap(long)]
    chat_key: Option<String>,
    #[clap(long)]
    embed_url: Option<String>,
    #[clap(long)]
    embed_model: Option<String>,
    #[clap(long)]
    embed_key: Option<String>,
}

#[derive(clap::Args)]
struct VectorSearchArgs {
    collection: String,
    #[clap(long)]
    vector: Option<String>,
    #[clap(long)]
    text: Option<String>,
    #[clap(short, long, default_value = "5")]
    limit: usize,
    #[clap(long)]
    filter: Option<String>,
    #[clap(long)]
    with_vector: bool,
    #[clap(long)]
    embed_url: Option<String>,
    #[clap(long)]
    embed_model: Option<String>,
    #[clap(long)]
    embed_key: Option<String>,
}

#[derive(clap::Args)]
struct VectorIngestArgs {
    collection: String,
    text: Option<String>,
    #[clap(short, long)]
    file: Option<String>,
    #[clap(long)]
    source: Option<String>,
    #[clap(long, default_value = "800")]
    chunk_size: usize,
    #[clap(long, default_value = "100")]
    overlap: usize,
    #[clap(long, default_value = "32")]
    batch_size: usize,
    #[clap(long)]
    auto_create: bool,
    #[clap(long)]
    replace_source: bool,
    #[clap(short = 'd', long, value_enum, default_value = "cosine")]
    distance: VectorDistance,
    #[clap(long)]
    embed_url: Option<String>,
    #[clap(long)]
    embed_model: Option<String>,
    #[clap(long)]
    embed_key: Option<String>,
}

fn resolve_qdrant_config(url: Option<String>, api_key: Option<String>) -> QdrantConfig {
    let resolved_url = url
        .or_else(|| std::env::var("QDRANT_URL").ok())
        .unwrap_or_else(|| DEFAULT_QDRANT_URL.to_string());
    let resolved_key = api_key.or_else(|| std::env::var("QDRANT_API_KEY").ok());
    QdrantConfig::new(resolved_url, resolved_key)
}

fn resolve_embedding_config(
    embed_url: Option<String>,
    embed_model: Option<String>,
    embed_key: Option<String>,
) -> Result<EmbeddingConfig> {
    let resolved_url = embed_url
        .or_else(|| std::env::var("EMBEDDING_URL").ok())
        .unwrap_or_else(|| DEFAULT_EMBEDDING_URL.to_string());
    let resolved_model = embed_model
        .or_else(|| std::env::var("EMBEDDING_MODEL").ok())
        .unwrap_or_else(|| DEFAULT_EMBEDDING_MODEL.to_string());
    let resolved_key = embed_key
        .or_else(|| std::env::var("EMBEDDING_API_KEY").ok())
        .or_else(|| std::env::var("OPENAI_API_KEY").ok());
    EmbeddingConfig::new(resolved_url, resolved_model, resolved_key)
}

fn resolve_chat_config(
    chat_url: Option<String>,
    chat_model: Option<String>,
    chat_key: Option<String>,
) -> Result<ChatConfig> {
    let resolved_url = chat_url
        .or_else(|| std::env::var("CHAT_URL").ok())
        .unwrap_or_else(|| DEFAULT_CHAT_URL.to_string());
    let resolved_model = chat_model
        .or_else(|| std::env::var("CHAT_MODEL").ok())
        .unwrap_or_else(|| DEFAULT_CHAT_MODEL.to_string());
    let resolved_key = chat_key
        .or_else(|| std::env::var("CHAT_API_KEY").ok())
        .or_else(|| std::env::var("OPENAI_API_KEY").ok());
    ChatConfig::new(resolved_url, resolved_model, resolved_key)
}

fn main() -> Result<()> {
    // Windows debug derlemelerinde 60 alt komutlu clap derive ağacı varsayılan 1 MB stack'i aşabiliyor.
    #[cfg(all(debug_assertions, windows))]
    let cli = std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(Cli::parse)
        .map_err(|e| anyhow::anyhow!("Argüman ayrıştırma thread'i başlatılamadı: {}", e))?
        .join()
        .map_err(|_| anyhow::anyhow!("Argüman ayrıştırma sırasında beklenmeyen hata oluştu."))?;
    #[cfg(not(all(debug_assertions, windows)))]
    let cli = Cli::parse();

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    runtime.block_on(dispatch_cli(cli))
}

async fn dispatch_cli(cli: Cli) -> Result<()> {
    match cli.command {
        Commands::Copy { source, destination, recursive } => {
            println!("{}", run_copy(&source, &destination, recursive)?);
        }
        Commands::Request { url, method, body, body_file, header } => {
            let final_body = if body_file.is_some() || body.is_some() {
                Some(resolve_text_or_file(body, body_file.as_deref(), "body")?)
            } else {
                None
            };
            let response = run_request(&url, method, final_body, header).await?;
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
        Commands::Probe { urls, file } => {
            let raw = if let Some(path) = file.as_deref() {
                resolve_text_or_file(None, Some(path), "URL listesi")?
            } else {
                urls.join("\n")
            };
            println!("{}", run_probe(&raw).await?);
        }
        Commands::Ws { url, message, message_file, wait_secs } => {
            let msg = if message_file.is_some() || message.is_some() {
                resolve_text_or_file(message, message_file.as_deref(), "mesaj")?
            } else {
                String::new()
            };
            println!("{}", run_ws_send(&url, &msg, wait_secs).await?);
        }
        Commands::Crypto { target } => match target {
            CryptoTarget::Hmac { secret, message, file } => {
                let msg = resolve_text_or_file(message, file.as_deref(), "mesaj")?;
                println!("HMAC-SHA256: {}", run_hmac_sha256_hex(&secret, &msg));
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
        Commands::Clip { text, file } => {
            if file.is_some() || text.is_some() {
                let data = resolve_text_or_file(text, file.as_deref(), "pano metni")?;
                println!("{}", run_clip_write(&data)?);
            } else {
                println!("{}", run_clip_read()?);
            }
        }
        Commands::Json { input, file, action } => {
            let raw = resolve_text_or_file(input, file.as_deref(), "JSON")?;
            println!("{}", run_json(&raw, action)?);
        }
        Commands::Encode { input, file, kind, action } => {
            let raw = resolve_text_or_file(input, file.as_deref(), "metin")?;
            println!("{}", run_encode(&raw, kind, action)?);
        }
        Commands::Jwt { token, file } => {
            let raw = resolve_text_or_file(token, file.as_deref(), "JWT token")?;
            let decoded = run_jwt_decode(&raw)?;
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
            JwtSignTarget::Sign { secret, payload_json, file } => {
                let raw = resolve_text_or_file(payload_json, file.as_deref(), "payload JSON")?;
                println!("{}", run_jwt_sign(&raw, &secret)?);
            }
            JwtSignTarget::Verify { secret, token, file } => {
                let raw = resolve_text_or_file(token, file.as_deref(), "JWT token")?;
                println!("İmza: {}", if run_jwt_verify(&raw, &secret)? { "✓ Geçerli" } else { "✗ Geçersiz" });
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
        Commands::Regex { pattern, text, file, ignore_case } => {
            let raw = resolve_text_or_file(text, file.as_deref(), "test metni")?;
            println!("{}", run_regex_test(&pattern, &raw, ignore_case)?);
        }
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
        Commands::Format { input, file, from, to } => {
            let raw = resolve_text_or_file(input, file.as_deref(), "veri")?;
            println!("{}", run_format_convert(&raw, from, to)?);
        }
        Commands::Qr { content, file, svg } => {
            let raw = resolve_text_or_file(content, file.as_deref(), "QR içeriği")?;
            println!("{}", run_qr(&raw, svg.as_deref())?);
        }
        Commands::Mock { kind, count } => println!("{}", run_mock(kind, count)?),
        Commands::Jq { json_or_query, query, file } => {
            let (json_raw, jq_query) = if let Some(path) = file.as_deref() {
                (resolve_text_or_file(None, Some(path), "JSON")?, json_or_query)
            } else {
                let q = query.ok_or_else(|| {
                    anyhow::anyhow!("JSON doğrudan verildiğinde sorgu argümanı da gereklidir (ör. jq '<json>' 'users[0].email' veya jq 'users[0].email' --file veri.json).")
                })?;
                (json_or_query, q)
            };
            println!("{}", run_jq(&json_raw, &jq_query)?);
        }
        Commands::Sql { query, file, minify } => {
            let raw = resolve_text_or_file(query, file.as_deref(), "SQL sorgusu")?;
            println!("{}", run_sql_format(&raw, minify));
        }
        Commands::Curl { command, file } => {
            let raw = resolve_text_or_file(command, file.as_deref(), "cURL komutu")?;
            println!("{}", run_curl_parse(&raw)?);
        }
        Commands::Escape { input, file, kind, unescape } => {
            let raw = resolve_text_or_file(input, file.as_deref(), "metin")?;
            println!("{}", run_escape(&raw, kind, unescape)?);
        }
        Commands::Text { input, file, action } => {
            let raw = resolve_text_or_file(input, file.as_deref(), "metin")?;
            println!("{}", run_text_tool(&raw, action));
        }
        Commands::Md { markdown, file } => {
            let raw = resolve_text_or_file(markdown, file.as_deref(), "Markdown")?;
            println!("{}", run_markdown_to_html(&raw));
        }
        Commands::Chmod { value } => println!("{}", run_chmod(&value)?),
        Commands::Semver { version, other_or_range } => println!("{}", run_semver_compare(&version, &other_or_range)?),
        Commands::Hexdump { file, max_bytes } => println!("{}", run_hexdump_file(&file, max_bytes)?),
        Commands::Url { url } => println!("{}", run_url_parse(&url)?),
        Commands::Cert { file } => println!("{}", run_cert_inspect(&file)?),
        Commands::Unit { value, from, to } => println!("{}", run_unit_convert(value, &from, &to)?),
        Commands::Gitignore { templates } => println!("{}", run_gitignore(&templates)?),
        Commands::Vector {
            url,
            api_key,
            target,
        } => {
            Box::pin(handle_vector_command(url, api_key, *target)).await?;
        }
        Commands::Secrets {
            path,
            max_findings,
            json,
        } => {
            let report = run_secrets_scan(std::path::Path::new(&path), max_findings)?;
            if json {
                println!("{}", format_vector_pretty(&report)?);
            } else {
                println!("{}", format_secrets_report(&report));
            }
        }
        Commands::PortProc {
            port,
            kill_pid,
            apply,
            json,
        } => {
            if let Some(pid) = kill_pid {
                println!("{}", run_kill_pid(pid, apply)?);
            } else {
                let entries = run_port_proc_find(port)?;
                if json {
                    println!("{}", format_vector_pretty(&entries)?);
                } else {
                    println!("{}", format_port_proc_report(port, &entries));
                }
            }
        }
        Commands::Tail {
            file,
            lines,
            filter,
            ignore_case,
            follow,
            interval_ms,
            max_events,
        } => {
            let opts = TailOptions {
                path: PathBuf::from(file),
                lines,
                filter,
                ignore_case,
            };
            print!("{}", run_tail_snapshot(&opts)?);
            if follow {
                run_tail_follow(&opts, interval_ms, max_events, |line| {
                    println!("{}", line);
                })?;
            }
        }
        Commands::Plugin { action } => match action {
            PluginAction::List => {
                let plugins = discover_plugins();
                println!("{}", format_plugins_list(&plugins));
            }
            PluginAction::Dir => {
                println!("{}", default_plugins_dir().display());
            }
            PluginAction::Info { id } => {
                let plugin = find_plugin(&id)?;
                println!("{}", format_vector_pretty(&plugin.manifest)?);
            }
            PluginAction::InitSample => {
                let dir = create_sample_plugin(&default_plugins_dir())?;
                println!("Örnek eklenti oluşturuldu: {}", dir.display());
            }
            PluginAction::Run { id, args } => {
                let plugin = find_plugin(&id)?;
                let res = run_plugin(&plugin, &args)?;
                if !res.stdout.is_empty() {
                    print!("{}", res.stdout);
                }
                if !res.stderr.is_empty() {
                    eprint!("{}", res.stderr);
                }
                if res.exit_code != 0 {
                    anyhow::bail!(
                        "Eklenti hata koduyla sonlandı: {} ({} ms)",
                        res.exit_code,
                        res.elapsed_ms
                    );
                }
            }
        },
        Commands::Completions { shell } => {
            let mut cmd = Cli::command();
            generate(shell, &mut cmd, "med-cli-rs", &mut std::io::stdout());
        }
    }
    Ok(())
}

async fn handle_vector_command(
    url: Option<String>,
    api_key: Option<String>,
    target: VectorTarget,
) -> Result<()> {
    let qcfg = resolve_qdrant_config(url, api_key);
    match target {
        VectorTarget::Collections => {
            println!(
                "{}",
                format_vector_json(&qdrant_list_collections(&qcfg).await?)?
            );
        }
        VectorTarget::Info { collection } => {
            println!(
                "{}",
                format_vector_json(&qdrant_collection_info(&qcfg, &collection).await?)?
            );
        }
        VectorTarget::Create {
            collection,
            size,
            distance,
        } => {
            println!(
                "{}",
                format_vector_json(
                    &qdrant_create_collection(&qcfg, &collection, size, distance).await?
                )?
            );
        }
        VectorTarget::DeleteCollection { collection } => {
            println!(
                "{}",
                format_vector_json(&qdrant_delete_collection(&qcfg, &collection).await?)?
            );
        }
        VectorTarget::Upsert {
            collection,
            input,
            file,
            batch_size,
        } => {
            let raw = resolve_text_or_file(input, file.as_deref(), "JSON/JSONL nokta verisi")?;
            let points = parse_points_input(&raw)?;
            let count = qdrant_upsert_points(&qcfg, &collection, &points, batch_size).await?;
            println!("✓ {} koleksiyonuna {} nokta yazıldı.", collection, count);
        }
        VectorTarget::Get {
            collection,
            ids,
            with_vector,
        } => {
            let parsed_ids = parse_vector_ids(&ids)?;
            println!(
                "{}",
                format_vector_json(
                    &qdrant_get_points(&qcfg, &collection, &parsed_ids, with_vector).await?
                )?
            );
        }
        VectorTarget::Scroll {
            collection,
            limit,
            offset,
            filter,
            with_vector,
        } => {
            println!(
                "{}",
                format_vector_json(
                    &qdrant_scroll_points(
                        &qcfg,
                        &collection,
                        limit,
                        offset.as_deref(),
                        filter.as_deref(),
                        with_vector
                    )
                    .await?
                )?
            );
        }
        VectorTarget::DeletePoints { collection, ids } => {
            let parsed_ids = parse_vector_ids(&ids)?;
            println!(
                "{}",
                format_vector_json(
                    &qdrant_delete_points(&qcfg, &collection, &parsed_ids).await?
                )?
            );
        }
        VectorTarget::Search(args) => {
            let VectorSearchArgs {
                collection,
                vector,
                text,
                limit,
                filter,
                with_vector,
                embed_url,
                embed_model,
                embed_key,
            } = *args;
            let result = if let Some(vec_raw) = vector {
                let query_vec = parse_float_vector(&vec_raw)?;
                qdrant_search(
                    &qcfg,
                    &collection,
                    &query_vec,
                    limit,
                    filter.as_deref(),
                    with_vector,
                )
                .await?
            } else if let Some(query_text) = text {
                let ecfg = resolve_embedding_config(embed_url, embed_model, embed_key)?;
                qdrant_search_text(
                    &qcfg,
                    &ecfg,
                    &collection,
                    &query_text,
                    limit,
                    filter.as_deref(),
                    with_vector,
                )
                .await?
            } else {
                anyhow::bail!(
                    "Arama için --vector veya --text parametrelerinden birini belirtin."
                );
            };
            println!("{}", format_vector_json(&result)?);
        }
        VectorTarget::Embed {
            text,
            file,
            embed_url,
            embed_model,
            embed_key,
        } => {
            let raw = resolve_text_or_file(text, file.as_deref(), "metin")?;
            let ecfg = resolve_embedding_config(embed_url, embed_model, embed_key)?;
            let vectors = embed_texts(&ecfg, &[raw]).await?;
            println!("{}", format_vector_json(&serde_json::to_value(vectors)?)?);
        }
        VectorTarget::Chunk {
            text,
            file,
            chunk_size,
            overlap,
            source,
            output,
        } => {
            let src_label = source.clone().or_else(|| file.clone());
            let raw = resolve_text_or_file(text, file.as_deref(), "metin")?;
            let chunks = chunk_text_structured(&raw, chunk_size, overlap, src_label.as_deref())?;
            let jsonl = format_chunks_jsonl(&chunks)?;
            if let Some(out_path) = output {
                std::fs::write(&out_path, &jsonl)?;
                println!("✓ {} parça kaydedildi: {}", chunks.len(), out_path);
            } else {
                println!("{}", jsonl);
            }
        }
        VectorTarget::Ingest(args) => {
            let VectorIngestArgs {
                collection,
                text,
                file,
                source,
                chunk_size,
                overlap,
                batch_size,
                auto_create,
                replace_source,
                distance,
                embed_url,
                embed_model,
                embed_key,
            } = *args;
            let src_label = source.clone().or_else(|| file.clone());
            let raw = resolve_text_or_file(text, file.as_deref(), "metin")?;
            let ecfg = resolve_embedding_config(embed_url, embed_model, embed_key)?;
            let report = qdrant_ingest_text_ex(
                &qcfg,
                &ecfg,
                &collection,
                &raw,
                src_label.as_deref(),
                chunk_size,
                overlap,
                batch_size,
                auto_create,
                distance,
                replace_source,
            )
            .await?;
            println!("{}", format_vector_pretty(&report)?);
        }
        VectorTarget::IngestDir(args) => {
            let VectorIngestDirArgs {
                collection,
                dir,
                extensions,
                chunk_size,
                overlap,
                batch_size,
                auto_create,
                replace_source,
                distance,
                embed_url,
                embed_model,
                embed_key,
            } = *args;
            let ecfg = resolve_embedding_config(embed_url, embed_model, embed_key)?;
            let report = qdrant_ingest_dir(
                &qcfg,
                &ecfg,
                &collection,
                &dir,
                &extensions,
                chunk_size,
                overlap,
                batch_size,
                auto_create,
                distance,
                replace_source,
            )
            .await?;
            println!("{}", format_vector_pretty(&report)?);
        }
        VectorTarget::Sources {
            collection,
            max_points,
        } => {
            let sources = qdrant_list_sources(&qcfg, &collection, max_points).await?;
            println!("{}", format_vector_pretty(&sources)?);
        }
        VectorTarget::DeleteSource { collection, source } => {
            println!(
                "{}",
                format_vector_json(&qdrant_delete_by_source(&qcfg, &collection, &source).await?)?
            );
        }
        VectorTarget::Models {
            embed_url,
            embed_key,
        } => {
            let url = embed_url
                .or_else(|| std::env::var("EMBEDDING_URL").ok())
                .unwrap_or_else(|| DEFAULT_EMBEDDING_URL.to_string());
            let key = embed_key
                .or_else(|| std::env::var("EMBEDDING_API_KEY").ok())
                .or_else(|| std::env::var("OPENAI_API_KEY").ok());
            let models = list_openai_models(&url, key.as_deref()).await?;
            for m in models {
                println!("{}", m);
            }
        }
        VectorTarget::Ask(args) => {
            let VectorAskArgs {
                collection,
                question,
                limit,
                min_score,
                source,
                context_only,
                chat_url,
                chat_model,
                chat_key,
                embed_url,
                embed_model,
                embed_key,
            } = *args;
            let ecfg = resolve_embedding_config(embed_url, embed_model, embed_key)?;
            let ccfg = if context_only {
                None
            } else {
                Some(resolve_chat_config(chat_url, chat_model, chat_key)?)
            };
            let res = rag_ask(
                &qcfg,
                &ecfg,
                ccfg.as_ref(),
                &collection,
                &question,
                limit,
                min_score,
                source.as_deref(),
                &[],
            )
            .await?;
            println!("{}", res.answer);
            if !res.hits.is_empty() {
                println!("\n--- Kullanılan Kaynaklar ({} ms) ---", res.elapsed_ms);
                for h in res.hits {
                    let heading_txt = h
                        .heading
                        .as_deref()
                        .map(|s| format!(" | {}", s))
                        .unwrap_or_default();
                    println!(
                        "[Kaynak {}] {} (skor: {:.3}{})",
                        h.rank, h.source, h.score, heading_txt
                    );
                }
            }
        }
    }
    Ok(())
}
