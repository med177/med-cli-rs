# Vektör DB & RAG

**Kaynaklar:** `src/tools/{vector,vector_roadmap}.rs` | **CLI:** `src/cli/vector.rs` | **GUI:** `forms_vector.rs`, `forms_vector_chat.rs`, `forms_vector_ingest.rs`, `forms_roadmap.rs` (4 sayfa: Chat, Ingest, Manage, Local RAG).

## Qdrant Backend
- Koleksiyon & nokta yönetimi: `collections`, `info`, `create`, `delete-collection`, `upsert`, `get`, `scroll`, `delete-points`.
- İndeksleme & RAG: `chunk`, `embed`, `ingest`, `ingest-dir`, `sources`, `delete-source`, `models`, `search`, `ask`.
- Ayarlar `GuiConfig.vector` içinde saklanır; API anahtarları diske yazılmaz.

## Yerel SQLite Backend (`LocalVectorDb`)
- Sunucu gerektirmez (`rusqlite` bundled; `WAL` + `synchronous=NORMAL` + `temp_store=MEMORY` + `cache_size=-16000`).
- Komutlar: `local-ingest`, `local-ingest-dir` (`.gitignore` uyumlu toplu klasör indeksleme, dosyalar arası 48'lik batch embedding ve tek transaction yazım), `local-ask`, `local-sources`, `local-delete-source`.
- Zengin belge metin çıkarma: **PDF**, **DOCX**, **HTML** (`OnceLock<Regex>`), düz metin.
- Arama: **SQLite FTS5 (`chunks_fts`) BM25 aday ön-elemesi + sıfır-tahsis `cosine_similarity_le_bytes` + RRF fusion** hibrit sıralama, geç metin yükleme ve yerel reranker.
- Sohbet: `--history-json` ile sohbet geçmişi ve `--stream` ile NDJSON akışı.

İlgili kararlar: [0002-sqlite-local-rag-and-hybrid-rrf.md](../decisions/0002-sqlite-local-rag-and-hybrid-rrf.md), [0004-sqlite-fts5-and-wal.md](../decisions/0004-sqlite-fts5-and-wal.md)
