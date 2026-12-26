use anyhow::{anyhow, bail, Context, Result};
use clap::ValueEnum;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub const DEFAULT_QDRANT_URL: &str = "http://localhost:6333";
pub const DEFAULT_EMBEDDING_URL: &str = "http://localhost:11434/v1/embeddings";
pub const DEFAULT_EMBEDDING_MODEL: &str = "bge-m3:latest";
pub const DEFAULT_CHAT_URL: &str = "http://localhost:11434/v1/chat/completions";
pub const DEFAULT_CHAT_MODEL: &str = "qwen2.5:7b";
pub const DEFAULT_INGEST_EXTENSIONS: &str = "md,txt,rs,json,csv,toml,yaml,yml,py,js,ts,html";
const MAX_INGEST_FILE_BYTES: u64 = 2 * 1024 * 1024;

/// Qdrant mesafe (benzerlik) metriği.
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum, Serialize, Deserialize)]
pub enum VectorDistance {
    Cosine,
    Dot,
    Euclid,
    Manhattan,
}

impl VectorDistance {
    pub fn as_qdrant_str(self) -> &'static str {
        match self {
            VectorDistance::Cosine => "Cosine",
            VectorDistance::Dot => "Dot",
            VectorDistance::Euclid => "Euclid",
            VectorDistance::Manhattan => "Manhattan",
        }
    }

    pub fn as_str(self) -> &'static str {
        self.as_qdrant_str()
    }
}

/// Qdrant REST bağlantı ayarları.
#[derive(Clone, Debug)]
pub struct QdrantConfig {
    pub base_url: String,
    pub api_key: Option<String>,
    pub timeout_secs: u64,
}

impl QdrantConfig {
    pub fn new(base_url: impl AsRef<str>, api_key: Option<String>) -> Self {
        let key = api_key
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        Self {
            base_url: normalize_qdrant_url(base_url.as_ref()),
            api_key: key,
            timeout_secs: 30,
        }
    }
}

/// OpenAI uyumlu `/v1/embeddings` REST bağlantı ayarları.
#[derive(Clone, Debug)]
pub struct EmbeddingConfig {
    pub endpoint_url: String,
    pub api_key: Option<String>,
    pub model: String,
    pub timeout_secs: u64,
}

impl EmbeddingConfig {
    pub fn new(
        endpoint_url: impl AsRef<str>,
        model: impl AsRef<str>,
        api_key: Option<String>,
    ) -> Result<Self> {
        let model = model.as_ref().trim().to_string();
        if model.is_empty() {
            bail!("Embedding model adı boş olamaz.");
        }
        let key = api_key
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        Ok(Self {
            endpoint_url: normalize_embeddings_url(endpoint_url.as_ref()),
            api_key: key,
            model,
            timeout_secs: 60,
        })
    }
}

/// Qdrant nokta kimliği: unsigned tamsayı veya UUID/string.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum VectorId {
    Number(u64),
    String(String),
}

impl std::fmt::Display for VectorId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            VectorId::Number(n) => write!(f, "{}", n),
            VectorId::String(s) => write!(f, "{}", s),
        }
    }
}

/// Vektör veritabanına yazılacak tek bir kayıt.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VectorPoint {
    pub id: VectorId,
    pub vector: Vec<f32>,
    #[serde(default = "default_empty_object")]
    pub payload: Value,
}

fn default_empty_object() -> Value {
    json!({})
}

/// Chunking sonucu üretilen metin parçası.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextChunk {
    pub id: String,
    pub index: usize,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub heading: Option<String>,
}

/// Chunking önizleme istatistikleri.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ChunkStats {
    pub chunk_count: usize,
    pub total_chars: usize,
    pub avg_chars: usize,
    pub estimated_tokens: usize,
}

/// OpenAI uyumlu `/v1/chat/completions` bağlantı ayarları.
#[derive(Clone, Debug)]
pub struct ChatConfig {
    pub endpoint_url: String,
    pub api_key: Option<String>,
    pub model: String,
    pub temperature: f32,
    pub timeout_secs: u64,
}

impl ChatConfig {
    pub fn new(
        endpoint_url: impl AsRef<str>,
        model: impl AsRef<str>,
        api_key: Option<String>,
    ) -> Result<Self> {
        let model = model.as_ref().trim().to_string();
        if model.is_empty() {
            bail!("Sohbet (chat) model adı boş olamaz.");
        }
        let key = api_key
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        Ok(Self {
            endpoint_url: normalize_chat_url(endpoint_url.as_ref()),
            api_key: key,
            model,
            temperature: 0.2,
            timeout_secs: 180,
        })
    }
}

/// Chat mesajı (`system`, `user`, `assistant`).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

/// RAG aramasından dönen okunabilir kaynak parçası.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RagSourceHit {
    pub rank: usize,
    pub id: String,
    pub score: f32,
    pub source: String,
    pub chunk_index: Option<u64>,
    pub heading: Option<String>,
    pub text: String,
}

/// RAG soru-cevap sonucu (bağlam + kaynaklar + opsiyonel LLM yanıtı).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RagAnswer {
    pub question: String,
    pub answer: String,
    pub context_markdown: String,
    pub model: Option<String>,
    pub elapsed_ms: u128,
    pub hits: Vec<RagSourceHit>,
}

/// Koleksiyon içindeki benzersiz bir kaynağın özeti.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SourceSummary {
    pub source: String,
    pub chunk_count: usize,
}

/// Klasör toplu indeksleme sonucu.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DirIngestReport {
    pub collection: String,
    pub files_scanned: usize,
    pub files_indexed: usize,
    pub files_skipped: usize,
    pub total_chunks: usize,
    pub vector_dim: usize,
    pub created_collection: bool,
    pub skipped_notes: Vec<String>,
}

/// Uçtan uca metin yükleme (chunk → embedding → Qdrant upsert) sonucu.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct IngestReport {
    pub collection: String,
    pub chunks: usize,
    pub vector_dim: usize,
    pub created_collection: bool,
    pub upserted: usize,
    pub batch_count: usize,
}

/// Qdrant URL'sini temizler ve boşsa varsayılan adresi döner.
pub fn normalize_qdrant_url(raw: &str) -> String {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        DEFAULT_QDRANT_URL.to_string()
    } else {
        trimmed.to_string()
    }
}

/// OpenAI uyumlu embedding endpoint URL'sini `/embeddings` ile bitecek biçime getirir.
pub fn normalize_embeddings_url(raw: &str) -> String {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return DEFAULT_EMBEDDING_URL.to_string();
    }
    if trimmed.ends_with("/embeddings") {
        trimmed.to_string()
    } else if trimmed.ends_with("/v1") {
        format!("{}/embeddings", trimmed)
    } else {
        format!("{}/v1/embeddings", trimmed)
    }
}

/// OpenAI uyumlu chat endpoint URL'sini `/chat/completions` ile bitecek biçime getirir.
pub fn normalize_chat_url(raw: &str) -> String {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return DEFAULT_CHAT_URL.to_string();
    }
    if trimmed.ends_with("/chat/completions") {
        trimmed.to_string()
    } else if trimmed.ends_with("/embeddings") {
        let base = trimmed.trim_end_matches("/embeddings");
        format!("{}/chat/completions", base)
    } else if trimmed.ends_with("/v1") {
        format!("{}/chat/completions", trimmed)
    } else {
        format!("{}/v1/chat/completions", trimmed)
    }
}

/// OpenAI uyumlu herhangi bir endpoint URL'sinden `/v1/models` adresini türetir.
pub fn normalize_models_url(raw: &str) -> String {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return "http://localhost:11434/v1/models".to_string();
    }
    if trimmed.ends_with("/models") {
        trimmed.to_string()
    } else if let Some(base) = trimmed.strip_suffix("/chat/completions") {
        format!("{}/models", base)
    } else if let Some(base) = trimmed.strip_suffix("/embeddings") {
        format!("{}/models", base)
    } else if trimmed.ends_with("/v1") {
        format!("{}/models", trimmed)
    } else {
        format!("{}/v1/models", trimmed)
    }
}

