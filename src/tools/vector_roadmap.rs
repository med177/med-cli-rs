//! Vektör DB & RAG yol haritası:
//! - BM25 + vektör hibrit arama (RRF fusion) ve kelime tabanlı reranker
//! - PDF, DOCX, HTML metin çıkarma
//! - Sunucusuz yerel SQLite vektör veritabanı backend'i (`LocalVectorDb`)
//! - Sohbet geçmişi destekli RAG soruları

use anyhow::{anyhow, bail, Context, Result};
use ignore::WalkBuilder;
use regex::Regex;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;
use zip::ZipArchive;

use crate::tools::files_roadmap::run_pdf_extract_text;
use crate::tools::vector::{
    chat_complete, chat_complete_stream, chunk_text_structured, cosine_similarity, embed_texts,
    rag_build_context, ChatConfig, ChatMessage, EmbeddingConfig, RagAnswer, RagSourceHit,
    SourceSummary,
};

// =========================================================================
// 1. Zengin belge metin çıkarma (PDF, DOCX, HTML, düz metin)
// =========================================================================

/// Uzantıya göre dosyadan temiz UTF-8 metin çıkarır (`.pdf`, `.docx`, `.html`/`.htm`, diğer metin).
pub fn extract_document_text(path: &Path) -> Result<String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "pdf" => run_pdf_extract_text(path),
        "docx" => extract_docx_text(path),
        "html" | "htm" => {
            let raw = fs::read_to_string(path)?;
            Ok(strip_html_to_text(&raw))
        }
        _ => fs::read_to_string(path)
            .with_context(|| format!("Metin dosyası okunamadı: {}", path.display())),
    }
}

/// DOCX (ZIP içindeki `word/document.xml`) dosyasından düz metin çıkarır.
pub fn extract_docx_text(path: &Path) -> Result<String> {
    let file = File::open(path).with_context(|| format!("DOCX açılamadı: {}", path.display()))?;
    let mut archive = ZipArchive::new(file)?;
    let mut doc_xml = archive
        .by_name("word/document.xml")
        .context("DOCX içinde word/document.xml bulunamadı.")?;
    let mut xml = String::new();
    doc_xml.read_to_string(&mut xml)?;
    Ok(strip_xml_with_paragraphs(&xml))
}

fn strip_xml_with_paragraphs(xml: &str) -> String {
    let spaced = xml
        .replace("</w:p>", "\n")
        .replace("<w:br/>", "\n")
        .replace("<w:tab/>", "\t");
    let mut out = String::with_capacity(spaced.len() / 2);
    let mut in_tag = false;
    for ch in spaced.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    decode_basic_entities(&out)
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// HTML etiketlerini ve `<script>`/`<style>` bloklarını temizleyerek metni çıkarır.
pub fn strip_html_to_text(html: &str) -> String {
    let re_script = Regex::new(r"(?is)<(script|style)[^>]*>.*?</(script|style)>").ok();
    let cleaned = match re_script {
        Some(re) => re.replace_all(html, " ").into_owned(),
        None => html.to_string(),
    };
    let with_breaks = cleaned
        .replace("</p>", "\n")
        .replace("</div>", "\n")
        .replace("<br>", "\n")
        .replace("<br/>", "\n")
        .replace("</li>", "\n")
        .replace("</h1>", "\n")
        .replace("</h2>", "\n")
        .replace("</h3>", "\n");
    let mut out = String::with_capacity(with_breaks.len() / 2);
    let mut in_tag = false;
    for ch in with_breaks.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    decode_basic_entities(&out)
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

fn decode_basic_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ")
}

// =========================================================================
// 2. BM25 + Hibrit Arama (RRF) ve Yeniden Sıralama (Reranker)
// =========================================================================

fn tokenize_bm25(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| t.len() >= 2)
        .map(|t| t.to_string())
        .collect()
}

