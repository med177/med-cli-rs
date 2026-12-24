use gpui_kit::SharedString;

/// GUI dili: Türkçe (`Tr`) veya İngilizce (`En`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    Tr,
    En,
}

impl Lang {
    pub fn from_code(code: &str) -> Self {
        if code.trim().eq_ignore_ascii_case("en") {
            Lang::En
        } else {
            Lang::Tr
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Lang::Tr => "tr",
            Lang::En => "en",
        }
    }

    pub fn pick(self, tr: &'static str, en: &'static str) -> &'static str {
        match self {
            Lang::Tr => tr,
            Lang::En => en,
        }
    }

    pub fn badge(self) -> &'static str {
        match self {
            Lang::Tr => "TUR",
            Lang::En => "ENG",
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            Lang::Tr => Lang::En,
            Lang::En => Lang::Tr,
        }
    }
}

/// Türkçe UI metnini aktif dile göre döndürür (`En` seçiliyse sözlükte varsa İngilizcesini verir).
pub fn ui_text(lang: Lang, tr: impl Into<SharedString>) -> SharedString {
    let raw: SharedString = tr.into();
    if lang == Lang::Tr {
        return raw;
    }
    if let Some(en) = lookup_en(raw.as_ref()) {
        return SharedString::from(en);
    }
    raw
}

