//! `vector` alt komutu (CLI arayüz katmanı).

use super::prelude::*;

/// `zez vector` komutu: Qdrant (veya yerel) vektör DB ve OpenAI uyumlu embedding işlemleri.
#[derive(clap::Args)]
pub struct VectorArgs {
    /// Qdrant REST URL (varsayılan: QDRANT_URL veya http://localhost:6333)
    #[clap(long, global = true)]
    pub url: Option<String>,
    /// Qdrant API anahtarı (varsayılan: QDRANT_API_KEY)
    #[clap(long, global = true)]
    pub api_key: Option<String>,
    #[clap(subcommand)]
    pub target: Box<VectorTarget>,
}

pub async fn run(args: VectorArgs) -> Result<()> {
    handle_vector_command(args.url, args.api_key, *args.target).await
}

#[derive(Subcommand)]
pub enum VectorTarget {
    /// Qdrant'taki koleksiyonları listeler
    Collections,
    /// Bir koleksiyonun detay bilgisini getirir
    Info { collection: String },
    /// Yeni koleksiyon oluşturur
    Create {
        collection: String,
        #[clap(short = 's', long)]
        size: usize,
        #[clap(short = 'd', long, value_enum, default_value = "cosine")]
        distance: VectorDistance,
    },
    /// Koleksiyonu siler
    DeleteCollection { collection: String },
    /// JSON veya JSONL vektör noktalarını koleksiyona yazar (upsert)
    Upsert {
        collection: String,
        input: Option<String>,
        #[clap(short, long)]
        file: Option<String>,
        #[clap(long, default_value = "100")]
        batch_size: usize,
    },
    /// ID ile noktaları okur
    Get {
        collection: String,
        #[clap(long)]
        ids: String,
        #[clap(long)]
        with_vector: bool,
    },
    /// Koleksiyondaki noktaları sayfalı listeler
    Scroll {
        collection: String,
        #[clap(short, long, default_value = "10")]
        limit: usize,
        #[clap(long)]
        offset: Option<String>,
        #[clap(long)]
        filter: Option<String>,
        #[clap(long)]
        with_vector: bool,
    },
    /// ID ile noktaları siler
    DeletePoints {
        collection: String,
        #[clap(long)]
        ids: String,
    },
    /// Vektör veya metin (OpenAI uyumlu embedding) ile benzerlik araması yapar
    Search(Box<VectorSearchArgs>),
    /// OpenAI uyumlu API ile metni vektöre (embedding) dönüştürür
    Embed {
        text: Option<String>,
        #[clap(short, long)]
        file: Option<String>,
        #[clap(long)]
        embed_url: Option<String>,
        #[clap(long)]
        embed_model: Option<String>,
        #[clap(long)]
        embed_key: Option<String>,
    },
    /// Metni çevrimdışı olarak parçalara (chunk) böler ve JSONL üretir
    Chunk {
        text: Option<String>,
        #[clap(short, long)]
        file: Option<String>,
        #[clap(long, default_value = "800")]
        chunk_size: usize,
        #[clap(long, default_value = "100")]
        overlap: usize,
        #[clap(long)]
        source: Option<String>,
        #[clap(short, long)]
        output: Option<String>,
    },
    /// Metni chunk'layıp OpenAI uyumlu embedding alır ve Qdrant'a yükler
    Ingest(Box<VectorIngestArgs>),
    /// Bir klasördeki desteklenen dosyaları toplu olarak Qdrant'a indeksler
    IngestDir(Box<VectorIngestDirArgs>),
    /// Koleksiyonda yüklü kaynakları ve chunk sayılarını listeler
    Sources {
        collection: String,
        #[clap(long, default_value = "5000")]
        max_points: usize,
    },
    /// Koleksiyondan belirli bir kaynağa (dosyaya) ait tüm chunk'ları siler
    DeleteSource {
        collection: String,
        #[clap(long)]
        source: String,
    },
    /// OpenAI uyumlu /v1/models ile kurulu modelleri listeler (Ollama, LM Studio, OpenAI)
    Models {
        #[clap(long)]
        embed_url: Option<String>,
        #[clap(long)]
        embed_key: Option<String>,
    },
    /// RAG: Qdrant'tan ilgili kaynakları getirir ve isteğe bağlı LLM ile yanıt üretir
    Ask(Box<VectorAskArgs>),
    /// Sunucusuz yerel SQLite vektör DB'ye belge (PDF/DOCX/HTML/metin) yükler
    LocalIngest(Box<LocalIngestArgs>),
    /// Sunucusuz yerel SQLite vektör DB'ye klasördeki desteklenen belgeleri toplu yükler
    LocalIngestDir(Box<LocalIngestDirArgs>),
    /// Sunucusuz yerel SQLite vektör DB üzerinde hibrit BM25+vektör RAG sorusu sorar
    LocalAsk(Box<LocalAskArgs>),
    /// Yerel SQLite vektör DB'deki kaynakları listeler
    LocalSources {
        #[arg(long, default_value = "./zez_vectors.db")]
        db: String,
        collection: String,
    },
    /// Yerel SQLite vektör DB'den bir kaynağı siler
    LocalDeleteSource {
        #[arg(long, default_value = "./zez_vectors.db")]
        db: String,
        collection: String,
        #[arg(long)]
        source: String,
    },
}

