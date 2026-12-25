//! Tek ikili (single binary) içinde gömülü, tek noktadan yönetilen çok dilli sözlük.
//!
//! Kurallar:
//! - Anahtarlar yalnızca küçük İngilizce harf, rakam ve alt tire (`snake_case`) içerir.
//! - Her anahtar yalnızca BİR kez yazılır; yanındaki dizi `[EN, TR]` sırasıyla değerleri tutar.
//!
//! Kullanım:
//! - `set_active_lang(lang)` / `active_lang_index()`: Global aktif dil indeksini yönetir.
//! - `tr(key) -> &str`: Aktif global dil indeksine göre etiketi döndürür (`lang` parametresi gerekmez).
//! - `lookup(key, lang) -> Option<&'static str>` / `translate(key, lang) -> &str`
//!
//! Yeni bir dil eklemek için (ör. Almanca `De`):
//! 1. `i18n.rs` içindeki `Lang` enumuna `De` varyantını ekleyin.
//! 2. `LANG_COUNT` değerini artırıp `lang_index(lang)` içine `Lang::De => 2` ekleyin.
//! 3. `ENTRIES` satırlarındaki dizilere 3. değeri ekleyin (derleyici eksikleri anında gösterir).

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;

use crate::i18n::Lang;

/// Desteklenen dil sayısı (`[EN, TR]`).
pub const LANG_COUNT: usize = 2;

/// Global aktif dil indeksi (varsayılan: `Lang::Tr` = `1`).
static ACTIVE_LANG_INDEX: AtomicUsize = AtomicUsize::new(lang_index(Lang::Tr));

/// Aktif global dili günceller; tüm `tr(key)` ve `tr_ui(key)` çağrıları bu indeksi kullanır.
pub fn set_active_lang(lang: Lang) {
    ACTIVE_LANG_INDEX.store(lang_index(lang), Ordering::Relaxed);
}

/// Aktif global dilin `ENTRIES` dizisindeki sıra numarasını döndürür.
pub fn active_lang_index() -> usize {
    let idx = ACTIVE_LANG_INDEX.load(Ordering::Relaxed);
    if idx < LANG_COUNT {
        idx
    } else {
        0
    }
}

/// Bir dilin `ENTRIES` değer dizisindeki sıra numarasını döndürür.
pub const fn lang_index(lang: Lang) -> usize {
    match lang {
        Lang::En => 0,
        Lang::Tr => 1,
    }
}

