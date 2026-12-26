//! Tüm araç sayfaları için ön ayar (`presets`) kaydetme ve geri yükleme.
//! Güvenlik gereği API anahtarları ve parolalar hiçbir zaman ön ayara yazılmaz.

use std::collections::BTreeMap;

use crate::prelude::*;

fn gi(map: &mut BTreeMap<String, String>, key: &str, ent: Option<&Entity<InputState>>, cx: &App) {
    if let Some(ent) = ent {
        map.insert(key.to_string(), ent.read(cx).value().to_string());
    }
}

fn gt(
    map: &mut BTreeMap<String, String>,
    key: &str,
    ent: Option<&Entity<TextareaState>>,
    cx: &App,
) {
    if let Some(ent) = ent {
        map.insert(key.to_string(), ent.read(cx).value().to_string());
    }
}

fn si(
    map: &BTreeMap<String, String>,
    key: &str,
    ent: Option<&Entity<InputState>>,
    window: &mut Window,
    cx: &mut Context<MedCliApp>,
) {
    if let (Some(v), Some(ent)) = (map.get(key), ent) {
        ent.update(cx, |s, cx| s.set_value(v.clone(), window, cx));
    }
}

fn st(
    map: &BTreeMap<String, String>,
    key: &str,
    ent: Option<&Entity<TextareaState>>,
    window: &mut Window,
    cx: &mut Context<MedCliApp>,
) {
    if let (Some(v), Some(ent)) = (map.get(key), ent) {
        ent.update(cx, |s, cx| s.set_value(v.clone(), window, cx));
    }
}

