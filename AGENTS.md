# AGENTS.md

Bu dosya, `zez` deposunda çalışan kodlama ajanları için rehberdir.

## Proje Özeti

`zez`, Rust (Edition 2021) ile yazılmış bir Cargo workspace'tir. CLI ve masaüstü GUI uygulamaları ortak bir çekirdek kütüphane (`src/lib.rs` ve `src/tools/*`) üzerinden aynı araç setini paylaşır:

- `zez` (kök paket): Ortak çekirdek kütüphane (`src/lib.rs`, `src/tools/`) ve modüler CLI (`src/main.rs`, `src/cli/*`, global `--json` çıktı zarfı, streaming NDJSON desteği ve `completions` alt komutu). Boyut odaklı `[profile.release]` (`strip = true`, `lto = true`, `opt-level = "z"`) bu paket için korunur.
- `crates/zez-gui`: `gpui-kit` tabanlı modüler masaüstü uygulaması (**87 sayfa**, sistem tepsisi + global kısayol `Ctrl+Alt+Z`, sekmeli çalışma, kayıtlı ön ayarlar, uzun işlemler için iptal/durum çubuğu, sürükle-bırak, ikonlu/daraltılabilir sidebar grupları, **TUR/ENG** çift dil, kalıcı favoriler/geçmiş/tema/dil/vektör ayarları/sekmeler/ön ayarlar, `Ctrl+K` komut paleti, tablo görünümü, Markdown çıktısı, canlı CLI komut önizlemesi, panoya kopyalama ve dosyaya kaydetme).

Mevcut araçlar (`src/tools/`):
- **Ağ & Güvenlik (`network.rs`, `network_extra.rs`, `network_more.rs`, `extras.rs`, `network_roadmap.rs` — 24 araç):** `request`, `ping`, `port`, `download`, `dns`, `tls`, `headers`, `ip`, `subnet`, `whois`, `serve`, `bench`, `lookup`, `mac`, `probe`, `ws`, `crypto` (`hmac`, `pbkdf2`, `strength`), `port-proc`, `traceroute`, `scan`, `speedtest`, `mail-check`, `proxy`, `graphql`
- **Dosya & Sistem (`files.rs`, `files_extra.rs`, `files_more.rs`, `extras.rs`, `files_roadmap.rs` — 24 araç):** `copy`, `hash`, `search`, `du`, `archive`, `dedup`, `rename`, `watch`, `sysinfo`, `env`, `eol`, `loc`, `split`, `ps`, `clean`, `clip`, `secrets`, `tail`, `sync`, `encrypt`, `decrypt`, `image`, `pdf`, `tree`, `replace`
- **Geliştirici Araçları & Otomasyon (`devtools.rs`, `devtools_extra.rs`, `devtools_more.rs`, `devtools_plus.rs`, `devtools_roadmap.rs`, `pipeline.rs` — 34 araç):** `json`, `encode`, `jwt`, `jwt-sign`, `gen` (`uuid`, `password`), `time`, `regex`, `diff`, `convert` (`number`, `color`), `cron`, `format`, `qr`, `mock`, `jq`, `sql`, `curl`, `escape`, `text`, `md`, `chmod`, `semver`, `hexdump`, `url`, `cert` (yerel PEM/DER), `unit`, `gitignore`, `csv`, `bits`, `fake`, `snippet`, `git`, `env-diff`, `docker`, `pipe`
- **Vektör DB & RAG (`vector.rs`, `vector_roadmap.rs` — 1 CLI grubu / 4 GUI sayfası):** Qdrant REST + sunucusuz yerel SQLite (`LocalVectorDb`) backend, BM25 + vektör hibrit arama (RRF), reranker, PDF/DOCX/HTML metin çıkarma, sohbet geçmişi ve streaming (`collections`, `info`, `create`, `delete-collection`, `upsert`, `get`, `scroll`, `delete-points`, `chunk`, `embed`, `ingest`, `ingest-dir`, `sources`, `delete-source`, `models`, `search`, `ask`, `local-ingest`, `local-ingest-dir`, `local-ask`, `local-sources`, `local-delete-source`)
- **Eklenti Sistemi (`plugins.rs`, `plugins_extra.rs`, `schemas/plugin.schema.json`):** `plugin` (`list`, `dir`, `info`, `init-sample`, `install`, `validate`, `run`, `run-wasm`), izin bildirimi/onayı (`--allow-perms`) ve yakıt sınırlı `wasmi` WASM sandbox çalıştırıcısı
- **Kalıcı GUI yapılandırması (`config.rs`):** `GuiConfig` (`dark_mode`, `language`, `favorites`, `history`, `vector`, `presets`, `open_tabs` — API anahtarları diske yazılmaz)

## Dizin Yapısı

