# Plan: Kalıcı Görünüm Ayarları, Pencere Yerleşimi ve Araç Kutusu Durumu

- **Durum:** `tamamlandı`
- **Tarih:** 2026-12-25
- **Dal / Commit:** çalışma dizini
- **Etkilenen Alanlar:** `src/tools/config.rs`, `src/lib.rs`, `crates/zez-gui/src/{main,prelude,startup,app,app_actions,editor_view,editor_actions,editor_tree,editor_terminal,editor_launch,ui_sidebar,ui_header,ui_root,forms_vector,forms_vector_chat,forms_vector_ingest}.rs`

## Amaç
Kod editöründe yapılan pencere yerleşimi, punto büyütme, sözcük kaydırma, satır numaraları, terminal yüksekliği/açıklığı ve açık klasör ağacı gibi ayarların `Araç Kutusu` ↔ `Kod Editörü` geçişlerinde, çalışma alanı değişiminde veya uygulama yeniden başlatıldığında sıfırlanmasını önlemek; aynı şekilde `Araç Kutusu` ağaç menüsü açılım durumu (`collapsed_groups`), favoriler, aktif sayfa ve panel yerleşiminin kalıcı ve yarış durumuna (race condition) karşı güvenli saklanmasını sağlamak.

## Kapsam
- **Dahil:**
  - `GuiConfig` şemasının `#[serde(default)]` ile geriye dönük uyumlu genişletilmesi (`SavedWindowBounds`, `SavedEditorWorkspace`, Araç Kutusu ve Kod Editörü görünüm/yerleşim alanları).
  - `save_gui_config_to` için mutex + geçici dosya + `rename` ile atomik yazım.
  - `AppShell` merkezli tek doğruluk kaynağı (`saved_config`) ve `ToolkitShellEvent::ConfigChanged` / `EditorShellEvent::ConfigChanged` olayları (çift sahip / eski veri üzerine yazma hatasının giderilmesi).
  - `CodeEditorView` (`editor-split`, `editor-term-split`) ve `MedCliApp` (`main-split`) için kalıcı `Entity<ResizableState>` yönetimi.
  - Uygulama pencere boyut/konum/tam ekran (`WindowBounds`) kaydı ve açılışta geri yüklenmesi.
  - `MedCliApp::from_startup_data` içinde kaydedilen `dark_mode` değerinin OS temasıyla ezilmesinin düzeltilmesi.
  - Birim testleri, `cargo fmt --check`, `cargo clippy`, `cargo test` ve canlı GUI doğrulaması.
- **Hariç:**
  - Kullanıcı arayüzünde yeni ayar ekranı eklenmesi (tüm ayarlar mevcut kontroller üzerinden otomatik kalıcı olur).

## Adımlar
- [x] 1. Kök nedenlerin tespiti (`use_keyed_state`, eksik `GuiConfig` alanları, `AppShell`/`MedCliApp` çift yazım yarışı).
- [x] 2. `wiki/plans/` planını oluştur, `src/tools/config.rs` şemasını genişlet ve atomik yazım + testleri ekle.
- [x] 3. `main.rs`, `prelude.rs` ve `startup.rs` üzerinde tekil config sahipliğini ve pencere konumu/boyutu kalıcılığını kur.
- [x] 4. `editor_*.rs` üzerinde panel boyutları (`ResizableState`), görünüm ayarları ve çalışma alanı bazlı ağaç/sekme durumunu kalıcı yap.
- [x] 5. `app.rs`, `app_actions.rs`, `ui_sidebar.rs`, `ui_header.rs`, `ui_root.rs` ve `forms_vector*.rs` üzerinde Araç Kutusu ağaç menüsü, favoriler, yerleşim ve `main-split` kalıcılığını tamamla.
- [x] 6. `cargo fmt --check`, `cargo check --workspace`, `cargo test -p zez`, `cargo clippy -p zez --all-targets -- -D warnings`, `cargo build -p zez-gui` ve canlı GUI duman testi ile doğrula.
- [x] 7. `wiki/log.md` ve `wiki/index.md` dosyalarını güncelle.

## Kararlar & Notlar
- `GuiConfig` içindeki yeni alanların tümü `#[serde(default)]` ve çoğunlukla `Option<T>`/`BTreeMap` olarak eklendi; mevcut `gui_state.json` dosyaları sorunsuz yüklenir.
- `AppShell`, `MedCliApp` ve `CodeEditorView` içindeki durum değişikliklerini olay yüküyle (snapshot) alarak birleştirir; böylece GPUI re-entrant borrow (`0xc000041d`) riski olmadan ve eski veri üzerine yazılmadan tek dosyaya atomik kayıt yapılır.
- Çalışma alanı değiştirildiğinde (`set_root_dir`) genel editör görünüm ayarları (`font_size`, `word_wrap`, `show_line_numbers`, `show_hidden`, `ignore_noisy_dirs`, panel boyutları) korunur; her klasörün kendi `expanded_dirs`, `open_files` ve `active_file` kaydı `editor_workspaces` altında saklanır.

## Doğrulama
- [x] `cargo check --workspace` (0 hata, 0 uyarı)
- [x] `cargo test -p zez` (60/60 geçti — `test_legacy_config_defaults` ve `test_atomic_save_and_roundtrip` dahil)
- [x] `cargo clippy -p zez --all-targets -- -D warnings` (0 uyarı)
- [x] `cargo fmt --check` (temiz)
- [x] `cargo build -p zez-gui` (0 hata, 0 uyarı)
- [x] İzole `smoke_test.ps1` çift açılış doğrulaması: `Araç Kutusu` favori + düzen + `Kod Editörü` `15px` + `Sığdır` + `#` + `.*` + `Terminal` ayarları mod geçişlerinde ve yeniden başlatmada eksiksiz korundu (`[RESULT] PASS`, `ERR_LEN=0`, görsel doğrulama tamamlandı).

## Sonuç
Tüm görünüm, pencere/panel yerleşimi ve Araç Kutusu ağaç menüsü/favori ayarları `AppShell` merkezli tekil ve atomik yapılandırma kaydına taşındı. Özet [log.md](../log.md) dosyasına eklendi.
