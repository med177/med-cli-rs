use gpui_kit::App;

use crate::page::Page;
use crate::MedCliApp;

impl MedCliApp {
    /// Aktif formun geçerli değerlerine karşılık gelen örnek CLI komutunu üretir.
    pub(crate) fn cli_preview(&self, cx: &App) -> String {
        let q = |s: &str| {
            let trimmed = s.trim();
            if trimmed.contains(' ') || trimmed.contains('"') || trimmed.is_empty() {
                format!("\"{}\"", trimmed.replace('"', "\\\""))
            } else {
                trimmed.to_string()
            }
        };

        match self.active_page {
            Page::Request => {
                let mut cmd = format!(
                    "zez request --method {} --url {}",
                    self.req_method.as_str().to_ascii_lowercase(),
                    q(&self.net_forms.as_deref().map(|f| f.req_url.read(cx).value()).unwrap_or_default())
                );
                let body = self.net_forms.as_deref().map(|f| f.req_body.read(cx).value()).unwrap_or_default();
                if !body.trim().is_empty() {
                    cmd.push_str(&format!(" --body '{}'", body.trim()));
                }
                cmd
            }
            Page::Ping => format!(
                "zez ping {} --count {}",
                q(&self.net_forms.as_deref().map(|f| f.ping_host.read(cx).value()).unwrap_or_default()),
                self.net_forms.as_deref().map(|f| f.ping_count.read(cx).value()).unwrap_or_default().trim()
            ),
            Page::Port => format!(
                "zez port {} --ports {} --timeout-ms {}",
                q(&self.net_forms.as_deref().map(|f| f.port_host.read(cx).value()).unwrap_or_default()),
                q(&self.net_forms.as_deref().map(|f| f.port_list.read(cx).value()).unwrap_or_default()),
                self.net_forms.as_deref().map(|f| f.port_timeout.read(cx).value()).unwrap_or_default().trim()
            ),
            Page::Download => format!(
                "zez download --url {} --output {}",
                q(&self.net_forms.as_deref().map(|f| f.dl_url.read(cx).value()).unwrap_or_default()),
                q(&self.net_forms.as_deref().map(|f| f.dl_output.read(cx).value()).unwrap_or_default())
            ),
            Page::Dns => {
                let srv = self.net_forms.as_deref().map(|f| f.dns_server.read(cx).value()).unwrap_or_default();
                let mut cmd = format!(
                    "zez dns {} --type {}",
                    q(&self.net_forms.as_deref().map(|f| f.dns_domain.read(cx).value()).unwrap_or_default()),
                    self.dns_type.as_str().to_ascii_lowercase()
                );
                if !srv.trim().is_empty() {
                    cmd.push_str(&format!(" --server {}", q(&srv)));
                }
                cmd
            }
            Page::Tls => format!(
                "zez tls {} --port {}",
                q(&self.net_forms.as_deref().map(|f| f.tls_host.read(cx).value()).unwrap_or_default()),
                self.net_forms.as_deref().map(|f| f.tls_port.read(cx).value()).unwrap_or_default().trim()
            ),
            Page::Headers => format!(
                "zez headers {}",
                q(&self.net_forms.as_deref().map(|f| f.headers_url.read(cx).value()).unwrap_or_default())
            ),
            Page::Ip => {
                if self.ip_include_public {
                    "zez ip --public".to_string()
                } else {
                    "zez ip".to_string()
                }
            }
            Page::Subnet => format!(
                "zez subnet {}",
                q(&self.net_forms.as_deref().map(|f| f.subnet_cidr.read(cx).value()).unwrap_or_default())
            ),
            Page::Whois => {
                let srv = self.net_forms.as_deref().map(|f| f.whois_server.read(cx).value()).unwrap_or_default();
                let mut cmd = format!("zez whois {}", q(&self.net_forms.as_deref().map(|f| f.whois_query.read(cx).value()).unwrap_or_default()));
                if !srv.trim().is_empty() {
                    cmd.push_str(&format!(" --server {}", q(&srv)));
                }
                cmd
            }
            Page::Serve => format!(
                "zez serve --dir {} --bind {} --port {}",
                q(&self.net_forms.as_deref().map(|f| f.serve_dir.read(cx).value()).unwrap_or_default()),
                q(&self.net_forms.as_deref().map(|f| f.serve_bind.read(cx).value()).unwrap_or_default()),
                self.net_forms.as_deref().map(|f| f.serve_port.read(cx).value()).unwrap_or_default().trim()
            ),
            Page::Bench => format!(
                "zez bench {} -n {} -c {}",
                q(&self.net_forms.as_deref().map(|f| f.bench_url.read(cx).value()).unwrap_or_default()),
                self.net_forms.as_deref().map(|f| f.bench_total.read(cx).value()).unwrap_or_default().trim(),
                self.net_forms.as_deref().map(|f| f.bench_conc.read(cx).value()).unwrap_or_default().trim()
            ),
            Page::Lookup => format!(
                "zez lookup {}",
                q(&self.net_forms.as_deref().map(|f| f.lookup_code.read(cx).value()).unwrap_or_default())
            ),
            Page::Mac => {
                let v = self.net_forms.as_deref().map(|f| f.mac_input.read(cx).value()).unwrap_or_default();
                if v.trim().is_empty() {
                    format!("zez mac --count {}", self.net_forms.as_deref().map(|f| f.mac_count.read(cx).value()).unwrap_or_default().trim())
                } else {
                    format!("zez mac {}", q(&v))
                }
            }
            Page::Probe => "zez probe https://example.com ...".to_string(),
            Page::Ws => format!(
                "zez ws {} --message {}",
                q(&self.net_forms.as_deref().map(|f| f.ws_url.read(cx).value()).unwrap_or_default()),
                q(&self.net_forms.as_deref().map(|f| f.ws_message.read(cx).value()).unwrap_or_default())
            ),
            Page::Crypto => format!(
                "zez crypto hmac {} {}",
                q(&self.net_forms.as_deref().map(|f| f.crypto_secret.read(cx).value()).unwrap_or_default()),
                q(&self.net_forms.as_deref().map(|f| f.crypto_input.read(cx).value()).unwrap_or_default())
            ),
            Page::Copy => {
                let mut cmd = format!(
                    "zez copy --source {} --destination {}",
                    q(&self.files_forms.as_deref().map(|f| f.copy_source.read(cx).value()).unwrap_or_default()),
                    q(&self.files_forms.as_deref().map(|f| f.copy_destination.read(cx).value()).unwrap_or_default())
                );
                if self.copy_recursive {
                    cmd.push_str(" --recursive");
                }
                cmd
            }
            Page::Hash => {
                let algo = self.hash_algo.as_str().to_ascii_lowercase().replace('-', "");
                let mut cmd = if self.hash_is_file {
                    format!(
                        "zez hash --algorithm {} --file {}",
                        algo,
                        q(&self.files_forms.as_deref().map(|f| f.hash_file.read(cx).value()).unwrap_or_default())
                    )
                } else {
                    format!(
                        "zez hash --algorithm {} --text {}",
                        algo,
                        q(&self.files_forms.as_deref().map(|f| f.hash_text.read(cx).value()).unwrap_or_default())
                    )
                };
                let exp = self.files_forms.as_deref().map(|f| f.hash_expected.read(cx).value()).unwrap_or_default();
                if !exp.trim().is_empty() {
                    cmd.push_str(&format!(" --expected {}", q(&exp)));
                }
                cmd
            }
            Page::Search => {
                let mut cmd = format!(
                    "zez search --root {}",
                    q(&self.files_forms.as_deref().map(|f| f.search_root.read(cx).value()).unwrap_or_default())
                );
                let name = self.files_forms.as_deref().map(|f| f.search_name.read(cx).value()).unwrap_or_default();
                let content = self.files_forms.as_deref().map(|f| f.search_content.read(cx).value()).unwrap_or_default();
                if !name.trim().is_empty() {
                    cmd.push_str(&format!(" --name {}", q(&name)));
                }
                if !content.trim().is_empty() {
                    cmd.push_str(&format!(" --content {}", q(&content)));
                }
                cmd
            }
            Page::Du => format!(
                "zez du {} --max-items {}",
                q(&self.files_forms.as_deref().map(|f| f.du_path.read(cx).value()).unwrap_or_default()),
                self.files_forms.as_deref().map(|f| f.du_max_items.read(cx).value()).unwrap_or_default().trim()
            ),
            Page::Archive => format!(
                "zez archive {:?} --source {} --destination {}",
                self.archive_action,
                q(&self.files_forms.as_deref().map(|f| f.archive_source.read(cx).value()).unwrap_or_default()),
                q(&self.files_forms.as_deref().map(|f| f.archive_dest.read(cx).value()).unwrap_or_default())
            )
            .to_ascii_lowercase(),
            Page::Dedup => format!("zez dedup {}", q(&self.files_forms.as_deref().map(|f| f.dedup_dir.read(cx).value()).unwrap_or_default())),
            Page::Rename => {
                let mut cmd = format!(
                    "zez rename --dir {}",
                    q(&self.files_forms.as_deref().map(|f| f.rename_dir.read(cx).value()).unwrap_or_default())
                );
                let pre = self.files_forms.as_deref().map(|f| f.rename_prefix.read(cx).value()).unwrap_or_default();
                let suf = self.files_forms.as_deref().map(|f| f.rename_suffix.read(cx).value()).unwrap_or_default();
                if !pre.is_empty() {
                    cmd.push_str(&format!(" --prefix {}", q(&pre)));
                }
                if !suf.is_empty() {
                    cmd.push_str(&format!(" --suffix {}", q(&suf)));
                }
                if self.rename_numbered {
                    cmd.push_str(" --numbered");
                }
                cmd
            }
            Page::Watch => format!(
                "zez watch {} --interval-ms {} --max-events {}",
                q(&self.files_forms.as_deref().map(|f| f.watch_path.read(cx).value()).unwrap_or_default()),
                self.files_forms.as_deref().map(|f| f.watch_interval.read(cx).value()).unwrap_or_default().trim(),
                self.files_forms.as_deref().map(|f| f.watch_max_events.read(cx).value()).unwrap_or_default().trim()
            ),
            Page::Sysinfo => "zez sysinfo".to_string(),
            Page::Env => {
                let ex = self.files_forms.as_deref().map(|f| f.env_example.read(cx).value()).unwrap_or_default();
                let mut cmd = format!("zez env {}", q(&self.files_forms.as_deref().map(|f| f.env_file.read(cx).value()).unwrap_or_default()));
                if !ex.trim().is_empty() {
                    cmd.push_str(&format!(" --example {}", q(&ex)));
                }
                cmd
            }
            Page::Eol => format!(
                "zez eol {} --mode detect",
                q(&self.files_forms.as_deref().map(|f| f.eol_file.read(cx).value()).unwrap_or_default())
            ),
            Page::Loc => format!("zez loc {}", q(&self.files_forms.as_deref().map(|f| f.loc_dir.read(cx).value()).unwrap_or_default())),
            Page::Split => format!(
                "zez split split {} --chunk-kb {} --output-dir {}",
                q(&self.files_forms.as_deref().map(|f| f.split_source.read(cx).value()).unwrap_or_default()),
                self.files_forms.as_deref().map(|f| f.split_chunk_kb.read(cx).value()).unwrap_or_default().trim(),
                q(&self.files_forms.as_deref().map(|f| f.split_dest.read(cx).value()).unwrap_or_default())
            ),
            Page::Ps => {
                let f = self.files_forms.as_deref().map(|f| f.ps_filter.read(cx).value()).unwrap_or_default();
                let mut cmd = format!("zez ps --limit {}", self.files_forms.as_deref().map(|f| f.ps_limit.read(cx).value()).unwrap_or_default().trim());
                if !f.trim().is_empty() {
                    cmd.push_str(&format!(" --filter {}", q(&f)));
                }
                cmd
            }
            Page::Clean => format!("zez clean {}", q(&self.files_forms.as_deref().map(|f| f.clean_dir.read(cx).value()).unwrap_or_default())),
            Page::Clip => "zez clip".to_string(),
            Page::Json => "zez json --file veri.json --action format".to_string(),
            Page::Encode => format!(
                "zez encode --file girdi.txt --kind {}",
                self.encode_kind.as_str().to_ascii_lowercase()
            ),
            Page::Jwt => "zez jwt --file token.txt".to_string(),
            Page::JwtSign => "zez jwt-sign sign '<secret>' --file payload.json".to_string(),
            Page::Gen => format!(
                "zez gen uuid --count {}",
                self.dev_forms.as_deref().map(|f| f.gen_count.read(cx).value()).unwrap_or_default().trim()
            ),
            Page::Time => {
                let v = self.dev_forms.as_deref().map(|f| f.time_input.read(cx).value()).unwrap_or_default();
                if v.trim().is_empty() {
                    "zez time".to_string()
                } else {
                    format!("zez time {}", q(&v))
                }
            }
            Page::Regex => format!(
                "zez regex {} '<metin>'",
                q(&self.dev_forms.as_deref().map(|f| f.regex_pattern.read(cx).value()).unwrap_or_default())
            ),
            Page::Diff => {
                if self.diff_files_mode {
                    format!(
                        "zez diff {} {} --files",
                        q(&self.dev_forms.as_deref().map(|f| f.diff_left_file.read(cx).value()).unwrap_or_default()),
                        q(&self.dev_forms.as_deref().map(|f| f.diff_right_file.read(cx).value()).unwrap_or_default())
                    )
                } else {
                    "zez diff '<sol>' '<sağ>'".to_string()
                }
            }
            Page::Convert => format!(
                "zez convert color {}",
                q(&self.dev_forms.as_deref().map(|f| f.convert_input.read(cx).value()).unwrap_or_default())
            ),
            Page::Cron => format!(
                "zez cron {} --next {}",
                q(&self.dev_forms.as_deref().map(|f| f.cron_expr.read(cx).value()).unwrap_or_default()),
                self.dev_forms.as_deref().map(|f| f.cron_count.read(cx).value()).unwrap_or_default().trim()
            ),
            Page::Format => format!(
                "zez format --file veri.{} --from {} --to {}",
                self.format_from.as_str().to_ascii_lowercase(),
                self.format_from.as_str().to_ascii_lowercase(),
                self.format_to.as_str().to_ascii_lowercase()
            ),
            Page::Qr => {
                let svg = self.dev_forms.as_deref().map(|f| f.qr_svg_path.read(cx).value()).unwrap_or_default();
                let mut cmd = format!("zez qr {}", q(&self.dev_forms.as_deref().map(|f| f.qr_content.read(cx).value()).unwrap_or_default()));
                if !svg.trim().is_empty() {
                    cmd.push_str(&format!(" --svg {}", q(&svg)));
                }
                cmd
            }
            Page::Mock => format!(
                "zez mock --kind lorem --count {}",
                self.dev_forms.as_deref().map(|f| f.mock_count.read(cx).value()).unwrap_or_default().trim()
            ),
            Page::Jq => format!(
                "zez jq {} --file veri.json",
                q(&self.dev_forms.as_deref().map(|f| f.jq_query.read(cx).value()).unwrap_or_default())
            ),
            Page::Sql => "zez sql --file sorgu.sql".to_string(),
            Page::Curl => "zez curl --file istek.sh".to_string(),
            Page::Escape => format!(
                "zez escape --file girdi.txt --kind {}",
                self.escape_kind.as_str().to_ascii_lowercase()
            ),
            Page::Text => "zez text --file metin.txt --action stats".to_string(),
            Page::Md => "zez md --file README.md".to_string(),
            Page::Chmod => format!("zez chmod {}", q(&self.dev_forms.as_deref().map(|f| f.chmod_input.read(cx).value()).unwrap_or_default())),
            Page::Semver => format!(
                "zez semver {} {}",
                q(&self.dev_forms.as_deref().map(|f| f.semver_left.read(cx).value()).unwrap_or_default()),
                q(&self.dev_forms.as_deref().map(|f| f.semver_right.read(cx).value()).unwrap_or_default())
            ),
            Page::Hexdump => format!(
                "zez hexdump {} --max-bytes {}",
                q(&self.dev_forms.as_deref().map(|f| f.hexdump_file.read(cx).value()).unwrap_or_default()),
                self.dev_forms.as_deref().map(|f| f.hexdump_max.read(cx).value()).unwrap_or_default().trim()
            ),
            Page::Url => format!("zez url {}", q(&self.dev_forms.as_deref().map(|f| f.url_parse_input.read(cx).value()).unwrap_or_default())),
            Page::Cert => format!("zez cert {}", q(&self.dev_forms.as_deref().map(|f| f.cert_file.read(cx).value()).unwrap_or_default())),
            Page::Unit => format!(
                "zez unit {} {} {}",
                self.dev_forms.as_deref().map(|f| f.unit_value.read(cx).value()).unwrap_or_default().trim(),
                self.dev_forms.as_deref().map(|f| f.unit_from.read(cx).value()).unwrap_or_default().trim(),
                self.dev_forms.as_deref().map(|f| f.unit_to.read(cx).value()).unwrap_or_default().trim()
            ),
            Page::Gitignore => format!(
                "zez gitignore {}",
                q(&self.dev_forms.as_deref().map(|f| f.gitignore_templates.read(cx).value()).unwrap_or_default())
            ),
            Page::VectorChat => format!(
                "zez vector --url {} ask {} \"<soru>\" --limit {} --min-score {} --embed-model {} --chat-model {}",
                q(&self.vec_forms.as_deref().map(|f| f.vec_qdrant_url.read(cx).value()).unwrap_or_default()),
                q(&self.vec_forms.as_deref().map(|f| f.vec_collection.read(cx).value()).unwrap_or_default()),
                self.vec_forms.as_deref().map(|f| f.vec_limit.read(cx).value()).unwrap_or_default().trim(),
                self.vec_forms.as_deref().map(|f| f.vec_min_score.read(cx).value()).unwrap_or_default().trim(),
                q(&self.vec_forms.as_deref().map(|f| f.vec_embed_model.read(cx).value()).unwrap_or_default()),
                q(&self.vec_forms.as_deref().map(|f| f.vec_chat_model.read(cx).value()).unwrap_or_default()),
            ),
            Page::VectorIngest => {
                let col = q(&self.vec_forms.as_deref().map(|f| f.vec_collection.read(cx).value()).unwrap_or_default());
                let url = q(&self.vec_forms.as_deref().map(|f| f.vec_qdrant_url.read(cx).value()).unwrap_or_default());
                let dir = self.vec_forms.as_deref().map(|f| f.vec_ingest_dir.read(cx).value()).unwrap_or_default();
                if !dir.trim().is_empty() {
                    format!(
                        "zez vector --url {} ingest-dir {} {} --extensions {} --auto-create{}",
                        url,
                        col,
                        q(&dir),
                        q(&self.vec_forms.as_deref().map(|f| f.vec_extensions.read(cx).value()).unwrap_or_default()),
                        if self.vec_replace_source { " --replace-source" } else { "" },
                    )
                } else {
                    format!(
                        "zez vector --url {} ingest {} --file <dosya> --auto-create --embed-model {}",
                        url,
                        col,
                        q(&self.vec_forms.as_deref().map(|f| f.vec_embed_model.read(cx).value()).unwrap_or_default()),
                    )
                }
            }
            Page::VectorManage => format!(
                "zez vector --url {} sources {}",
                q(&self.vec_forms.as_deref().map(|f| f.vec_qdrant_url.read(cx).value()).unwrap_or_default()),
                q(&self.vec_forms.as_deref().map(|f| f.vec_collection.read(cx).value()).unwrap_or_default())
            ),
            Page::PortProc => {
                let port = self.net_forms.as_deref().map(|f| f.pp_port.read(cx).value()).unwrap_or_default();
                let pid = self.net_forms.as_deref().map(|f| f.pp_kill_pid.read(cx).value()).unwrap_or_default();
                if !pid.trim().is_empty() {
                    format!(
                        "zez port-proc {} --kill-pid {}",
                        port.trim(),
                        pid.trim()
                    )
                } else {
                    format!("zez port-proc {}", port.trim())
                }
            }
            Page::Secrets => format!(
                "zez secrets {} --max-findings {}",
                q(&self.files_forms.as_deref().map(|f| f.secrets_path.read(cx).value()).unwrap_or_default()),
                self.files_forms.as_deref().map(|f| f.secrets_max.read(cx).value()).unwrap_or_default().trim()
            ),
            Page::Tail => {
                let mut cmd = format!(
                    "zez tail {} -n {}",
                    q(&self.files_forms.as_deref().map(|f| f.tail_file.read(cx).value()).unwrap_or_default()),
                    self.files_forms.as_deref().map(|f| f.tail_lines.read(cx).value()).unwrap_or_default().trim()
                );
                let f = self.files_forms.as_deref().map(|f| f.tail_filter.read(cx).value()).unwrap_or_default();
                if !f.trim().is_empty() {
                    cmd.push_str(&format!(" --filter {}", q(&f)));
                }
                if self.tail_ignore_case {
                    cmd.push_str(" -i");
                }
                cmd
            }
            Page::Plugins => {
                if self.plugin_manage_mode {
                    "zez plugin list".to_string()
                } else if let Some(p) = self.plugins_list.get(self.selected_plugin_idx) {
                    format!("zez plugin run {}", p.manifest.id)
                } else {
                    "zez plugin list".to_string()
                }
            }
            p => format!("zez {}", p.id()),
        }
    }
}