/// Tek noktadan yönetilen `snake_case` anahtarlar ve sıralı çeviri değerleri (`[EN, TR]`).
pub const ENTRIES: &[(&str, [&str; LANG_COUNT])] = &[
    // Ortak eylemler ve alanlar
    ("browse", ["Browse...", "Seç..."]),
    ("load_from_file", ["Load from File...", "Dosyadan Yükle..."]),
    ("run", ["Run", "Çalıştır"]),
    ("send", ["Send", "Gönder"]),
    ("send_request", ["Send Request", "İstek Gönder"]),
    ("sending", ["Sending...", "Gönderiliyor..."]),
    ("copy", ["Copy", "Kopyala"]),
    ("clear", ["Clear", "Temizle"]),
    ("close", ["Close", "Kapat"]),
    ("close_esc", ["Close (Esc)", "Kapat (Esc)"]),
    ("save", ["Save", "Kaydet"]),
    (
        "save_log_to_file",
        ["Save Log to File", "Logu Dosyaya Kaydet"],
    ),
    ("copy_command", ["Copy Command", "Komutu Kopyala"]),
    ("open_file", ["Open File", "Dosyayı Aç"]),
    ("reveal_in_folder", ["Reveal in Folder", "Klasörde Göster"]),
    ("raw_text", ["Raw Text", "Ham Metin"]),
    ("markdown", ["Markdown", "Markdown"]),
    ("dark_theme", ["Dark Theme", "Koyu Tema"]),
    ("light_theme", ["Light Theme", "Açık Tema"]),
    ("side_by_side", ["Side by Side", "Yan Yana"]),
    ("stacked", ["Stacked", "Alt Alta"]),
    ("star_favorited", ["★ Favorited", "★ Favoride"]),
    ("star_outline_favorite", ["☆ Favorite", "☆ Favorile"]),
    ("filter_tools", ["Filter tools...", "Araç filtrele..."]),
    (
        "type_a_tool_name_or_description",
        [
            "Type a tool name or description...",
            "Araç adı veya açıklama yazın...",
        ],
    ),
    (
        "command_palette_ctrlplus_k",
        ["Command Palette (Ctrl+K)", "Komut Paleti (Ctrl+K)"],
    ),
    (
        "toggle_sidebar",
        ["Toggle sidebar", "Kenar çubuğunu aç/kapat"],
    ),
    (
        "no_history_entries_yet",
        ["No history entries yet.", "Henüz geçmiş kaydı yok."],
    ),
    (
        "copied_to_clipboard",
        ["Copied to clipboard", "Panoya kopyalandı"],
    ),
    (
        "cli_command_copied",
        ["CLI command copied", "CLI komutu kopyalandı"],
    ),
    (
        "enter_a_file_name_to_save",
        ["Enter a file name to save", "Kaydedilecek dosya adı girin"],
    ),
    (
        "k_62_tool_desktop_kit",
        ["62-Tool Desktop Kit", "62 Araçlı Masaüstü Kutusu"],
    ),
    (
        "zez_62_tool_desktop_kit",
        [
            "zez — 62-Tool Desktop Kit",
            "zez — 62 Araçlı Masaüstü Kutusu",
        ],
    ),
    // Ana menü grupları
    ("favorites", ["Favorites", "Favoriler"]),
    (
        "network_and_security",
        ["Network & Security", "Ağ & Güvenlik"],
    ),
    ("files_and_system", ["Files & System", "Dosya & Sistem"]),
    (
        "developer_tools",
        ["Developer Tools", "Geliştirici Araçları"],
    ),
    ("vector_db_rag", ["Vector DB (RAG)", "Vektör DB (RAG)"]),
    // Ortak durumlar
    ("completed", ["Completed", "Tamamlandı"]),
    ("ready", ["Ready", "Hazır"]),
    ("error", ["Error", "Hata"]),
    ("success", ["Success", "Başarılı"]),
    ("found", ["Found", "Bulundu"]),
    ("querying", ["Querying...", "Sorgulanıyor..."]),
    ("checking", ["Checking...", "Kontrol ediliyor..."]),
    ("connecting", ["Connecting...", "Bağlanıyor..."]),
    ("scanning", ["Scanning...", "Taranıyor..."]),
    ("created", ["Created", "Oluşturuldu"]),
    ("generated", ["Generated", "Üretildi"]),
    ("converted", ["Converted", "Dönüştürüldü"]),
    ("formatted", ["Formatted", "Formatlandı"]),
    ("minified", ["Minified", "Küçültüldü"]),
    ("validated", ["Validated", "Doğrulandı"]),
    ("decoded", ["Decoded", "Çözümlendi"]),
    ("encoded", ["Encoded", "Kodlandı"]),
    ("saved", ["Saved", "Kaydedildi"]),
    ("copied", ["Copied", "Kopyalandı"]),
    ("deleted", ["Deleted", "Silindi"]),
    ("written", ["Written", "Yazıldı"]),
    ("read", ["Read", "Okundu"]),
    ("searching", ["Searching...", "Aranıyor..."]),
    ("downloading", ["Downloading...", "İndiriliyor..."]),
    ("copying", ["Copying...", "Kopyalanıyor..."]),
    ("calculating", ["Calculating...", "Hesaplanıyor..."]),
    ("compared", ["Compared", "Karşılaştırıldı"]),
    ("parsed", ["Parsed", "Ayrıştırıldı"]),
    ("start", ["Start", "Başlat"]),
    ("stop", ["Stop", "Durdur"]),
    ("apply", ["Apply", "Uygula"]),
    ("preview", ["Preview", "Önizle"]),
    ("query", ["Query", "Sorgula"]),
    ("check", ["Check", "Kontrol Et"]),
    ("validate", ["Validate", "Doğrula"]),
    ("decode", ["Decode", "Çözümle"]),
    ("calculate", ["Calculate", "Hesapla"]),
    ("compare", ["Compare", "Karşılaştır"]),
    ("list", ["List", "Listele"]),
    ("search", ["Search", "Ara"]),
    ("download", ["Download", "İndir"]),
    ("count", ["Count", "Adet"]),
    ("limit", ["Limit", "Limit"]),
    ("size", ["Size", "Boyut"]),
    ("port", ["Port", "Port"]),
    ("length", ["Length", "Uzunluk"]),
    ("format_pretty", ["Format (Pretty)", "Formatla (Pretty)"]),
    ("minify", ["Minify", "Küçült (Minify)"]),
    ("encode", ["Encode", "Encode"]),
    ("now", ["Now", "Şimdi"]),
    ("convert", ["Convert", "Dönüştür"]),
    // Ağ & Güvenlik formları
    ("method", ["Method", "Metot"]),
    ("target_url", ["Target URL", "Hedef URL"]),
    (
        "custom_headers",
        ["Custom Headers", "Özel Başlıklar (Headers)"],
    ),
    ("request_body", ["Request Body", "İstek Gövdesi (Body)"]),
    ("target_host_ip", ["Target Host / IP", "Hedef Host / IP"]),
    ("packet_count", ["Packet Count", "Paket Sayısı"]),
    ("send_ping", ["Send Ping", "Ping Gönder"]),
    ("sending_ping", ["Sending ping...", "Ping gönderiliyor..."]),
    (
        "ports_ranges_e_g_80_443_8000_8010",
        [
            "Ports / Ranges (e.g. 80,443,8000-8010)",
            "Port / Aralıklar (ör. 80,443,8000-8010)",
        ],
    ),
    ("timeout_ms", ["Timeout (ms)", "Zaman Aşımı (ms)"]),
    ("check_ports", ["Check Ports", "Portları Kontrol Et"]),
    ("download_url", ["Download URL", "İndirme URL"]),
    (
        "destination_file_folder",
        ["Destination File / Folder", "Kaydedilecek Dosya / Klasör"],
    ),
    ("download_file", ["Download File", "Dosyayı İndir"]),
    ("domain_name", ["Domain Name", "Alan Adı (Domain)"]),
    ("record_type", ["Record Type", "Kayıt Türü"]),
    (
        "dns_server_optional",
        ["DNS Server (optional)", "DNS Sunucusu (opsiyonel)"],
    ),
    ("query_dns", ["Query DNS", "DNS Sorgula"]),
    ("domain_host", ["Domain / Host", "Alan Adı / Host"]),
    (
        "check_certificate",
        ["Check Certificate", "Sertifika Kontrol Et"],
    ),
    ("max_redirects", ["Max Redirects", "Maksimum Yönlendirme"]),
    ("inspect_headers", ["Inspect Headers", "Başlıkları İncele"]),
    (
        "also_fetch_public_ip_external_request",
        [
            "Also fetch public IP (external request)",
            "Genel IP bilgisini de sorgula (dış ağ)",
        ],
    ),
    ("fetch_ip_info", ["Fetch IP Info", "IP Bilgilerini Getir"]),
    (
        "ipv4_cidr_block_e_g_192_168_1_0_24",
        [
            "IPv4 CIDR Block (e.g. 192.168.1.0/24)",
            "IPv4 CIDR Bloğu (ör. 192.168.1.0/24)",
        ],
    ),
    ("calculate_subnet", ["Calculate Subnet", "Alt Ağ Hesapla"]),
    ("domain_or_ip", ["Domain or IP", "Alan Adı veya IP"]),
    (
        "whois_server_optional",
        ["WHOIS Server (optional)", "WHOIS Sunucusu (opsiyonel)"],
    ),
    ("query_whois", ["Query WHOIS", "WHOIS Sorgula"]),
    (
        "directory_to_serve",
        ["Directory to Serve", "Paylaşılacak Dizin"],
    ),
    ("bind_address", ["Bind Address", "Bağlanma Adresi (Bind)"]),
    ("start_server", ["Start Server", "Sunucuyu Başlat"]),
    ("stop_server", ["Stop Server", "Sunucuyu Durdur"]),
    ("total_requests", ["Total Requests", "Toplam İstek"]),
    ("concurrency", ["Concurrency", "Eşzamanlılık"]),
    ("start_benchmark", ["Start Benchmark", "Benchmark Başlat"]),
    (
        "benchmark_running",
        ["Benchmark running...", "Test çalışıyor..."],
    ),
    (
        "http_status_code_or_tcp_port_e_g_404_429_5432",
        [
            "HTTP Status Code or TCP Port (e.g. 404, 429, 5432)",
            "HTTP Durum Kodu veya TCP Port (ör. 404, 429, 5432)",
        ],
    ),
    (
        "mac_address_to_format",
        [
            "MAC Address (to format)",
            "MAC Adresi (biçimlendirmek için)",
        ],
    ),
    (
        "generate_random_mac",
        ["Generate Random MAC", "Rastgele MAC Üret"],
    ),
    (
        "url_list_one_per_line",
        [
            "URL List (one per line)",
            "URL Listesi (her satıra bir URL)",
        ],
    ),
    (
        "start_batch_probe",
        ["Start Batch Probe", "Toplu Kontrol Başlat"],
    ),
    (
        "websocket_url_ws_wss",
        [
            "WebSocket URL (ws:// / wss://)",
            "WebSocket URL (ws:// / wss://)",
        ],
    ),
    ("message_to_send", ["Message to Send", "Gönderilecek Mesaj"]),
    ("connect_and_send", ["Connect & Send", "Bağlan & Gönder"]),
    ("message_password", ["Message / Password", "Mesaj / Şifre"]),
    ("secret_salt", ["Secret / Salt", "Secret / Salt"]),
    (
        "pbkdf2_iterations",
        ["PBKDF2 Iterations", "PBKDF2 İterasyon"],
    ),
    ("derive_pbkdf2", ["Derive PBKDF2", "PBKDF2 Türet"]),
    (
        "measure_password_strength",
        ["Measure Password Strength", "Şifre Gücü Ölç"],
    ),
    ("entropy", ["Entropy", "Entropi"]),
    // Dosya & Sistem formları
    (
        "source_file_directory",
        ["Source File / Directory", "Kaynak Dosya / Dizin"],
    ),
    ("destination_path", ["Destination Path", "Hedef Yol"]),
    (
        "copy_directories_recursively_recursive",
        [
            "Copy directories recursively (--recursive)",
            "Dizinleri özyinelemeli kopyala (--recursive)",
        ],
    ),
    ("algorithm", ["Algorithm", "Algoritma"]),
    ("input_type", ["Input Type", "Girdi Türü"]),
    ("file", ["File", "Dosya"]),
    ("text", ["Text", "Metin"]),
    ("file_to_hash", ["File to Hash", "Hash Alınacak Dosya"]),
    ("text_to_hash", ["Text to Hash", "Hash Alınacak Metin"]),
    (
        "expected_hash_optional_verification",
        [
            "Expected Hash (optional verification)",
            "Beklenen Hash (opsiyonel doğrulama)",
        ],
    ),
    ("compute_hash", ["Compute Hash", "Hash Hesapla"]),
    (
        "search_root_directory",
        ["Search Root Directory", "Arama Kök Dizini"],
    ),
    (
        "file_name_filter_optional",
        [
            "File Name Filter (optional)",
            "Dosya Adı Filtresi (opsiyonel)",
        ],
    ),
    (
        "content_query_optional",
        ["Content Query (optional)", "İçerik Metni (opsiyonel)"],
    ),
    ("max_results", ["Max Results", "Maks. Sonuç"]),
    (
        "case_sensitive",
        ["Case sensitive", "Büyük/küçük harf duyarlı"],
    ),
    (
        "directory_to_scan",
        ["Directory to Scan", "Taranacak Dizin"],
    ),
    ("max_items", ["Max Items", "Maks. Öğe"]),
    ("calculate_sizes", ["Calculate Sizes", "Boyutları Hesapla"]),
    ("archive_action", ["Archive Action", "Arşiv İşlemi"]),
    ("create", ["Create", "Oluştur"]),
    ("extract", ["Extract", "Çıkar"]),
    ("archive_source", ["Archive Source", "Arşiv Kaynağı"]),
    (
        "archive_destination",
        ["Archive Destination", "Arşiv Hedefi"],
    ),
    ("find_duplicates", ["Find Duplicates", "Tekrarları Bul"]),
    ("folder", ["Folder", "Klasör"]),
    ("prefix", ["Prefix", "Ön Ek (prefix)"]),
    ("suffix", ["Suffix", "Son Ek (suffix)"]),
    ("find", ["Find", "Bul (find)"]),
    ("replace", ["Replace", "Değiştir (replace)"]),
    (
        "add_sequence_number",
        ["Add sequence number", "Sıra numarası ekle"],
    ),
    ("preview_plan", ["Preview Plan", "Planı Önizle"]),
    (
        "rename_apply",
        ["Rename (Apply)", "Yeniden Adlandır (Uygula)"],
    ),
    (
        "file_folder_to_watch",
        ["File / Folder to Watch", "İzlenecek Dosya / Klasör"],
    ),
    (
        "polling_interval_ms",
        ["Polling Interval (ms)", "Kontrol Aralığı (ms)"],
    ),
    ("max_events", ["Max Events", "Maks. Olay"]),
    ("start_watching", ["Start Watching", "İzlemeyi Başlat"]),
    (
        "fetch_system_info",
        ["Fetch System Info", "Sistem Bilgisini Getir"],
    ),
    ("env_file", [".env File", ".env Dosyası"]),
    (
        "env_example_file_optional",
        [
            ".env.example File (optional)",
            ".env.example Dosyası (opsiyonel)",
        ],
    ),
    ("check_env", ["Check .env", ".env Kontrol Et"]),
    ("target_file", ["Target File", "Hedef Dosya"]),
    ("detect", ["Detect", "Tespit Et"]),
    ("convert_to_lf", ["Convert to LF", "LF'e Çevir"]),
    ("convert_to_crlf", ["Convert to CRLF", "CRLF'e Çevir"]),
    ("count_lines", ["Count Lines", "Satırları Say"]),
    (
        "file_to_split_first_part_part001",
        [
            "File to Split / First Part (.part001)",
            "Bölünecek Dosya / İlk Parça (.part001)",
        ],
    ),
    (
        "output_folder_merged_file",
        [
            "Output Folder / Merged File",
            "Çıktı Klasörü / Birleşik Dosya",
        ],
    ),
    ("chunk_size_kb", ["Chunk Size (KB)", "Parça Boyutu (KB)"]),
    ("split_file", ["Split File", "Dosyayı Böl"]),
    ("join_parts", ["Join Parts", "Parçaları Birleştir"]),
    (
        "process_name_filter_optional",
        [
            "Process Name Filter (optional)",
            "Süreç Adı Filtresi (opsiyonel)",
        ],
    ),
    ("list_processes", ["List Processes", "Süreçleri Listele"]),
    (
        "scan_artifacts_preview",
        ["Scan Artifacts (Preview)", "Artıkları Tara (Önizleme)"],
    ),
    (
        "clean_artifacts_delete",
        ["Clean Artifacts (Delete)", "Artıkları Temizle (Sil)"],
    ),
    ("read_clipboard", ["Read Clipboard", "Panoyu Oku"]),
    ("write_to_clipboard", ["Write to Clipboard", "Panoya Yaz"]),
    ("clipboard_content", ["Clipboard Content", "Pano İçeriği"]),
    // Geliştirici Araçları formları
    ("json_input", ["JSON Input", "JSON Girdisi"]),
    ("encoding_kind", ["Encoding Kind", "Kodlama Türü"]),
    ("input_text", ["Input Text", "Girdi Metni"]),
    ("jwt_token", ["JWT Token", "JWT Token"]),
    ("secret_hs256", ["Secret (HS256)", "Secret (HS256)"]),
    (
        "payload_json_or_token_to_verify",
        [
            "Payload JSON or Token to Verify",
            "Payload JSON veya Doğrulanacak Token",
        ],
    ),
    ("sign_jwt", ["Sign JWT", "JWT İmzala"]),
    ("verify_signature", ["Verify Signature", "İmzayı Doğrula"]),
    ("password_length", ["Password Length", "Şifre Uzunluğu"]),
    ("uppercase", ["Uppercase", "Büyük harf"]),
    ("lowercase", ["Lowercase", "Küçük harf"]),
    ("digits", ["Digits", "Rakam"]),
    ("symbols", ["Symbols", "Sembol"]),
    ("generate_uuid", ["Generate UUID", "UUID Üret"]),
    ("generate_password", ["Generate Password", "Şifre Üret"]),
    (
        "timestamp_or_date",
        ["Timestamp or Date", "Zaman Damgası veya Tarih"],
    ),
    ("now_utc", ["Now (UTC)", "Şu An (UTC)"]),
    ("regex_pattern", ["Regex Pattern", "Regex Deseni"]),
    ("test_text", ["Test Text", "Test Metni"]),
    ("test", ["Test", "Test Et"]),
    ("left_text", ["Left Text", "Sol Metin"]),
    ("right_text", ["Right Text", "Sağ Metin"]),
    ("left_file", ["Left File", "Sol Dosya"]),
    ("right_file", ["Right File", "Sağ Dosya"]),
    (
        "file_comparison_mode",
        ["File comparison mode", "Dosya karşılaştırma modu"],
    ),
    ("show_diff", ["Show Diff", "Farkları Göster"]),
    (
        "number_or_color_value",
        ["Number or Color Value", "Sayı veya Renk Değeri"],
    ),
    (
        "convert_number_base",
        ["Convert Number Base", "Sayı Tabanı Çevir"],
    ),
    ("convert_color", ["Convert Color", "Renk Çevir"]),
    (
        "cron_expression_5_fields",
        ["Cron Expression (5 fields)", "Cron İfadesi (5 alan)"],
    ),
    (
        "next_run_count",
        ["Next Run Count", "Sonraki Çalışma Sayısı"],
    ),
    ("explain", ["Explain", "Açıkla"]),
    ("source_format", ["Source Format", "Kaynak Format"]),
    ("target_format", ["Target Format", "Hedef Format"]),
    ("input_data", ["Input Data", "Girdi Verisi"]),
    (
        "qr_content_text_url",
        ["QR Content (text / URL)", "QR İçeriği (metin / URL)"],
    ),
    (
        "svg_output_path_optional",
        ["SVG Output Path (optional)", "SVG Çıktı Yolu (opsiyonel)"],
    ),
    ("generate_qr", ["Generate QR", "QR Üret"]),
    ("data_kind", ["Data Kind", "Veri Türü"]),
    (
        "generate_mock_data",
        ["Generate Mock Data", "Sahte Veri Üret"],
    ),
    (
        "path_query_e_g_users_0_email",
        [
            "Path Query (e.g. users[0].email)",
            "Yol Sorgusu (ör. users[0].email)",
        ],
    ),
    ("run_query", ["Run Query", "Sorguyu Çalıştır"]),
    ("sql_query", ["SQL Query", "SQL Sorgusu"]),
    ("format", ["Format", "Formatla"]),
    ("curl_command", ["cURL Command", "cURL Komutu"]),
    ("convert_to_zez", ["Convert to zez", "zez'e Çevir"]),
    ("escape_kind", ["Escape Kind", "Kaçış Türü"]),
    ("escape", ["Escape", "Escape Et"]),
    ("unescape", ["Unescape", "Unescape Et"]),
    ("stats", ["Stats", "İstatistik"]),
    ("sort", ["Sort", "Sırala"]),
    ("unique", ["Unique", "Tekilleştir"]),
    ("markdown_text", ["Markdown Text", "Markdown Metni"]),
    ("convert_to_html", ["Convert to HTML", "HTML'e Dönüştür"]),
    (
        "permission_value_755_or_rwxr_xr_x",
        [
            "Permission Value (755 or rwxr-xr-x)",
            "İzin Değeri (755 veya rwxr-xr-x)",
        ],
    ),
    (
        "version_e_g_1_5_3",
        ["Version (e.g. 1.5.3)", "Sürüm (ör. 1.5.3)"],
    ),
    (
        "other_version_range_e_g_1_2_0",
        [
            "Other Version / Range (e.g. ^1.2.0)",
            "Diğer Sürüm / Aralık (ör. ^1.2.0)",
        ],
    ),
    ("file_to_inspect", ["File to Inspect", "İncelenecek Dosya"]),
    ("max_bytes", ["Max Bytes", "Maks. Byte"]),
    ("show_hex_dump", ["Show HEX Dump", "HEX Dump Göster"]),
    ("url_to_parse", ["URL to Parse", "Ayrıştırılacak URL"]),
    ("parse", ["Parse", "Ayrıştır"]),
    (
        "certificate_file_pem_crt_der",
        [
            "Certificate File (.pem / .crt / .der)",
            "Sertifika Dosyası (.pem / .crt / .der)",
        ],
    ),
    (
        "inspect_certificate",
        ["Inspect Certificate", "Sertifikayı İncele"],
    ),
    ("value", ["Value", "Değer"]),
    ("from_unit", ["From Unit", "Kaynak Birim"]),
    ("to_unit", ["To Unit", "Hedef Birim"]),
    (
        "templates_comma_separated_e_g_rust_node_python",
        [
            "Templates (comma-separated, e.g. rust,node,python)",
            "Şablonlar (virgülle, ör. rust,node,python)",
        ],
    ),
    (
        "generate_gitignore",
        ["Generate .gitignore", ".gitignore Üret"],
    ),
    // Ek form buton ve etiketleri (tüm formlar)
    ("http_method", ["HTTP Method", "HTTP Metodu"]),
    (
        "also_query_public_ip_api_ipify_org",
        [
            "Also query public IP (api.ipify.org)",
            "Genel (Public) IP adresini de sorgula (api.ipify.org)",
        ],
    ),
    ("source_type", ["Source Type", "Kaynak Türü"]),
    (
        "prefix_sequence_number_001_002",
        [
            "Prefix sequence number (001_, 002_...)",
            "Başa sıra numarası ekle (001_, 002_...)",
        ],
    ),
    ("preview_dry_run", ["Preview (Dry-Run)", "Önizle (Dry-Run)"]),
    (
        "convert_to_lf_unix",
        ["Convert to LF (Unix)", "LF Yap (Unix)"],
    ),
    (
        "convert_to_crlf_windows",
        ["Convert to CRLF (Windows)", "CRLF Yap (Windows)"],
    ),
    ("split", ["Split", "Böl (Split)"]),
    ("join", ["Join", "Birleştir (Join)"]),
    ("scan_dry_run", ["Scan (Dry-Run)", "Tara (Dry-Run)"]),
    ("delete_artifacts", ["Delete Artifacts", "Artıkları Sil"]),
    ("decode_jwt", ["Decode JWT", "JWT Çöz"]),
    ("uppercase_a_z", ["Uppercase (A-Z)", "Büyük harf (A-Z)"]),
    ("lowercase_a_z", ["Lowercase (a-z)", "Küçük harf (a-z)"]),
    ("digits_0_9", ["Digits (0-9)", "Rakam (0-9)"]),
    ("symbols_athash", ["Symbols (!@#...)", "Sembol (!@#...)"]),
    ("generate_uuid_v4", ["Generate UUID v4", "UUID v4 Üret"]),
    ("current_time", ["Current Time", "Şimdiki Zaman"]),
    (
        "case_insensitive",
        ["Case insensitive", "Büyük/küçük harf duyarsız"],
    ),
    (
        "compare_as_file_paths",
        ["Compare as file paths", "Dosya yolu olarak karşılaştır"],
    ),
    (
        "explain_and_calculate",
        ["Explain & Calculate", "Açıkla & Hesapla"],
    ),
    ("generate_qr_code", ["Generate QR Code", "QR Kod Üret"]),
    ("generate", ["Generate", "Üret"]),
    (
        "minify_single_line",
        ["Minify (Single Line)", "Tek Satıra İndir"],
    ),
    ("actions", ["Actions", "İşlemler"]),
    ("sign_hs256", ["Sign HS256", "HS256 İmzala"]),
    ("view", ["View", "Görüntüle"]),
    ("parse_url", ["Parse URL", "URL Ayrıştır"]),
    // Eksik kalan etiketler, butonlar ve durum mesajları
    (
        "headers_optional_key_value_per_line",
        [
            "Headers (optional, Key: Value per line)",
            "Başlıklar (Headers - opsiyonel, her satırda Key: Value)",
        ],
    ),
    (
        "body_optional_default_content_type_application",
        [
            "Body (optional, default Content-Type: application/json)",
            "Gövde (Body - opsiyonel, varsayılan Content-Type: application/json)",
        ],
    ),
    ("pinging", ["Pinging...", "Pingleniyor..."]),
    ("count_count", ["Count (--count)", "Sayı (--count)"]),
    (
        "note_icmp_ping_may_require_admin_raw_socket",
        [
            "Note: ICMP ping may require admin/raw socket privileges on some operating systems.",
            "Not: ICMP ping bazı işletim sistemlerinde yönetici/raw socket izni gerektirebilir.",
        ],
    ),
    (
        "ports_comma_or_range_e_g_22_80_443_8000_8005",
        [
            "Ports (comma or range, e.g. 22,80,443,8000-8005)",
            "Portlar (virgül veya aralık, ör. 22,80,443,8000-8005)",
        ],
    ),
    (
        "destination_path_file_or_folder",
        [
            "Destination Path (file or folder)",
            "Hedef Yol (dosya yolu veya klasör)",
        ],
    ),
    ("start_download", ["Start Download", "İndirmeyi Başlat"]),
    ("inspecting", ["Inspecting...", "İnceleniyor..."]),
    ("fetching", ["Fetching...", "Alınıyor..."]),
    (
        "fetch_network_info",
        ["Fetch Network Info", "Ağ Bilgilerini Getir"],
    ),
    ("ipv4_cidr_block", ["IPv4 CIDR Block", "IPv4 CIDR Bloğu"]),
    (
        "connecting_websocket",
        ["Connecting WebSocket...", "WebSocket bağlanıyor..."],
    ),
    (
        "no_running_server",
        ["No running server.", "Çalışan bir sunucu yok."],
    ),
    ("status_open", ["OPEN", "AÇIK"]),
    ("calculated", ["Calculated", "Hesaplandı"]),
    ("downloaded", ["Downloaded", "İndirildi"]),
    // Dosya & Sistem
    ("start_copy", ["Start Copy", "Kopyalamayı Başlat"]),
    ("start_directory", ["Start Directory", "Başlangıç Dizini"]),
    (
        "file_name_contains_optional",
        [
            "File Name Contains (optional)",
            "Dosya Adı İçeriği (opsiyonel)",
        ],
    ),
    (
        "text_inside_file_optional",
        ["Text Inside File (optional)", "Dosya İçi Metin (opsiyonel)"],
    ),
    (
        "archive_file_zip_tar_gz",
        [
            "Archive File (.zip / .tar.gz)",
            "Arşiv Dosyası (.zip / .tar.gz)",
        ],
    ),
    (
        "target_archive_zip_tar_gz",
        [
            "Target Archive (.zip / .tar.gz)",
            "Hedef Arşiv (.zip / .tar.gz)",
        ],
    ),
    (
        "extract_directory",
        ["Extract Directory", "Çıkarılacak Klasör"],
    ),
    ("processing", ["Processing...", "İşleniyor..."]),
    (
        "start_archive_operation",
        ["Start Archive Operation", "Arşiv İşlemini Başlat"],
    ),
    (
        "find_duplicate_files",
        ["Find Duplicate Files", "Tekrarlayan Dosyaları Bul"],
    ),
    (
        "file_or_directory_to_watch",
        ["File or Directory to Watch", "İzlenecek Dosya veya Dizin"],
    ),
    ("interval_ms", ["Interval (ms)", "Aralık (ms)"]),
    ("event_count", ["Event Count", "Olay Sayısı"]),
    (
        "reports_to_the_output_pane_once_the_specified",
        [
            "Reports to the output pane once the specified number of file events is captured.",
            "Belirtilen sayıda dosya olayı yakalandığında çıktı alanında raporlanır.",
        ],
    ),
    ("watching", ["Watching...", "İzleniyor..."]),
    ("collecting", ["Collecting...", "Toplanıyor..."]),
    (
        "refresh_system_info",
        ["Refresh System Info", "Sistem Bilgisini Yenile"],
    ),
    ("counting", ["Counting...", "Sayılıyor..."]),
    (
        "source_file_file_to_split_part001_to_join",
        [
            "Source File (file to split, .part001 to join)",
            "Kaynak Dosya (bölme için dosya, birleştirme için .part001)",
        ],
    ),
    (
        "target_folder_to_split_file_to_join",
        [
            "Target (folder to split, file to join)",
            "Hedef (bölmede klasör, birleştirmede dosya)",
        ],
    ),
    ("chunk_kb", ["Chunk (KB)", "Parça (KB)"]),
    ("splitting", ["Splitting...", "Bölünüyor..."]),
    ("joining", ["Joining...", "Birleştiriliyor..."]),
    ("root_directory", ["Root Directory", "Kök Dizin"]),
    (
        "text_to_copy_to_clipboard",
        ["Text to Copy to Clipboard", "Panoya Yazılacak Metin"],
    ),
    ("ok_match", ["✓ Match", "✓ Eşleşiyor"]),
    ("err_mismatch", ["✗ Mismatch", "✗ Eşleşmiyor"]),
    (
        "no_matching_results_found",
        ["No matching results found.", "Eşleşen sonuç bulunamadı."],
    ),
    ("applied", ["Applied", "Uygulandı"]),
    ("port_number", ["Port Number", "Port Numarası"]),
    (
        "pid_to_terminate_optional",
        [
            "PID to Terminate (optional)",
            "Sonlandırılacak PID (opsiyonel)",
        ],
    ),
    (
        "find_port_processes",
        ["Find Port Processes", "Portu Kullananları Bul"],
    ),
    (
        "preview_kill_dry_run",
        ["Preview (Kill Dry-Run)", "Önizleme (Kill Dry-Run)"],
    ),
    ("preview_ready", ["Preview Ready", "Önizleme Hazır"]),
    (
        "terminate_process_apply",
        ["Terminate Process (--apply)", "Süreci Kapat (--apply)"],
    ),
    (
        "process_terminated",
        ["Process Terminated", "Süreç Kapatıldı"],
    ),
    (
        "file_or_folder_to_scan",
        ["File or Folder to Scan", "Taranacak Dosya veya Klasör"],
    ),
    ("log_file", ["Log File", "Log Dosyası"]),
    ("last_line_count", ["Last Line Count", "Son Satır Sayısı"]),
    ("fetch_logs", ["Fetch Logs", "Logları Getir"]),
    // Geliştirici Araçları
    (
        "jwt_token_optional_bearer_prefix",
        [
            "JWT Token (optional 'Bearer ' prefix)",
            "JWT Token (opsiyonel 'Bearer ' önekiyle)",
        ],
    ),
    ("first_file", ["First File", "İlk Dosya"]),
    ("second_file", ["Second File", "İkinci Dosya"]),
    (
        "value_number_255_0xff_0b1010_color_hashff6600",
        [
            "Value (Number: 255 / 0xff / 0b1010 | Color: #ff6600 / rgb(...) / hsl(...))",
            "Değer (Sayı: 255 / 0xff / 0b1010 | Renk: #ff6600 / rgb(...) / hsl(...))",
        ],
    ),
    (
        "svg_output_path_optional_e_g_qr_svg_preview",
        [
            "SVG Output Path (optional, e.g. ./qr.svg — preview only if empty)",
            "SVG Çıktı Yolu (opsiyonel, ör. ./qr.svg — boşsa yalnızca önizlenir)",
        ],
    ),
    (
        "path_query_e_g_users_0_email_or_items_id",
        [
            "Path Query (e.g. users[0].email or items.*.id)",
            "Yol Sorgusu (ör. users[0].email veya items.*.id)",
        ],
    ),
    (
        "payload_json_to_sign_or_jwt_token_to_verify",
        [
            "Payload JSON (to sign) or JWT Token (to verify)",
            "Payload JSON (imzalamak için) veya JWT Token (doğrulamak için)",
        ],
    ),
    (
        "permission_e_g_755_or_rwxr_xr_x",
        [
            "Permission (e.g. 755 or rwxr-xr-x)",
            "İzin (ör. 755 veya rwxr-xr-x)",
        ],
    ),
    (
        "version_or_range_e_g_1_2_0",
        [
            "Version or Range (e.g. ^1.2.0)",
            "Sürüm veya Aralık (ör. ^1.2.0)",
        ],
    ),
    ("reading", ["Reading...", "Okunuyor..."]),
    (
        "certificate_file_pem_crt_cer_der",
        [
            "Certificate File (.pem / .crt / .cer / .der)",
            "Sertifika Dosyası (.pem / .crt / .cer / .der)",
        ],
    ),
    (
        "templates_comma_separated",
        ["Templates (comma-separated)", "Şablonlar (virgülle ayırın)"],
    ),
    ("matched", ["Matched", "Eşleşti"]),
    ("signed", ["Signed", "İmzalandı"]),
    ("valid", ["Valid", "Geçerli"]),
    ("invalid", ["Invalid", "Geçersiz"]),
    ("uuid_generated", ["UUID Generated", "UUID Üretildi"]),
    (
        "password_generated",
        ["Password Generated", "Şifre Üretildi"],
    ),
    ("explained", ["Explained", "Açıklandı"]),
    ("qr_generated", ["QR Generated", "QR Üretildi"]),
    (
        "ok_jwt_signature_verified",
        ["✓ JWT signature verified.", "✓ JWT imzası doğrulandı."],
    ),
    (
        "err_invalid_jwt_signature",
        ["✗ Invalid JWT signature!", "✗ JWT imzası geçersiz!"],
    ),
    // Yol haritası araçları
    (
        "second_path_output_parameter",
        [
            "Second path / output / parameter...",
            "İkinci yol / çıktı / parametre...",
        ],
    ),
    ("extra_option_1", ["Extra option 1...", "Ek seçenek 1..."]),
    ("extra_option_2", ["Extra option 2...", "Ek seçenek 2..."]),
    (
        "text_json_csv_graphql_query_pipe_steps",
        [
            "Text / JSON / CSV / GraphQL query / pipe steps...",
            "Metin / JSON / CSV / GraphQL sorgusu / pipe adımları...",
        ],
    ),
    ("cancelled", ["Cancelled", "İptal edildi"]),
    (
        "start_traceroute",
        ["Start Traceroute", "Traceroute Başlat"],
    ),
    (
        "traceroute_running",
        ["Traceroute running...", "Traceroute çalışıyor..."],
    ),
    ("cidr_range", ["CIDR Range", "CIDR Aralığı"]),
    (
        "ports_e_g_22_80_443",
        ["Ports (e.g. 22,80,443)", "Portlar (ör. 22,80,443)"],
    ),
    ("scan_network", ["Scan Network", "Ağı Tara"]),
    ("scanning_cidr", ["Scanning CIDR...", "CIDR taranıyor..."]),
    (
        "download_url_empty_cloudflare",
        [
            "Download URL (empty = Cloudflare)",
            "İndirme URL (boş = Cloudflare)",
        ],
    ),
    (
        "upload_url_optional",
        ["Upload URL (optional)", "Yükleme URL (opsiyonel)"],
    ),
    (
        "start_speed_test",
        ["Start Speed Test", "Hız Testini Başlat"],
    ),
    (
        "measuring_speed",
        ["Measuring speed...", "Hız ölçülüyor..."],
    ),
    (
        "dkim_selector_optional",
        ["DKIM Selector (optional)", "DKIM Seçici (opsiyonel)"],
    ),
    (
        "check_mail_records",
        ["Check Mail Records", "E-posta Kayıtlarını Kontrol Et"],
    ),
    (
        "local_port_default_8888",
        ["Local Port (default 8888)", "Yerel Port (varsayılan 8888)"],
    ),
    (
        "upstream_url_e_g_https_httpbin_org",
        [
            "Upstream URL (e.g. https://httpbin.org)",
            "Upstream URL (ör. https://httpbin.org)",
        ],
    ),
    (
        "start_proxy_10_requests",
        ["Start Proxy (10 requests)", "Proxy Başlat (10 istek)"],
    ),
    (
        "schema_introspection",
        ["Schema Introspection", "Şema Introspection"],
    ),
    (
        "delete_extra_files_in_destination",
        [
            "Delete extra files in destination",
            "Hedefteki fazlalıkları da sil",
        ],
    ),
    ("input_file", ["Input File", "Girdi Dosyası"]),
    ("output_file", ["Output File", "Çıktı Dosyası"]),
    ("encrypt", ["Encrypt", "Şifrele"]),
    ("encrypting", ["Encrypting...", "Şifreleniyor..."]),
    ("encrypted", ["Encrypted", "Şifrelendi"]),
    ("decrypt", ["Decrypt", "Şifreyi Çöz"]),
    ("decrypting", ["Decrypting...", "Çözülüyor..."]),
    ("image_file", ["Image File", "Görsel Dosyası"]),
    (
        "output_file_convert_strip_exif",
        [
            "Output File (convert / strip EXIF)",
            "Çıktı Dosyası (dönüştür / EXIF temizle)",
        ],
    ),
    (
        "width_optional_px",
        ["Width (optional px)", "Genişlik (opsiyonel px)"],
    ),
    (
        "height_optional_px",
        ["Height (optional px)", "Yükseklik (opsiyonel px)"],
    ),
    (
        "convert_strip_exif",
        ["Convert / Strip EXIF", "Dönüştür / EXIF Temizle"],
    ),
    (
        "pdf_file_comma_separate_to_merge",
        [
            "PDF File (comma-separate to merge)",
            "PDF Dosyası (birleştirme için virgülle ayırın)",
        ],
    ),
    (
        "output_file_folder",
        ["Output File / Folder", "Çıktı Dosyası / Klasörü"],
    ),
    ("extract_text", ["Extract Text", "Metin Çıkar"]),
    (
        "extracting_text",
        ["Extracting text...", "Metin çıkarılıyor..."],
    ),
    ("split_pages", ["Split Pages", "Sayfalara Böl"]),
    ("merge", ["Merge", "Birleştir"]),
    ("merged", ["Merged", "Birleştirildi"]),
    (
        "show_hidden_files",
        ["Show hidden files", "Gizli dosyaları göster"],
    ),
    ("show_tree", ["Show Tree", "Ağacı Göster"]),
    ("replacement", ["Replacement", "Yerine Yazılacak"]),
    (
        "extension_filter_e_g_rs_md",
        [
            "Extension Filter (e.g. rs,md)",
            "Uzantı Filtresi (ör. rs,md)",
        ],
    ),
    ("output_as_json", ["Output as JSON", "JSON olarak çıkar"]),
    (
        "value_0xff_0b1010_255",
        ["Value (0xFF, 0b1010, 255)", "Değer (0xFF, 0b1010, 255)"],
    ),
    (
        "operation_and_or_xor_shl_shr_not",
        [
            "Operation (and, or, xor, shl, shr, not)",
            "İşlem (and, or, xor, shl, shr, not)",
        ],
    ),
    ("person", ["Person", "Kişi"]),
    ("company", ["Company", "Şirket"]),
    ("generating", ["Generating...", "Üretiliyor..."]),
    ("generate_code", ["Generate Code", "Koda Çevir"]),
    ("converting", ["Converting...", "Dönüştürülüyor..."]),
    (
        "large_file_threshold_kb",
        ["Large File Threshold (KB)", "Büyük Dosya Eşiği (KB)"],
    ),
    ("fetch_stats", ["Fetch Stats", "İstatistikleri Getir"]),
    ("left_env_file", ["Left .env File", "Sol .env Dosyası"]),
    ("right_env_file", ["Right .env File", "Sağ .env Dosyası"]),
    ("mask_values", ["Mask values", "Değerleri maskele"]),
    (
        "container_name_id_for_logs",
        [
            "Container Name / ID (for logs)",
            "Container Adı / ID (loglar için)",
        ],
    ),
    (
        "show_stopped_containers_a",
        [
            "Show stopped containers (-a)",
            "Durdurulmuşları da göster (-a)",
        ],
    ),
    (
        "steps_separate_with_e_g_json_pretty_jq_users_0",
        [
            "Steps (separate with |, e.g. json-pretty | jq:users[0].email | hash:sha256)",
            "Adımlar (| ile ayırın, ör. json-pretty | jq:users[0].email | hash:sha256)",
        ],
    ),
    ("initial_input", ["Initial Input", "Başlangıç Girdisi"]),
    ("run_pipeline", ["Run Pipeline", "Zinciri Çalıştır"]),
    (
        "sqlite_db_path_default_zez_vectors_db",
        [
            "SQLite DB Path (default ./zez_vectors.db)",
            "SQLite DB Yolu (varsayılan ./zez_vectors.db)",
        ],
    ),
    (
        "collection_default_local_docs",
        [
            "Collection (default local_docs)",
            "Koleksiyon (varsayılan local_docs)",
        ],
    ),
    (
        "file_or_folder_to_index_pdf_docx_html_txt_md",
        [
            "File or Folder to Index (PDF/DOCX/HTML/TXT/MD)",
            "Yüklenecek Dosya veya Klasör (PDF/DOCX/HTML/TXT/MD)",
        ],
    ),
    ("index_file", ["Index File", "Dosya İndeksle"]),
    ("indexed", ["Indexed", "İndekslendi"]),
    ("index_folder", ["Index Folder", "Klasör İndeksle"]),
    ("folder_indexed", ["Folder Indexed", "Klasör İndekslendi"]),
    (
        "hybrid_search_context",
        ["Hybrid Search (Context)", "Hibrit Ara (Bağlam)"],
    ),
    ("list_sources", ["List Sources", "Kaynakları Listele"]),
    // Vektör DB / RAG, Eklentiler & Genel UI
    ("save_preset", ["Save Preset", "Ön Ayar Kaydet"]),
    (
        "add_and_manage_plugins",
        ["Add & Manage Plugins", "Eklenti Ekle & Yönet"],
    ),
    (
        "plus_add_and_manage_plugins",
        ["+ Add & Manage Plugins", "+ Eklenti Ekle & Yönet"],
    ),
    ("running", ["Running...", "Çalışıyor..."]),
    ("cancel", ["Cancel", "İptal"]),
    ("cancel_requested", ["Cancel requested", "İptal istendi"]),
    (
        "list_collections",
        ["List Collections", "Koleksiyonları Listele"],
    ),
    (
        "list_indexed_sources",
        ["List Indexed Sources", "Yüklü Kaynakları Listele"],
    ),
    (
        "no_source_list_fetched_yet",
        [
            "No source list fetched yet.",
            "Henüz kaynak listesi alınmadı.",
        ],
    ),
    (
        "point_ids_comma_separated",
        ["Point IDs (comma-separated)", "Nokta ID'leri (virgülle)"],
    ),
    (
        "raw_json_jsonl_point_data_or_vector_0_1_0_2",
        [
            "Raw JSON / JSONL Point Data or Vector ([0.1, 0.2])",
            "Ham JSON / JSONL Nokta Verisi veya Vektör ([0.1, 0.2])",
        ],
    ),
    ("vector_search", ["Vector Search", "Vektör Ara"]),
    (
        "refresh_collections",
        ["Refresh Collections", "Koleksiyonları Yenile"],
    ),
    ("refresh_sources", ["Refresh Sources", "Kaynakları Yenile"]),
    (
        "waiting_for_response",
        ["Waiting for response...", "Yanıt bekleniyor..."],
    ),
    ("send_rag_ask", ["Send (RAG Ask)", "Gönder (RAG Sor)"]),
    (
        "build_context_prompt",
        ["Build Context (Prompt)", "Bağlamı Hazırla (Prompt)"],
    ),
    (
        "copy_last_context",
        ["Copy Last Context", "Son Bağlamı Kopyala"],
    ),
    (
        "question_ask_ai_with_selected_sources",
        [
            "Question (ask AI with selected sources)",
            "Soru (seçili kaynaklarla AI'ye sor)",
        ],
    ),
    (
        "replace_existing_source",
        ["Replace existing source", "Eski kaynağı güncelle"],
    ),
    ("folder_path", ["Folder Path", "Klasör Yolu"]),
    (
        "extensions_comma_separated",
        ["Extensions (comma-separated)", "Uzantılar (virgülle)"],
    ),
    (
        "source_name_e_g_architecture_md_for_update",
        [
            "Source Name (e.g. architecture.md — for update/filter)",
            "Kaynak Adı (ör. mimari.md — güncelleme/filtre için)",
        ],
    ),
    (
        "text_or_load_from_file",
        ["Text (or load from file)", "Metin (veya dosya yükle)"],
    ),
    (
        "preview_chunks_offline",
        ["Preview Chunks (Offline)", "Chunk Önizle (Çevrimdışı)"],
    ),
    ("ingest_text", ["Ingest Text", "Metni Yükle (Ingest)"]),
    (
        "generate_embedding_only",
        ["Generate Embedding Only", "Sadece Embedding Üret"],
    ),
    (
        "create_sample_plugin",
        ["Create Sample Plugin", "Örnek Eklenti Oluştur"],
    ),
    (
        "installed_plugins",
        ["Installed Plugins", "Yüklü Eklentiler"],
    ),
    (
        "no_plugins_installed_yet",
        [
            "No plugins installed yet.",
            "Henüz yüklü eklenti bulunamadı.",
        ],
    ),
    ("action_open", ["Open", "Aç"]),
    ("ready_to_use", ["Ready to Use", "Kullanıma Hazır"]),
    (
        "plugin_management",
        ["Plugin Management", "Eklenti Yönetimi"],
    ),
    (
        "extra_arguments_optional",
        ["Extra Arguments (optional)", "Ek Argümanlar (opsiyonel)"],
    ),
    ("run_plugin", ["Run Plugin", "Eklentiyi Çalıştır"]),
    ("history", ["History", "Geçmiş"]),
    ("export_json", ["Export JSON", "JSON Dışa Aktar"]),
    ("delete_all", ["Delete All", "Tümünü Sil"]),
    (
        "no_records_match_your_search",
        [
            "No records match your search.",
            "Aramanızla eşleşen kayıt yok.",
        ],
    ),
    (
        "no_rows_match_your_filter",
        ["No rows match your filter.", "Filtreyle eşleşen satır yok."],
    ),
    ("qr_code_preview", ["QR Code Preview", "QR Kod Önizlemesi"]),
    ("color_preview", ["Color Preview", "Renk Önizlemesi"]),
    (
        "not_saved_to_file_yet_svg_output_path_is_empty",
        [
            "Not saved to file yet (SVG output path is empty)",
            "Henüz dosyaya kaydedilmedi (SVG çıktı yolu boş)",
        ],
    ),
    (
        "select_a_file_for_text_input",
        [
            "Select a file for text input",
            "Metin girdisi için dosya seçin",
        ],
    ),
    ("select_folder", ["Select folder", "Klasör seçin"]),
    ("select_file", ["Select file", "Dosya seçin"]),
    ("all", ["All", "Tümü"]),
    ("select", ["Select...", "Seçin..."]),
    (
        "unix_timestamp_or_utc_date",
        [
            "Unix Timestamp (s/ms) or UTC Date (YYYY-MM-DD HH:MM:SS)",
            "Unix Timestamp (sn/ms) veya UTC Tarih (YYYY-MM-DD HH:MM:SS)",
        ],
    ),
    ("next_count", ["Next Count", "Sonraki Adet"]),
    ("text_or_url", ["Text / URL", "Metin / URL"]),
    ("secret_key", ["Secret Key", "Secret Anahtar"]),
    ("json_data", ["JSON Data", "JSON Verisi"]),
    ("file_path", ["File Path", "Dosya Yolu"]),
    (
        "source_file_or_dir",
        ["Source (file or directory)", "Kaynak (dosya veya dizin)"],
    ),
    ("source_path", ["Source", "Kaynak (source)"]),
    (
        "dir_or_file_path",
        ["Directory or File Path", "Dizin veya Dosya Yolu"],
    ),
    ("target_dir", ["Target Directory", "Hedef Dizin"]),
    ("project_dir", ["Project Directory", "Proje Dizini"]),
    ("url", ["URL", "URL"]),
    ("host_or_ip", ["Host / IP Address", "Host / IP Adresi"]),
    ("file_url", ["File URL", "Dosya URL"]),
    ("hmac_sha256", ["HMAC-SHA256", "HMAC-SHA256"]),
    ("qdrant_url", ["Qdrant URL", "Qdrant URL"]),
    ("top_k", ["Top-K", "Top-K"]),
    ("embedding_url", ["Embedding URL", "Embedding URL"]),
    ("chat_url", ["Chat URL", "Chat URL"]),
    ("qdrant_api_key", ["Qdrant API Key", "Qdrant API Key"]),
    ("embedding_key", ["Embedding Key", "Embedding Key"]),
    ("chat_api_key", ["Chat API Key", "Chat API Key"]),
    ("chunk_size", ["Chunk Size", "Chunk Size"]),
    ("overlap", ["Overlap", "Overlap"]),

    // Birleştirilmiş arayüz anahtarları (Shell, Editör, Tray, Formlar)
    ("zez_87_tool_desktop_kit", ["zez — 87-Tool Desktop Kit", "zez — 87 Araçlı Masaüstü Kutusu"]),
    ("history_cleared", ["History cleared", "Geçmiş temizlendi"]),
    ("history_exported", ["History exported", "Geçmiş dışa aktarıldı"]),
    ("save_error", ["Save error", "Kayıt hatası"]),
    ("dropped", ["Dropped", "Bırakıldı"]),
    ("unsupported_drop_for_this_page", ["Unsupported drop for this page", "Bu sayfa için desteklenmeyen dosya"]),
    ("select_a_folder_for_code_editor", ["Select a folder for Code Editor", "Kod Editörü için klasör seçin"]),
    ("folder_not_found", ["Folder not found", "Dizin bulunamadı"]),
    ("opened_folder", ["Opened folder", "Klasör açıldı"]),
    ("file_s_saved", ["file(s) saved", "dosya kaydedildi"]),
    ("file_is_already_formatted", ["File is already formatted", "Dosya zaten düzenli"]),
    ("line_ending_set_to", ["Line ending set to", "Satır sonu değiştirildi"]),
    ("encoding_set_to", ["Encoding set to", "Kodlama seçildi"]),
    ("save_to_apply", ["save to apply", "kaydetmeyi unutmayın"]),
    ("example_rs", ["example.rs", "örnek.rs"]),
    ("new_folder", ["new_folder", "yeni_klasor"]),
    ("folder_created", ["Folder created", "Klasör oluşturuldu"]),
    ("renamed", ["Renamed", "Yeniden adlandırıldı"]),
    ("line", ["Line:", "Satır:"]),
    ("invalid_line_number", ["Invalid line number", "Geçersiz satır numarası"]),
    ("open_a_project_folder_before_running", ["Open a project folder before running.", "Çalıştırmak için önce bir proje klasörü açın."]),
    ("no_runnable_configuration_found_add_vscode", ["No runnable configuration found (add .vscode/launch.json).", "Çalıştırılabilir yapılandırma bulunamadı (.vscode/launch.json ekleyin)."]),
    ("mode", ["MODE", "ÇALIŞTIRMA MODU"]),
    ("run_2", ["Run", "Run (Çalıştır)"]),
    ("no_vscode_launch_json_or_known_project_file_go", ["No .vscode/launch.json or known project file (go.mod, Cargo.toml, package.json) found in this folder.", "Bu klasörde .vscode/launch.json veya bilinen proje dosyası (go.mod, Cargo.toml, package.json) bulunamadı."]),
    ("configuration", ["CONFIGURATION", "YAPILANDIRMA"]),
    ("auto", ["Auto", "Otomatik"]),
    ("run_configuration", ["Run Configuration", "Çalıştırma Seçeneği"]),
    ("reload", ["Reload", "Yenile"]),
    ("select_an_option_then_start_with_run_or_f5", ["Select an option, then start with ▶ Run or F5", "Seçip üstteki ▶ Çalıştır veya F5 ile başlatın"]),
    ("done", ["Done", "Tamam"]),
    ("stop_requested", ["Stop requested...", "Durdurma istendi..."]),
    ("terminal_output_copied", ["Terminal output copied", "Terminal çıktısı kopyalandı"]),
    ("external_terminal_opened", ["External terminal opened", "Harici terminal açıldı"]),
    ("a_command_is_already_running_click_stop_to", ["A command is already running. Click 'Stop' to cancel it.", "Önceki komut hala çalışıyor. Durdurmak için 'Durdur' düğmesini kullanın."]),
    ("directory_changed", ["Directory changed", "Dizin değiştirildi"]),
    ("recent", ["Recent:", "Son:"]),
    ("terminal", ["TERMINAL", "TERMINAL"]),
    ("open_external", ["Open External", "Dışarıda Aç"]),
    ("select_a_project_folder_to_begin_or_click_one", ["Select a project folder to begin or click one from recent folders.", "Başlamak için bir proje klasörü seçin veya son açılanlardan birine tıklayın."]),
    ("select_folder_2", ["Select Folder", "Klasör Seç"]),
    ("no_matching_files_found", ["No matching files found.", "Eşleşen dosya bulunamadı."]),
    ("folder_is_empty", ["Folder is empty.", "Klasör boş."]),
    ("new_file", ["New File", "Yeni Dosya"]),
    ("new_folder_2", ["New Folder", "Yeni Klasör"]),
    ("rename", ["Rename", "Yeniden Adlandır"]),
    ("delete", ["Delete", "Sil"]),
    ("copy_path", ["Copy Path", "Yolu Kopyala"]),
    ("reveal_in_explorer", ["Reveal in Explorer", "Klasörde Göster"]),
    ("explorer", ["EXPLORER", "DOSYALAR"]),
    ("filter", ["Filter", "Filtre"]),
    ("refresh_explorer", ["Refresh Explorer", "Ağacı Yenile"]),
    ("search_files", ["Search files...", "Dosya ara..."]),
    ("type_a_command_and_press_enter_e_g_git_status", ["Type a command and press Enter (e.g. git status, cargo check)...", "Komut yazıp Enter'a basın (ör. git status, cargo check)..."]),
    ("type_a_command_below_and_press_enter_to_run_it", ["Type a command below and press Enter to run it in the current project folder (e.g. git status, cargo check, npm run dev).", "Aktif proje dizininde komut çalıştırmak için aşağıya yazıp Enter'a basın (ör. git status, cargo check, npm run dev)."]),
    ("icon_theme_loaded", ["Icon theme loaded", "İkon teması yüklendi"]),
    ("no_installed_vs_code_icon_theme_found_you_can", ["No installed VS Code icon theme found. You can download it from the View menu.", "Kurulu VS Code ikon teması bulunamadı. Görünüm menüsünden indirebilirsiniz."]),
    ("downloading_and_installing_material_icon_theme", ["Downloading and installing Material Icon Theme...", "Material Icon Theme indiriliyor ve kuruluyor..."]),
    ("icon_theme_installed", ["Icon theme installed", "İkon teması kuruldu"]),
    ("icon_theme_install_failed", ["Icon theme install failed", "İkon teması kurulum hatası"]),
    ("no_folder_opened", ["No Folder Opened", "Klasör Seçilmedi"]),
    ("config", ["Config", "Yapılandırma"]),
    ("run_3", ["▶ Run", "▶ Çalıştır"]),
    ("build", ["▶ Build", "▶ Build"]),
    ("test_2", ["▶ Test", "▶ Test"]),
    ("terminal_2", ["Terminal", "Terminal"]),
    ("undo_ctrlplus_z", ["Undo (Ctrl+Z)", "Geri Al (Ctrl+Z)"]),
    ("redo_ctrlplus_y", ["Redo (Ctrl+Y)", "Yinele (Ctrl+Y)"]),
    ("cut_ctrlplus_x", ["Cut (Ctrl+X)", "Kes (Ctrl+X)"]),
    ("copy_ctrlplus_c", ["Copy (Ctrl+C)", "Kopyala (Ctrl+C)"]),
    ("paste_ctrlplus_v", ["Paste (Ctrl+V)", "Yapıştır (Ctrl+V)"]),
    ("select_all_ctrlplus_a", ["Select All (Ctrl+A)", "Tümünü Seç (Ctrl+A)"]),
    ("find_ctrlplus_f", ["Find... (Ctrl+F)", "Bul... (Ctrl+F)"]),
    ("go_to_line_ctrlplus_g", ["Go to Line... (Ctrl+G)", "Satıra Git... (Ctrl+G)"]),
    ("format_altplus_shiftplus_f", ["Format (Alt+Shift+F)", "Formatla (Alt+Shift+F)"]),
    ("save_ctrlplus_s", ["Save (Ctrl+S)", "Kaydet (Ctrl+S)"]),
    ("no_open_file", ["No open file", "Açık dosya yok"]),
    ("ctrlplus_s_save_ctrlplus_shiftplus_s_save_all", ["Ctrl+S Save • Ctrl+Shift+S Save All • Ctrl+W Close • Ctrl+F Find • Ctrl+G Go to Line • Alt+Shift+F Format", "Ctrl+S Kaydet • Ctrl+Shift+S Tümü • Ctrl+W Kapat • Ctrl+F Bul • Ctrl+G Satıra Git • Alt+Shift+F Formatla"]),
    ("open_folder", ["Open Folder", "Klasör Aç"]),
    ("ln", ["Ln", "Satır"]),
    ("col", ["Col", "Sütun"]),
    ("wrap", ["Wrap", "Sığdır"]),
    ("utf_8_tree_sitter_ready", ["UTF-8 • tree-sitter ready", "UTF-8 • tree-sitter hazır"]),
    ("create_new_file", ["Create New File", "Yeni Dosya Oluştur"]),
    ("create_new_folder", ["Create New Folder", "Yeni Klasör Oluştur"]),
    ("current", ["Current", "Mevcut"]),
    ("go_to_line_ctrlplus_g_2", ["Go to Line (Ctrl+G)", "Satıra Git (Ctrl+G)"]),
    ("enter_a_line_number", ["enter a line number", "arası bir satır numarası girin"]),
    ("go", ["Go", "Git"]),
    ("encoding_and_line_endings", ["Encoding & Line Endings", "Kodlama ve Satır Sonu"]),
    ("character_encoding", ["CHARACTER ENCODING", "KARAKTER KODLAMASI"]),
    ("line_ending_eol", ["LINE ENDING (EOL)", "SATIR SONU (EOL)"]),
    ("changes_are_written_to_disk_when_you_save", ["Changes are written to disk when you save (Ctrl+S).", "Değişiklikler dosyayı kaydettiğinizde (Ctrl+S) uygulanır."]),
    ("delete_folder", ["Delete Folder", "Klasörü Sil"]),
    ("delete_file", ["Delete File", "Dosyayı Sil"]),
    ("will_be_permanently_deleted_this_action_cannot", ["will be permanently deleted. This action cannot be undone.", "kalıcı olarak silinecek. Bu işlem geri alınamaz."]),
    ("unsaved_changes", ["Unsaved Changes", "Kaydedilmemiş Değişiklikler"]),
    ("has_unsaved_changes", ["has unsaved changes.", "dosyasında kaydedilmemiş değişiklikler var."]),
    ("discard", ["Discard", "Kaydetmeden Kapat"]),
    ("save_and_close", ["Save & Close", "Kaydet & Kapat"]),
    ("port_number_2", ["port_number", "port_number"]),
    ("pid_to_kill_optional", ["PID to Kill (optional)", "pid_to_terminate_optional"]),
    ("find_process_by_port", ["Find Process by Port", "Portu Kullananları Bul"]),
    ("kill_process_apply", ["Kill Process (--apply)", "Süreci Kapat (--apply)"]),
    ("file_or_folder_to_scan_2", ["file_or_folder_to_scan", "file_or_folder_to_scan"]),
    ("max_findings", ["Max Findings", "Maks. Bulgu"]),
    ("scan_for_secrets", ["Scan for Secrets", "Gizli Bilgileri Tara"]),
    ("log_file_2", ["log_file", "log_file"]),
    ("last_n_lines", ["Last N Lines", "last_line_count"]),
    ("filter_regex_optional", ["Filter / Regex (optional)", "Filtre / Regex (opsiyonel)"]),
    ("ignore_case", ["Ignore case", "Büyük/küçük harf duyarsız"]),
    ("read_logs", ["Read Logs", "Logları Getir"]),
    ("refresh_plugins", ["Refresh Plugins", "Eklentileri Yenile"]),
    ("plugin_search_directories", ["Plugin Search Directories", "Eklenti Arama Dizinleri"]),
    ("to_add_a_new_plugin_create", ["To add a new plugin, create", "Yeni eklenti eklemek için"]),
    ("how_to_add_a_plugin", ["How to Add a Plugin", "Nasıl Eklenti Eklenir?"]),
    ("k_1_create_a_subfolder_in_one_of_the", ["1. Create a subfolder in one of the directories above (e.g. plugins/my-tool/).", "1. Yukarıdaki klasörlerden birinde yeni bir alt klasör oluşturun (ör. plugins/aracim/)."]),
    ("k_2_place_plugin_json_id_name_command_args", ["2. Place plugin.json (id, name, command, args, params) and your executable (.exe / .mjs / .ps1 / .sh) inside.", "2. İçine plugin.json (id, name, command, args, params) ve çalıştırılabilir dosyanızı (.exe / .mjs / .ps1 / .sh) koyun."]),
    ("k_3_click_refresh_plugins_it_will_appear", ["3. Click 'Refresh Plugins' — it will appear vertically in the left sidebar automatically.", "3. 'Eklentileri Yenile' butonuna tıklayın — sol menüde alt alta otomatik listelenecektir."]),
    ("unsupported_platform", ["Unsupported Platform", "Bu Platformda Desteklenmiyor"]),
    ("missing_requirement", ["Missing Requirement", "Eksik Gereksinim"]),
    ("no_external_runtime_needed_local_binary", ["No external runtime needed (local binary)", "Ek araç gerekmez (yerel binary)"]),
    ("current_os", ["Current OS", "Mevcut sistem"]),
    ("platforms", ["Platforms", "Platform"]),
    ("requirements", ["Requirements", "Gereksinimler"]),
    ("install", ["Install", "Kurulum"]),
    ("manage_plugins", ["Manage Plugins", "Eklenti Yönetimi"]),
    ("save_as", ["Save As...", "Kaydet..."]),
    ("extra_arguments_optional_2", ["extra_arguments_optional", "extra_arguments_optional"]),
    ("target_host_ip_2", ["target_host_ip", "target_host_ip"]),
    ("max_hops", ["Max Hops", "Maks. Hop"]),
    ("run_traceroute", ["Run Traceroute", "Traceroute Başlat"]),
    ("cidr_range_2", ["cidr_range", "cidr_range"]),
    ("ports_e_g_22_80_443_2", ["ports_e_g_22_80_443", "ports_e_g_22_80_443"]),
    ("download_url_empty_cloudflare_2", ["download_url_empty_cloudflare", "download_url_empty_cloudflare"]),
    ("upload_url_optional_2", ["upload_url_optional", "upload_url_optional"]),
    ("run_speed_test", ["Run Speed Test", "Hız Testini Başlat"]),
    ("domain", ["Domain", "domain_name"]),
    ("dkim_selector_optional_2", ["dkim_selector_optional", "dkim_selector_optional"]),
    ("check_mail_dns", ["Check Mail DNS", "E-posta Kayıtlarını Kontrol Et"]),
    ("upstream_url", ["Upstream URL", "upstream_url_e_g_https_httpbin_org"]),
    ("local_port_default_8888_2", ["local_port_default_8888", "local_port_default_8888"]),
    ("start_proxy_10_reqs", ["Start Proxy (10 reqs)", "Proxy Başlat (10 istek)"]),
    ("graphql_endpoint", ["GraphQL Endpoint", "GraphQL Endpoint"]),
    ("query_2", ["query", "Sorgu"]),
    ("variables_json_optional", ["Variables JSON (optional)", "Variables JSON (opsiyonel)"]),
    ("source_folder", ["Source Folder", "Kaynak Dizin"]),
    ("destination_folder", ["Destination Folder", "Hedef Dizin"]),
    ("preview_dry_run_2", ["Preview (Dry-Run)", "Önizleme"]),
    ("apply_apply", ["Apply (--apply)", "Uygula (--apply)"]),
    ("input_file_2", ["input_file", "input_file"]),
    ("output_file_2", ["output_file", "output_file"]),
    ("password", ["Password", "Parola (Argon2id + AES-256-GCM)"]),
    ("image_file_2", ["image_file", "image_file"]),
    ("output_file_3", ["output_file", "output_file_convert_strip_exif"]),
    ("width_optional_px_2", ["width_optional_px", "width_optional_px"]),
    ("height_optional_px_2", ["height_optional_px", "height_optional_px"]),
    ("info_and_exif", ["Info & EXIF", "Bilgi & EXIF"]),
    ("pdf_file_comma_separated_for_merge", ["PDF File (comma-separated for merge)", "pdf_file_comma_separate_to_merge"]),
    ("output_file_dir", ["Output File / Dir", "output_file_folder"]),
    ("info", ["Info", "Bilgi"]),
    ("folder_2", ["folder", "folder"]),
    ("max_depth_optional", ["Max Depth (optional)", "Maks. Derinlik (opsiyonel)"]),
    ("regex_pattern_2", ["regex_pattern", "regex_pattern"]),
    ("replacement_2", ["replacement", "replacement"]),
    ("extensions_e_g_rs_md", ["Extensions (e.g. rs,md)", "extension_filter_e_g_rs_md"]),
    ("preview_2", ["Preview", "Önizleme"]),
    ("csv_text", ["CSV Text", "CSV Metni"]),
    ("filter_optional", ["Filter (optional)", "Filtre (opsiyonel)"]),
    ("parse_csv", ["Parse CSV", "Ayrıştır"]),
    ("value_2", ["value", "value_0xff_0b1010_255"]),
    ("operation_optional", ["Operation (optional)", "operation_and_or_xor_shl_shr_not"]),
    ("operand", ["Operand", "Operand"]),
    ("count_2", ["count", "count"]),
    ("curl_command_2", ["curl_command", "curl_command"]),
    ("convert_to_code", ["Convert to Code", "Koda Çevir"]),
    ("git_repository", ["Git Repository", "Git Deposu"]),
    ("large_file_threshold_kb_2", ["large_file_threshold_kb", "large_file_threshold_kb"]),
    ("analyze_repo", ["Analyze Repo", "İstatistikleri Getir"]),
    ("left_env_file_2", ["left_env_file", "left_env_file"]),
    ("right_env_file_2", ["right_env_file", "right_env_file"]),
    ("diff_env_files", ["Diff .env Files", "Karşılaştır"]),
    ("container_name_id_for_logs_2", ["container_name_id_for_logs", "container_name_id_for_logs"]),
    ("list_containers", ["List Containers", "Container Listele"]),
    ("last_100_logs", ["Last 100 Logs", "Son 100 Log"]),
    ("steps_pipe_separated", ["Steps (pipe-separated)", "steps_separate_with_e_g_json_pretty_jq_users_0"]),
    ("initial_input_2", ["initial_input", "initial_input"]),
    ("sqlite_db_path", ["SQLite DB Path", "sqlite_db_path_default_zez_vectors_db"]),
    ("collection", ["Collection", "collection_default_local_docs"]),
    ("file_or_folder_to_ingest", ["File or Folder to Ingest", "file_or_folder_to_index_pdf_docx_html_txt_md"]),
    ("question", ["Question", "Soru (Hibrit BM25 + Rerank)"]),
    ("ingest_file", ["Ingest File", "Dosya İndeksle"]),
    ("ingest_folder", ["Ingest Folder", "Klasör İndeksle"]),
    ("hybrid_search", ["Hybrid Search", "Hibrit Ara (Bağlam)"]),
    ("quick_start_guide_hidden_ingest_to_verify_to", ["Quick-Start Guide hidden (Ingest → Verify → RAG Chat)", "Hızlı Kullanım Rehberi gizli (İndeksle → Kontrol Et → RAG Sohbet)"]),
    ("show_guide", ["Show Guide", "Rehberi Göster"]),
    ("you_are_here", ["You are here", "Buradasınız"]),
    ("k_1_ingest_sources", ["1) Ingest Sources:", "1) Kaynak Yükle:"]),
    ("select_a_folder_e_g_notes_ext_md_txt_or_file", ["Select a folder (e.g. ./notes/, ext: md,txt) or file; set a 'Source Name' and click 'Index Folder' or 'Ingest Text'. (Embedding: bge-m3)", "Bir klasör (ör. ./notlar/, uzantı: md,txt) veya dosya seçin; 'Kaynak Adı' verip 'Klasörü İndeksle' ya da 'Metni Yükle (Ingest)' deyin. (Embedding: bge-m3)"]),
    ("go_to_ingest", ["Go to Ingest", "İndeksle'ye Git"]),
    ("k_2_verify", ["2) Verify:", "2) Kontrol Et:"]),
    ("use_list_collections_and_list_indexed_sources", ["Use 'List Collections' and 'List Indexed Sources' to verify chunk counts; remove outdated files in one click.", "'Koleksiyonları Listele' ve 'Yüklü Kaynakları Listele' ile dosyalarınızın kaç parça (chunk) olarak kaydedildiğini doğrulayın; eski dosyayı tek tıkla silin."]),
    ("inspect", ["Inspect", "Kontrol Et"]),
    ("k_3_rag_chat", ["3) RAG Chat:", "3) RAG Sohbet:"]),
    ("click_refresh_models_ollama_to_pick_a_model_e_g", ["Click 'Refresh Models (Ollama)' to pick a model (e.g. qwen2.5:7b), optionally filter a source, type a question, and click 'Send (RAG Ask)'.", "'Modelleri Yenile (Ollama)' ile modelinizi (ör. qwen2.5:7b) seçin, isterseniz bir kaynak filtreleyin ve sorunuzu yazıp 'Gönder (RAG Sor)' deyin. Örnek: \"Bu notlara göre restart sırası nedir?\""]),
    ("go_to_chat", ["Go to Chat", "Sohbete Git"]),
    ("vector_db_rag_quick_start_guide", ["Vector DB (RAG) Quick-Start Guide", "Örneklerle Vektör DB (RAG) Kullanım Rehberi"]),
    ("hide", ["Hide", "Gizle"]),
    ("prerequisite_qdrant_default_http_localhost_6333", ["Prerequisite: Qdrant (default http://localhost:6333) and an OpenAI-compatible embedding/chat server (e.g. Ollama http://localhost:11434) must be running. Settings are saved automatically.", "Ön koşul: Qdrant (varsayılan http://localhost:6333) ve OpenAI uyumlu embedding/chat sunucusu (ör. Ollama http://localhost:11434) çalışıyor olmalı. Ayarlarınız otomatik kaydedilir."]),
    ("source_filter", ["Source filter:", "Kaynak filtresi:"]),
    ("collection_2", ["Collection", "Koleksiyon"]),
    ("size_2", ["size", "size"]),
    ("delete_collection", ["Delete Collection", "Koleksiyon Sil"]),
    ("source_list_has_not_been_fetched_yet", ["Source list has not been fetched yet.", "Henüz kaynak listesi alınmadı."]),
    ("filter_in_chat", ["Filter in Chat", "Sohbette Filtrele"]),
    ("sources_in_collection", ["Sources in Collection", "Koleksiyondaki Kaynaklar"]),
    ("point_ids_comma_separated_2", ["point_ids_comma_separated", "point_ids_comma_separated"]),
    ("qdrant_filter_json_optional", ["Qdrant Filter JSON (optional)", "Qdrant Filtre JSON (opsiyonel)"]),
    ("raw_json_jsonl_point_data_or_vector_0_1_0_2_2", ["raw_json_jsonl_point_data_or_vector_0_1_0_2", "raw_json_jsonl_point_data_or_vector_0_1_0_2"]),
    ("delete_points_id", ["Delete Points (ID)", "Nokta Sil (ID)"]),
    ("click_refresh_collections_first", ["Click 'Refresh Collections' first", "Önce 'Koleksiyonları Yenile' tıklayın"]),
    ("chat_model", ["Chat Model", "Sohbet Modeli"]),
    ("click_refresh_models_first", ["Click 'Refresh Models' first", "Önce 'Modelleri Yenile' tıklayın"]),
    ("min_score", ["Min Score", "Min Skor"]),
    ("refresh_models_ollama", ["Refresh Models (Ollama)", "Modelleri Yenile (Ollama)"]),
    ("no_chat_messages_yet_type_a_question_and_click", ["No chat messages yet. Type a question and click 'Send (RAG Ask)' to query your selected Qdrant collection and get cited answers from your local/remote AI model.", "Henüz sohbet mesajı yok. Bir soru yazıp 'Gönder (RAG Sor)' ile seçili Qdrant koleksiyonundaki kaynakları kullanarak yerel/uzak AI modelden kaynak atıflı yanıt alabilirsiniz."]),
    ("waiting_for_reply", ["Waiting for reply...", "Yanıt bekleniyor..."]),
    ("clear_chat", ["Clear Chat", "Sohbeti Temizle"]),
    ("question_ask_ai_using_selected_sources", ["Question (ask AI using selected sources)", "question_ask_ai_with_selected_sources"]),
    ("streaming_answer", ["Streaming answer...", "Yanıt akıyor..."]),
    ("refresh_models", ["Refresh Models", "Modelleri Yenile"]),
    ("distance", ["Distance", "Mesafe"]),
    ("batch_folder_indexing_skips_target_node_modules", ["Batch Folder Indexing (skips target, node_modules, .git)", "Toplu Klasör İndeksleme (target, node_modules, .git atlanır)"]),
    ("folder_path_2", ["folder_path", "folder_path"]),
    ("extensions_comma_separated_2", ["extensions_comma_separated", "extensions_comma_separated"]),
    ("index_folder_2", ["Index Folder", "Klasörü İndeksle"]),
    ("source_name_e_g_architecture_md_for_updates", ["Source Name (e.g. architecture.md — for updates/filtering)", "source_name_e_g_architecture_md_for_update"]),
    ("text_or_load_from_file_2", ["text_or_load_from_file", "text_or_load_from_file"]),
    ("generate_embeddings_only", ["Generate Embeddings Only", "Sadece Embedding Üret"]),
    ("open_folder_2", ["Open Folder...", "Klasör Aç..."]),
    ("save_all_ctrlplus_shiftplus_s", ["Save All (Ctrl+Shift+S)", "Tümünü Kaydet (Ctrl+Shift+S)"]),
    ("close_tab_ctrlplus_w", ["Close Tab (Ctrl+W)", "Sekmeyi Kapat (Ctrl+W)"]),
    ("edit", ["Edit", "Düzen"]),
    ("encoding_and_line_endings_2", ["Encoding & Line Endings...", "Kodlama ve Satır Sonu..."]),
    ("view_2", ["View", "Görünüm"]),
    ("downloading_material_icon_theme", ["Downloading Material Icon Theme...", "Material Icon Theme indiriliyor..."]),
    ("file_icons", ["File Icons", "Dosya İkonları"]),
    ("install_material_icon_theme", ["Install Material Icon Theme", "Material Icon Theme İndir ve Kur"]),
    ("word_wrap", ["Word Wrap", "Satır Kaydırma (Sığdır)"]),
    ("line_numbers", ["Line Numbers", "Satır Numaraları"]),
    ("zoom_in_ctrlplus", ["Zoom In (Ctrl+=)", "Yakınlaştır (Ctrl+=)"]),
    ("zoom_out_ctrlplus", ["Zoom Out (Ctrl+-)", "Uzaklaştır (Ctrl+-)"]),
    ("reset_zoom_ctrlplus_0", ["Reset Zoom (Ctrl+0)", "Boyutu Sıfırla (Ctrl+0)"]),
    ("reload_icon_theme", ["Reload Icon Theme", "İkon Temasını Yenile"]),
    ("terminal_panel_ctrlplus_tick", ["Terminal Panel (Ctrl+`)", "Terminal Paneli (Ctrl+`)"]),
    ("run_f5", ["Run (F5)", "Çalıştır (F5)"]),
    ("build_ctrlplus_shiftplus_b", ["Build (Ctrl+Shift+B)", "Build (Ctrl+Shift+B)"]),
    ("run_configuration_launch_json", ["Run Configuration... (launch.json)", "Çalıştırma Seçeneği... (launch.json)"]),
    ("open_external_terminal", ["Open External Terminal", "Dış Terminalde Aç"]),
    ("home", ["Home", "Ana Ekran"]),
    ("toolkit", ["Toolkit", "Araç Kutusu"]),
    ("code_editor", ["Code Editor", "Kod Editörü"]),
    ("recent_folders_editor", ["RECENT FOLDERS (EDITOR)", "SON AÇILAN KLASÖRLER (EDİTÖR)"]),
    ("how_would_you_like_to_start", ["How would you like to start?", "Nasıl başlamak istersiniz?"]),
    ("choose_your_workspace_you_can_switch_between", ["Choose your workspace. You can switch between modes anytime from the top bar.", "Çalışma alanınızı seçin. İstediğiniz zaman üst çubuktan diğer moda geçebilirsiniz."]),
    ("k_87_built_in_tools_across_network_security", ["87 built-in tools across network, security, files, dev utilities, and local RAG. Tree sidebar, command palette, and presets.", "Ağ, güvenlik, dosya, geliştirici ve yerel RAG olmak üzere 87 yerleşik araç. Ağaç menü, komut paleti ve kayıtlı ön ayarlar."]),
    ("open_toolkit", ["Open Toolkit", "Araç Kutusunu Aç"]),
    ("clean_file_browsing_editing_saving_and_deleting", ["Clean file browsing, editing, saving, and deleting with folder tree, multi-tab view, and tree-sitter syntax highlighting.", "Dizin ağacı, çoklu sekme ve tree-sitter sözdizimi renklendirme ile sade dosya görüntüleme, düzenleme, kaydetme ve silme."]),
    ("open_editor", ["Open Editor", "Editörü Aç"]),
    ("zez_desktop_toolkit_ctrlplus_altplus_z", ["zez — Desktop Toolkit (Ctrl+Alt+Z)", "zez — Masaüstü Araç Kutusu (Ctrl+Alt+Z)"]),
    ("show_bring_to_front", ["Show / Bring to Front", "Göster / Öne Getir"]),
    ("command_palette_ctrlplus_altplus_z", ["Command Palette (Ctrl+Alt+Z)", "Komut Paleti (Ctrl+Alt+Z)"]),
    ("quit", ["Quit", "Çıkış"]),
    ("output", ["Output", "Normal"]),
    ("clear_all", ["Clear All", "Tümünü Sil"]),
    ("no_matching_history_entries", ["No matching history entries.", "Aramanızla eşleşen kayıt yok."]),
    ("no_rows_match_the_filter", ["No rows match the filter.", "Filtreyle eşleşen satır yok."]),
    ("rows", ["rows", "satır"]),
    ("table", ["Table", "Tablo"]),
    ("hint", ["Hint", "Öneri"]),
    ("plugins", ["Plugins", "Eklentiler"]),
    ("command_ended_unexpectedly", ["Command ended unexpectedly.", "Komut beklenmedik şekilde sonlandı."]),
    ("add_manage_plugins_search", ["add manage plugins", "eklenti ekle yönet"]),

    // Placeholder ve Sayfa (page.rs) anahtarları
    ("ph_preset_name", ["Preset name...", "Ön ayar adı..."]),
    ("ph_history_filter", ["Filter history...", "Geçmişte ara..."]),
    ("ph_table_filter", ["Filter table...", "Tabloda filtrele..."]),
    ("ph_req_headers", ["One header per line:\nAccept: application/json", "Her satıra bir başlık yazın:\nAccept: application/json"]),
    ("ph_ping_host", ["e.g. 8.8.8.8", "Ör. 8.8.8.8"]),
    ("ph_dl_output", ["./downloads/", "./indirilenler/"]),
    ("ph_dns_server", ["Default: system / 1.1.1.1", "Varsayılan: sistem / 1.1.1.1"]),
    ("ph_whois_server", ["Default: auto IANA", "Varsayılan: otomatik IANA"]),
    ("ph_lookup_code", ["404 or 5432", "404 veya 5432"]),
    ("ph_crypto_input", ["message or password", "mesaj veya şifre"]),
    ("ph_copy_source", ["e.g. src/main.rs", "Ör. src/main.rs"]),
    ("ph_copy_destination", ["e.g. ./backup", "Ör. ./backup"]),
    ("ph_hash_text", ["Text to hash...", "Hash alınacak metin..."]),
    ("ph_hash_expected", ["Expected hash (optional)", "Beklenen hash (opsiyonel)"]),
    ("ph_search_name", ["e.g. .rs", "Ör. .rs"]),
    ("ph_search_content", ["e.g. run_copy", "Ör. run_copy"]),
    ("ph_archive_source", ["src or package.zip", "src veya paket.zip"]),
    ("ph_archive_dest", ["package.zip or ./output", "paket.zip veya ./cikti"]),
    ("ph_rename_dir", ["Target folder", "Hedef klasör"]),
    ("ph_rename_find", ["Find", "Aranacak"]),
    ("ph_rename_replace", ["Replace with", "Yerine"]),
    ("ph_split_source", ["file.bin or file.bin.part001", "dosya.bin veya dosya.bin.part001"]),
    ("ph_split_dest", ["./parts or merged.bin", "./parcalar veya birlesik.bin"]),
    ("ph_ps_filter", ["Process name...", "Süreç adı..."]),
    ("ph_clip_text", ["Text to copy to clipboard...", "Panoya yazılacak metin..."]),
    ("ph_encode_input", ["Text to encode or decode...", "Kodlanacak veya çözülecek metin..."]),
    ("ph_time_input", ["1700000000 or 2026-12-22 15:30:00", "1700000000 veya 2026-12-22 15:30:00"]),
    ("ph_diff_left_text", ["First text...", "İlk metin..."]),
    ("ph_diff_right_text", ["Second text...", "İkinci metin..."]),
    ("ph_qr_svg_path", ["Optional: ./qr.svg", "Opsiyonel: ./qr.svg"]),
    ("ph_chmod_input", ["755 or rwxr-xr-x", "755 veya rwxr-xr-x"]),
    ("ph_cert_file", ["cert.pem or cert.crt", "cert.pem veya cert.crt"]),
    ("ph_vec_qdrant_key", ["Optional (Cloud)", "Opsiyonel (Cloud)"]),
    ("ph_vec_collection", ["sample_collection", "ornek_koleksiyon"]),
    ("ph_vec_embed_key", ["Optional", "Opsiyonel"]),
    ("ph_vec_ingest_dir", ["Folder path to index...", "İndekslenecek klasör yolu..."]),
    ("ph_vec_ids", ["1,2 or uuid (source name for ingest)", "1,2 veya uuid (ingest için kaynak adı)"]),
    ("ph_vec_input", ["Text, [0.1, 0.2] vector, or JSON/JSONL points...", "Metin, [0.1, 0.2] vektör veya JSON/JSONL noktaları..."]),
    ("ph_vec_question", ["Ask a question about your indexed sources...", "Yüklediğiniz kaynaklar hakkında sorunuzu yazın..."]),
    ("ph_pp_kill_pid", ["Optional PID", "Opsiyonel PID"]),
    ("page_request_title", ["HTTP Request", "HTTP İsteği"]),
    ("page_ping_title", ["ICMP Ping", "ICMP Ping"]),
    ("page_port_title", ["Port Check", "Port Kontrolü"]),
    ("page_download_title", ["Download File", "Dosya İndir"]),
    ("page_dns_title", ["DNS Lookup", "DNS Sorgula"]),
    ("page_tls_title", ["SSL / TLS Certificate", "SSL / TLS Sertifika"]),
    ("page_headers_title", ["HTTP Headers & Redirects", "HTTP Başlık & Yönlendirme"]),
    ("page_ip_title", ["Local IP & Network Interfaces", "Yerel IP & Ağ Arayüzleri"]),
    ("page_subnet_title", ["CIDR / Subnet Calculator", "CIDR / Alt Ağ Hesaplayıcı"]),
    ("page_whois_title", ["WHOIS Lookup", "WHOIS Sorgulama"]),
    ("page_serve_title", ["Local File Server", "Yerel Dosya Sunucusu"]),
    ("page_bench_title", ["HTTP Benchmark / Load Test", "HTTP Benchmark / Yük Testi"]),
    ("page_lookup_title", ["HTTP / Port Dictionary", "HTTP / Port Sözlüğü"]),
    ("page_mac_title", ["MAC Address Tool", "MAC Adresi Aracı"]),
    ("page_probe_title", ["Batch URL Probe", "Toplu URL Kontrolü"]),
    ("page_ws_title", ["WebSocket Client", "WebSocket İstemcisi"]),
    ("page_crypto_title", ["HMAC / PBKDF2 / Password Strength", "HMAC / PBKDF2 / Şifre Gücü"]),
    ("page_port_proc_title", ["Port → Process & Kill", "Port → Süreç Bul & Kapat"]),
    ("page_copy_title", ["Copy File / Directory", "Dosya Kopyala"]),
    ("page_hash_title", ["Hash / Checksum", "Hash / Checksum"]),
    ("page_search_title", ["File / Text Search", "Dosya / Metin Arama"]),
    ("page_du_title", ["Directory Size", "Dizin Boyutu"]),
    ("page_archive_title", ["Archive (ZIP / tar.gz)", "Arşiv (ZIP / tar.gz)"]),
    ("page_dedup_title", ["Duplicate File Finder", "Tekrarlayan Dosya Bulucu"]),
    ("page_rename_title", ["Batch Rename", "Toplu Yeniden Adlandır"]),
    ("page_watch_title", ["File Watcher", "Dosya İzleyici"]),
    ("page_sysinfo_title", ["System Info", "Sistem Bilgisi"]),
    ("page_env_title", [".env Checker", ".env Karşılaştırıcı"]),
    ("page_eol_title", ["Line Endings (CRLF / LF)", "Satır Sonu (CRLF / LF)"]),
    ("page_loc_title", ["Lines of Code Counter", "Kod Satır Sayacı"]),
    ("page_split_title", ["Split / Join File", "Dosya Böl / Birleştir"]),
    ("page_ps_title", ["Running Processes", "Çalışan Süreçler"]),
    ("page_clean_title", ["Artifact Cleaner", "Proje Artık Temizleyici"]),
    ("page_clip_title", ["Clipboard", "Pano (Clipboard)"]),
    ("page_secrets_title", ["Secret Scanner", "Gizli Bilgi Tarayıcı"]),
    ("page_tail_title", ["Log Tail & Filter", "Log İzleyici (tail)"]),
    ("page_json_title", ["JSON Tools", "JSON Araçları"]),
    ("page_encode_title", ["Encode / Decode", "Encode / Decode"]),
    ("page_jwt_title", ["JWT Decoder", "JWT Çözücü"]),
    ("page_jwt_sign_title", ["JWT Sign / Verify", "JWT İmzala / Doğrula"]),
    ("page_gen_title", ["UUID & Password Generator", "UUID & Şifre Üretici"]),
    ("page_time_title", ["Timestamp Converter", "Zaman Damgası"]),
    ("page_regex_title", ["Regex Tester", "Regex Test Edici"]),
    ("page_diff_title", ["Text / File Diff", "Metin / Dosya Farkı"]),
    ("page_convert_title", ["Base & Color Converter", "Taban & Renk Dönüştürücü"]),
    ("page_cron_title", ["Cron Explainer", "Cron Açıklayıcı"]),
    ("page_format_title", ["Data Format Converter", "Veri Format Dönüştürücü"]),
    ("page_qr_title", ["QR Code Generator", "QR Kod Üretici"]),
    ("page_mock_title", ["Mock Data & Lorem", "Sahte Veri & Lorem"]),
    ("page_jq_title", ["JSON Query (jq Path)", "JSON Sorgu (jq Path)"]),
    ("page_sql_title", ["SQL Formatter", "SQL Formatlayıcı"]),
    ("page_curl_title", ["cURL Converter", "cURL Çevirici"]),
    ("page_escape_title", ["Escape / Unescape", "Escape / Unescape"]),
    ("page_text_title", ["Text Tools & Case", "Metin Araçları & Case"]),
    ("page_md_title", ["Markdown → HTML", "Markdown → HTML"]),
    ("page_chmod_title", ["Chmod Permission Calculator", "Chmod İzin Hesaplayıcı"]),
    ("page_semver_title", ["SemVer Comparator", "SemVer Karşılaştırıcı"]),
    ("page_hexdump_title", ["HEX Dump Viewer", "HEX Dump Görüntüleyici"]),
    ("page_url_title", ["URL Parser", "URL Ayrıştırıcı"]),
    ("page_cert_title", ["Local Certificate Inspector", "Yerel Sertifika İnceleyici"]),
    ("page_unit_title", ["Unit Converter", "Birim Dönüştürücü"]),
    ("page_gitignore_title", [".gitignore Generator", ".gitignore Üretici"]),
    ("page_vector_chat_title", ["Vector DB — RAG Chat", "Vektör DB — RAG Sohbet"]),
    ("page_vector_ingest_title", ["Vector DB — Ingest", "Vektör DB — İndeksle"]),
    ("page_vector_manage_title", ["Vector DB — Collections & Sources", "Vektör DB — Koleksiyon & Kaynaklar"]),
    ("page_traceroute_title", ["Traceroute", "Ağ Yolu (Traceroute)"]),
    ("page_scan_title", ["CIDR Scanner", "CIDR Tarayıcı"]),
    ("page_speedtest_title", ["Speed Test", "Hız Testi"]),
    ("page_mail_check_title", ["Mail DNS Check", "E-posta DNS Kontrolü"]),
    ("page_proxy_title", ["HTTP Proxy", "HTTP Proxy"]),
    ("page_graphql_title", ["GraphQL Client", "GraphQL İstemci"]),
    ("page_sync_title", ["Directory Sync", "Dizin Senkronizasyonu"]),
    ("page_encrypt_title", ["File Encrypt / Decrypt", "Dosya Şifrele / Çöz"]),
    ("page_image_title", ["Image & EXIF Tool", "Görsel & EXIF Aracı"]),
    ("page_pdf_title", ["PDF Tool", "PDF Aracı"]),
    ("page_tree_title", ["Directory Tree", "Dizin Ağacı"]),
    ("page_replace_title", ["Bulk Find & Replace", "Toplu Bul & Değiştir"]),
    ("page_csv_title", ["CSV Viewer & JSON", "CSV Görüntüleyici & JSON"]),
    ("page_bits_title", ["Bits & Base Mask", "Bit & Taban İşlemleri"]),
    ("page_fake_title", ["Turkish Fake Data", "Türkçe Sahte Veri"]),
    ("page_snippet_title", ["cURL Code Snippet", "cURL Kod Çevirici"]),
    ("page_git_title", ["Git Statistics", "Git İstatistikleri"]),
    ("page_env_diff_title", ["Env File Diff", "Env Fark Karşılaştırıcı"]),
    ("page_docker_title", ["Docker Inspector", "Docker Araçları"]),
    ("page_pipe_title", ["Workflow Pipeline", "İş Akışı Zinciri"]),
    ("page_local_rag_title", ["Local SQLite RAG", "Yerel SQLite RAG"]),
    ("page_plugins_title", ["External Plugins (plugin.json)", "Harici Eklentiler (plugin.json)"]),
    ("page_ping_sidebar", ["Ping", "Ping"]),
    ("page_port_sidebar", ["Port Check", "Port Kontrol"]),
    ("page_download_sidebar", ["Download", "Dosya İndir"]),
    ("page_tls_sidebar", ["TLS Certificate", "TLS Sertifika"]),
    ("page_headers_sidebar", ["Headers & Redirects", "Başlık & Yönlendirme"]),
    ("page_ip_sidebar", ["IP & Interfaces", "IP & Arayüzler"]),
    ("page_subnet_sidebar", ["Subnet (CIDR)", "Alt Ağ (CIDR)"]),
    ("page_whois_sidebar", ["WHOIS", "WHOIS"]),
    ("page_serve_sidebar", ["File Server", "Dosya Sunucusu"]),
    ("page_bench_sidebar", ["HTTP Bench", "HTTP Bench"]),
    ("page_lookup_sidebar", ["HTTP/Port Lookup", "HTTP/Port Sözlük"]),
    ("page_mac_sidebar", ["MAC Address", "MAC Adresi"]),
    ("page_probe_sidebar", ["URL Probe", "URL Probe"]),
    ("page_ws_sidebar", ["WebSocket", "WebSocket"]),
    ("page_crypto_sidebar", ["HMAC & Strength", "HMAC & Güç"]),
    ("page_port_proc_sidebar", ["Port → Process", "Port → Süreç"]),
    ("page_search_sidebar", ["Search", "Arama"]),
    ("page_du_sidebar", ["Disk Usage", "Dizin Boyutu"]),
    ("page_archive_sidebar", ["Archive", "Arşiv"]),
    ("page_dedup_sidebar", ["Dedup Finder", "Tekrar Bulucu"]),
    ("page_rename_sidebar", ["Batch Rename", "Toplu Adlandır"]),
    ("page_watch_sidebar", ["File Watch", "Dosya İzle"]),
    ("page_env_sidebar", [".env Check", ".env Kontrol"]),
    ("page_eol_sidebar", ["CRLF / LF", "CRLF / LF"]),
    ("page_loc_sidebar", ["LOC Counter", "Satır Sayacı"]),
    ("page_split_sidebar", ["Split / Join", "Böl / Birleştir"]),
    ("page_ps_sidebar", ["Processes (ps)", "Süreçler (ps)"]),
    ("page_clean_sidebar", ["Clean Artifacts", "Artık Temizle"]),
    ("page_clip_sidebar", ["Clipboard", "Pano"]),
    ("page_secrets_sidebar", ["Secret Scanner", "Secret Tarayıcı"]),
    ("page_tail_sidebar", ["Log Tail", "Log İzleyici"]),
    ("page_json_sidebar", ["JSON", "JSON"]),
    ("page_jwt_sign_sidebar", ["JWT Sign", "JWT İmzala"]),
    ("page_gen_sidebar", ["Generator", "Üretici"]),
    ("page_time_sidebar", ["Timestamp", "Zaman Damgası"]),
    ("page_regex_sidebar", ["Regex Test", "Regex Test"]),
    ("page_diff_sidebar", ["Diff", "Diff (Fark)"]),
    ("page_convert_sidebar", ["Base & Color", "Taban & Renk"]),
    ("page_cron_sidebar", ["Cron", "Cron"]),
    ("page_format_sidebar", ["JSON/TOML/YAML/CSV", "JSON/TOML/YAML/CSV"]),
    ("page_qr_sidebar", ["QR Code", "QR Kod"]),
    ("page_mock_sidebar", ["Lorem / Mock", "Lorem / Mock"]),
    ("page_jq_sidebar", ["JSON Query (jq)", "JSON Sorgu (jq)"]),
    ("page_sql_sidebar", ["SQL Format", "SQL Formatla"]),
    ("page_escape_sidebar", ["Escape", "Escape"]),
    ("page_text_sidebar", ["Text / Case", "Metin / Case"]),
    ("page_md_sidebar", ["Markdown→HTML", "Markdown→HTML"]),
    ("page_chmod_sidebar", ["Chmod", "Chmod"]),
    ("page_semver_sidebar", ["SemVer", "SemVer"]),
    ("page_hexdump_sidebar", ["HEX Dump", "HEX Dump"]),
    ("page_url_sidebar", ["URL Parser", "URL Ayrıştır"]),
    ("page_cert_sidebar", ["PEM/CRT Inspect", "PEM/CRT İncele"]),
    ("page_unit_sidebar", ["Unit Converter", "Birim Çevirici"]),
    ("page_gitignore_sidebar", [".gitignore", ".gitignore"]),
    ("page_vector_chat_sidebar", ["RAG Chat", "RAG Sohbet"]),
    ("page_vector_ingest_sidebar", ["Ingest", "İndeksle"]),
    ("page_vector_manage_sidebar", ["Collections & Sources", "Koleksiyon & Kaynaklar"]),
    ("page_traceroute_sidebar", ["Traceroute", "Traceroute"]),
    ("page_scan_sidebar", ["CIDR Scan", "CIDR Tara"]),
    ("page_speedtest_sidebar", ["Speedtest", "Hız Testi"]),
    ("page_mail_check_sidebar", ["Mail Check", "Mail Check"]),
    ("page_graphql_sidebar", ["GraphQL", "GraphQL"]),
    ("page_sync_sidebar", ["Sync", "Sync"]),
    ("page_image_sidebar", ["Image", "Görsel"]),
    ("page_pdf_sidebar", ["PDF", "PDF"]),
    ("page_tree_sidebar", ["Tree", "Tree"]),
    ("page_replace_sidebar", ["Bulk Replace", "Toplu Değiştir"]),
    ("page_csv_sidebar", ["CSV", "CSV"]),
    ("page_bits_sidebar", ["Bits", "Bits"]),
    ("page_fake_sidebar", ["Fake Data", "Sahte Veri"]),
    ("page_snippet_sidebar", ["Snippet", "Snippet"]),
    ("page_git_sidebar", ["Git Stats", "Git Stats"]),
    ("page_env_diff_sidebar", ["Env Diff", "Env Diff"]),
    ("page_docker_sidebar", ["Docker", "Docker"]),
    ("page_pipe_sidebar", ["Pipeline", "Pipeline"]),
    ("page_local_rag_sidebar", ["Local RAG", "Yerel RAG"]),
    ("page_request_desc", ["Send GET, POST, PUT, or DELETE requests with custom headers and JSON body.", "GET, POST, PUT veya DELETE isteği gönderin; özel başlık ve JSON gövde ekleyin."]),
    ("page_ping_desc", ["Send ICMP ping packets to a domain or IP address.", "Hedef alan adı veya IP adresine ICMP ping paketleri gönderin."]),
    ("page_port_desc", ["Check whether single ports or ranges are open on a target host.", "Hedef host üzerinde tek port veya aralıkların açık olup olmadığını kontrol edin."]),
    ("page_download_desc", ["Download a file from a URL to disk.", "Belirtilen URL'den dosyayı diske indirin."]),
    ("page_dns_desc", ["Query A, AAAA, CNAME, MX, TXT, or NS DNS records.", "Alan adı için A, AAAA, CNAME, MX, TXT veya NS kayıtlarını sorgulayın."]),
    ("page_tls_desc", ["Inspect a host's SSL/TLS certificate issuer and remaining validity days.", "Alan adının SSL/TLS sertifika sağlayıcısını ve kalan geçerlilik gününü kontrol edin."]),
    ("page_headers_desc", ["Inspect HTTP redirect chains, response latency, and security headers.", "HTTP yönlendirme zincirini, yanıt süresini ve güvenlik başlıklarını inceleyin."]),
    ("page_ip_desc", ["Display local IP, network interfaces, and optional public IP info.", "Varsayılan yerel IP, ağ arayüzleri ve isteğe bağlı genel IP bilgisini görüntüleyin."]),
    ("page_subnet_desc", ["Calculate network, broadcast, mask, and usable host range for an IPv4 CIDR.", "IPv4 CIDR bloğu için ağ, broadcast, maske ve kullanılabilir IP aralığını hesaplayın."]),
    ("page_whois_desc", ["Query domain or IP WHOIS records over TCP port 43.", "TCP 43 üzerinden alan adı veya IP WHOIS kaydını sorgulayın."]),
    ("page_serve_desc", ["Quickly share a local directory over HTTP.", "Seçtiğiniz dizini yerel ağda hızlıca HTTP üzerinden paylaşın."]),
    ("page_bench_desc", ["Send concurrent requests to a URL and measure RPS and latency.", "Belirtilen URL'ye eşzamanlı istek gönderip RPS ve gecikme istatistiklerini ölçün."]),
    ("page_lookup_desc", ["Look up HTTP status codes and common TCP ports offline.", "HTTP durum kodu veya yaygın TCP port numarasının anlamını çevrimdışı öğrenin."]),
    ("page_mac_desc", ["Convert MAC address formats or generate random local MAC addresses.", "MAC adresini farklı biçimlere çevirin veya rastgele lokal MAC üretin."]),
    ("page_probe_desc", ["Check status codes and latency for multiple URLs in batch.", "Birden fazla URL'nin durum kodunu ve yanıt süresini toplu kontrol edin."]),
    ("page_ws_desc", ["Open a WebSocket (ws/wss) connection, send a message, and view the reply.", "WebSocket (ws/wss) bağlantısı açıp mesaj gönderin ve yanıtı görüntüleyin."]),
    ("page_crypto_desc", ["Compute HMAC-SHA256, PBKDF2-HMAC-SHA256, or measure password entropy.", "HMAC-SHA256, PBKDF2-HMAC-SHA256 üretin veya şifre entropisini ölçün."]),
    ("page_port_proc_desc", ["Find which process is using a TCP/UDP port and optionally terminate it (dry-run by default).", "Bir TCP/UDP portunu kullanan süreci bulun ve isterseniz güvenli şekilde sonlandırın (varsayılan dry-run)."]),
    ("page_copy_desc", ["Copy a file or directory (with --recursive) to a destination.", "Tek bir dosyayı veya --recursive seçeneğiyle bir dizini hedefe kopyalayın."]),
    ("page_hash_desc", ["Calculate and verify SHA-256 / MD5 checksums for files or text.", "Dosya veya metnin SHA-256 / MD5 özetini hesaplayın ve doğrulayın."]),
    ("page_search_desc", ["Search a directory by file name and/or text content.", "Bir dizinde dosya adı ve/veya içerik eşleşmesi arayın."]),
    ("page_du_desc", ["List subfolder and file sizes in descending order.", "Bir dizindeki alt klasör ve dosyaların boyutlarını büyükten küçüğe listeleyin."]),
    ("page_archive_desc", ["Create or extract .zip and .tar.gz archives.", ".zip veya .tar.gz arşivi oluşturun ya da mevcut bir arşivi çıkarın."]),
    ("page_dedup_desc", ["Group duplicate files by content hash and report reclaimable space.", "İçerik hash'ine göre aynı dosyaları gruplayıp kazanılabilir alanı raporlayın."]),
    ("page_rename_desc", ["Batch rename files with prefix, suffix, find/replace, and numbering.", "Ön ek, son ek, bul/değiştir ve numaralandırma ile toplu yeniden adlandırın."]),
    ("page_watch_desc", ["Watch a file or folder for changes.", "Belirtilen dosya veya klasörde oluşan değişiklikleri izleyin."]),
    ("page_sysinfo_desc", ["Display OS, CPU, memory, and disk usage summary.", "İşletim sistemi, CPU, bellek ve disk kullanım özetini görüntüleyin."]),
    ("page_env_desc", ["Report empty/duplicate keys in .env and compare against .env.example.", ".env dosyasındaki boş/tekrarlanan anahtarları ve .env.example farklarını raporlayın."]),
    ("page_eol_desc", ["Detect or convert line endings (CRLF / LF).", "Dosyanın satır sonu biçimini (CRLF / LF) tespit edin veya dönüştürün."]),
    ("page_loc_desc", ["Summarize files, code, comment, and blank lines by language.", "Bir projedeki dillere göre dosya, kod, yorum ve boş satır sayılarını özetleyin."]),
    ("page_split_desc", ["Split large files into parts or join parts back together.", "Büyük dosyaları parçalara bölün veya parçaları tekrar birleştirin."]),
    ("page_ps_desc", ["List and filter running processes by memory/CPU usage.", "Çalışan süreçleri RAM/CPU kullanımına göre listeleyin ve filtreleyin."]),
    ("page_clean_desc", ["Scan or remove project artifacts like node_modules, target, and dist.", "Projelerdeki node_modules, target, dist gibi artık klasörleri tarayın veya temizleyin."]),
    ("page_clip_desc", ["Read from or write text to the system clipboard.", "Sistem panosundaki metni okuyun veya yeni metin yazın."]),
    ("page_secrets_desc", ["Scan files or folders for leaked API keys, tokens, private keys, or hardcoded secrets (masked output).", "Dosya veya klasörlerde unutulmuş API anahtarı, token, private key veya parolaları maskeli olarak tarayın."]),
    ("page_tail_desc", ["Read the last N lines of a log file with optional regex/level filtering (ERROR, WARN).", "Log dosyasının son N satırını okuyun ve isteğe bağlı regex/seviye filtresi (ERROR, WARN) uygulayın."]),
    ("page_json_desc", ["Format, minify, or validate JSON data.", "JSON verisini formatlayın, küçültün (minify) veya doğrulayın."]),
    ("page_encode_desc", ["Encode or decode Base64, Base64URL, or URL text.", "Metinleri Base64, Base64URL veya URL biçiminde kodlayın/çözün."]),
    ("page_jwt_desc", ["Decode JWT header, payload, and timestamps locally.", "JWT token'ın header, payload ve zaman bilgilerini yerel olarak inceleyin."]),
    ("page_jwt_sign_desc", ["Sign or verify HS256 JWT tokens for testing.", "Test amaçlı HS256 JWT üretin veya imzasını doğrulayın."]),
    ("page_gen_desc", ["Generate cryptographically random UUID v4 or passwords.", "Kriptografik rastgele UUID v4 veya güvenli şifre/token üretin."]),
    ("page_time_desc", ["Convert between Unix timestamps (s/ms) and UTC date-time.", "Unix zaman damgası (sn/ms) ve UTC tarih-saat arasında dönüşüm yapın."]),
    ("page_regex_desc", ["Test regular expressions on text with match and group details.", "Düzenli ifadeyi metin üzerinde test edin, eşleşmeleri ve grupları görün."]),
    ("page_diff_desc", ["Compare two texts or files line by line.", "İki metin veya iki dosya arasındaki satır satır farkları karşılaştırın."]),
    ("page_convert_desc", ["Convert number bases (BIN/OCT/DEC/HEX) and colors (HEX/RGB/HSL).", "Sayı tabanı (BIN/OCT/DEC/HEX) ve renk (HEX/RGB/HSL) dönüşümleri yapın."]),
    ("page_cron_desc", ["Explain 5-field cron expressions and list upcoming run times.", "5 alanlı cron ifadesini açıklayın ve sonraki çalışma zamanlarını listeleyin."]),
    ("page_format_desc", ["Convert between JSON, TOML, YAML, and CSV formats.", "JSON, TOML, YAML ve CSV biçimleri arasında dönüşüm yapın."]),
    ("page_qr_desc", ["Generate QR codes with optional SVG file export.", "Metin veya URL için terminal QR kodu üretin; isteğe bağlı SVG kaydedin."]),
    ("page_mock_desc", ["Generate lorem ipsum, fake emails, IPv4 addresses, or user JSON.", "Lorem ipsum, sahte e-posta, IPv4 veya kullanıcı JSON verisi üretin."]),
    ("page_jq_desc", ["Query JSON with dot/path syntax (e.g. users[0].email).", "JSON içinden yol sorgusuyla (ör. users[0].email) veri filtreleyin."]),
    ("page_sql_desc", ["Format or minify SQL queries for readability.", "Karmaşık SQL sorgularını okunabilir satırlara ayırın veya küçültün."]),
    ("page_curl_desc", ["Parse a cURL command into a zez request command.", "cURL komutunu ayrıştırıp zez request komutuna dönüştürün."]),
    ("page_escape_desc", ["Escape or unescape JSON, HTML entities, or Unicode sequences.", "JSON, HTML entity veya Unicode (\\uXXXX) kaçışlarını kodlayın/çözün."]),
    ("page_text_desc", ["Line/word/byte stats, sort, uniq, and camel/snake/kebab case conversions.", "Satır/kelime/byte sayısı, sıralama, uniq ve camel/snake/kebab dönüşümleri."]),
    ("page_md_desc", ["Convert Markdown text to clean HTML.", "Markdown metnini temiz HTML biçimine dönüştürün."]),
    ("page_chmod_desc", ["Convert numeric (755) and symbolic (rwxr-xr-x) Unix permissions.", "Sayısal (755) ve sembolik (rwxr-xr-x) Unix dosya izinlerini çevirin."]),
    ("page_semver_desc", ["Compare SemVer versions or ranges (^, ~, >=, <).", "SemVer sürümlerini veya aralıklarını (^, ~, >=, <) karşılaştırın."]),
    ("page_hexdump_desc", ["Inspect byte-level offset, HEX, and ASCII view of a file.", "Dosyanın byte düzeyinde offset, HEX ve ASCII görünümünü inceleyin."]),
    ("page_url_desc", ["Parse URLs into scheme, host, port, path, fragment, and query params.", "URL'yi scheme, host, port, path, fragment ve query parametrelerine ayırın."]),
    ("page_cert_desc", ["Inspect local .pem/.crt/.der X.509 certificates offline.", "Diskteki .pem/.crt/.der X.509 sertifikalarını çevrimdışı çözümleyin."]),
    ("page_unit_desc", ["Convert between data size, time, length, and temperature units.", "Veri boyutu, süre, uzunluk ve sıcaklık birimleri arasında dönüşüm yapın."]),
    ("page_gitignore_desc", ["Generate ready-to-use .gitignore templates for languages and OSes.", "Farklı diller ve işletim sistemleri için hazır .gitignore şablonları üretin."]),
    ("page_vector_chat_desc", ["Connect Qdrant sources to an Ollama / OpenAI model for cited RAG chat.", "Qdrant kaynaklarını seçili Ollama / OpenAI modeline bağlayıp kaynak atıflı sohbet edin."]),
    ("page_vector_ingest_desc", ["Chunk files, folders, or text and ingest embeddings into Qdrant.", "Dosya, klasör veya metni parçalayıp embedding API ile Qdrant koleksiyonuna yükleyin."]),
    ("page_vector_manage_desc", ["Manage Qdrant collections, indexed sources, and raw vector points.", "Qdrant koleksiyonlarını, yüklü kaynakları ve ham vektör kayıtlarını yönetin."]),
    ("page_traceroute_desc", ["Analyze hop-by-hop network route to a host.", "Hedefe giden hop-hop ağ yolunu analiz edin."]),
    ("page_scan_desc", ["Scan hosts and ports across a CIDR range.", "CIDR aralığında host ve açık port taraması yapın."]),
    ("page_speedtest_desc", ["Measure download and upload throughput (Mbps).", "İndirme ve isteğe bağlı yükleme hızını (Mbps) ölçün."]),
    ("page_mail_check_desc", ["Inspect MX, SPF, DMARC, and DKIM DNS records.", "MX, SPF, DMARC ve opsiyonel DKIM DNS kayıtlarını denetleyin."]),
    ("page_proxy_desc", ["Start a local logging HTTP reverse proxy.", "İstek ve yanıtları loglayan yerel HTTP proxy başlatın."]),
    ("page_graphql_desc", ["Run GraphQL queries and schema introspection.", "GraphQL sorguları ve şema introspection çalıştırın."]),
    ("page_sync_desc", ["One-way directory sync with SHA-256 comparison.", "SHA-256 karşılaştırmalı tek yönlü dizin senkronizasyonu (dry-run)."]),
    ("page_encrypt_desc", ["Encrypt or decrypt files using AES-256-GCM + Argon2id.", "AES-256-GCM + Argon2id ile dosya şifreleyin veya çözün."]),
    ("page_image_desc", ["Inspect EXIF, resize, convert, and strip EXIF metadata.", "EXIF görüntüleyin, görseli boyutlandırın, dönüştürün veya EXIF temizleyin."]),
    ("page_pdf_desc", ["Inspect, extract text, merge, and split PDF documents.", "PDF bilgi, metin çıkarma, birleştirme ve bölme işlemleri."]),
    ("page_tree_desc", ["Render directory tree respecting .gitignore rules.", ".gitignore kurallarına uygun dizin ağacı görüntüleyin."]),
    ("page_replace_desc", ["Regex find & replace across folders (preview first).", "Dizin genelinde regex ile toplu arama-değiştirme (dry-run)."]),
    ("page_csv_desc", ["Inspect, filter, and convert CSV data to JSON.", "CSV verisini tablo olarak görüntüleyin, filtreleyin veya JSON'a çevirin."]),
    ("page_bits_desc", ["Convert bases and run bitwise ops (and/or/xor/shift).", "Sayı tabanlarını ve bit maskesi işlemlerini inceleyin."]),
    ("page_fake_desc", ["Generate Turkish-friendly fake names, emails, IBANs, etc.", "Türkçe isim, e-posta, telefon, adres, şirket ve IBAN üretin."]),
    ("page_snippet_desc", ["Convert cURL commands to Rust, Python, JS, or Go.", "cURL komutunu Rust, Python, JS veya Go koduna çevirin."]),
    ("page_git_desc", ["View contributor commit stats and large tracked files.", "Katkıcı commit istatistiklerini ve büyük dosyaları bulun."]),
    ("page_env_diff_desc", ["Compare two .env files and find missing/changed keys.", "İki .env dosyasındaki eksik ve farklı anahtarları bulun."]),
    ("page_docker_desc", ["List containers and inspect container logs.", "Docker container listesini ve loglarını görüntüleyin."]),
    ("page_pipe_desc", ["Chain tool outputs sequentially (e.g. json -> jq -> hash).", "Bir aracın çıktısını sonraki araca aktararak zincir çalıştırın."]),
    ("page_local_rag_desc", ["Serverless SQLite hybrid BM25+vector RAG (PDF/DOCX/HTML).", "Sunucusuz SQLite ile hibrit BM25+vektör RAG ve PDF/DOCX/HTML ingest."]),
    ("page_plugins_desc", ["Discover and run external executable plugins defined via plugin.json manifests.", "plugin.json manifestli harici eklentileri keşfedin, formdan parametre verip çalıştırın."]),
    ("page_request_output_title", ["HTTP Response", "HTTP Yanıtı"]),
    ("page_ping_output_title", ["Ping Result", "Ping Sonucu"]),
    ("page_port_output_title", ["Port Status", "Port Durumları"]),
    ("page_download_output_title", ["Download Result", "İndirme Sonucu"]),
    ("page_dns_output_title", ["DNS Records", "DNS Kayıtları"]),
    ("page_tls_output_title", ["Certificate Info", "Sertifika Bilgileri"]),
    ("page_headers_output_title", ["Headers & Redirect Report", "Başlık & Yönlendirme Raporu"]),
    ("page_ip_output_title", ["Network Info", "Ağ Bilgileri"]),
    ("page_subnet_output_title", ["Subnet Calculation", "Alt Ağ Hesabı"]),
    ("page_whois_output_title", ["WHOIS Record", "WHOIS Kaydı"]),
    ("page_serve_output_title", ["Server Log", "Sunucu Günlüğü"]),
    ("page_bench_output_title", ["Benchmark Results", "Benchmark Sonuçları"]),
    ("page_lookup_output_title", ["Lookup Result", "Sözlük Sonucu"]),
    ("page_mac_output_title", ["MAC Output", "MAC Çıktısı"]),
    ("page_probe_output_title", ["URL Health Report", "URL Sağlık Raporu"]),
    ("page_ws_output_title", ["WebSocket Messages", "WebSocket Mesajları"]),
    ("page_crypto_output_title", ["Crypto Output", "Kripto Çıktısı"]),
    ("page_port_proc_output_title", ["Port Process Output", "Port Süreç Çıktısı"]),
    ("page_copy_output_title", ["Copy Result", "Kopyalama Sonucu"]),
    ("page_hash_output_title", ["Hash Digest", "Hash Özeti"]),
    ("page_search_output_title", ["Search Results", "Arama Sonuçları"]),
    ("page_du_output_title", ["Disk Usage Report", "Disk Boyut Raporu"]),
    ("page_archive_output_title", ["Archive Result", "Arşiv Sonucu"]),
    ("page_dedup_output_title", ["Duplicate Files Report", "Tekrarlayan Dosya Raporu"]),
    ("page_rename_output_title", ["Rename Plan / Result", "Adlandırma Planı / Sonucu"]),
    ("page_watch_output_title", ["File Events", "Dosya Olayları"]),
    ("page_sysinfo_output_title", ["System Summary", "Sistem Özeti"]),
    ("page_env_output_title", [".env Check Report", ".env Kontrol Raporu"]),
    ("page_eol_output_title", ["Line Ending Report", "Satır Sonu Raporu"]),
    ("page_loc_output_title", ["Line Count Table", "Satır Sayım Tablosu"]),
    ("page_split_output_title", ["Split / Join Result", "Bölme / Birleştirme Sonucu"]),
    ("page_ps_output_title", ["Process List", "Süreç Listesi"]),
    ("page_clean_output_title", ["Clean Report", "Temizlik Raporu"]),
    ("page_secrets_output_title", ["Secret Scan Report", "Secret Tarama Raporu"]),
    ("page_tail_output_title", ["Log Output", "Log Çıktısı"]),
    ("page_json_output_title", ["JSON Output", "JSON Çıktısı"]),
    ("page_encode_output_title", ["Converted Text", "Dönüştürülmüş Metin"]),
    ("page_jwt_output_title", ["Decoded JWT", "Çözümlenmiş JWT"]),
    ("page_jwt_sign_output_title", ["Signature / Token Output", "İmza / Token Çıktısı"]),
    ("page_gen_output_title", ["Generated Values", "Üretilen Değerler"]),
    ("page_time_output_title", ["Time Conversion", "Zaman Dönüşümü"]),
    ("page_regex_output_title", ["Regex Matches", "Regex Eşleşmeleri"]),
    ("page_diff_output_title", ["Diff View", "Fark Görünümü (Diff)"]),
    ("page_convert_output_title", ["Conversion Result", "Dönüşüm Sonucu"]),
    ("page_cron_output_title", ["Cron Explanation", "Cron Açıklaması"]),
    ("page_format_output_title", ["Converted Data", "Dönüştürülmüş Veri"]),
    ("page_qr_output_title", ["QR Summary", "QR Kod Özeti"]),
    ("page_mock_output_title", ["Generated Data", "Üretilen Veri"]),
    ("page_jq_output_title", ["Query Result", "Sorgu Sonucu"]),
    ("page_sql_output_title", ["Formatted SQL", "Formatlanmış SQL"]),
    ("page_curl_output_title", ["Generated Command", "Oluşturulan Komut"]),
    ("page_escape_output_title", ["Escape / Unescape Output", "Escape / Unescape Çıktısı"]),
    ("page_text_output_title", ["Text Output", "Metin Çıktısı"]),
    ("page_md_output_title", ["HTML Output", "HTML Çıktısı"]),
    ("page_chmod_output_title", ["Permission Details", "İzin Açıklaması"]),
    ("page_semver_output_title", ["Version Comparison", "Sürüm Karşılaştırması"]),
    ("page_hexdump_output_title", ["HEX Dump Output", "HEX Dump Çıktısı"]),
    ("page_url_output_title", ["Parsed URL", "Ayrıştırılmış URL"]),
    ("page_cert_output_title", ["Local Certificate Info", "Yerel Sertifika Bilgileri"]),
    ("page_unit_output_title", ["Unit Conversion", "Birim Dönüşümü"]),
    ("page_gitignore_output_title", [".gitignore Content", ".gitignore İçeriği"]),
    ("page_vector_chat_output_title", ["RAG Answer & Context", "RAG Yanıtı & Kullanılan Bağlam"]),
    ("page_vector_ingest_output_title", ["Ingest / Preview Output", "İndeksleme / Önizleme Çıktısı"]),
    ("page_vector_manage_output_title", ["Collections / Sources / CRUD Output", "Koleksiyon / Kaynak / CRUD Çıktısı"]),
    ("page_traceroute_output_title", ["Traceroute Report", "Traceroute Raporu"]),
    ("page_scan_output_title", ["Scan Report", "Tarama Raporu"]),
    ("page_speedtest_output_title", ["Speed Test Result", "Hız Testi Sonucu"]),
    ("page_mail_check_output_title", ["Mail DNS Report", "E-posta DNS Raporu"]),
    ("page_proxy_output_title", ["Proxy Logs", "Proxy Logları"]),
    ("page_graphql_output_title", ["GraphQL Response", "GraphQL Yanıtı"]),
    ("page_sync_output_title", ["Sync Report", "Sync Raporu"]),
    ("page_encrypt_output_title", ["Crypto Result", "Şifreleme Sonucu"]),
    ("page_image_output_title", ["Image Result", "Görsel Sonucu"]),
    ("page_pdf_output_title", ["PDF Result", "PDF Sonucu"]),
    ("page_tree_output_title", ["Tree View", "Dizin Ağacı"]),
    ("page_replace_output_title", ["Replace Report", "Değiştirme Raporu"]),
    ("page_csv_output_title", ["CSV Output", "CSV Çıktısı"]),
    ("page_bits_output_title", ["Bits Output", "Bit Çıktısı"]),
    ("page_snippet_output_title", ["Code Snippet", "Kod Çıktısı"]),
    ("page_git_output_title", ["Git Report", "Git Raporu"]),
    ("page_env_diff_output_title", ["Env Diff Report", "Env Fark Raporu"]),
    ("page_docker_output_title", ["Docker Output", "Docker Çıktısı"]),
    ("page_pipe_output_title", ["Pipeline Output", "Zincir Çıktısı"]),
    ("page_local_rag_output_title", ["Local RAG Output", "Yerel RAG Çıktısı"]),
    ("page_plugins_output_title", ["Plugin Output", "Eklenti Çıktısı"]),
    ("page_request_output_ph", ["HTTP status code and response body will appear here...", "HTTP durum kodu ve yanıt gövdesi burada görünecek..."]),
    ("page_qr_output_ph", ["QR preview appears above and saved file summary appears here...", "QR kod üretildiğinde önizleme yukarıda, dosya yolu özeti burada görünecek..."]),
    ("page_diff_output_ph", ["Colorized diff will appear above after comparing two texts or files...", "İki metin veya dosyayı karşılaştırdığınızda renkli farklar yukarıda görünecek..."]),
    ("page_convert_output_ph", ["Number base or color conversion result will appear here...", "Sayı tabanı veya renk dönüşüm sonucu burada görünecek..."]),
    ("page_serve_output_ph", ["Server status and request log will appear here...", "Sunucu başlatıldığında durum ve istek günlüğü burada görünecek..."]),
    ("page_json_output_ph", ["Formatted/converted data will appear here...", "Formatlanmış/dönüştürülmüş veri burada görünecek..."]),
    ("page_vector_chat_output_ph", ["AI answer and cited source chunks will appear here as Markdown...", "AI yanıtı ve kullanılan kaynak parçaları burada Markdown olarak görünecek..."]),
    ("page_vector_ingest_output_ph", ["Chunk preview, embeddings, or ingest report will appear here...", "Chunk önizleme, embedding veya indeksleme raporu burada görünecek..."]),
    ("page_vector_manage_output_ph", ["Qdrant collections, sources, and CRUD responses will appear here...", "Qdrant koleksiyon, kaynak listesi ve CRUD yanıtları burada görünecek..."]),
    ("page_plugins_output_ph", ["Plugin stdout, stderr, and status will appear here...", "Eklenti çıktısı (stdout / stderr) burada görünecek..."]),
    ("page_hexdump_output_ph", ["Offset, HEX, and ASCII dump will appear here...", "Dosyanın offset, HEX ve ASCII dökümü burada görünecek..."]),
    ("page_md_output_ph", ["Generated HTML will appear here...", "Üretilen HTML kodu burada görünecek..."]),
    ("page_ps_output_ph", ["Report table will appear here...", "Tablo raporu burada görünecek..."]),
    ("page_default_output_ph", ["Output will appear here when this tool runs...", "Bu araç çalıştırıldığında çıktı burada görünecek..."]),
    ("quick_open_ctrlplus_p", ["Quick Open (Ctrl+P)", "Hızlı Dosya Aç (Ctrl+P)"]),
    ("quick_open_placeholder", ["Type a file name or path to open...", "Açmak için dosya adı veya yol yazın..."]),
    ("close_tab", ["Close", "Kapat"]),
    ("close_other_tabs", ["Close Others", "Diğerlerini Kapat"]),
    ("close_tabs_to_right", ["Close to the Right", "Sağdakileri Kapat"]),
    ("close_all_tabs", ["Close All", "Tümünü Kapat"]),
    ("copy_relative_path", ["Copy Relative Path", "Göreli Yolu Kopyala"]),
    ("error_locations", ["Jump to:", "Satıra git:"]),
    ("global_search_ctrlplus_shiftplus_f", ["Search in Files (Ctrl+Shift+F)", "Dosyalarda Ara (Ctrl+Shift+F)"]),
    ("global_search_placeholder", ["Search text across project files...", "Proje dosyalarında aranacak metin..."]),
    ("global_replace_placeholder", ["Replace with (optional)...", "Yerine yazılacak metin (opsiyonel)..."]),
    ("replace_all", ["Replace All", "Tümünü Değiştir"]),
    ("search_action", ["Search", "Ara"]),
    ("no_content_matches", ["No matches found in project files.", "Proje dosyalarında eşleşme bulunamadı."]),
    ("format_on_save", ["Format on Save", "Kaydederken Biçimlendir"]),
    ("auto_save", ["Auto Save", "Otomatik Kaydet"]),
    ("file_changed_on_disk", ["This file was modified on disk.", "Bu dosya diskte başka bir uygulama tarafından değiştirildi."]),
    ("reload_from_disk", ["Reload", "Diskten Yükle"]),
    ("keep_local", ["Keep Mine", "Benimkini Koru"]),
    ("reloaded_from_disk", ["Reloaded from disk", "Diskten yenilendi"]),
    ("git_diff", ["Git Diff", "Git Diff"]),
    ("split_right", ["Open to the Right", "Yan Yana Aç"]),
    ("close_split", ["Close Split", "Bölmeyi Kapat"]),
    ("zez_json_pretty", ["zez: Format JSON", "zez: JSON Formatla"]),
    ("zez_b64_decode", ["zez: Base64 Decode", "zez: Base64 Çöz"]),
    ("zez_b64_encode", ["zez: Base64 Encode", "zez: Base64 Kodla"]),
    ("zez_jwt_decode", ["zez: Decode JWT", "zez: JWT Çöz"]),
    ("zez_sha256", ["zez: SHA-256 Hash", "zez: SHA-256 Hash"]),
    ("tool_result", ["Tool Result", "Araç Sonucu"]),
    ("select_text_first", ["Select text in the editor first.", "Önce editörde bir metin seçin."]),
    ("ask_project", ["Ask Project", "Projeme Sor"]),
    ("ask_project_placeholder", ["Ask where a function, error, or concept lives in this repo...", "Bu projede bir fonksiyon, hata veya mantık hakkında soru yazın..."]),
    ("reindex_project", ["Reindex", "Yeniden İndeksle"]),
    ("no_rag_matches", ["No matching code chunks found. Try indexing or another query.", "Eşleşen kod parçası bulunamadı. Yeniden indekslemeyi veya farklı bir sorguyu deneyin."]),
    ("goto_definition_f12", ["Go to Definition (F12)", "Tanıma Git (F12)"]),
    ("lsp_hover", ["LSP Hover Info", "LSP Hover Bilgi"]),
    ("lsp_status", ["LSP Server Status", "LSP Sunucu Durumu"]),
    ("source_control", ["Source Control", "Kaynak Kontrolü"]),
    ("staged_changes", ["Staged Changes", "Aşamalı Değişiklikler"]),
    ("changes", ["Changes", "Değişiklikler"]),
    ("commit_message_ph", ["Commit message...", "Commit mesajı..."]),
    ("commit", ["Commit", "Commit"]),
    ("sync", ["Sync", "Eşitle"]),
    ("sync_changes", ["Sync Changes", "Değişiklikleri Eşitle"]),
    ("publish_branch", ["Publish Branch", "Dalı Yayınla"]),
    ("pull", ["Pull", "Çek"]),
    ("push", ["Push", "Gönder"]),
    ("stage_all", ["Stage All", "Tümünü Ekle"]),
    ("unstage_all", ["Unstage All", "Tümünü Çıkar"]),
    ("discard_changes", ["Discard Changes", "Değişiklikleri Geri Al"]),
    ("discard_confirm_tracked", ["will be reverted to HEAD. Local edits will be lost.", "HEAD sürümüne geri döndürülecek. Yerel değişiklikler kaybolacak."]),
    ("discard_confirm_untracked", ["is untracked and will be permanently deleted.", "izlenmeyen bir dosya olduğu için kalıcı olarak silinecek."]),
    ("git_discard", ["Discard", "Geri Al"]),
    ("no_git_repo", ["No Git repository detected in this folder.", "Bu klasörde bir Git deposu algılanmadı."]),
    ("no_git_changes", ["Working tree is clean.", "Çalışma ağacı temiz."]),
    ("working_tree", ["Working Tree", "Çalışma Ağacı"]),
    ("staged_badge", ["Staged", "Aşamalı"]),
    ("stage", ["Stage", "Ekle"]),
    ("unstage", ["Unstage", "Çıkar"]),
    ("no_diff_lines", ["No line differences found.", "Satır farkı bulunamadı."]),
    ("recent_commits", ["Commits", "Son Commitler"]),
    ("side_by_side_diff", ["Side by Side", "Yan Yana"]),
    ("inline_diff", ["Inline", "Birleşik"]),
    ("git_refresh_tip", ["Refresh Git status and commits", "Git durumunu ve commit geçmişini yenile"]),
    ("git_tip_busy", ["A Git operation is currently running...", "Bir Git işlemi sürüyor..."]),
    ("git_tip_detached", ["Unavailable in detached HEAD state.", "Ayrılmış HEAD modunda kullanılamaz."]),
    ("git_tip_no_remote", ["No remote repository configured.", "Uzak depo (remote) yapılandırılmamış."]),
    ("git_tip_no_upstream", ["No upstream tracking branch configured.", "Takip edilen uzak dal (upstream) ayarlanmamış."]),
    ("git_tip_no_commits", ["No commits on this branch yet.", "Bu dalda henüz commit yok."]),
    ("git_tip_dirty_tracked", ["Commit or discard tracked changes before pulling/syncing.", "Çekmek veya eşitlemek için önce izlenen değişiklikleri commit veya geri alın."]),
    ("git_tip_sync_publish", ["Sync: Publish branch to remote (git push -u)", "Eşitle: Yeni dalı uzak depoda yayınla (git push -u)"]),
    ("git_tip_sync_both", ["Sync: Pull remote changes (rebase) and push local commits", "Eşitle: Uzak daldan çek (rebase) ve yerel commit'leri gönder"]),
    ("git_tip_sync_ahead", ["Sync: Pull with rebase and push local commits", "Eşitle: Uzak daldan çek ve yerel commit'leri gönder (pull + push)"]),
    ("git_tip_sync_behind", ["Sync: Pull incoming remote commits (git pull --rebase)", "Eşitle: Uzak daldaki yeni commit'leri çek (pull --rebase)"]),
    ("git_tip_sync_check", ["Sync: Check remote updates (git pull --rebase)", "Eşitle: Uzak dal ile güncelleme kontrolü yap (pull --rebase)"]),
    ("git_tip_pull", ["Pull: Fetch and integrate remote commits (git pull)", "Çek: Uzak daldaki değişiklikleri al (git pull)"]),
    ("git_tip_pull_behind", ["Pull: Download incoming remote commits (git pull)", "Çek: Uzak daldaki yeni commit'leri indir (git pull)"]),
    ("git_tip_push", ["Push: Upload local commits to remote (git push)", "Gönder: Yerel commit'leri uzak depoya gönder (git push)"]),
    ("git_tip_push_publish", ["Push: Publish branch and set upstream (git push -u)", "Gönder: Dalı uzak depoda yayınla ve upstream ayarla (git push -u)"]),
    ("git_tip_push_behind", ["Remote branch is ahead; Pull or Sync first.", "Uzak dal ileride; önce Çek (Pull) veya Eşitle (Sync) yapın."]),
    ("git_tip_push_clean", ["No local commits to push.", "Gönderilecek yerel commit yok."]),
    ("git_tip_commit", ["Commit staged changes (Enter)", "Aşamalandırılmış değişiklikleri commit et (Enter)"]),
    ("git_tip_commit_smart", ["No staged changes: stage all and commit (VS Code Smart Commit)", "Aşamalı dosya yok: tüm değişiklikleri otomatik ekleyip commit et (Smart Commit)"]),
    ("git_tip_commit_no_changes", ["No changes to commit.", "Commit edilecek değişiklik yok."]),
    ("git_tip_commit_no_staged", ["Stage at least one file (+) before committing.", "Commit için önce en az bir dosyayı aşamalandırın (+)."]),
    ("git_tip_commit_no_msg", ["Enter a commit message first.", "Önce bir commit mesajı girin."]),
    ("git_tip_stage_all", ["Stage all changes (git add -A)", "Tüm değişiklikleri aşamalandır (git add -A)"]),
    ("git_tip_unstage_all", ["Unstage all staged changes", "Tüm aşamalı değişiklikleri çıkar"]),
    ("git_tip_stage_file", ["Stage file (git add)", "Dosyayı aşamalandır (git add)"]),
    ("git_tip_unstage_file", ["Unstage file", "Dosyayı aşamadan çıkar"]),
    ("git_tip_discard_file", ["Discard local changes (revert or delete untracked)", "Yerel değişiklikleri geri al (HEAD'e dön / izlenmeyeni sil)"]),
    ("diff_tip_toggle_inline", ["Switch to unified inline diff view", "Tek sütun birleşik diff görünümüne geç"]),
    ("diff_tip_toggle_sbs", ["Switch to side-by-side diff view", "Yan yana iki sütun diff görünümüne geç"]),
    ("diff_tip_open_file", ["Open this file in the code editor", "Bu dosyayı kod editöründe aç"]),
    ("diff_tip_close", ["Close diff view", "Diff görünümünü kapat"]),
    ("ed_tip_refresh_tree", ["Refresh file tree", "Dosya ağacını yenile"]),
    ("ed_tip_save", ["Save active file (Ctrl+S)", "Aktif dosyayı kaydet (Ctrl+S)"]),
    ("ed_tip_save_all", ["Save all modified files (Ctrl+Shift+S)", "Değiştirilen tüm dosyaları kaydet (Ctrl+Shift+S)"]),
    ("ed_tip_ask_project", ["Ask questions about the codebase (local RAG)", "Proje kod tabanı hakkında soru sor (yerel RAG)"]),
    ("ed_tip_global_search", ["Search and replace across all project files (Ctrl+Shift+F)", "Tüm proje dosyalarında ara ve değiştir (Ctrl+Shift+F)"]),
    ("ed_tip_quick_open", ["Quick open file by name (Ctrl+P)", "Dosya adıyla hızlı aç (Ctrl+P)"]),
    ("ed_tip_launch_picker", ["Select run/build/test configuration", "Çalıştırma/derleme/test yapılandırmasını seç"]),
    ("ed_tip_launch_run", ["Run the selected configuration", "Seçili yapılandırmayı çalıştır"]),
    ("ed_tip_toggle_terminal", ["Show or hide integrated terminal (Ctrl+`)", "Entegre terminali aç veya kapat (Ctrl+`)"]),
    ("ed_tip_toggle_hidden", ["Show or hide dotfiles and hidden entries", "Gizli dosya ve klasörleri göster/gizle"]),
    ("ed_tip_toggle_ignore", ["Filter noisy folders (target, node_modules, etc.)", "Gereksiz klasörleri filtrele (target, node_modules vb.)"]),
    ("ed_tip_select_folder", ["Open a project folder in the editor", "Editörde bir proje klasörü aç"]),
    ("search_panel_title", ["SEARCH", "ARAMA"]),
    ("search_sidebar_hint", ["Type to search across project files.", "Proje dosyalarında canlı aramak için yazmaya başlayın."]),
    ("search_refresh_tip", ["Refresh search results", "Arama sonuçlarını yenile"]),
    ("search_clear_tip", ["Clear search input and results", "Arama metnini ve sonuçları temizle"]),
    ("search_replace_all_tip", ["Replace all matches across project files", "Proje dosyalarındaki tüm eşleşmeleri değiştir"]),
    ("search_whole_word", ["Match Whole Word", "Tam Sözcük Eşleştir"]),
    ("search_use_regex", ["Use Regular Expression", "Düzenli İfade (Regex) Kullan"]),
    ("search_preserve_case", ["Preserve Case", "Büyük/Küçük Harfi Koru"]),
    ("search_toggle_replace_tip", ["Toggle Replace input", "Değiştirme kutusunu aç/kapat"]),
    ("github_actions", ["GITHUB ACTIONS", "GITHUB ACTIONS"]),
    ("gh_workflows", ["Workflows", "İş Akışları"]),
    ("gh_recent_runs", ["Recent Runs", "Son Çalıştırmalar"]),
    ("gh_no_workflows", ["No workflow files found under .github/workflows/.", ".github/workflows/ altında iş akışı dosyası bulunamadı."]),
    ("gh_no_runs", ["No recent workflow runs found.", "Son çalıştırma kaydı bulunamadı."]),
    ("gh_loading_runs", ["Loading workflow runs...", "Çalıştırmalar yükleniyor..."]),
    ("gh_tip_refresh", ["Reload local workflows and recent GitHub runs", "Yerel iş akışlarını ve son GitHub çalıştırmalarını yenile"]),
    ("gh_tip_run_workflow", ["Trigger workflow manually (workflow_dispatch)", "İş akışını manuel tetikle (workflow_dispatch)"]),
    ("gh_tip_no_dispatch", ["This workflow does not define workflow_dispatch.", "Bu iş akışında workflow_dispatch tanımlı değil."]),
    ("gh_tip_busy", ["A GitHub Actions request is currently running...", "Bir GitHub Actions isteği sürüyor..."]),
    ("gh_tip_view_log", ["View run logs (failed steps first)", "Çalıştırma loglarını görüntüle"]),
    ("gh_tip_rerun", ["Re-run this workflow run (gh run rerun)", "Bu çalıştırmayı yeniden başlat (gh run rerun)"]),
    ("gh_tip_open_browser", ["Open run in GitHub web browser", "Çalıştırmayı tarayıcıda aç"]),
    ("gh_trigger_title", ["Run Workflow", "İş Akışını Tetikle"]),
    ("gh_branch_label", ["Branch / Ref", "Dal (Branch / Ref)"]),
    ("gh_inputs_label", ["Workflow Inputs", "İş Akışı Girdileri"]),
    ("gh_log_filter_all", ["All", "Tümü"]),
    ("gh_log_filter_errors", ["Errors", "Hatalar"]),
    ("gh_log_open_github", ["GitHub", "GitHub"]),
    ("gh_current_branch", ["Current Branch", "Mevcut Dal"]),
    ("gh_settings", ["Settings", "Ayarlar"]),
    ("gh_environments", ["Environments", "Ortamlar"]),
    ("gh_secrets", ["Secrets", "Gizli Anahtarlar"]),
    ("gh_variables", ["Variables", "Değişkenler"]),
    ("gh_no_branch_runs", ["No runs found for this branch.", "Bu dal için çalıştırma bulunamadı."]),
    ("gh_no_wf_runs", ["No runs for this workflow yet.", "Bu iş akışı için henüz çalıştırma yok."]),
    ("gh_no_jobs", ["No job details available.", "İş detayı bulunamadı."]),
    ("gh_loading_jobs", ["Loading jobs and steps...", "İşler ve adımlar yükleniyor..."]),
    ("gh_loading_settings", ["Loading...", "Yükleniyor..."]),
    ("gh_no_environments", ["No environments configured.", "Tanımlı ortam yok."]),
    ("gh_no_secrets", ["No repository secrets.", "Depoda gizli anahtar yok."]),
    ("gh_no_variables", ["No repository variables.", "Depoda değişken yok."]),
    ("gh_tip_cancel_run", ["Cancel this workflow run (gh run cancel)", "Bu çalıştırmayı iptal et (gh run cancel)"]),
    ("gh_tip_rerun_job", ["Re-run this job only", "Yalnızca bu işi yeniden çalıştır"]),
    ("gh_tip_open_yaml", ["Open workflow YAML file", "İş akışı YAML dosyasını aç"]),
    ("gh_tip_step_log", ["View log for this step", "Bu adımın logunu görüntüle"]),
    ("gh_tip_job_log", ["View log for this job", "Bu işin logunu görüntüle"]),
    ("gh_tip_add_env", ["Add environment", "Ortam ekle"]),
    ("gh_tip_add_secret", ["Add repository secret", "Gizli anahtar ekle"]),
    ("gh_tip_add_variable", ["Add repository variable", "Değişken ekle"]),
    ("gh_tip_edit_setting", ["Update value", "Değeri güncelle"]),
    ("gh_tip_delete_setting", ["Delete", "Sil"]),
    ("gh_tip_clear_filter", ["Show all run logs", "Tüm çalıştırma logunu göster"]),
    ("gh_tip_show_all_branches", ["Showing all branches (click to filter current branch)", "Tüm dallar gösteriliyor (mevcut dalı filtrelemek için tıklayın)"]),
    ("gh_setting_name", ["Name", "Ad"]),
    ("gh_setting_value", ["Value", "Değer"]),
    ("gh_setting_secret_note", ["Secret values are sent over stdin and never stored on disk.", "Gizli değerler stdin üzerinden gönderilir ve asla diske kaydedilmez."]),
    ("gh_setting_delete_confirm", ["Are you sure you want to delete", "Silmek istediğinize emin misiniz:"]),
    ("gh_env_title", ["Environment", "Ortam"]),
    ("gh_secret_title", ["Secret", "Gizli Anahtar"]),
    ("gh_variable_title", ["Variable", "Değişken"]),
    ("gh_save", ["Save", "Kaydet"]),
    ("gh_delete", ["Delete", "Sil"]),
    ("gh_tip_open_env", ["Open environment in GitHub", "Ortamı GitHub'da aç"]),
    ("preview_open", ["Preview", "Önizle"]),
    ("preview_edit", ["Edit", "Düzenle"]),
    ("preview_split", ["Side by Side", "Yan Yana"]),
    ("preview_open_browser", ["Open in Browser", "Tarayıcıda Aç"]),
    ("preview_open_external", ["Open Externally", "Dışarıda Aç"]),
    (
        "preview_html_note",
        [
            "Embedded HTML preview shows formatted structure; use 'Open in Browser' for full CSS/JS.",
            "Gömülü HTML önizlemesi temel biçimlendirmeyi gösterir; tam CSS/JS için 'Tarayıcıda Aç' kullanın.",
        ],
    ),
    ("preview_fit", ["Fit", "Sığdır"]),
    ("preview_zoom_in", ["Zoom In", "Yakınlaştır"]),
    ("preview_zoom_out", ["Zoom Out", "Uzaklaştır"]),
    ("preview_zoom_reset", ["Reset Zoom (100%)", "Yakınlaştırmayı Sıfırla (%100)"]),
    ("preview_prev_page", ["Previous Page", "Önceki Sayfa"]),
    ("preview_next_page", ["Next Page", "Sonraki Sayfa"]),
    ("preview_page", ["Page", "Sayfa"]),
    ("preview_page_view", ["Page View", "Sayfa"]),
    ("preview_text_view", ["Text", "Metin"]),
    ("preview_image", ["Image", "Görsel"]),
    ("preview_loading", ["Loading preview…", "Önizleme yükleniyor…"]),
    (
        "preview_pdf_password",
        [
            "This PDF is password-protected and cannot be rendered inline.",
            "Bu PDF şifre korumalı olduğu için doğrudan görüntülenemiyor.",
        ],
    ),
    ("preview_pdf_empty", ["This PDF has no pages.", "Bu PDF dosyasında sayfa bulunamadı."]),
    (
        "preview_pdf_no_text",
        [
            "No selectable text layer found on this page (it may be scanned).",
            "Bu sayfada seçilebilir metin katmanı bulunamadı (taranmış belge olabilir).",
        ],
    ),
    (
        "preview_pdf_render_error",
        [
            "Could not render PDF page inline",
            "PDF sayfası doğrudan görüntülenemedi",
        ],
    ),
];