#[derive(clap::Args)]
pub struct LocalIngestDirArgs {
    #[arg(long, default_value = "./zez_vectors.db")]
    pub db: String,
    pub collection: String,
    pub dir: String,
    #[arg(
        long,
        default_value = "md,txt,rs,json,csv,toml,yaml,yml,py,js,ts,html,htm,pdf,docx"
    )]
    pub extensions: String,
    #[arg(long, default_value = "800")]
    pub chunk_size: usize,
    #[arg(long, default_value = "100")]
    pub overlap: usize,
    #[arg(long)]
    pub replace_source: bool,
    #[arg(long)]
    pub with_embeddings: bool,
    #[arg(long)]
    pub embed_url: Option<String>,
    #[arg(long)]
    pub embed_model: Option<String>,
    #[arg(long)]
    pub embed_key: Option<String>,
}

#[derive(clap::Args)]
pub struct LocalIngestArgs {
    #[arg(long, default_value = "./zez_vectors.db")]
    pub db: String,
    pub collection: String,
    pub file: String,
    #[arg(long, default_value = "800")]
    pub chunk_size: usize,
    #[arg(long, default_value = "100")]
    pub overlap: usize,
    #[arg(long)]
    pub replace_source: bool,
    #[arg(long)]
    pub with_embeddings: bool,
    #[arg(long)]
    pub embed_url: Option<String>,
    #[arg(long)]
    pub embed_model: Option<String>,
    #[arg(long)]
    pub embed_key: Option<String>,
}

#[derive(clap::Args)]
pub struct LocalAskArgs {
    #[arg(long, default_value = "./zez_vectors.db")]
    pub db: String,
    pub collection: String,
    pub question: String,
    #[arg(short, long, default_value = "5")]
    pub limit: usize,
    #[arg(long, default_value = "0.5")]
    pub alpha: f32,
    #[arg(long)]
    pub rerank: bool,
    #[arg(long)]
    pub history_json: Option<String>,
    #[arg(long)]
    pub stream: bool,
    #[arg(long)]
    pub context_only: bool,
    #[arg(long)]
    pub with_embeddings: bool,
    #[arg(long)]
    pub embed_url: Option<String>,
    #[arg(long)]
    pub embed_model: Option<String>,
    #[arg(long)]
    pub embed_key: Option<String>,
    #[arg(long)]
    pub chat_url: Option<String>,
    #[arg(long)]
    pub chat_model: Option<String>,
    #[arg(long)]
    pub chat_key: Option<String>,
}

