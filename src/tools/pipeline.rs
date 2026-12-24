//! İş akışı / zincirleme (`pipe`) motoru.
//! Bir adımın çıktısı sonraki adımın girdisi olarak aktarılır.

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::Path;

use crate::tools::devtools::{run_encode, run_json, EncodeAction, EncodeKind, JsonAction};
use crate::tools::devtools_extra::{run_format_convert, DataFormat};
use crate::tools::devtools_more::{
    run_curl_parse, run_escape, run_jq, run_markdown_to_html, run_sql_format, run_text_tool,
    EscapeKind, TextAction,
};
use crate::tools::devtools_roadmap::{csv_to_json, run_csv_parse, run_http_snippet, SnippetLang};
use crate::tools::files::{run_hash_text, HashAlgorithm};
use crate::tools::network::{run_request, HttpMethod};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipelineStepTrace {
    pub step: usize,
    pub spec: String,
    pub output_preview: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipelineReport {
    pub steps: Vec<PipelineStepTrace>,
    pub output: String,
}

/// Metin adımlarını (`"json-pretty | jq:users[0].email | hash:sha256"`) sırayla çalıştırır.
pub async fn run_pipeline(initial_input: &str, step_specs: &[String]) -> Result<PipelineReport> {
    if step_specs.is_empty() {
        bail!(
            "İş akışı için en az bir adım belirtilmelidir (ör. json-pretty, jq:path, hash:sha256)."
        );
    }
    let mut current = initial_input.to_string();
    let mut traces = Vec::with_capacity(step_specs.len());

    for (idx, raw_spec) in step_specs.iter().enumerate() {
        let spec = raw_spec.trim();
        if spec.is_empty() {
            continue;
        }
        let (op, arg) = match spec.split_once(':') {
            Some((a, b)) => (a.trim().to_ascii_lowercase(), b.trim()),
            None => (spec.to_ascii_lowercase(), ""),
        };

        current = match op.as_str() {
            "request" | "get" => {
                let url = if arg.is_empty() { current.trim() } else { arg };
                let resp = run_request(url, HttpMethod::Get, None, Vec::new()).await?;
                resp.body
            }
            "json" | "json-pretty" => run_json(&current, JsonAction::Format)?,
            "json-minify" | "minify" => run_json(&current, JsonAction::Minify)?,
            "json-validate" => run_json(&current, JsonAction::Validate)?,
            "jq" => {
                if arg.is_empty() {
                    bail!("'jq:<sorgu>' biçiminde bir sorgu belirtin.");
                }
                run_jq(&current, arg)?
            }
            "hash" => {
                let algo = match arg.to_ascii_lowercase().as_str() {
                    "" | "sha256" | "sha-256" => HashAlgorithm::Sha256,
                    "md5" => HashAlgorithm::Md5,
                    other => bail!("Desteklenmeyen hash algoritması: {} (sha256, md5)", other),
                };
                run_hash_text(&current, algo, None).digest
            }
            "base64-encode" | "b64e" => run_encode(&current, EncodeKind::Base64, EncodeAction::Encode)?,
            "base64-decode" | "b64d" => run_encode(&current, EncodeKind::Base64, EncodeAction::Decode)?,
            "url-encode" => run_encode(&current, EncodeKind::Url, EncodeAction::Encode)?,
            "url-decode" => run_encode(&current, EncodeKind::Url, EncodeAction::Decode)?,
            "upper" => run_text_tool(&current, TextAction::Upper),
            "lower" => run_text_tool(&current, TextAction::Lower),
            "trim" => current.trim().to_string(),
            "stats" => run_text_tool(&current, TextAction::Stats),
            "md" | "markdown" => run_markdown_to_html(&current),
            "sql" => run_sql_format(&current, false),
            "curl" => run_curl_parse(&current)?,
            "snippet" => {
                let lang = match arg.to_ascii_lowercase().as_str() {
                    "" | "rust" => SnippetLang::Rust,
                    "python" | "py" => SnippetLang::Python,
                    "js" | "javascript" => SnippetLang::Js,
                    "go" => SnippetLang::Go,
                    other => bail!("Desteklenmeyen snippet dili: {}", other),
                };
                run_http_snippet(&current, lang)?
            }
            "csv-json" => {
                let rep = run_csv_parse(&current, ',', if arg.is_empty() { None } else { Some(arg) }, 0)?;
                serde_json::to_string_pretty(&csv_to_json(&rep))?
            }
            "yaml" | "json-yaml" => run_format_convert(&current, DataFormat::Json, DataFormat::Yaml)?,
            "toml" | "json-toml" => run_format_convert(&current, DataFormat::Json, DataFormat::Toml)?,
            "escape" => run_escape(&current, EscapeKind::Json, true)?,
            "unescape" => run_escape(&current, EscapeKind::Json, false)?,
            "json-keys" => {
                let v: Value = serde_json::from_str(&current)?;
                let keys: Vec<String> = v
                    .as_object()
                    .map(|m| m.keys().cloned().collect())
                    .unwrap_or_default();
                keys.join("\n")
            }
            other => bail!(
                "Bilinmeyen pipe adımı: '{}'. Örnekler: request, json-pretty, json-minify, jq:<yol>, hash:sha256, b64e, b64d, url-encode, csv-json, yaml, toml, snippet:rust, md, sql, upper, lower, trim, stats, escape",
                other
            ),
        };

        let preview = if current.chars().count() > 160 {
            format!("{}...", current.chars().take(160).collect::<String>())
        } else {
            current.clone()
        };
        traces.push(PipelineStepTrace {
            step: idx + 1,
            spec: spec.to_string(),
            output_preview: preview,
        });
    }

    Ok(PipelineReport {
        steps: traces,
        output: current,
    })
}

/// JSON veya YAML iş akışı dosyası tanımı (`zez pipe --workflow <dosya>`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct WorkflowSpec {
    pub name: String,
    pub description: String,
    pub input: Option<String>,
    pub steps: Vec<String>,
}

/// JSON veya YAML biçimindeki bir iş akışı dosyasını okuyup doğrular.
pub fn load_workflow_file(path: &Path) -> Result<WorkflowSpec> {
    let raw = fs::read_to_string(path)
        .with_context(|| format!("İş akışı dosyası okunamadı: {}", path.display()))?;
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let spec: WorkflowSpec = if matches!(ext.as_str(), "yaml" | "yml") {
        serde_yaml_ng::from_str(&raw)
            .with_context(|| format!("YAML iş akışı ayrıştırılamadı: {}", path.display()))?
    } else {
        serde_json::from_str(&raw)
            .with_context(|| format!("JSON iş akışı ayrıştırılamadı: {}", path.display()))?
    };
    if spec.steps.is_empty() {
        bail!("İş akışı dosyasında en az bir adım ('steps') tanımlanmalıdır.");
    }
    Ok(spec)
}

/// Kayıtlı bir JSON/YAML iş akışı dosyasını çalıştırır (`input_override` varsa dosyadaki girdiyi ezer).
pub async fn run_workflow_file(
    path: &Path,
    input_override: Option<&str>,
) -> Result<PipelineReport> {
    let spec = load_workflow_file(path)?;
    let initial = input_override
        .map(str::to_string)
        .or(spec.input)
        .unwrap_or_default();
    run_pipeline(&initial, &spec.steps).await
}
