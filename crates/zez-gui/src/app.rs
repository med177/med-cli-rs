//! Uygulama durumu (`MedCliApp`) ve başlangıç kurulumu.

use crate::prelude::*;

#[derive(Clone, Default)]
pub(crate) struct PageOutput {
    pub text: String,
    pub status: Option<(bool, SharedString)>,
    pub output_path: Option<PathBuf>,
}

#[derive(Clone)]
pub(crate) struct HistoryEntry {
    pub page: Page,
    pub time: String,
    pub status: String,
    pub is_error: bool,
    pub output: String,
}

#[derive(Clone, Debug)]
pub(crate) struct RagChatTurn {
    pub is_user: bool,
    pub text: String,
    pub model: Option<String>,
    pub elapsed_ms: Option<u128>,
    pub hits: Vec<RagSourceHit>,
}

/// Araç Kutusu'nun üst `AppShell`'e ilettiği tam kalıcı ayar anlık görüntüsü.
#[derive(Clone, Debug)]
pub(crate) struct ToolkitConfigSnapshot {
    pub(crate) dark_mode: bool,
    pub(crate) lang: Lang,
    pub(crate) favorites: Vec<String>,
    pub(crate) history: Vec<SavedHistoryEntry>,
    pub(crate) vector: SavedVectorSettings,
    pub(crate) presets: Vec<zez::SavedPreset>,
    pub(crate) open_tabs: Vec<String>,
    pub(crate) active_page: String,
    pub(crate) collapsed_groups: Vec<String>,
    pub(crate) sidebar_collapsed: Option<bool>,
    pub(crate) split_layout: Option<bool>,
    pub(crate) main_split_width: Option<f32>,
}

/// `MedCliApp` tarafından üst `AppShell`'e iletilen kalıcı yapılandırma olayları.
#[derive(Clone, Debug)]
pub(crate) enum ToolkitShellEvent {
    ConfigChanged(Box<ToolkitConfigSnapshot>),
}

const SIDEBAR_GROUP_KEYS: [&str; 6] = ["fav", "net", "files", "dev", "vec", "plugins"];

pub(crate) struct MedCliApp {
    pub(crate) runtime: Arc<tokio::runtime::Runtime>,
    pub(crate) active_page: Page,
    pub(crate) dark_mode: bool,
    pub(crate) lang: Lang,
    pub(crate) favorites: Vec<Page>,
    pub(crate) open_tabs: Vec<Page>,
    pub(crate) presets: Vec<zez::SavedPreset>,
    pub(crate) preset_name: Entity<InputState>,
    pub(crate) cancel_flag: Arc<std::sync::atomic::AtomicBool>,
    pub(crate) roadmap: crate::forms_roadmap::RoadmapState,

    // Sidebar arama, komut paleti ve geçmiş
    pub(crate) sidebar_filter: Entity<InputState>,
    pub(crate) collapsed_groups: HashSet<&'static str>,
    pub(crate) palette_open: bool,
    pub(crate) palette_query: Entity<InputState>,
    pub(crate) show_history: bool,
    pub(crate) history_filter: Entity<InputState>,
    pub(crate) history: Vec<HistoryEntry>,
    pub(crate) table_filter: Entity<InputState>,
    pub(crate) table_sort: Option<(usize, bool)>,
    pub(crate) save_path: Entity<InputState>,
    /// `None`: pencere genişliğine göre otomatik gizle/göster.
    pub(crate) sidebar_collapsed: Option<bool>,
    /// `None`: içerik genişliğine göre otomatik yan yana / alt alta yerleşim.
    pub(crate) split_layout: Option<bool>,
    pub(crate) main_split_width: Option<f32>,
    pub(crate) main_split_state: Entity<ResizableState>,