static ENTRY_MAP: OnceLock<HashMap<&'static str, &'static [&'static str; LANG_COUNT]>> =
    OnceLock::new();

fn entry_map() -> &'static HashMap<&'static str, &'static [&'static str; LANG_COUNT]> {
    ENTRY_MAP.get_or_init(|| {
        let mut m = HashMap::with_capacity(ENTRIES.len());
        for (k, vals) in ENTRIES {
            m.insert(*k, vals);
        }
        m
    })
}

/// Verilen `snake_case` `key` ve `lang_idx` için karşılık gelen etiketi O(1) sürede döndürür.
pub fn lookup_by_index(key: &str, lang_idx: usize) -> Option<&'static str> {
    let safe_idx = if lang_idx < LANG_COUNT { lang_idx } else { 0 };
    entry_map().get(key).map(|vals| vals[safe_idx])
}

/// Verilen `snake_case` `key` ve `lang` için karşılık gelen etiketi O(1) sürede döndürür.
#[allow(dead_code)]
pub fn lookup(key: &str, lang: Lang) -> Option<&'static str> {
    lookup_by_index(key, lang_index(lang))
}

/// Verilen `snake_case` `key` ve `lang` için etiketi döndürür; anahtar yoksa `key`'i olduğu gibi verir.
pub fn translate<'a>(key: &'a str, lang: Lang) -> &'a str {
    lookup(key, lang).unwrap_or(key)
}

