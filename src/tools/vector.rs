use anyhow::{anyhow, bail, Context, Result};
use clap::ValueEnum;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::time::Duration;

pub const DEFAULT_QDRANT_URL: &str = "http://localhost:6333";
pub const DEFAULT_EMBEDDING_URL: &str = "http://localhost:11434/v1/embeddings";
pub const DEFAULT_EMBEDDING_MODEL: &str = "nomic-embed-text";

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
        bail!(
            "Vektör boyutları eşleşmiyor: {} != {}",
            a.len(),
            b.len()
        );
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
            });
            index += 1;
        }

        if end >= total {
            break;
        }
        let next_start = end.saturating_sub(overlap);
        start = if next_start <= start {
            end
        } else {
            next_start
        };
    }

    Ok(chunks)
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
                let seed = format!("point::{}::{}", idx, serde_json::to_string(obj).unwrap_or_default());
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

fn build_client(timeout_secs: u64) -> Result<Client> {
    Client::builder()
        .timeout(Duration::from_secs(timeout_secs))
        .build()
        .map_err(|e| anyhow!("HTTP istemcisi oluşturulamadı: {}", e))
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
    let val: Value = serde_json::from_str(raw)
        .map_err(|e| anyhow!("Filtre JSON geçersiz: {}", e))?;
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
    let mut req = client.request(method, &url);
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
    serde_json::from_str(&text)
        .map_err(|e| anyhow!("Qdrant JSON yanıtı ayrıştırılamadı: {}\nHam yanıt: {}", e, text))
}

/// OpenAI uyumlu `/v1/embeddings` API üzerinden metin listesi için vektör üretir.
pub async fn embed_texts(cfg: &EmbeddingConfig, texts: &[String]) -> Result<Vec<Vec<f32>>> {
    if texts.is_empty() {
        return Ok(Vec::new());
    }
    let client = build_client(cfg.timeout_secs)?;
    let mut req = client.post(&cfg.endpoint_url).json(&json!({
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
    let client = build_client(cfg.timeout_secs)?;
    send_qdrant_request(&client, cfg, reqwest::Method::GET, "/collections", None).await
}

/// Belirli bir Qdrant koleksiyonunun bilgisini getirir.
pub async fn qdrant_collection_info(cfg: &QdrantConfig, collection: &str) -> Result<Value> {
    let col = validate_collection_name(collection)?;
    let client = build_client(cfg.timeout_secs)?;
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
    let client = build_client(cfg.timeout_secs)?;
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
    let client = build_client(cfg.timeout_secs)?;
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
    let client = build_client(cfg.timeout_secs)?;
    let url = format!("{}/collections/{}/exists", cfg.base_url, col);
    let mut req = client.get(&url);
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
    let mut fb_req = client.get(&fallback_url);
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
    let client = build_client(cfg.timeout_secs)?;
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
    let client = build_client(cfg.timeout_secs)?;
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
    let client = build_client(cfg.timeout_secs)?;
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
    let client = build_client(cfg.timeout_secs)?;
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
    let client = build_client(cfg.timeout_secs)?;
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
    qdrant_search(qcfg, collection, &query_vec, limit, filter_json, with_vector).await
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
    let col = validate_collection_name(collection)?;
    let chunks = chunk_text(raw_text, chunk_size, overlap, source)?;
    if chunks.is_empty() {
        bail!("Parçalanacak metin bulunamadı.");
    }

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
            if auto_create && !qdrant_collection_exists(qcfg, &col).await? {
                let _ = qdrant_create_collection(qcfg, &col, vector_dim, distance).await?;
                created_collection = true;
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

/// JSON değerini okunabilir biçimde metne dönüştürür.
pub fn format_vector_json(val: &Value) -> Result<String> {
    Ok(serde_json::to_string_pretty(val)?)
}

/// Serileştirilebilir herhangi bir vektör sonucunu okunabilir JSON olarak biçimlendirir.
pub fn format_vector_pretty<T: Serialize>(val: &T) -> Result<String> {
    Ok(serde_json::to_string_pretty(val)?)
}