/// Geçerli UUID metni mi kontrol eder (RFC 4122 8-4-4-4-12 hex formatı).
pub fn is_valid_uuid(s: &str) -> bool {
    let bytes = s.as_bytes();
    if bytes.len() != 36 {
        return false;
    }
    for (i, &b) in bytes.iter().enumerate() {
        if i == 8 || i == 13 || i == 18 || i == 23 {
            if b != b'-' {
                return false;
            }
        } else if !b.is_ascii_hexdigit() {
            return false;
        }
    }
    true
}

/// Rastgele bir metin anahtarından deterministik ve Qdrant uyumlu UUID üretir (SHA-256 tabanlı).
pub fn deterministic_uuid_from_seed(seed: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(seed.as_bytes());
    let digest = hasher.finalize();
    let mut b = [0u8; 16];
    b.copy_from_slice(&digest[..16]);
    // UUID version 5 ve RFC 4122 variant bitleri
    b[6] = (b[6] & 0x0f) | 0x50;
    b[8] = (b[8] & 0x3f) | 0x80;
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7], b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]
    )
}

/// Kullanıcıdan gelen ID metnini Qdrant uyumlu `VectorId`'ye dönüştürür.
/// Tamsayıysa `Number`, geçerli UUID ise `String`, aksi hâlde deterministik UUID'ye çevirir.
pub fn parse_single_vector_id(raw: &str) -> VectorId {
    let trimmed = raw.trim();
    if let Ok(num) = trimmed.parse::<u64>() {
        VectorId::Number(num)
    } else if is_valid_uuid(trimmed) {
        VectorId::String(trimmed.to_ascii_lowercase())
    } else {
        VectorId::String(deterministic_uuid_from_seed(trimmed))
    }
}

/// Virgül veya boşlukla ayrılmış ID listesini ayrıştırır.
pub fn parse_vector_ids(raw: &str) -> Result<Vec<VectorId>> {
    let mut ids = Vec::new();
    for part in raw.split([',', '\n', '\r']) {
        let trimmed = part.trim();
        if !trimmed.is_empty() {
            ids.push(parse_single_vector_id(trimmed));
        }
    }
    if ids.is_empty() {
        bail!("En az bir nokta ID'si belirtin.");
    }
    Ok(ids)
}

/// `[0.1, 0.2, 0.3]` veya `0.1, 0.2, 0.3` biçimindeki vektörü ayrıştırır.
pub fn parse_float_vector(raw: &str) -> Result<Vec<f32>> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        bail!("Vektör girdisi boş olamaz.");
    }
    if trimmed.starts_with('[') {
        let vec: Vec<f32> = serde_json::from_str(trimmed)
            .map_err(|e| anyhow!("Geçersiz JSON vektör dizisi: {}", e))?;
        if vec.is_empty() {
            bail!("Vektör en az bir sayı içermelidir.");
        }
        return Ok(vec);
    }
    let mut out = Vec::new();
    for token in trimmed.split([',', ';', ' ', '\t', '\n', '\r']) {
        let t = token.trim();
        if t.is_empty() {
            continue;
        }
        let val: f32 = t
            .parse()
            .map_err(|_| anyhow!("Geçersiz vektör elemanı: '{}'", t))?;
        if !val.is_finite() {
            bail!("Vektör sonlu sayılardan oluşmalıdır (NaN/Inf kullanılamaz).");
        }
        out.push(val);
    }
    if out.is_empty() {
        bail!("Vektör en az bir sayı içermelidir.");
    }
    Ok(out)
}

/// İki vektör arasındaki cosine benzerliğini hesaplar (-1.0 ile 1.0 arası).
pub fn cosine_similarity(a: &[f32], b: &[f32]) -> Result<f32> {
    if a.is_empty() || b.is_empty() {
        bail!("Vektörler boş olamaz.");
    }
    if a.len() != b.len() {
        bail!("Vektör boyutları eşleşmiyor: {} != {}", a.len(), b.len());
    }
    let mut dot = 0.0f64;
    let mut norm_a = 0.0f64;
    let mut norm_b = 0.0f64;
    for (&x, &y) in a.iter().zip(b.iter()) {
        let xf = x as f64;
        let yf = y as f64;
        dot += xf * yf;
        norm_a += xf * xf;
        norm_b += yf * yf;
    }
    if norm_a == 0.0 || norm_b == 0.0 {
        return Ok(0.0);
    }
    Ok((dot / (norm_a.sqrt() * norm_b.sqrt())) as f32)
}

/// Metni UTF-8 güvenli şekilde parçalara (chunk) böler.
/// Mümkünse boşluk/satır sonu sınırında keser.
pub fn chunk_text(
    text: &str,
    chunk_size: usize,
    overlap: usize,
    source: Option<&str>,
) -> Result<Vec<TextChunk>> {
    if chunk_size == 0 {
        bail!("chunk_size 0'dan büyük olmalıdır.");
    }
    if overlap >= chunk_size {
        bail!(
            "overlap ({}) değeri chunk_size ({}) değerinden küçük olmalıdır.",
            overlap,
            chunk_size
        );
    }

    let cleaned = text.trim();
    if cleaned.is_empty() {
        return Ok(Vec::new());
    }

    let chars: Vec<char> = cleaned.chars().collect();
    let total = chars.len();
    let mut chunks = Vec::new();
    let mut start = 0usize;
    let mut index = 0usize;
    let src_opt = source
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);

    while start < total {
        let mut end = (start + chunk_size).min(total);
        // Metin sonuna gelinmediyse, son %25 içinde doğal bir ayırıcı (satır sonu / boşluk) ara
        if end < total {
            let min_break = start + (chunk_size * 3) / 4;
            if let Some(pos) = (min_break..=end)
                .rev()
                .find(|&i| chars[i - 1].is_whitespace())
            {
                if pos > start {
                    end = pos;
                }
            }
        }

        let slice: String = chars[start..end].iter().collect();
        let piece = slice.trim();
        if !piece.is_empty() {
            let seed = format!(
                "{}::{}::{}",
                src_opt.as_deref().unwrap_or("inline"),
                index,
                piece
            );
            chunks.push(TextChunk {
                id: deterministic_uuid_from_seed(&seed),
                index,
                text: piece.to_string(),
                source: src_opt.clone(),
                heading: None,
            });
            index += 1;
        }

        if end >= total {
            break;
        }
        let next_start = end.saturating_sub(overlap);
        start = if next_start <= start { end } else { next_start };
    }

    Ok(chunks)
}

