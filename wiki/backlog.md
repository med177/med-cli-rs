# Backlog & Teknik Borçlar

Henüz aktif plana alınmamış fikirler ve bilinen iyileştirme alanları burada tutulur. Bir maddeye başlanacağı zaman `wiki/plans/YYYY-MM-DD-konu.md` dosyası açılır ve buradan linklenir.

## Teknik Borçlar
- [x] `cargo fmt` tüm eski dosyalarda kontrol edilip CI'ın `cargo fmt --check` adımının yeşil olduğundan emin olunmalı. (`2026-12-24`)
- [x] `crates/zez-gui/src/forms_vector.rs` (~2.100 satır) gerekirse sohbet / ingest / yönetim olarak 3 dosyaya bölünebilir. (`2026-12-24`)
- [x] `crates/zez-gui/src/forms_roadmap.rs` içindeki 21 sayfa şu an ortak `RoadmapState` alanlarını paylaşıyor; sayfa bazlı bağımsız girdi durumuna geçirilebilir. (`2026-12-24`)
- [x] `crates/zez-gui/src/ui_header.rs` içindeki ön ayar (`presets`) kaydetme/yükleme özelliği eski formların (`Request`, `Hash`, `VectorChat` vb.) alanlarını da kapsayacak şekilde genişletilebilir. (`2026-12-24`)
- [x] `crates/zez-gui/src/tray.rs` menü metinleri `Lang` (`TUR`/`ENG`) ayarına göre güncellenebilir. (`2026-12-24`)
- [x] CI içinde `wiki/` içi kırık göreli Markdown linklerini kontrol eden küçük bir adım eklenebilir. (`2026-12-24`)

## Yeni Özellik Fikirleri
- [x] `zez` eklenti deposu / dizini için örnek bir `.wasm` eklenti şablonu (`plugin init-wasm`). (`2026-12-24`)
- [x] `pipe` komutu için kayıtlı YAML/JSON iş akışı dosyalarını çalıştırma (`zez pipe --workflow dosya.json`). (`2026-12-24`)
- [x] Yerel SQLite RAG (`LocalVectorDb`) için toplu klasör indeksleme (`local-ingest-dir`). (`2026-12-24`)
- [ ] `v0.2.0` etiketiyle ilk tam Windows/Linux/macOS CLI + GUI release doğrulaması (`Cargo.toml` sürümleri `0.2.0` olarak hazırlandı; tag push onayı bekleniyor).
