# AGENTS.md

Bu dosya, `med-cli-rs` deposunda çalışan kodlama ajanları için rehberdir.

## Proje Özeti

`med-cli-rs`, Rust (Edition 2021) ile yazılmış bir Cargo workspace'tir. CLI ve masaüstü GUI uygulamaları ortak bir çekirdek kütüphane (`src/lib.rs` ve `src/tools/*`) üzerinden aynı **60 aracı** (GUI'de **62 sayfa**) paylaşır:

- `med-cli-rs` (kök paket): Ortak çekirdek kütüphane (`src/lib.rs`, `src/tools/`) ve komut satırı aracı (`src/main.rs`, ayrıca `completions` alt komutu). Boyut odaklı `[profile.release]` (`strip = true`, `lto = true`, `opt-level = "z"`) bu paket için korunur.
- `crates/med-cli-gui`: `gpui-kit` tabanlı masaüstü form uygulaması (ikonlu ve daraltılabilir sidebar grupları, **TUR/ENG** çift dil desteği, kalıcı favoriler/geçmiş/tema/dil/vektör ayarları, `Ctrl+K` komut paleti, native dosya/klasör seçici, Markdown çıktısı, canlı CLI komut önizlemesi, panoya kopyalama ve dosyaya kaydetme).

Mevcut araçlar (`src/tools/`):
- **Ağ & Güvenlik (`network.rs`, `network_extra.rs`, `network_more.rs` — 17 araç):** `request`, `ping`, `port`, `download`, `dns`, `tls`, `headers`, `ip`, `subnet`, `whois`, `serve`, `bench`, `lookup`, `mac`, `probe`, `ws`, `crypto`
- **Dosya & Sistem (`files.rs`, `files_extra.rs`, `files_more.rs` — 16 araç):** `copy`, `hash`, `search`, `du`, `archive`, `dedup`, `rename`, `watch`, `sysinfo`, `env`, `eol`, `loc`, `split`, `ps`, `clean`, `clip`
- **Geliştirici Araçları (`devtools.rs`, `devtools_extra.rs`, `devtools_more.rs`, `devtools_plus.rs` — 26 araç):** `json`, `encode`, `jwt`, `jwt-sign`, `gen`, `time`, `regex`, `diff`, `convert`, `cron`, `format`, `qr`, `mock`, `jq`, `sql`, `curl`, `escape`, `text`, `md`, `chmod`, `semver`, `hexdump`, `url`, `cert` (yerel PEM/DER), `unit`, `gitignore`
- **Vektör DB & RAG (`vector.rs` — 1 CLI komutu / 3 GUI sayfası):** `vector` (`collections`, `info`, `create`, `delete-collection`, `upsert`, `get`, `scroll`, `delete-points`, `chunk`, `embed`, `ingest`, `ingest-dir`, `sources`, `delete-source`, `models`, `search`, `ask`); Qdrant REST + OpenAI uyumlu `/v1/embeddings`, `/v1/chat/completions`, `/v1/models`
- **Kalıcı GUI yapılandırması (`config.rs`):** `GuiConfig` (`dark_mode`, `language`, `favorites`, `history`, `vector` — API anahtarları diske yazılmaz) platforma uygun kullanıcı config dizinine JSON olarak kaydedilir.

## Dizin Yapısı

- `Cargo.toml` / `Cargo.lock`: Workspace ve kök paket (`med-cli-rs`) tanımları
- `src/lib.rs`: Ortak dışa aktarımlar (`pub use tools::...`) ve 27 çevrimdışı birim testi
- `src/tools/{mod,config,network,network_extra,network_more,files,files_extra,files_more,devtools,devtools_extra,devtools_more,devtools_plus,vector}.rs`: Kategori bazlı çekirdek araç modülleri
- `src/main.rs`: CLI (`clap` derive + `clap_complete`) giriş noktası
- `crates/med-cli-gui/Cargo.toml`: Masaüstü arayüzü paket tanımı (`gpui-kit = "1.1.0"`)
- `crates/med-cli-gui/src/{main,i18n,page,cli_preview,theme,forms_network,forms_network_more,forms_files,forms_files_more,forms_devtools,forms_devtools_more,forms_plus,forms_vector}.rs`: Sidebar'lı GPUI Kit arayüzü
- `.github/workflows/release.yml`: Windows, Linux (`musl`) ve macOS (`aarch64`) CLI ve Windows GUI release derleme workflow'u
- `README.md` / `README.tr.md` / `DEPLOY.md`: İngilizce ve Türkçe kullanım, cross-compilation ve GitHub Actions sürümleme notları
- `.vscode/launch.json`: `codelldb` hata ayıklama profilleri (`GUI`, `ping`, `request`, `copy`, özel argümanlar)
- `.vscode/tasks.json`: Varsayılan `cargo build` görevi

