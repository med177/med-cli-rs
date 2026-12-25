//! Kod editörü için kademeli LSP istemci yardımcıları (`rust-analyzer`, `gopls`,
//! `pyright-langserver`, `typescript-language-server`) ve çevrimdışı yerel RAG indeksleme.

use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// Desteklenen bir LSP sunucusu tanımı.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LspServerSpec {
    pub language: &'static str,
    pub program: &'static str,
    pub args: &'static [&'static str],
    pub install_hint: &'static str,
}

/// LSP `Definition` / `Hover` sorgu türü.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LspQueryKind {
    Definition,
    Hover,
}

/// LSP yanıt sonucu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LspQueryResult {
    Location {
        path: PathBuf,
        line_1: u32,
        col_1: u32,
    },
    HoverText(String),
    Empty,
}

/// Verilen dil kimliği için uygun LSP sunucusu tanımını döner.
pub fn lsp_server_spec_for_language(language: &str) -> Option<LspServerSpec> {
    match language {
        "rust" => Some(LspServerSpec {
            language: "rust",
            program: "rust-analyzer",
            args: &[],
            install_hint: "rustup component add rust-analyzer",
        }),
        "go" => Some(LspServerSpec {
            language: "go",
            program: "gopls",
            args: &[],
            install_hint: "go install golang.org/x/tools/gopls@latest",
        }),
        "python" => Some(LspServerSpec {
            language: "python",
            program: "pyright-langserver",
            args: &["--stdio"],
            install_hint: "npm i -g pyright",
        }),
        "javascript" | "typescript" | "tsx" => Some(LspServerSpec {
            language: "typescript",
            program: "typescript-language-server",
            args: &["--stdio"],
            install_hint: "npm i -g typescript-language-server typescript",
        }),
        _ => None,
    }
}

/// Verilen LSP sunucusunun sistem `PATH`'inde bulunup bulunmadığını kontrol eder.
pub fn is_lsp_server_installed(spec: &LspServerSpec) -> bool {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        Command::new("where")
            .arg(spec.program)
            .creation_flags(0x0800_0000)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    }
    #[cfg(not(target_os = "windows"))]
    {
        Command::new("which")
            .arg(spec.program)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    }
}

/// Yerel dosya yolunu `file://` URI biçimine çevirir.
pub fn path_to_file_uri(path: &Path) -> String {
    let raw = path.to_string_lossy().replace('\\', "/");
    let stripped = raw.strip_prefix("//?/").unwrap_or(&raw);
    if stripped.starts_with('/') {
        format!("file://{}", stripped)
    } else {
        format!("file:///{}", stripped)
    }
}

/// `file://` URI dizgisini yerel `PathBuf` değerine çevirir.
pub fn file_uri_to_path(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let decoded = crate::tools::devtools::url_decode(rest).unwrap_or_else(|_| rest.to_string());
    #[cfg(target_os = "windows")]
    {
        let trimmed = decoded.strip_prefix('/').unwrap_or(&decoded);
        if trimmed.len() >= 2 && trimmed.as_bytes()[1] == b':' {
            return Some(PathBuf::from(trimmed.replace('/', "\\")));
        }
    }
    Some(PathBuf::from(decoded))
}

fn write_lsp_message<W: Write>(writer: &mut W, payload: &Value) -> Result<()> {
    let body = serde_json::to_vec(payload)?;
    let header = format!("Content-Length: {}\r\n\r\n", body.len());
    writer.write_all(header.as_bytes())?;
    writer.write_all(&body)?;
    writer.flush()?;
    Ok(())
}

fn read_lsp_message<R: BufRead>(reader: &mut R) -> Result<Value> {
    let mut content_len: Option<usize> = None;
    loop {
        let mut line = String::new();
        let n = reader.read_line(&mut line)?;
        if n == 0 {
            bail!("LSP bağlantısı beklenmedik şekilde kapandı.");
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            break;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            if k.eq_ignore_ascii_case("Content-Length") {
                content_len = v.trim().parse::<usize>().ok();
            }
        }
    }
    let len = content_len.context("LSP Content-Length başlığı eksik.")?;
    let mut buf = vec![0u8; len];
    reader.read_exact(&mut buf)?;
    let val: Value = serde_json::from_slice(&buf)?;
    Ok(val)
}

