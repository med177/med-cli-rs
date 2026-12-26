//! Araç Kutusu form gruplarının tembel (lazy) başlatılan `Entity` durumları.
//! Başlangıçta yalnızca etkin sayfanın grubu oluşturulur; diğer gruplar ilk açılışta
//! `Option<Box<...>>` olarak yaratılır.

use crate::prelude::*;

fn make_inp(
    ph: &'static str,
    def: &str,
    w: &mut Window,
    cx: &mut Context<MedCliApp>,
) -> Entity<InputState> {
    let def_owned = def.to_string();
    cx.new(|cx| {
        let st = InputState::new(w, cx).placeholder(ph);
        if def_owned.is_empty() {
            st
        } else {
            st.default_value(def_owned)
        }
    })
}

fn make_ta(ph: &'static str, w: &mut Window, cx: &mut Context<MedCliApp>) -> Entity<TextareaState> {
    cx.new(|cx| TextareaState::new(w, cx).placeholder(ph))
}

fn set_in_ph(
    e: &Entity<InputState>,
    key: &'static str,
    lang: Lang,
    w: &mut Window,
    cx: &mut Context<MedCliApp>,
) {
    let ph = crate::locales::translate(key, lang);
    e.update(cx, |st, cx| st.set_placeholder(ph, w, cx));
}

fn set_ta_ph(
    e: &Entity<TextareaState>,
    key: &'static str,
    lang: Lang,
    w: &mut Window,
    cx: &mut Context<MedCliApp>,
) {
    let ph = crate::locales::translate(key, lang);
    e.update(cx, |st, cx| st.set_placeholder(ph, w, cx));
}

/// Form gruplarının tembel başlatma anahtarı.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum FormGroup {
    Network,
    Files,
    Devtools,
    Vector,
    Roadmap,
    Plugins,
}

/// Verilen sayfanın ait olduğu form grubunu döner.
pub(crate) fn page_form_group(page: Page) -> FormGroup {
    if crate::forms_roadmap::is_roadmap_page(page) {
        return FormGroup::Roadmap;
    }
    match page {
        Page::Request
        | Page::Ping
        | Page::Port
        | Page::Download
        | Page::Dns
        | Page::Tls
        | Page::Headers
        | Page::Ip
        | Page::Subnet
        | Page::Whois
        | Page::Serve
        | Page::Bench
        | Page::Lookup
        | Page::Mac
        | Page::Probe
        | Page::Ws
        | Page::Crypto
        | Page::PortProc => FormGroup::Network,

        Page::Copy
        | Page::Hash
        | Page::Search
        | Page::Du
        | Page::Archive
        | Page::Dedup
        | Page::Rename
        | Page::Watch
        | Page::Sysinfo
        | Page::Env
        | Page::Eol
        | Page::Loc
        | Page::Split
        | Page::Ps
        | Page::Clean
        | Page::Clip
        | Page::Secrets
        | Page::Tail => FormGroup::Files,

        Page::VectorChat | Page::VectorIngest | Page::VectorManage => FormGroup::Vector,

        Page::Plugins => FormGroup::Plugins,

        _ => FormGroup::Devtools,
    }
}

/// Ağ & Güvenlik araçları (`18` sayfa, `35` GPUI entity).
pub(crate) struct NetworkFormState {
    pub(crate) req_url: Entity<InputState>,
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
    pub(crate) tls_host: Entity<InputState>,
    pub(crate) tls_port: Entity<InputState>,
    pub(crate) headers_url: Entity<InputState>,
    pub(crate) subnet_cidr: Entity<InputState>,
    pub(crate) whois_query: Entity<InputState>,
    pub(crate) whois_server: Entity<InputState>,
    pub(crate) serve_dir: Entity<InputState>,
    pub(crate) serve_bind: Entity<InputState>,
    pub(crate) serve_port: Entity<InputState>,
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
    pub(crate) pp_port: Entity<InputState>,
    pub(crate) pp_kill_pid: Entity<InputState>,
}

