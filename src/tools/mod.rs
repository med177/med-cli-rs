pub mod config;
pub mod devtools;
pub mod devtools_extra;
pub mod devtools_more;
pub mod devtools_plus;
pub mod files;
pub mod files_extra;
pub mod files_more;
pub mod network;
pub mod network_extra;
pub mod network_more;

use anyhow::Result;
use std::fs;

/// Metin parametresi veya dosya yolundan girdi içeriğini okur.
/// Dosya yolu verilirse öncelikle dosyadan UTF-8 olarak okunur.
pub fn resolve_text_or_file(
    text: Option<String>,
    file: Option<&str>,
    field_name: &str,
) -> Result<String> {
    if let Some(path) = file.map(str::trim).filter(|s| !s.is_empty()) {
        return fs::read_to_string(path)
            .map_err(|e| anyhow::anyhow!("Girdi dosyası okunamadı ({}): {}", path, e));
    }
    match text {
        Some(t) => Ok(t),
        None => anyhow::bail!(
            "Lütfen {} metnini girin veya --file <yol> ile bir dosya belirtin.",
            field_name
        ),
    }
}