#[derive(clap::Args)]
pub struct VectorIngestDirArgs {
    collection: String,
    dir: String,
    #[clap(long, default_value = DEFAULT_INGEST_EXTENSIONS)]
    extensions: String,
    #[clap(long, default_value = "800")]
    chunk_size: usize,
    #[clap(long, default_value = "100")]
    overlap: usize,
    #[clap(long, default_value = "32")]
    batch_size: usize,
    #[clap(long)]
    auto_create: bool,
    #[clap(long)]
    replace_source: bool,
    #[clap(short = 'd', long, value_enum, default_value = "cosine")]
    distance: VectorDistance,
    #[clap(long)]
    embed_url: Option<String>,
    #[clap(long)]
    embed_model: Option<String>,
    #[clap(long)]
    embed_key: Option<String>,
}

#[derive(clap::Args)]
pub struct VectorAskArgs {
    collection: String,
    question: String,
    #[clap(short, long, default_value = "5")]
    limit: usize,
    #[clap(long, default_value = "0.0")]
    min_score: f32,
    #[clap(long)]
    source: Option<String>,
    #[clap(long)]
    context_only: bool,
    #[clap(long)]
    chat_url: Option<String>,
    #[clap(long)]
    chat_model: Option<String>,
    #[clap(long)]
    chat_key: Option<String>,
    #[clap(long)]
    embed_url: Option<String>,
    #[clap(long)]
    embed_model: Option<String>,
    #[clap(long)]
    embed_key: Option<String>,
}

#[derive(clap::Args)]
pub struct VectorSearchArgs {
    collection: String,
    #[clap(long)]
    vector: Option<String>,
    #[clap(long)]
    text: Option<String>,
    #[clap(short, long, default_value = "5")]
    limit: usize,
    #[clap(long)]
    filter: Option<String>,
    #[clap(long)]
    with_vector: bool,
    #[clap(long)]
    embed_url: Option<String>,
    #[clap(long)]
    embed_model: Option<String>,
    #[clap(long)]
    embed_key: Option<String>,
}

#[derive(clap::Args)]
pub struct VectorIngestArgs {
    collection: String,
    text: Option<String>,
    #[clap(short, long)]
    file: Option<String>,
    #[clap(long)]
    source: Option<String>,
    #[clap(long, default_value = "800")]
    chunk_size: usize,
    #[clap(long, default_value = "100")]
    overlap: usize,
    #[clap(long, default_value = "32")]
    batch_size: usize,
    #[clap(long)]
    auto_create: bool,
    #[clap(long)]
    replace_source: bool,
    #[clap(short = 'd', long, value_enum, default_value = "cosine")]
    distance: VectorDistance,
    #[clap(long)]
    embed_url: Option<String>,
    #[clap(long)]
    embed_model: Option<String>,
    #[clap(long)]
    embed_key: Option<String>,
}

fn resolve_qdrant_config(url: Option<String>, api_key: Option<String>) -> QdrantConfig {
    let resolved_url = url
        .or_else(|| std::env::var("QDRANT_URL").ok())
        .unwrap_or_else(|| DEFAULT_QDRANT_URL.to_string());
    let resolved_key = api_key.or_else(|| std::env::var("QDRANT_API_KEY").ok());
    QdrantConfig::new(resolved_url, resolved_key)
}

fn resolve_embedding_config(
    embed_url: Option<String>,
    embed_model: Option<String>,
    embed_key: Option<String>,
) -> Result<EmbeddingConfig> {
    let resolved_url = embed_url
        .or_else(|| std::env::var("EMBEDDING_URL").ok())
        .unwrap_or_else(|| DEFAULT_EMBEDDING_URL.to_string());
    let resolved_model = embed_model
        .or_else(|| std::env::var("EMBEDDING_MODEL").ok())
        .unwrap_or_else(|| DEFAULT_EMBEDDING_MODEL.to_string());
    let resolved_key = embed_key
        .or_else(|| std::env::var("EMBEDDING_API_KEY").ok())
        .or_else(|| std::env::var("OPENAI_API_KEY").ok());
    EmbeddingConfig::new(resolved_url, resolved_model, resolved_key)
}