/// Bir dosyadaki `(line_0, col_0)` konumu için tek seferlik (zaman aşımlı) LSP sorgusu çalıştırır.
#[allow(clippy::too_many_arguments)]
pub fn run_lsp_query(
    root: &Path,
    file: &Path,
    language: &str,
    content: &str,
    line_0: u32,
    col_0: u32,
    kind: LspQueryKind,
    timeout: Duration,
) -> Result<LspQueryResult> {
    let Some(spec) = lsp_server_spec_for_language(language) else {
        bail!("Bu dil ({}) için tanımlı LSP sunucusu yok.", language);
    };
    if !is_lsp_server_installed(&spec) {
        bail!(
            "'{}' sistemde bulunamadı. Kurulum: {}",
            spec.program,
            spec.install_hint
        );
    }

    let mut cmd = Command::new(spec.program);
    cmd.args(spec.args)
        .current_dir(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }

    let mut child = cmd
        .spawn()
        .with_context(|| format!("LSP sunucusu başlatılamadı: {}", spec.program))?;
    let mut stdin = child.stdin.take().context("LSP stdin alınamadı")?;
    let stdout = child.stdout.take().context("LSP stdout alınamadı")?;

    let (tx, rx) = mpsc::channel::<Result<Value>>();
    std::thread::spawn(move || {
        let mut reader = BufReader::new(stdout);
        loop {
            match read_lsp_message(&mut reader) {
                Ok(msg) => {
                    if tx.send(Ok(msg)).is_err() {
                        break;
                    }
                }
                Err(e) => {
                    let _ = tx.send(Err(e));
                    break;
                }
            }
        }
    });

    let root_uri = path_to_file_uri(root);
    let file_uri = path_to_file_uri(file);

    let result = (|| -> Result<LspQueryResult> {
        let deadline = Instant::now() + timeout;
        write_lsp_message(
            &mut stdin,
            &json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "initialize",
                "params": {
                    "processId": std::process::id(),
                    "rootUri": root_uri,
                    "capabilities": {}
                }
            }),
        )?;

        // `id == 1` initialize yanıtını bekle.
        loop {
            let rem = deadline.saturating_duration_since(Instant::now());
            if rem.is_zero() {
                bail!("LSP başlatma zaman aşımına uğradı ({}).", spec.program);
            }
            let msg = rx
                .recv_timeout(rem)
                .map_err(|_| anyhow::anyhow!("LSP yanıt vermedi ({}).", spec.program))??;
            if msg.get("id").and_then(|v| v.as_i64()) == Some(1) {
                break;
            }
        }

        write_lsp_message(
            &mut stdin,
            &json!({ "jsonrpc": "2.0", "method": "initialized", "params": {} }),
        )?;
        write_lsp_message(
            &mut stdin,
            &json!({
                "jsonrpc": "2.0",
                "method": "textDocument/didOpen",
                "params": {
                    "textDocument": {
                        "uri": file_uri,
                        "languageId": language,
                        "version": 1,
                        "text": content
                    }
                }
            }),
        )?;

        let method = match kind {
            LspQueryKind::Definition => "textDocument/definition",
            LspQueryKind::Hover => "textDocument/hover",
        };
        write_lsp_message(
            &mut stdin,
            &json!({
                "jsonrpc": "2.0",
                "id": 2,
                "method": method,
                "params": {
                    "textDocument": { "uri": file_uri },
                    "position": { "line": line_0, "character": col_0 }
                }
            }),
        )?;

        loop {
            let rem = deadline.saturating_duration_since(Instant::now());
            if rem.is_zero() {
                bail!("LSP sorgusu zaman aşımına uğradı.");
            }
            let msg = rx
                .recv_timeout(rem)
                .map_err(|_| anyhow::anyhow!("LSP sorgu yanıtı alınamadı."))??;
            if msg.get("id").and_then(|v| v.as_i64()) == Some(2) {
                let res = msg.get("result").cloned().unwrap_or(Value::Null);
                return Ok(parse_lsp_query_result(kind, &res));
            }
        }
    })();

    let _ = write_lsp_message(
        &mut stdin,
        &json!({ "jsonrpc": "2.0", "id": 3, "method": "shutdown" }),
    );
    let _ = write_lsp_message(&mut stdin, &json!({ "jsonrpc": "2.0", "method": "exit" }));
    let _ = child.kill();
    let _ = child.wait();
    result
}