/// Markdown başlıkları (`#`, `##`, ...) ve paragraf (`\n\n`) sınırlarını koruyan RAG chunking.
pub fn chunk_text_structured(
    text: &str,
    chunk_size: usize,
    overlap: usize,
    source: Option<&str>,
) -> Result<Vec<TextChunk>> {
    if chunk_size == 0 {
        bail!("chunk_size 0'dan büyük olmalıdır.");
    }
    if overlap >= chunk_size {
        bail!(
            "overlap ({}) değeri chunk_size ({}) değerinden küçük olmalıdır.",
            overlap,
            chunk_size
        );
    }

    let cleaned = text.trim_start_matches('\u{feff}').trim();
    if cleaned.is_empty() {
        return Ok(Vec::new());
    }

    let src_opt = source
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);

    // Markdown başlıklarına göre bölümlere ayır (kod blokları ``` içindeki # yorumlarını atla)
    let mut sections: Vec<(Option<String>, String)> = Vec::new();
    let mut current_heading: Option<String> = None;
    let mut current_buf = String::new();
    let mut in_code_fence = false;

    for line in cleaned.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") {
            in_code_fence = !in_code_fence;
            current_buf.push_str(line);
            current_buf.push('\n');
            continue;
        }
        let hash_count = trimmed.chars().take_while(|&c| c == '#').count();
        let is_md_heading = !in_code_fence
            && (1..=6).contains(&hash_count)
            && trimmed.chars().nth(hash_count) == Some(' ');

        if is_md_heading {
            if !current_buf.trim().is_empty() {
                sections.push((current_heading.clone(), current_buf.trim().to_string()));
                current_buf.clear();
            }
            let h = trimmed.trim_start_matches('#').trim().to_string();
            current_heading = if h.is_empty() { None } else { Some(h) };
            current_buf.push_str(line);
            current_buf.push('\n');
        } else {
            current_buf.push_str(line);
            current_buf.push('\n');
        }
    }
    if !current_buf.trim().is_empty() {
        sections.push((current_heading, current_buf.trim().to_string()));
    }

    let mut out = Vec::new();
    let mut global_index = 0usize;

    for (heading, body) in sections {
        let char_len = body.chars().count();
        let sub_pieces: Vec<String> = if char_len <= chunk_size {
            vec![body]
        } else {
            // Önce paragrafları (ve bütün kod bloklarını) paketle; tek parça sığmazsa karakter bazlı böl
            let mut blocks: Vec<String> = Vec::new();
            let mut cur_block = String::new();
            let mut in_fence_block = false;
            for line in body.lines() {
                let is_fence = line.trim_start().starts_with("```");
                if is_fence {
                    in_fence_block = !in_fence_block;
                    cur_block.push_str(line);
                    cur_block.push('\n');
                    if !in_fence_block && !cur_block.trim().is_empty() {
                        blocks.push(cur_block.trim().to_string());
                        cur_block.clear();
                    }
                    continue;
                }
                if !in_fence_block && line.trim().is_empty() {
                    if !cur_block.trim().is_empty() {
                        blocks.push(cur_block.trim().to_string());
                        cur_block.clear();
                    }
                } else {
                    cur_block.push_str(line);
                    cur_block.push('\n');
                }
            }
            if !cur_block.trim().is_empty() {
                blocks.push(cur_block.trim().to_string());
            }

            let mut packed = Vec::new();
            let mut acc = String::new();
            for p in blocks {
                let p_len = p.chars().count();
                let acc_len = acc.chars().count();
                if acc_len > 0 && acc_len + 2 + p_len <= chunk_size {
                    acc.push_str("\n\n");
                    acc.push_str(&p);
                } else {
                    if !acc.trim().is_empty() {
                        packed.push(acc.trim().to_string());
                        acc.clear();
                    }
                    if p_len <= chunk_size {
                        acc.push_str(&p);
                    } else {
                        for sub in chunk_text(&p, chunk_size, overlap, source)? {
                            packed.push(sub.text);
                        }
                    }
                }
            }
            if !acc.trim().is_empty() {
                packed.push(acc.trim().to_string());
            }
            packed
        };

        for piece in sub_pieces {
            let clean_piece = piece.trim();
            if clean_piece.is_empty() {
                continue;
            }
            let seed = format!(
                "{}::{}::{}::{}",
                src_opt.as_deref().unwrap_or("inline"),
                heading.as_deref().unwrap_or(""),
                global_index,
                clean_piece
            );
            out.push(TextChunk {
                id: deterministic_uuid_from_seed(&seed),
                index: global_index,
                text: clean_piece.to_string(),
                source: src_opt.clone(),
                heading: heading.clone(),
            });
            global_index += 1;
        }
    }

    Ok(out)
}

/// Chunk listesi için özet boyut ve yaklaşık token (`karakter / 4`) bilgisi üretir.
pub fn estimate_chunk_stats(chunks: &[TextChunk]) -> ChunkStats {
    let total_chars: usize = chunks.iter().map(|c| c.text.chars().count()).sum();
    let chunk_count = chunks.len();
    let avg_chars = total_chars.checked_div(chunk_count).unwrap_or(0);
    let estimated_tokens = total_chars.div_ceil(4);
    ChunkStats {
        chunk_count,
        total_chars,
        avg_chars,
        estimated_tokens,
    }
}

/// JSON (`{"points":[...]}`, `[...]`, `{...}`) veya JSONL biçimindeki noktaları ayrıştırır.
pub fn parse_points_input(raw: &str) -> Result<Vec<VectorPoint>> {
    let trimmed = raw.trim_start_matches('\u{feff}').trim();
    if trimmed.is_empty() {
        bail!("Nokta verisi (JSON veya JSONL) boş olamaz.");
    }

    let raw_items: Vec<Value> = if let Ok(val) = serde_json::from_str::<Value>(trimmed) {
        match val {
            Value::Object(mut obj) => {
                if let Some(Value::Array(arr)) = obj.remove("points") {
                    arr
                } else {
                    vec![Value::Object(obj)]
                }
            }
            Value::Array(arr) => arr,
            _ => bail!("JSON girdisi nesne, dizi veya {{\"points\": [...]}} olmalıdır."),
        }
    } else {
        // JSONL olarak satır satır ayrıştırmayı dene
        let mut items = Vec::new();
        for (line_no, line) in trimmed.lines().enumerate() {
            let l = line.trim();
            if l.is_empty() {
                continue;
            }
            let item: Value = serde_json::from_str(l)
                .map_err(|e| anyhow!("JSONL satır {} geçersiz: {}", line_no + 1, e))?;
            items.push(item);
        }
        items
    };

    if raw_items.is_empty() {
        bail!("Yüklenecek geçerli nokta bulunamadı.");
    }

    let mut points = Vec::with_capacity(raw_items.len());
    let mut expected_dim: Option<usize> = None;

    for (idx, item) in raw_items.into_iter().enumerate() {
        let obj = item
            .as_object()
            .ok_or_else(|| anyhow!("{}. kayıt bir JSON nesnesi değil.", idx + 1))?;

        let id = match obj.get("id") {
            Some(Value::Number(n)) => {
                if let Some(u) = n.as_u64() {
                    VectorId::Number(u)
                } else {
                    VectorId::String(deterministic_uuid_from_seed(&n.to_string()))
                }
            }
            Some(Value::String(s)) => parse_single_vector_id(s),
            None => {
                let seed = format!(
                    "point::{}::{}",
                    idx,
                    serde_json::to_string(obj).unwrap_or_default()
                );
                VectorId::String(deterministic_uuid_from_seed(&seed))
            }
            Some(other) => bail!("{}. kayıtta geçersiz 'id' tipi: {}", idx + 1, other),
        };

        let vec_val = obj
            .get("vector")
            .ok_or_else(|| anyhow!("{}. kayıtta 'vector' alanı eksik.", idx + 1))?;
        let vector: Vec<f32> = serde_json::from_value(vec_val.clone())
            .map_err(|e| anyhow!("{}. kayıtta 'vector' alanı geçersiz: {}", idx + 1, e))?;
        if vector.is_empty() {
            bail!("{}. kayıtta vektör boş olamaz.", idx + 1);
        }
        if let Some(dim) = expected_dim {
            if vector.len() != dim {
                bail!(
                    "Vektör boyutu tutarsız: {}. kayıtta {} beklenirken {} bulundu.",
                    idx + 1,
                    dim,
                    vector.len()
                );
            }
        } else {
            expected_dim = Some(vector.len());
        }

        let payload = obj.get("payload").cloned().unwrap_or_else(|| json!({}));
        if !payload.is_object() {
            bail!("{}. kayıtta 'payload' bir JSON nesnesi olmalıdır.", idx + 1);
        }

        points.push(VectorPoint {
            id,
            vector,
            payload,
        });
    }

    Ok(points)
}

/// Chunk listesini JSONL biçimine dönüştürür.
pub fn format_chunks_jsonl(chunks: &[TextChunk]) -> Result<String> {
    let mut lines = Vec::with_capacity(chunks.len());
    for chunk in chunks {
        lines.push(serde_json::to_string(chunk)?);
    }
    Ok(lines.join("\n"))
}

fn build_client() -> Result<Client> {
    crate::tools::network::shared_http_client(true)
}

fn validate_collection_name(collection: &str) -> Result<String> {
    let trimmed = collection.trim();
    if trimmed.is_empty() {
        bail!("Koleksiyon adı boş olamaz.");
    }
    Ok(trimmed.to_string())
}

fn parse_optional_filter(filter_json: Option<&str>) -> Result<Option<Value>> {
    let Some(raw) = filter_json
        .map(|s| s.trim_start_matches('\u{feff}').trim())
        .filter(|s| !s.is_empty())
    else {
        return Ok(None);
    };
    let val: Value =
        serde_json::from_str(raw).map_err(|e| anyhow!("Filtre JSON geçersiz: {}", e))?;
    if !val.is_object() {
        bail!("Qdrant filtresi bir JSON nesnesi olmalıdır (ör. {{\"must\":[...]}}).");
    }
    Ok(Some(val))
}