fn resolve_chat_config(
    chat_url: Option<String>,
    chat_model: Option<String>,
    chat_key: Option<String>,
) -> Result<ChatConfig> {
    let resolved_url = chat_url
        .or_else(|| std::env::var("CHAT_URL").ok())
        .unwrap_or_else(|| DEFAULT_CHAT_URL.to_string());
    let resolved_model = chat_model
        .or_else(|| std::env::var("CHAT_MODEL").ok())
        .unwrap_or_else(|| DEFAULT_CHAT_MODEL.to_string());
    let resolved_key = chat_key
        .or_else(|| std::env::var("CHAT_API_KEY").ok())
        .or_else(|| std::env::var("OPENAI_API_KEY").ok());
    ChatConfig::new(resolved_url, resolved_model, resolved_key)
}

async fn handle_vector_command(
    url: Option<String>,
    api_key: Option<String>,
    target: VectorTarget,
) -> Result<()> {
    let qcfg = resolve_qdrant_config(url, api_key);
    match target {
        VectorTarget::Collections => {
            out!(
                "{}",
                format_vector_json(&qdrant_list_collections(&qcfg).await?)?
            );
        }
        VectorTarget::Info { collection } => {
            out!(
                "{}",
                format_vector_json(&qdrant_collection_info(&qcfg, &collection).await?)?
            );
        }
        VectorTarget::Create {
            collection,
            size,
            distance,
        } => {
            out!(
                "{}",
                format_vector_json(
                    &qdrant_create_collection(&qcfg, &collection, size, distance).await?
                )?
            );
        }
        VectorTarget::DeleteCollection { collection } => {
            out!(
                "{}",
                format_vector_json(&qdrant_delete_collection(&qcfg, &collection).await?)?
            );
        }
        VectorTarget::Upsert {
            collection,
            input,
            file,
            batch_size,
        } => {
            let raw = resolve_text_or_file(input, file.as_deref(), "JSON/JSONL nokta verisi")?;
            let points = parse_points_input(&raw)?;
            let count = qdrant_upsert_points(&qcfg, &collection, &points, batch_size).await?;
            out!("✓ {} koleksiyonuna {} nokta yazıldı.", collection, count);
        }
        VectorTarget::Get {
            collection,
            ids,
            with_vector,
        } => {
            let parsed_ids = parse_vector_ids(&ids)?;
            out!(
                "{}",
                format_vector_json(
                    &qdrant_get_points(&qcfg, &collection, &parsed_ids, with_vector).await?
                )?
            );
        }
        VectorTarget::Scroll {
            collection,
            limit,
            offset,
            filter,
            with_vector,
        } => {
            out!(
                "{}",
                format_vector_json(
                    &qdrant_scroll_points(
                        &qcfg,
                        &collection,
                        limit,
                        offset.as_deref(),
                        filter.as_deref(),
                        with_vector
                    )
                    .await?
                )?
            );
        }
        VectorTarget::DeletePoints { collection, ids } => {
            let parsed_ids = parse_vector_ids(&ids)?;
            out!(
                "{}",
                format_vector_json(&qdrant_delete_points(&qcfg, &collection, &parsed_ids).await?)?
            );
        }
        VectorTarget::Search(args) => {
            let VectorSearchArgs {
                collection,
                vector,
                text,
                limit,
                filter,
                with_vector,
                embed_url,
                embed_model,
                embed_key,
            } = *args;
            let result = if let Some(vec_raw) = vector {
                let query_vec = parse_float_vector(&vec_raw)?;
                qdrant_search(
                    &qcfg,
                    &collection,
                    &query_vec,
                    limit,
                    filter.as_deref(),
                    with_vector,
                )
                .await?
            } else if let Some(query_text) = text {
                let ecfg = resolve_embedding_config(embed_url, embed_model, embed_key)?;
                qdrant_search_text(
                    &qcfg,
                    &ecfg,
                    &collection,
                    &query_text,
                    limit,
                    filter.as_deref(),
                    with_vector,
                )
                .await?
            } else {
                anyhow::bail!("Arama için --vector veya --text parametrelerinden birini belirtin.");
            };
            out!("{}", format_vector_json(&result)?);
        }
        VectorTarget::Embed {
            text,
            file,
            embed_url,
            embed_model,
            embed_key,
        } => {
            let raw = resolve_text_or_file(text, file.as_deref(), "metin")?;
            let ecfg = resolve_embedding_config(embed_url, embed_model, embed_key)?;
            let vectors = embed_texts(&ecfg, &[raw]).await?;
            out!("{}", format_vector_json(&serde_json::to_value(vectors)?)?);
        }
        VectorTarget::Chunk {
            text,
            file,
            chunk_size,
            overlap,
            source,
            output,
        } => {
            let src_label = source.clone().or_else(|| file.clone());
            let raw = resolve_text_or_file(text, file.as_deref(), "metin")?;
            let chunks = chunk_text_structured(&raw, chunk_size, overlap, src_label.as_deref())?;
            let jsonl = format_chunks_jsonl(&chunks)?;
            if let Some(out_path) = output {
                std::fs::write(&out_path, &jsonl)?;
                out!("✓ {} parça kaydedildi: {}", chunks.len(), out_path);
            } else {
                out!("{}", jsonl);
            }
        }
        VectorTarget::Ingest(args) => {
            let VectorIngestArgs {
                collection,
                text,
                file,
                source,
                chunk_size,
                overlap,
                batch_size,
                auto_create,
                replace_source,
                distance,
                embed_url,
                embed_model,
                embed_key,
            } = *args;
            let src_label = source.clone().or_else(|| file.clone());
            let raw = resolve_text_or_file(text, file.as_deref(), "metin")?;
            let ecfg = resolve_embedding_config(embed_url, embed_model, embed_key)?;
            let report = qdrant_ingest_text_ex(
                &qcfg,
                &ecfg,
                &collection,
                &raw,
                src_label.as_deref(),
                chunk_size,
                overlap,
                batch_size,
                auto_create,
                distance,
                replace_source,
            )
            .await?;
            out!("{}", format_vector_pretty(&report)?);
        }
        VectorTarget::IngestDir(args) => {
            let VectorIngestDirArgs {
                collection,
                dir,
                extensions,
                chunk_size,
                overlap,
                batch_size,
                auto_create,
                replace_source,
                distance,
                embed_url,
                embed_model,
                embed_key,
            } = *args;
            let ecfg = resolve_embedding_config(embed_url, embed_model, embed_key)?;
            let report = qdrant_ingest_dir(
                &qcfg,
                &ecfg,
                &collection,
                &dir,
                &extensions,
                chunk_size,
                overlap,
                batch_size,
                auto_create,
                distance,
                replace_source,
            )
            .await?;
            out!("{}", format_vector_pretty(&report)?);
        }
        VectorTarget::Sources {
            collection,
            max_points,
        } => {
            let sources = qdrant_list_sources(&qcfg, &collection, max_points).await?;
            out!("{}", format_vector_pretty(&sources)?);
        }
        VectorTarget::DeleteSource { collection, source } => {
            out!(
                "{}",
                format_vector_json(&qdrant_delete_by_source(&qcfg, &collection, &source).await?)?
            );
        }
        VectorTarget::Models {
            embed_url,
            embed_key,
        } => {
            let url = embed_url
                .or_else(|| std::env::var("EMBEDDING_URL").ok())
                .unwrap_or_else(|| DEFAULT_EMBEDDING_URL.to_string());
            let key = embed_key
                .or_else(|| std::env::var("EMBEDDING_API_KEY").ok())
                .or_else(|| std::env::var("OPENAI_API_KEY").ok());
            let models = list_openai_models(&url, key.as_deref()).await?;
            for m in models {
                out!("{}", m);
            }
        }
        VectorTarget::Ask(args) => {
            let VectorAskArgs {
                collection,
                question,
                limit,
                min_score,
                source,
                context_only,
                chat_url,
                chat_model,
                chat_key,
                embed_url,
                embed_model,
                embed_key,
            } = *args;
            let ecfg = resolve_embedding_config(embed_url, embed_model, embed_key)?;
            let ccfg = if context_only {
                None
            } else {
                Some(resolve_chat_config(chat_url, chat_model, chat_key)?)
            };
            let res = rag_ask(
                &qcfg,
                &ecfg,
                ccfg.as_ref(),
                &collection,
                &question,
                limit,
                min_score,
                source.as_deref(),
                &[],
            )
            .await?;
            out!("{}", res.answer);
            if !res.hits.is_empty() {
                out!("\n--- Kullanılan Kaynaklar ({} ms) ---", res.elapsed_ms);
                for h in res.hits {
                    let heading_txt = h
                        .heading
                        .as_deref()
                        .map(|s| format!(" | {}", s))
                        .unwrap_or_default();
                    out!(
                        "[Kaynak {}] {} (skor: {:.3}{})",
                        h.rank,
                        h.source,
                        h.score,
                        heading_txt
                    );
                }
            }
        }
        VectorTarget::LocalIngest(args) => {
            let ecfg = if args.with_embeddings {
                Some(resolve_embedding_config(
                    args.embed_url,
                    args.embed_model,
                    args.embed_key,
                )?)
            } else {
                None
            };
            let summary = local_rag_ingest_file(
                Path::new(&args.db),
                &args.collection,
                Path::new(&args.file),
                args.chunk_size,
                args.overlap,
                ecfg.as_ref(),
                args.replace_source,
            )
            .await?;
            emit_data(&summary);
            out!(
                "✓ Yerel DB'ye yüklendi: {} -> {} ({} parça)",
                summary.source,
                summary.collection,
                summary.chunks_saved
            );
        }
        VectorTarget::LocalIngestDir(args) => {
            let ecfg = if args.with_embeddings {
                Some(resolve_embedding_config(
                    args.embed_url,
                    args.embed_model,
                    args.embed_key,
                )?)
            } else {
                None
            };
            let summary = local_rag_ingest_dir(
                Path::new(&args.db),
                &args.collection,
                Path::new(&args.dir),
                &args.extensions,
                args.chunk_size,
                args.overlap,
                ecfg.as_ref(),
                args.replace_source,
            )
            .await?;
            emit_data(&summary);
            out!(
                "✓ Klasör yerel DB'ye yüklendi: {} -> {} ({}/{} dosya, {} parça, {} atlanan)",
                summary.root_dir,
                summary.collection,
                summary.files_indexed,
                summary.files_scanned,
                summary.total_chunks,
                summary.files_skipped
            );
            for note in &summary.skipped_notes {
                out!("  - atlandı: {}", note);
            }
        }
        VectorTarget::LocalAsk(args) => {
            let ecfg = if args.with_embeddings {
                Some(resolve_embedding_config(
                    args.embed_url,
                    args.embed_model,
                    args.embed_key,
                )?)
            } else {
                None
            };
            let ccfg = if args.context_only {
                None
            } else {
                Some(resolve_chat_config(
                    args.chat_url,
                    args.chat_model,
                    args.chat_key,
                )?)
            };
            let hist = args
                .history_json
                .as_deref()
                .map(parse_chat_history)
                .transpose()?
                .unwrap_or_default();
            if args.stream {
                set_streaming(true);
            }
            let cb = if args.stream {
                Some(|delta: &str| {
                    outp!("{}", delta);
                })
            } else {
                None
            };
            let res = local_rag_ask(
                Path::new(&args.db),
                &args.collection,
                &args.question,
                args.limit,
                args.alpha,
                args.rerank,
                ecfg.as_ref(),
                ccfg.as_ref(),
                &hist,
                cb,
            )
            .await?;
            emit_data(&res);
            if args.stream {
                out!();
            } else {
                out!("{}", res.answer);
            }
        }
        VectorTarget::LocalSources { db, collection } => {
            let store = LocalVectorDb::open(Path::new(&db))?;
            let list = store.list_sources(&collection)?;
            emit_data(&list);
            out!("{}", format_vector_pretty(&list)?);
        }
        VectorTarget::LocalDeleteSource {
            db,
            collection,
            source,
        } => {
            let store = LocalVectorDb::open(Path::new(&db))?;
            let deleted = store.delete_source(&collection, &source)?;
            emit_data(&serde_json::json!({ "deleted": deleted, "source": source }));
            out!("✓ {} parça silindi ({})", deleted, source);
        }
    }
    Ok(())
}
