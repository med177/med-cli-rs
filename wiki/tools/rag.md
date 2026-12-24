# Vektör DB & RAG

**Kaynaklar:** `src/tools/{vector,vector_roadmap}.rs` | **CLI:** `src/cli/vector.rs` | **GUI:** `forms_vector.rs`, `forms_vector_chat.rs`, `forms_vector_ingest.rs`, `forms_roadmap.rs` (4 sayfa: Chat, Ingest, Manage, Local RAG).

## Qdrant Backend
- Koleksiyon & nokta yönetimi: `collections`, `info`, `create`, `delete-collection`, `upsert`, `get`, `scroll`, `delete-points`.
- İndeksleme & RAG: `chunk`, `embed`, `ingest`, `ingest-dir`, `sources`, `delete-source`, `models`, `search`, `ask`.
- Ayarlar `GuiConfig.vector` içinde saklanır; API anahtarları diske yazılmaz.

## Yerel SQLite Backend (`LocalVectorDb`)
- Sunucu gerektirmez (`rusqlite` bundled).
- Komutlar: `local-ingest`, `local-ingest-dir` (`.gitignore` uyumlu toplu klasör indeksleme), `local-ask`, `local-sources`, `local-delete-source`.
- Zengin belge metin çıkarma: **PDF**, **DOCX**, **HTML**, düz metin.
- Arama: **BM25 + vektör (RRF fusion)** hibrit sıralama + yerel reranker.
- Sohbet: `--history-json` ile sohbet geçmişi ve `--stream` ile NDJSON akışı.

İlgili karar: [0002-sqlite-local-rag-and-hybrid-rrf.md](../decisions/0002-sqlite-local-rag-and-hybrid-rrf.md)