async fn send_qdrant_request(
    client: &Client,
    cfg: &QdrantConfig,
    method: reqwest::Method,
    path: &str,
    body: Option<Value>,
) -> Result<Value> {
    let url = format!("{}{}", cfg.base_url, path);
    let mut req = client
        .request(method, &url)
        .timeout(Duration::from_secs(cfg.timeout_secs));
    if let Some(key) = &cfg.api_key {
        req = req.header("api-key", key);
    }
    if let Some(b) = body {
        req = req.json(&b);
    }

    let resp = req
        .send()
        .await
        .with_context(|| format!("Qdrant sunucusuna bağlanılamadı: {}", url))?;
    let status = resp.status();
    let text = resp
        .text()
        .await
        .with_context(|| format!("Qdrant yanıtı okunamadı: {}", url))?;

    if !status.is_success() {
        bail!("Qdrant hatası (HTTP {}): {}", status.as_u16(), text.trim());
    }
    if text.trim().is_empty() {
        return Ok(json!({ "status": "ok" }));
    }
    serde_json::from_str(&text).map_err(|e| {
        anyhow!(
            "Qdrant JSON yanıtı ayrıştırılamadı: {}\nHam yanıt: {}",
            e,
            text
        )
    })
}

/// OpenAI uyumlu `/v1/embeddings` API üzerinden metin listesi için vektör üretir.
pub async fn embed_texts(cfg: &EmbeddingConfig, texts: &[String]) -> Result<Vec<Vec<f32>>> {
    if texts.is_empty() {
        return Ok(Vec::new());
    }
    let client = build_client()?;
    let mut req = client
        .post(&cfg.endpoint_url)
        .timeout(Duration::from_secs(cfg.timeout_secs))
        .json(&json!({
            "model": cfg.model,
            "input": texts
        }));
    if let Some(key) = &cfg.api_key {
        req = req.bearer_auth(key);
    }

    let resp = req
        .send()
        .await
        .with_context(|| format!("Embedding API'ye bağlanılamadı: {}", cfg.endpoint_url))?;
    let status = resp.status();
    let text = resp
        .text()
        .await
        .with_context(|| format!("Embedding API yanıtı okunamadı: {}", cfg.endpoint_url))?;

    if !status.is_success() {
        bail!(
            "Embedding API hatası (HTTP {}): {}",
            status.as_u16(),
            text.trim()
        );
    }

    let parsed: Value = serde_json::from_str(&text)
        .map_err(|e| anyhow!("Embedding JSON yanıtı ayrıştırılamadı: {}", e))?;
    let data = parsed
        .get("data")
        .and_then(Value::as_array)
        .ok_or_else(|| anyhow!("Embedding yanıtında 'data' dizisi bulunamadı: {}", text))?;

    // Yanıttaki `index` alanına göre deterministik sıra koruma
    let mut indexed: BTreeMap<usize, Vec<f32>> = BTreeMap::new();
    for (fallback_idx, item) in data.iter().enumerate() {
        let idx = item
            .get("index")
            .and_then(Value::as_u64)
            .map(|u| u as usize)
            .unwrap_or(fallback_idx);
        let emb_val = item
            .get("embedding")
            .ok_or_else(|| anyhow!("Embedding yanıt öğesinde 'embedding' alanı eksik."))?;
        let vec: Vec<f32> = serde_json::from_value(emb_val.clone())
            .map_err(|e| anyhow!("Embedding vektörü ayrıştırılamadı: {}", e))?;
        if vec.is_empty() {
            bail!("Embedding API boş vektör döndürdü.");
        }
        indexed.insert(idx, vec);
    }

    if indexed.len() != texts.len() {
        bail!(
            "Embedding sayısı uyuşmuyor: {} metin gönderildi, {} vektör döndü.",
            texts.len(),
            indexed.len()
        );
    }

    Ok(indexed.into_values().collect())
}

/// Qdrant'taki tüm koleksiyonları listeler.
pub async fn qdrant_list_collections(cfg: &QdrantConfig) -> Result<Value> {
    let client = build_client()?;
    send_qdrant_request(&client, cfg, reqwest::Method::GET, "/collections", None).await
}

/// Belirli bir Qdrant koleksiyonunun bilgisini getirir.
pub async fn qdrant_collection_info(cfg: &QdrantConfig, collection: &str) -> Result<Value> {
    let col = validate_collection_name(collection)?;
    let client = build_client()?;
    send_qdrant_request(
        &client,
        cfg,
        reqwest::Method::GET,
        &format!("/collections/{}", col),
        None,
    )
    .await
}

/// Yeni bir Qdrant koleksiyonu oluşturur.
pub async fn qdrant_create_collection(
    cfg: &QdrantConfig,
    collection: &str,
    vector_size: usize,
    distance: VectorDistance,
) -> Result<Value> {
    let col = validate_collection_name(collection)?;
    if vector_size == 0 {
        bail!("Vektör boyutu 0'dan büyük olmalıdır.");
    }
    let client = build_client()?;
    let body = json!({
        "vectors": {
            "size": vector_size,
            "distance": distance.as_qdrant_str()
        }
    });
    send_qdrant_request(
        &client,
        cfg,
        reqwest::Method::PUT,
        &format!("/collections/{}", col),
        Some(body),
    )
    .await
}

/// Bir Qdrant koleksiyonunu siler.
pub async fn qdrant_delete_collection(cfg: &QdrantConfig, collection: &str) -> Result<Value> {
    let col = validate_collection_name(collection)?;
    let client = build_client()?;
    send_qdrant_request(
        &client,
        cfg,
        reqwest::Method::DELETE,
        &format!("/collections/{}", col),
        None,
    )
    .await
}

/// Koleksiyonun var olup olmadığını kontrol eder.
pub async fn qdrant_collection_exists(cfg: &QdrantConfig, collection: &str) -> Result<bool> {
    let col = validate_collection_name(collection)?;
    let client = build_client()?;
    let url = format!("{}/collections/{}/exists", cfg.base_url, col);
    let mut req = client
        .get(&url)
        .timeout(Duration::from_secs(cfg.timeout_secs));
    if let Some(key) = &cfg.api_key {
        req = req.header("api-key", key);
    }
    let resp = req
        .send()
        .await
        .with_context(|| format!("Qdrant sunucusuna bağlanılamadı: {}", url))?;
    if resp.status().is_success() {
        let val: Value = resp.json().await.unwrap_or_else(|_| json!({}));
        if let Some(exists) = val
            .get("result")
            .and_then(|r| r.get("exists"))
            .and_then(Value::as_bool)
        {
            return Ok(exists);
        }
    }
    // Eski Qdrant sürümleri için `/collections/{col}` ile geri dönüş
    let fallback_url = format!("{}/collections/{}", cfg.base_url, col);
    let mut fb_req = client
        .get(&fallback_url)
        .timeout(Duration::from_secs(cfg.timeout_secs));
    if let Some(key) = &cfg.api_key {
        fb_req = fb_req.header("api-key", key);
    }
    let fb_resp = fb_req
        .send()
        .await
        .with_context(|| format!("Qdrant sunucusuna bağlanılamadı: {}", fallback_url))?;
    Ok(fb_resp.status().is_success())
}

/// Noktaları batch halinde Qdrant koleksiyonuna yazar/günceller (upsert).
pub async fn qdrant_upsert_points(
    cfg: &QdrantConfig,
    collection: &str,
    points: &[VectorPoint],
    batch_size: usize,
) -> Result<usize> {
    let col = validate_collection_name(collection)?;
    if points.is_empty() {
        return Ok(0);
    }
    let step = batch_size.max(1);
    let client = build_client()?;
    let path = format!("/collections/{}/points?wait=true", col);

    for chunk in points.chunks(step) {
        let body = json!({ "points": chunk });
        let _ = send_qdrant_request(&client, cfg, reqwest::Method::PUT, &path, Some(body)).await?;
    }
    Ok(points.len())
}

