//! Yeni yol haritası çekirdek modülleri için çevrimdışı birim testleri.

use std::fs;
use tempfile::tempdir;
use zez::*;

#[test]
fn traceroute_parser_handles_windows_and_unix_lines() {
    let sample = "  1     2 ms     1 ms     1 ms  192.168.1.1\n  2    <1 ms     1 ms     1 ms  10.0.0.1\n  3     *        *        *     Request timed out.\n";
    let hops = parse_traceroute_output(sample);
    assert_eq!(hops.len(), 3);
    assert_eq!(hops[0].host, "192.168.1.1");
    assert_eq!(hops[0].rtt_ms, Some(2.0));
    assert_eq!(hops[2].rtt_ms, None);
}

#[test]
fn mail_issues_evaluation_flags_missing_records() {
    let issues = evaluate_mail_issues(&[], &[], &[], Some("default"), &[]);
    assert_eq!(issues.len(), 4);
    let ok = evaluate_mail_issues(
        &["10 mail.example.com".into()],
        &["v=spf1 -all".into()],
        &["v=DMARC1; p=reject".into()],
        Some("default"),
        &["v=DKIM1; k=rsa; p=AAA".into()],
    );
    assert!(ok.is_empty());
}

#[test]
fn image_convert_and_info_roundtrip() {
    let dir = tempdir().unwrap();
    let png = dir.path().join("in.png");
    let jpg = dir.path().join("out.jpg");
    // 1x1 basit PNG görsel yaz
    let raw = [
        137u8, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8,
        2, 0, 0, 0, 144, 119, 83, 222, 0, 0, 0, 12, 73, 68, 65, 84, 8, 215, 99, 248, 207, 192, 0,
        0, 3, 1, 1, 0, 24, 221, 141, 176, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
    ];
    fs::write(&png, raw).unwrap();

    let info = run_image_info(&png).unwrap();
    assert_eq!(info.width, 1);
    assert_eq!(info.height, 1);

    let msg = run_image_transform(&png, &jpg, Some(8), Some(8)).unwrap();
    assert!(msg.contains("8x8"));
    assert!(jpg.exists());
}

#[test]
fn local_sqlite_rag_bm25_hybrid_and_rerank() {
    let dir = tempdir().unwrap();
    let db_path = dir.path().join("vec.db");
    let mut db = LocalVectorDb::open(&db_path).unwrap();
    let texts = vec![
        "Rust bellek güvenliği ve yüksek performans sağlar.".to_string(),
        "Python veri bilimi için yaygın kullanılır.".to_string(),
        "Qdrant vektör veritabanı benzerlik araması yapar.".to_string(),
    ];
    let vecs = vec![vec![1.0f32, 0.0], vec![0.0, 1.0], vec![0.6, 0.8]];
    db.upsert_chunks("docs", "notlar.md", &texts, Some(&vecs), true)
        .unwrap();

    let sources = db.list_sources("docs").unwrap();
    assert_eq!(sources.len(), 1);
    assert_eq!(sources[0].chunk_count, 3);

    let hits = db
        .search_hybrid("docs", "Rust bellek", Some(&[1.0, 0.0]), 2, 0.5, true)
        .unwrap();
    assert!(!hits.is_empty());
    assert!(hits[0].text.contains("Rust"));

    let deleted = db.delete_source("docs", "notlar.md").unwrap();
    assert_eq!(deleted, 3);
}