## Derleme ve Doğrulama Komutları

Bu ortam Windows (PowerShell 5.1) kullanır. Komutları birbirine bağlarken `&&` yerine `;` kullanın ve `$LASTEXITCODE` kontrol edin.

```powershell
# Tüm workspace kontrolü
cargo check --workspace

# CLI derlemesi ve boyut optimizasyonlu release derlemesi
cargo build -p med-cli-rs
cargo build -p med-cli-rs --release

# GUI derlemesi ve çalıştırma
cargo build -p med-cli-gui
cargo run -p med-cli-gui

# Testleri çalıştırma
cargo test -p med-cli-rs

# Shell completion üretme
cargo run -p med-cli-rs -- completions powershell

# Lint ve biçimlendirme kontrolü
cargo clippy --workspace --all-targets
cargo fmt --check
```

Notlar:
- `gpui-kit` güncel kararlı Rust sürümünü (`rustup update stable`) gerektirir; şu an `1.100.1` ile derlenmektedir.
- `ping` alt komutu bazı işletim sistemlerinde raw socket izni (yönetici/root veya `CAP_NET_RAW`) gerektirebilir.
- `request`, `download`, `headers`, `tls`, `whois`, `bench`, `probe`, `ws`, `--public` ile `ip` ve özel/harici sunuculu `dns` dış ağa çıkar; otomatik testlerde gerçek ağ çağrısı yapmayın.
- `copy`, `download`, `archive`, `split`, `clean --apply` veya `qr --svg` ile deneme yaparken oluşturduğunuz geçici dosya/dizinlere dikkat edin ve işiniz bitince temizleyin.

## Kodlama Kuralları

- **Dil:** Kullanıcıya yönelik çıktı, hata mesajları, yeni dokümantasyon ve yorumlar Türkçe olmalıdır.
- **Ortak çekirdek:** Yeni bir CLI/UI yeteneği eklerken iş mantığını `src/tools/` altına koyup `src/lib.rs`'ten dışa aktarın; `src/main.rs` ve `crates/med-cli-gui/src/` yalnızca arayüz katmanı olarak kalsın.
- **Hata yönetimi:** `anyhow::Result` ve `anyhow::bail!` / `anyhow::anyhow!` kullanın; üretim yolunda `unwrap()`/`expect()` eklemekten kaçının.
- **CLI arayüzü:** `clap` derive makrolarını (`Parser`, `Subcommand`, `ValueEnum`) kullanın. Kısa (`-x`) ve uzun (`--xxx`) adların mevcut komutlarla çakışmadığından emin olun.
- **Async / Blocking ayrımı:** CLI giriş noktası `#[tokio::main]` kullanır. GUI tarafında UI thread'ini bloklamamak için ağ (`reqwest`, `serve`, `ws`, `bench`, `probe`) ve dosya/sistem işlemlerini `cx.background_executor().spawn(...)` ile arka plan Tokio çalışma zamanında çalıştırın.
- **Release profili:** `Cargo.toml` içindeki `[profile.release]` ayarlarını (`strip = true`, `lto = true`, `opt-level = "z"`) koruyun.
- **Cross-platform uyumluluğu:** Yol işlemlerinde `std::path::Path` / `PathBuf` kullanın, platforma özgü kabuk varsayımlarından kaçının.
- **İkonlar (`gpui-kit`):** Uygulama `gpui_kit::application().with_assets(gpui_kit::assets::Assets)` ile başlatılmalıdır; geniş Lucide ikon seti için `gpui_kit::assets::IconName` kullanın.

## Değişiklik Yaparken Dikkat Edilecekler

- `run_request` içinde `--body` verildiğinde özel bir `Content-Type` başlığı yoksa varsayılan olarak `Content-Type: application/json` atanır.
- Her kod değişikliğinden sonra en az `cargo check --workspace` (mümkünse `cargo test -p med-cli-rs` ve `cargo clippy --workspace --all-targets`) çalıştırıp sonucu doğrulayın.