/// Belirtilen ID'lere sahip noktaları okur.
pub async fn qdrant_get_points(
    cfg: &QdrantConfig,
    collection: &str,
    ids: &[VectorId],
    with_vector: bool,
) -> Result<Value> {
    let col = validate_collection_name(collection)?;
    if ids.is_empty() {
        bail!("Okunacak en az bir ID belirtin.");
    }
    let client = build_client()?;
    let body = json!({
        "ids": ids,
        "with_payload": true,
        "with_vector": with_vector
    });
    send_qdrant_request(
        &client,
        cfg,
        reqwest::Method::POST,
        &format!("/collections/{}/points", col),
        Some(body),
    )
    .await
}

/// Koleksiyon içindeki noktaları sayfalı olarak listeler (scroll).
pub async fn qdrant_scroll_points(
    cfg: &QdrantConfig,
    collection: &str,
    limit: usize,
    offset: Option<&str>,
    filter_json: Option<&str>,
    with_vector: bool,
) -> Result<Value> {
    let col = validate_collection_name(collection)?;
    let filter = parse_optional_filter(filter_json)?;
    let mut body = json!({
        "limit": limit.max(1),
        "with_payload": true,
        "with_vector": with_vector
    });
    if let Some(off) = offset.map(str::trim).filter(|s| !s.is_empty()) {
        body["offset"] = json!(parse_single_vector_id(off));
    }
    if let Some(f) = filter {
        body["filter"] = f;
    }
    let client = build_client()?;
    send_qdrant_request(
        &client,
        cfg,
        reqwest::Method::POST,
        &format!("/collections/{}/points/scroll", col),
        Some(body),
    )
    .await
}

/// Belirtilen ID'lere sahip noktaları koleksiyondan siler.
pub async fn qdrant_delete_points(
    cfg: &QdrantConfig,
    collection: &str,
    ids: &[VectorId],
) -> Result<Value> {
    let col = validate_collection_name(collection)?;
    if ids.is_empty() {
        bail!("Silinecek en az bir ID belirtin.");
    }
    let client = build_client()?;
    let body = json!({ "points": ids });
    send_qdrant_request(
        &client,
        cfg,
        reqwest::Method::POST,
        &format!("/collections/{}/points/delete?wait=true", col),
        Some(body),
    )
    .await
}

/// Ham vektör ile Qdrant üzerinde benzerlik araması yapar.
pub async fn qdrant_search(
    cfg: &QdrantConfig,
    collection: &str,
    vector: &[f32],
    limit: usize,
    filter_json: Option<&str>,
    with_vector: bool,
) -> Result<Value> {
    let col = validate_collection_name(collection)?;
    if vector.is_empty() {
        bail!("Arama vektörü boş olamaz.");
    }
    let filter = parse_optional_filter(filter_json)?;
    let mut body = json!({
        "vector": vector,
        "limit": limit.max(1),
        "with_payload": true,
        "with_vector": with_vector
    });
    if let Some(f) = filter {
        body["filter"] = f;
    }
    let client = build_client()?;
    send_qdrant_request(
        &client,
        cfg,
        reqwest::Method::POST,
        &format!("/collections/{}/points/search", col),
        Some(body),
    )
    .await
}

/// Sorgu metnini OpenAI uyumlu embedding API ile vektöre çevirip Qdrant'ta arar.
pub async fn qdrant_search_text(
    qcfg: &QdrantConfig,
    ecfg: &EmbeddingConfig,
    collection: &str,
    query_text: &str,
    limit: usize,
    filter_json: Option<&str>,
    with_vector: bool,
) -> Result<Value> {
    let q = query_text.trim();
    if q.is_empty() {
        bail!("Arama metni boş olamaz.");
    }
    let vectors = embed_texts(ecfg, &[q.to_string()]).await?;
    let query_vec = vectors
        .into_iter()
        .next()
        .ok_or_else(|| anyhow!("Embedding sonucu boş döndü."))?;
    qdrant_search(
        qcfg,
        collection,
        &query_vec,
        limit,
        filter_json,
        with_vector,
    )
    .await
}

/// Metni parçalara bölüp OpenAI uyumlu embedding API ile vektörleştirir ve Qdrant'a yükler.
#[allow(clippy::too_many_arguments)]
pub async fn qdrant_ingest_text(
    qcfg: &QdrantConfig,
    ecfg: &EmbeddingConfig,
    collection: &str,
    raw_text: &str,
    source: Option<&str>,
    chunk_size: usize,
    overlap: usize,
    batch_size: usize,
    auto_create: bool,
    distance: VectorDistance,
) -> Result<IngestReport> {
    qdrant_ingest_text_ex(
        qcfg,
        ecfg,
        collection,
        raw_text,
        source,
        chunk_size,
        overlap,
        batch_size,
        auto_create,
        distance,
        false,
    )
    .await
}

/// Yapı duyarlı chunking ve opsiyonel `replace_source` (eski chunk'ları silip güncelleme) ile yükler.
#[allow(clippy::too_many_arguments)]
pub async fn qdrant_ingest_text_ex(
    qcfg: &QdrantConfig,
    ecfg: &EmbeddingConfig,
    collection: &str,
    raw_text: &str,
    source: Option<&str>,
    chunk_size: usize,
    overlap: usize,
    batch_size: usize,
    auto_create: bool,
    distance: VectorDistance,
    replace_source: bool,
) -> Result<IngestReport> {
    let col = validate_collection_name(collection)?;
    let chunks = chunk_text_structured(raw_text, chunk_size, overlap, source)?;
    if chunks.is_empty() {
        bail!("Parçalanacak metin bulunamadı.");
    }

    let clean_source = source.map(str::trim).filter(|s| !s.is_empty());
    let step = batch_size.max(1);
    let mut created_collection = false;
    let mut collection_checked = false;
    let mut vector_dim = 0usize;
    let mut upserted = 0usize;
    let mut batch_count = 0usize;

    for chunk_batch in chunks.chunks(step) {
        let texts: Vec<String> = chunk_batch.iter().map(|c| c.text.clone()).collect();
        let vectors = embed_texts(ecfg, &texts).await?;
        if let Some(first) = vectors.first() {
            if vector_dim == 0 {
                vector_dim = first.len();
            }
        }

        if !collection_checked {
            collection_checked = true;
            let exists = qdrant_collection_exists(qcfg, &col).await?;
            if !exists {
                if auto_create {
                    let _ = qdrant_create_collection(qcfg, &col, vector_dim, distance).await?;
                    created_collection = true;
                }
            } else if replace_source {
                if let Some(src) = clean_source {
                    let _ = qdrant_delete_by_source(qcfg, &col, src).await?;
                }
            }
        }

        let mut points = Vec::with_capacity(chunk_batch.len());
        for (c, vec) in chunk_batch.iter().zip(vectors) {
            let mut payload = json!({
                "text": c.text,
                "chunk_index": c.index,
                "model": ecfg.model,
            });
            if let Some(src) = &c.source {
                payload["source"] = json!(src);
            }
            if let Some(h) = &c.heading {
                payload["heading"] = json!(h);
            }
            points.push(VectorPoint {
                id: VectorId::String(c.id.clone()),
                vector: vec,
                payload,
            });
        }

        upserted += qdrant_upsert_points(qcfg, &col, &points, step).await?;
        batch_count += 1;
    }

    Ok(IngestReport {
        collection: col,
        chunks: chunks.len(),
        vector_dim,
        created_collection,
        upserted,
        batch_count,
    })
}

/// OpenAI uyumlu `/v1/models` uç noktasından kurulu modelleri listeler (Ollama, LM Studio, OpenAI).
pub async fn list_openai_models(endpoint_url: &str, api_key: Option<&str>) -> Result<Vec<String>> {
    let url = normalize_models_url(endpoint_url);
    let client = build_client()?;
    let mut req = client.get(&url).timeout(Duration::from_secs(15));
    if let Some(key) = api_key.map(str::trim).filter(|s| !s.is_empty()) {
        req = req.bearer_auth(key);
    }
    let resp = req
        .send()
        .await
        .with_context(|| format!("Model listesi alınamadı: {}", url))?;
    let status = resp.status();
    let text = resp
        .text()
        .await
        .with_context(|| format!("Model listesi yanıtı okunamadı: {}", url))?;
    if !status.is_success() {
        bail!(
            "Model API hatası (HTTP {}): {}",
            status.as_u16(),
            text.trim()
        );
    }
    let parsed: Value = serde_json::from_str(&text)
        .map_err(|e| anyhow!("Model listesi JSON ayrıştırılamadı: {}", e))?;
    let mut models = Vec::new();
    if let Some(arr) = parsed.get("data").and_then(Value::as_array) {
        for item in arr {
            if let Some(id) = item.get("id").and_then(Value::as_str) {
                models.push(id.to_string());
            }
        }
    }
    models.sort();
    models.dedup();
    Ok(models)
}