/// Belgeler üzerinde BM25 puanlaması hesaplar (her belge için `(index, score)` döner).
pub fn bm25_scores(query: &str, docs: &[&str]) -> Vec<f32> {
    let q_terms = tokenize_bm25(query);
    let n = docs.len();
    if n == 0 || q_terms.is_empty() {
        return vec![0.0; n];
    }
    let tokenized: Vec<Vec<String>> = docs.iter().map(|d| tokenize_bm25(d)).collect();
    let avgdl = (tokenized.iter().map(|t| t.len()).sum::<usize>() as f32 / n as f32).max(1.0);
    let k1 = 1.5f32;
    let b = 0.75f32;

    let mut df: HashMap<String, usize> = HashMap::new();
    for doc_tokens in &tokenized {
        let uniq: HashSet<&String> = doc_tokens.iter().collect();
        for tok in uniq {
            *df.entry(tok.clone()).or_insert(0) += 1;
        }
    }

    let mut scores = Vec::with_capacity(n);
    for doc_tokens in &tokenized {
        let dl = doc_tokens.len() as f32;
        let mut tf_map: HashMap<&str, usize> = HashMap::new();
        for tok in doc_tokens {
            *tf_map.entry(tok.as_str()).or_insert(0) += 1;
        }
        let mut s = 0.0f32;
        for qt in &q_terms {
            let tf = *tf_map.get(qt.as_str()).unwrap_or(&0) as f32;
            if tf == 0.0 {
                continue;
            }
            let df_q = *df.get(qt).unwrap_or(&0) as f32;
            let idf = (((n as f32 - df_q + 0.5) / (df_q + 0.5)) + 1.0)
                .ln()
                .max(0.0);
            let denom = tf + k1 * (1.0 - b + b * (dl / avgdl));
            s += idf * ((tf * (k1 + 1.0)) / denom);
        }
        scores.push(s);
    }
    scores
}

