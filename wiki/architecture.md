# Mimari Harita

`zez`, Rust (Edition 2021) Cargo workspace'tir ve **tek çekirdek — çoklu arayüz** ilkesiyle çalışır.

```text
┌──────────────────────────────────────────────────────────┐
│                 src/lib.rs  &  src/tools/                │
│  Ortak iş mantığı, anyhow::Result, veri yapıları, config │
└──────────────┬───────────────────────────┬───────────────┘
               │                           │
    ┌──────────▼──────────┐     ┌──────────▼──────────┐
    │  src/main.rs        │     │ crates/zez-gui/src/ │
    │  src/cli/*.rs       │     │ gpui-kit (87 sayfa) │
    │  clap + --json/NDJS │     │ tray + Ctrl+Alt+Z   │
    └─────────────────────┘     └─────────────────────┘
```

## Katman Sınırları
- **Çekirdek (`src/tools/`):** Yeni yeteneklerin tüm iş mantığı buraya yazılır ve `src/lib.rs` üzerinden dışa aktarılır. Dış arayüz (CLI stdout, GPUI widget) bağımlılığı içermez.
- **CLI (`src/main.rs`, `src/cli/`):** `clap` derive komutları. Çıktı için `println!`/`print!` yerine global `--json` zarfı ve NDJSON akışı ile uyumlu `out!`, `outp!`, `emit_data` makroları kullanılır.
  - Modüller: `mod`, `output`, `prelude`, `net`, `files`, `dev`, `pipe`, `plugin`, `vector`.
- **GUI (`crates/zez-gui/src/`):** `gpui-kit 1.1.0` (`tree-sitter` 16 dil) masaüstü arayüzü.
  - Kök kabuk (`startup.rs`): `AppShell` (`Loading → Launcher → Toolkit | Editor`) açılış yükleme ve seçim ekranı ile iki bağımsız çalışma alanını yönetir.
  - İskelet: `main`, `prelude`, `startup`, `app`, `app_actions`, `presets`, `tray`, `ui_fields`, `ui_header`, `ui_output`, `ui_palette`, `ui_root`, `ui_sidebar`.
  - Kod Editörü (`CodeEditorView`): `editor_view`, `editor_tree`, `editor_actions`, `editor_terminal` (bağımsız dizin ağacı, çoklu sekme, `tree-sitter` renklendirme, kaydet/yeniden adlandır/sil, alt entegre terminal paneli).
  - Sayfa & yardımcılar: `page` (87 `Page` varyantı), `i18n` (TUR/ENG), `cli_preview`, `table_view`, `theme`.
  - Formlar: `forms_network*`, `forms_files*`, `forms_devtools*`, `forms_extras`, `forms_plus`, `forms_plugins`, `forms_vector`, `forms_roadmap`.
- **Kalıcı Yapılandırma (`src/tools/config.rs`):** `GuiConfig` (`dark_mode`, `language`, `favorites`, `history`, `vector`, `presets`, `open_tabs`, `recent_editor_dirs`, `last_editor_dir`, `last_editor_files`, `editor_font_size`). **API anahtarları diske yazılmaz.**

## Test, Profil & CI
- `src/lib.rs`: 54 birim testi.
- `tests/roadmap_core.rs`: 12 çevrimdışı çekirdek testi.
- `tests/cli_integration.rs`: 8 uçtan uca CLI testi (`assert_cmd`, `tempfile`, `wat`; ağ testleri yerel `run_serve` sunucusunu kullanır).
- `tests/editor_core.rs`: 8 çevrimdışı editör/terminal/launch testi.
- **Derleme profilleri (`Cargo.toml`):** CLI için `[profile.release]` (`strip = true`, `lto = true`, `opt-level = "z"`) korunur; GUI için ayrı `[profile.release-gui]` (`opt-level = 3`, `lto = "thin"`, `strip = true`) kullanılır. Root `tokio` bağımlılığı yalnızca kullanılan 9 özellik ile sınırlıdır.
- `.github/workflows/ci.yml`: `Swatinem/rust-cache@v2`, `cargo fmt --check`, `cargo clippy -p zez --all-targets -- -D warnings`, `cargo test -p zez`, wiki kırık link kontrolü ve `cargo check --workspace`.
- `.github/workflows/release.yml`: `Swatinem/rust-cache@v2` (`prefix-key: cli` / `gui`); Windows/Linux/macOS CLI (`--release`) ve GUI (`--profile release-gui`) artifact'ları.

## Wiki ile Yerel RAG Kullanımı
Wiki büyüdüğünde kendi aracımızla indekslenip sorgulanabilir:
```powershell
zez vector local-ingest --db .zez_wiki.db wiki wiki/index.md
zez vector local-ask --db .zez_wiki.db wiki "WASM sandbox nasıl çalışıyor?" --context-only --rerank
```

İlgili kararlar: [0001-shared-core-and-modular-interfaces.md](decisions/0001-shared-core-and-modular-interfaces.md), [0004-sqlite-fts5-and-wal.md](decisions/0004-sqlite-fts5-and-wal.md), [0005-release-gui-profile.md](decisions/0005-release-gui-profile.md)