/// Aktif global dil indeksini kullanarak `key` için etiketi döndürür (`lang` parametresi gerekmez).
pub fn tr(key: &str) -> &str {
    lookup_by_index(key, active_lang_index()).unwrap_or(key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use std::fs;
    use std::path::Path;

    fn find_matching_paren(text: &str, open_idx: usize) -> Option<usize> {
        let bytes = text.as_bytes();
        let mut depth = 0usize;
        let mut i = open_idx;
        let mut in_str = false;
        while i < bytes.len() {
            let b = bytes[i];
            if in_str {
                if b == b'\\' {
                    i += 2;
                    continue;
                }
                if b == b'"' {
                    in_str = false;
                }
            } else {
                match b {
                    b'"' => in_str = true,
                    b'(' => depth += 1,
                    b')' => {
                        depth -= 1;
                        if depth == 0 {
                            return Some(i);
                        }
                    }
                    _ => {}
                }
            }
            i += 1;
        }
        None
    }

    fn split_top_level_args(args: &str) -> Vec<&str> {
        let bytes = args.as_bytes();
        let mut parts = Vec::new();
        let mut start = 0usize;
        let mut depth = 0usize;
        let mut in_str = false;
        let mut i = 0usize;
        while i < bytes.len() {
            let b = bytes[i];
            if in_str {
                if b == b'\\' {
                    i += 2;
                    continue;
                }
                if b == b'"' {
                    in_str = false;
                }
            } else {
                match b {
                    b'"' => in_str = true,
                    b'(' | b'[' | b'{' => depth += 1,
                    b')' | b']' | b'}' => depth = depth.saturating_sub(1),
                    b',' if depth == 0 => {
                        parts.push(&args[start..i]);
                        start = i + 1;
                    }
                    _ => {}
                }
            }
            i += 1;
        }
        parts.push(&args[start..]);
        parts
    }

    fn collect_quoted_literals(expr: &str) -> Vec<String> {
        let mut out = Vec::new();
        let bytes = expr.as_bytes();
        let mut i = 0usize;
        while i < bytes.len() {
            if bytes[i] == b'"' {
                let start = i + 1;
                i = start;
                while i < bytes.len() {
                    if bytes[i] == b'\\' {
                        i += 2;
                        continue;
                    }
                    if bytes[i] == b'"' {
                        if let Ok(s) = std::str::from_utf8(&bytes[start..i]) {
                            out.push(s.to_string());
                        }
                        i += 1;
                        break;
                    }
                    i += 1;
                }
            } else {
                i += 1;
            }
        }
        out
    }

    #[test]
    fn keys_are_snake_case_unique_and_non_empty() {
        let mut seen = HashSet::with_capacity(ENTRIES.len());
        for (k, vals) in ENTRIES {
            assert!(!k.is_empty(), "Boş anahtar bulundu");
            assert!(
                k.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'),
                "Anahtar yalnızca küçük harf, rakam ve '_' içerebilir: {k:?}"
            );
            assert!(
                !k.starts_with('_') && !k.ends_with('_'),
                "Anahtar '_' ile başlayıp bitemez: {k:?}"
            );
            assert!(seen.insert(*k), "Yinelenen anahtar bulundu: {k:?}");
            for (idx, v) in vals.iter().enumerate() {
                assert!(
                    !v.trim().is_empty(),
                    "Boş değer bulundu: anahtar = {k:?}, dil indeksi = {idx}"
                );
            }
        }
    }

    #[test]
    fn all_referenced_keys_exist_in_entries() {
        let src_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let calls: &[(&str, usize)] = &[
            (".tr_ui(", 0),
            (".form_field(", 0),
            (".textarea_with_file(", 1),
            (".path_field(", 1),
            ("locales::tr(", 0),
            (".rm_flag_switch(", 1),
            ("set_in(", 1),
            ("set_ta(", 1),
        ];
        let mut missing = Vec::new();
        let map = entry_map();

        for entry in fs::read_dir(&src_dir).expect("src dizini okunamadı") {
            let path = entry.expect("dosya girdisi okunamadı").path();
            if path.extension().and_then(|e| e.to_str()) != Some("rs") {
                continue;
            }
            let file_name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default();
            if file_name == "locales.rs" || file_name == "i18n.rs" {
                continue;
            }
            let content = fs::read_to_string(&path).expect("dosya okunamadı");
            for &(pattern, arg_idx) in calls {
                let mut offset = 0usize;
                while let Some(rel) = content[offset..].find(pattern) {
                    let open_idx = offset + rel + pattern.len() - 1;
                    offset = open_idx + 1;
                    let Some(close_idx) = find_matching_paren(&content, open_idx) else {
                        continue;
                    };
                    let args = split_top_level_args(&content[open_idx + 1..close_idx]);
                    let Some(target_arg) = args.get(arg_idx) else {
                        continue;
                    };
                    let trimmed = target_arg.trim();
                    if trimmed.starts_with("self.t(")
                        || trimmed.starts_with("self.lang.pick(")
                        || trimmed.starts_with("lang.pick(")
                    {
                        continue;
                    }
                    for key in collect_quoted_literals(target_arg) {
                        if !map.contains_key(key.as_str()) {
                            missing.push(format!("{file_name}: {pattern} -> {key:?}"));
                        }
                    }
                }
            }
        }

        assert!(
            missing.is_empty(),
            "locales.rs ENTRIES tablosunda bulunmayan anahtarlar:\n{}",
            missing.join("\n")
        );
    }

    #[test]
    fn lookup_and_global_active_lang_work() {
        assert_eq!(lookup("send_request", Lang::En), Some("Send Request"));
        assert_eq!(lookup("send_request", Lang::Tr), Some("İstek Gönder"));
        assert_eq!(translate("save_preset", Lang::En), "Save Preset");
        assert_eq!(translate("save_preset", Lang::Tr), "Ön Ayar Kaydet");
        assert_eq!(translate("missing_key", Lang::En), "missing_key");

        let prev = active_lang_index();
        set_active_lang(Lang::En);
        assert_eq!(tr("send_request"), "Send Request");
        set_active_lang(Lang::Tr);
        assert_eq!(tr("send_request"), "İstek Gönder");
        ACTIVE_LANG_INDEX.store(prev, Ordering::Relaxed);
    }
}