#[test]
fn html_strip_and_chat_history_parse() {
    let html = "<html><head><style>body{color:red}</style></head><body><h1>Başlık</h1><p>Merhaba &amp; selam</p><script>alert(1)</script></body></html>";
    let text = strip_html_to_text(html);
    assert!(text.contains("Başlık"));
    assert!(text.contains("Merhaba & selam"));
    assert!(!text.contains("alert"));

    let hist = parse_chat_history(r#"[{"role":"user","content":"selam"}]"#).unwrap();
    assert_eq!(hist.len(), 1);
}

#[test]
fn bm25_and_rrf_rank_relevant_first() {
    let docs = [
        "kedi ve köpek evcil hayvanlardır",
        "rust cargo workspace test clippy",
        "hava durumu bugün güneşli",
    ];
    let bm = bm25_scores("rust clippy", &docs);
    let fused = hybrid_rrf_fuse(&[0.1, 0.9, 0.2], &bm, 0.5, 60.0);
    assert_eq!(fused[0].0, 1);
}

#[test]
fn plugin_validate_rejects_bad_manifest() {
    let dir = tempdir().unwrap();
    let bad = dir.path().join("plugin.json");
    fs::write(
        &bad,
        r#"{"id":"bad id!","name":"","command":"x","runtime":"java"}"#,
    )
    .unwrap();
    let rep = validate_plugin_manifest(&bad).unwrap();
    assert!(!rep.valid);
    assert!(rep.errors.len() >= 3);
}

#[test]
fn env_diff_masks_secrets() {
    let rep = diff_env_contents("API_KEY=secret123\nA=1", "API_KEY=other456\nB=2", true);
    assert_eq!(rep.only_in_left, vec!["A"]);
    assert_eq!(rep.only_in_right, vec!["B"]);
    assert_eq!(rep.different[0].1, "se***");
}

#[test]
fn encrypt_rejects_wrong_password() {
    let dir = tempdir().unwrap();
    let plain = dir.path().join("a.txt");
    let enc = dir.path().join("a.enc");
    let out = dir.path().join("a.dec");
    fs::write(&plain, b"veri").unwrap();
    run_encrypt_file(&plain, &enc, "dogru").unwrap();
    assert!(run_decrypt_file(&enc, &out, "yanlis").is_err());
}

#[test]
fn local_rag_ingest_dir_indexes_supported_files_and_skips_ignored() {
    let dir = tempdir().unwrap();
    let docs = dir.path().join("docs");
    fs::create_dir_all(docs.join("sub")).unwrap();
    fs::write(
        docs.join("rehber.md"),
        "# Başlık\nRust ile yerel RAG notları.",
    )
    .unwrap();
    fs::write(
        docs.join("sub/bilgi.html"),
        "<html><body><p>SQLite BM25 arama</p></body></html>",
    )
    .unwrap();
    fs::write(docs.join("bos.txt"), "   ").unwrap();
    fs::write(docs.join("foto.bin"), b"\x00\x01\x02").unwrap();
    // .gitignore sadece git deposu içinde etkin olduğu için .git dizini oluştur
    fs::create_dir_all(docs.join(".git")).unwrap();
    fs::write(docs.join(".gitignore"), "gizli.md\n").unwrap();
    fs::write(docs.join("gizli.md"), "indekslenmemeli").unwrap();

    let db_path = dir.path().join("vec.db");
    let rt = tokio::runtime::Runtime::new().unwrap();
    let summary = rt
        .block_on(local_rag_ingest_dir(
            &db_path,
            "wiki",
            &docs,
            "md,txt,html",
            400,
            50,
            None,
            true,
        ))
        .unwrap();

    assert_eq!(summary.files_indexed, 2);
    assert_eq!(summary.files_skipped, 1);
    assert!(summary.total_chunks >= 2);

    let db = LocalVectorDb::open(&db_path).unwrap();
    let sources = db.list_sources("wiki").unwrap();
    let names: Vec<&str> = sources.iter().map(|s| s.source.as_str()).collect();
    assert!(names.contains(&"rehber.md"));
    assert!(names.contains(&"sub/bilgi.html"));
    assert!(!names.contains(&"gizli.md"));

    // Tekrar çalıştırıldığında replace_source=true ile çift kayıt oluşmamalı
    let summary2 = rt
        .block_on(local_rag_ingest_dir(
            &db_path,
            "wiki",
            &docs,
            "md,txt,html",
            400,
            50,
            None,
            true,
        ))
        .unwrap();
    assert_eq!(summary2.files_indexed, 2);
    let hits = db
        .search_hybrid("wiki", "SQLite BM25", None, 3, 0.5, true)
        .unwrap();
    assert_eq!(hits[0].source, "sub/bilgi.html");
}

#[test]
fn local_vector_db_migrates_legacy_db_to_fts5_and_zero_alloc_cosine() {
    let dir = tempdir().unwrap();
    let db_path = dir.path().join("legacy.db");

    // Eski şema (chunks_fts ve trigger'lar yok) oluştur ve örnek satır ekle
    {
        let conn = rusqlite::Connection::open(&db_path).unwrap();
        conn.execute_batch(
            "CREATE TABLE chunks (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                collection TEXT NOT NULL,
                source TEXT NOT NULL,
                chunk_index INTEGER NOT NULL,
                text TEXT NOT NULL,
                embedding BLOB
            );",
        )
        .unwrap();
        let mut blob = Vec::new();
        for f in [1.0f32, 0.0, 0.0] {
            blob.extend_from_slice(&f.to_le_bytes());
        }
        conn.execute(
            "INSERT INTO chunks (collection, source, chunk_index, text, embedding) VALUES (?1, ?2, ?3, ?4, ?5)",
            rusqlite::params!["legacy", "eski.md", 0i64, "Eski kayit sqlite migrasyon testi", blob],
        )
        .unwrap();
    }

    // LocalVectorDb::open FTS5 sanal tablosunu oluşturup eski satırları rebuild etmeli
    let db = LocalVectorDb::open(&db_path).unwrap();
    let hits = db
        .search_hybrid("legacy", "migrasyon", None, 5, 0.5, false)
        .unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].source, "eski.md");

    // Sıfır-tahsis cosine doğruluk testi
    let mut b = Vec::new();
    for f in [0.6f32, 0.8, 0.0] {
        b.extend_from_slice(&f.to_le_bytes());
    }
    let sim = cosine_similarity_le_bytes(&[1.0, 0.0, 0.0], &b).unwrap();
    assert!((sim - 0.6).abs() < 1e-5);
    assert!(cosine_similarity_le_bytes(&[1.0, 0.0], &b).is_none());
}