    // Ağ & Güvenlik alanları
    pub(crate) req_url: Entity<InputState>,
    pub(crate) req_method: HttpMethod,
    pub(crate) req_headers: Entity<TextareaState>,
    pub(crate) req_body: Entity<TextareaState>,
    pub(crate) ping_host: Entity<InputState>,
    pub(crate) ping_count: Entity<InputState>,
    pub(crate) port_host: Entity<InputState>,
    pub(crate) port_list: Entity<InputState>,
    pub(crate) port_timeout: Entity<InputState>,
    pub(crate) dl_url: Entity<InputState>,
    pub(crate) dl_output: Entity<InputState>,
    pub(crate) dns_domain: Entity<InputState>,
    pub(crate) dns_server: Entity<InputState>,
    pub(crate) dns_type: DnsRecordType,
    pub(crate) tls_host: Entity<InputState>,
    pub(crate) tls_port: Entity<InputState>,
    pub(crate) headers_url: Entity<InputState>,
    pub(crate) ip_include_public: bool,
    pub(crate) subnet_cidr: Entity<InputState>,
    pub(crate) whois_query: Entity<InputState>,
    pub(crate) whois_server: Entity<InputState>,
    pub(crate) serve_dir: Entity<InputState>,
    pub(crate) serve_bind: Entity<InputState>,
    pub(crate) serve_port: Entity<InputState>,
    pub(crate) serve_stop_tx: Option<watch::Sender<bool>>,
    pub(crate) bench_url: Entity<InputState>,
    pub(crate) bench_total: Entity<InputState>,
    pub(crate) bench_conc: Entity<InputState>,
    pub(crate) lookup_code: Entity<InputState>,
    pub(crate) mac_input: Entity<InputState>,
    pub(crate) mac_count: Entity<InputState>,
    pub(crate) probe_urls: Entity<TextareaState>,
    pub(crate) ws_url: Entity<InputState>,
    pub(crate) ws_message: Entity<TextareaState>,
    pub(crate) crypto_input: Entity<InputState>,
    pub(crate) crypto_secret: Entity<InputState>,
    pub(crate) crypto_iters: Entity<InputState>,

    // Dosya & Sistem alanları
    pub(crate) copy_source: Entity<InputState>,
    pub(crate) copy_destination: Entity<InputState>,
    pub(crate) copy_recursive: bool,
    pub(crate) hash_algo: HashAlgorithm,
    pub(crate) hash_is_file: bool,
    pub(crate) hash_file: Entity<InputState>,
    pub(crate) hash_text: Entity<TextareaState>,
    pub(crate) hash_expected: Entity<InputState>,
    pub(crate) search_root: Entity<InputState>,
    pub(crate) search_name: Entity<InputState>,
    pub(crate) search_content: Entity<InputState>,
    pub(crate) search_limit: Entity<InputState>,
    pub(crate) search_case_sensitive: bool,
    pub(crate) du_path: Entity<InputState>,
    pub(crate) du_max_items: Entity<InputState>,
    pub(crate) archive_action: ArchiveAction,
    pub(crate) archive_source: Entity<InputState>,
    pub(crate) archive_dest: Entity<InputState>,
    pub(crate) dedup_dir: Entity<InputState>,
    pub(crate) rename_dir: Entity<InputState>,
    pub(crate) rename_prefix: Entity<InputState>,
    pub(crate) rename_suffix: Entity<InputState>,
    pub(crate) rename_find: Entity<InputState>,
    pub(crate) rename_replace: Entity<InputState>,
    pub(crate) rename_numbered: bool,
    pub(crate) watch_path: Entity<InputState>,
    pub(crate) watch_interval: Entity<InputState>,
    pub(crate) watch_max_events: Entity<InputState>,
    pub(crate) env_file: Entity<InputState>,
    pub(crate) env_example: Entity<InputState>,
    pub(crate) eol_file: Entity<InputState>,
    pub(crate) loc_dir: Entity<InputState>,
    pub(crate) split_source: Entity<InputState>,
    pub(crate) split_dest: Entity<InputState>,
    pub(crate) split_chunk_kb: Entity<InputState>,
    pub(crate) ps_filter: Entity<InputState>,
    pub(crate) ps_limit: Entity<InputState>,
    pub(crate) clean_dir: Entity<InputState>,
    pub(crate) clip_text: Entity<TextareaState>,

