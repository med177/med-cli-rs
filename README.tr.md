# zez

[English](README.md) | **Türkçe**

**zez**, Rust (Edition 2021) ile geliştirilmiş çok amaçlı bir **CLI araç kutusu** ve aynı çekirdek kütüphaneyi paylaşan **`gpui-kit`** tabanlı **masaüstü GUI** uygulamasıdır.

Günlük yazılım geliştirme, ağ tanılama ve dosya/sistem işlemlerinde en sık kullanılan **80+ CLI aracını** (GUI'de **Qdrant + Yerel SQLite Vektör DB (RAG)**, **İş Akışı Zinciri**, **Sekmeli Çalışma**, **Ön Ayarlar** ve **WASM sandbox eklenti sistemi** ile **87 sayfa**) tek bir hafif ikili dosyada (`zez`) ve modern bir masaüstü arayüzünde (`zez-gui`) bir araya getirir.

> Windows x64 `release` CLI ikili ayarları (`strip = true`, `lto = true`, `opt-level = "z"`).

---

## Öne Çıkan Özellikler

- **Ortak çekirdek mimari:** Tüm iş mantığı `src/lib.rs` ve `src/tools/` altında yer alır; CLI ve GUI birebir aynı araçları çalıştırır.
- **Yerleşik araç seti:** Ağ & güvenlik, dosya & sistem, geliştirici yardımcıları ve **Qdrant Vektör DB / RAG** desteği tek yerde.
- **Hafif ve cross-platform:** Saf Rust ağırlıklı bağımlılıklarla Windows, Linux (`musl`) ve macOS (`aarch64`) hedeflerine uygundur.
- **Modern masaüstü arayüzü (`zez-gui`):**
  - İkonlu ve daraltılabilir sidebar grupları (**Favoriler**, **Ağ & Güvenlik**, **Dosya & Sistem**, **Geliştirici Araçları**, **Vektör DB (RAG)**) ve canlı arama filtresi
  - **Çift dilli arayüz (`TUR` / `ENG`):** Sidebar altından anında değiştirilebilir ve kalıcı olarak saklanır
  - **`Ctrl+K` komut paleti** ile tüm araçlara klavyeden hızlı geçiş (Türkçe ve İngilizce ad/açıklama arar)
  - **Kalıcı ayarlar:** Açık/koyu tema, dil, favori araçlar, son 25 komut geçmişi ve Vektör DB/RAG bağlantı ayarları (API anahtarları diske yazılmaz) yerel JSON dosyasında saklanır
  - **Canlı CLI komut önizlemesi:** Formdaki değerlere göre eşdeğer `zez ...` komutunu gösterip tek tıkla kopyalama
  - **Native dosya / klasör seçici** (`Seç...` ve `Dosyadan Yükle...` butonları)
  - **Markdown desteği** (`TextView::markdown`): RAG sohbet balonlarında ve `Markdown` / `Ham Metin` geçişli çıktı panelinde
  - Çıktıyı panoya kopyalama, dosyaya kaydetme ve arayüzü bloklamadan arka plan Tokio yürütme
- **Shell otomatik tamamlama:** `powershell`, `bash`, `zsh`, `fish` ve `elvish` desteği (`clap_complete`).
- **Global `--json` çıktı modu:** Tüm CLI komutları betikler ve `jq` için `--json` zarfı (uzun akışlarda NDJSON) üretir.
- **Otomatik CI ve sürüm derlemesi:** `.github/workflows/ci.yml` ile `fmt`/`clippy`/`test`, `.github/workflows/release.yml` ile Windows, Linux ve macOS CLI ve GUI artifact üretimi.

---

## Ekran Görüntüleri

### Ana Ekran / Çalışma Alanı Seçici
![zez-gui Ana Ekran](screenshots/tr/home.png)

### Masaüstü GUI — Araç Kutusu & Vektör DB (RAG)
![zez-gui Araç Kutusu ve Vektör DB](screenshots/tr/toolkit.png)

### Kod Editörü — Material Icon Theme & Sözdizimi Renklendirme
![zez-gui Kod Editörü](screenshots/tr/editor.png)

---

## Dahil Olan Araçlar

### Ağ & Güvenlik (17)
| Komut | Açıklama |
| --- | --- |
| `request` | `GET`/`POST`/`PUT`/`DELETE` HTTP isteği, özel başlıklar ve gövde |
| `ping` | ICMP ping gönderme (DNS çözümleme dahil) |
| `port` | Tek port veya aralık (`22,80,443,8000-8005`) TCP port kontrolü |
| `download` | URL'den diske dosya indirme |
| `dns` | `A`, `AAAA`, `CNAME`, `MX`, `TXT`, `NS` DNS sorgulama (RFC 1035 UDP + sistem çözümleyici) |
| `tls` | Uzak sunucunun SSL/TLS sertifika sağlayıcısı, geçerlilik tarihi ve kalan gün sayısı |
| `headers` | HTTP yönlendirme zinciri, yanıt süresi ve güvenlik başlıkları özeti |
| `ip` | Yerel IP, ağ arayüzleri (`sysinfo`) ve isteğe bağlı genel IP (`--public`) |
| `subnet` | IPv4 CIDR alt ağ hesaplayıcı (network, broadcast, maske, host aralığı) |
| `whois` | TCP 43 WHOIS sorgulama (otomatik IANA yönlendirmesi) |
| `serve` | Path traversal korumalı, MIME tespitli yerel statik HTTP dosya sunucusu |
| `bench` | Eşzamanlı HTTP yük/benchmark testi (RPS, min/ort/p95/maks gecikme) |
| `lookup` | Çevrimdışı HTTP durum kodu ve yaygın TCP port sözlüğü |
| `mac` | MAC adresi biçimlendirici (`:`, `-`, Cisco `.`) ve rastgele lokal MAC üretici |
| `probe` | Birden fazla URL için toplu durum kodu ve gecikme kontrolü |
| `ws` | WebSocket (`ws://` / `wss://`) bağlantı, mesaj gönderme ve yanıt istemcisi |
| `crypto` | `HMAC-SHA256`, `PBKDF2-HMAC-SHA256` ve şifre entropi/güç ölçer |

### Dosya & Sistem (16)
| Komut | Açıklama |
| --- | --- |
| `copy` | Dosya veya `--recursive` ile dizin kopyalama |
| `hash` | Dosya/metin için `SHA-256` ve `MD5` özet hesaplama + doğrulama (`--expected`) |
| `search` | Dosya adı ve/veya içerik arama (`.git`, `target`, `node_modules` atlanır) |
| `du` | Dizin/dosya boyutlarını büyükten küçüğe listeleme |
| `archive` | `.zip` ve `.tar.gz` arşiv oluşturma / çıkarma |
| `dedup` | SHA-256 hash'ine göre tekrarlayan dosya bulucu ve kazanılabilir alan raporu |
| `rename` | Ön ek, son ek, bul/değiştir ve numaralandırma ile toplu yeniden adlandırma (varsayılan dry-run) |
| `watch` | Cross-platform polling dosya/dizin değişiklik izleyici |
| `sysinfo` | İşletim sistemi, CPU, RAM ve disk kullanım özeti |
| `env` | `.env` doğrulama ve `.env.example` karşılaştırma (eksik, fazla, boş, tekrarlanan anahtarlar) |
| `eol` | `CRLF` (Windows) ↔ `LF` (Unix/macOS) satır sonu tespiti ve dönüştürme |
| `loc` | Dillere göre dosya, kod, yorum ve boş satır sayacı |
| `split` | Büyük dosyaları parçalara bölme (`split`) ve birleştirme (`join`) |
| `ps` | Çalışan süreçleri listeleme, filtreleme ve RAM kullanımına göre sıralama |
| `clean` | `target`, `node_modules`, `__pycache__`, `dist`, `build`, `.next`, `.cache` tarama/temizleme (varsayılan dry-run) |
| `clip` | Sistem panosundan metin okuma ve yazma (`arboard`) |

### Geliştirici Araçları (26)
| Komut | Açıklama |
| --- | --- |
| `json` | JSON formatlama (pretty-print), minify ve doğrulama |
| `encode` | `Base64`, `Base64URL` ve `URL` encode/decode |
| `jwt` | JWT header/payload çözümleme ve `iat`/`nbf`/`exp` zaman kontrolü (imza doğrulanmaz) |
| `jwt-sign` | Test amaçlı `HS256` JWT imzalama ve sabit zamanlı imza doğrulama |
| `gen` | Kriptografik rastgele UUID v4 ve güvenli şifre üretici |
| `time` | Unix timestamp (sn/ms) ↔ UTC tarih-saat dönüştürücü |
| `regex` | Düzenli ifade testi (eşleşme, satır/konum ve yakalama grupları) |
| `diff` | İki metin veya iki dosya arasında LCS tabanlı satır farkı |
| `convert` | Sayı tabanı (`BIN`/`OCT`/`DEC`/`HEX`) ve renk (`HEX`/`RGB`/`HSL`) dönüştürücü |
| `cron` | 5 alanlı cron ifadesi açıklaması ve sonraki UTC çalışma zamanları |
| `format` | `JSON` ↔ `TOML` ↔ `YAML` ↔ `CSV` veri format dönüştürücü |
| `qr` | Unicode terminal QR kodu üretici (isteğe bağlı SVG dosyasına kayıt) |
| `mock` | Lorem ipsum, sahte kullanıcı JSON, e-posta ve IPv4 üretici |
| `jq` | JSON path sorgulama (`users[0].email`, `items.*.id`, `length`) |
| `sql` | SQL sorgu formatlama ve tek satıra indirme |
| `curl` | `curl` komutunu `zez request` ve HTTP özetine çevirme |
| `escape` | JSON, HTML entity ve Unicode (`\uXXXX`) escape/unescape |
| `text` | İstatistik, sırala, uniq, ters çevir, trim ve `camel`/`snake`/`kebab`/`Pascal` case dönüşümleri |
| `md` | Markdown → HTML dönüştürücü |
| `chmod` | Sayısal (`755`) ↔ sembolik (`rwxr-xr-x`) Unix izin hesaplayıcı |
| `semver` | SemVer sürüm karşılaştırma ve `^`, `~`, `>=`, `<=`, `>`, `<`, `*` aralık kontrolü |
| `hexdump` | Dosyaların byte düzeyinde offset + HEX + ASCII görünümü |
| `url` | URL ayrıştırıcı (`scheme`, `host`, `port`, `path`, `fragment`, `query`) |
| `cert` | Diskteki `.pem`/`.crt`/`.cer`/`.der` X.509 sertifikalarını çevrimdışı inceleme |
| `unit` | Veri boyutu, süre, uzunluk ve sıcaklık birim dönüştürücü |
| `gitignore` | Hazır `.gitignore` şablon birleştirici (`rust`, `node`, `python`, `go`, `csharp`, OS/IDE) |

---

### Vektör DB & RAG (`vector`)
Ek bağımlılık yoktur — mevcut `reqwest` + `serde_json` yığını üzerinde çalışır:

| Alt Komut | Açıklama |
| --- | --- |
| `collections` / `info` / `create` / `delete-collection` | Qdrant koleksiyonlarını REST üzerinden yönetme (varsayılan `http://localhost:6333`, opsiyonel `api-key`) |
| `upsert` / `get` / `scroll` / `delete-points` | Toplu vektör noktası okuma/yazma/silme (UTF-8 BOM toleranslı JSON/JSONL) |
| `chunk` | Çevrimdışı Markdown başlık/paragraf farkındalıklı parçalama ve deterministik UUID üretimi |
| `embed` | OpenAI uyumlu `/v1/embeddings` API ile vektör üretimi (Ollama, LM Studio, vLLM, OpenAI) |
| `ingest` / `ingest-dir` | `--auto-create` ve `--replace-source` ile uçtan uca dosya/klasör indeksleme |
| `sources` / `delete-source` | İndeksli kaynakları parça sayılarıyla listeleme ve payload filtresiyle silme |
| `models` | `/v1/models` üzerinden mevcut modelleri listeleme (GUI dropdown'larını doldurur) |
| `search` | Ham vektör veya `--text` ile opsiyonel JSON filtreli benzerlik araması |
| `ask` | `/v1/chat/completions` üzerinden kaynak atıflı RAG soru-cevap (veya harici AI için `--context-only` prompt üretimi) |

GUI'de **Vektör DB (RAG)** kendi ana sidebar grubu altında 3 sayfaya ayrılır (**RAG Sohbet**, **İndeksle**, **Koleksiyon & Kaynaklar**); Ollama modelleri ve Qdrant koleksiyonları otomatik çekilir, kuruluysa varsayılan olarak `qwen2.5:7b` ve `bge-m3:latest` seçilir.

---

## Gereksinimler ve Kurulum

- **Rust (stable):** CLI ve GUI birlikte derlenecekse güncel kararlı sürüm gerekir (`gpui-kit` güncel Rust gerektirir; şu an **1.100.1** ile doğrulanmıştır):
  ```bash
  rustup update stable
  ```

### CLI'ı Derleme ve Çalıştırma
```bash
# Release (boyut optimizasyonlu) CLI derlemesi
cargo build -p zez --release

# Doğrudan kaynak koddan çalıştırma
cargo run -p zez -- --help
```

### Masaüstü GUI'yi Çalıştırma
```bash
cargo run -p zez-gui
```

### Shell Otomatik Tamamlama (Opsiyonel)
```powershell
# PowerShell
zez completions powershell | Out-String | Invoke-Expression
```
Desteklenen kabuklar: `bash`, `elvish`, `fish`, `powershell`, `zsh`.

---

## Örnek Kullanımlar

```bash
# Ağ & Güvenlik
zez request --method get --url https://httpbin.org/get
zez port 127.0.0.1 --ports 80,443,8000-8002
zez tls example.com --port 443
zez subnet 192.168.1.0/24
zez bench https://httpbin.org/get -n 20 -c 5
zez serve --dir . --port 8080

# Dosya & Sistem
zez hash --file Cargo.toml --algorithm sha256
zez archive create --source src --destination src.zip
zez dedup .
zez rename --dir ./dosyalar --prefix yeni_ --numbered
zez env .env --example .env.example
zez loc .
zez clean . # yalnızca önizleme; silmek için --apply

# Geliştirici Araçları
zez json '{"a":1,"b":2}' --action format
zez jq '{"users":[{"email":"a@b.com"}]}' 'users[0].email'
zez convert color "#3b82f6"
zez cron "*/15 9-17 * * 1-5" --next 5
zez gen uuid --count 3
zez time 1700000000
zez url "https://example.com:8443/api?a=1#top"
zez unit 1 GiB MiB
zez gitignore rust,vscode,windows

# Vektör DB (Qdrant) & RAG (Ollama / OpenAI uyumlu)
zez vector collections
zez vector models
zez vector ingest-dir docs ./notlar --extensions md,txt --auto-create --replace-source
zez vector sources docs
zez vector ask docs "Restart sırası nedir?" --limit 5 --chat-model qwen2.5:7b
zez vector ask docs "Restart sırası nedir?" --context-only
```

---

## Proje Yapısı

```text
zez/
├── Cargo.toml                  # Workspace + kök paket (CLI & core)
├── src/
│   ├── lib.rs                  # Ortak dışa aktarımlar ve 27 birim testi
│   ├── main.rs                 # CLI (clap + clap_complete) giriş noktası
│   └── tools/
│       ├── config.rs           # Kalıcı GUI yapılandırması (tema, dil, favoriler, geçmiş, vektör)
│       ├── network*.rs         # Ağ & güvenlik araçları (17)
│       ├── files*.rs           # Dosya & sistem araçları (16)
│       ├── devtools*.rs        # Geliştirici araçları (26)
│       └── vector.rs           # Qdrant REST, OpenAI uyumlu embedding/chat, RAG ve chunking
├── crates/
│   └── zez-gui/
│       ├── Cargo.toml          # gpui-kit = "1.1.0"
│       └── src/                # Sidebar GUI, TUR/ENG i18n, Ctrl+K palet, Markdown görüntüleyici, CLI önizleme
├── .github/workflows/
│   └── release.yml             # Windows / Linux (musl) / macOS CLI ve Windows GUI release build
├── .vscode/                    # Paylaşılan build & codelldb debug profilleri
├── AGENTS.md                   # Kodlama ajanları için proje rehberi
├── README.md                   # İngilizce README
└── README.tr.md                # Türkçe README
```

---

## Geliştirme ve Doğrulama

```bash
# Tüm workspace kontrolü
cargo check --workspace

# Birim testler (çevrimdışı, 27 test)
cargo test -p zez

# Lint kontrolü
cargo clippy --workspace --all-targets

# Biçimlendirme kontrolü
cargo fmt --check
```

---

## Cross-Compilation ve Otomatik Release

Ayrıntılı yerel derleme, `cross` / `musl` cross-compilation, macOS notları ve sürümleme (tag/release) adımları için [**DEPLOY.md**](DEPLOY.md) rehberine bakabilirsiniz.

Depoda bulunan [`.github/workflows/release.yml`](.github/workflows/release.yml), `v*` etiketi pushlandığında (veya elle tetiklendiğinde) otomatik olarak 3 platform için CLI binary'si üretip GitHub Actions artifact'i olarak yükler:

- `zez-windows-x64.exe` (`x86_64-pc-windows-msvc`)
- `zez-linux-x64` (`x86_64-unknown-linux-musl`)
- `zez-macos-arm64` (`aarch64-apple-darwin`)

---

## Önemli Notlar

- `ping` alt komutu bazı işletim sistemlerinde raw socket izni (yönetici/root veya `CAP_NET_RAW`) gerektirebilir.
- `jwt` alt komutu yalnızca yerel inceleme yapar ve imza doğrulamaz; `HS256` doğrulama/imzalama için `jwt-sign` kullanılır.
- `rename` ve `clean` komutları varsayılan olarak yalnızca önizleme (**dry-run**) üretir; dosya değişikliği/silme için açıkça `--apply` verilmelidir.
- `request`, `download`, `headers`, `tls`, `whois`, `bench`, `probe`, `ws`, `vector` (çevrimdışı `chunk` hariç), `--public` ile `ip` ve harici sunuculu `dns` dış ağa bağlanır.
- `vector` tarafından desteklenen ortam değişkenleri: `QDRANT_URL`, `QDRANT_API_KEY`, `EMBEDDING_URL`, `EMBEDDING_MODEL`, `EMBEDDING_API_KEY`, `CHAT_URL`, `CHAT_MODEL`, `CHAT_API_KEY`, `OPENAI_API_KEY`.

---

## Yeni Eklenen Araçlar ve Yetenekler

- **Ağ & Güvenlik:** `traceroute`, `scan` (CIDR host+port), `speedtest`, `mail-check` (MX/SPF/DMARC/DKIM), `proxy` (yerel loglayıcı HTTP proxy), `graphql`, `port-proc`
- **Dosya & Sistem:** `sync` (dry-run SHA-256 senkronizasyon), `encrypt` / `decrypt` (AES-256-GCM + Argon2id), `image` (EXIF/boyutlandırma/dönüştürme/temizleme), `pdf` (bilgi/metin/birleştirme/bölme), `tree` (`.gitignore` uyumlu), `replace` (regex toplu değiştirme), `secrets`, `tail`
- **Geliştirici Araçları & Otomasyon:** `csv`, `bits`, `fake` (Türkçe sahte veri), `snippet` (cURL -> Rust/Python/JS/Go), `git`, `env-diff`, `docker`, `pipe` (iş akışı zinciri)
- **RAG & Vektör DB:** Sunucusuz yerel SQLite backend (`LocalVectorDb`), BM25 + vektör hibrit arama (RRF), reranker, PDF/DOCX/HTML metin çıkarma, sohbet geçmişi ve streaming (`local-ingest`, `local-ask`, `local-sources`, `local-delete-source`)
- **Eklenti Ekosistemi:** `plugin install <git-url>`, `plugin validate` (`schemas/plugin.schema.json`), izin bildirimi/onayı (`--allow-perms`) ve yakıt sınırlı `wasmi` WASM sandbox (`plugin run-wasm`)
- **GUI UX:** Sekmeli çalışma, kayıtlı ön ayarlar, çalışan görev için iptal/durum çubuğu, genişletilmiş sürükle-bırak, tablo görünümü ve Linux/macOS GUI release derlemeleri