impl NetworkFormState {
    pub(crate) fn new(lang: Lang, window: &mut Window, cx: &mut Context<MedCliApp>) -> Self {
        let state = Self {
            req_url: make_inp(
                "https://httpbin.org/get",
                "https://httpbin.org/get",
                window,
                cx,
            ),
            req_headers: make_ta(
                "Her satıra bir başlık yazın:\nAccept: application/json",
                window,
                cx,
            ),
            req_body: make_ta("{\"mesaj\": \"merhaba\"}", window, cx),
            ping_host: make_inp("Ör. 8.8.8.8", "8.8.8.8", window, cx),
            ping_count: make_inp("4", "4", window, cx),
            port_host: make_inp("127.0.0.1", "127.0.0.1", window, cx),
            port_list: make_inp("80,443,8080", "80,443", window, cx),
            port_timeout: make_inp("500", "500", window, cx),
            dl_url: make_inp("https://example.com/dosya", "", window, cx),
            dl_output: make_inp("./indirilenler/", "", window, cx),
            dns_domain: make_inp("example.com", "example.com", window, cx),
            dns_server: make_inp("Varsayılan: sistem / 1.1.1.1", "", window, cx),
            tls_host: make_inp("example.com", "example.com", window, cx),
            tls_port: make_inp("443", "443", window, cx),
            headers_url: make_inp("https://example.com", "https://example.com", window, cx),
            subnet_cidr: make_inp("192.168.1.0/24", "192.168.1.0/24", window, cx),
            whois_query: make_inp("example.com", "example.com", window, cx),
            whois_server: make_inp("Varsayılan: otomatik IANA", "", window, cx),
            serve_dir: make_inp(".", ".", window, cx),
            serve_bind: make_inp("127.0.0.1", "127.0.0.1", window, cx),
            serve_port: make_inp("8080", "8080", window, cx),
            bench_url: make_inp(
                "https://httpbin.org/get",
                "https://httpbin.org/get",
                window,
                cx,
            ),
            bench_total: make_inp("20", "20", window, cx),
            bench_conc: make_inp("5", "5", window, cx),
            lookup_code: make_inp("404 veya 5432", "404", window, cx),
            mac_input: make_inp("aa-bb-cc-dd-ee-ff", "aa-bb-cc-dd-ee-ff", window, cx),
            mac_count: make_inp("3", "3", window, cx),
            probe_urls: make_ta(
                "https://example.com\nhttps://httpbin.org/status/200",
                window,
                cx,
            ),
            ws_url: make_inp(
                "wss://echo.websocket.org",
                "wss://echo.websocket.org",
                window,
                cx,
            ),
            ws_message: make_ta("merhaba websocket", window, cx),
            crypto_input: make_inp("mesaj veya şifre", "", window, cx),
            crypto_secret: make_inp("secret / salt", "", window, cx),
            crypto_iters: make_inp("10000", "10000", window, cx),
            pp_port: make_inp("3000", "8080", window, cx),
            pp_kill_pid: make_inp("Opsiyonel PID", "", window, cx),
        };
        if lang == Lang::En {
            state.apply_placeholders(lang, window, cx);
        }
        state
    }

    pub(crate) fn apply_placeholders(
        &self,
        lang: Lang,
        window: &mut Window,
        cx: &mut Context<MedCliApp>,
    ) {
        set_ta_ph(&self.req_headers, "ph_req_headers", lang, window, cx);
        set_in_ph(&self.ping_host, "ph_ping_host", lang, window, cx);
        set_in_ph(&self.dl_output, "ph_dl_output", lang, window, cx);
        set_in_ph(&self.dns_server, "ph_dns_server", lang, window, cx);
        set_in_ph(&self.whois_server, "ph_whois_server", lang, window, cx);
        set_in_ph(&self.lookup_code, "ph_lookup_code", lang, window, cx);
        set_in_ph(&self.crypto_input, "ph_crypto_input", lang, window, cx);
        set_in_ph(&self.pp_kill_pid, "ph_pp_kill_pid", lang, window, cx);
    }
}