    // Geliştirici Araçları alanları
    pub(crate) json_input: Entity<TextareaState>,
    pub(crate) encode_kind: EncodeKind,
    pub(crate) encode_input: Entity<TextareaState>,
    pub(crate) jwt_input: Entity<TextareaState>,
    pub(crate) jwt_sign_secret: Entity<InputState>,
    pub(crate) jwt_sign_input: Entity<TextareaState>,
    pub(crate) gen_count: Entity<InputState>,
    pub(crate) gen_length: Entity<InputState>,
    pub(crate) gen_upper: bool,
    pub(crate) gen_lower: bool,
    pub(crate) gen_digits: bool,
    pub(crate) gen_symbols: bool,
    pub(crate) time_input: Entity<InputState>,
    pub(crate) regex_pattern: Entity<InputState>,
    pub(crate) regex_text: Entity<TextareaState>,
    pub(crate) regex_ignore_case: bool,
    pub(crate) diff_files_mode: bool,
    pub(crate) diff_left_file: Entity<InputState>,
    pub(crate) diff_right_file: Entity<InputState>,
    pub(crate) diff_left_text: Entity<TextareaState>,
    pub(crate) diff_right_text: Entity<TextareaState>,
    pub(crate) convert_input: Entity<InputState>,
    pub(crate) cron_expr: Entity<InputState>,
    pub(crate) cron_count: Entity<InputState>,
    pub(crate) format_from: DataFormat,
    pub(crate) format_to: DataFormat,
    pub(crate) format_input: Entity<TextareaState>,
    pub(crate) qr_content: Entity<InputState>,
    pub(crate) qr_svg_path: Entity<InputState>,
    pub(crate) mock_kind: MockKind,
    pub(crate) mock_count: Entity<InputState>,
    pub(crate) jq_query: Entity<InputState>,
    pub(crate) jq_input: Entity<TextareaState>,
    pub(crate) sql_input: Entity<TextareaState>,
    pub(crate) curl_input: Entity<TextareaState>,
    pub(crate) escape_kind: EscapeKind,
    pub(crate) escape_input: Entity<TextareaState>,
    pub(crate) text_input: Entity<TextareaState>,
    pub(crate) md_input: Entity<TextareaState>,
    pub(crate) chmod_input: Entity<InputState>,
    pub(crate) semver_left: Entity<InputState>,
    pub(crate) semver_right: Entity<InputState>,
    pub(crate) hexdump_file: Entity<InputState>,
    pub(crate) hexdump_max: Entity<InputState>,
    pub(crate) url_parse_input: Entity<InputState>,
    pub(crate) cert_file: Entity<InputState>,
    pub(crate) unit_value: Entity<InputState>,
    pub(crate) unit_from: Entity<InputState>,
    pub(crate) unit_to: Entity<InputState>,
    pub(crate) gitignore_templates: Entity<InputState>,

    // Vektör DB (Qdrant) & RAG Sohbet alanları
    pub(crate) vec_show_guide: bool,
    pub(crate) vec_auto_fetched: bool,
    pub(crate) vec_qdrant_url: Entity<InputState>,
    pub(crate) vec_qdrant_key: Entity<InputState>,
    pub(crate) vec_collection: Entity<InputState>,
    pub(crate) vec_embed_url: Entity<InputState>,
    pub(crate) vec_embed_model: Entity<InputState>,
    pub(crate) vec_embed_key: Entity<InputState>,
    pub(crate) vec_chat_url: Entity<InputState>,
    pub(crate) vec_chat_model: Entity<InputState>,
    pub(crate) vec_chat_key: Entity<InputState>,
    pub(crate) vec_size: Entity<InputState>,
    pub(crate) vec_limit: Entity<InputState>,
    pub(crate) vec_min_score: Entity<InputState>,
    pub(crate) vec_chunk_size: Entity<InputState>,
    pub(crate) vec_overlap: Entity<InputState>,
    pub(crate) vec_distance: VectorDistance,
    pub(crate) vec_replace_source: bool,
    pub(crate) vec_ingest_dir: Entity<InputState>,
    pub(crate) vec_extensions: Entity<InputState>,
    pub(crate) vec_ids: Entity<InputState>,
    pub(crate) vec_filter: Entity<InputState>,
    pub(crate) vec_source_filter: Option<String>,
    pub(crate) vec_input: Entity<TextareaState>,
    pub(crate) vec_question: Entity<TextareaState>,
    pub(crate) vec_available_models: Vec<String>,
    pub(crate) vec_available_collections: Vec<String>,
    pub(crate) vec_sources: Vec<SourceSummary>,
    pub(crate) vec_chat_history: Vec<RagChatTurn>,
    pub(crate) vec_last_context: String,
    pub(crate) saved_vector_settings: SavedVectorSettings,

    // Yeni pratik araçlar (Port-Proc & Secret Tarayıcı)
    pub(crate) pp_port: Entity<InputState>,
    pub(crate) pp_kill_pid: Entity<InputState>,
    pub(crate) secrets_path: Entity<InputState>,
    pub(crate) secrets_max: Entity<InputState>,
    pub(crate) tail_file: Entity<InputState>,
    pub(crate) tail_lines: Entity<InputState>,
    pub(crate) tail_filter: Entity<InputState>,
    pub(crate) tail_ignore_case: bool,

