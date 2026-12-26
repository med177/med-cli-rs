//! Vektör DB & RAG yol haritası:
//! - BM25 + vektör hibrit arama (RRF fusion) ve kelime tabanlı reranker
//! - PDF, DOCX, HTML metin çıkarma
//! - Sunucusuz yerel SQLite vektör veritabanı backend'i (`LocalVectorDb`)
//! - Sohbet geçmişi destekli RAG soruları

use anyhow::{anyhow, bail, Context, Result};
use ignore::WalkBuilder;
use regex::Regex;
use rusqlite::{params, params_from_iter, Connection};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;
use std::sync::OnceLock;
use zip::ZipArchive;

use crate::tools::files_roadmap::run_pdf_extract_text;
use crate::tools::vector::{
    chat_complete, chat_complete_stream, chunk_text_structured, embed_texts, rag_build_context,
    ChatConfig, ChatMessage, EmbeddingConfig, RagAnswer, RagSourceHit, SourceSummary,
};

const EMBED_BATCH_SIZE: usize = 48;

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
    static RE_SCRIPT_STYLE: OnceLock<Option<Regex>> = OnceLock::new();
    let cleaned: Cow<'_, str> = match RE_SCRIPT_STYLE
        .get_or_init(|| Regex::new(r"(?is)<(script|style)[^>]*>.*?</(script|style)>").ok())
    {
        Some(re) => re.replace_all(html, " "),
        None => Cow::Borrowed(html),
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

fn write_vec_to_blob_buf(v: &[f32], buf: &mut Vec<u8>) {
    buf.clear();
    buf.reserve(v.len() * 4);
    for f in v {
        buf.extend_from_slice(&f.to_le_bytes());
    }
}

/// Little-endian `f32` bayt dilimi üzerinde tahsis yapmadan cosine benzerliği hesaplar.
pub fn cosine_similarity_le_bytes(query: &[f32], blob: &[u8]) -> Option<f32> {
    if query.is_empty() || blob.len() != query.len() * 4 {
        return None;
    }
    let norm_sq = query
        .iter()
        .map(|&x| {
            let xf = x as f64;
            xf * xf
        })
        .sum::<f64>();
    if norm_sq == 0.0 {
        return Some(0.0);
    }
    cosine_similarity_le_bytes_with_norm(query, norm_sq.sqrt(), blob)
}

fn cosine_similarity_le_bytes_with_norm(query: &[f32], norm_q: f64, blob: &[u8]) -> Option<f32> {
    if query.is_empty() || norm_q == 0.0 || blob.len() != query.len() * 4 {
        return None;
    }
    let (chunks, _) = blob.as_chunks::<4>();
    let mut dot = 0.0f64;
    let mut norm_b_sq = 0.0f64;
    for (&q, c) in query.iter().zip(chunks.iter()) {
        let qf = q as f64;
        let bf = f32::from_le_bytes(*c) as f64;
        dot += qf * bf;
        norm_b_sq += bf * bf;
    }
    if norm_b_sq == 0.0 {
        return Some(0.0);
    }
    Some((dot / (norm_q * norm_b_sq.sqrt())) as f32)
}

fn build_fts5_match_query(query: &str) -> String {
    let mut seen = HashSet::new();
    let mut terms = Vec::new();
    for raw in query.split(|c: char| !c.is_alphanumeric()) {
        if raw.chars().count() < 2 {
            continue;
        }
        let dedup_key = raw.to_lowercase();
        if seen.insert(dedup_key) {
            terms.push(format!("\"{}\"", raw.replace('"', "\"\"")));
        }
    }
    terms.join(" OR ")
}

pub struct LocalVectorDb {
    conn: Connection,
    path: String,
}

impl LocalVectorDb {
    /// SQLite tabanlı yerel vektör deposunu açar (yoksa oluşturur; WAL ve FTS5 etkinleştirilir).
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        let conn = Connection::open(path)
            .with_context(|| format!("SQLite vektör DB açılamadı: {}", path.display()))?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;
            PRAGMA temp_store = MEMORY;
            PRAGMA cache_size = -16000;",
        )?;

        let fts_existed: i64 = conn.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='chunks_fts'",
            [],
            |r| r.get(0),
        )?;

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
            CREATE INDEX IF NOT EXISTS idx_chunks_src ON chunks(collection, source);
            CREATE VIRTUAL TABLE IF NOT EXISTS chunks_fts USING fts5(
                text,
                content='chunks',
                content_rowid='id',
                tokenize='unicode61'
            );
            CREATE TRIGGER IF NOT EXISTS chunks_ai AFTER INSERT ON chunks BEGIN
                INSERT INTO chunks_fts(rowid, text) VALUES (new.id, new.text);
            END;
            CREATE TRIGGER IF NOT EXISTS chunks_ad AFTER DELETE ON chunks BEGIN
                INSERT INTO chunks_fts(chunks_fts, rowid, text) VALUES('delete', old.id, old.text);
            END;
            CREATE TRIGGER IF NOT EXISTS chunks_au AFTER UPDATE ON chunks BEGIN
                INSERT INTO chunks_fts(chunks_fts, rowid, text) VALUES('delete', old.id, old.text);
                INSERT INTO chunks_fts(rowid, text) VALUES (new.id, new.text);
            END;",
        )?;

        // Önceden oluşturulmuş DB'lerde `chunks_fts` yeni açıldıysa mevcut satırları tek seferde indeksle.
        if fts_existed == 0 {
            let existing_rows: i64 =
                conn.query_row("SELECT COUNT(*) FROM chunks", [], |r| r.get(0))?;
            if existing_rows > 0 {
                conn.execute("INSERT INTO chunks_fts(chunks_fts) VALUES('rebuild')", [])?;
            }
        }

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
            let mut del_stmt =
                tx.prepare_cached("DELETE FROM chunks WHERE collection = ?1 AND source = ?2")?;
            del_stmt.execute(params![col, source])?;
        }
        {
            let mut ins_stmt = tx.prepare_cached(
                "INSERT INTO chunks (collection, source, chunk_index, text, embedding) VALUES (?1, ?2, ?3, ?4, ?5)",
            )?;
            let mut blob_buf = Vec::new();
            for (i, text) in texts.iter().enumerate() {
                let blob_opt: Option<&[u8]> = embeddings.and_then(|es| es.get(i)).map(|v| {
                    write_vec_to_blob_buf(v, &mut blob_buf);
                    blob_buf.as_slice()
                });
                ins_stmt.execute(params![col, source, i as i64, text, blob_opt])?;
            }
        }
        tx.commit()?;
        Ok(LocalIngestSummary {
            db_path: self.path.clone(),
            collection: col.to_string(),
            source: source.to_string(),
            chunks_saved: texts.len(),
        })
    }

    /// Birden fazla kaynağın parçalarını tek bir SQLite transaction içinde kaydeder.
    fn upsert_sources_batch(
        &mut self,
        collection: &str,
        entries: &[(String, Vec<String>)],
        embeddings: Option<&[Vec<f32>]>,
        replace_source: bool,
    ) -> Result<usize> {
        let col = collection.trim();
        if col.is_empty() {
            bail!("Koleksiyon adı boş olamaz.");
        }
        let tx = self.conn.transaction()?;
        let mut total_saved = 0usize;
        let mut emb_offset = 0usize;
        let mut blob_buf = Vec::new();

        {
            let mut del_stmt = if replace_source {
                Some(tx.prepare_cached("DELETE FROM chunks WHERE collection = ?1 AND source = ?2")?)
            } else {
                None
            };
            let mut ins_stmt = tx.prepare_cached(
                "INSERT INTO chunks (collection, source, chunk_index, text, embedding) VALUES (?1, ?2, ?3, ?4, ?5)",
            )?;

            for (source, texts) in entries {
                if let Some(ref mut del) = del_stmt {
                    del.execute(params![col, source])?;
                }
                for (i, text) in texts.iter().enumerate() {
                    let blob_opt: Option<&[u8]> =
                        embeddings.and_then(|es| es.get(emb_offset)).map(|v| {
                            write_vec_to_blob_buf(v, &mut blob_buf);
                            blob_buf.as_slice()
                        });
                    ins_stmt.execute(params![col, source, i as i64, text, blob_opt])?;
                    emb_offset += 1;
                    total_saved += 1;
                }
            }
        }

        tx.commit()?;
        Ok(total_saved)
    }

    /// Koleksiyondaki kaynak özetlerini döndürür.
    pub fn list_sources(&self, collection: &str) -> Result<Vec<SourceSummary>> {
        let mut stmt = self.conn.prepare_cached(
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

    /// Hibrit arama (FTS5 BM25 aday ön-elemesi + sıfır-tahsis vektör cosine + RRF + geç metin yükleme).
    pub fn search_hybrid(
        &self,
        collection: &str,
        query: &str,
        query_vec: Option<&[f32]>,
        limit: usize,
        alpha_vector: f32,
        rerank: bool,
    ) -> Result<Vec<RagSourceHit>> {
        let col = collection.trim();
        let top_limit = limit.max(1);
        let fetch_k = top_limit * 3;
        let fts_query = build_fts5_match_query(query);

        // 1. SQLite FTS5 ile BM25 aday ön-elemesi (metin sütunu henüz okunmaz)
        let bm25_cand_limit = if query_vec.is_some() {
            (top_limit * 20).max(200)
        } else {
            fetch_k
        };
        let mut bm25_ranks: Vec<(i64, f32)> = Vec::new();
        if !fts_query.is_empty() {
            let mut stmt = self.conn.prepare_cached(
                "SELECT c.id, -bm25(chunks_fts) AS score
                 FROM chunks_fts
                 JOIN chunks c ON c.id = chunks_fts.rowid
                 WHERE chunks_fts MATCH ?1 AND c.collection = ?2
                 ORDER BY bm25(chunks_fts)
                 LIMIT ?3",
            )?;
            let rows = stmt.query_map(params![fts_query, col, bm25_cand_limit as i64], |r| {
                let id: i64 = r.get(0)?;
                let raw_score: f64 = r.get(1)?;
                Ok((id, (raw_score as f32).max(1e-6)))
            })?;
            for r in rows {
                bm25_ranks.push(r?);
            }
        }

        // 2. Vektör sorgusu varsa BLOB dilimleri üzerinde sıfır-tahsis cosine taraması yap ve RRF uygula
        let selected: Vec<(i64, f32)> = if let Some(qv) = query_vec {
            let vec_cand_limit = (top_limit * 20).max(200);
            let norm_q = qv
                .iter()
                .map(|&x| {
                    let xf = x as f64;
                    xf * xf
                })
                .sum::<f64>()
                .sqrt();

            let mut vec_scores: Vec<(i64, f32)> = Vec::new();
            if norm_q > 0.0 {
                let mut stmt = self.conn.prepare_cached(
                    "SELECT id, embedding FROM chunks WHERE collection = ?1 AND embedding IS NOT NULL",
                )?;
                let mut rows = stmt.query(params![col])?;
                while let Some(row) = rows.next()? {
                    let id: i64 = row.get(0)?;
                    let Some(blob) = row.get_ref(1)?.as_blob_or_null()? else {
                        continue;
                    };
                    if let Some(sc) = cosine_similarity_le_bytes_with_norm(qv, norm_q, blob) {
                        vec_scores.push((id, sc));
                    }
                }
            }

            if vec_scores.len() > vec_cand_limit {
                vec_scores.select_nth_unstable_by(vec_cand_limit, |a, b| {
                    b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal)
                });
                vec_scores.truncate(vec_cand_limit);
            }
            vec_scores.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

            if vec_scores.is_empty() && bm25_ranks.is_empty() {
                return Ok(Vec::new());
            }

            let w_v = alpha_vector.clamp(0.0, 1.0);
            let w_b = 1.0 - w_v;
            let k_rrf = 60.0f32;
            let mut fused: HashMap<i64, f32> =
                HashMap::with_capacity(vec_scores.len() + bm25_ranks.len());
            for (rank, &(id, _)) in vec_scores.iter().enumerate() {
                *fused.entry(id).or_insert(0.0) += w_v / (k_rrf + (rank + 1) as f32);
            }
            for (rank, &(id, bm_score)) in bm25_ranks.iter().enumerate() {
                if bm_score > 0.0 {
                    *fused.entry(id).or_insert(0.0) += w_b / (k_rrf + (rank + 1) as f32);
                }
            }
            let mut out: Vec<(i64, f32)> = fused.into_iter().filter(|&(_, sc)| sc > 0.0).collect();
            if out.len() > fetch_k {
                out.select_nth_unstable_by(fetch_k, |a, b| {
                    b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal)
                });
                out.truncate(fetch_k);
            }
            out.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
            out
        } else {
            bm25_ranks
                .into_iter()
                .filter(|&(_, sc)| sc > 0.0)
                .take(fetch_k)
                .collect()
        };

        if selected.is_empty() {
            return Ok(Vec::new());
        }

        // 3. Metin sütununu yalnızca seçilen top-K satırlar için çek
        let placeholders = std::iter::repeat_n("?", selected.len())
            .collect::<Vec<_>>()
            .join(", ");
        let sql = format!(
            "SELECT id, source, chunk_index, text FROM chunks WHERE id IN ({})",
            placeholders
        );
        let mut fetch_stmt = self.conn.prepare(&sql)?;
        let fetched_rows =
            fetch_stmt.query_map(params_from_iter(selected.iter().map(|(id, _)| *id)), |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, i64>(2)? as usize,
                    r.get::<_, String>(3)?,
                ))
            })?;
        let mut row_map: HashMap<i64, (String, usize, String)> =
            HashMap::with_capacity(selected.len());
        for row in fetched_rows {
            let (id, source, chunk_index, text) = row?;
            row_map.insert(id, (source, chunk_index, text));
        }

        let mut hits = Vec::with_capacity(selected.len());
        for (rank_idx, (id, sc)) in selected.into_iter().enumerate() {
            if let Some((source, chunk_index, text)) = row_map.remove(&id) {
                hits.push(RagSourceHit {
                    rank: rank_idx + 1,
                    id: id.to_string(),
                    score: sc,
                    source,
                    chunk_index: Some(chunk_index as u64),
                    heading: None,
                    text,
                });
            }
        }

        if rerank {
            rerank_hits(query, &mut hits);
        }
        hits.truncate(top_limit);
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
    let mut skipped_notes = Vec::new();
    let mut pending_entries: Vec<(String, Vec<String>)> = Vec::new();
    let mut all_texts_for_embed: Vec<String> = Vec::new();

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
        if embed_cfg.is_some() {
            all_texts_for_embed.extend(texts.iter().cloned());
        }
        pending_entries.push((rel_source, texts));
        files_indexed += 1;
    }

    // Dosyalar arası parçaları toplu batch'ler halinde embed et (32–64 aralığı: 48)
    let all_embeddings: Option<Vec<Vec<f32>>> = if let Some(cfg) = embed_cfg {
        let mut collected = Vec::with_capacity(all_texts_for_embed.len());
        for batch in all_texts_for_embed.chunks(EMBED_BATCH_SIZE) {
            let vecs = embed_texts(cfg, batch).await?;
            collected.extend(vecs);
        }
        Some(collected)
    } else {
        None
    };

    let mut db = LocalVectorDb::open(db_path)?;
    let total_chunks = db.upsert_sources_batch(
        collection,
        &pending_entries,
        all_embeddings.as_deref(),
        replace_source,
    )?;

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
