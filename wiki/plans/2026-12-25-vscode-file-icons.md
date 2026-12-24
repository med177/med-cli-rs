# VS Code Material Icon Theme Desteği (Dosya Ağacı İkonları)

- **Durum:** `tamamlandı` (derleme/canlı ekran görüntüsü testi açık `zez-gui.exe` kapatıldığında yapılacak)
- **Tarih:** 2026-12-25

## Amaç
Kod editörünün sol dosya ağacında (`DOSYALAR`) dosya türüne, tam dosya adına ve dizin adına (açık/kapalı) göre renkli ikonlar göstermek. Kullanıcının sisteminde kurulu VS Code eklentisini (`pkief.material-icon-theme` öncelikli) doğrudan okuyarak orijinal SVG ikonlarını `gpui::img` ile çizmek; tema kurulu değilse yerleşik monochrome ikonlara düşmek.

## Kapsam
- `src/tools/editor_icons.rs` — VS Code `contributes.iconThemes` keşfi, JSON ayrıştırıcı ve dosya/dizin eşleştirici (`VsCodeIconTheme`).
- `src/tools/mod.rs` & `src/lib.rs` — modül kaydı ve re-export.
- `crates/zez-gui/src/editor_view.rs` — `CodeEditorView` içine `icon_theme` alanı.
- `crates/zez-gui/src/editor_tree.rs` — satır bazlı hizalı chevron + SVG / fallback ikon çizimi.

## Doğrulama Planı
- `cargo test -p zez` (yeni `editor_icons` birim testi dahil)
- `cargo fmt --check`
- `cargo build -p zez-gui`
- `smoke_test.ps1` + ekran görüntüsü görsel kontrolü