    // Harici Eklenti Sistemi (plugin.json)
    pub(crate) plugins_list: Vec<zez::LoadedPlugin>,
    pub(crate) plugin_manage_mode: bool,
    pub(crate) selected_plugin_idx: usize,
    pub(crate) plugin_param_inputs: Vec<(String, Entity<InputState>)>,
    pub(crate) plugin_extra_args: Entity<InputState>,

    // Çıktı ve çalışma durumu
    pub(crate) is_running: bool,
    pub(crate) last_status: Option<(bool, SharedString)>,
    pub(crate) last_output_path: Option<PathBuf>,
    pub(crate) page_outputs: HashMap<Page, PageOutput>,
    pub(crate) qr_preview: Option<QrPreview>,
    pub(crate) color_preview: Option<(u8, u8, u8)>,
    pub(crate) output_state: Entity<TextareaState>,
    /// `None`: sayfa türüne göre otomatik (RAG Sohbet Markdown, diğerleri Ham Metin).
    pub(crate) output_view: Option<OutputViewMode>,
    pub(crate) _subscriptions: Vec<Subscription>,
}

impl EventEmitter<ToolkitShellEvent> for MedCliApp {}

impl MedCliApp {
    pub(crate) fn from_startup_data(
        data: crate::startup::StartupData,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let runtime = data.runtime;
        let saved = data.saved;
        let plugins_list = data.plugins;
        let dark_mode = if !saved.language.is_empty() {
            saved.dark_mode
        } else {
            theme::sync_initial_theme(window, cx)
        };
        let lang = Lang::from_code(&saved.language);
        let favorites: Vec<Page> = saved
            .favorites
            .iter()
            .filter_map(|id| Page::from_id(id))
            .collect();
        let presets = saved.presets.clone();
        let mut open_tabs: Vec<Page> = saved
            .open_tabs
            .iter()
            .filter_map(|id| Page::from_id(id))
            .collect();
        let history: Vec<HistoryEntry> = saved
            .history
            .into_iter()
            .filter_map(|h| {
                Some(HistoryEntry {
                    page: Page::from_id(&h.tool_id)?,
                    time: h.time,
                    status: h.status,
                    is_error: h.is_error,
                    output: h.output,
                })
            })
            .collect();

        let inp = |ph: &'static str, def: &str, w: &mut Window, cx: &mut Context<Self>| {
            let def_owned = def.to_string();
            cx.new(|cx| {
                let st = InputState::new(w, cx).placeholder(ph);
                if def_owned.is_empty() {
                    st
                } else {
                    st.default_value(def_owned)
                }
            })
        };
        let ta = |ph: &'static str, w: &mut Window, cx: &mut Context<Self>| {
            cx.new(|cx| TextareaState::new(w, cx).placeholder(ph))
        };

        let sidebar_filter = inp("Araç filtrele...", "", window, cx);
        let palette_query = inp("Araç adı veya açıklama yazın...", "", window, cx);
        let history_filter = inp("Geçmişte ara...", "", window, cx);
        let table_filter = inp("Tabloda filtrele...", "", window, cx);
        let filter_sub = cx.subscribe(&sidebar_filter, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        let palette_sub = cx.subscribe(&palette_query, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        let hist_filter_sub = cx.subscribe(&history_filter, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        let tbl_filter_sub = cx.subscribe(&table_filter, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        let sv = saved.vector;
        let pick = |val: &str, fallback: &str| -> String {
            if val.trim().is_empty() {
                fallback.to_string()
            } else {
                val.trim().to_string()
            }
        };
        let vec_q_url = pick(&sv.qdrant_url, DEFAULT_QDRANT_URL);
        let vec_col = pick(&sv.collection, "docs");
        let vec_e_url = pick(&sv.embed_url, DEFAULT_EMBEDDING_URL);
        let vec_e_model = pick(&sv.embed_model, DEFAULT_EMBEDDING_MODEL);
        let vec_c_url = pick(&sv.chat_url, DEFAULT_CHAT_URL);
        let vec_c_model = pick(&sv.chat_model, DEFAULT_CHAT_MODEL);
        let vec_c_size = pick(&sv.chunk_size, "800");
        let vec_ov = pick(&sv.overlap, "100");
        let vec_tk = pick(&sv.top_k, "5");
        let vec_ms = pick(&sv.min_score, "0.25");
        let vec_ext = pick(&sv.extensions, DEFAULT_INGEST_EXTENSIONS);
        let vec_replace_source = sv.replace_source;
        let saved_vector_settings = SavedVectorSettings {
            qdrant_url: vec_q_url.clone(),
            collection: vec_col.clone(),
            embed_url: vec_e_url.clone(),
            embed_model: vec_e_model.clone(),
            chat_url: vec_c_url.clone(),
            chat_model: vec_c_model.clone(),
            chunk_size: vec_c_size.clone(),
            overlap: vec_ov.clone(),
            top_k: vec_tk.clone(),
            min_score: vec_ms.clone(),
            extensions: vec_ext.clone(),
            replace_source: vec_replace_source,
        };

        let initial_page = saved
            .toolkit_active_page
            .as_deref()
            .and_then(Page::from_id)
            .or_else(|| favorites.first().copied())
            .unwrap_or(Page::Request);
        if !open_tabs.contains(&initial_page) {
            open_tabs.insert(0, initial_page);
        }
        let preset_name = inp("Ön ayar adı...", "", window, cx);
        let roadmap = crate::forms_roadmap::RoadmapState::new(window, cx);
        let initial_collapsed: HashSet<&'static str> =
            if let Some(saved_groups) = saved.toolkit_collapsed_groups {
                SIDEBAR_GROUP_KEYS
                    .into_iter()
                    .filter(|k| saved_groups.iter().any(|sg| sg == k))
                    .collect()
            } else {
                let mut defaults: HashSet<&'static str> = ["net", "files", "dev", "vec", "plugins"]
                    .into_iter()
                    .collect();
                // Favori yoksa Ağ & Güvenlik açık gelsin ki başlangıç ekranı boş kalmasın
                if favorites.is_empty() {
                    defaults.remove("net");
                }
                defaults
            };
        let main_split_state = cx.new(|_| ResizableState::default());

        let mut app = Self {
            runtime,
            active_page: initial_page,
            dark_mode,
            lang,
            favorites,
            open_tabs,
            presets,
            preset_name,
            cancel_flag: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            roadmap,
            sidebar_filter,
            collapsed_groups: initial_collapsed,
            palette_open: false,
            palette_query,
            show_history: false,
            history_filter,
            history,
            table_filter,
            table_sort: None,
            save_path: inp("./cikti.txt", "", window, cx),
            sidebar_collapsed: saved.toolkit_sidebar_collapsed,
            split_layout: saved.toolkit_split_layout,
            main_split_width: saved.toolkit_main_split_width,
            main_split_state,

            req_url: inp("https://httpbin.org/get", "https://httpbin.org/get", window, cx),
            req_method: HttpMethod::Get,
            req_headers: ta("Her satıra bir başlık yazın:\nAccept: application/json", window, cx),
            req_body: ta("{\"mesaj\": \"merhaba\"}", window, cx),
            ping_host: inp("Ör. 8.8.8.8", "8.8.8.8", window, cx),
            ping_count: inp("4", "4", window, cx),
            port_host: inp("127.0.0.1", "127.0.0.1", window, cx),
            port_list: inp("80,443,8080", "80,443", window, cx),
            port_timeout: inp("500", "500", window, cx),
            dl_url: inp("https://example.com/dosya", "", window, cx),
            dl_output: inp("./indirilenler/", "", window, cx),
            dns_domain: inp("example.com", "example.com", window, cx),
            dns_server: inp("Varsayılan: sistem / 1.1.1.1", "", window, cx),
            dns_type: DnsRecordType::A,
            tls_host: inp("example.com", "example.com", window, cx),
            tls_port: inp("443", "443", window, cx),
            headers_url: inp("https://example.com", "https://example.com", window, cx),
            ip_include_public: false,
            subnet_cidr: inp("192.168.1.0/24", "192.168.1.0/24", window, cx),
            whois_query: inp("example.com", "example.com", window, cx),
            whois_server: inp("Varsayılan: otomatik IANA", "", window, cx),
            serve_dir: inp(".", ".", window, cx),
            serve_bind: inp("127.0.0.1", "127.0.0.1", window, cx),
            serve_port: inp("8080", "8080", window, cx),
            serve_stop_tx: None,
            bench_url: inp("https://httpbin.org/get", "https://httpbin.org/get", window, cx),
            bench_total: inp("20", "20", window, cx),
            bench_conc: inp("5", "5", window, cx),
            lookup_code: inp("404 veya 5432", "404", window, cx),
            mac_input: inp("aa-bb-cc-dd-ee-ff", "aa-bb-cc-dd-ee-ff", window, cx),
            mac_count: inp("3", "3", window, cx),
            probe_urls: ta("https://example.com\nhttps://httpbin.org/status/200", window, cx),
            ws_url: inp("wss://echo.websocket.org", "wss://echo.websocket.org", window, cx),
            ws_message: ta("merhaba websocket", window, cx),
            crypto_input: inp("mesaj veya şifre", "", window, cx),
            crypto_secret: inp("secret / salt", "", window, cx),
            crypto_iters: inp("10000", "10000", window, cx),

            copy_source: inp("Ör. src/main.rs", "", window, cx),
            copy_destination: inp("Ör. ./backup", "", window, cx),
            copy_recursive: false,
            hash_algo: HashAlgorithm::Sha256,
            hash_is_file: true,
            hash_file: inp("Cargo.toml", "", window, cx),
            hash_text: ta("Hash alınacak metin...", window, cx),
            hash_expected: inp("Beklenen hash (opsiyonel)", "", window, cx),
            search_root: inp(".", ".", window, cx),
            search_name: inp("Ör. .rs", "", window, cx),
            search_content: inp("Ör. run_copy", "", window, cx),
            search_limit: inp("100", "100", window, cx),
            search_case_sensitive: false,
            du_path: inp(".", ".", window, cx),
            du_max_items: inp("25", "25", window, cx),
            archive_action: ArchiveAction::Create,
            archive_source: inp("src veya paket.zip", "", window, cx),
            archive_dest: inp("paket.zip veya ./cikti", "", window, cx),
            dedup_dir: inp(".", ".", window, cx),
            rename_dir: inp("Hedef klasör", "", window, cx),
            rename_prefix: inp("yeni_", "", window, cx),
            rename_suffix: inp("_v2", "", window, cx),
            rename_find: inp("Aranacak", "", window, cx),
            rename_replace: inp("Yerine", "", window, cx),
            rename_numbered: false,
            watch_path: inp(".", ".", window, cx),
            watch_interval: inp("500", "500", window, cx),
            watch_max_events: inp("3", "3", window, cx),
            env_file: inp(".env", ".env", window, cx),
            env_example: inp(".env.example", ".env.example", window, cx),
            eol_file: inp("Cargo.toml", "Cargo.toml", window, cx),
            loc_dir: inp(".", ".", window, cx),
            split_source: inp("dosya.bin veya dosya.bin.part001", "", window, cx),
            split_dest: inp("./parcalar veya birlesik.bin", "", window, cx),
            split_chunk_kb: inp("1024", "1024", window, cx),
            ps_filter: inp("Süreç adı...", "", window, cx),
            ps_limit: inp("30", "30", window, cx),
            clean_dir: inp(".", ".", window, cx),
            clip_text: ta("Panoya yazılacak metin...", window, cx),

            json_input: ta("{\"ad\":\"zez\",\"surum\":1}", window, cx),
            encode_kind: EncodeKind::Base64,
            encode_input: ta("Kodlanacak veya çözülecek metin...", window, cx),
            jwt_input: ta("eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9...", window, cx),
            jwt_sign_secret: inp("gizli-anahtar", "gizli-anahtar", window, cx),
            jwt_sign_input: ta("{\"sub\":\"123\",\"role\":\"admin\"}", window, cx),
            gen_count: inp("1", "1", window, cx),
            gen_length: inp("20", "20", window, cx),
            gen_upper: true,
            gen_lower: true,
            gen_digits: true,
            gen_symbols: true,
            time_input: inp("1700000000 veya 2026-12-22 15:30:00", "", window, cx),
            regex_pattern: inp(r"\w+@\w+\.\w+", r"\w+@\w+\.\w+", window, cx),
            regex_text: ta("İletişim: test@ornek.com ve info@demo.dev", window, cx),
            regex_ignore_case: false,
            diff_files_mode: false,
            diff_left_file: inp("a.txt", "", window, cx),
            diff_right_file: inp("b.txt", "", window, cx),
            diff_left_text: ta("İlk metin...", window, cx),
            diff_right_text: ta("İkinci metin...", window, cx),
            convert_input: inp("#3b82f6", "#3b82f6", window, cx),
            cron_expr: inp("*/15 9-17 * * 1-5", "*/15 9-17 * * 1-5", window, cx),
            cron_count: inp("5", "5", window, cx),
            format_from: DataFormat::Json,
            format_to: DataFormat::Yaml,
            format_input: ta("{\"ad\":\"Ali\",\"yas\":30}", window, cx),
            qr_content: inp("https://example.com", "https://example.com", window, cx),
            qr_svg_path: inp("Opsiyonel: ./qr.svg", "", window, cx),
            mock_kind: MockKind::Lorem,
            mock_count: inp("3", "3", window, cx),
            jq_query: inp("users[0].email", "users[0].email", window, cx),
            jq_input: ta("{\"users\":[{\"email\":\"ali@ornek.com\"}]}", window, cx),
            sql_input: ta("select id, name from users where active = 1 order by id", window, cx),
            curl_input: ta("curl -X POST -H 'Content-Type: application/json' -d '{\"a\":1}' https://example.com/api", window, cx),
            escape_kind: EscapeKind::Json,
            escape_input: ta("Merhaba \"dünya\"\n<test>", window, cx),
            text_input: ta("merhaba dunya\nsatir iki", window, cx),
            md_input: ta("# Başlık\n\nMerhaba **dünya** ve `kod`", window, cx),
            chmod_input: inp("755 veya rwxr-xr-x", "755", window, cx),
            semver_left: inp("1.5.3", "1.5.3", window, cx),
            semver_right: inp("^1.2.0", "^1.2.0", window, cx),
            hexdump_file: inp("Cargo.toml", "Cargo.toml", window, cx),
            hexdump_max: inp("512", "512", window, cx),
            url_parse_input: inp("https://example.com:8443/api?a=1&b=2#top", "https://example.com:8443/api?a=1&b=2#top", window, cx),
            cert_file: inp("cert.pem veya cert.crt", "", window, cx),
            unit_value: inp("1", "1", window, cx),
            unit_from: inp("GiB", "GiB", window, cx),
            unit_to: inp("MiB", "MiB", window, cx),
            gitignore_templates: inp("rust,vscode,windows", "rust,vscode,windows", window, cx),

            vec_show_guide: true,
            vec_auto_fetched: false,
            vec_qdrant_url: inp(DEFAULT_QDRANT_URL, &vec_q_url, window, cx),
            vec_qdrant_key: inp("Opsiyonel (Cloud)", "", window, cx),
            vec_collection: inp("ornek_koleksiyon", &vec_col, window, cx),
            vec_embed_url: inp(DEFAULT_EMBEDDING_URL, &vec_e_url, window, cx),
            vec_embed_model: inp(DEFAULT_EMBEDDING_MODEL, &vec_e_model, window, cx),
            vec_embed_key: inp("Opsiyonel", "", window, cx),
            vec_chat_url: inp(DEFAULT_CHAT_URL, &vec_c_url, window, cx),
            vec_chat_model: inp(DEFAULT_CHAT_MODEL, &vec_c_model, window, cx),
            vec_chat_key: inp("Opsiyonel", "", window, cx),
            vec_size: inp("1024", "1024", window, cx),
            vec_limit: inp("5", &vec_tk, window, cx),
            vec_min_score: inp("0.25", &vec_ms, window, cx),
            vec_chunk_size: inp("800", &vec_c_size, window, cx),
            vec_overlap: inp("100", &vec_ov, window, cx),
            vec_distance: VectorDistance::Cosine,
            vec_replace_source,
            vec_ingest_dir: inp("İndekslenecek klasör yolu...", "", window, cx),
            vec_extensions: inp(DEFAULT_INGEST_EXTENSIONS, &vec_ext, window, cx),
            vec_ids: inp("1,2 veya uuid (ingest için kaynak adı)", "", window, cx),
            vec_filter: inp("{\"must\":[{\"key\":\"source\",\"match\":{\"value\":\"not.md\"}}]}", "", window, cx),
            vec_source_filter: None,
            vec_input: ta("Metin, [0.1, 0.2] vektör veya JSON/JSONL noktaları...", window, cx),
            vec_question: ta("Yüklediğiniz kaynaklar hakkında sorunuzu yazın...", window, cx),
            vec_available_models: Vec::new(),
            vec_available_collections: Vec::new(),
            vec_sources: Vec::new(),
            vec_chat_history: Vec::new(),
            vec_last_context: String::new(),
            saved_vector_settings,

            pp_port: inp("3000", "8080", window, cx),
            pp_kill_pid: inp("Opsiyonel PID", "", window, cx),
            secrets_path: inp(".", ".", window, cx),
            secrets_max: inp("100", "100", window, cx),
            tail_file: inp("app.log", "", window, cx),
            tail_lines: inp("100", "100", window, cx),
            tail_filter: inp("ERROR|WARN", "", window, cx),
            tail_ignore_case: true,

            plugins_list,
            plugin_manage_mode: true,
            selected_plugin_idx: 0,
            plugin_param_inputs: Vec::new(),
            plugin_extra_args: inp("--flag value", "", window, cx),

            is_running: false,
            last_status: None,
            last_output_path: None,
            page_outputs: HashMap::new(),
            qr_preview: None,
            color_preview: None,
            output_state: ta(initial_page.output_placeholder_for(lang), window, cx),
            output_view: None,
            _subscriptions: vec![filter_sub, palette_sub, hist_filter_sub, tbl_filter_sub],
        };
        if lang == Lang::En {
            crate::locales::set_active_lang(lang);
            app.apply_language_placeholders(lang, window, cx);
            window.set_window_title(crate::locales::tr("zez_87_tool_desktop_kit"));
        } else {
            crate::locales::set_active_lang(lang);
        }
        if matches!(
            initial_page,
            Page::VectorChat | Page::VectorIngest | Page::VectorManage
        ) {
            app.auto_fetch_vector_metadata(window, cx);
        }
        app.rebuild_plugin_param_inputs(window, cx);
        app
    }

    pub(crate) fn tr_ui(&self, text: impl Into<SharedString>) -> SharedString {
        crate::i18n::ui_key(text)
    }

    pub(crate) fn config_snapshot(&self) -> ToolkitConfigSnapshot {
        let mut collapsed_groups: Vec<String> = self
            .collapsed_groups
            .iter()
            .map(|k| (*k).to_string())
            .collect();
        collapsed_groups.sort();
        ToolkitConfigSnapshot {
            dark_mode: self.dark_mode,
            lang: self.lang,
            favorites: self.favorites.iter().map(|p| p.id().to_string()).collect(),
            history: self
                .history
                .iter()
                .map(|h| SavedHistoryEntry {
                    tool_id: h.page.id().to_string(),
                    tool_label: h.page.sidebar_label().to_string(),
                    time: h.time.clone(),
                    status: h.status.clone(),
                    is_error: h.is_error,
                    output: h.output.clone(),
                })
                .collect(),
            vector: self.saved_vector_settings.clone(),
            presets: self.presets.clone(),
            open_tabs: self.open_tabs.iter().map(|p| p.id().to_string()).collect(),
            active_page: self.active_page.id().to_string(),
            collapsed_groups,
            sidebar_collapsed: self.sidebar_collapsed,
            split_layout: self.split_layout,
            main_split_width: self.main_split_width,
        }
    }

    pub(crate) fn persist_config(&self, cx: &mut Context<Self>) {
        cx.emit(ToolkitShellEvent::ConfigChanged(Box::new(
            self.config_snapshot(),
        )));
    }

    pub(crate) fn snapshot_and_persist_vector_settings(&mut self, cx: &mut Context<Self>) {
        self.saved_vector_settings = SavedVectorSettings {
            qdrant_url: self.vec_qdrant_url.read(cx).value().trim().to_string(),
            collection: self.vec_collection.read(cx).value().trim().to_string(),
            embed_url: self.vec_embed_url.read(cx).value().trim().to_string(),
            embed_model: self.vec_embed_model.read(cx).value().trim().to_string(),
            chat_url: self.vec_chat_url.read(cx).value().trim().to_string(),
            chat_model: self.vec_chat_model.read(cx).value().trim().to_string(),
            chunk_size: self.vec_chunk_size.read(cx).value().trim().to_string(),
            overlap: self.vec_overlap.read(cx).value().trim().to_string(),
            top_k: self.vec_limit.read(cx).value().trim().to_string(),
            min_score: self.vec_min_score.read(cx).value().trim().to_string(),
            extensions: self.vec_extensions.read(cx).value().trim().to_string(),
            replace_source: self.vec_replace_source,
        };
        self.persist_config(cx);
    }

    pub(crate) fn toggle_favorite(&mut self, page: Page, cx: &mut Context<Self>) {
        if let Some(pos) = self.favorites.iter().position(|&p| p == page) {
            self.favorites.remove(pos);
        } else {
            self.favorites.push(page);
        }
        self.persist_config(cx);
        cx.notify();
    }
}