impl MedCliApp {
    /// Etkin sayfanın güvenli (anahtar/parolasız) form alanlarını ön ayar haritasına aktarır.
    pub(crate) fn snapshot_page_preset(&self, page: Page, cx: &App) -> BTreeMap<String, String> {
        let mut m = BTreeMap::new();
        match page {
            // Ağ & Güvenlik
            Page::Request => {
                gi(
                    &mut m,
                    "req_url",
                    self.net_forms.as_deref().map(|f| &f.req_url),
                    cx,
                );
                gt(
                    &mut m,
                    "req_headers",
                    self.net_forms.as_deref().map(|f| &f.req_headers),
                    cx,
                );
                gt(
                    &mut m,
                    "req_body",
                    self.net_forms.as_deref().map(|f| &f.req_body),
                    cx,
                );
            }
            Page::Ping => {
                gi(
                    &mut m,
                    "ping_host",
                    self.net_forms.as_deref().map(|f| &f.ping_host),
                    cx,
                );
                gi(
                    &mut m,
                    "ping_count",
                    self.net_forms.as_deref().map(|f| &f.ping_count),
                    cx,
                );
            }
            Page::Port => {
                gi(
                    &mut m,
                    "port_host",
                    self.net_forms.as_deref().map(|f| &f.port_host),
                    cx,
                );
                gi(
                    &mut m,
                    "port_list",
                    self.net_forms.as_deref().map(|f| &f.port_list),
                    cx,
                );
                gi(
                    &mut m,
                    "port_timeout",
                    self.net_forms.as_deref().map(|f| &f.port_timeout),
                    cx,
                );
            }
            Page::Download => {
                gi(
                    &mut m,
                    "dl_url",
                    self.net_forms.as_deref().map(|f| &f.dl_url),
                    cx,
                );
                gi(
                    &mut m,
                    "dl_output",
                    self.net_forms.as_deref().map(|f| &f.dl_output),
                    cx,
                );
            }
            Page::Dns => {
                gi(
                    &mut m,
                    "dns_domain",
                    self.net_forms.as_deref().map(|f| &f.dns_domain),
                    cx,
                );
                gi(
                    &mut m,
                    "dns_server",
                    self.net_forms.as_deref().map(|f| &f.dns_server),
                    cx,
                );
            }
            Page::Tls => {
                gi(
                    &mut m,
                    "tls_host",
                    self.net_forms.as_deref().map(|f| &f.tls_host),
                    cx,
                );
                gi(
                    &mut m,
                    "tls_port",
                    self.net_forms.as_deref().map(|f| &f.tls_port),
                    cx,
                );
            }
            Page::Headers => gi(
                &mut m,
                "headers_url",
                self.net_forms.as_deref().map(|f| &f.headers_url),
                cx,
            ),
            Page::Subnet => gi(
                &mut m,
                "subnet_cidr",
                self.net_forms.as_deref().map(|f| &f.subnet_cidr),
                cx,
            ),
            Page::Whois => {
                gi(
                    &mut m,
                    "whois_query",
                    self.net_forms.as_deref().map(|f| &f.whois_query),
                    cx,
                );
                gi(
                    &mut m,
                    "whois_server",
                    self.net_forms.as_deref().map(|f| &f.whois_server),
                    cx,
                );
            }
            Page::Serve => {
                gi(
                    &mut m,
                    "serve_dir",
                    self.net_forms.as_deref().map(|f| &f.serve_dir),
                    cx,
                );
                gi(
                    &mut m,
                    "serve_bind",
                    self.net_forms.as_deref().map(|f| &f.serve_bind),
                    cx,
                );
                gi(
                    &mut m,
                    "serve_port",
                    self.net_forms.as_deref().map(|f| &f.serve_port),
                    cx,
                );
            }
            Page::Bench => {
                gi(
                    &mut m,
                    "bench_url",
                    self.net_forms.as_deref().map(|f| &f.bench_url),
                    cx,
                );
                gi(
                    &mut m,
                    "bench_total",
                    self.net_forms.as_deref().map(|f| &f.bench_total),
                    cx,
                );
                gi(
                    &mut m,
                    "bench_conc",
                    self.net_forms.as_deref().map(|f| &f.bench_conc),
                    cx,
                );
            }
            Page::Lookup => gi(
                &mut m,
                "lookup_code",
                self.net_forms.as_deref().map(|f| &f.lookup_code),
                cx,
            ),
            Page::Mac => {
                gi(
                    &mut m,
                    "mac_input",
                    self.net_forms.as_deref().map(|f| &f.mac_input),
                    cx,
                );
                gi(
                    &mut m,
                    "mac_count",
                    self.net_forms.as_deref().map(|f| &f.mac_count),
                    cx,
                );
            }
            Page::Probe => gt(
                &mut m,
                "probe_urls",
                self.net_forms.as_deref().map(|f| &f.probe_urls),
                cx,
            ),
            Page::Ws => {
                gi(
                    &mut m,
                    "ws_url",
                    self.net_forms.as_deref().map(|f| &f.ws_url),
                    cx,
                );
                gt(
                    &mut m,
                    "ws_message",
                    self.net_forms.as_deref().map(|f| &f.ws_message),
                    cx,
                );
            }
            Page::Crypto => {
                gi(
                    &mut m,
                    "crypto_input",
                    self.net_forms.as_deref().map(|f| &f.crypto_input),
                    cx,
                );
                gi(
                    &mut m,
                    "crypto_iters",
                    self.net_forms.as_deref().map(|f| &f.crypto_iters),
                    cx,
                );
            }
            Page::PortProc => {
                gi(
                    &mut m,
                    "pp_port",
                    self.net_forms.as_deref().map(|f| &f.pp_port),
                    cx,
                );
                gi(
                    &mut m,
                    "pp_kill_pid",
                    self.net_forms.as_deref().map(|f| &f.pp_kill_pid),
                    cx,
                );
            }
            // Dosya & Sistem
            Page::Copy => {
                gi(
                    &mut m,
                    "copy_source",
                    self.files_forms.as_deref().map(|f| &f.copy_source),
                    cx,
                );
                gi(
                    &mut m,
                    "copy_destination",
                    self.files_forms.as_deref().map(|f| &f.copy_destination),
                    cx,
                );
                m.insert("copy_recursive".into(), self.copy_recursive.to_string());
            }
            Page::Hash => {
                gi(
                    &mut m,
                    "hash_file",
                    self.files_forms.as_deref().map(|f| &f.hash_file),
                    cx,
                );
                gt(
                    &mut m,
                    "hash_text",
                    self.files_forms.as_deref().map(|f| &f.hash_text),
                    cx,
                );
                gi(
                    &mut m,
                    "hash_expected",
                    self.files_forms.as_deref().map(|f| &f.hash_expected),
                    cx,
                );
            }
            Page::Search => {
                gi(
                    &mut m,
                    "search_root",
                    self.files_forms.as_deref().map(|f| &f.search_root),
                    cx,
                );
                gi(
                    &mut m,
                    "search_name",
                    self.files_forms.as_deref().map(|f| &f.search_name),
                    cx,
                );
                gi(
                    &mut m,
                    "search_content",
                    self.files_forms.as_deref().map(|f| &f.search_content),
                    cx,
                );
                gi(
                    &mut m,
                    "search_limit",
                    self.files_forms.as_deref().map(|f| &f.search_limit),
                    cx,
                );
                m.insert(
                    "search_case_sensitive".into(),
                    self.search_case_sensitive.to_string(),
                );
            }
            Page::Du => {
                gi(
                    &mut m,
                    "du_path",
                    self.files_forms.as_deref().map(|f| &f.du_path),
                    cx,
                );
                gi(
                    &mut m,
                    "du_max_items",
                    self.files_forms.as_deref().map(|f| &f.du_max_items),
                    cx,
                );
            }
            Page::Archive => {
                gi(
                    &mut m,
                    "archive_source",
                    self.files_forms.as_deref().map(|f| &f.archive_source),
                    cx,
                );
                gi(
                    &mut m,
                    "archive_dest",
                    self.files_forms.as_deref().map(|f| &f.archive_dest),
                    cx,
                );
            }
            Page::Dedup => gi(
                &mut m,
                "dedup_dir",
                self.files_forms.as_deref().map(|f| &f.dedup_dir),
                cx,
            ),
            Page::Rename => {
                gi(
                    &mut m,
                    "rename_dir",
                    self.files_forms.as_deref().map(|f| &f.rename_dir),
                    cx,
                );
                gi(
                    &mut m,
                    "rename_prefix",
                    self.files_forms.as_deref().map(|f| &f.rename_prefix),
                    cx,
                );
                gi(
                    &mut m,
                    "rename_suffix",
                    self.files_forms.as_deref().map(|f| &f.rename_suffix),
                    cx,
                );
                gi(
                    &mut m,
                    "rename_find",
                    self.files_forms.as_deref().map(|f| &f.rename_find),
                    cx,
                );
                gi(
                    &mut m,
                    "rename_replace",
                    self.files_forms.as_deref().map(|f| &f.rename_replace),
                    cx,
                );
                m.insert("rename_numbered".into(), self.rename_numbered.to_string());
            }
            Page::Watch => {
                gi(
                    &mut m,
                    "watch_path",
                    self.files_forms.as_deref().map(|f| &f.watch_path),
                    cx,
                );
                gi(
                    &mut m,
                    "watch_interval",
                    self.files_forms.as_deref().map(|f| &f.watch_interval),
                    cx,
                );
                gi(
                    &mut m,
                    "watch_max_events",
                    self.files_forms.as_deref().map(|f| &f.watch_max_events),
                    cx,
                );
            }
            Page::Env => {
                gi(
                    &mut m,
                    "env_file",
                    self.files_forms.as_deref().map(|f| &f.env_file),
                    cx,
                );
                gi(
                    &mut m,
                    "env_example",
                    self.files_forms.as_deref().map(|f| &f.env_example),
                    cx,
                );
            }
            Page::Eol => gi(
                &mut m,
                "eol_file",
                self.files_forms.as_deref().map(|f| &f.eol_file),
                cx,
            ),
            Page::Loc => gi(
                &mut m,
                "loc_dir",
                self.files_forms.as_deref().map(|f| &f.loc_dir),
                cx,
            ),
            Page::Split => {
                gi(
                    &mut m,
                    "split_source",
                    self.files_forms.as_deref().map(|f| &f.split_source),
                    cx,
                );
                gi(
                    &mut m,
                    "split_dest",
                    self.files_forms.as_deref().map(|f| &f.split_dest),
                    cx,
                );
                gi(
                    &mut m,
                    "split_chunk_kb",
                    self.files_forms.as_deref().map(|f| &f.split_chunk_kb),
                    cx,
                );
            }
            Page::Ps => {
                gi(
                    &mut m,
                    "ps_filter",
                    self.files_forms.as_deref().map(|f| &f.ps_filter),
                    cx,
                );
                gi(
                    &mut m,
                    "ps_limit",
                    self.files_forms.as_deref().map(|f| &f.ps_limit),
                    cx,
                );
            }
            Page::Clean => gi(
                &mut m,
                "clean_dir",
                self.files_forms.as_deref().map(|f| &f.clean_dir),
                cx,
            ),
            Page::Clip => gt(
                &mut m,
                "clip_text",
                self.files_forms.as_deref().map(|f| &f.clip_text),
                cx,
            ),
            Page::Secrets => {
                gi(
                    &mut m,
                    "secrets_path",
                    self.files_forms.as_deref().map(|f| &f.secrets_path),
                    cx,
                );
                gi(
                    &mut m,
                    "secrets_max",
                    self.files_forms.as_deref().map(|f| &f.secrets_max),
                    cx,
                );
            }
            Page::Tail => {
                gi(
                    &mut m,
                    "tail_file",
                    self.files_forms.as_deref().map(|f| &f.tail_file),
                    cx,
                );
                gi(
                    &mut m,
                    "tail_lines",
                    self.files_forms.as_deref().map(|f| &f.tail_lines),
                    cx,
                );
                gi(
                    &mut m,
                    "tail_filter",
                    self.files_forms.as_deref().map(|f| &f.tail_filter),
                    cx,
                );
                m.insert("tail_ignore_case".into(), self.tail_ignore_case.to_string());
            }
            // Geliştirici Araçları
            Page::Json => gt(
                &mut m,
                "json_input",
                self.dev_forms.as_deref().map(|f| &f.json_input),
                cx,
            ),
            Page::Encode => gt(
                &mut m,
                "encode_input",
                self.dev_forms.as_deref().map(|f| &f.encode_input),
                cx,
            ),
            Page::Jwt => gt(
                &mut m,
                "jwt_input",
                self.dev_forms.as_deref().map(|f| &f.jwt_input),
                cx,
            ),
            Page::JwtSign => gt(
                &mut m,
                "jwt_sign_input",
                self.dev_forms.as_deref().map(|f| &f.jwt_sign_input),
                cx,
            ),
            Page::Gen => {
                gi(
                    &mut m,
                    "gen_count",
                    self.dev_forms.as_deref().map(|f| &f.gen_count),
                    cx,
                );
                gi(
                    &mut m,
                    "gen_length",
                    self.dev_forms.as_deref().map(|f| &f.gen_length),
                    cx,
                );
            }
            Page::Time => gi(
                &mut m,
                "time_input",
                self.dev_forms.as_deref().map(|f| &f.time_input),
                cx,
            ),
            Page::Regex => {
                gi(
                    &mut m,
                    "regex_pattern",
                    self.dev_forms.as_deref().map(|f| &f.regex_pattern),
                    cx,
                );
                gt(
                    &mut m,
                    "regex_text",
                    self.dev_forms.as_deref().map(|f| &f.regex_text),
                    cx,
                );
                m.insert(
                    "regex_ignore_case".into(),
                    self.regex_ignore_case.to_string(),
                );
            }
            Page::Diff => {
                gi(
                    &mut m,
                    "diff_left_file",
                    self.dev_forms.as_deref().map(|f| &f.diff_left_file),
                    cx,
                );
                gi(
                    &mut m,
                    "diff_right_file",
                    self.dev_forms.as_deref().map(|f| &f.diff_right_file),
                    cx,
                );
                gt(
                    &mut m,
                    "diff_left_text",
                    self.dev_forms.as_deref().map(|f| &f.diff_left_text),
                    cx,
                );
                gt(
                    &mut m,
                    "diff_right_text",
                    self.dev_forms.as_deref().map(|f| &f.diff_right_text),
                    cx,
                );
            }
            Page::Convert => gi(
                &mut m,
                "convert_input",
                self.dev_forms.as_deref().map(|f| &f.convert_input),
                cx,
            ),
            Page::Cron => {
                gi(
                    &mut m,
                    "cron_expr",
                    self.dev_forms.as_deref().map(|f| &f.cron_expr),
                    cx,
                );
                gi(
                    &mut m,
                    "cron_count",
                    self.dev_forms.as_deref().map(|f| &f.cron_count),
                    cx,
                );
            }
            Page::Format => gt(
                &mut m,
                "format_input",
                self.dev_forms.as_deref().map(|f| &f.format_input),
                cx,
            ),
            Page::Qr => {
                gi(
                    &mut m,
                    "qr_content",
                    self.dev_forms.as_deref().map(|f| &f.qr_content),
                    cx,
                );
                gi(
                    &mut m,
                    "qr_svg_path",
                    self.dev_forms.as_deref().map(|f| &f.qr_svg_path),
                    cx,
                );
            }
            Page::Mock => gi(
                &mut m,
                "mock_count",
                self.dev_forms.as_deref().map(|f| &f.mock_count),
                cx,
            ),
            Page::Jq => {
                gi(
                    &mut m,
                    "jq_query",
                    self.dev_forms.as_deref().map(|f| &f.jq_query),
                    cx,
                );
                gt(
                    &mut m,
                    "jq_input",
                    self.dev_forms.as_deref().map(|f| &f.jq_input),
                    cx,
                );
            }
            Page::Sql => gt(
                &mut m,
                "sql_input",
                self.dev_forms.as_deref().map(|f| &f.sql_input),
                cx,
            ),
            Page::Curl => gt(
                &mut m,
                "curl_input",
                self.dev_forms.as_deref().map(|f| &f.curl_input),
                cx,
            ),
            Page::Escape => gt(
                &mut m,
                "escape_input",
                self.dev_forms.as_deref().map(|f| &f.escape_input),
                cx,
            ),
            Page::Text => gt(
                &mut m,
                "text_input",
                self.dev_forms.as_deref().map(|f| &f.text_input),
                cx,
            ),
            Page::Md => gt(
                &mut m,
                "md_input",
                self.dev_forms.as_deref().map(|f| &f.md_input),
                cx,
            ),
            Page::Chmod => gi(
                &mut m,
                "chmod_input",
                self.dev_forms.as_deref().map(|f| &f.chmod_input),
                cx,
            ),
            Page::Semver => {
                gi(
                    &mut m,
                    "semver_left",
                    self.dev_forms.as_deref().map(|f| &f.semver_left),
                    cx,
                );
                gi(
                    &mut m,
                    "semver_right",
                    self.dev_forms.as_deref().map(|f| &f.semver_right),
                    cx,
                );
            }
            Page::Hexdump => {
                gi(
                    &mut m,
                    "hexdump_file",
                    self.dev_forms.as_deref().map(|f| &f.hexdump_file),
                    cx,
                );
                gi(
                    &mut m,
                    "hexdump_max",
                    self.dev_forms.as_deref().map(|f| &f.hexdump_max),
                    cx,
                );
            }
            Page::Url => gi(
                &mut m,
                "url_parse_input",
                self.dev_forms.as_deref().map(|f| &f.url_parse_input),
                cx,
            ),
            Page::Cert => gi(
                &mut m,
                "cert_file",
                self.dev_forms.as_deref().map(|f| &f.cert_file),
                cx,
            ),
            Page::Unit => {
                gi(
                    &mut m,
                    "unit_value",
                    self.dev_forms.as_deref().map(|f| &f.unit_value),
                    cx,
                );
                gi(
                    &mut m,
                    "unit_from",
                    self.dev_forms.as_deref().map(|f| &f.unit_from),
                    cx,
                );
                gi(
                    &mut m,
                    "unit_to",
                    self.dev_forms.as_deref().map(|f| &f.unit_to),
                    cx,
                );
            }
            Page::Gitignore => gi(
                &mut m,
                "gitignore_templates",
                self.dev_forms.as_deref().map(|f| &f.gitignore_templates),
                cx,
            ),
            // Vektör DB / RAG (API anahtarları kesinlikle kaydedilmez)
            Page::VectorChat | Page::VectorIngest | Page::VectorManage => {
                gi(
                    &mut m,
                    "vec_qdrant_url",
                    self.vec_forms.as_deref().map(|f| &f.vec_qdrant_url),
                    cx,
                );
                gi(
                    &mut m,
                    "vec_collection",
                    self.vec_forms.as_deref().map(|f| &f.vec_collection),
                    cx,
                );
                gi(
                    &mut m,
                    "vec_embed_url",
                    self.vec_forms.as_deref().map(|f| &f.vec_embed_url),
                    cx,
                );
                gi(
                    &mut m,
                    "vec_embed_model",
                    self.vec_forms.as_deref().map(|f| &f.vec_embed_model),
                    cx,
                );
                gi(
                    &mut m,
                    "vec_chat_url",
                    self.vec_forms.as_deref().map(|f| &f.vec_chat_url),
                    cx,
                );
                gi(
                    &mut m,
                    "vec_chat_model",
                    self.vec_forms.as_deref().map(|f| &f.vec_chat_model),
                    cx,
                );
                gi(
                    &mut m,
                    "vec_limit",
                    self.vec_forms.as_deref().map(|f| &f.vec_limit),
                    cx,
                );
                gi(
                    &mut m,
                    "vec_min_score",
                    self.vec_forms.as_deref().map(|f| &f.vec_min_score),
                    cx,
                );
                gi(
                    &mut m,
                    "vec_chunk_size",
                    self.vec_forms.as_deref().map(|f| &f.vec_chunk_size),
                    cx,
                );
                gi(
                    &mut m,
                    "vec_overlap",
                    self.vec_forms.as_deref().map(|f| &f.vec_overlap),
                    cx,
                );
                gi(
                    &mut m,
                    "vec_ingest_dir",
                    self.vec_forms.as_deref().map(|f| &f.vec_ingest_dir),
                    cx,
                );
                gi(
                    &mut m,
                    "vec_extensions",
                    self.vec_forms.as_deref().map(|f| &f.vec_extensions),
                    cx,
                );
                gi(
                    &mut m,
                    "vec_filter",
                    self.vec_forms.as_deref().map(|f| &f.vec_filter),
                    cx,
                );
                gt(
                    &mut m,
                    "vec_question",
                    self.vec_forms.as_deref().map(|f| &f.vec_question),
                    cx,
                );
            }
            // Yol haritası sayfaları (parola kaydedilmez)
            _ if crate::forms_roadmap::is_roadmap_page(page) => {
                if let Some(rm) = self.roadmap.as_deref() {
                    gi(&mut m, "rm_target", Some(&rm.rm_target), cx);
                    gi(&mut m, "rm_secondary", Some(&rm.rm_secondary), cx);
                    gi(&mut m, "rm_opt1", Some(&rm.rm_opt1), cx);
                    gi(&mut m, "rm_opt2", Some(&rm.rm_opt2), cx);
                    gt(&mut m, "rm_body", Some(&rm.rm_body), cx);
                    m.insert("rm_flag".into(), rm.rm_flag.to_string());
                }
            }
            _ => {}
        }
        m
    }

