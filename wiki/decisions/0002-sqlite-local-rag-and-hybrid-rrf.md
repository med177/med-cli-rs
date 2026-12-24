# ADR 0002: Sunucusuz Yerel SQLite RAG ve Hibrit RRF Arama

- **Durum:** Kabul edildi
- **Tarih:** 2026-12-24

## Bağlam
Mevcut Vektör DB/RAG akışı yalnızca Qdrant sunucusu çalışırken kullanılabiliyordu ve sadece düz metin dosyaları destekliyordu.

## Karar
- Qdrant REST istemcisi korunur; ek olarak `rusqlite` (`bundled` feature) ile sunucusuz `LocalVectorDb` (`src/tools/vector_roadmap.rs`) eklenir.
- Arama tarafında BM25 puanlaması ile (varsa) vektör kosinüs benzerliği **Reciprocal Rank Fusion (RRF)** ile birleştirilir ve hafif kelime/ifade tabanlı yerel reranker uygulanır.
- Belge metin çıkarma PDF (`lopdf`), DOCX (`zip` + XML temizleme) ve HTML destekler.

## Sonuçlar
- Kullanıcı Qdrant veya Ollama kurmadan bile yerel dosyalar üzerinde hızlı BM25/hibrit arama yapabilir.
- Tek ikili dağıtım avantajı `bundled` SQLite sayesinde korunur (harici `.dll`/`.so` gerekmez).