- `Cargo.toml` / `Cargo.lock`: Workspace ve kök paket (`zez`) tanımları (`reqwest 0.12`, `aes-gcm`, `argon2`, `csv`, `ignore`, `image`, `kamadak-exif`, `lopdf`, `rusqlite` bundled, `wasmi`)
- `src/lib.rs`: Ortak dışa aktarımlar (`pub use tools::...`) ve birim testleri
- `src/tools/{mod,config,network,network_extra,network_more,network_roadmap,files,files_extra,files_more,files_roadmap,devtools,devtools_extra,devtools_more,devtools_plus,devtools_roadmap,extras,pipeline,plugins,plugins_extra,vector,vector_roadmap}.rs`
- `src/main.rs` ve `src/cli/{mod,output,prelude,net,files,dev,pipe,plugin,vector}.rs`: Modüler CLI katmanı ve global `--json` çıktı zarfı
- `crates/zez-gui/src/{main,prelude,app,app_actions,tray,ui_fields,ui_header,ui_output,ui_palette,ui_root,ui_sidebar,i18n,page,cli_preview,table_view,theme,forms_*}.rs`: Bölünmüş GPUI Kit arayüzü
- `schemas/plugin.schema.json`: Eklenti manifest doğrulama şeması
- `tests/{cli_integration,roadmap_core}.rs`: Çevrimdışı CLI uçtan uca entegrasyon ve çekirdek testleri
- `.github/workflows/{ci,release}.yml`: CI doğrulama ve Windows/Linux/macOS CLI+GUI release workflow'ları

## Derleme ve Doğrulama Komutları

Bu ortam Windows (PowerShell 5.1) kullanır. Komutları birbirine bağlarken `&&` yerine `;` kullanın ve `$LASTEXITCODE` kontrol edin.

```powershell
cargo check --workspace
cargo build -p zez
cargo build -p zez --release
cargo build -p zez-gui
cargo test -p zez
cargo clippy -p zez --all-targets
cargo fmt --check
```

## LLM Wiki İş Akışı (`wiki/`)

Bu depo, AI agent'ların bağlamını ve proje ilerleyişini tek yerde takip etmesi için `wiki/` dizinini (Karpathy LLM Wiki deseni) kullanır:

1. **Başlangıç:** Bir göreve başlamadan önce tüm repoyu taramak yerine [wiki/index.md](wiki/index.md) dosyasını oku; yalnızca görevle ilgili `wiki/tools/*`, `wiki/decisions/*`, `wiki/plans/*` veya `wiki/architecture.md` sayfalarına git.
2. **İstek → Plan:** Yeni bir özellik veya çok adımlı geliştirme isteğinde [wiki/plans/_template.md](wiki/plans/_template.md) şablonuyla `wiki/plans/YYYY-MM-DD-konu.md` dosyası oluştur ve `wiki/index.md` altına ekle.
3. **Kararlar (ADR):** Önemli teknik tercihleri `wiki/decisions/` altında kısa bir ADR olarak kaydet (neden X yerine Y seçildi?).
4. **Kapanış:** İş bittiğinde planın durumunu `tamamlandı` yap, doğrulama sonuçlarını işle, [wiki/log.md](wiki/log.md) dosyasının en altına tek bir özet kayıt ekle ve gerekiyorsa ilgili `wiki/tools/*` / `wiki/backlog.md` / `wiki/index.md` sayfalarını güncelle.
5. **Şişirme yasağı:** Wiki'ye kodun satır satır kopyasını değil; sınırları, kararları, aktif planları ve doğrulama özetlerini yaz.

## Kodlama Kuralları

- **Dil:** Kullanıcıya yönelik çıktı, hata mesajları, yeni dokümantasyon ve yorumlar Türkçe olmalıdır.
- **Ortak çekirdek:** Yeni bir CLI/UI yeteneği eklerken iş mantığını `src/tools/` altına koyup `src/lib.rs`'ten dışa aktarın; `src/main.rs`, `src/cli/` ve `crates/zez-gui/src/` yalnızca arayüz katmanı olarak kalsın.
- **Hata yönetimi:** `anyhow::Result` ve `anyhow::bail!` / `anyhow::anyhow!` kullanın; üretim yolunda `unwrap()`/`expect()` eklemekten kaçının.
- **CLI arayüzü:** `clap` derive makrolarını ve global `--json` ile uyumlu `out!` / `outp!` / `emit_data` makrolarını kullanın.
- **Release profili:** `Cargo.toml` içindeki `[profile.release]` ayarlarını (`strip = true`, `lto = true`, `opt-level = "z"`) koruyun.
- **Ağ testleri:** Otomatik testlerde dış ağa çıkmayın; yerel `run_serve` sunucusu kullanın.