/// OpenAI uyumlu `/v1/chat/completions` ile sohbet yanıtı üretir.
pub async fn chat_complete(cfg: &ChatConfig, messages: &[ChatMessage]) -> Result<String> {
    if messages.is_empty() {
        bail!("En az bir sohbet mesajı gereklidir.");
    }
    let client = build_client()?;
    let mut req = client
        .post(&cfg.endpoint_url)
        .timeout(Duration::from_secs(cfg.timeout_secs))
        .json(&json!({
            "model": cfg.model,
            "messages": messages,
            "temperature": cfg.temperature,
            "stream": false
        }));
    if let Some(key) = &cfg.api_key {
        req = req.bearer_auth(key);
    }
    let resp = req
        .send()
        .await
        .with_context(|| format!("Chat API'ye bağlanılamadı: {}", cfg.endpoint_url))?;
    let status = resp.status();
    let text = resp
        .text()
        .await
        .with_context(|| format!("Chat API yanıtı okunamadı: {}", cfg.endpoint_url))?;
    if !status.is_success() {
        bail!(
            "Chat API hatası (HTTP {}): {}",
            status.as_u16(),
            text.trim()
        );
    }
    let parsed: Value = serde_json::from_str(&text)
        .map_err(|e| anyhow!("Chat JSON yanıtı ayrıştırılamadı: {}", e))?;
    let content = parsed
        .get("choices")
        .and_then(Value::as_array)
        .and_then(|arr| arr.first())
        .and_then(|c| c.get("message"))
        .and_then(|m| m.get("content"))
        .and_then(Value::as_str)
        .ok_or_else(|| {
            anyhow!(
                "Chat yanıtında 'choices[0].message.content' bulunamadı: {}",
                text
            )
        })?;
    Ok(content.trim().to_string())
}

/// OpenAI uyumlu SSE (`data: {...}`) satırından metin parçasını (`delta.content`) ayıklar.
pub fn parse_sse_chat_delta(line: &str) -> Option<String> {
    let trimmed = line.trim();
    if trimmed.is_empty() || trimmed.starts_with(':') {
        return None;
    }
    let payload = trimmed.strip_prefix("data:")?.trim();
    if payload.is_empty() || payload == "[DONE]" {
        return None;
    }
    let parsed: Value = serde_json::from_str(payload).ok()?;
    let choice = parsed
        .get("choices")
        .and_then(Value::as_array)
        .and_then(|arr| arr.first())?;
    choice
        .get("delta")
        .and_then(|d| d.get("content"))
        .and_then(Value::as_str)
        .or_else(|| {
            choice
                .get("message")
                .and_then(|m| m.get("content"))
                .and_then(Value::as_str)
        })
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
}

/// OpenAI uyumlu `/v1/chat/completions` ile akışlı (`stream: true`) sohbet yanıtı üretir.
/// Sunucu SSE yerine düz JSON döndürürse de otomatik olarak yanıtı ayıklar.
pub async fn chat_complete_stream<F>(
    cfg: &ChatConfig,
    messages: &[ChatMessage],
    mut on_delta: F,
) -> Result<String>
where
    F: FnMut(&str) + Send,
{
    if messages.is_empty() {
        bail!("En az bir sohbet mesajı gereklidir.");
    }
    let client = build_client()?;
    let mut req = client
        .post(&cfg.endpoint_url)
        .timeout(Duration::from_secs(cfg.timeout_secs))
        .json(&json!({
            "model": cfg.model,
            "messages": messages,
            "temperature": cfg.temperature,
            "stream": true
        }));
    if let Some(key) = &cfg.api_key {
        req = req.bearer_auth(key);
    }
    let mut resp = req
        .send()
        .await
        .with_context(|| format!("Chat API'ye bağlanılamadı: {}", cfg.endpoint_url))?;
    let status = resp.status();
    if !status.is_success() {
        let err_text = resp.text().await.unwrap_or_default();
        bail!(
            "Chat API hatası (HTTP {}): {}",
            status.as_u16(),
            err_text.trim()
        );
    }

    let mut buffer = String::new();
    let mut raw_fallback = String::new();
    let mut full = String::new();
    let mut saw_sse = false;

    while let Some(chunk) = resp
        .chunk()
        .await
        .with_context(|| format!("Chat akış yanıtı okunamadı: {}", cfg.endpoint_url))?
    {
        let piece = String::from_utf8_lossy(&chunk);
        if !saw_sse && raw_fallback.len() < 128 * 1024 {
            raw_fallback.push_str(&piece);
        }
        buffer.push_str(&piece);
        while let Some(nl) = buffer.find('\n') {
            let line = buffer[..nl].to_string();
            buffer.drain(..=nl);
            if line.trim_start().starts_with("data:") {
                saw_sse = true;
            }
            if let Some(delta) = parse_sse_chat_delta(&line) {
                full.push_str(&delta);
                on_delta(&delta);
            }
        }
    }

    if !buffer.trim().is_empty() {
        if buffer.trim_start().starts_with("data:") {
            saw_sse = true;
        }
        if let Some(delta) = parse_sse_chat_delta(&buffer) {
            full.push_str(&delta);
            on_delta(&delta);
        }
    }

    if !saw_sse && full.is_empty() && !raw_fallback.trim().is_empty() {
        if let Ok(parsed) = serde_json::from_str::<Value>(&raw_fallback) {
            if let Some(content) = parsed
                .get("choices")
                .and_then(Value::as_array)
                .and_then(|arr| arr.first())
                .and_then(|c| c.get("message"))
                .and_then(|m| m.get("content"))
                .and_then(Value::as_str)
            {
                let trimmed = content.trim().to_string();
                on_delta(&trimmed);
                return Ok(trimmed);
            }
        }
    }

    Ok(full.trim().to_string())
}

/// Qdrant'taki koleksiyon adlarını düz liste olarak döndürür.
pub async fn qdrant_list_collection_names(cfg: &QdrantConfig) -> Result<Vec<String>> {
    let val = qdrant_list_collections(cfg).await?;
    let mut names = Vec::new();
    if let Some(arr) = val
        .get("result")
        .and_then(|r| r.get("collections"))
        .and_then(Value::as_array)
    {
        for item in arr {
            if let Some(n) = item.get("name").and_then(Value::as_str) {
                names.push(n.to_string());
            }
        }
    }
    names.sort();
    Ok(names)
}

/// Belirli bir `source` payload değeri için Qdrant filtresi oluşturur.
pub fn build_source_filter(source: &str) -> Value {
    json!({
        "must": [
            {
                "key": "source",
                "match": { "value": source }
            }
        ]
    })
}

/// Koleksiyon içindeki tüm noktaları tarayıp benzersiz `source` değerlerini ve chunk sayılarını listeler.
pub async fn qdrant_list_sources(
    cfg: &QdrantConfig,
    collection: &str,
    max_points: usize,
) -> Result<Vec<SourceSummary>> {
    let col = validate_collection_name(collection)?;
    let client = build_client()?;
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut offset: Option<Value> = None;
    let mut seen = 0usize;
    let hard_cap = max_points.max(1);

    loop {
        let mut body = json!({
            "limit": 200,
            "with_payload": ["source"],
            "with_vector": false
        });
        if let Some(ref off) = offset {
            body["offset"] = off.clone();
        }
        let resp = send_qdrant_request(
            &client,
            cfg,
            reqwest::Method::POST,
            &format!("/collections/{}/points/scroll", col),
            Some(body),
        )
        .await?;
        let points = resp
            .get("result")
            .and_then(|r| r.get("points"))
            .and_then(Value::as_array);
        let Some(arr) = points else {
            break;
        };
        if arr.is_empty() {
            break;
        }
        for pt in arr {
            let src = pt
                .get("payload")
                .and_then(|p| p.get("source"))
                .and_then(Value::as_str)
                .unwrap_or("(kaynaksız)")
                .to_string();
            *counts.entry(src).or_insert(0) += 1;
            seen += 1;
            if seen >= hard_cap {
                break;
            }
        }
        if seen >= hard_cap {
            break;
        }
        match resp.get("result").and_then(|r| r.get("next_page_offset")) {
            Some(next) if !next.is_null() => offset = Some(next.clone()),
            _ => break,
        }
    }

    Ok(counts
        .into_iter()
        .map(|(source, chunk_count)| SourceSummary {
            source,
            chunk_count,
        })
        .collect())
}

