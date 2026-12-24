# med-cli-rs

[English](README.md) | **Türkçe**

**med-cli-rs**, Rust (Edition 2021) ile geliştirilmiş çok amaçlı bir **CLI araç kutusu** ve aynı çekirdek kütüphaneyi paylaşan **`gpui-kit`** tabanlı **masaüstü GUI** uygulamasıdır.

Günlük yazılım geliştirme, ağ tanılama ve dosya/sistem işlemlerinde en sık kullanılan **59 aracı** tek bir hafif ikili dosyada (`med-cli-rs`) ve modern bir masaüstü arayüzünde (`med-cli-gui`) bir araya getirir.

> Windows x64 `release` CLI ikili boyutu (`strip = true`, `lto = true`, `opt-level = "z"`): **~5,15 MB**

---

## Öne Çıkan Özellikler

- **Ortak çekirdek mimari:** Tüm iş mantığı `src/lib.rs` ve `src/tools/` altında yer alır; CLI ve GUI birebir aynı araçları çalıştırır.
- **59 yerleşik araç:** Ağ & güvenlik, dosya & sistem ve geliştirici yardımcıları tek yerde.
- **Hafif ve cross-platform:** Saf Rust ağırlıklı bağımlılıklarla Windows, Linux (`musl`) ve macOS (`aarch64`) hedeflerine uygundur.
- **Modern masaüstü arayüzü (`med-cli-gui`):**
  - 3 gruplu ve canlı filtrelemeli sidebar
  - **`Ctrl+K` komut paleti** ile tüm araçlara klavyeden hızlı geçiş
  - **Kalıcı ayarlar:** Açık/koyu tema, favori araçlar ve son 25 komut geçmişi yerel JSON dosyasında saklanır
  - **Canlı CLI komut önizlemesi:** Formdaki değerlere göre eşdeğer `med-cli-rs ...` komutunu gösterip tek tıkla kopyalama
  - **Native dosya / klasör seçici** (`Seç...` butonları)
  - Çıktıyı panoya kopyalama, dosyaya kaydetme ve arayüzü bloklamadan arka plan yürütme
- **Shell otomatik tamamlama:** `powershell`, `bash`, `zsh` ve `fish` desteği (`clap_complete`).
- **Otomatik sürüm derlemesi:** `.github/workflows/release.yml` ile Windows, Linux (`musl`) ve macOS (`arm64`) artifact üretimi.

---

## Dahil Olan Araçlar (59)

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
| `curl` | `curl` komutunu `med-cli-rs request` ve HTTP özetine çevirme |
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

## Gereksinimler ve Kurulum

- **Rust (stable):** CLI ve GUI birlikte derlenecekse güncel kararlı sürüm gerekir (`gpui-kit` güncel Rust gerektirir; şu an **1.100.1** ile doğrulanmıştır):
  ```bash
  rustup update stable
  ```

### CLI'ı Derleme ve Çalıştırma
```bash
# Release (boyut optimizasyonlu) CLI derlemesi
cargo build -p med-cli-rs --release

# Doğrudan kaynak koddan çalıştırma
cargo run -p med-cli-rs -- --help
```

### Masaüstü GUI'yi Çalıştırma
```bash
cargo run -p med-cli-gui
```

### Shell Otomatik Tamamlama (Opsiyonel)
```powershell
# PowerShell
med-cli-rs completions powershell | Out-String | Invoke-Expression
```
Desteklenen kabuklar: `bash`, `elvish`, `fish`, `powershell`, `zsh`.

---

## Örnek Kullanımlar