/// Dosya & Sistem araçları (`18` sayfa, `38` GPUI entity).
pub(crate) struct FilesFormState {
    pub(crate) copy_source: Entity<InputState>,
    pub(crate) copy_destination: Entity<InputState>,
    pub(crate) hash_file: Entity<InputState>,
    pub(crate) hash_text: Entity<TextareaState>,
    pub(crate) hash_expected: Entity<InputState>,
    pub(crate) search_root: Entity<InputState>,
    pub(crate) search_name: Entity<InputState>,
    pub(crate) search_content: Entity<InputState>,
    pub(crate) search_limit: Entity<InputState>,
    pub(crate) du_path: Entity<InputState>,
    pub(crate) du_max_items: Entity<InputState>,
    pub(crate) archive_source: Entity<InputState>,
    pub(crate) archive_dest: Entity<InputState>,
    pub(crate) dedup_dir: Entity<InputState>,
    pub(crate) rename_dir: Entity<InputState>,
    pub(crate) rename_prefix: Entity<InputState>,
    pub(crate) rename_suffix: Entity<InputState>,
    pub(crate) rename_find: Entity<InputState>,
    pub(crate) rename_replace: Entity<InputState>,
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
    pub(crate) secrets_path: Entity<InputState>,
    pub(crate) secrets_max: Entity<InputState>,
    pub(crate) tail_file: Entity<InputState>,
    pub(crate) tail_lines: Entity<InputState>,
    pub(crate) tail_filter: Entity<InputState>,
}

impl FilesFormState {
    pub(crate) fn new(lang: Lang, window: &mut Window, cx: &mut Context<MedCliApp>) -> Self {
        let state = Self {
            copy_source: make_inp("Ör. src/main.rs", "", window, cx),
            copy_destination: make_inp("Ör. ./backup", "", window, cx),
            hash_file: make_inp("Cargo.toml", "", window, cx),
            hash_text: make_ta("Hash alınacak metin...", window, cx),
            hash_expected: make_inp("Beklenen hash (opsiyonel)", "", window, cx),
            search_root: make_inp(".", ".", window, cx),
            search_name: make_inp("Ör. .rs", "", window, cx),
            search_content: make_inp("Ör. run_copy", "", window, cx),
            search_limit: make_inp("100", "100", window, cx),
            du_path: make_inp(".", ".", window, cx),
            du_max_items: make_inp("25", "25", window, cx),
            archive_source: make_inp("src veya paket.zip", "", window, cx),
            archive_dest: make_inp("paket.zip veya ./cikti", "", window, cx),
            dedup_dir: make_inp(".", ".", window, cx),
            rename_dir: make_inp("Hedef klasör", "", window, cx),
            rename_prefix: make_inp("yeni_", "", window, cx),
            rename_suffix: make_inp("_v2", "", window, cx),
            rename_find: make_inp("Aranacak", "", window, cx),
            rename_replace: make_inp("Yerine", "", window, cx),
            watch_path: make_inp(".", ".", window, cx),
            watch_interval: make_inp("500", "500", window, cx),
            watch_max_events: make_inp("3", "3", window, cx),
            env_file: make_inp(".env", ".env", window, cx),
            env_example: make_inp(".env.example", ".env.example", window, cx),
            eol_file: make_inp("Cargo.toml", "Cargo.toml", window, cx),
            loc_dir: make_inp(".", ".", window, cx),
            split_source: make_inp("dosya.bin veya dosya.bin.part001", "", window, cx),
            split_dest: make_inp("./parcalar veya birlesik.bin", "", window, cx),
            split_chunk_kb: make_inp("1024", "1024", window, cx),
            ps_filter: make_inp("Süreç adı...", "", window, cx),
            ps_limit: make_inp("30", "30", window, cx),
            clean_dir: make_inp(".", ".", window, cx),
            clip_text: make_ta("Panoya yazılacak metin...", window, cx),
            secrets_path: make_inp(".", ".", window, cx),
            secrets_max: make_inp("100", "100", window, cx),
            tail_file: make_inp("app.log", "", window, cx),
            tail_lines: make_inp("100", "100", window, cx),
            tail_filter: make_inp("ERROR|WARN", "", window, cx),
        };
        if lang == Lang::En {
            state.apply_placeholders(lang, window, cx);
        }
        state
    }