/// Koleksiyonda belirli bir `source` değerine ait tüm noktaları siler.
pub async fn qdrant_delete_by_source(
    cfg: &QdrantConfig,
    collection: &str,
    source: &str,
) -> Result<Value> {
    let col = validate_collection_name(collection)?;
    let src = source.trim();
    if src.is_empty() {
        bail!("Silinecek kaynak adı boş olamaz.");
    }
    let client = build_client()?;
    let body = json!({
        "filter": build_source_filter(src)
    });
    send_qdrant_request(
        &client,
        cfg,
        reqwest::Method::POST,
        &format!("/collections/{}/points/delete?wait=true", col),
        Some(body),
    )
    .await
}

fn should_skip_dir(name: &str) -> bool {
    matches!(
        name,
        ".git"
            | "target"
            | "node_modules"
            | "dist"
            | "build"
            | ".venv"
            | "venv"
            | "__pycache__"
            | ".next"
    )
}

fn collect_ingest_files(
    root: &Path,
    allowed_exts: &HashSet<String>,
    out: &mut Vec<PathBuf>,
) -> Result<()> {
    if root.is_file() {
        out.push(root.to_path_buf());
        return Ok(());
    }
    let entries =
        fs::read_dir(root).with_context(|| format!("Klasör okunamadı: {}", root.display()))?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                if should_skip_dir(name) {
                    continue;
                }
            }
            collect_ingest_files(&path, allowed_exts, out)?;
        } else if path.is_file() {
            let ext_ok = allowed_exts.is_empty()
                || path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| allowed_exts.contains(&e.to_ascii_lowercase()))
                    .unwrap_or(false);
            if ext_ok {
                out.push(path);
            }
        }
    }
    Ok(())
}

/// Bir klasörü özyinelemeli tarayıp desteklenen metin dosyalarını toplu olarak Qdrant'a indeksler.
#[allow(clippy::too_many_arguments)]
pub async fn qdrant_ingest_dir(
    qcfg: &QdrantConfig,
    ecfg: &EmbeddingConfig,
    collection: &str,
    dir: &str,
    extensions: &str,
    chunk_size: usize,
    overlap: usize,
    batch_size: usize,
    auto_create: bool,
    distance: VectorDistance,
    replace_source: bool,
) -> Result<DirIngestReport> {
    let col = validate_collection_name(collection)?;
    let root = Path::new(dir.trim());
    if !root.exists() {
        bail!("Klasör veya dosya bulunamadı: {}", root.display());
    }
    let allowed: HashSet<String> = extensions
        .split([',', ';', ' '])
        .map(|s| s.trim().trim_start_matches('.').to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .collect();

    let mut files = Vec::new();
    collect_ingest_files(root, &allowed, &mut files)?;
    files.sort();

    let files_scanned = files.len();
    let mut files_indexed = 0usize;
    let mut files_skipped = 0usize;
    let mut total_chunks = 0usize;
    let mut vector_dim = 0usize;
    let mut created_collection = false;
    let mut skipped_notes = Vec::new();

    for path in files {
        let meta = match fs::metadata(&path) {
            Ok(m) => m,
            Err(e) => {
                files_skipped += 1;
                skipped_notes.push(format!("{} (metadata okunamadı: {})", path.display(), e));
                continue;
            }
        };
        if meta.len() > MAX_INGEST_FILE_BYTES {
            files_skipped += 1;
            skipped_notes.push(format!("{} (2 MB sınırını aşıyor)", path.display()));
            continue;
        }
        let content = match fs::read_to_string(&path) {
            Ok(c) => c,
            Err(_) => {
                files_skipped += 1;
                skipped_notes.push(format!("{} (UTF-8 metin değil)", path.display()));
                continue;
            }
        };
        if content.trim().is_empty() {
            files_skipped += 1;
            continue;
        }

        let source_label = path
            .strip_prefix(root)
            .ok()
            .filter(|rel| !rel.as_os_str().is_empty())
            .map(|rel| rel.to_string_lossy().replace('\\', "/"))
            .unwrap_or_else(|| path.to_string_lossy().replace('\\', "/"));

        match qdrant_ingest_text_ex(
            qcfg,
            ecfg,
            &col,
            &content,
            Some(&source_label),
            chunk_size,
            overlap,
            batch_size,
            auto_create,
            distance,
            replace_source,
        )
        .await
        {
            Ok(rep) => {
                files_indexed += 1;
                total_chunks += rep.chunks;
                if vector_dim == 0 {
                    vector_dim = rep.vector_dim;
                }
                if rep.created_collection {
                    created_collection = true;
                }
            }
            Err(err) => {
                files_skipped += 1;
                skipped_notes.push(format!("{} ({})", source_label, err));
            }
        }
    }

    Ok(DirIngestReport {
        collection: col,
        files_scanned,
        files_indexed,
        files_skipped,
        total_chunks,
        vector_dim,
        created_collection,
        skipped_notes,
    })
}

/// Qdrant arama yanıtını okunabilir `RagSourceHit` listesine çevirir ve `min_score` filtresi uygular.
pub fn extract_rag_hits(search_resp: &Value, min_score: f32) -> Vec<RagSourceHit> {
    let mut hits = Vec::new();
    let Some(arr) = search_resp.get("result").and_then(Value::as_array) else {
        return hits;
    };
    for item in arr {
        let score = item.get("score").and_then(Value::as_f64).unwrap_or(0.0) as f32;
        if score < min_score {
            continue;
        }
        let id = match item.get("id") {
            Some(Value::String(s)) => s.clone(),
            Some(Value::Number(n)) => n.to_string(),
            _ => String::new(),
        };
        let payload = item.get("payload");
        let source = payload
            .and_then(|p| p.get("source"))
            .and_then(Value::as_str)
            .unwrap_or("(kaynaksız)")
            .to_string();
        let chunk_index = payload
            .and_then(|p| p.get("chunk_index"))
            .and_then(Value::as_u64);
        let heading = payload
            .and_then(|p| p.get("heading"))
            .and_then(Value::as_str)
            .map(ToOwned::to_owned);
        let text = payload
            .and_then(|p| p.get("text"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();

        hits.push(RagSourceHit {
            rank: hits.len() + 1,
            id,
            score,
            source,
            chunk_index,
            heading,
            text,
        });
    }
    hits
}

/// Kopyala-yapıştır kaynaklı aşırı kaçışlı Markdown metinlerini (`\*`, `\_`, `\#`, `\-`, `\.`, fazla boş satır)
/// okunabilir Markdown biçimine dönüştürür. Dosya yollarındaki normal `\` karakterlerine dokunmaz.
pub fn normalize_markdown_display(raw: &str) -> String {
    let lf = raw.replace("\r\n", "\n").replace('\r', "\n");
    let mut unescaped = String::with_capacity(lf.len());
    let mut chars = lf.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(&next) = chars.peek() {
                if matches!(
                    next,
                    '*' | '_' | '#' | '-' | '.' | '[' | ']' | '`' | '>' | '+' | '~' | '|' | '!'
                ) {
                    unescaped.push(next);
                    chars.next();
                    continue;
                }
            }
        }
        unescaped.push(c);
    }

    // 3+ ardışık boş satırı tek boş satıra indir (okunabilirlik için)
    let mut out = String::with_capacity(unescaped.len());
    let mut empty_run = 0usize;
    for line in unescaped.lines() {
        if line.trim().is_empty() {
            empty_run += 1;
            if empty_run <= 1 {
                out.push('\n');
            }
        } else {
            empty_run = 0;
            out.push_str(line);
            out.push('\n');
        }
    }
    out.trim().to_string()
}

/// Parça sınırında kesilmiş fenced code block'ları (` ``` `) onarır:
/// - Kapanmamış bir önceki chunk'tan devralınan yetim kapanış ` ``` ` varsa başa ` ``` ` ekler.
/// - Parça sonunda hâlâ açık kalan blok varsa sona ` ``` ` ekler.
fn repair_chunk_code_fences(body: &str) -> String {
    let mut in_fence = false;
    let mut needs_leading_fence = false;

    for line in body.lines() {
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("```") {
            let has_lang = !rest.trim().is_empty();
            if has_lang {
                // Dil etiketli fence her zaman yeni bir kod bloğu açılışıdır.
                in_fence = true;
            } else if in_fence {
                // Açık bir bloğu kapatır.
                in_fence = false;
            } else {
                // Açık blok yokken çıplak ``` geldi -> önceki chunk'tan kalan yetim kapanış.
                needs_leading_fence = true;
                in_fence = false;
            }
        }
    }

    let mut fixed = if needs_leading_fence {
        format!("```\n{}", body)
    } else {
        body.to_string()
    };
    if in_fence {
        fixed.push_str("\n```");
    }
    fixed
}

/// Kaynak parçalarını AI modeline verilebilecek numaralı Markdown bağlamına dönüştürür.
/// Aşırı kaçışlı (`\*`, `\_`, `\#`, `\-`, `\.`) ve yarım bölünmüş kod bloklu parçaları temizler.
pub fn rag_build_context(hits: &[RagSourceHit]) -> String {
    if hits.is_empty() {
        return String::from("(İlgili kaynak bulunamadı.)");
    }
    let mut sections = Vec::with_capacity(hits.len());
    for h in hits {
        let mut meta = vec![format!("skor: {:.3}", h.score)];
        if let Some(idx) = h.chunk_index {
            meta.push(format!("parça: {}", idx));
        }
        if let Some(ref hd) = h.heading {
            meta.push(format!("bölüm: {}", hd));
        }
        let body = repair_chunk_code_fences(&normalize_markdown_display(&h.text));
        sections.push(format!(
            "#### [Kaynak {}] `{}` ({})\n\n{}",
            h.rank,
            h.source,
            meta.join(" | "),
            body
        ));
    }
    sections.join("\n\n---\n\n")
}

/// Dış AI araçlarına yapıştırmak veya LLM'e göndermek için hazır RAG prompt'u oluşturur.
pub fn rag_build_prompt(question: &str, hits: &[RagSourceHit]) -> String {
    let context = rag_build_context(hits);
    format!(
        "Aşağıdaki kaynak bağlamını kullanarak soruyu Türkçe yanıtla. \
         Bilgi kaynaklarda yoksa uydurma, açıkça belirt. \
         Yanıtında ilgili kaynakları [Kaynak N] şeklinde belirt.\n\n\
         ### Kaynaklar\n{}\n\n### Soru\n{}",
        context,
        question.trim()
    )
}

/// Uçtan uca RAG soru-cevap akışı:
/// Embedding -> Qdrant search (`min_score` + opsiyonel `source` filtresi) -> Context -> Opsiyonel Chat LLM.
#[allow(clippy::too_many_arguments)]
pub async fn rag_ask(
    qcfg: &QdrantConfig,
    ecfg: &EmbeddingConfig,
    ccfg: Option<&ChatConfig>,
    collection: &str,
    question: &str,
    limit: usize,
    min_score: f32,
    source_filter: Option<&str>,
    history: &[ChatMessage],
) -> Result<RagAnswer> {
    let q = question.trim();
    if q.is_empty() {
        bail!("Soru boş olamaz.");
    }
    let start = Instant::now();
    let filter_str = source_filter
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| build_source_filter(s).to_string());

    let raw_search = qdrant_search_text(
        qcfg,
        ecfg,
        collection,
        q,
        limit.max(1),
        filter_str.as_deref(),
        false,
    )
    .await?;
    let hits = extract_rag_hits(&raw_search, min_score);
    let context_markdown = rag_build_context(&hits);

    let (answer, model) = if let Some(chat_cfg) = ccfg {
        let mut messages = Vec::with_capacity(history.len() + 2);
        messages.push(ChatMessage {
            role: "system".to_string(),
            content: "Sen kaynaklara dayalı yanıt veren yardımcı bir asistansın. \
                      Sadece verilen kaynak bağlamına ve sohbet geçmişine dayanarak Türkçe yanıt ver. \
                      Bilgi kaynaklarda yoksa uydurma ve bunu açıkça belirt. \
                      Yanıtında yararlandığın kaynakları [Kaynak N] olarak referans göster."
                .to_string(),
        });
        for m in history.iter().rev().take(6).rev() {
            messages.push(m.clone());
        }
        messages.push(ChatMessage {
            role: "user".to_string(),
            content: format!("### Kaynaklar\n{}\n\n### Soru\n{}", context_markdown, q),
        });
        let reply = chat_complete(chat_cfg, &messages).await?;
        (reply, Some(chat_cfg.model.clone()))
    } else {
        (rag_build_prompt(q, &hits), None)
    };

    Ok(RagAnswer {
        question: q.to_string(),
        answer,
        context_markdown,
        model,
        elapsed_ms: start.elapsed().as_millis(),
        hits,
    })
}

