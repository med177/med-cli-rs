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
                    "med-cli-rs request --method {} --url {}",
                    self.req_method.as_str().to_ascii_lowercase(),
                    q(&self.req_url.read(cx).value())
                );
                let body = self.req_body.read(cx).value();
                if !body.trim().is_empty() {
                    cmd.push_str(&format!(" --body '{}'", body.trim()));
                }
                cmd
            }
            Page::Ping => format!(
                "med-cli-rs ping {} --count {}",
                q(&self.ping_host.read(cx).value()),
                self.ping_count.read(cx).value().trim()
            ),
            Page::Port => format!(
                "med-cli-rs port {} --ports {} --timeout-ms {}",
                q(&self.port_host.read(cx).value()),
                q(&self.port_list.read(cx).value()),
                self.port_timeout.read(cx).value().trim()
            ),
            Page::Download => format!(
                "med-cli-rs download --url {} --output {}",
                q(&self.dl_url.read(cx).value()),
                q(&self.dl_output.read(cx).value())
            ),
            Page::Dns => {
                let srv = self.dns_server.read(cx).value();
                let mut cmd = format!(
                    "med-cli-rs dns {} --type {}",
                    q(&self.dns_domain.read(cx).value()),
                    self.dns_type.as_str().to_ascii_lowercase()
                );
                if !srv.trim().is_empty() {
                    cmd.push_str(&format!(" --server {}", q(&srv)));
                }
                cmd
            }
            Page::Tls => format!(
                "med-cli-rs tls {} --port {}",
                q(&self.tls_host.read(cx).value()),
                self.tls_port.read(cx).value().trim()
            ),
            Page::Headers => format!(
                "med-cli-rs headers {}",
                q(&self.headers_url.read(cx).value())
            ),
            Page::Ip => {
                if self.ip_include_public {
                    "med-cli-rs ip --public".to_string()
                } else {
                    "med-cli-rs ip".to_string()
                }
            }
            Page::Subnet => format!(
                "med-cli-rs subnet {}",
                q(&self.subnet_cidr.read(cx).value())
            ),
            Page::Whois => {
                let srv = self.whois_server.read(cx).value();
                let mut cmd = format!("med-cli-rs whois {}", q(&self.whois_query.read(cx).value()));
                if !srv.trim().is_empty() {
                    cmd.push_str(&format!(" --server {}", q(&srv)));
                }
                cmd
            }
            Page::Serve => format!(
                "med-cli-rs serve --dir {} --bind {} --port {}",
                q(&self.serve_dir.read(cx).value()),
                q(&self.serve_bind.read(cx).value()),
                self.serve_port.read(cx).value().trim()
            ),
            Page::Bench => format!(
                "med-cli-rs bench {} -n {} -c {}",
                q(&self.bench_url.read(cx).value()),
                self.bench_total.read(cx).value().trim(),
                self.bench_conc.read(cx).value().trim()
            ),
            Page::Lookup => format!(
                "med-cli-rs lookup {}",
                q(&self.lookup_code.read(cx).value())
            ),
            Page::Mac => {
                let v = self.mac_input.read(cx).value();
                if v.trim().is_empty() {
                    format!("med-cli-rs mac --count {}", self.mac_count.read(cx).value().trim())
                } else {
                    format!("med-cli-rs mac {}", q(&v))
                }
            }
            Page::Probe => "med-cli-rs probe https://example.com ...".to_string(),
            Page::Ws => format!(
                "med-cli-rs ws {} --message {}",
                q(&self.ws_url.read(cx).value()),
                q(&self.ws_message.read(cx).value())
            ),
            Page::Crypto => format!(
                "med-cli-rs crypto hmac {} {}",
                q(&self.crypto_secret.read(cx).value()),
                q(&self.crypto_input.read(cx).value())
            ),
            Page::Copy => {
                let mut cmd = format!(
                    "med-cli-rs copy --source {} --destination {}",
                    q(&self.copy_source.read(cx).value()),
                    q(&self.copy_destination.read(cx).value())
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
                        "med-cli-rs hash --algorithm {} --file {}",
                        algo,
                        q(&self.hash_file.read(cx).value())
                    )
                } else {
                    format!(
                        "med-cli-rs hash --algorithm {} --text {}",
                        algo,
                        q(&self.hash_text.read(cx).value())
                    )
                };
                let exp = self.hash_expected.read(cx).value();
                if !exp.trim().is_empty() {
                    cmd.push_str(&format!(" --expected {}", q(&exp)));
                }
                cmd
            }
            Page::Search => {
                let mut cmd = format!(
                    "med-cli-rs search --root {}",
                    q(&self.search_root.read(cx).value())
                );
                let name = self.search_name.read(cx).value();
                let content = self.search_content.read(cx).value();
                if !name.trim().is_empty() {
                    cmd.push_str(&format!(" --name {}", q(&name)));
                }
                if !content.trim().is_empty() {
                    cmd.push_str(&format!(" --content {}", q(&content)));
                }
                cmd
            }
            Page::Du => format!(
                "med-cli-rs du {} --max-items {}",
                q(&self.du_path.read(cx).value()),
                self.du_max_items.read(cx).value().trim()
            ),
            Page::Archive => format!(
                "med-cli-rs archive {:?} --source {} --destination {}",
                self.archive_action,
                q(&self.archive_source.read(cx).value()),
                q(&self.archive_dest.read(cx).value())
            )
            .to_ascii_lowercase(),
            Page::Dedup => format!("med-cli-rs dedup {}", q(&self.dedup_dir.read(cx).value())),
            Page::Rename => {
                let mut cmd = format!(
                    "med-cli-rs rename --dir {}",
                    q(&self.rename_dir.read(cx).value())
                );
                let pre = self.rename_prefix.read(cx).value();
                let suf = self.rename_suffix.read(cx).value();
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
                "med-cli-rs watch {} --interval-ms {} --max-events {}",
                q(&self.watch_path.read(cx).value()),
                self.watch_interval.read(cx).value().trim(),
                self.watch_max_events.read(cx).value().trim()
            ),
            Page::Sysinfo => "med-cli-rs sysinfo".to_string(),
            Page::Env => {
                let ex = self.env_example.read(cx).value();
                let mut cmd = format!("med-cli-rs env {}", q(&self.env_file.read(cx).value()));
                if !ex.trim().is_empty() {
                    cmd.push_str(&format!(" --example {}", q(&ex)));
                }
                cmd
            }
            Page::Eol => format!(
                "med-cli-rs eol {} --mode detect",
                q(&self.eol_file.read(cx).value())
            ),
            Page::Loc => format!("med-cli-rs loc {}", q(&self.loc_dir.read(cx).value())),
            Page::Split => format!(
                "med-cli-rs split split {} --chunk-kb {} --output-dir {}",
                q(&self.split_source.read(cx).value()),
                self.split_chunk_kb.read(cx).value().trim(),
                q(&self.split_dest.read(cx).value())
            ),
            Page::Ps => {
                let f = self.ps_filter.read(cx).value();
                let mut cmd = format!("med-cli-rs ps --limit {}", self.ps_limit.read(cx).value().trim());
                if !f.trim().is_empty() {
                    cmd.push_str(&format!(" --filter {}", q(&f)));
                }
                cmd
            }
            Page::Clean => format!("med-cli-rs clean {}", q(&self.clean_dir.read(cx).value())),
            Page::Clip => "med-cli-rs clip".to_string(),
            Page::Json => "med-cli-rs json --file veri.json --action format".to_string(),
            Page::Encode => format!(
                "med-cli-rs encode --file girdi.txt --kind {}",
                self.encode_kind.as_str().to_ascii_lowercase()
            ),
            Page::Jwt => "med-cli-rs jwt --file token.txt".to_string(),
            Page::JwtSign => "med-cli-rs jwt-sign sign '<secret>' --file payload.json".to_string(),
            Page::Gen => format!(
                "med-cli-rs gen uuid --count {}",
                self.gen_count.read(cx).value().trim()
            ),
            Page::Time => {
                let v = self.time_input.read(cx).value();
                if v.trim().is_empty() {
                    "med-cli-rs time".to_string()
                } else {
                    format!("med-cli-rs time {}", q(&v))
                }
            }
            Page::Regex => format!(
                "med-cli-rs regex {} '<metin>'",
                q(&self.regex_pattern.read(cx).value())
            ),
            Page::Diff => {
                if self.diff_files_mode {
                    format!(
                        "med-cli-rs diff {} {} --files",
                        q(&self.diff_left_file.read(cx).value()),
                        q(&self.diff_right_file.read(cx).value())
                    )
                } else {
                    "med-cli-rs diff '<sol>' '<sağ>'".to_string()
                }
            }
            Page::Convert => format!(
                "med-cli-rs convert color {}",
                q(&self.convert_input.read(cx).value())
            ),
            Page::Cron => format!(
                "med-cli-rs cron {} --next {}",
                q(&self.cron_expr.read(cx).value()),
                self.cron_count.read(cx).value().trim()
            ),
            Page::Format => format!(
                "med-cli-rs format --file veri.{} --from {} --to {}",
                self.format_from.as_str().to_ascii_lowercase(),
                self.format_from.as_str().to_ascii_lowercase(),
                self.format_to.as_str().to_ascii_lowercase()
            ),
            Page::Qr => {
                let svg = self.qr_svg_path.read(cx).value();
                let mut cmd = format!("med-cli-rs qr {}", q(&self.qr_content.read(cx).value()));
                if !svg.trim().is_empty() {
                    cmd.push_str(&format!(" --svg {}", q(&svg)));
                }
                cmd
            }
            Page::Mock => format!(
                "med-cli-rs mock --kind lorem --count {}",
                self.mock_count.read(cx).value().trim()
            ),
            Page::Jq => format!(
                "med-cli-rs jq {} --file veri.json",
                q(&self.jq_query.read(cx).value())
            ),
            Page::Sql => "med-cli-rs sql --file sorgu.sql".to_string(),
            Page::Curl => "med-cli-rs curl --file istek.sh".to_string(),
            Page::Escape => format!(
                "med-cli-rs escape --file girdi.txt --kind {}",
                self.escape_kind.as_str().to_ascii_lowercase()
            ),
            Page::Text => "med-cli-rs text --file metin.txt --action stats".to_string(),
            Page::Md => "med-cli-rs md --file README.md".to_string(),
            Page::Chmod => format!("med-cli-rs chmod {}", q(&self.chmod_input.read(cx).value())),
            Page::Semver => format!(
                "med-cli-rs semver {} {}",
                q(&self.semver_left.read(cx).value()),
                q(&self.semver_right.read(cx).value())
            ),
            Page::Hexdump => format!(
                "med-cli-rs hexdump {} --max-bytes {}",
                q(&self.hexdump_file.read(cx).value()),
                self.hexdump_max.read(cx).value().trim()
            ),
            Page::Url => format!("med-cli-rs url {}", q(&self.url_parse_input.read(cx).value())),
            Page::Cert => format!("med-cli-rs cert {}", q(&self.cert_file.read(cx).value())),
            Page::Unit => format!(
                "med-cli-rs unit {} {} {}",
                self.unit_value.read(cx).value().trim(),
                self.unit_from.read(cx).value().trim(),
                self.unit_to.read(cx).value().trim()
            ),
            Page::Gitignore => format!(
                "med-cli-rs gitignore {}",
                q(&self.gitignore_templates.read(cx).value())
            ),
            Page::VectorChat => format!(
                "med-cli-rs vector --url {} ask {} \"<soru>\" --limit {} --min-score {} --embed-model {} --chat-model {}",
                q(&self.vec_qdrant_url.read(cx).value()),
                q(&self.vec_collection.read(cx).value()),
                self.vec_limit.read(cx).value().trim(),
                self.vec_min_score.read(cx).value().trim(),
                q(&self.vec_embed_model.read(cx).value()),
                q(&self.vec_chat_model.read(cx).value()),
            ),
            Page::VectorIngest => {
                let col = q(&self.vec_collection.read(cx).value());
                let url = q(&self.vec_qdrant_url.read(cx).value());
                let dir = self.vec_ingest_dir.read(cx).value();
                if !dir.trim().is_empty() {
                    format!(
                        "med-cli-rs vector --url {} ingest-dir {} {} --extensions {} --auto-create{}",
                        url,
                        col,
                        q(&dir),
                        q(&self.vec_extensions.read(cx).value()),
                        if self.vec_replace_source { " --replace-source" } else { "" },
                    )
                } else {
                    format!(
                        "med-cli-rs vector --url {} ingest {} --file <dosya> --auto-create --embed-model {}",
                        url,
                        col,
                        q(&self.vec_embed_model.read(cx).value()),
                    )
                }
            }
            Page::VectorManage => format!(
                "med-cli-rs vector --url {} sources {}",
                q(&self.vec_qdrant_url.read(cx).value()),
                q(&self.vec_collection.read(cx).value())
            ),
            Page::PortProc => {
                let port = self.pp_port.read(cx).value();
                let pid = self.pp_kill_pid.read(cx).value();
                if !pid.trim().is_empty() {
                    format!(
                        "med-cli-rs port-proc {} --kill-pid {}",
                        port.trim(),
                        pid.trim()
                    )
                } else {
                    format!("med-cli-rs port-proc {}", port.trim())
                }
            }
            Page::Secrets => format!(
                "med-cli-rs secrets {} --max-findings {}",
                q(&self.secrets_path.read(cx).value()),
                self.secrets_max.read(cx).value().trim()
            ),
            Page::Tail => {
                let mut cmd = format!(
                    "med-cli-rs tail {} -n {}",
                    q(&self.tail_file.read(cx).value()),
                    self.tail_lines.read(cx).value().trim()
                );
                let f = self.tail_filter.read(cx).value();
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
                    "med-cli-rs plugin list".to_string()
                } else if let Some(p) = self.plugins_list.get(self.selected_plugin_idx) {
                    format!("med-cli-rs plugin run {}", p.manifest.id)
                } else {
                    "med-cli-rs plugin list".to_string()
                }
            }
        }
    }
}
