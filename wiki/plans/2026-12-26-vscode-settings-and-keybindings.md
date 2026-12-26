# Plan: VS Code Tarzı Settings, Preferences ve Kısayol Yönetimi

- **Durum:** `tamamlandı`
- **Tarih:** 2026-12-26
- **Dal / Commit:** `main`
- **Etkilenen Alanlar:** `src/tools/settings.rs`, `src/tools/mod.rs`, `src/lib.rs`, `crates/zez-gui/src/editor_settings_ui.rs`, `crates/zez-gui/src/editor_view.rs`, `crates/zez-gui/src/editor_git_ui.rs`, `crates/zez-gui/src/editor_actions.rs`, `crates/zez-gui/src/main.rs`, `crates/zez-gui/src/startup.rs`, `crates/zez-gui/src/ui_root.rs`

## Amaç
Uygulamadaki `Ctrl+Shift+F`, `Ctrl+P` gibi klavye kısayolları odak (`track_focus`) eksikliği ve sabit `bind_keys` yapısı nedeniyle güvenilir çalışmıyor. Ayrıca kullanıcıların VS Code benzeri `settings.json` ve `keybindings.json` dosyaları üzerinden ayarları ve kısayolları yönetebileceği bir **Preferences / Settings** arayüzüne ihtiyaç var.

## Kapsam
- **Dahil:**
  - `src/tools/settings.rs`: `settings.json` (`UserSettings`) ve `keybindings.json` (`KeybindingEntry`) şeması, JSONC okuma (`strip_jsonc`), atomik yazma, komut kataloğu, kısayol ayrıştırıcı/eşleştirici ve çakışma tespiti.
  - Güvenilir yakalama fazı (`DispatchPhase::Capture`) klavye kısayol yönlendiricisi ve dinamik etiketler (`Ctrl+Shift+F`, `Ctrl+P`, vb.).
  - `CodeEditorView` içinde **Preferences** modalı (`Ayarlar`, `Klavye Kısayolları`, `JSON` sekmeleri), canlı tuş kaydı, çakışma uyarısı ve `settings.json`/`keybindings.json` dosyalarını doğrudan editörde açma.
  - Activity Bar en alt ayarlar butonu + `Ctrl+,` kısayolu.
  - Editörde `settings.json` / `keybindings.json` kaydedildiğinde canlı yeniden yükleme.
- **Hariç:**
  - Mevcut `gui_state.json` içindeki pencere konumu/boyutu, geçmiş, favoriler gibi runtime durumlarının taşınması (VS Code'da olduğu gibi ayrı tutulur).
  - Çalışma alanı (`.zez/settings.json`) katmanlı birleştirme (sonraki adım olabilir).

## Adımlar
- [x] 1. Kök neden analizi (`track_focus` eksikliği + sabit `bind_keys`) ve plan oluşturma.
- [x] 2. `src/tools/settings.rs` çekirdek modülü, birim testler ve `src/lib.rs` re-export.
- [x] 3. `editor_settings_ui.rs` ile Preferences modalı (Ayarlar / Klavye Kısayolları / JSON) ve canlı tuş kaydı.
- [x] 4. `editor_view.rs` ve `editor_git_ui.rs` entegrasyonu: yakalama fazı kısayol yönlendiricisi, dinamik buton etiketleri, Activity Bar ayarlar butonu ve kaydetmede canlı yeniden yükleme.
- [x] 5. `cargo test -p zez`, `cargo clippy -p zez --all-targets -- -D warnings`, `cargo fmt --check` ve `cargo build -p zez-gui`.

## Kararlar & Notlar
- `gpui_kit::init(cx)` varsayılan metin düzenleme kısayollarını silmemek için `cx.clear_key_bindings()` çağrılmıyor; bunun yerine kullanıcı tanımlı uygulama kısayolları `DispatchPhase::Capture` üzerinden `UserSettings` / `keybindings.json` tablosuna göre canlı eşleştiriliyor.
- `settings.json` ve `keybindings.json`, `gui_state.json` ile aynı dizinde (`%APPDATA%\zez\` / `~/.config/zez/`) saklanır.
- Yorum (`//`, `/* */`) ve sonda virgül içeren JSONC dosyaları mevcut `strip_jsonc` ile okunur.

## Doğrulama
- [x] `cargo check --workspace` (0 uyarı)
- [x] `cargo test -p zez --lib settings` (7/7 geçti)
- [x] `cargo clippy -p zez --all-targets -- -D warnings` (0 uyarı)
- [x] `cargo fmt --check` (0 fark)
- [x] `cargo build -p zez-gui` (0 uyarı)

## Sonuç
VS Code tarzı `settings.json` ve `keybindings.json` altyapısı, Preferences modalı ve yakalama fazı (`DispatchPhase::Capture`) klavye kısayol yönlendiricisi tamamlandı. [wiki/log.md](../log.md) güncellendi.