#[test]
fn network_shared_client_port_check_probe_and_download_streaming() {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    // İki ayrı Tokio runtime arasında shared_http_client güvenli olmalı
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let stop = Arc::new(AtomicBool::new(false));
    let stop_c = stop.clone();
    std::thread::spawn(move || {
        while !stop_c.load(Ordering::Relaxed) {
            if let Ok((mut s, _)) = listener.accept() {
                std::thread::spawn(move || {
                    let mut buf = [0u8; 1024];
                    let _ = s.set_read_timeout(Some(Duration::from_millis(500)));
                    let _ = s.read(&mut buf);
                    std::thread::sleep(Duration::from_millis(40));
                    let body = r#"{"data":[{"id":"m1"}],"result":{"collections":[{"name":"c1"}]}}"#;
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        body.len(),
                        body
                    );
                    let _ = s.write_all(resp.as_bytes());
                });
            }
        }
    });

    let base_url = format!("http://127.0.0.1:{}", port);
    let rt1 = tokio::runtime::Runtime::new().unwrap();
    rt1.block_on(async {
        let r = run_request(&base_url, HttpMethod::Get, None, vec![])
            .await
            .unwrap();
        assert_eq!(r.status, 200);

        // Tokio runtime içinden senkron run_port_check paniklememeli
        let ports = run_port_check("127.0.0.1", &port.to_string(), 200).unwrap();
        assert_eq!(ports.len(), 1);
        assert!(ports[0].open);

        // Sıralı vs tokio::join! (model + koleksiyon)
        let qcfg = QdrantConfig::new(&base_url, None);
        let t_seq = Instant::now();
        let _ = list_openai_models(&base_url, None).await.unwrap();
        let _ = qdrant_list_collection_names(&qcfg).await.unwrap();
        let seq_ms = t_seq.elapsed().as_millis();

        let t_par = Instant::now();
        let (m_res, c_res) = tokio::join!(
            list_openai_models(&base_url, None),
            qdrant_list_collection_names(&qcfg),
        );
        let par_ms = t_par.elapsed().as_millis();
        assert_eq!(m_res.unwrap(), vec!["m1"]);
        assert_eq!(c_res.unwrap(), vec!["c1"]);
        assert!(par_ms <= seq_ms + 10);

        // run_probe sıra koruma testi
        let urls = format!("{}/a\n{}/b\n{}/c", base_url, base_url, base_url);
        let out = run_probe(&urls).await.unwrap();
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines.len(), 3);
        assert!(lines[0].ends_with("/a"));
        assert!(lines[1].ends_with("/b"));
        assert!(lines[2].ends_with("/c"));
    });
    drop(rt1);

    // İkinci runtime'da aynı URL'ye istek bayat reactor hatası vermemeli
    let rt2 = tokio::runtime::Runtime::new().unwrap();
    let dir = tempdir().unwrap();
    let dl_out = dir.path().join("out.json");
    rt2.block_on(async {
        let dl = run_download(&base_url, &dl_out.to_string_lossy())
            .await
            .unwrap();
        assert!(dl.bytes > 0);
        assert!(dl_out.exists());
    });
    stop.store(true, Ordering::Relaxed);
}