    pub(crate) fn apply_placeholders(
        &self,
        lang: Lang,
        window: &mut Window,
        cx: &mut Context<MedCliApp>,
    ) {
        set_in_ph(&self.copy_source, "ph_copy_source", lang, window, cx);
        set_in_ph(
            &self.copy_destination,
            "ph_copy_destination",
            lang,
            window,
            cx,
        );
        set_ta_ph(&self.hash_text, "ph_hash_text", lang, window, cx);
        set_in_ph(&self.hash_expected, "ph_hash_expected", lang, window, cx);
        set_in_ph(&self.search_name, "ph_search_name", lang, window, cx);
        set_in_ph(&self.search_content, "ph_search_content", lang, window, cx);
        set_in_ph(&self.archive_source, "ph_archive_source", lang, window, cx);
        set_in_ph(&self.archive_dest, "ph_archive_dest", lang, window, cx);
        set_in_ph(&self.rename_dir, "ph_rename_dir", lang, window, cx);
        set_in_ph(&self.rename_find, "ph_rename_find", lang, window, cx);
        set_in_ph(&self.rename_replace, "ph_rename_replace", lang, window, cx);
        set_in_ph(&self.split_source, "ph_split_source", lang, window, cx);
        set_in_ph(&self.split_dest, "ph_split_dest", lang, window, cx);
        set_in_ph(&self.ps_filter, "ph_ps_filter", lang, window, cx);
        set_ta_ph(&self.clip_text, "ph_clip_text", lang, window, cx);
    }
}

/// Geliştirici araçları (`26` sayfa, `39` GPUI entity).
pub(crate) struct DevtoolsFormState {
    pub(crate) json_input: Entity<TextareaState>,
    pub(crate) encode_input: Entity<TextareaState>,
    pub(crate) jwt_input: Entity<TextareaState>,
    pub(crate) jwt_sign_secret: Entity<InputState>,
    pub(crate) jwt_sign_input: Entity<TextareaState>,
    pub(crate) gen_count: Entity<InputState>,
    pub(crate) gen_length: Entity<InputState>,
    pub(crate) time_input: Entity<InputState>,
    pub(crate) regex_pattern: Entity<InputState>,
    pub(crate) regex_text: Entity<TextareaState>,
    pub(crate) diff_left_file: Entity<InputState>,
    pub(crate) diff_right_file: Entity<InputState>,
    pub(crate) diff_left_text: Entity<TextareaState>,
    pub(crate) diff_right_text: Entity<TextareaState>,
    pub(crate) convert_input: Entity<InputState>,
    pub(crate) cron_expr: Entity<InputState>,
    pub(crate) cron_count: Entity<InputState>,
    pub(crate) format_input: Entity<TextareaState>,
    pub(crate) qr_content: Entity<InputState>,
    pub(crate) qr_svg_path: Entity<InputState>,
    pub(crate) mock_count: Entity<InputState>,
    pub(crate) jq_query: Entity<InputState>,
    pub(crate) jq_input: Entity<TextareaState>,
    pub(crate) sql_input: Entity<TextareaState>,
    pub(crate) curl_input: Entity<TextareaState>,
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
}