/// Tüm form etiketleri, butonlar ve kısa durum mesajları için TR → EN eşleme tablosu.
pub fn lookup_en(tr: &str) -> Option<&'static str> {
    let en = match tr {
        // Ortak eylemler ve alanlar
        "Seç..." => "Browse...",
        "Dosyadan Yükle..." => "Load from File...",
        "Çalıştır" => "Run",
        "Gönder" => "Send",
        "İstek Gönder" => "Send Request",
        "Gönderiliyor..." => "Sending...",
        "Kopyala" => "Copy",
        "Temizle" => "Clear",
        "Kapat" => "Close",
        "Kapat (Esc)" => "Close (Esc)",
        "Kaydet" => "Save",
        "Logu Dosyaya Kaydet" => "Save Log to File",
        "Komutu Kopyala" => "Copy Command",
        "Dosyayı Aç" => "Open File",
        "Klasörde Göster" => "Reveal in Folder",
        "Ham Metin" => "Raw Text",
        "Markdown" => "Markdown",
        "Koyu Tema" => "Dark Theme",
        "Açık Tema" => "Light Theme",
        "Yan Yana" => "Side by Side",
        "Alt Alta" => "Stacked",
        "★ Favoride" => "★ Favorited",
        "☆ Favorile" => "☆ Favorite",
        "Araç filtrele..." => "Filter tools...",
        "Araç adı veya açıklama yazın..." => "Type a tool name or description...",
        "Komut Paleti (Ctrl+K)" => "Command Palette (Ctrl+K)",
        "Kenar çubuğunu aç/kapat" => "Toggle sidebar",
        "Henüz geçmiş kaydı yok." => "No history entries yet.",
        "Panoya kopyalandı" => "Copied to clipboard",
        "CLI komutu kopyalandı" => "CLI command copied",
        "Kaydedilecek dosya adı girin" => "Enter a file name to save",
        "62 Araçlı Masaüstü Kutusu" => "62-Tool Desktop Kit",
        "zez — 62 Araçlı Masaüstü Kutusu" => "zez — 62-Tool Desktop Kit",

        // Ana menü grupları
        "Favoriler" => "Favorites",
        "Ağ & Güvenlik" => "Network & Security",
        "Dosya & Sistem" => "Files & System",
        "Geliştirici Araçları" => "Developer Tools",
        "Vektör DB (RAG)" => "Vector DB (RAG)",

        // Ortak durumlar
        "Tamamlandı" => "Completed",
        "Hazır" => "Ready",
        "Hata" => "Error",
        "Başarılı" => "Success",
        "Bulundu" => "Found",
        "Sorgulanıyor..." => "Querying...",
        "Kontrol ediliyor..." => "Checking...",
        "Bağlanıyor..." => "Connecting...",
        "Taranıyor..." => "Scanning...",
        "Oluşturuldu" => "Created",
        "Üretildi" => "Generated",
        "Dönüştürüldü" => "Converted",
        "Formatlandı" => "Formatted",
        "Küçültüldü" => "Minified",
        "Doğrulandı" => "Validated",
        "Çözümlendi" => "Decoded",
        "Kodlandı" => "Encoded",
        "Çözüldü" => "Decoded",
        "Kaydedildi" => "Saved",
        "Kopyalandı" => "Copied",
        "Silindi" => "Deleted",
        "Yazıldı" => "Written",
        "Okundu" => "Read",
        "Aranıyor..." => "Searching...",
        "İndiriliyor..." => "Downloading...",
        "Kopyalanıyor..." => "Copying...",
        "Hesaplanıyor..." => "Calculating...",
        "Karşılaştırıldı" => "Compared",
        "Ayrıştırıldı" => "Parsed",
        "Biçimlendirildi" => "Formatted",
        "Başlat" => "Start",
        "Durdur" => "Stop",
        "Uygula" => "Apply",
        "Önizle" => "Preview",
        "Önizleme" => "Preview",
        "Sorgula" => "Query",
        "Kontrol Et" => "Check",
        "Doğrula" => "Validate",
        "Çözümle" => "Decode",
        "Hesapla" => "Calculate",
        "Karşılaştır" => "Compare",
        "Listele" => "List",
        "Ara" => "Search",
        "İndir" => "Download",
        "Adet" => "Count",
        "Limit" => "Limit",
        "Boyut" => "Size",
        "Port" => "Port",
        "Uzunluk" => "Length",
        "Formatla (Pretty)" => "Format (Pretty)",
        "Küçült (Minify)" => "Minify",
        "Encode" => "Encode",
        "Decode" => "Decode",
        "Şimdi" => "Now",
        "Dönüştür" => "Convert",

        // Ağ & Güvenlik formları
        "Metot" => "Method",
        "Hedef URL" => "Target URL",
        "Özel Başlıklar (Headers)" => "Custom Headers",
        "İstek Gövdesi (Body)" => "Request Body",
        "Hedef Host / IP" => "Target Host / IP",
        "Paket Sayısı" => "Packet Count",
        "Ping Gönder" => "Send Ping",
        "Ping gönderiliyor..." => "Sending ping...",
        "Port / Aralıklar (ör. 80,443,8000-8010)" => "Ports / Ranges (e.g. 80,443,8000-8010)",
        "Zaman Aşımı (ms)" => "Timeout (ms)",
        "Portları Kontrol Et" => "Check Ports",
        "İndirme URL" => "Download URL",
        "Kaydedilecek Dosya / Klasör" => "Destination File / Folder",
        "Dosyayı İndir" => "Download File",
        "Alan Adı (Domain)" => "Domain Name",
        "Kayıt Türü" => "Record Type",
        "DNS Sunucusu (opsiyonel)" => "DNS Server (optional)",
        "DNS Sorgula" => "Query DNS",
        "Alan Adı / Host" => "Domain / Host",
        "Sertifika Kontrol Et" => "Check Certificate",
        "Maksimum Yönlendirme" => "Max Redirects",
        "Başlıkları İncele" => "Inspect Headers",
        "Genel IP bilgisini de sorgula (dış ağ)" => "Also fetch public IP (external request)",
        "IP Bilgilerini Getir" => "Fetch IP Info",
        "IPv4 CIDR Bloğu (ör. 192.168.1.0/24)" => "IPv4 CIDR Block (e.g. 192.168.1.0/24)",
        "Alt Ağ Hesapla" => "Calculate Subnet",
        "Alan Adı veya IP" => "Domain or IP",
        "WHOIS Sunucusu (opsiyonel)" => "WHOIS Server (optional)",
        "WHOIS Sorgula" => "Query WHOIS",
        "Paylaşılacak Dizin" => "Directory to Serve",
        "Bağlanma Adresi (Bind)" => "Bind Address",
        "Sunucuyu Başlat" => "Start Server",
        "Sunucuyu Durdur" => "Stop Server",
        "Toplam İstek" => "Total Requests",
        "Eşzamanlılık" => "Concurrency",
        "Benchmark Başlat" => "Start Benchmark",
        "Test çalışıyor..." => "Benchmark running...",
        "HTTP Durum Kodu veya TCP Port (ör. 404, 429, 5432)" => {
            "HTTP Status Code or TCP Port (e.g. 404, 429, 5432)"
        }
        "MAC Adresi (biçimlendirmek için)" => "MAC Address (to format)",
        "Rastgele MAC Üret" => "Generate Random MAC",
        "URL Listesi (her satıra bir URL)" => "URL List (one per line)",
        "Toplu Kontrol Başlat" => "Start Batch Probe",
        "WebSocket URL (ws:// / wss://)" => "WebSocket URL (ws:// / wss://)",
        "Gönderilecek Mesaj" => "Message to Send",
        "Bağlan & Gönder" => "Connect & Send",
        "Mesaj / Şifre" => "Message / Password",
        "Secret / Salt" => "Secret / Salt",
        "PBKDF2 İterasyon" => "PBKDF2 Iterations",
        "PBKDF2 Türet" => "Derive PBKDF2",
        "Şifre Gücü Ölç" => "Measure Password Strength",
        "Entropi" => "Entropy",

        // Dosya & Sistem formları
        "Kaynak Dosya / Dizin" => "Source File / Directory",
        "Hedef Yol" => "Destination Path",
        "Dizinleri özyinelemeli kopyala (--recursive)" => {
            "Copy directories recursively (--recursive)"
        }
        "Algoritma" => "Algorithm",
        "Girdi Türü" => "Input Type",
        "Dosya" => "File",
        "Metin" => "Text",
        "Hash Alınacak Dosya" => "File to Hash",
        "Hash Alınacak Metin" => "Text to Hash",
        "Beklenen Hash (opsiyonel doğrulama)" => "Expected Hash (optional verification)",
        "Hash Hesapla" => "Compute Hash",
        "Arama Kök Dizini" => "Search Root Directory",
        "Dosya Adı Filtresi (opsiyonel)" => "File Name Filter (optional)",
        "İçerik Metni (opsiyonel)" => "Content Query (optional)",
        "Maks. Sonuç" => "Max Results",
        "Büyük/küçük harf duyarlı" => "Case sensitive",
        "Taranacak Dizin" => "Directory to Scan",
        "Maks. Öğe" => "Max Items",
        "Boyutları Hesapla" => "Calculate Sizes",
        "Arşiv İşlemi" => "Archive Action",
        "Oluştur" => "Create",
        "Çıkar" => "Extract",
        "Arşiv Kaynağı" => "Archive Source",
        "Arşiv Hedefi" => "Archive Destination",
        "Tekrarları Bul" => "Find Duplicates",
        "Klasör" => "Folder",
        "Ön Ek (prefix)" => "Prefix",
        "Son Ek (suffix)" => "Suffix",
        "Bul (find)" => "Find",
        "Değiştir (replace)" => "Replace",
        "Sıra numarası ekle" => "Add sequence number",
        "Planı Önizle" => "Preview Plan",
        "Yeniden Adlandır (Uygula)" => "Rename (Apply)",
        "İzlenecek Dosya / Klasör" => "File / Folder to Watch",
        "Kontrol Aralığı (ms)" => "Polling Interval (ms)",
        "Maks. Olay" => "Max Events",
        "İzlemeyi Başlat" => "Start Watching",
        "Sistem Bilgisini Getir" => "Fetch System Info",
        ".env Dosyası" => ".env File",
        ".env.example Dosyası (opsiyonel)" => ".env.example File (optional)",
        ".env Kontrol Et" => "Check .env",
        "Hedef Dosya" => "Target File",
        "Tespit Et" => "Detect",
        "LF'e Çevir" => "Convert to LF",
        "CRLF'e Çevir" => "Convert to CRLF",
        "Satırları Say" => "Count Lines",
        "Bölünecek Dosya / İlk Parça (.part001)" => "File to Split / First Part (.part001)",
        "Çıktı Klasörü / Birleşik Dosya" => "Output Folder / Merged File",
        "Parça Boyutu (KB)" => "Chunk Size (KB)",
        "Dosyayı Böl" => "Split File",
        "Parçaları Birleştir" => "Join Parts",
        "Süreç Adı Filtresi (opsiyonel)" => "Process Name Filter (optional)",
        "Süreçleri Listele" => "List Processes",
        "Artıkları Tara (Önizleme)" => "Scan Artifacts (Preview)",
        "Artıkları Temizle (Sil)" => "Clean Artifacts (Delete)",
        "Panoyu Oku" => "Read Clipboard",
        "Panoya Yaz" => "Write to Clipboard",
        "Pano İçeriği" => "Clipboard Content",

        // Geliştirici Araçları formları
        "JSON Girdisi" => "JSON Input",
        "Kodlama Türü" => "Encoding Kind",
        "Girdi Metni" => "Input Text",
        "JWT Token" => "JWT Token",
        "Secret (HS256)" => "Secret (HS256)",
        "Payload JSON veya Doğrulanacak Token" => "Payload JSON or Token to Verify",
        "JWT İmzala" => "Sign JWT",
        "İmzayı Doğrula" => "Verify Signature",
        "Şifre Uzunluğu" => "Password Length",
        "Büyük harf" => "Uppercase",
        "Küçük harf" => "Lowercase",
        "Rakam" => "Digits",
        "Sembol" => "Symbols",
        "UUID Üret" => "Generate UUID",
        "Şifre Üret" => "Generate Password",
        "Zaman Damgası veya Tarih" => "Timestamp or Date",
        "Şu An (UTC)" => "Now (UTC)",
        "Regex Deseni" => "Regex Pattern",
        "Test Metni" => "Test Text",
        "Test Et" => "Test",
        "Sol Metin" => "Left Text",
        "Sağ Metin" => "Right Text",
        "Sol Dosya" => "Left File",
        "Sağ Dosya" => "Right File",
        "Dosya karşılaştırma modu" => "File comparison mode",
        "Farkları Göster" => "Show Diff",
        "Sayı veya Renk Değeri" => "Number or Color Value",
        "Sayı Tabanı Çevir" => "Convert Number Base",
        "Renk Çevir" => "Convert Color",
        "Cron İfadesi (5 alan)" => "Cron Expression (5 fields)",
        "Sonraki Çalışma Sayısı" => "Next Run Count",
        "Açıkla" => "Explain",
        "Kaynak Format" => "Source Format",
        "Hedef Format" => "Target Format",
        "Girdi Verisi" => "Input Data",
        "QR İçeriği (metin / URL)" => "QR Content (text / URL)",
        "SVG Çıktı Yolu (opsiyonel)" => "SVG Output Path (optional)",
        "QR Üret" => "Generate QR",
        "Veri Türü" => "Data Kind",
        "Sahte Veri Üret" => "Generate Mock Data",
        "Yol Sorgusu (ör. users[0].email)" => "Path Query (e.g. users[0].email)",
        "Sorguyu Çalıştır" => "Run Query",
        "SQL Sorgusu" => "SQL Query",
        "Formatla" => "Format",
        "cURL Komutu" => "cURL Command",
        "zez'e Çevir" => "Convert to zez",
        "Kaçış Türü" => "Escape Kind",
        "Escape Et" => "Escape",
        "Unescape Et" => "Unescape",
        "İstatistik" => "Stats",
        "Sırala" => "Sort",
        "Tekilleştir" => "Unique",
        "Markdown Metni" => "Markdown Text",
        "HTML'e Dönüştür" => "Convert to HTML",
        "İzin Değeri (755 veya rwxr-xr-x)" => "Permission Value (755 or rwxr-xr-x)",
        "Sürüm (ör. 1.5.3)" => "Version (e.g. 1.5.3)",
        "Diğer Sürüm / Aralık (ör. ^1.2.0)" => "Other Version / Range (e.g. ^1.2.0)",
        "İncelenecek Dosya" => "File to Inspect",
        "Maks. Byte" => "Max Bytes",
        "HEX Dump Göster" => "Show HEX Dump",
        "Ayrıştırılacak URL" => "URL to Parse",
        "Ayrıştır" => "Parse",
        "Sertifika Dosyası (.pem / .crt / .der)" => "Certificate File (.pem / .crt / .der)",
        "Sertifikayı İncele" => "Inspect Certificate",
        "Değer" => "Value",
        "Kaynak Birim" => "From Unit",
        "Hedef Birim" => "To Unit",
        "Şablonlar (virgülle, ör. rust,node,python)" => {
            "Templates (comma-separated, e.g. rust,node,python)"
        }
        ".gitignore Üret" => "Generate .gitignore",

        // Ek form buton ve etiketleri (tüm formlar)
        "HTTP Metodu" => "HTTP Method",
        "Genel (Public) IP adresini de sorgula (api.ipify.org)" => {
            "Also query public IP (api.ipify.org)"
        }
        "Kaynak Türü" => "Source Type",
        "Başa sıra numarası ekle (001_, 002_...)" => "Prefix sequence number (001_, 002_...)",
        "Önizle (Dry-Run)" => "Preview (Dry-Run)",
        "LF Yap (Unix)" => "Convert to LF (Unix)",
        "CRLF Yap (Windows)" => "Convert to CRLF (Windows)",
        "Böl (Split)" => "Split",
        "Birleştir (Join)" => "Join",
        "Tara (Dry-Run)" => "Scan (Dry-Run)",
        "Artıkları Sil" => "Delete Artifacts",
        "Kodla (Encode)" => "Encode",
        "Çöz (Decode)" => "Decode",
        "JWT Çöz" => "Decode JWT",
        "Büyük harf (A-Z)" => "Uppercase (A-Z)",
        "Küçük harf (a-z)" => "Lowercase (a-z)",
        "Rakam (0-9)" => "Digits (0-9)",
        "Sembol (!@#...)" => "Symbols (!@#...)",
        "UUID v4 Üret" => "Generate UUID v4",
        "Şimdiki Zaman" => "Current Time",
        "Büyük/küçük harf duyarsız" => "Case insensitive",
        "Dosya yolu olarak karşılaştır" => "Compare as file paths",
        "Açıkla & Hesapla" => "Explain & Calculate",
        "Kaynak Biçim" => "Source Format",
        "Hedef Biçim" => "Target Format",
        "QR Kod Üret" => "Generate QR Code",
        "Üret" => "Generate",
        "Tek Satıra İndir" => "Minify (Single Line)",
        "Çevir" => "Convert",
        "Escape" => "Escape",
        "Unescape" => "Unescape",
        "İşlemler" => "Actions",
        "HS256 İmzala" => "Sign HS256",
        "İmza Doğrula" => "Verify Signature",
        "Görüntüle" => "View",
        "URL Ayrıştır" => "Parse URL",
        ".gitignore Oluştur" => "Generate .gitignore",
        _ => return None,
    };
    Some(en)
}