```bash
# Ağ & Güvenlik
med-cli-rs request --method get --url https://httpbin.org/get
med-cli-rs port 127.0.0.1 --ports 80,443,8000-8002
med-cli-rs tls example.com --port 443
med-cli-rs subnet 192.168.1.0/24
med-cli-rs bench https://httpbin.org/get -n 20 -c 5
med-cli-rs serve --dir . --port 8080

# Dosya & Sistem
med-cli-rs hash --file Cargo.toml --algorithm sha256
med-cli-rs archive create --source src --destination src.zip
med-cli-rs dedup .
med-cli-rs rename --dir ./dosyalar --prefix yeni_ --numbered
med-cli-rs env .env --example .env.example
med-cli-rs loc .
med-cli-rs clean . # yalnızca önizleme; silmek için --apply

# Geliştirici Araçları
med-cli-rs json '{"a":1,"b":2}' --action format
med-cli-rs jq '{"users":[{"email":"a@b.com"}]}' 'users[0].email'
med-cli-rs convert color "#3b82f6"
med-cli-rs cron "*/15 9-17 * * 1-5" --next 5
med-cli-rs gen uuid --count 3
med-cli-rs time 1700000000
med-cli-rs url "https://example.com:8443/api?a=1#top"
med-cli-rs unit 1 GiB MiB
med-cli-rs gitignore rust,vscode,windows
```

---

## Proje Yapısı

```text
med-cli-rs/
├── Cargo.toml                  # Workspace + kök paket (CLI & core)
├── src/
│   ├── lib.rs                  # Ortak dışa aktarımlar ve 22 birim testi
│   ├── main.rs                 # CLI (clap + clap_complete) giriş noktası
│   └── tools/
│       ├── config.rs           # Kalıcı GUI yapılandırması (tema, favoriler, geçmiş)
│       ├── network*.rs         # Ağ & güvenlik araçları (17)
│       ├── files*.rs           # Dosya & sistem araçları (16)
│       └── devtools*.rs        # Geliştirici araçları (26)
├── crates/
│   └── med-cli-gui/
│       ├── Cargo.toml          # gpui-kit = "1.1.0"
│       └── src/                # Sidebar'lı masaüstü arayüzü, Ctrl+K palet, CLI önizleme
├── .github/workflows/
│   └── release.yml             # Windows / Linux (musl) / macOS release build
├── .vscode/                    # Paylaşılan build & codelldb debug profilleri
└── AGENTS.md                   # Kodlama ajanları için proje rehberi
```

---

## Geliştirme ve Doğrulama

```bash
# Tüm workspace kontrolü
cargo check --workspace

# Birim testler (çevrimdışı, 22 test)
cargo test -p med-cli-rs

# Lint kontrolü
cargo clippy --workspace --all-targets

# Biçimlendirme kontrolü
cargo fmt --check
```

---

## Cross-Compilation ve Otomatik Release

Ayrıntılı yerel derleme, `cross` / `musl` cross-compilation, macOS notları ve sürümleme (tag/release) adımları için [**DEPLOY.md**](DEPLOY.md) rehberine bakabilirsiniz.

Depoda bulunan [`.github/workflows/release.yml`](.github/workflows/release.yml), `v*` etiketi pushlandığında (veya elle tetiklendiğinde) otomatik olarak 3 platform için CLI binary'si üretip GitHub Actions artifact'i olarak yükler:

- `med-cli-rs-windows-x64.exe` (`x86_64-pc-windows-msvc`)
- `med-cli-rs-linux-x64` (`x86_64-unknown-linux-musl`)
- `med-cli-rs-macos-arm64` (`aarch64-apple-darwin`)

---

## Önemli Notlar

- `ping` alt komutu bazı işletim sistemlerinde raw socket izni (yönetici/root veya `CAP_NET_RAW`) gerektirebilir.
- `jwt` alt komutu yalnızca yerel inceleme yapar ve imza doğrulamaz; `HS256` doğrulama/imzalama için `jwt-sign` kullanılır.
- `rename` ve `clean` komutları varsayılan olarak yalnızca önizleme (**dry-run**) üretir; dosya değişikliği/silme için açıkça `--apply` verilmelidir.
- `request`, `download`, `headers`, `tls`, `whois`, `bench`, `probe`, `ws`, `--public` ile `ip` ve harici sunuculu `dns` dış ağa bağlanır.
