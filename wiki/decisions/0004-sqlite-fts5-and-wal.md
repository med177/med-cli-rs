# ADR 0004: Yerel SQLite RAG için WAL, FTS5 ve Sıfır-Tahsis Cosine Taraması

- **Durum:** Kabul edildi
- **Tarih:** 2026-12-26

## Bağlam
`LocalVectorDb` (`src/tools/vector_roadmap.rs`) önceki halinde varsayılan SQLite journal modunda çalışıyor, `search_hybrid` her sorguda koleksiyonun tüm satırlarını (metin + BLOB) belleğe çekip her embedding için `Vec<f32>` tahsis ediyor ve BM25 puanlamasını Rust tarafında tüm belgeleri yeniden tokenize ederek hesaplıyordu. Ayrıca `local_rag_ingest_dir` dosya başına ayrı embedding isteği ve ayrı SQLite transaction açıyordu.

## Karar
- `LocalVectorDb::open` sırasında `PRAGMA journal_mode = WAL;`, `PRAGMA synchronous = NORMAL;`, `PRAGMA temp_store = MEMORY;` ve `PRAGMA cache_size = -16000;` etkinleştirilir.
- Metin araması için harici içerikli SQLite FTS5 sanal tablosu (`chunks_fts`, `content='chunks'`, `content_rowid='id'`, `tokenize='unicode61'`) ve `AFTER INSERT`/`DELETE`/`UPDATE` trigger'ları eklenir. Eski veritabanlarında `chunks_fts` yoksa açılışta tek seferlik `rebuild` çalıştırılır.
- Hibrit aramada (`search_hybrid`):
  1. FTS5 `bm25(chunks_fts)` yalnızca aday `id` ve skorlarını döndürür (BM25 ön-elemesi).
  2. Vektör taraması yalnızca `id` ve `embedding` sütunlarını çeker; `ValueRef::Blob` üzerinden `Vec<f32>`/`Vec<u8>` tahsisi olmadan doğrudan `cosine_similarity_le_bytes` hesaplanır.
  3. RRF birleştirmesi sonrası `text` sütunu yalnızca seçilen top-`fetch_k` satırlar için okunur.
- `upsert_chunks` `prepare_cached` kullanır; `local_rag_ingest_dir` parçaları dosyalar arası 48'lik batch'ler halinde embed edip tek bir transaction içinde yazar.

## Sonuçlar
- 5.000+ chunk'lı koleksiyonlarda hibrit arama süresi ve bellek baskısı belirgin şekilde azalır; SQLite tek ikili (`bundled`) dağıtım özelliği korunur.
- Disk üzerinde geçici `-wal` / `-shm` dosyaları oluşabilir; bu durum SQLite WAL modunun beklenen davranışıdır.
- Mevcut `chunks` şeması korunur; eski `.db` dosyaları açılışta geriye dönük uyumlu olarak FTS5'e migrate edilir.