/// Akışlı (`stream: true`) RAG soru-cevap akışı.
/// Kaynaklar bulunduğunda `on_context`, LLM her parça ürettiğinde `on_delta` çağrılır.
#[allow(clippy::too_many_arguments)]
pub async fn rag_ask_stream<C, D>(
    qcfg: &QdrantConfig,
    ecfg: &EmbeddingConfig,
    ccfg: Option<&ChatConfig>,
    collection: &str,
    question: &str,
    limit: usize,
    min_score: f32,
    source_filter: Option<&str>,
    history: &[ChatMessage],
    mut on_context: C,
    on_delta: D,
) -> Result<RagAnswer>
where
    C: FnMut(&[RagSourceHit], &str) + Send,
    D: FnMut(&str) + Send,
{
    let q = question.trim();
    if q.is_empty() {
        bail!("Soru boş olamaz.");
    }
    let start = Instant::now();
    let filter_str = source_filter
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| build_source_filter(s).to_string());

    let raw_search = qdrant_search_text(
        qcfg,
        ecfg,
        collection,
        q,
        limit.max(1),
        filter_str.as_deref(),
        false,
    )
    .await?;
    let hits = extract_rag_hits(&raw_search, min_score);
    let context_markdown = rag_build_context(&hits);
    on_context(&hits, &context_markdown);

    let (answer, model) = if let Some(chat_cfg) = ccfg {
        let mut messages = Vec::with_capacity(history.len() + 2);
        messages.push(ChatMessage {
            role: "system".to_string(),
            content: "Sen kaynaklara dayalı yanıt veren yardımcı bir asistansın. \
                      Sadece verilen kaynak bağlamına ve sohbet geçmişine dayanarak Türkçe yanıt ver. \
                      Bilgi kaynaklarda yoksa uydurma ve bunu açıkça belirt. \
                      Yanıtında yararlandığın kaynakları [Kaynak N] olarak referans göster."
                .to_string(),
        });
        for m in history.iter().rev().take(6).rev() {
            messages.push(m.clone());
        }
        messages.push(ChatMessage {
            role: "user".to_string(),
            content: format!("### Kaynaklar\n{}\n\n### Soru\n{}", context_markdown, q),
        });
        let reply = chat_complete_stream(chat_cfg, &messages, on_delta).await?;
        (reply, Some(chat_cfg.model.clone()))
    } else {
        (rag_build_prompt(q, &hits), None)
    };

    Ok(RagAnswer {
        question: q.to_string(),
        answer,
        context_markdown,
        model,
        elapsed_ms: start.elapsed().as_millis(),
        hits,
    })
}

/// JSON değerini okunabilir biçimde metne dönüştürür.
pub fn format_vector_json(val: &Value) -> Result<String> {
    Ok(serde_json::to_string_pretty(val)?)
}

/// Serileştirilebilir herhangi bir vektör sonucunu okunabilir JSON olarak biçimlendirir.
pub fn format_vector_pretty<T: Serialize>(val: &T) -> Result<String> {
    Ok(serde_json::to_string_pretty(val)?)
}