    /// Kayıtlı ön ayar alanlarını etkin sayfanın formuna geri yükler.
    pub(crate) fn apply_page_preset(
        &mut self,
        page: Page,
        m: &BTreeMap<String, String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let sb = |k: &str| m.get(k).and_then(|v| v.parse::<bool>().ok());
        self.ensure_form_group_for_page(page, window, cx);
        match page {
            Page::Request => {
                si(
                    m,
                    "req_url",
                    self.net_forms.as_deref().map(|f| &f.req_url),
                    window,
                    cx,
                );
                st(
                    m,
                    "req_headers",
                    self.net_forms.as_deref().map(|f| &f.req_headers),
                    window,
                    cx,
                );
                st(
                    m,
                    "req_body",
                    self.net_forms.as_deref().map(|f| &f.req_body),
                    window,
                    cx,
                );
            }
            Page::Ping => {
                si(
                    m,
                    "ping_host",
                    self.net_forms.as_deref().map(|f| &f.ping_host),
                    window,
                    cx,
                );
                si(
                    m,
                    "ping_count",
                    self.net_forms.as_deref().map(|f| &f.ping_count),
                    window,
                    cx,
                );
            }
            Page::Port => {
                si(
                    m,
                    "port_host",
                    self.net_forms.as_deref().map(|f| &f.port_host),
                    window,
                    cx,
                );
                si(
                    m,
                    "port_list",
                    self.net_forms.as_deref().map(|f| &f.port_list),
                    window,
                    cx,
                );
                si(
                    m,
                    "port_timeout",
                    self.net_forms.as_deref().map(|f| &f.port_timeout),
                    window,
                    cx,
                );
            }
            Page::Download => {
                si(
                    m,
                    "dl_url",
                    self.net_forms.as_deref().map(|f| &f.dl_url),
                    window,
                    cx,
                );
                si(
                    m,
                    "dl_output",
                    self.net_forms.as_deref().map(|f| &f.dl_output),
                    window,
                    cx,
                );
            }
            Page::Dns => {
                si(
                    m,
                    "dns_domain",
                    self.net_forms.as_deref().map(|f| &f.dns_domain),
                    window,
                    cx,
                );
                si(
                    m,
                    "dns_server",
                    self.net_forms.as_deref().map(|f| &f.dns_server),
                    window,
                    cx,
                );
            }
            Page::Tls => {
                si(
                    m,
                    "tls_host",
                    self.net_forms.as_deref().map(|f| &f.tls_host),
                    window,
                    cx,
                );
                si(
                    m,
                    "tls_port",
                    self.net_forms.as_deref().map(|f| &f.tls_port),
                    window,
                    cx,
                );
            }
            Page::Headers => si(
                m,
                "headers_url",
                self.net_forms.as_deref().map(|f| &f.headers_url),
                window,
                cx,
            ),
            Page::Subnet => si(
                m,
                "subnet_cidr",
                self.net_forms.as_deref().map(|f| &f.subnet_cidr),
                window,
                cx,
            ),
            Page::Whois => {
                si(
                    m,
                    "whois_query",
                    self.net_forms.as_deref().map(|f| &f.whois_query),
                    window,
                    cx,
                );
                si(
                    m,
                    "whois_server",
                    self.net_forms.as_deref().map(|f| &f.whois_server),
                    window,
                    cx,
                );
            }
            Page::Serve => {
                si(
                    m,
                    "serve_dir",
                    self.net_forms.as_deref().map(|f| &f.serve_dir),
                    window,
                    cx,
                );
                si(
                    m,
                    "serve_bind",
                    self.net_forms.as_deref().map(|f| &f.serve_bind),
                    window,
                    cx,
                );
                si(
                    m,
                    "serve_port",
                    self.net_forms.as_deref().map(|f| &f.serve_port),
                    window,
                    cx,
                );
            }
            Page::Bench => {
                si(
                    m,
                    "bench_url",
                    self.net_forms.as_deref().map(|f| &f.bench_url),
                    window,
                    cx,
                );
                si(
                    m,
                    "bench_total",
                    self.net_forms.as_deref().map(|f| &f.bench_total),
                    window,
                    cx,
                );
                si(
                    m,
                    "bench_conc",
                    self.net_forms.as_deref().map(|f| &f.bench_conc),
                    window,
                    cx,
                );
            }
            Page::Lookup => si(
                m,
                "lookup_code",
                self.net_forms.as_deref().map(|f| &f.lookup_code),
                window,
                cx,
            ),
            Page::Mac => {
                si(
                    m,
                    "mac_input",
                    self.net_forms.as_deref().map(|f| &f.mac_input),
                    window,
                    cx,
                );
                si(
                    m,
                    "mac_count",
                    self.net_forms.as_deref().map(|f| &f.mac_count),
                    window,
                    cx,
                );
            }
            Page::Probe => st(
                m,
                "probe_urls",
                self.net_forms.as_deref().map(|f| &f.probe_urls),
                window,
                cx,
            ),
            Page::Ws => {
                si(
                    m,
                    "ws_url",
                    self.net_forms.as_deref().map(|f| &f.ws_url),
                    window,
                    cx,
                );
                st(
                    m,
                    "ws_message",
                    self.net_forms.as_deref().map(|f| &f.ws_message),
                    window,
                    cx,
                );
            }
            Page::Crypto => {
                si(
                    m,
                    "crypto_input",
                    self.net_forms.as_deref().map(|f| &f.crypto_input),
                    window,
                    cx,
                );
                si(
                    m,
                    "crypto_iters",
                    self.net_forms.as_deref().map(|f| &f.crypto_iters),
                    window,
                    cx,
                );
            }
            Page::PortProc => {
                si(
                    m,
                    "pp_port",
                    self.net_forms.as_deref().map(|f| &f.pp_port),
                    window,
                    cx,
                );
                si(
                    m,
                    "pp_kill_pid",
                    self.net_forms.as_deref().map(|f| &f.pp_kill_pid),
                    window,
                    cx,
                );
            }
            Page::Copy => {
                si(
                    m,
                    "copy_source",
                    self.files_forms.as_deref().map(|f| &f.copy_source),
                    window,
                    cx,
                );
                si(
                    m,
                    "copy_destination",
                    self.files_forms.as_deref().map(|f| &f.copy_destination),
                    window,
                    cx,
                );
                if let Some(b) = sb("copy_recursive") {
                    self.copy_recursive = b;
                }
            }
            Page::Hash => {
                si(
                    m,
                    "hash_file",
                    self.files_forms.as_deref().map(|f| &f.hash_file),
                    window,
                    cx,
                );
                st(
                    m,
                    "hash_text",
                    self.files_forms.as_deref().map(|f| &f.hash_text),
                    window,
                    cx,
                );
                si(
                    m,
                    "hash_expected",
                    self.files_forms.as_deref().map(|f| &f.hash_expected),
                    window,
                    cx,
                );
            }
            Page::Search => {
                si(
                    m,
                    "search_root",
                    self.files_forms.as_deref().map(|f| &f.search_root),
                    window,
                    cx,
                );
                si(
                    m,
                    "search_name",
                    self.files_forms.as_deref().map(|f| &f.search_name),
                    window,
                    cx,
                );
                si(
                    m,
                    "search_content",
                    self.files_forms.as_deref().map(|f| &f.search_content),
                    window,
                    cx,
                );
                si(
                    m,
                    "search_limit",
                    self.files_forms.as_deref().map(|f| &f.search_limit),
                    window,
                    cx,
                );
                if let Some(b) = sb("search_case_sensitive") {
                    self.search_case_sensitive = b;
                }
            }
            Page::Du => {
                si(
                    m,
                    "du_path",
                    self.files_forms.as_deref().map(|f| &f.du_path),
                    window,
                    cx,
                );
                si(
                    m,
                    "du_max_items",
                    self.files_forms.as_deref().map(|f| &f.du_max_items),
                    window,
                    cx,
                );
            }
            Page::Archive => {
                si(
                    m,
                    "archive_source",
                    self.files_forms.as_deref().map(|f| &f.archive_source),
                    window,
                    cx,
                );
                si(
                    m,
                    "archive_dest",
                    self.files_forms.as_deref().map(|f| &f.archive_dest),
                    window,
                    cx,
                );
            }
            Page::Dedup => si(
                m,
                "dedup_dir",
                self.files_forms.as_deref().map(|f| &f.dedup_dir),
                window,
                cx,
            ),
            Page::Rename => {
                si(
                    m,
                    "rename_dir",
                    self.files_forms.as_deref().map(|f| &f.rename_dir),
                    window,
                    cx,
                );
                si(
                    m,
                    "rename_prefix",
                    self.files_forms.as_deref().map(|f| &f.rename_prefix),
                    window,
                    cx,
                );
                si(
                    m,
                    "rename_suffix",
                    self.files_forms.as_deref().map(|f| &f.rename_suffix),
                    window,
                    cx,
                );
                si(
                    m,
                    "rename_find",
                    self.files_forms.as_deref().map(|f| &f.rename_find),
                    window,
                    cx,
                );
                si(
                    m,
                    "rename_replace",
                    self.files_forms.as_deref().map(|f| &f.rename_replace),
                    window,
                    cx,
                );
                if let Some(b) = sb("rename_numbered") {
                    self.rename_numbered = b;
                }
            }
            Page::Watch => {
                si(
                    m,
                    "watch_path",
                    self.files_forms.as_deref().map(|f| &f.watch_path),
                    window,
                    cx,
                );
                si(
                    m,
                    "watch_interval",
                    self.files_forms.as_deref().map(|f| &f.watch_interval),
                    window,
                    cx,
                );
                si(
                    m,
                    "watch_max_events",
                    self.files_forms.as_deref().map(|f| &f.watch_max_events),
                    window,
                    cx,
                );
            }
            Page::Env => {
                si(
                    m,
                    "env_file",
                    self.files_forms.as_deref().map(|f| &f.env_file),
                    window,
                    cx,
                );
                si(
                    m,
                    "env_example",
                    self.files_forms.as_deref().map(|f| &f.env_example),
                    window,
                    cx,
                );
            }
            Page::Eol => si(
                m,
                "eol_file",
                self.files_forms.as_deref().map(|f| &f.eol_file),
                window,
                cx,
            ),
            Page::Loc => si(
                m,
                "loc_dir",
                self.files_forms.as_deref().map(|f| &f.loc_dir),
                window,
                cx,
            ),
            Page::Split => {
                si(
                    m,
                    "split_source",
                    self.files_forms.as_deref().map(|f| &f.split_source),
                    window,
                    cx,
                );
                si(
                    m,
                    "split_dest",
                    self.files_forms.as_deref().map(|f| &f.split_dest),
                    window,
                    cx,
                );
                si(
                    m,
                    "split_chunk_kb",
                    self.files_forms.as_deref().map(|f| &f.split_chunk_kb),
                    window,
                    cx,
                );
            }
            Page::Ps => {
                si(
                    m,
                    "ps_filter",
                    self.files_forms.as_deref().map(|f| &f.ps_filter),
                    window,
                    cx,
                );
                si(
                    m,
                    "ps_limit",
                    self.files_forms.as_deref().map(|f| &f.ps_limit),
                    window,
                    cx,
                );
            }
            Page::Clean => si(
                m,
                "clean_dir",
                self.files_forms.as_deref().map(|f| &f.clean_dir),
                window,
                cx,
            ),
            Page::Clip => st(
                m,
                "clip_text",
                self.files_forms.as_deref().map(|f| &f.clip_text),
                window,
                cx,
            ),
            Page::Secrets => {
                si(
                    m,
                    "secrets_path",
                    self.files_forms.as_deref().map(|f| &f.secrets_path),
                    window,
                    cx,
                );
                si(
                    m,
                    "secrets_max",
                    self.files_forms.as_deref().map(|f| &f.secrets_max),
                    window,
                    cx,
                );
            }
            Page::Tail => {
                si(
                    m,
                    "tail_file",
                    self.files_forms.as_deref().map(|f| &f.tail_file),
                    window,
                    cx,
                );
                si(
                    m,
                    "tail_lines",
                    self.files_forms.as_deref().map(|f| &f.tail_lines),
                    window,
                    cx,
                );
                si(
                    m,
                    "tail_filter",
                    self.files_forms.as_deref().map(|f| &f.tail_filter),
                    window,
                    cx,
                );
                if let Some(b) = sb("tail_ignore_case") {
                    self.tail_ignore_case = b;
                }
            }
            Page::Json => st(
                m,
                "json_input",
                self.dev_forms.as_deref().map(|f| &f.json_input),
                window,
                cx,
            ),
            Page::Encode => st(
                m,
                "encode_input",
                self.dev_forms.as_deref().map(|f| &f.encode_input),
                window,
                cx,
            ),
            Page::Jwt => st(
                m,
                "jwt_input",
                self.dev_forms.as_deref().map(|f| &f.jwt_input),
                window,
                cx,
            ),
            Page::JwtSign => st(
                m,
                "jwt_sign_input",
                self.dev_forms.as_deref().map(|f| &f.jwt_sign_input),
                window,
                cx,
            ),
            Page::Gen => {
                si(
                    m,
                    "gen_count",
                    self.dev_forms.as_deref().map(|f| &f.gen_count),
                    window,
                    cx,
                );
                si(
                    m,
                    "gen_length",
                    self.dev_forms.as_deref().map(|f| &f.gen_length),
                    window,
                    cx,
                );
            }
            Page::Time => si(
                m,
                "time_input",
                self.dev_forms.as_deref().map(|f| &f.time_input),
                window,
                cx,
            ),
            Page::Regex => {
                si(
                    m,
                    "regex_pattern",
                    self.dev_forms.as_deref().map(|f| &f.regex_pattern),
                    window,
                    cx,
                );
                st(
                    m,
                    "regex_text",
                    self.dev_forms.as_deref().map(|f| &f.regex_text),
                    window,
                    cx,
                );
                if let Some(b) = sb("regex_ignore_case") {
                    self.regex_ignore_case = b;
                }
            }
            Page::Diff => {
                si(
                    m,
                    "diff_left_file",
                    self.dev_forms.as_deref().map(|f| &f.diff_left_file),
                    window,
                    cx,
                );
                si(
                    m,
                    "diff_right_file",
                    self.dev_forms.as_deref().map(|f| &f.diff_right_file),
                    window,
                    cx,
                );
                st(
                    m,
                    "diff_left_text",
                    self.dev_forms.as_deref().map(|f| &f.diff_left_text),
                    window,
                    cx,
                );
                st(
                    m,
                    "diff_right_text",
                    self.dev_forms.as_deref().map(|f| &f.diff_right_text),
                    window,
                    cx,
                );
            }
            Page::Convert => si(
                m,
                "convert_input",
                self.dev_forms.as_deref().map(|f| &f.convert_input),
                window,
                cx,
            ),
            Page::Cron => {
                si(
                    m,
                    "cron_expr",
                    self.dev_forms.as_deref().map(|f| &f.cron_expr),
                    window,
                    cx,
                );
                si(
                    m,
                    "cron_count",
                    self.dev_forms.as_deref().map(|f| &f.cron_count),
                    window,
                    cx,
                );
            }
            Page::Format => st(
                m,
                "format_input",
                self.dev_forms.as_deref().map(|f| &f.format_input),
                window,
                cx,
            ),
            Page::Qr => {
                si(
                    m,
                    "qr_content",
                    self.dev_forms.as_deref().map(|f| &f.qr_content),
                    window,
                    cx,
                );
                si(
                    m,
                    "qr_svg_path",
                    self.dev_forms.as_deref().map(|f| &f.qr_svg_path),
                    window,
                    cx,
                );
            }
            Page::Mock => si(
                m,
                "mock_count",
                self.dev_forms.as_deref().map(|f| &f.mock_count),
                window,
                cx,
            ),
            Page::Jq => {
                si(
                    m,
                    "jq_query",
                    self.dev_forms.as_deref().map(|f| &f.jq_query),
                    window,
                    cx,
                );
                st(
                    m,
                    "jq_input",
                    self.dev_forms.as_deref().map(|f| &f.jq_input),
                    window,
                    cx,
                );
            }
            Page::Sql => st(
                m,
                "sql_input",
                self.dev_forms.as_deref().map(|f| &f.sql_input),
                window,
                cx,
            ),
            Page::Curl => st(
                m,
                "curl_input",
                self.dev_forms.as_deref().map(|f| &f.curl_input),
                window,
                cx,
            ),
            Page::Escape => st(
                m,
                "escape_input",
                self.dev_forms.as_deref().map(|f| &f.escape_input),
                window,
                cx,
            ),
            Page::Text => st(
                m,
                "text_input",
                self.dev_forms.as_deref().map(|f| &f.text_input),
                window,
                cx,
            ),
            Page::Md => st(
                m,
                "md_input",
                self.dev_forms.as_deref().map(|f| &f.md_input),
                window,
                cx,
            ),
            Page::Chmod => si(
                m,
                "chmod_input",
                self.dev_forms.as_deref().map(|f| &f.chmod_input),
                window,
                cx,
            ),
            Page::Semver => {
                si(
                    m,
                    "semver_left",
                    self.dev_forms.as_deref().map(|f| &f.semver_left),
                    window,
                    cx,
                );
                si(
                    m,
                    "semver_right",
                    self.dev_forms.as_deref().map(|f| &f.semver_right),
                    window,
                    cx,
                );
            }
            Page::Hexdump => {
                si(
                    m,
                    "hexdump_file",
                    self.dev_forms.as_deref().map(|f| &f.hexdump_file),
                    window,
                    cx,
                );
                si(
                    m,
                    "hexdump_max",
                    self.dev_forms.as_deref().map(|f| &f.hexdump_max),
                    window,
                    cx,
                );
            }
            Page::Url => si(
                m,
                "url_parse_input",
                self.dev_forms.as_deref().map(|f| &f.url_parse_input),
                window,
                cx,
            ),
            Page::Cert => si(
                m,
                "cert_file",
                self.dev_forms.as_deref().map(|f| &f.cert_file),
                window,
                cx,
            ),
            Page::Unit => {
                si(
                    m,
                    "unit_value",
                    self.dev_forms.as_deref().map(|f| &f.unit_value),
                    window,
                    cx,
                );
                si(
                    m,
                    "unit_from",
                    self.dev_forms.as_deref().map(|f| &f.unit_from),
                    window,
                    cx,
                );
                si(
                    m,
                    "unit_to",
                    self.dev_forms.as_deref().map(|f| &f.unit_to),
                    window,
                    cx,
                );
            }
            Page::Gitignore => si(
                m,
                "gitignore_templates",
                self.dev_forms.as_deref().map(|f| &f.gitignore_templates),
                window,
                cx,
            ),
            Page::VectorChat | Page::VectorIngest | Page::VectorManage => {
                si(
                    m,
                    "vec_qdrant_url",
                    self.vec_forms.as_deref().map(|f| &f.vec_qdrant_url),
                    window,
                    cx,
                );
                si(
                    m,
                    "vec_collection",
                    self.vec_forms.as_deref().map(|f| &f.vec_collection),
                    window,
                    cx,
                );
                si(
                    m,
                    "vec_embed_url",
                    self.vec_forms.as_deref().map(|f| &f.vec_embed_url),
                    window,
                    cx,
                );
                si(
                    m,
                    "vec_embed_model",
                    self.vec_forms.as_deref().map(|f| &f.vec_embed_model),
                    window,
                    cx,
                );
                si(
                    m,
                    "vec_chat_url",
                    self.vec_forms.as_deref().map(|f| &f.vec_chat_url),
                    window,
                    cx,
                );
                si(
                    m,
                    "vec_chat_model",
                    self.vec_forms.as_deref().map(|f| &f.vec_chat_model),
                    window,
                    cx,
                );
                si(
                    m,
                    "vec_limit",
                    self.vec_forms.as_deref().map(|f| &f.vec_limit),
                    window,
                    cx,
                );
                si(
                    m,
                    "vec_min_score",
                    self.vec_forms.as_deref().map(|f| &f.vec_min_score),
                    window,
                    cx,
                );
                si(
                    m,
                    "vec_chunk_size",
                    self.vec_forms.as_deref().map(|f| &f.vec_chunk_size),
                    window,
                    cx,
                );
                si(
                    m,
                    "vec_overlap",
                    self.vec_forms.as_deref().map(|f| &f.vec_overlap),
                    window,
                    cx,
                );
                si(
                    m,
                    "vec_ingest_dir",
                    self.vec_forms.as_deref().map(|f| &f.vec_ingest_dir),
                    window,
                    cx,
                );
                si(
                    m,
                    "vec_extensions",
                    self.vec_forms.as_deref().map(|f| &f.vec_extensions),
                    window,
                    cx,
                );
                si(
                    m,
                    "vec_filter",
                    self.vec_forms.as_deref().map(|f| &f.vec_filter),
                    window,
                    cx,
                );
                st(
                    m,
                    "vec_question",
                    self.vec_forms.as_deref().map(|f| &f.vec_question),
                    window,
                    cx,
                );
            }
            _ if crate::forms_roadmap::is_roadmap_page(page) => {
                if let Some(rm) = self.roadmap.as_deref() {
                    let t = rm.rm_target.clone();
                    let s = rm.rm_secondary.clone();
                    let o1 = rm.rm_opt1.clone();
                    let o2 = rm.rm_opt2.clone();
                    let b_ent = rm.rm_body.clone();
                    si(m, "rm_target", Some(&t), window, cx);
                    si(m, "rm_secondary", Some(&s), window, cx);
                    si(m, "rm_opt1", Some(&o1), window, cx);
                    si(m, "rm_opt2", Some(&o2), window, cx);
                    st(m, "rm_body", Some(&b_ent), window, cx);
                }
                if let Some(rm) = self.roadmap.as_deref_mut() {
                    if let Some(b) = sb("rm_flag") {
                        rm.rm_flag = b;
                    }
                    rm.save_page(page, cx);
                }
            }
            _ => {}
        }
    }
}
