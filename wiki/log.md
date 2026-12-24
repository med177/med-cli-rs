# Değişiklik ve İlerleyiş Günlüğü (Log)

Yeni kayıtlar her zaman dosyanın **en altına** `## [YYYY-MM-DD] <tür> | <başlık>` biçiminde eklenir (türler: `plan`, `feat`, `fix`, `decision`, `docs`, `wiki`).

---

## [2026-12-24] feat | Yol haritası uygulaması tamamlandı (`92b0b25`)
- **Özet:** `crates/zez-gui/src/main.rs` ve `src/main.rs` modülerleştirildi; `reqwest` 0.11 → 0.12 yükseltildi; global `--json` / NDJSON çıktı zarfı eklendi; Ağ/Dosya/Geliştirici/RAG/Pipe/Plugin yol haritası modülleri, 21 yeni GUI sayfası (toplam 87 sayfa), sekmeli çalışma, ön ayarlar, iptal/durum çubuğu, sistem tepsisi + `Ctrl+Alt+Z` global kısayol, `ci.yml` ve Linux/macOS GUI release matrix eklendi.
- **Düzeltilen hata:** `request` alt komutundaki `-h` bayrak çakışması entegrasyon testleriyle yakalanıp `-H` olarak düzeltildi.
- **Doğrulama:** `cargo test -p zez` (46/46), `cargo clippy -p zez --all-targets -- -D warnings` (0 uyarı), `cargo build -p zez-gui` (0 uyarı).
- **İlgili:** [plans/2026-12-24-roadmap-completion.md](plans/2026-12-24-roadmap-completion.md)

## [2026-12-24] wiki | LLM Wiki yapısı kuruldu
- **Özet:** AI agent'ların proje bağlamını, planlarını, kararlarını ve araç haritasını düşük maliyetle takip edebilmesi için `wiki/` dizini oluşturuldu ve `AGENTS.md` iş akışına bağlandı.
- **İlgili:** [index.md](index.md), [architecture.md](architecture.md), [backlog.md](backlog.md)

## [2026-12-24] feat | Yerel RAG `local-ingest-dir` ve `cargo fmt` uyumu
- **Özet:** `local_rag_ingest_dir` / `LocalDirIngestSummary` çekirdeği, `zez vector local-ingest-dir` CLI alt komutu, GUI `LocalRag` "Klasör İndeksle" butonu ve testler eklendi; tüm workspace `cargo fmt --all` ile biçimlendirildi.
- **Doğrulama:** `cargo fmt --check` (0 fark), `cargo test -p zez` (48/48), `cargo clippy -p zez --all-targets -- -D warnings` (0 uyarı), `cargo check --workspace` (0 uyarı).
- **İlgili:** [plans/2026-12-24-local-ingest-dir-and-fmt.md](plans/2026-12-24-local-ingest-dir-and-fmt.md), [tools/rag.md](tools/rag.md), [backlog.md](backlog.md)

## [2026-12-24] chore | İngilizce `AGENTS.md`, `forms_vector.rs` bölme, tray i18n ve wiki link CI kontrolü
- **Özet:** `AGENTS.md` AI agent'lar için İngilizceye çevrildi; `forms_vector.rs` 3 modüle (`forms_vector`, `forms_vector_chat`, `forms_vector_ingest`) bölündü; `tray.rs` canlı `TUR`/`ENG` dil güncellemesine bağlandı ve `ci.yml`'ye wiki kırık link kontrolü eklendi; `app_actions.rs` içindeki eski pencere başlığı `65` → `87` düzeltildi.
- **Doğrulama:** `cargo fmt --check` (0 fark), `cargo check --workspace` (0 uyarı), `cargo build -p zez-gui` (0 uyarı), wiki link kontrolü (0 kırık link).
- **İlgili:** [plans/2026-12-24-vector-split-tray-i18n-wiki-ci.md](plans/2026-12-24-vector-split-tray-i18n-wiki-ci.md), [backlog.md](backlog.md)

## [2026-12-24] feat | `plugin init-wasm` ve `pipe --workflow` (JSON/YAML)
- **Özet:** `create_sample_wasm_plugin` + `zez plugin init-wasm` (hazır çalışan 33 baytlık `.wasm` şablonu) ve `WorkflowSpec` / `load_workflow_file` / `run_workflow_file` + `zez pipe --workflow` eklendi; uçtan uca CLI testleri yazıldı.
- **Doğrulama:** `cargo fmt --check` (0 fark), `cargo test -p zez` (49/49), `cargo clippy -p zez --all-targets -- -D warnings` (0 uyarı), `cargo check --workspace` (0 uyarı).
- **İlgili:** [plans/2026-12-24-init-wasm-and-pipe-workflow.md](plans/2026-12-24-init-wasm-and-pipe-workflow.md), [tools/plugins.md](tools/plugins.md), [tools/devtools.md](tools/devtools.md), [backlog.md](backlog.md)

## [2026-12-24] feat | Sayfa bazlı `RoadmapState`, tüm formlara `presets` ve `0.2.0` hazırlığı
- **Özet:** `RoadmapState` içine `HashMap<Page, RoadmapPageData>` + `save_page`/`load_page` eklenerek 21 yeni sayfa izole edildi; `crates/zez-gui/src/presets.rs` ile ön ayar kaydet/yükle tüm formlara (parola ve API anahtarları hariç) genişletildi; `Cargo.toml` ve `crates/zez-gui/Cargo.toml` sürümleri `0.2.0` yapıldı.
- **Doğrulama:** `cargo fmt --check` (0 fark), `cargo check --workspace` (0 uyarı), `cargo build -p zez-gui` (0 uyarı), `cargo test -p zez` (49/49), `cargo clippy -p zez --all-targets -- -D warnings` (0 uyarı).
- **İlgili:** [plans/2026-12-24-per-page-roadmap-and-presets.md](plans/2026-12-24-per-page-roadmap-and-presets.md), [backlog.md](backlog.md)

## [2026-12-24] docs | `v0.2.0` release etiketi yayınlandı
- **Özet:** `v0.2.0` açıklamalı etiketi `f982a18` üzerinde oluşturulup `origin`'e push edildi; GitHub Actions Windows/Linux/macOS CLI + GUI release derlemeleri tetiklendi.
- **İlgili:** [backlog.md](backlog.md)

## [2026-12-24] feat | İlk açılış yükleme ekranı (`AppShell` loader) ve asenkron `persist_config`
- **Özet:** `crates/zez-gui/src/startup.rs` eklendi; pencere açılır açılmaz `Spinner` + `Progress` + aşama metni gösteren yükleme ekranı çiziliyor, `tokio::runtime`, `load_gui_config()` ve `discover_plugins()` arka planda yükleniyor, hazır olunca `MedCliApp::from_startup_data` ve `tray::init_tray_and_hotkey` devreye giriyor. `persist_config` disk yazması `runtime.spawn_blocking`'e taşındı.
- **Doğrulama:** `cargo fmt --check` (0 fark), `cargo check --workspace` (0 uyarı), `cargo build -p zez-gui` (0 uyarı), wiki link kontrolü (0 kırık link).
- **İlgili:** [plans/2026-12-24-startup-loader.md](plans/2026-12-24-startup-loader.md), [architecture.md](architecture.md)