/// Reciprocal Rank Fusion (RRF) ile vektör ve BM25 sıralamalarını birleştirir.
pub fn hybrid_rrf_fuse(
    vector_scores: &[f32],
    bm25: &[f32],
    alpha_vector: f32,
    k_rrf: f32,
) -> Vec<(usize, f32)> {
    let n = vector_scores.len().min(bm25.len());
    let mut vec_order: Vec<usize> = (0..n).collect();
    vec_order.sort_by(|&a, &b| {
        vector_scores[b]
            .partial_cmp(&vector_scores[a])
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut bm_order: Vec<usize> = (0..n).collect();
    bm_order.sort_by(|&a, &b| {
        bm25[b]
            .partial_cmp(&bm25[a])
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let mut fused = vec![0.0f32; n];
    let w_v = alpha_vector.clamp(0.0, 1.0);
    let w_b = 1.0 - w_v;
    for (rank, &idx) in vec_order.iter().enumerate() {
        fused[idx] += w_v / (k_rrf + (rank + 1) as f32);
    }
    for (rank, &idx) in bm_order.iter().enumerate() {
        if bm25[idx] > 0.0 {
            fused[idx] += w_b / (k_rrf + (rank + 1) as f32);
        }
    }
    let mut out: Vec<(usize, f32)> = fused.into_iter().enumerate().collect();
    out.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    out
}

/// Aday RAG sonuçlarını sorgu terim örtüşmesi + yoğunluk ile yeniden sıralar (hafif yerel reranker).
pub fn rerank_hits(query: &str, hits: &mut [RagSourceHit]) {
    let q_terms: HashSet<String> = tokenize_bm25(query).into_iter().collect();
    if q_terms.is_empty() {
        return;
    }
    let q_lower = query.to_lowercase();
    for hit in hits.iter_mut() {
        let d_terms: HashSet<String> = tokenize_bm25(&hit.text).into_iter().collect();
        let overlap = q_terms.intersection(&d_terms).count() as f32 / q_terms.len() as f32;
        let exact_bonus = if !q_lower.is_empty() && hit.text.to_lowercase().contains(&q_lower) {
            0.2
        } else {
            0.0
        };
        hit.score = 0.65 * hit.score + 0.35 * overlap + exact_bonus;
    }
    hits.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
}

// =========================================================================
// 3. Yerel SQLite Vektör Veritabanı (Sunucusuz RAG)
// =========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalIngestSummary {
    pub db_path: String,
    pub collection: String,
    pub source: String,
    pub chunks_saved: usize,
}

fn vec_to_blob(v: &[f32]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(v.len() * 4);
    for f in v {
        bytes.extend_from_slice(&f.to_le_bytes());
    }
    bytes
}

fn blob_to_vec(bytes: &[u8]) -> Vec<f32> {
    let (chunks, _) = bytes.as_chunks::<4>();
    chunks.iter().map(|c| f32::from_le_bytes(*c)).collect()
}

pub struct LocalVectorDb {
    conn: Connection,
    path: String,
}

impl LocalVectorDb {
    /// SQLite tabanlı yerel vektör deposunu açar (yoksa oluşturur).
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        let conn = Connection::open(path)
            .with_context(|| format!("SQLite vektör DB açılamadı: {}", path.display()))?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS chunks (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                collection TEXT NOT NULL,
                source TEXT NOT NULL,
                chunk_index INTEGER NOT NULL,
                text TEXT NOT NULL,
                embedding BLOB
            );
            CREATE INDEX IF NOT EXISTS idx_chunks_col ON chunks(collection);
            CREATE INDEX IF NOT EXISTS idx_chunks_src ON chunks(collection, source);",
        )?;
        Ok(Self {
            conn,
            path: path.to_string_lossy().to_string(),
        })
    }

    pub fn db_path(&self) -> &str {
        &self.path
    }

    /// Belgeyi parçalayıp (opsiyonel embedding ile) yerel SQLite tablosuna kaydeder.
    pub fn upsert_chunks(
        &mut self,
        collection: &str,
        source: &str,
        texts: &[String],
        embeddings: Option<&[Vec<f32>]>,
        replace_source: bool,
    ) -> Result<LocalIngestSummary> {
        let col = collection.trim();
        if col.is_empty() {
            bail!("Koleksiyon adı boş olamaz.");
        }
        let tx = self.conn.transaction()?;
        if replace_source {
            tx.execute(
                "DELETE FROM chunks WHERE collection = ?1 AND source = ?2",
                params![col, source],
            )?;
        }
        for (i, text) in texts.iter().enumerate() {
            let blob = embeddings.and_then(|es| es.get(i)).map(|v| vec_to_blob(v));
            tx.execute(
                "INSERT INTO chunks (collection, source, chunk_index, text, embedding) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![col, source, i as i64, text, blob],
            )?;
        }
        tx.commit()?;
        Ok(LocalIngestSummary {
            db_path: self.path.clone(),
            collection: col.to_string(),
            source: source.to_string(),
            chunks_saved: texts.len(),
        })
    }

    /// Koleksiyondaki kaynak özetlerini döndürür.
    pub fn list_sources(&self, collection: &str) -> Result<Vec<SourceSummary>> {
        let mut stmt = self.conn.prepare(
            "SELECT source, COUNT(*) FROM chunks WHERE collection = ?1 GROUP BY source ORDER BY source",
        )?;
        let rows = stmt.query_map(params![collection.trim()], |row| {
            Ok(SourceSummary {
                source: row.get(0)?,
                chunk_count: row.get::<_, i64>(1)? as usize,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    /// Belirli bir kaynağa ait tüm parçaları siler.
    pub fn delete_source(&self, collection: &str, source: &str) -> Result<usize> {
        let affected = self.conn.execute(
            "DELETE FROM chunks WHERE collection = ?1 AND source = ?2",
            params![collection.trim(), source],
        )?;
        Ok(affected)
    }

    /// Hibrit arama (BM25 + varsa vektör cosine + RRF fusion + isteğe bağlı rerank).
    pub fn search_hybrid(
        &self,
        collection: &str,
        query: &str,
        query_vec: Option<&[f32]>,
        limit: usize,
        alpha_vector: f32,
        rerank: bool,
    ) -> Result<Vec<RagSourceHit>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, source, chunk_index, text, embedding FROM chunks WHERE collection = ?1",
        )?;
        struct RowData {
            id: i64,
            source: String,
            chunk_index: usize,
            text: String,
            vec: Option<Vec<f32>>,
        }
        let rows: Vec<RowData> = stmt
            .query_map(params![collection.trim()], |r| {
                let blob: Option<Vec<u8>> = r.get(4)?;
                Ok(RowData {
                    id: r.get(0)?,
                    source: r.get(1)?,
                    chunk_index: r.get::<_, i64>(2)? as usize,
                    text: r.get(3)?,
                    vec: blob.map(|b| blob_to_vec(&b)),
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        if rows.is_empty() {
            return Ok(Vec::new());
        }
        let doc_refs: Vec<&str> = rows.iter().map(|r| r.text.as_str()).collect();
        let bm = bm25_scores(query, &doc_refs);

        let ranked: Vec<(usize, f32)> = if let Some(qv) = query_vec {
            let vscores: Vec<f32> = rows
                .iter()
                .map(|r| {
                    r.vec
                        .as_deref()
                        .and_then(|v| cosine_similarity(qv, v).ok())
                        .unwrap_or(0.0)
                })
                .collect();
            hybrid_rrf_fuse(&vscores, &bm, alpha_vector, 60.0)
        } else {
            let mut out: Vec<(usize, f32)> = bm.into_iter().enumerate().collect();
            out.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
            out
        };

        let fetch_k = (limit.max(1) * 3).min(ranked.len());
        let mut hits: Vec<RagSourceHit> = ranked
            .into_iter()
            .take(fetch_k)
            .filter(|&(_, sc)| sc > 0.0)
            .enumerate()
            .map(|(rank_idx, (idx, sc))| {
                let r = &rows[idx];
                RagSourceHit {
                    rank: rank_idx + 1,
                    id: r.id.to_string(),
                    score: sc,
                    source: r.source.clone(),
                    chunk_index: Some(r.chunk_index as u64),
                    heading: None,
                    text: r.text.clone(),
                }
            })
            .collect();

        if rerank {
            rerank_hits(query, &mut hits);
        }
        hits.truncate(limit.max(1));
        for (i, h) in hits.iter_mut().enumerate() {
            h.rank = i + 1;
        }
        Ok(hits)
    }
}

/// Dosyayı (PDF/DOCX/HTML/metin) parçalayıp yerel SQLite vektör DB'ye yükler.
pub async fn local_rag_ingest_file(
    db_path: &Path,
    collection: &str,
    file_path: &Path,
    chunk_size: usize,
    overlap: usize,
    embed_cfg: Option<&EmbeddingConfig>,
    replace_source: bool,
) -> Result<LocalIngestSummary> {
    let content = extract_document_text(file_path)?;
    let source = file_path
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| file_path.to_string_lossy().to_string());
    let chunks = chunk_text_structured(&content, chunk_size, overlap, Some(&source))?;
    let texts: Vec<String> = chunks.into_iter().map(|c| c.text).collect();
    if texts.is_empty() {
        bail!("Dosyadan çıkarılan metin boş: {}", file_path.display());
    }
    let embeddings = match embed_cfg {
        Some(cfg) => Some(embed_texts(cfg, &texts).await?),
        None => None,
    };
    let mut db = LocalVectorDb::open(db_path)?;
    db.upsert_chunks(
        collection,
        &source,
        &texts,
        embeddings.as_deref(),
        replace_source,
    )
}

/// Yerel SQLite RAG toplu klasör indeksleme raporu.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalDirIngestSummary {
    pub db_path: String,
    pub collection: String,
    pub root_dir: String,
    pub files_scanned: usize,
    pub files_indexed: usize,
    pub files_skipped: usize,
    pub total_chunks: usize,
    pub skipped_notes: Vec<String>,
}

/// Bir klasördeki desteklenen belgeleri (`.gitignore` uyumlu) yerel SQLite vektör DB'ye toplu yükler.
#[allow(clippy::too_many_arguments)]
pub async fn local_rag_ingest_dir(
    db_path: &Path,
    collection: &str,
    dir_path: &Path,
    extensions: &str,
    chunk_size: usize,
    overlap: usize,
    embed_cfg: Option<&EmbeddingConfig>,
    replace_source: bool,
) -> Result<LocalDirIngestSummary> {
    if !dir_path.is_dir() {
        bail!("İndekslenecek klasör bulunamadı: {}", dir_path.display());
    }
    let allowed: HashSet<String> = extensions
        .split(',')
        .map(|s| s.trim().trim_start_matches('.').to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .collect();

    let mut files = Vec::new();
    let walker = WalkBuilder::new(dir_path)
        .hidden(true)
        .git_ignore(true)
        .git_global(true)
        .build();
    for entry in walker.flatten() {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        if !allowed.is_empty() {
            let ext = p
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if !allowed.contains(&ext) {
                continue;
            }
        }
        files.push(p.to_path_buf());
    }
    files.sort();

    let mut files_indexed = 0usize;
    let mut files_skipped = 0usize;
    let mut total_chunks = 0usize;
    let mut skipped_notes = Vec::new();
    let mut db = LocalVectorDb::open(db_path)?;

    for file in &files {
        let rel_source = file
            .strip_prefix(dir_path)
            .unwrap_or(file)
            .to_string_lossy()
            .replace('\\', "/");
        let content = match extract_document_text(file) {
            Ok(c) => c,
            Err(e) => {
                files_skipped += 1;
                skipped_notes.push(format!("{}: {}", rel_source, e));
                continue;
            }
        };
        let chunks = match chunk_text_structured(&content, chunk_size, overlap, Some(&rel_source)) {
            Ok(c) => c,
            Err(e) => {
                files_skipped += 1;
                skipped_notes.push(format!("{}: {}", rel_source, e));
                continue;
            }
        };
        let texts: Vec<String> = chunks.into_iter().map(|c| c.text).collect();
        if texts.is_empty() {
            files_skipped += 1;
            skipped_notes.push(format!("{}: boş içerik", rel_source));
            continue;
        }
        let embeddings = match embed_cfg {
            Some(cfg) => Some(embed_texts(cfg, &texts).await?),
            None => None,
        };
        let saved = db.upsert_chunks(
            collection,
            &rel_source,
            &texts,
            embeddings.as_deref(),
            replace_source,
        )?;
        files_indexed += 1;
        total_chunks += saved.chunks_saved;
    }

    Ok(LocalDirIngestSummary {
        db_path: db.db_path().to_string(),
        collection: collection.trim().to_string(),
        root_dir: dir_path.to_string_lossy().to_string(),
        files_scanned: files.len(),
        files_indexed,
        files_skipped,
        total_chunks,
        skipped_notes,
    })
}

/// Yerel SQLite RAG sorusu (sohbet geçmişi + opsiyonel streaming + hibrit BM25/vektör arama).
#[allow(clippy::too_many_arguments)]
pub async fn local_rag_ask<F>(
    db_path: &Path,
    collection: &str,
    question: &str,
    limit: usize,
    alpha_vector: f32,
    rerank: bool,
    embed_cfg: Option<&EmbeddingConfig>,
    chat_cfg: Option<&ChatConfig>,
    history: &[ChatMessage],
    mut on_delta: Option<F>,
) -> Result<RagAnswer>
where
    F: FnMut(&str) + Send,
{
    let q_vec = match embed_cfg {
        Some(cfg) => embed_texts(cfg, &[question.to_string()])
            .await?
            .into_iter()
            .next(),
        None => None,
    };
    let db = LocalVectorDb::open(db_path)?;
    let hits = db.search_hybrid(
        collection,
        question,
        q_vec.as_deref(),
        limit,
        alpha_vector,
        rerank,
    )?;
    let context = rag_build_context(&hits);

    let started = std::time::Instant::now();
    let (answer, model) = if let Some(ccfg) = chat_cfg {
        let mut messages = vec![ChatMessage {
            role: "system".to_string(),
            content: "Verilen bağlam parçalarına dayanarak Türkçe, kısa ve net yanıt ver."
                .to_string(),
        }];
        messages.extend(history.iter().cloned());
        messages.push(ChatMessage {
            role: "user".to_string(),
            content: format!("Bağlam:\n{}\n\nSoru: {}", context, question),
        });
        let text = if let Some(ref mut cb) = on_delta {
            chat_complete_stream(ccfg, &messages, |delta| cb(delta)).await?
        } else {
            chat_complete(ccfg, &messages).await?
        };
        (text, Some(ccfg.model.clone()))
    } else {
        (context.clone(), None)
    };

    Ok(RagAnswer {
        question: question.to_string(),
        answer,
        context_markdown: context,
        model,
        elapsed_ms: started.elapsed().as_millis(),
        hits,
    })
}

/// Sohbet geçmişli RAG için JSON dizisinden (`[{"role":"user","content":"..."}]`) mesajları yükler.
pub fn parse_chat_history(raw: &str) -> Result<Vec<ChatMessage>> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    serde_json::from_str::<Vec<ChatMessage>>(trimmed)
        .map_err(|e| anyhow!("Sohbet geçmişi JSON geçersiz: {}", e))
}