impl DevtoolsFormState {
    pub(crate) fn new(lang: Lang, window: &mut Window, cx: &mut Context<MedCliApp>) -> Self {
        let state = Self {
            json_input: make_ta("{\"ad\":\"zez\",\"surum\":1}", window, cx),
            encode_input: make_ta("Kodlanacak veya çözülecek metin...", window, cx),
            jwt_input: make_ta("eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9...", window, cx),
            jwt_sign_secret: make_inp("gizli-anahtar", "gizli-anahtar", window, cx),
            jwt_sign_input: make_ta("{\"sub\":\"123\",\"role\":\"admin\"}", window, cx),
            gen_count: make_inp("1", "1", window, cx),
            gen_length: make_inp("20", "20", window, cx),
            time_input: make_inp("1700000000 veya 2026-12-22 15:30:00", "", window, cx),
            regex_pattern: make_inp(r"\w+@\w+\.\w+", r"\w+@\w+\.\w+", window, cx),
            regex_text: make_ta("İletişim: test@ornek.com ve info@demo.dev", window, cx),
            diff_left_file: make_inp("a.txt", "", window, cx),
            diff_right_file: make_inp("b.txt", "", window, cx),
            diff_left_text: make_ta("İlk metin...", window, cx),
            diff_right_text: make_ta("İkinci metin...", window, cx),
            convert_input: make_inp("#3b82f6", "#3b82f6", window, cx),
            cron_expr: make_inp("*/15 9-17 * * 1-5", "*/15 9-17 * * 1-5", window, cx),
            cron_count: make_inp("5", "5", window, cx),
            format_input: make_ta("{\"ad\":\"Ali\",\"yas\":30}", window, cx),
            qr_content: make_inp("https://example.com", "https://example.com", window, cx),
            qr_svg_path: make_inp("Opsiyonel: ./qr.svg", "", window, cx),
            mock_count: make_inp("3", "3", window, cx),
            jq_query: make_inp("users[0].email", "users[0].email", window, cx),
            jq_input: make_ta("{\"users\":[{\"email\":\"ali@ornek.com\"}]}", window, cx),
            sql_input: make_ta(
                "select id, name from users where active = 1 order by id",
                window,
                cx,
            ),
            curl_input: make_ta(
                "curl -X POST -H 'Content-Type: application/json' -d '{\"a\":1}' https://example.com/api",
                window,
                cx,
            ),
            escape_input: make_ta("Merhaba \"dünya\"\n<test>", window, cx),
            text_input: make_ta("merhaba dunya\nsatir iki", window, cx),
            md_input: make_ta("# Başlık\n\nMerhaba **dünya** ve `kod`", window, cx),
            chmod_input: make_inp("755 veya rwxr-xr-x", "755", window, cx),
            semver_left: make_inp("1.5.3", "1.5.3", window, cx),
            semver_right: make_inp("^1.2.0", "^1.2.0", window, cx),
            hexdump_file: make_inp("Cargo.toml", "Cargo.toml", window, cx),
            hexdump_max: make_inp("512", "512", window, cx),
            url_parse_input: make_inp(
                "https://example.com:8443/api?a=1&b=2#top",
                "https://example.com:8443/api?a=1&b=2#top",
                window,
                cx,
            ),
            cert_file: make_inp("cert.pem veya cert.crt", "", window, cx),
            unit_value: make_inp("1", "1", window, cx),
            unit_from: make_inp("GiB", "GiB", window, cx),
            unit_to: make_inp("MiB", "MiB", window, cx),
            gitignore_templates: make_inp("rust,vscode,windows", "rust,vscode,windows", window, cx),
        };
        if lang == Lang::En {
            state.apply_placeholders(lang, window, cx);
        }
        state
    }

    pub(crate) fn apply_placeholders(
        &self,
        lang: Lang,
        window: &mut Window,
        cx: &mut Context<MedCliApp>,
    ) {
        set_ta_ph(&self.encode_input, "ph_encode_input", lang, window, cx);
        set_in_ph(&self.time_input, "ph_time_input", lang, window, cx);
        set_ta_ph(&self.diff_left_text, "ph_diff_left_text", lang, window, cx);
        set_ta_ph(
            &self.diff_right_text,
            "ph_diff_right_text",
            lang,
            window,
            cx,
        );
        set_in_ph(&self.qr_svg_path, "ph_qr_svg_path", lang, window, cx);
        set_in_ph(&self.chmod_input, "ph_chmod_input", lang, window, cx);
        set_in_ph(&self.cert_file, "ph_cert_file", lang, window, cx);
    }
}

/// Vektör DB (Qdrant) & RAG araçları (`3` sayfa, `20` GPUI entity).
pub(crate) struct VectorFormState {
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
    pub(crate) vec_ingest_dir: Entity<InputState>,
    pub(crate) vec_extensions: Entity<InputState>,
    pub(crate) vec_ids: Entity<InputState>,
    pub(crate) vec_filter: Entity<InputState>,
    pub(crate) vec_input: Entity<TextareaState>,
    pub(crate) vec_question: Entity<TextareaState>,
}

