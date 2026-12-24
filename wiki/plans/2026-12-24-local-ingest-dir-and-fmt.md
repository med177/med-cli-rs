# Plan: Yerel SQLite RAG Toplu Klasör İndeksleme (`local-ingest-dir`) ve `cargo fmt` Uyumu

- **Durum:** `tamamlandı`
- **Tarih:** 2026-12-24
- **Dal / Commit:** `main` (devam eden çalışma)
- **Etkilenen Alanlar:** `src/tools/vector_roadmap.rs`, `src/lib.rs`, `src/cli/vector.rs`, `crates/zez-gui/src/forms_roadmap.rs`, `tests/roadmap_core.rs`, `tests/cli_integration.rs`, tüm `.rs` dosyaları (`cargo fmt`)

## Amaç
`wiki/backlog.md` içindeki iki öncelikli maddeyi kapatmak:
1. Sunucusuz yerel SQLite vektör veritabanına (`LocalVectorDb`) tek tek dosya yerine bir klasördeki tüm desteklenen belgeleri (PDF, DOCX, HTML, MD, TXT, kod dosyaları vb.) `.gitignore` kurallarına saygı göstererek toplu indekslemek (`local-ingest-dir`).
2. Tüm workspace için `cargo fmt` çalıştırarak `.github/workflows/ci.yml` içindeki `cargo fmt --check` adımının yeşil geçmesini sağlamak.

## Kapsam
- **Dahil:** `LocalDirIngestSummary`, `local_rag_ingest_dir` (çekirdek), `src/lib.rs` export, `zez vector local-ingest-dir` CLI alt komutu, GUI `LocalRag` sayfasında klasör indeksleme butonu, birim ve CLI entegrasyon testleri, `cargo fmt --all`.
- **Hariç:** Mevcut Qdrant `ingest-dir` davranışında değişiklik.

## Adımlar
- [x] 1. `src/tools/vector_roadmap.rs` içine `LocalDirIngestSummary` ve `local_rag_ingest_dir` ekle (`ignore::WalkBuilder` ile `.gitignore` uyumlu tarama).
- [x] 2. `src/lib.rs` dışa aktarımını güncelle.
- [x] 3. `src/cli/vector.rs` içine `LocalIngestDir` alt komutunu ekle (`--json` ile `emit_data`).
- [x] 4. `crates/zez-gui/src/forms_roadmap.rs` içindeki `form_local_rag` formuna "Klasör İndeksle" butonu ekle.
- [x] 5. `tests/roadmap_core.rs` ve `tests/cli_integration.rs` testlerini ekle.
- [x] 6. `cargo fmt --all` çalıştır ve tüm doğrulama komutlarını koştur.
- [x] 7. Wiki (`log.md`, `backlog.md`, `tools/rag.md`, `index.md`, bu plan) güncellemesi ve commit/push.

## Kararlar & Notlar
- Klasör taramasında mevcut bağımlılık `ignore::WalkBuilder` kullanılır; `.gitignore` ve gizli dosyalar varsayılan olarak atlanır.
- Tek bir dosya okunamaz/boşsa işlem durmaz; `files_skipped` sayacı artırılarak `skipped_notes` listesine Türkçe not düşülür.

## Doğrulama
- [x] `cargo fmt --check` → 0 fark.
- [x] `cargo test -p zez` → 48/48 geçti (31 birim + 7 CLI entegrasyon + 10 çekirdek).
- [x] `cargo clippy -p zez --all-targets -- -D warnings` → 0 hata, 0 uyarı.
- [x] `cargo check --workspace` → 0 hata, 0 uyarı.

## Sonuç
İki backlog maddesi de kapatıldı; özet kayıt [log.md](../log.md) içine eklendi.
