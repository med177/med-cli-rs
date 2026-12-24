# Plan: Yol Haritasının Uygulanması (Modülerleştirme, Yeni Araçlar, RAG, WASM, GUI UX, CI)

- **Durum:** `tamamlandı`
- **Tarih:** 2026-12-24
- **Dal / Commit:** `main` (`92b0b25`)
- **Etkilenen Alanlar:** `src/tools/`, `src/cli/`, `src/lib.rs`, `src/main.rs`, `crates/zez-gui/`, `schemas/`, `tests/`, `.github/workflows/`, `AGENTS.md`, `README*.md`

## Amaç
Önceden çıkarılan yol haritası (`dev.md`) maddelerinin tamamını — bakım/kod kalitesi, yeni CLI/GUI araçları, sunucusuz yerel RAG, WASM eklenti sandbox'ı, GUI UX geliştirmeleri, entegrasyon testleri ve CI/CD — projeye uygulamak.

## Tamamlanan Adımlar
- [x] `reqwest` 0.11 → 0.12 yükseltmesi ve yeni bağımlılıkların eklenmesi.
- [x] `crates/zez-gui/src/main.rs` dosyasının 9 modüle bölünmesi (`prelude`, `app`, `app_actions`, `ui_*`).
- [x] `src/main.rs` dosyasının `src/cli/` modüllerine bölünmesi ve global `--json` / NDJSON çıktı zarfı.
- [x] 6 yeni çekirdek modül (`network_roadmap`, `files_roadmap`, `devtools_roadmap`, `vector_roadmap`, `pipeline`, `plugins_extra`) ve `schemas/plugin.schema.json`.
- [x] 21 yeni GUI sayfası (toplam 87), sekmeli çalışma, kayıtlı ön ayarlar, görev iptal/durum çubuğu ve genişletilmiş sürükle-bırak.
- [x] `tray-icon` + `global-hotkey` (`Ctrl+Alt+Z` / `Cmd+Alt+Z`) sistem tepsisi entegrasyonu (`tray.rs`).
- [x] Çevrimdışı testler (`tests/cli_integration.rs`, `tests/roadmap_core.rs`) ve `request -h/-H` çakışma düzeltmesi.
- [x] `.github/workflows/ci.yml` ve Linux/macOS GUI release matrix.
- [x] `AGENTS.md`, `README.md`, `README.tr.md` güncellemeleri ve `dev.md` dosyasının kaldırılması.

## Doğrulama
- [x] `cargo test -p zez` → 46/46 geçti (31 birim + 6 CLI entegrasyon + 9 çekirdek).
- [x] `cargo clippy -p zez --all-targets -- -D warnings` → 0 hata, 0 uyarı.
- [x] `cargo check --workspace` ve `cargo build -p zez-gui` → 0 hata, 0 uyarı.
- [ ] `cargo fmt --check` → [backlog.md](../backlog.md) içinde takip ediliyor.