impl VectorFormState {
    pub(crate) fn new(
        sv: &SavedVectorSettings,
        lang: Lang,
        window: &mut Window,
        cx: &mut Context<MedCliApp>,
    ) -> Self {
        let state = Self {
            vec_qdrant_url: make_inp(DEFAULT_QDRANT_URL, &sv.qdrant_url, window, cx),
            vec_qdrant_key: make_inp("Opsiyonel (Cloud)", "", window, cx),
            vec_collection: make_inp("ornek_koleksiyon", &sv.collection, window, cx),
            vec_embed_url: make_inp(DEFAULT_EMBEDDING_URL, &sv.embed_url, window, cx),
            vec_embed_model: make_inp(DEFAULT_EMBEDDING_MODEL, &sv.embed_model, window, cx),
            vec_embed_key: make_inp("Opsiyonel", "", window, cx),
            vec_chat_url: make_inp(DEFAULT_CHAT_URL, &sv.chat_url, window, cx),
            vec_chat_model: make_inp(DEFAULT_CHAT_MODEL, &sv.chat_model, window, cx),
            vec_chat_key: make_inp("Opsiyonel", "", window, cx),
            vec_size: make_inp("1024", "1024", window, cx),
            vec_limit: make_inp("5", &sv.top_k, window, cx),
            vec_min_score: make_inp("0.25", &sv.min_score, window, cx),
            vec_chunk_size: make_inp("800", &sv.chunk_size, window, cx),
            vec_overlap: make_inp("100", &sv.overlap, window, cx),
            vec_ingest_dir: make_inp("İndekslenecek klasör yolu...", "", window, cx),
            vec_extensions: make_inp(DEFAULT_INGEST_EXTENSIONS, &sv.extensions, window, cx),
            vec_ids: make_inp("1,2 veya uuid (ingest için kaynak adı)", "", window, cx),
            vec_filter: make_inp(
                "{\"must\":[{\"key\":\"source\",\"match\":{\"value\":\"not.md\"}}]}",
                "",
                window,
                cx,
            ),
            vec_input: make_ta(
                "Metin, [0.1, 0.2] vektör veya JSON/JSONL noktaları...",
                window,
                cx,
            ),
            vec_question: make_ta(
                "Yüklediğiniz kaynaklar hakkında sorunuzu yazın...",
                window,
                cx,
            ),
        };
        if lang == Lang::En {
            state.apply_placeholders(lang, window, cx);
        }
        state
    }

    pub(crate) fn apply_placeholders(
        &self,
        lang: Lang,
        window: &mut Window,
        cx: &mut Context<MedCliApp>,
    ) {
        set_in_ph(&self.vec_qdrant_key, "ph_vec_qdrant_key", lang, window, cx);
        set_in_ph(&self.vec_collection, "ph_vec_collection", lang, window, cx);
        set_in_ph(&self.vec_embed_key, "ph_vec_embed_key", lang, window, cx);
        set_in_ph(&self.vec_chat_key, "ph_vec_embed_key", lang, window, cx);
        set_in_ph(&self.vec_ingest_dir, "ph_vec_ingest_dir", lang, window, cx);
        set_in_ph(&self.vec_ids, "ph_vec_ids", lang, window, cx);
        set_ta_ph(&self.vec_input, "ph_vec_input", lang, window, cx);
        set_ta_ph(&self.vec_question, "ph_vec_question", lang, window, cx);
    }
}

/// Eklentiler sayfası (`1` statik + dinamik parametre alanları).
pub(crate) struct PluginFormState {
    pub(crate) plugin_extra_args: Entity<InputState>,
    pub(crate) plugin_param_inputs: Vec<(String, Entity<InputState>)>,
}

impl PluginFormState {
    pub(crate) fn new(window: &mut Window, cx: &mut Context<MedCliApp>) -> Self {
        Self {
            plugin_extra_args: make_inp("--flag value", "", window, cx),
            plugin_param_inputs: Vec::new(),
        }
    }
}