/// LSP `result` JSON nesnesini sade `LspQueryResult` tipine dönüştürür.
pub fn parse_lsp_query_result(kind: LspQueryKind, result: &Value) -> LspQueryResult {
    match kind {
        LspQueryKind::Definition => {
            let loc = if let Some(arr) = result.as_array() {
                arr.first()
            } else if result.is_object() {
                Some(result)
            } else {
                None
            };
            let Some(loc) = loc else {
                return LspQueryResult::Empty;
            };
            let uri = loc
                .get("uri")
                .or_else(|| loc.get("targetUri"))
                .and_then(|v| v.as_str());
            let range = loc
                .get("range")
                .or_else(|| loc.get("targetSelectionRange"))
                .or_else(|| loc.get("targetRange"));
            let line = range
                .and_then(|r| r.pointer("/start/line"))
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as u32
                + 1;
            let col = range
                .and_then(|r| r.pointer("/start/character"))
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as u32
                + 1;
            match uri.and_then(file_uri_to_path) {
                Some(path) => LspQueryResult::Location {
                    path,
                    line_1: line,
                    col_1: col,
                },
                None => LspQueryResult::Empty,
            }
        }
        LspQueryKind::Hover => {
            let Some(contents) = result.get("contents") else {
                return LspQueryResult::Empty;
            };
            if let Some(s) = contents.as_str() {
                return LspQueryResult::HoverText(s.to_string());
            }
            if let Some(val) = contents.get("value").and_then(|v| v.as_str()) {
                return LspQueryResult::HoverText(val.to_string());
            }
            if let Some(arr) = contents.as_array() {
                let joined = arr
                    .iter()
                    .filter_map(|item| {
                        item.as_str()
                            .or_else(|| item.get("value").and_then(|v| v.as_str()))
                    })
                    .collect::<Vec<_>>()
                    .join("\n\n");
                if !joined.is_empty() {
                    return LspQueryResult::HoverText(joined);
                }
            }
            LspQueryResult::Empty
        }
    }
}

/// Yerel SQLite RAG (`LocalVectorDb`) ile proje klasörünü çevrimdışı (API anahtarsız) indeksler
/// ve BM25 hibrit araması yapar.
pub fn query_editor_project_rag(
    root: &Path,
    question: &str,
    reindex: bool,
    limit: usize,
) -> Result<Vec<crate::tools::vector::RagSourceHit>> {
    use crate::tools::editor::list_editor_files_recursive;
    use crate::tools::files::{run_hash_text, HashAlgorithm};
    use crate::tools::vector::chunk_text;
    use crate::tools::vector_roadmap::LocalVectorDb;

    if !root.is_dir() {
        bail!("Proje klasörü bulunamadı: {}", root.display());
    }
    let key_hex: String = run_hash_text(&root.display().to_string(), HashAlgorithm::Sha256, None)
        .digest
        .chars()
        .take(12)
        .collect();
    let db_dir = std::env::temp_dir().join("zez_editor_rag");
    std::fs::create_dir_all(&db_dir)?;
    let db_path = db_dir.join(format!("proj_{}.db", key_hex));

    let mut db = LocalVectorDb::open(&db_path)?;
    let collection = "project";
    let existing = db.list_sources(collection)?;

    if reindex || existing.is_empty() {
        let allowed_ext = [
            "rs", "go", "py", "js", "ts", "tsx", "jsx", "md", "txt", "toml", "json", "yaml", "yml",
            "html", "css", "sql",
        ];
        let files = list_editor_files_recursive(root, 400, false, true)?;
        for entry in files {
            if entry.size > 256 * 1024 {
                continue;
            }
            let ext = entry
                .path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_lowercase())
                .unwrap_or_default();
            if !allowed_ext.contains(&ext.as_str()) {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&entry.path) else {
                continue;
            };
            let rel = entry
                .path
                .strip_prefix(root)
                .unwrap_or(&entry.path)
                .to_string_lossy()
                .replace('\\', "/");
            let Ok(chunks) = chunk_text(&text, 800, 100, Some(&rel)) else {
                continue;
            };
            let texts: Vec<String> = chunks.into_iter().map(|c| c.text).collect();
            if !texts.is_empty() {
                db.upsert_chunks(collection, &rel, &texts, None, true)?;
            }
        }
    }

    if question.trim().is_empty() {
        return Ok(Vec::new());
    }
    db.search_hybrid(collection, question, None, limit, 0.0, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lsp_helpers_and_framing() {
        assert_eq!(
            lsp_server_spec_for_language("rust").map(|s| s.program),
            Some("rust-analyzer")
        );
        assert_eq!(
            lsp_server_spec_for_language("go").map(|s| s.program),
            Some("gopls")
        );
        assert!(lsp_server_spec_for_language("unknown").is_none());

        let hover = json!({ "contents": { "kind": "markdown", "value": "fn main()" } });
        assert_eq!(
            parse_lsp_query_result(LspQueryKind::Hover, &hover),
            LspQueryResult::HoverText("fn main()".to_string())
        );

        let def = json!([{
            "uri": "file:///tmp/demo.rs",
            "range": { "start": { "line": 4, "character": 2 } }
        }]);
        match parse_lsp_query_result(LspQueryKind::Definition, &def) {
            LspQueryResult::Location { line_1, col_1, .. } => {
                assert_eq!(line_1, 5);
                assert_eq!(col_1, 3);
            }
            other => panic!("beklenmeyen sonuç: {:?}", other),
        }

        let mut buf = Vec::new();
        write_lsp_message(&mut buf, &json!({ "ok": true })).expect("write");
        let parsed = read_lsp_message(&mut BufReader::new(buf.as_slice())).expect("read");
        assert_eq!(parsed.get("ok").and_then(|v| v.as_bool()), Some(true));
    }
}
