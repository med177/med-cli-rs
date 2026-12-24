mod cli_preview;
mod i18n;
mod forms_devtools;
mod forms_devtools_more;
mod forms_extras;
mod forms_files;
mod forms_files_more;
mod forms_network;
mod forms_network_more;
mod forms_plugins;
mod forms_plus;
mod forms_vector;
mod page;
mod table_view;
mod theme;

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::{
    assets::IconName,
    component::{
        button::{Button, ButtonVariants as _},
        input::{Input, InputEvent, InputState, Textarea, TextareaState},
        label::Label,
        resizable::{h_resizable, resizable_panel},
        scroll::ScrollableElement as _,
        separator::Separator,
        sidebar::{
            Sidebar, SidebarCollapsible, SidebarFooter, SidebarHeader, SidebarItem, SidebarMenu,
            SidebarMenuItem, SidebarToggleButton,
        },
        switch::Switch,
        text::TextView,
        ActiveTheme as _, Collapsible as _, Icon, Sizable as _, Theme, ThemeMode,
    },
    prelude::FluentBuilder as _,
    *,
};
use med_cli_rs::{
    format_vector_pretty, load_gui_config, normalize_markdown_display, resolve_absolute_path,
    run_time_now, save_gui_config, ArchiveAction, DataFormat, DnsRecordType, EncodeKind,
    EscapeKind, GuiConfig, HashAlgorithm, HttpMethod, MockKind, QrPreview, RagSourceHit,
    SavedHistoryEntry, SavedVectorSettings, SourceSummary, VectorDistance, DEFAULT_CHAT_MODEL,
    DEFAULT_CHAT_URL, DEFAULT_EMBEDDING_MODEL, DEFAULT_EMBEDDING_URL, DEFAULT_INGEST_EXTENSIONS,
    DEFAULT_QDRANT_URL,
};
use i18n::{ui_text, Lang};
use page::Page;
use table_view::{parse_output_table, render_parsed_table};
use tokio::sync::watch;

actions!(
    med_cli_gui,
    [
        OpenPalette,
        ClosePalette,
        ClearOutput,
        ToggleHistory,
        CopyOutput
    ]
);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum OutputViewMode {
    Raw,
    Markdown,
    Table,
}

const APP_ICON_ASSET: &str = "app-icon.png";
const APP_ICON_PNG: &[u8] = include_bytes!("../assets/app-icon.png");

/// `gpui_kit::assets::AllAssets` tam Lucide ikon setini koruyarak uygulama ikonunu gömer.
struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path == APP_ICON_ASSET {
            return Ok(Some(Cow::Borrowed(APP_ICON_PNG)));
        }
        gpui_kit::assets::AllAssets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut paths = gpui_kit::assets::AllAssets.list(path)?;
        if APP_ICON_ASSET.starts_with(path) && !paths.iter().any(|p| p.as_ref() == APP_ICON_ASSET) {
            paths.push(SharedString::from(APP_ICON_ASSET));
        }
        Ok(paths)
    }
}

fn app_icon(size_px: f32) -> impl IntoElement {
    img(APP_ICON_ASSET)
        .w(px(size_px))
        .h(px(size_px))
        .flex_shrink_0()
        .object_fit(ObjectFit::Contain)
}

/// Responsive yerleşim kırılım noktaları (mantıksal piksel).
const SIDEBAR_WIDTH_PX: f32 = 255.;
const SIDEBAR_AUTO_COLLAPSE_PX: f32 = 860.;
const SPLIT_BREAKPOINT_PX: f32 = 1000.;
const COMPACT_BREAKPOINT_PX: f32 = 720.;
const WIDE_PADDING_BREAKPOINT_PX: f32 = 1400.;

type GroupToggleFn = std::rc::Rc<dyn Fn(&'static str, &mut Window, &mut App) + 'static>;

#[derive(Clone)]
struct IconSidebarGroup {
    group_key: &'static str,
    icon: IconName,
    label: SharedString,
    count: usize,
    expanded: bool,
    collapsed: bool,
    show_divider: bool,
    menu: SidebarMenu,
    on_toggle: GroupToggleFn,
}

impl IconSidebarGroup {
    #[allow(clippy::too_many_arguments)]
    fn new(
        group_key: &'static str,
        icon: IconName,
        label: impl Into<SharedString>,
        count: usize,
        expanded: bool,
        show_divider: bool,
        menu: SidebarMenu,
        on_toggle: GroupToggleFn,
    ) -> Self {
        Self {
            group_key,
            icon,
            label: label.into(),
            count,
            expanded,
            collapsed: false,
            show_divider,
            menu,
            on_toggle,
        }
    }
}

impl gpui_kit::component::Collapsible for IconSidebarGroup {
    fn is_collapsed(&self) -> bool {
        self.collapsed
    }

    fn collapsed(mut self, collapsed: bool) -> Self {
        self.collapsed = collapsed;
        self
    }
}

impl SidebarItem for IconSidebarGroup {
    fn render(
        self,
        id: impl Into<ElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let id = id.into();
        let fg = cx.theme().sidebar_foreground;
        let muted = cx.theme().muted_foreground;
        let border = cx.theme().border;
        let header_bg = cx.theme().muted.opacity(0.45);
        let hover_bg = cx.theme().muted.opacity(0.8);
        let chevron = if self.expanded {
            IconName::ChevronDown
        } else {
            IconName::ChevronRight
        };
        let key = self.group_key;
        let on_toggle = self.on_toggle;

        div()
            .id(id.clone())
            .flex()
            .flex_col()
            .gap_1()
            .when(self.show_divider && !self.collapsed, |this| {
                this.mt_2().pt_2().border_t_1().border_color(border)
            })
            .relative()
            .when(!self.collapsed, |this| {
                this.child(
                    div()
                        .id(SharedString::from(format!("{}-header", id)))
                        .cursor_pointer()
                        .flex()
                        .flex_shrink_0()
                        .items_center()
                        .justify_between()
                        .gap_1p5()
                        .px_2()
                        .py_1p5()
                        .rounded_md()
                        .bg(header_bg)
                        .hover(move |st| st.bg(hover_bg))
                        .on_click(move |_, window, cx| {
                            on_toggle(key, window, cx);
                        })
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .min_w_0()
                                .child(Icon::new(self.icon).small().text_color(fg))
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(fg)
                                        .truncate()
                                        .child(self.label),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_shrink_0()
                                .items_center()
                                .gap_1()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(muted)
                                        .child(format!("{}", self.count)),
                                )
                                .child(Icon::new(chevron).small().text_color(muted)),
                        ),
                )
            })
            .when(self.expanded || self.collapsed, |this| {
                this.child(
                    div()
                        .when(!self.collapsed, |d| {
                            d.ml_3().pl_2().border_l_1().border_color(border).text_xs()
                        })
                        .child(
                            self.menu
                                .collapsed(self.collapsed)
                                .render(format!("{}-menu", id), window, cx)
                                .into_any_element(),
                        ),
                )
            })
    }
}

#[derive(Clone, Default)]
pub(crate) struct PageOutput {
    pub text: String,
    pub status: Option<(bool, SharedString)>,
    pub output_path: Option<PathBuf>,
}

#[derive(Clone)]
pub(crate) struct HistoryEntry {
    pub page: Page,
    pub time: String,
    pub status: String,
    pub is_error: bool,
    pub output: String,
}

#[derive(Clone, Debug)]
pub(crate) struct RagChatTurn {
    pub is_user: bool,
    pub text: String,
    pub model: Option<String>,
    pub elapsed_ms: Option<u128>,
    pub hits: Vec<RagSourceHit>,
}

pub(crate) struct MedCliApp {
    pub(crate) runtime: Arc<tokio::runtime::Runtime>,
    pub(crate) active_page: Page,
    pub(crate) dark_mode: bool,
    pub(crate) lang: Lang,
    pub(crate) favorites: Vec<Page>,

    // Sidebar arama, komut paleti ve geçmiş
    pub(crate) sidebar_filter: Entity<InputState>,
    pub(crate) collapsed_groups: HashSet<&'static str>,
    pub(crate) palette_open: bool,
    pub(crate) palette_query: Entity<InputState>,
    pub(crate) show_history: bool,
    pub(crate) history_filter: Entity<InputState>,
    pub(crate) history: Vec<HistoryEntry>,
    pub(crate) table_filter: Entity<InputState>,
    pub(crate) table_sort: Option<(usize, bool)>,
    pub(crate) save_path: Entity<InputState>,
    /// `None`: pencere genişliğine göre otomatik gizle/göster.
    pub(crate) sidebar_collapsed: Option<bool>,
    /// `None`: içerik genişliğine göre otomatik yan yana / alt alta yerleşim.
    pub(crate) split_layout: Option<bool>,

    // Ağ & Güvenlik alanları
    pub(crate) req_url: Entity<InputState>,
    pub(crate) req_method: HttpMethod,
    pub(crate) req_headers: Entity<TextareaState>,
    pub(crate) req_body: Entity<TextareaState>,
    pub(crate) ping_host: Entity<InputState>,
    pub(crate) ping_count: Entity<InputState>,
    pub(crate) port_host: Entity<InputState>,
    pub(crate) port_list: Entity<InputState>,
    pub(crate) port_timeout: Entity<InputState>,
    pub(crate) dl_url: Entity<InputState>,
    pub(crate) dl_output: Entity<InputState>,
    pub(crate) dns_domain: Entity<InputState>,
    pub(crate) dns_server: Entity<InputState>,
    pub(crate) dns_type: DnsRecordType,
    pub(crate) tls_host: Entity<InputState>,
    pub(crate) tls_port: Entity<InputState>,
    pub(crate) headers_url: Entity<InputState>,
    pub(crate) ip_include_public: bool,
    pub(crate) subnet_cidr: Entity<InputState>,
    pub(crate) whois_query: Entity<InputState>,
    pub(crate) whois_server: Entity<InputState>,
    pub(crate) serve_dir: Entity<InputState>,
    pub(crate) serve_bind: Entity<InputState>,
    pub(crate) serve_port: Entity<InputState>,
    pub(crate) serve_stop_tx: Option<watch::Sender<bool>>,
    pub(crate) bench_url: Entity<InputState>,
    pub(crate) bench_total: Entity<InputState>,
    pub(crate) bench_conc: Entity<InputState>,
    pub(crate) lookup_code: Entity<InputState>,
    pub(crate) mac_input: Entity<InputState>,
    pub(crate) mac_count: Entity<InputState>,
    pub(crate) probe_urls: Entity<TextareaState>,
    pub(crate) ws_url: Entity<InputState>,
    pub(crate) ws_message: Entity<TextareaState>,
    pub(crate) crypto_input: Entity<InputState>,
    pub(crate) crypto_secret: Entity<InputState>,
    pub(crate) crypto_iters: Entity<InputState>,

    // Dosya & Sistem alanları
    pub(crate) copy_source: Entity<InputState>,
    pub(crate) copy_destination: Entity<InputState>,
    pub(crate) copy_recursive: bool,
    pub(crate) hash_algo: HashAlgorithm,
    pub(crate) hash_is_file: bool,
    pub(crate) hash_file: Entity<InputState>,
    pub(crate) hash_text: Entity<TextareaState>,
    pub(crate) hash_expected: Entity<InputState>,
    pub(crate) search_root: Entity<InputState>,
    pub(crate) search_name: Entity<InputState>,
    pub(crate) search_content: Entity<InputState>,
    pub(crate) search_limit: Entity<InputState>,
    pub(crate) search_case_sensitive: bool,
    pub(crate) du_path: Entity<InputState>,
    pub(crate) du_max_items: Entity<InputState>,
    pub(crate) archive_action: ArchiveAction,
    pub(crate) archive_source: Entity<InputState>,
    pub(crate) archive_dest: Entity<InputState>,
    pub(crate) dedup_dir: Entity<InputState>,
    pub(crate) rename_dir: Entity<InputState>,
    pub(crate) rename_prefix: Entity<InputState>,
    pub(crate) rename_suffix: Entity<InputState>,
    pub(crate) rename_find: Entity<InputState>,
    pub(crate) rename_replace: Entity<InputState>,
    pub(crate) rename_numbered: bool,
    pub(crate) watch_path: Entity<InputState>,
    pub(crate) watch_interval: Entity<InputState>,
    pub(crate) watch_max_events: Entity<InputState>,
    pub(crate) env_file: Entity<InputState>,
    pub(crate) env_example: Entity<InputState>,
    pub(crate) eol_file: Entity<InputState>,
    pub(crate) loc_dir: Entity<InputState>,
    pub(crate) split_source: Entity<InputState>,
    pub(crate) split_dest: Entity<InputState>,
    pub(crate) split_chunk_kb: Entity<InputState>,
    pub(crate) ps_filter: Entity<InputState>,
    pub(crate) ps_limit: Entity<InputState>,
    pub(crate) clean_dir: Entity<InputState>,
    pub(crate) clip_text: Entity<TextareaState>,

    // Geliştirici Araçları alanları
    pub(crate) json_input: Entity<TextareaState>,
    pub(crate) encode_kind: EncodeKind,
    pub(crate) encode_input: Entity<TextareaState>,
    pub(crate) jwt_input: Entity<TextareaState>,
    pub(crate) jwt_sign_secret: Entity<InputState>,
    pub(crate) jwt_sign_input: Entity<TextareaState>,
    pub(crate) gen_count: Entity<InputState>,
    pub(crate) gen_length: Entity<InputState>,
    pub(crate) gen_upper: bool,
    pub(crate) gen_lower: bool,
    pub(crate) gen_digits: bool,
    pub(crate) gen_symbols: bool,
    pub(crate) time_input: Entity<InputState>,
    pub(crate) regex_pattern: Entity<InputState>,
    pub(crate) regex_text: Entity<TextareaState>,
    pub(crate) regex_ignore_case: bool,
    pub(crate) diff_files_mode: bool,
    pub(crate) diff_left_file: Entity<InputState>,
    pub(crate) diff_right_file: Entity<InputState>,
    pub(crate) diff_left_text: Entity<TextareaState>,
    pub(crate) diff_right_text: Entity<TextareaState>,
    pub(crate) convert_input: Entity<InputState>,
    pub(crate) cron_expr: Entity<InputState>,
    pub(crate) cron_count: Entity<InputState>,
    pub(crate) format_from: DataFormat,
    pub(crate) format_to: DataFormat,
    pub(crate) format_input: Entity<TextareaState>,
    pub(crate) qr_content: Entity<InputState>,
    pub(crate) qr_svg_path: Entity<InputState>,
    pub(crate) mock_kind: MockKind,
    pub(crate) mock_count: Entity<InputState>,
    pub(crate) jq_query: Entity<InputState>,
    pub(crate) jq_input: Entity<TextareaState>,
    pub(crate) sql_input: Entity<TextareaState>,
    pub(crate) curl_input: Entity<TextareaState>,
    pub(crate) escape_kind: EscapeKind,
    pub(crate) escape_input: Entity<TextareaState>,
    pub(crate) text_input: Entity<TextareaState>,
    pub(crate) md_input: Entity<TextareaState>,
    pub(crate) chmod_input: Entity<InputState>,
    pub(crate) semver_left: Entity<InputState>,
    pub(crate) semver_right: Entity<InputState>,
    pub(crate) hexdump_file: Entity<InputState>,
    pub(crate) hexdump_max: Entity<InputState>,
    pub(crate) url_parse_input: Entity<InputState>,
    pub(crate) cert_file: Entity<InputState>,
    pub(crate) unit_value: Entity<InputState>,
    pub(crate) unit_from: Entity<InputState>,
    pub(crate) unit_to: Entity<InputState>,
    pub(crate) gitignore_templates: Entity<InputState>,

    // Vektör DB (Qdrant) & RAG Sohbet alanları
    pub(crate) vec_show_guide: bool,
    pub(crate) vec_auto_fetched: bool,
    pub(crate) vec_qdrant_url: Entity<InputState>,
    pub(crate) vec_qdrant_key: Entity<InputState>,
    pub(crate) vec_collection: Entity<InputState>,
    pub(crate) vec_embed_url: Entity<InputState>,
    pub(crate) vec_embed_model: Entity<InputState>,
    pub(crate) vec_embed_key: Entity<InputState>,
    pub(crate) vec_chat_url: Entity<InputState>,
    pub(crate) vec_chat_model: Entity<InputState>,
    pub(crate) vec_chat_key: Entity<InputState>,
    pub(crate) vec_size: Entity<InputState>,
    pub(crate) vec_limit: Entity<InputState>,
    pub(crate) vec_min_score: Entity<InputState>,
    pub(crate) vec_chunk_size: Entity<InputState>,
    pub(crate) vec_overlap: Entity<InputState>,
    pub(crate) vec_distance: VectorDistance,
    pub(crate) vec_replace_source: bool,
    pub(crate) vec_ingest_dir: Entity<InputState>,
    pub(crate) vec_extensions: Entity<InputState>,
    pub(crate) vec_ids: Entity<InputState>,
    pub(crate) vec_filter: Entity<InputState>,
    pub(crate) vec_source_filter: Option<String>,
    pub(crate) vec_input: Entity<TextareaState>,
    pub(crate) vec_question: Entity<TextareaState>,
    pub(crate) vec_available_models: Vec<String>,
    pub(crate) vec_available_collections: Vec<String>,
    pub(crate) vec_sources: Vec<SourceSummary>,
    pub(crate) vec_chat_history: Vec<RagChatTurn>,
    pub(crate) vec_last_context: String,
    pub(crate) saved_vector_settings: SavedVectorSettings,

    // Yeni pratik araçlar (Port-Proc & Secret Tarayıcı)
    pub(crate) pp_port: Entity<InputState>,
    pub(crate) pp_kill_pid: Entity<InputState>,
    pub(crate) secrets_path: Entity<InputState>,
    pub(crate) secrets_max: Entity<InputState>,
    pub(crate) tail_file: Entity<InputState>,
    pub(crate) tail_lines: Entity<InputState>,
    pub(crate) tail_filter: Entity<InputState>,
    pub(crate) tail_ignore_case: bool,

    // Harici Eklenti Sistemi (plugin.json)
    pub(crate) plugins_list: Vec<med_cli_rs::LoadedPlugin>,
    pub(crate) plugin_manage_mode: bool,
    pub(crate) selected_plugin_idx: usize,
    pub(crate) plugin_param_inputs: Vec<(String, Entity<InputState>)>,
    pub(crate) plugin_extra_args: Entity<InputState>,

    // Çıktı ve çalışma durumu
    pub(crate) is_running: bool,
    pub(crate) last_status: Option<(bool, SharedString)>,
    pub(crate) last_output_path: Option<PathBuf>,
    pub(crate) page_outputs: HashMap<Page, PageOutput>,
    pub(crate) qr_preview: Option<QrPreview>,
    pub(crate) color_preview: Option<(u8, u8, u8)>,
    pub(crate) output_state: Entity<TextareaState>,
    /// `None`: sayfa türüne göre otomatik (RAG Sohbet Markdown, diğerleri Ham Metin).
    pub(crate) output_view: Option<OutputViewMode>,
    _subscriptions: Vec<Subscription>,
}

impl MedCliApp {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let runtime = Arc::new(
            tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .expect("Tokio çalışma zamanı başlatılamadı"),
        );

        let saved = load_gui_config();
        let dark_mode = theme::sync_initial_theme(window, cx);
        let lang = Lang::from_code(&saved.language);
        let favorites: Vec<Page> = saved
            .favorites
            .iter()
            .filter_map(|id| Page::from_id(id))
            .collect();
        let history: Vec<HistoryEntry> = saved
            .history
            .into_iter()
            .filter_map(|h| {
                Some(HistoryEntry {
                    page: Page::from_id(&h.tool_id)?,
                    time: h.time,
                    status: h.status,
                    is_error: h.is_error,
                    output: h.output,
                })
            })
            .collect();

        let inp = |ph: &'static str, def: &str, w: &mut Window, cx: &mut Context<Self>| {
            let def_owned = def.to_string();
            cx.new(|cx| {
                let st = InputState::new(w, cx).placeholder(ph);
                if def_owned.is_empty() {
                    st
                } else {
                    st.default_value(def_owned)
                }
            })
        };
        let ta = |ph: &'static str, w: &mut Window, cx: &mut Context<Self>| {
            cx.new(|cx| TextareaState::new(w, cx).placeholder(ph))
        };

        let sidebar_filter = inp("Araç filtrele...", "", window, cx);
        let palette_query = inp("Araç adı veya açıklama yazın...", "", window, cx);
        let history_filter = inp("Geçmişte ara...", "", window, cx);
        let table_filter = inp("Tabloda filtrele...", "", window, cx);
        let filter_sub = cx.subscribe(&sidebar_filter, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        let palette_sub = cx.subscribe(&palette_query, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        let hist_filter_sub = cx.subscribe(&history_filter, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        let tbl_filter_sub = cx.subscribe(&table_filter, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        let sv = saved.vector;
        let pick = |val: &str, fallback: &str| -> String {
            if val.trim().is_empty() {
                fallback.to_string()
            } else {
                val.trim().to_string()
            }
        };
        let vec_q_url = pick(&sv.qdrant_url, DEFAULT_QDRANT_URL);
        let vec_col = pick(&sv.collection, "docs");
        let vec_e_url = pick(&sv.embed_url, DEFAULT_EMBEDDING_URL);
        let vec_e_model = pick(&sv.embed_model, DEFAULT_EMBEDDING_MODEL);
        let vec_c_url = pick(&sv.chat_url, DEFAULT_CHAT_URL);
        let vec_c_model = pick(&sv.chat_model, DEFAULT_CHAT_MODEL);
        let vec_c_size = pick(&sv.chunk_size, "800");
        let vec_ov = pick(&sv.overlap, "100");
        let vec_tk = pick(&sv.top_k, "5");
        let vec_ms = pick(&sv.min_score, "0.25");
        let vec_ext = pick(&sv.extensions, DEFAULT_INGEST_EXTENSIONS);
        let vec_replace_source = sv.replace_source;
        let saved_vector_settings = SavedVectorSettings {
            qdrant_url: vec_q_url.clone(),
            collection: vec_col.clone(),
            embed_url: vec_e_url.clone(),
            embed_model: vec_e_model.clone(),
            chat_url: vec_c_url.clone(),
            chat_model: vec_c_model.clone(),
            chunk_size: vec_c_size.clone(),
            overlap: vec_ov.clone(),
            top_k: vec_tk.clone(),
            min_score: vec_ms.clone(),
            extensions: vec_ext.clone(),
            replace_source: vec_replace_source,
        };

        let initial_page = favorites.first().copied().unwrap_or(Page::Request);
        let mut initial_collapsed: HashSet<&'static str> =
            ["net", "files", "dev", "vec", "plugins"].into_iter().collect();
        // Favori yoksa Ağ & Güvenlik açık gelsin ki başlangıç ekranı boş kalmasın
        if favorites.is_empty() {
            initial_collapsed.remove("net");
        }

        let mut app = Self {
            runtime,
            active_page: initial_page,
            dark_mode,
            lang,
            favorites,
            sidebar_filter,
            collapsed_groups: initial_collapsed,
            palette_open: false,
            palette_query,
            show_history: false,
            history_filter,
            history,
            table_filter,
            table_sort: None,
            save_path: inp("./cikti.txt", "", window, cx),
            sidebar_collapsed: None,
            split_layout: None,

            req_url: inp("https://httpbin.org/get", "https://httpbin.org/get", window, cx),
            req_method: HttpMethod::Get,
            req_headers: ta("Her satıra bir başlık yazın:\nAccept: application/json", window, cx),
            req_body: ta("{\"mesaj\": \"merhaba\"}", window, cx),
            ping_host: inp("Ör. 8.8.8.8", "8.8.8.8", window, cx),
            ping_count: inp("4", "4", window, cx),
            port_host: inp("127.0.0.1", "127.0.0.1", window, cx),
            port_list: inp("80,443,8080", "80,443", window, cx),
            port_timeout: inp("500", "500", window, cx),
            dl_url: inp("https://example.com/dosya", "", window, cx),
            dl_output: inp("./indirilenler/", "", window, cx),
            dns_domain: inp("example.com", "example.com", window, cx),
            dns_server: inp("Varsayılan: sistem / 1.1.1.1", "", window, cx),
            dns_type: DnsRecordType::A,
            tls_host: inp("example.com", "example.com", window, cx),
            tls_port: inp("443", "443", window, cx),
            headers_url: inp("https://example.com", "https://example.com", window, cx),
            ip_include_public: false,
            subnet_cidr: inp("192.168.1.0/24", "192.168.1.0/24", window, cx),
            whois_query: inp("example.com", "example.com", window, cx),
            whois_server: inp("Varsayılan: otomatik IANA", "", window, cx),
            serve_dir: inp(".", ".", window, cx),
            serve_bind: inp("127.0.0.1", "127.0.0.1", window, cx),
            serve_port: inp("8080", "8080", window, cx),
            serve_stop_tx: None,
            bench_url: inp("https://httpbin.org/get", "https://httpbin.org/get", window, cx),
            bench_total: inp("20", "20", window, cx),
            bench_conc: inp("5", "5", window, cx),
            lookup_code: inp("404 veya 5432", "404", window, cx),
            mac_input: inp("aa-bb-cc-dd-ee-ff", "aa-bb-cc-dd-ee-ff", window, cx),
            mac_count: inp("3", "3", window, cx),
            probe_urls: ta("https://example.com\nhttps://httpbin.org/status/200", window, cx),
            ws_url: inp("wss://echo.websocket.org", "wss://echo.websocket.org", window, cx),
            ws_message: ta("merhaba websocket", window, cx),
            crypto_input: inp("mesaj veya şifre", "", window, cx),
            crypto_secret: inp("secret / salt", "", window, cx),
            crypto_iters: inp("10000", "10000", window, cx),

            copy_source: inp("Ör. src/main.rs", "", window, cx),
            copy_destination: inp("Ör. ./backup", "", window, cx),
            copy_recursive: false,
            hash_algo: HashAlgorithm::Sha256,
            hash_is_file: true,
            hash_file: inp("Cargo.toml", "", window, cx),
            hash_text: ta("Hash alınacak metin...", window, cx),
            hash_expected: inp("Beklenen hash (opsiyonel)", "", window, cx),
            search_root: inp(".", ".", window, cx),
            search_name: inp("Ör. .rs", "", window, cx),
            search_content: inp("Ör. run_copy", "", window, cx),
            search_limit: inp("100", "100", window, cx),
            search_case_sensitive: false,
            du_path: inp(".", ".", window, cx),
            du_max_items: inp("25", "25", window, cx),
            archive_action: ArchiveAction::Create,
            archive_source: inp("src veya paket.zip", "", window, cx),
            archive_dest: inp("paket.zip veya ./cikti", "", window, cx),
            dedup_dir: inp(".", ".", window, cx),
            rename_dir: inp("Hedef klasör", "", window, cx),
            rename_prefix: inp("yeni_", "", window, cx),
            rename_suffix: inp("_v2", "", window, cx),
            rename_find: inp("Aranacak", "", window, cx),
            rename_replace: inp("Yerine", "", window, cx),
            rename_numbered: false,
            watch_path: inp(".", ".", window, cx),
            watch_interval: inp("500", "500", window, cx),
            watch_max_events: inp("3", "3", window, cx),
            env_file: inp(".env", ".env", window, cx),
            env_example: inp(".env.example", ".env.example", window, cx),
            eol_file: inp("Cargo.toml", "Cargo.toml", window, cx),
            loc_dir: inp(".", ".", window, cx),
            split_source: inp("dosya.bin veya dosya.bin.part001", "", window, cx),
            split_dest: inp("./parcalar veya birlesik.bin", "", window, cx),
            split_chunk_kb: inp("1024", "1024", window, cx),
            ps_filter: inp("Süreç adı...", "", window, cx),
            ps_limit: inp("30", "30", window, cx),
            clean_dir: inp(".", ".", window, cx),
            clip_text: ta("Panoya yazılacak metin...", window, cx),

            json_input: ta("{\"ad\":\"med-cli-rs\",\"surum\":1}", window, cx),
            encode_kind: EncodeKind::Base64,
            encode_input: ta("Kodlanacak veya çözülecek metin...", window, cx),
            jwt_input: ta("eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9...", window, cx),
            jwt_sign_secret: inp("gizli-anahtar", "gizli-anahtar", window, cx),
            jwt_sign_input: ta("{\"sub\":\"123\",\"role\":\"admin\"}", window, cx),
            gen_count: inp("1", "1", window, cx),
            gen_length: inp("20", "20", window, cx),
            gen_upper: true,
            gen_lower: true,
            gen_digits: true,
            gen_symbols: true,
            time_input: inp("1700000000 veya 2026-12-22 15:30:00", "", window, cx),
            regex_pattern: inp(r"\w+@\w+\.\w+", r"\w+@\w+\.\w+", window, cx),
            regex_text: ta("İletişim: test@ornek.com ve info@demo.dev", window, cx),
            regex_ignore_case: false,
            diff_files_mode: false,
            diff_left_file: inp("a.txt", "", window, cx),
            diff_right_file: inp("b.txt", "", window, cx),
            diff_left_text: ta("İlk metin...", window, cx),
            diff_right_text: ta("İkinci metin...", window, cx),
            convert_input: inp("#3b82f6", "#3b82f6", window, cx),
            cron_expr: inp("*/15 9-17 * * 1-5", "*/15 9-17 * * 1-5", window, cx),
            cron_count: inp("5", "5", window, cx),
            format_from: DataFormat::Json,
            format_to: DataFormat::Yaml,
            format_input: ta("{\"ad\":\"Ali\",\"yas\":30}", window, cx),
            qr_content: inp("https://example.com", "https://example.com", window, cx),
            qr_svg_path: inp("Opsiyonel: ./qr.svg", "", window, cx),
            mock_kind: MockKind::Lorem,
            mock_count: inp("3", "3", window, cx),
            jq_query: inp("users[0].email", "users[0].email", window, cx),
            jq_input: ta("{\"users\":[{\"email\":\"ali@ornek.com\"}]}", window, cx),
            sql_input: ta("select id, name from users where active = 1 order by id", window, cx),
            curl_input: ta("curl -X POST -H 'Content-Type: application/json' -d '{\"a\":1}' https://example.com/api", window, cx),
            escape_kind: EscapeKind::Json,
            escape_input: ta("Merhaba \"dünya\"\n<test>", window, cx),
            text_input: ta("merhaba dunya\nsatir iki", window, cx),
            md_input: ta("# Başlık\n\nMerhaba **dünya** ve `kod`", window, cx),
            chmod_input: inp("755 veya rwxr-xr-x", "755", window, cx),
            semver_left: inp("1.5.3", "1.5.3", window, cx),
            semver_right: inp("^1.2.0", "^1.2.0", window, cx),
            hexdump_file: inp("Cargo.toml", "Cargo.toml", window, cx),
            hexdump_max: inp("512", "512", window, cx),
            url_parse_input: inp("https://example.com:8443/api?a=1&b=2#top", "https://example.com:8443/api?a=1&b=2#top", window, cx),
            cert_file: inp("cert.pem veya cert.crt", "", window, cx),
            unit_value: inp("1", "1", window, cx),
            unit_from: inp("GiB", "GiB", window, cx),
            unit_to: inp("MiB", "MiB", window, cx),
            gitignore_templates: inp("rust,vscode,windows", "rust,vscode,windows", window, cx),

            vec_show_guide: true,
            vec_auto_fetched: false,
            vec_qdrant_url: inp(DEFAULT_QDRANT_URL, &vec_q_url, window, cx),
            vec_qdrant_key: inp("Opsiyonel (Cloud)", "", window, cx),
            vec_collection: inp("ornek_koleksiyon", &vec_col, window, cx),
            vec_embed_url: inp(DEFAULT_EMBEDDING_URL, &vec_e_url, window, cx),
            vec_embed_model: inp(DEFAULT_EMBEDDING_MODEL, &vec_e_model, window, cx),
            vec_embed_key: inp("Opsiyonel", "", window, cx),
            vec_chat_url: inp(DEFAULT_CHAT_URL, &vec_c_url, window, cx),
            vec_chat_model: inp(DEFAULT_CHAT_MODEL, &vec_c_model, window, cx),
            vec_chat_key: inp("Opsiyonel", "", window, cx),
            vec_size: inp("1024", "1024", window, cx),
            vec_limit: inp("5", &vec_tk, window, cx),
            vec_min_score: inp("0.25", &vec_ms, window, cx),
            vec_chunk_size: inp("800", &vec_c_size, window, cx),
            vec_overlap: inp("100", &vec_ov, window, cx),
            vec_distance: VectorDistance::Cosine,
            vec_replace_source,
            vec_ingest_dir: inp("İndekslenecek klasör yolu...", "", window, cx),
            vec_extensions: inp(DEFAULT_INGEST_EXTENSIONS, &vec_ext, window, cx),
            vec_ids: inp("1,2 veya uuid (ingest için kaynak adı)", "", window, cx),
            vec_filter: inp("{\"must\":[{\"key\":\"source\",\"match\":{\"value\":\"not.md\"}}]}", "", window, cx),
            vec_source_filter: None,
            vec_input: ta("Metin, [0.1, 0.2] vektör veya JSON/JSONL noktaları...", window, cx),
            vec_question: ta("Yüklediğiniz kaynaklar hakkında sorunuzu yazın...", window, cx),
            vec_available_models: Vec::new(),
            vec_available_collections: Vec::new(),
            vec_sources: Vec::new(),
            vec_chat_history: Vec::new(),
            vec_last_context: String::new(),
            saved_vector_settings,

            pp_port: inp("3000", "8080", window, cx),
            pp_kill_pid: inp("Opsiyonel PID", "", window, cx),
            secrets_path: inp(".", ".", window, cx),
            secrets_max: inp("100", "100", window, cx),
            tail_file: inp("app.log", "", window, cx),
            tail_lines: inp("100", "100", window, cx),
            tail_filter: inp("ERROR|WARN", "", window, cx),
            tail_ignore_case: true,

            plugins_list: med_cli_rs::discover_plugins(),
            plugin_manage_mode: true,
            selected_plugin_idx: 0,
            plugin_param_inputs: Vec::new(),
            plugin_extra_args: inp("--flag value", "", window, cx),

            is_running: false,
            last_status: None,
            last_output_path: None,
            page_outputs: HashMap::new(),
            qr_preview: None,
            color_preview: None,
            output_state: ta(initial_page.output_placeholder_for(lang), window, cx),
            output_view: None,
            _subscriptions: vec![filter_sub, palette_sub, hist_filter_sub, tbl_filter_sub],
        };
        if lang == Lang::En {
            app.apply_language_placeholders(lang, window, cx);
            window.set_window_title(lang.pick(
                "med-cli-rs — 65 Araçlı Masaüstü Kutusu",
                "med-cli-rs — 65-Tool Desktop Kit",
            ));
        }
        if matches!(
            initial_page,
            Page::VectorChat | Page::VectorIngest | Page::VectorManage
        ) {
            app.auto_fetch_vector_metadata(window, cx);
        }
        app.rebuild_plugin_param_inputs(window, cx);
        app
    }

    pub(crate) fn t(&self, tr: &'static str, en: &'static str) -> &'static str {
        self.lang.pick(tr, en)
    }

    pub(crate) fn tr_ui(&self, text: impl Into<SharedString>) -> SharedString {
        ui_text(self.lang, text)
    }

    pub(crate) fn persist_config(&self) {
        let cfg = GuiConfig {
            dark_mode: self.dark_mode,
            language: self.lang.code().to_string(),
            favorites: self.favorites.iter().map(|p| p.id().to_string()).collect(),
            history: self
                .history
                .iter()
                .map(|h| SavedHistoryEntry {
                    tool_id: h.page.id().to_string(),
                    tool_label: h.page.sidebar_label().to_string(),
                    time: h.time.clone(),
                    status: h.status.clone(),
                    is_error: h.is_error,
                    output: h.output.clone(),
                })
                .collect(),
            vector: self.saved_vector_settings.clone(),
        };
        let _ = save_gui_config(&cfg);
    }

    pub(crate) fn snapshot_and_persist_vector_settings(&mut self, cx: &App) {
        self.saved_vector_settings = SavedVectorSettings {
            qdrant_url: self.vec_qdrant_url.read(cx).value().trim().to_string(),
            collection: self.vec_collection.read(cx).value().trim().to_string(),
            embed_url: self.vec_embed_url.read(cx).value().trim().to_string(),
            embed_model: self.vec_embed_model.read(cx).value().trim().to_string(),
            chat_url: self.vec_chat_url.read(cx).value().trim().to_string(),
            chat_model: self.vec_chat_model.read(cx).value().trim().to_string(),
            chunk_size: self.vec_chunk_size.read(cx).value().trim().to_string(),
            overlap: self.vec_overlap.read(cx).value().trim().to_string(),
            top_k: self.vec_limit.read(cx).value().trim().to_string(),
            min_score: self.vec_min_score.read(cx).value().trim().to_string(),
            extensions: self.vec_extensions.read(cx).value().trim().to_string(),
            replace_source: self.vec_replace_source,
        };
        self.persist_config();
    }

    fn toggle_favorite(&mut self, page: Page, cx: &mut Context<Self>) {
        if let Some(pos) = self.favorites.iter().position(|&p| p == page) {
            self.favorites.remove(pos);
        } else {
            self.favorites.push(page);
        }
        self.persist_config();
        cx.notify();
    }

    pub(crate) fn switch_page(
        &mut self,
        next_page: Page,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.active_page == next_page {
            return;
        }
        // Geçerli sayfanın çıktısını ve durumunu sakla
        let cur_text = self.output_state.read(cx).value().to_string();
        self.page_outputs.insert(
            self.active_page,
            PageOutput {
                text: cur_text,
                status: self.last_status.clone(),
                output_path: self.last_output_path.clone(),
            },
        );

        self.active_page = next_page;
        self.output_view = None;
        self.table_sort = None;
        let saved = self.page_outputs.get(&next_page).cloned().unwrap_or_default();
        self.last_status = saved.status;
        self.last_output_path = saved.output_path;

        self.output_state.update(cx, |state, cx| {
            state.set_placeholder(next_page.output_placeholder_for(self.lang), window, cx);
            state.set_value(saved.text, window, cx);
        });
        if matches!(
            next_page,
            Page::VectorChat | Page::VectorIngest | Page::VectorManage
        ) && !self.vec_auto_fetched
        {
            self.auto_fetch_vector_metadata(window, cx);
        }
        cx.notify();
    }

    pub(crate) fn set_output_for_page(
        &mut self,
        page: Page,
        is_error: bool,
        status: impl Into<SharedString>,
        text: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let status_s: SharedString = status.into();
        let text_s: SharedString = text.into();
        self.is_running = false;
        let now = run_time_now().utc_readable;
        let short_time = now.split(' ').nth(1).unwrap_or(&now).to_string();

        self.history.insert(
            0,
            HistoryEntry {
                page,
                time: short_time,
                status: status_s.to_string(),
                is_error,
                output: text_s.to_string(),
            },
        );
        self.history.truncate(25);
        self.persist_config();

        let path_for_page = if page == self.active_page {
            self.last_output_path.clone()
        } else {
            self.page_outputs
                .get(&page)
                .and_then(|po| po.output_path.clone())
        };

        self.page_outputs.insert(
            page,
            PageOutput {
                text: text_s.to_string(),
                status: Some((is_error, status_s.clone())),
                output_path: path_for_page,
            },
        );

        if page == self.active_page {
            self.last_status = Some((is_error, status_s));
            self.output_state.update(cx, |state, cx| {
                state.set_value(text_s, window, cx);
            });
        }
        cx.notify();
    }

    pub(crate) fn set_output(
        &mut self,
        is_error: bool,
        status: impl Into<SharedString>,
        text: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_output_for_page(self.active_page, is_error, status, text, window, cx);
    }

    pub(crate) fn run_blocking_task<F>(
        &mut self,
        running_label: impl Into<SharedString>,
        ok_label: &'static str,
        err_label: &'static str,
        task: F,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) where
        F: FnOnce() -> anyhow::Result<String> + Send + 'static,
    {
        let target_page = self.active_page;
        let running_s: SharedString = running_label.into();
        self.is_running = true;
        self.last_status = Some((false, running_s.clone()));
        if let Some(out_path) = self.last_output_path.clone() {
            self.page_outputs.insert(
                target_page,
                PageOutput {
                    text: self.output_state.read(cx).value().to_string(),
                    status: Some((false, running_s)),
                    output_path: Some(out_path),
                },
            );
        }
        cx.notify();

        let runtime = self.runtime.clone();
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    runtime.block_on(async move {
                        tokio::task::spawn_blocking(task)
                            .await
                            .map_err(|e| anyhow::anyhow!("Görev hatası: {}", e))?
                    })
                })
                .await;

            let _ = this.update_in(cx, |this, window, cx| match result {
                Ok(text) => this.set_output_for_page(target_page, false, ok_label, text, window, cx),
                Err(err) => {
                    this.set_output_for_page(target_page, true, err_label, err.to_string(), window, cx)
                }
            });
        })
        .detach();
    }

    fn clear_output(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.last_status = None;
        self.last_output_path = None;
        if self.active_page == Page::Qr {
            self.qr_preview = None;
        }
        if self.active_page == Page::Convert {
            self.color_preview = None;
        }
        self.page_outputs.remove(&self.active_page);
        self.output_state.update(cx, |state, cx| {
            state.set_value("", window, cx);
        });
        cx.notify();
    }

    fn copy_output(&mut self, cx: &mut Context<Self>) {
        let text = self.output_state.read(cx).value().to_string();
        if text.is_empty() {
            return;
        }
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.last_status = Some((false, self.t("Panoya kopyalandı", "Copied to clipboard").into()));
        cx.notify();
    }

    fn save_output(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let path_raw = self.save_path.read(cx).value().trim().to_string();
        let text = self.output_state.read(cx).value().to_string();
        if path_raw.is_empty() {
            self.last_status = Some((true, "Kaydedilecek dosya adı girin".into()));
            cx.notify();
            return;
        }
        let target = std::path::Path::new(&path_raw);
        if let Some(parent) = target.parent() {
            if !parent.as_os_str().is_empty() {
                let _ = fs::create_dir_all(parent);
            }
        }
        match fs::write(target, &text) {
            Ok(()) => {
                let abs = resolve_absolute_path(target);
                self.last_status = Some((false, format!("Kaydedildi: {}", abs.display()).into()));
                self.last_output_path = Some(abs);
            }
            Err(err) => self.last_status = Some((true, format!("Kayıt hatası: {}", err).into())),
        }
        let _ = window;
        cx.notify();
    }

    fn delete_history_entry(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.history.len() {
            self.history.remove(index);
            self.persist_config();
            cx.notify();
        }
    }

    fn clear_all_history(&mut self, cx: &mut Context<Self>) {
        if self.history.is_empty() {
            return;
        }
        self.history.clear();
        self.persist_config();
        self.last_status = Some((false, self.t("Geçmiş temizlendi", "History cleared").into()));
        cx.notify();
    }

    fn export_history_json(&mut self, cx: &mut Context<Self>) {
        let entries: Vec<SavedHistoryEntry> = self
            .history
            .iter()
            .map(|h| SavedHistoryEntry {
                tool_id: h.page.id().to_string(),
                tool_label: h.page.sidebar_label_for(self.lang).to_string(),
                time: h.time.clone(),
                status: h.status.clone(),
                is_error: h.is_error,
                output: h.output.clone(),
            })
            .collect();
        match format_vector_pretty(&entries) {
            Ok(json) => {
                let target = std::path::Path::new("./med-cli-history.json");
                match fs::write(target, &json) {
                    Ok(()) => {
                        let abs = resolve_absolute_path(target);
                        self.last_status = Some((
                            false,
                            format!(
                                "{}: {}",
                                self.t("Geçmiş dışa aktarıldı", "History exported"),
                                abs.display()
                            )
                            .into(),
                        ));
                    }
                    Err(err) => {
                        self.last_status = Some((
                            true,
                            format!("{}: {}", self.t("Kayıt hatası", "Save error"), err).into(),
                        ));
                    }
                }
            }
            Err(err) => {
                self.last_status = Some((true, err.to_string().into()));
            }
        }
        cx.notify();
    }

    fn handle_external_drop(
        &mut self,
        paths: &[PathBuf],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(first) = paths.first() else {
            return;
        };
        let path_str = first.to_string_lossy().into_owned();
        let file_name = first
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path_str.clone());
        let is_dir = first.is_dir();

        let set_input = |ent: &Entity<InputState>, val: String, w: &mut Window, cx: &mut Context<Self>| {
            ent.update(cx, |st, cx| st.set_value(val, w, cx));
        };
        let load_text = |ent: &Entity<TextareaState>,
                         p: &PathBuf,
                         w: &mut Window,
                         cx: &mut Context<Self>|
         -> bool {
            if p.is_dir() {
                return false;
            }
            if let Ok(meta) = fs::metadata(p) {
                if meta.len() > 2 * 1024 * 1024 {
                    return false;
                }
            }
            if let Ok(content) = fs::read_to_string(p) {
                ent.update(cx, |st, cx| st.set_value(content, w, cx));
                true
            } else {
                false
            }
        };

        let mut handled = true;
        match self.active_page {
            Page::VectorIngest | Page::VectorChat | Page::VectorManage => {
                if is_dir {
                    set_input(&self.vec_ingest_dir, path_str.clone(), window, cx);
                } else if load_text(&self.vec_input, first, window, cx) {
                    set_input(&self.vec_ids, file_name.clone(), window, cx);
                } else {
                    handled = false;
                }
            }
            Page::Hash => {
                self.hash_is_file = true;
                set_input(&self.hash_file, path_str.clone(), window, cx);
            }
            Page::Copy => set_input(&self.copy_source, path_str.clone(), window, cx),
            Page::Archive => set_input(&self.archive_source, path_str.clone(), window, cx),
            Page::Du => set_input(&self.du_path, path_str.clone(), window, cx),
            Page::Search => set_input(&self.search_root, path_str.clone(), window, cx),
            Page::Dedup => set_input(&self.dedup_dir, path_str.clone(), window, cx),
            Page::Loc => set_input(&self.loc_dir, path_str.clone(), window, cx),
            Page::Clean => set_input(&self.clean_dir, path_str.clone(), window, cx),
            Page::Rename => set_input(&self.rename_dir, path_str.clone(), window, cx),
            Page::Serve => set_input(&self.serve_dir, path_str.clone(), window, cx),
            Page::Watch => set_input(&self.watch_path, path_str.clone(), window, cx),
            Page::Split => set_input(&self.split_source, path_str.clone(), window, cx),
            Page::Eol => set_input(&self.eol_file, path_str.clone(), window, cx),
            Page::Hexdump => set_input(&self.hexdump_file, path_str.clone(), window, cx),
            Page::Cert => set_input(&self.cert_file, path_str.clone(), window, cx),
            Page::Env => set_input(&self.env_file, path_str.clone(), window, cx),
            Page::Secrets => set_input(&self.secrets_path, path_str.clone(), window, cx),
            Page::Tail => set_input(&self.tail_file, path_str.clone(), window, cx),
            Page::Json => handled = load_text(&self.json_input, first, window, cx),
            Page::Format => handled = load_text(&self.format_input, first, window, cx),
            Page::Jq => handled = load_text(&self.jq_input, first, window, cx),
            Page::Sql => handled = load_text(&self.sql_input, first, window, cx),
            Page::Md => handled = load_text(&self.md_input, first, window, cx),
            Page::Text => handled = load_text(&self.text_input, first, window, cx),
            Page::Encode => handled = load_text(&self.encode_input, first, window, cx),
            Page::Jwt => handled = load_text(&self.jwt_input, first, window, cx),
            Page::Regex => handled = load_text(&self.regex_text, first, window, cx),
            _ => {
                handled = false;
            }
        }

        if handled {
            self.last_status = Some((
                false,
                format!("{}: {}", self.t("Bırakıldı", "Dropped"), file_name).into(),
            ));
        } else {
            self.last_status = Some((
                true,
                format!(
                    "{}: {}",
                    self.t("Bu sayfa için desteklenmeyen dosya", "Unsupported drop for this page"),
                    file_name
                )
                .into(),
            ));
        }
        cx.notify();
    }

    fn apply_language_placeholders(
        &self,
        lang: Lang,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let set_in = |e: &Entity<InputState>, tr: &'static str, en: &'static str, w: &mut Window, cx: &mut Context<Self>| {
            let ph = lang.pick(tr, en);
            e.update(cx, |st, cx| st.set_placeholder(ph, w, cx));
        };
        let set_ta = |e: &Entity<TextareaState>, tr: &'static str, en: &'static str, w: &mut Window, cx: &mut Context<Self>| {
            let ph = lang.pick(tr, en);
            e.update(cx, |st, cx| st.set_placeholder(ph, w, cx));
        };

        set_in(&self.sidebar_filter, "Araç filtrele...", "Filter tools...", window, cx);
        set_in(
            &self.palette_query,
            "Araç adı veya açıklama yazın...",
            "Type a tool name or description...",
            window,
            cx,
        );
        set_in(&self.history_filter, "Geçmişte ara...", "Filter history...", window, cx);
        set_in(&self.table_filter, "Tabloda filtrele...", "Filter table...", window, cx);
        self.output_state.update(cx, |st, cx| {
            st.set_placeholder(self.active_page.output_placeholder_for(lang), window, cx);
        });

        // Ağ & Güvenlik
        set_ta(
            &self.req_headers,
            "Her satıra bir başlık yazın:\nAccept: application/json",
            "One header per line:\nAccept: application/json",
            window,
            cx,
        );
        set_in(&self.ping_host, "Ör. 8.8.8.8", "e.g. 8.8.8.8", window, cx);
        set_in(&self.dl_output, "./indirilenler/", "./downloads/", window, cx);
        set_in(
            &self.dns_server,
            "Varsayılan: sistem / 1.1.1.1",
            "Default: system / 1.1.1.1",
            window,
            cx,
        );
        set_in(
            &self.whois_server,
            "Varsayılan: otomatik IANA",
            "Default: auto IANA",
            window,
            cx,
        );
        set_in(&self.lookup_code, "404 veya 5432", "404 or 5432", window, cx);
        set_in(&self.crypto_input, "mesaj veya şifre", "message or password", window, cx);

        // Dosya & Sistem
        set_in(&self.copy_source, "Ör. src/main.rs", "e.g. src/main.rs", window, cx);
        set_in(&self.copy_destination, "Ör. ./backup", "e.g. ./backup", window, cx);
        set_ta(&self.hash_text, "Hash alınacak metin...", "Text to hash...", window, cx);
        set_in(
            &self.hash_expected,
            "Beklenen hash (opsiyonel)",
            "Expected hash (optional)",
            window,
            cx,
        );
        set_in(&self.search_name, "Ör. .rs", "e.g. .rs", window, cx);
        set_in(&self.search_content, "Ör. run_copy", "e.g. run_copy", window, cx);
        set_in(
            &self.archive_source,
            "src veya paket.zip",
            "src or package.zip",
            window,
            cx,
        );
        set_in(
            &self.archive_dest,
            "paket.zip veya ./cikti",
            "package.zip or ./output",
            window,
            cx,
        );
        set_in(&self.rename_dir, "Hedef klasör", "Target folder", window, cx);
        set_in(&self.rename_find, "Aranacak", "Find", window, cx);
        set_in(&self.rename_replace, "Yerine", "Replace with", window, cx);
        set_in(
            &self.split_source,
            "dosya.bin veya dosya.bin.part001",
            "file.bin or file.bin.part001",
            window,
            cx,
        );
        set_in(
            &self.split_dest,
            "./parcalar veya birlesik.bin",
            "./parts or merged.bin",
            window,
            cx,
        );
        set_in(&self.ps_filter, "Süreç adı...", "Process name...", window, cx);
        set_ta(
            &self.clip_text,
            "Panoya yazılacak metin...",
            "Text to copy to clipboard...",
            window,
            cx,
        );

        // Geliştirici Araçları
        set_ta(
            &self.encode_input,
            "Kodlanacak veya çözülecek metin...",
            "Text to encode or decode...",
            window,
            cx,
        );
        set_in(
            &self.time_input,
            "1700000000 veya 2026-12-22 15:30:00",
            "1700000000 or 2026-12-22 15:30:00",
            window,
            cx,
        );
        set_ta(&self.diff_left_text, "İlk metin...", "First text...", window, cx);
        set_ta(&self.diff_right_text, "İkinci metin...", "Second text...", window, cx);
        set_in(&self.qr_svg_path, "Opsiyonel: ./qr.svg", "Optional: ./qr.svg", window, cx);
        set_in(&self.chmod_input, "755 veya rwxr-xr-x", "755 or rwxr-xr-x", window, cx);
        set_in(&self.cert_file, "cert.pem veya cert.crt", "cert.pem or cert.crt", window, cx);

        // Vektör DB (Qdrant) & RAG
        set_in(&self.vec_qdrant_key, "Opsiyonel (Cloud)", "Optional (Cloud)", window, cx);
        set_in(&self.vec_collection, "ornek_koleksiyon", "sample_collection", window, cx);
        set_in(&self.vec_embed_key, "Opsiyonel", "Optional", window, cx);
        set_in(&self.vec_chat_key, "Opsiyonel", "Optional", window, cx);
        set_in(
            &self.vec_ingest_dir,
            "İndekslenecek klasör yolu...",
            "Folder path to index...",
            window,
            cx,
        );
        set_in(
            &self.vec_ids,
            "1,2 veya uuid (ingest için kaynak adı)",
            "1,2 or uuid (source name for ingest)",
            window,
            cx,
        );
        set_ta(
            &self.vec_input,
            "Metin, [0.1, 0.2] vektör veya JSON/JSONL noktaları...",
            "Text, [0.1, 0.2] vector, or JSON/JSONL points...",
            window,
            cx,
        );
        set_ta(
            &self.vec_question,
            "Yüklediğiniz kaynaklar hakkında sorunuzu yazın...",
            "Ask a question about your indexed sources...",
            window,
            cx,
        );
        set_in(&self.pp_kill_pid, "Opsiyonel PID", "Optional PID", window, cx);
    }

    fn set_language(&mut self, lang: Lang, window: &mut Window, cx: &mut Context<Self>) {
        if self.lang == lang {
            return;
        }
        self.lang = lang;
        self.apply_language_placeholders(lang, window, cx);
        let win_title = lang.pick(
            "med-cli-rs — 65 Araçlı Masaüstü Kutusu",
            "med-cli-rs — 65-Tool Desktop Kit",
        );
        window.set_window_title(win_title);
        self.persist_config();
        cx.notify();
    }

    fn toggle_theme(&mut self, dark: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.dark_mode = dark;
        Theme::change(
            if dark {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            },
            Some(window),
            cx,
        );
        self.persist_config();
        cx.notify();
    }

    pub(crate) fn form_field(
        &self,
        label: impl Into<SharedString>,
        control: impl IntoElement,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let localized = self.tr_ui(label);
        div()
            .flex()
            .flex_col()
            .gap_1p5()
            .child(
                Label::new(localized)
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(cx.theme().foreground),
            )
            .child(control)
    }

    /// Çok satırlı metin alanı ve sağ üstünde native "Dosyadan Yükle..." seçicisi.
    pub(crate) fn textarea_with_file(
        &self,
        btn_id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        state: &Entity<TextareaState>,
        height: Pixels,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let target = state.clone();
        let localized = self.tr_ui(label);
        let load_lbl = self.t("Dosyadan Yükle...", "Load from File...");
        let prompt_txt: SharedString = self
            .t(
                "Metin girdisi için dosya seçin",
                "Select a file for text input",
            )
            .into();
        div()
            .flex()
            .flex_col()
            .gap_1p5()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        Label::new(localized)
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(cx.theme().foreground),
                    )
                    .child(
                        Button::new(btn_id.into())
                            .cursor_pointer()
                            .outline()
                            .small()
                            .label(load_lbl)
                            .on_click(cx.listener(move |_, _, window, cx| {
                                let rx = cx.prompt_for_paths(PathPromptOptions {
                                    files: true,
                                    directories: false,
                                    multiple: false,
                                    prompt: Some(prompt_txt.clone()),
                                });
                                let target = target.clone();
                                cx.spawn_in(window, async move |this, cx| {
                                    if let Ok(Ok(Some(paths))) = rx.await {
                                        if let Some(first) = paths.into_iter().next() {
                                            let file_name = first
                                                .file_name()
                                                .map(|n| n.to_string_lossy().into_owned())
                                                .unwrap_or_else(|| {
                                                    first.to_string_lossy().into_owned()
                                                });
                                            match fs::read_to_string(&first) {
                                                Ok(content) => {
                                                    let _ = this.update_in(cx, |app, window, cx| {
                                                        target.update(cx, |st, cx| {
                                                            st.set_value(content, window, cx);
                                                        });
                                                        app.last_status = Some((
                                                            false,
                                                            format!("Yüklendi: {}", file_name)
                                                                .into(),
                                                        ));
                                                        cx.notify();
                                                    });
                                                }
                                                Err(err) => {
                                                    let _ = this.update_in(cx, |app, _, cx| {
                                                        app.last_status = Some((
                                                            true,
                                                            format!(
                                                                "Dosya okunamadı ({}): {}",
                                                                file_name, err
                                                            )
                                                            .into(),
                                                        ));
                                                        cx.notify();
                                                    });
                                                }
                                            }
                                        }
                                    }
                                })
                                .detach();
                            })),
                    ),
            )
            .child(Textarea::new(state).h(height))
    }

    /// Yerel dosya veya klasör seçme diyaloğu (`Seç...`) içeren yol alanı.
    pub(crate) fn path_field(
        &self,
        btn_id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        input_state: &Entity<InputState>,
        is_dir: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let target = input_state.clone();
        let prompt_label: SharedString = if is_dir {
            self.t("Klasör seçin", "Select folder").into()
        } else {
            self.t("Dosya seçin", "Select file").into()
        };
        let localized = self.tr_ui(label);
        let browse_lbl = self.t("Seç...", "Browse...");

        div()
            .flex()
            .flex_col()
            .gap_1p5()
            .child(
                Label::new(localized)
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(cx.theme().foreground),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .w_full()
                    .min_w_0()
                    .child(div().flex_1().min_w_0().child(Input::new(input_state)))
                    .child(
                        Button::new(btn_id.into())
                            .cursor_pointer()
                            .outline()
                            .label(browse_lbl)
                            .on_click(cx.listener(move |_, _, window, cx| {
                                let rx = cx.prompt_for_paths(PathPromptOptions {
                                    files: !is_dir,
                                    directories: is_dir,
                                    multiple: false,
                                    prompt: Some(prompt_label.clone()),
                                });
                                let target = target.clone();
                                cx.spawn_in(window, async move |_, cx| {
                                    if let Ok(Ok(Some(paths))) = rx.await {
                                        if let Some(first) = paths.into_iter().next() {
                                            let path_str = first.to_string_lossy().into_owned();
                                            let _ = cx.update(|window, cx| {
                                                target.update(cx, |st, cx| {
                                                    st.set_value(path_str, window, cx);
                                                });
                                            });
                                        }
                                    }
                                })
                                .detach();
                            })),
                    ),
            )
    }

    fn sidebar_item(&self, page: Page, cx: &mut Context<Self>) -> SidebarMenuItem {
        SidebarMenuItem::new(page.sidebar_label_for(self.lang))
            .cursor_pointer()
            .active(self.active_page == page)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.switch_page(page, window, cx);
            }))
    }

    fn render_sidebar(&self, collapsed: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let dark_mode = self.dark_mode;
        let filter = self.sidebar_filter.read(cx).value().to_string();

        let fav_items: Vec<Page> = self
            .favorites
            .iter()
            .copied()
            .filter(|p| p.matches_filter(&filter))
            .collect();
        let network_items: Vec<Page> = Page::NETWORK_PAGES
            .into_iter()
            .filter(|p| p.matches_filter(&filter))
            .collect();
        let file_items: Vec<Page> = Page::FILE_PAGES
            .into_iter()
            .filter(|p| p.matches_filter(&filter))
            .collect();
        let dev_items: Vec<Page> = Page::DEVTOOLS_PAGES
            .into_iter()
            .filter(|p| p.matches_filter(&filter))
            .collect();
        let vector_items: Vec<Page> = Page::VECTOR_PAGES
            .into_iter()
            .filter(|p| p.matches_filter(&filter))
            .collect();

        let mut sidebar = Sidebar::new("main-sidebar")
            .collapsible(SidebarCollapsible::Offcanvas)
            .collapsed(collapsed)
            .header(
            SidebarHeader::new().child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .w_full()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .min_w_0()
                                    .child(app_icon(32.))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap_0p5()
                                            .min_w_0()
                                            .child(
                                                div()
                                                    .text_base()
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(cx.theme().foreground)
                                                    .truncate()
                                                    .child("med-cli-rs"),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(cx.theme().muted_foreground)
                                                    .truncate()
                                                    .child(self.t(
                                                        "65 Araçlı Masaüstü Kutusu",
                                                        "65-Tool Desktop Kit",
                                                    )),
                                            ),
                                    ),
                            )
                            .child(
                                Button::new("open-palette-btn")
                                    .cursor_pointer()
                                    .ghost()
                                    .small()
                                    .label("Ctrl+K")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.palette_open = true;
                                        this.palette_query.update(cx, |s, cx| {
                                            s.set_value("", window, cx);
                                        });
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(Input::new(&self.sidebar_filter).small()),
            ),
        );

        let has_filter = !filter.trim().is_empty();
        let weak_self = cx.entity().downgrade();
        let on_group_toggle: GroupToggleFn =
            std::rc::Rc::new(move |key: &'static str, _, cx: &mut App| {
                let _ = weak_self.update(cx, |this, cx| {
                    if !this.collapsed_groups.remove(key) {
                        this.collapsed_groups.insert(key);
                    }
                    cx.notify();
                });
            });
        let mut group_idx = 0usize;
        let mut add_group =
            |sidebar: Sidebar<IconSidebarGroup>, key: &'static str, icon: IconName, label: &'static str, pages: Vec<Page>, cx: &mut Context<Self>| -> Sidebar<IconSidebarGroup> {
                if pages.is_empty() {
                    return sidebar;
                }
                let count = pages.len();
                let expanded = has_filter || !self.collapsed_groups.contains(key);
                let show_divider = group_idx > 0;
                group_idx += 1;
                let mut menu = SidebarMenu::new();
                for page in pages {
                    menu = menu.child(self.sidebar_item(page, cx));
                }
                sidebar.child(IconSidebarGroup::new(
                    key,
                    icon,
                    label,
                    count,
                    expanded,
                    show_divider,
                    menu,
                    on_group_toggle.clone(),
                ))
            };

        sidebar = add_group(
            sidebar,
            "fav",
            IconName::Star,
            self.t("Favoriler", "Favorites"),
            fav_items,
            cx,
        );
        sidebar = add_group(
            sidebar,
            "net",
            IconName::Globe,
            self.t("Ağ & Güvenlik", "Network & Security"),
            network_items,
            cx,
        );
        sidebar = add_group(
            sidebar,
            "files",
            IconName::Folder,
            self.t("Dosya & Sistem", "Files & System"),
            file_items,
            cx,
        );
        sidebar = add_group(
            sidebar,
            "dev",
            IconName::SquareTerminal,
            self.t("Geliştirici Araçları", "Developer Tools"),
            dev_items,
            cx,
        );
        sidebar = add_group(
            sidebar,
            "vec",
            IconName::Bot,
            self.t("Vektör DB (RAG)", "Vector DB (RAG)"),
            vector_items,
            cx,
        );
        let q_lower = filter.trim().to_lowercase();
        let is_en = self.lang == Lang::En;
        let filtered_plugins: Vec<(usize, &med_cli_rs::LoadedPlugin)> = self
            .plugins_list
            .iter()
            .enumerate()
            .filter(|(_, p)| {
                if q_lower.is_empty() {
                    true
                } else {
                    p.manifest.id.to_lowercase().contains(&q_lower)
                        || p.manifest.name.to_lowercase().contains(&q_lower)
                        || p.manifest.name_en.to_lowercase().contains(&q_lower)
                        || p.manifest.description.to_lowercase().contains(&q_lower)
                        || p.manifest.description_en.to_lowercase().contains(&q_lower)
                }
            })
            .collect();
        let show_manage_row = q_lower.is_empty()
            || self
                .t("eklenti ekle yönet", "add manage plugins")
                .contains(&q_lower)
            || !filtered_plugins.is_empty();
        if show_manage_row || !filtered_plugins.is_empty() {
            let mut plugin_menu = SidebarMenu::new();
            let mut plugin_count = 0usize;
            if show_manage_row {
                plugin_count += 1;
                plugin_menu = plugin_menu.child(
                    SidebarMenuItem::new(self.t("+ Eklenti Ekle & Yönet", "+ Add & Manage Plugins"))
                        .cursor_pointer()
                        .active(self.active_page == Page::Plugins && self.plugin_manage_mode)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.plugin_manage_mode = true;
                            this.switch_page(Page::Plugins, window, cx);
                            cx.notify();
                        })),
                );
            }
            for (idx, p) in filtered_plugins {
                plugin_count += 1;
                let item_label = p.manifest.display_name(is_en).to_string();
                let is_active = self.active_page == Page::Plugins
                    && !self.plugin_manage_mode
                    && self.selected_plugin_idx == idx;
                plugin_menu = plugin_menu.child(
                    SidebarMenuItem::new(item_label)
                        .cursor_pointer()
                        .active(is_active)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.selected_plugin_idx = idx;
                            this.plugin_manage_mode = false;
                            this.rebuild_plugin_param_inputs(window, cx);
                            this.switch_page(Page::Plugins, window, cx);
                            cx.notify();
                        })),
                );
            }
            let expanded = has_filter || !self.collapsed_groups.contains("plugins");
            let show_divider = group_idx > 0;
            sidebar = sidebar.child(IconSidebarGroup::new(
                "plugins",
                IconName::Puzzle,
                self.t("Eklentiler", "Plugins"),
                plugin_count,
                expanded,
                show_divider,
                plugin_menu,
                on_group_toggle.clone(),
            ));
        }

        let is_tr = self.lang == Lang::Tr;
        let lang_tur_btn = Button::new("lang-tr-btn")
            .cursor_pointer()
            .small()
            .label("TUR")
            .on_click(cx.listener(|this, _, window, cx| {
                this.set_language(Lang::Tr, window, cx);
            }));
        let lang_eng_btn = Button::new("lang-en-btn")
            .cursor_pointer()
            .small()
            .label("ENG")
            .on_click(cx.listener(|this, _, window, cx| {
                this.set_language(Lang::En, window, cx);
            }));

        sidebar.footer(
            SidebarFooter::new().child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .w_full()
                    .px_2()
                    .py_1()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .w_full()
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(cx.theme().foreground)
                                    .child(self.t("Dil", "Language")),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .child(if is_tr {
                                        lang_tur_btn.primary().into_any_element()
                                    } else {
                                        lang_tur_btn.outline().into_any_element()
                                    })
                                    .child(if !is_tr {
                                        lang_eng_btn.primary().into_any_element()
                                    } else {
                                        lang_eng_btn.outline().into_any_element()
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .w_full()
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(cx.theme().foreground)
                                    .child(if dark_mode {
                                        self.t("Koyu Tema", "Dark Theme")
                                    } else {
                                        self.t("Açık Tema", "Light Theme")
                                    }),
                            )
                            .child(
                                Switch::new("theme-switch")
                                    .cursor_pointer()
                                    .checked(dark_mode)
                                    .on_change(cx.listener(|this, checked: &bool, window, cx| {
                                        this.toggle_theme(*checked, window, cx);
                                    })),
                            ),
                    ),
            ),
        )
    }

    fn render_cli_preview_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let preview = self.cli_preview(cx);
        let preview_copy = preview.clone();
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_2()
            .px_3()
            .py_2()
            .rounded_md()
            .border_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .flex_1()
                    .min_w(px(160.))
                    .overflow_hidden()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(format!("$ {}", preview)),
            )
            .child(
                Button::new("copy-cli-cmd")
                    .cursor_pointer()
                    .ghost()
                    .small()
                    .label(self.t("Komutu Kopyala", "Copy Command"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(preview_copy.clone()));
                        let msg = this.t("CLI komutu kopyalandı", "CLI command copied");
                        this.last_status = Some((false, msg.into()));
                        cx.notify();
                    })),
            )
    }

    fn render_command_palette(&self, viewport_h: f32, cx: &mut Context<Self>) -> impl IntoElement {
        let query = self.palette_query.read(cx).value().to_string();
        let results: Vec<Page> = Page::all_pages()
            .into_iter()
            .filter(|p| p.matches_filter(&query))
            .take(12)
            .collect();
        let top_pad = px((viewport_h * 0.1).clamp(24., 88.));
        let max_h = px((viewport_h - 104.).clamp(240., 520.));

        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .bg(hsla(0.0, 0.0, 0.0, 0.45))
            .flex()
            .items_start()
            .justify_center()
            .px_4()
            .pt(top_pad)
            .child(
                div()
                    .w_full()
                    .max_w(px(640.))
                    .max_h(max_h)
                    .p_4()
                    .rounded_lg()
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().background)
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                Label::new(self.t("Komut Paleti (Ctrl+K)", "Command Palette (Ctrl+K)"))
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD),
                            )
                            .child(
                                Button::new("close-palette")
                                    .cursor_pointer()
                                    .ghost()
                                    .small()
                                    .label(self.t("Kapat (Esc)", "Close (Esc)"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.palette_open = false;
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(Input::new(&self.palette_query))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .overflow_y_scrollbar()
                            .children(results.into_iter().map(|page| {
                                let label = format!(
                                    "{}  —  {}",
                                    page.title_for(self.lang),
                                    page.description_for(self.lang)
                                );
                                Button::new(SharedString::from(format!("pal-{}", page.id())))
                                    .cursor_pointer()
                                    .ghost()
                                    .small()
                                    .label(label)
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.palette_open = false;
                                        this.switch_page(page, window, cx);
                                    }))
                            })),
                    ),
            )
    }

    fn render_file_action_bar(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let path = self.last_output_path.clone()?;
        let display = path.display().to_string();
        let open_path = path.clone();
        let reveal_path = path;

        Some(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_2()
                .px_3()
                .py_2()
                .rounded_md()
                .border_1()
                .border_color(cx.theme().border)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_xs()
                        .text_color(cx.theme().foreground)
                        .child(format!("Dosya: {}", display)),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(
                            Button::new("open-output-file")
                                .outline()
                                .small()
                                .label("Dosyayı Aç")
                                .on_click(cx.listener(move |_, _, _, cx| {
                                    cx.open_with_system(&open_path);
                                })),
                        )
                        .child(
                            Button::new("reveal-output-file")
                                .outline()
                                .small()
                                .label("Klasörde Göster")
                                .on_click(cx.listener(move |_, _, _, cx| {
                                    cx.reveal_path(&reveal_path);
                                })),
                        ),
                )
                .into_any_element(),
        )
    }

    fn render_visual_preview(
        &self,
        is_split: bool,
        is_compact: bool,
        viewport_h: f32,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        match self.active_page {
            Page::Qr => {
                let preview = self.qr_preview.as_ref()?;
                let width = preview.width;
                let modules = preview.modules.clone();
                let qr_size = px(if is_compact { 176. } else { 220. });
                let saved_info = preview
                    .saved_path
                    .as_ref()
                    .map(|p| format!("SVG kaydedildi: {}", p.display()))
                    .unwrap_or_else(|| "Henüz dosyaya kaydedilmedi (SVG çıktı yolu boş)".to_string());

                Some(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_4()
                        .p_4()
                        .rounded_md()
                        .border_1()
                        .border_color(cx.theme().border)
                        .child(
                            div()
                                .p_2()
                                .rounded_md()
                                .bg(rgb(0xffffff))
                                .child(
                                    canvas(
                                        move |_, _, _| (),
                                        move |bounds, _, window, _| {
                                            if width == 0 {
                                                return;
                                            }
                                            let cell_w = bounds.size.width / width as f32;
                                            let cell_h = bounds.size.height / width as f32;
                                            let black = hsla(0.0, 0.0, 0.0, 1.0);
                                            for y in 0..width {
                                                for x in 0..width {
                                                    if modules[y * width + x] {
                                                        let rect = Bounds {
                                                            origin: point(
                                                                bounds.origin.x
                                                                    + cell_w * x as f32,
                                                                bounds.origin.y
                                                                    + cell_h * y as f32,
                                                            ),
                                                            size: size(
                                                                cell_w + px(0.4),
                                                                cell_h + px(0.4),
                                                            ),
                                                        };
                                                        window.paint_quad(fill(rect, black));
                                                    }
                                                }
                                            }
                                        },
                                    )
                                    .w(qr_size)
                                    .h(qr_size),
                                ),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(180.))
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    Label::new("QR Kod Önizlemesi")
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(format!("Boyut: {} × {} modül", width, width)),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().foreground)
                                        .child(saved_info),
                                ),
                        )
                        .into_any_element(),
                )
            }
            Page::Convert => {
                let (r, g, b) = self.color_preview?;
                let hex_color = ((r as u32) << 16) | ((g as u32) << 8) | (b as u32);
                Some(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_3()
                        .p_3()
                        .rounded_md()
                        .border_1()
                        .border_color(cx.theme().border)
                        .child(
                            div()
                                .w(px(56.))
                                .h(px(56.))
                                .rounded_md()
                                .border_1()
                                .border_color(cx.theme().border)
                                .bg(rgb(hex_color)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(160.))
                                .flex()
                                .flex_col()
                                .gap_0p5()
                                .child(
                                    Label::new("Renk Önizlemesi")
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(format!(
                                            "#{:02X}{:02X}{:02X}  •  rgb({}, {}, {})",
                                            r, g, b, r, g, b
                                        )),
                                ),
                        )
                        .into_any_element(),
                )
            }
            Page::Diff => {
                let text = self.output_state.read(cx).value().to_string();
                if text.trim().is_empty() {
                    return None;
                }
                let lines: Vec<String> = text.lines().take(200).map(ToOwned::to_owned).collect();
                let is_dark = self.dark_mode;
                let max_h = px(if is_split {
                    (viewport_h * 0.36).clamp(220., 460.)
                } else {
                    260.
                });
                Some(
                    div()
                        .flex()
                        .flex_col()
                        .w_full()
                        .max_h(max_h)
                        .overflow_y_scrollbar()
                        .rounded_md()
                        .border_1()
                        .border_color(cx.theme().border)
                        .p_2()
                        .gap_0p5()
                        .children(lines.into_iter().map(|line| {
                            let (bg, fg) = if line.starts_with("+ ") {
                                (
                                    if is_dark {
                                        hsla(0.36, 0.45, 0.16, 1.0)
                                    } else {
                                        hsla(0.36, 0.55, 0.90, 1.0)
                                    },
                                    if is_dark {
                                        hsla(0.36, 0.70, 0.78, 1.0)
                                    } else {
                                        hsla(0.36, 0.65, 0.25, 1.0)
                                    },
                                )
                            } else if line.starts_with("- ") {
                                (
                                    if is_dark {
                                        hsla(0.0, 0.45, 0.18, 1.0)
                                    } else {
                                        hsla(0.0, 0.65, 0.92, 1.0)
                                    },
                                    if is_dark {
                                        hsla(0.0, 0.75, 0.80, 1.0)
                                    } else {
                                        hsla(0.0, 0.65, 0.32, 1.0)
                                    },
                                )
                            } else {
                                (hsla(0.0, 0.0, 0.0, 0.0), cx.theme().foreground)
                            };
                            div()
                                .px_2()
                                .py_0p5()
                                .rounded_sm()
                                .bg(bg)
                                .text_xs()
                                .text_color(fg)
                                .child(line)
                        }))
                        .into_any_element(),
                )
            }
            _ => None,
        }
    }

    fn render_header(
        &self,
        page: Page,
        is_fav: bool,
        sidebar_collapsed: bool,
        is_split: bool,
        is_compact: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let layout_btn = Button::new("toggle-layout")
            .cursor_pointer()
            .outline()
            .small()
            .icon(if is_split {
                IconName::Rows2
            } else {
                IconName::Columns2
            })
            .when(!is_compact, |btn| {
                btn.label(if is_split {
                    self.t("Alt Alta", "Stacked")
                } else {
                    self.t("Yan Yana", "Side by Side")
                })
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.split_layout = Some(!is_split);
                cx.notify();
            }));

        div()
            .flex()
            .flex_wrap()
            .items_start()
            .justify_between()
            .gap_3()
            .w_full()
            .child(
                div()
                    .flex_1()
                    .min_w(px(220.))
                    .flex()
                    .items_start()
                    .gap_2p5()
                    .child(
                        SidebarToggleButton::new()
                            .collapsed(sidebar_collapsed)
                            .accessibility_label("Kenar çubuğunu aç/kapat")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.sidebar_collapsed = Some(!sidebar_collapsed);
                                cx.notify();
                            })),
                    )
                    .when(sidebar_collapsed, |el| {
                        el.child(div().pt(px(2.)).child(app_icon(28.)))
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_2xl()
                                    .font_weight(FontWeight::BOLD)
                                    .child(if page == Page::Plugins && !self.plugin_manage_mode {
                                        self.plugins_list
                                            .get(self.selected_plugin_idx)
                                            .map(|p| {
                                                p.manifest
                                                    .display_name(self.lang == Lang::En)
                                                    .to_string()
                                            })
                                            .unwrap_or_else(|| page.title_for(self.lang).to_string())
                                    } else if page == Page::Plugins {
                                        self.t("Eklenti Ekle & Yönet", "Add & Manage Plugins")
                                            .to_string()
                                    } else {
                                        page.title_for(self.lang).to_string()
                                    }),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(muted)
                                    .child(if page == Page::Plugins && !self.plugin_manage_mode {
                                        self.plugins_list
                                            .get(self.selected_plugin_idx)
                                            .map(|p| {
                                                p.manifest
                                                    .display_description(self.lang == Lang::En)
                                                    .to_string()
                                            })
                                            .unwrap_or_else(|| {
                                                page.description_for(self.lang).to_string()
                                            })
                                    } else {
                                        page.description_for(self.lang).to_string()
                                    }),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .when(sidebar_collapsed, |row| {
                        row.child(
                            Button::new("header-open-palette")
                                .cursor_pointer()
                                .ghost()
                                .small()
                                .label("Ctrl+K")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.palette_open = true;
                                    this.palette_query.update(cx, |s, cx| {
                                        s.set_value("", window, cx);
                                    });
                                    cx.notify();
                                })),
                        )
                    })
                    .child(layout_btn)
                    .child(
                        Button::new("toggle-favorite")
                            .cursor_pointer()
                            .outline()
                            .small()
                            .label(if is_fav {
                                if is_compact {
                                    "★"
                                } else {
                                    self.t("★ Favoride", "★ Favorited")
                                }
                            } else if is_compact {
                                "☆"
                            } else {
                                self.t("☆ Favorile", "☆ Favorite")
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.toggle_favorite(page, cx);
                            })),
                    ),
            )
    }

    fn render_output_panel(
        &self,
        is_split: bool,
        is_compact: bool,
        viewport_h: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let status_badge = self.last_status.as_ref().map(|(is_error, label)| {
            let color = if *is_error {
                cx.theme().danger
            } else {
                cx.theme().foreground
            };
            div()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .px_2()
                .py_0p5()
                .rounded_md()
                .border_1()
                .border_color(cx.theme().border)
                .text_color(color)
                .child(label.clone())
        });

        let output_text = self.output_state.read(cx).value().to_string();
        let is_output_empty = output_text.is_empty();
        let auto_mode = if self.active_page == Page::VectorChat
            && !is_output_empty
            && !output_text.trim_start().starts_with('{')
            && !output_text.trim_start().starts_with('[')
        {
            OutputViewMode::Markdown
        } else {
            OutputViewMode::Raw
        };
        let active_view = self.output_view.unwrap_or(auto_mode);
        let parsed_table = if !is_output_empty {
            parse_output_table(&output_text)
        } else {
            None
        };
        let has_table = parsed_table.is_some();

        let normal_tab_btn = Button::new("output-tab-normal")
            .cursor_pointer()
            .small()
            .label(self.t("Normal", "Output"))
            .on_click(cx.listener(|this, _, _, cx| {
                this.show_history = false;
                cx.notify();
            }));
        let history_tab_btn = Button::new("output-tab-history")
            .cursor_pointer()
            .small()
            .label(format!(
                "{} ({})",
                self.t("Geçmiş", "History"),
                self.history.len()
            ))
            .on_click(cx.listener(|this, _, _, cx| {
                this.show_history = true;
                cx.notify();
            }));

        let content_area = if self.show_history {
            let hist_q = self.history_filter.read(cx).value().trim().to_lowercase();
            let filtered_history: Vec<(usize, &HistoryEntry)> = self
                .history
                .iter()
                .enumerate()
                .filter(|(_, entry)| {
                    if hist_q.is_empty() {
                        true
                    } else {
                        entry
                            .page
                            .sidebar_label_for(self.lang)
                            .to_lowercase()
                            .contains(&hist_q)
                            || entry.status.to_lowercase().contains(&hist_q)
                            || entry.output.to_lowercase().contains(&hist_q)
                    }
                })
                .collect();

            let hist_toolbar = div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .min_w(px(140.))
                        .max_w(px(280.))
                        .child(Input::new(&self.history_filter).small()),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(
                            Button::new("history-export-json")
                                .cursor_pointer()
                                .outline()
                                .small()
                                .label(self.t("JSON Dışa Aktar", "Export JSON"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.export_history_json(cx);
                                })),
                        )
                        .child(
                            Button::new("history-clear-all")
                                .cursor_pointer()
                                .ghost()
                                .small()
                                .label(self.t("Tümünü Sil", "Clear All"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.clear_all_history(cx);
                                })),
                        ),
                );

            let list_body = if filtered_history.is_empty() {
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .p_3()
                    .child(if self.history.is_empty() {
                        self.t("Henüz geçmiş kaydı yok.", "No history entries yet.")
                    } else {
                        self.t("Aramanızla eşleşen kayıt yok.", "No matching history entries.")
                    })
                    .into_any_element()
            } else {
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .children(filtered_history.into_iter().map(|(idx, entry)| {
                        let page = entry.page;
                        let output = entry.output.clone();
                        let status = entry.status.clone();
                        let is_err = entry.is_error;
                        let label = format!(
                            "[{}] {} — {}",
                            entry.time,
                            entry.page.sidebar_label_for(self.lang),
                            entry.status
                        );
                        let row_color = if is_err {
                            cx.theme().danger
                        } else {
                            cx.theme().foreground
                        };
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .w_full()
                            .child(
                                Button::new(SharedString::from(format!("hist-{}", idx)))
                                    .cursor_pointer()
                                    .ghost()
                                    .small()
                                    .flex_1()
                                    .min_w_0()
                                    .justify_start()
                                    .child(
                                        div()
                                            .w_full()
                                            .text_left()
                                            .text_xs()
                                            .truncate()
                                            .text_color(row_color)
                                            .child(label),
                                    )
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.page_outputs.insert(
                                            page,
                                            PageOutput {
                                                text: output.clone(),
                                                status: Some((is_err, status.clone().into())),
                                                output_path: None,
                                            },
                                        );
                                        this.active_page = page;
                                        this.show_history = false;
                                        this.last_status = Some((is_err, status.clone().into()));
                                        this.last_output_path = None;
                                        this.output_state.update(cx, |state, cx| {
                                            state.set_value(output.clone(), window, cx);
                                        });
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new(SharedString::from(format!("hist-del-{}", idx)))
                                    .cursor_pointer()
                                    .ghost()
                                    .small()
                                    .label("×")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.delete_history_entry(idx, cx);
                                    })),
                            )
                    }))
                    .into_any_element()
            };

            let panel = div()
                .w_full()
                .flex()
                .flex_col()
                .gap_2()
                .p_2()
                .overflow_y_scrollbar()
                .rounded_md()
                .border_1()
                .border_color(cx.theme().border)
                .child(hist_toolbar)
                .child(list_body);
            if is_split {
                panel.flex_1().min_h(px(180.)).into_any_element()
            } else {
                panel
                    .h(px(self.active_page.output_height_px()))
                    .into_any_element()
            }
        } else if is_output_empty {
            div()
                .w_full()
                .when(is_split, |el| el.flex_1().min_h(px(180.)))
                .px_3()
                .py_4()
                .rounded_md()
                .border_1()
                .border_color(cx.theme().border)
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(self.active_page.output_placeholder_for(self.lang))
                .into_any_element()
        } else if active_view == OutputViewMode::Table {
            if let Some(table) = parsed_table.as_ref() {
                let tbl_q = self.table_filter.read(cx).value().to_string();
                let view_handle = cx.entity().clone();
                let tbl_el = render_parsed_table(
                    table,
                    &tbl_q,
                    self.table_sort,
                    move |col, _, cx| {
                        view_handle.update(cx, |this, cx| {
                            this.table_sort = match this.table_sort {
                                Some((c, asc)) if c == col => Some((col, !asc)),
                                _ => Some((col, true)),
                            };
                            cx.notify();
                        });
                    },
                    self.t("Filtreyle eşleşen satır yok.", "No rows match the filter."),
                    self.t("satır", "rows"),
                    cx,
                );
                let wrapper = div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .max_w(px(260.))
                            .child(Input::new(&self.table_filter).small()),
                    )
                    .child(div().flex_1().min_h_0().child(tbl_el));
                if is_split {
                    wrapper.flex_1().min_h(px(180.)).into_any_element()
                } else {
                    wrapper
                        .h(px(self.active_page.output_height_px()))
                        .into_any_element()
                }
            } else {
                Textarea::new(&self.output_state)
                    .readonly(true)
                    .h(px(self.active_page.output_height_px()))
                    .into_any_element()
            }
        } else if active_view == OutputViewMode::Markdown {
            let md_view = div()
                .w_full()
                .overflow_hidden()
                .p_3()
                .rounded_md()
                .border_1()
                .border_color(cx.theme().border)
                .bg(cx.theme().background)
                .child(
                    TextView::markdown(
                        "output-markdown-view",
                        normalize_markdown_display(&output_text),
                    )
                    .selectable(true)
                    .scrollable(true)
                    .h(relative(1.0)),
                );
            if is_split {
                md_view.flex_1().min_h(px(180.)).into_any_element()
            } else {
                md_view
                    .h(px(self.active_page.output_height_px()))
                    .into_any_element()
            }
        } else if is_split {
            div()
                .flex_1()
                .min_h(px(180.))
                .w_full()
                .child(Textarea::new(&self.output_state).readonly(true).h(relative(1.0)))
                .into_any_element()
        } else {
            Textarea::new(&self.output_state)
                .readonly(true)
                .h(px(self.active_page.output_height_px()))
                .into_any_element()
        };

        div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .when(is_split, |el| el.h_full().min_h_0())
            .child(self.render_cli_preview_bar(cx))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(
                                Label::new(self.active_page.output_title_for(self.lang))
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(cx.theme().foreground),
                            )
                            .children(status_badge),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_1()
                            .child(if !self.show_history {
                                normal_tab_btn.primary().into_any_element()
                            } else {
                                normal_tab_btn.outline().into_any_element()
                            })
                            .child(if self.show_history {
                                history_tab_btn.primary().into_any_element()
                            } else {
                                history_tab_btn.outline().into_any_element()
                            }),
                    ),
            )
            .when(!self.show_history, |el| {
                el.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_end()
                        .gap_1()
                        .child(
                            Button::new("toggle-output-md")
                                .cursor_pointer()
                                .ghost()
                                .small()
                                .label(if active_view == OutputViewMode::Markdown {
                                    self.t("Ham Metin", "Raw Text")
                                } else {
                                    self.t("Markdown", "Markdown")
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.output_view = Some(
                                        if active_view == OutputViewMode::Markdown {
                                            OutputViewMode::Raw
                                        } else {
                                            OutputViewMode::Markdown
                                        },
                                    );
                                    cx.notify();
                                })),
                        )
                        .when(has_table, |tb| {
                            tb.child(
                                Button::new("toggle-output-table")
                                    .cursor_pointer()
                                    .ghost()
                                    .small()
                                    .label(if active_view == OutputViewMode::Table {
                                        self.t("Ham Metin", "Raw Text")
                                    } else {
                                        self.t("Tablo", "Table")
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.output_view = Some(
                                            if active_view == OutputViewMode::Table {
                                                OutputViewMode::Raw
                                            } else {
                                                OutputViewMode::Table
                                            },
                                        );
                                        cx.notify();
                                    })),
                            )
                        })
                        .child(
                            Button::new("copy-output")
                                .cursor_pointer()
                                .ghost()
                                .small()
                                .label(self.t("Kopyala", "Copy"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.copy_output(cx);
                                })),
                        )
                        .child(
                            Button::new("clear-output")
                                .cursor_pointer()
                                .ghost()
                                .small()
                                .label(self.t("Temizle", "Clear"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.clear_output(window, cx);
                                })),
                        ),
                )
                .children(self.render_visual_preview(is_split, is_compact, viewport_h, cx))
                .children(self.render_file_action_bar(cx))
            })
            .child(content_area)
            .when(!self.show_history, |el| {
                el.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(160.))
                                .max_w(px(360.))
                                .child(Input::new(&self.save_path).small()),
                        )
                        .child(
                            Button::new("save-output")
                                .cursor_pointer()
                                .outline()
                                .small()
                                .label(self.t("Logu Dosyaya Kaydet", "Save Log to File"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.save_output(window, cx);
                                })),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(format!(
                                    "{}: {}",
                                    self.t("Öneri", "Hint"),
                                    self.active_page.save_filename_hint()
                                )),
                        ),
                )
            })
    }
}

impl Render for MedCliApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        let viewport_w = viewport.width.as_f32();
        let viewport_h = viewport.height.as_f32();
        let sidebar_collapsed = self
            .sidebar_collapsed
            .unwrap_or(viewport_w < SIDEBAR_AUTO_COLLAPSE_PX);
        let content_w = (viewport_w - if sidebar_collapsed { 0. } else { SIDEBAR_WIDTH_PX }).max(0.);
        let is_compact = viewport_w < COMPACT_BREAKPOINT_PX;
        let is_split = self
            .split_layout
            .unwrap_or(content_w >= SPLIT_BREAKPOINT_PX);
        let pad = if is_compact {
            px(16.)
        } else if content_w >= WIDE_PADDING_BREAKPOINT_PX {
            px(28.)
        } else {
            px(24.)
        };

        let page = self.active_page;
        let is_fav = self.favorites.contains(&page);
        let bg = cx.theme().background;
        let fg = cx.theme().foreground;

        let form_content = match page {
            Page::Request => self.render_request_form(cx).into_any_element(),
            Page::Ping => self.render_ping_form(cx).into_any_element(),
            Page::Port => self.render_port_form(cx).into_any_element(),
            Page::Download => self.render_download_form(cx).into_any_element(),
            Page::Dns => self.render_dns_form(cx).into_any_element(),
            Page::Tls => self.render_tls_form(cx).into_any_element(),
            Page::Headers => self.render_headers_form(cx).into_any_element(),
            Page::Ip => self.render_ip_form(cx).into_any_element(),
            Page::Subnet => self.render_subnet_form(cx).into_any_element(),
            Page::Whois => self.render_whois_form(cx).into_any_element(),
            Page::Serve => self.render_serve_form(cx).into_any_element(),
            Page::Bench => self.render_bench_form(cx).into_any_element(),
            Page::Lookup => self.render_lookup_form(cx).into_any_element(),
            Page::Mac => self.render_mac_form(cx).into_any_element(),
            Page::Probe => self.render_probe_form(cx).into_any_element(),
            Page::Ws => self.render_ws_form(cx).into_any_element(),
            Page::Crypto => self.render_crypto_form(cx).into_any_element(),
            Page::PortProc => self.render_port_proc_form(cx),
            Page::Copy => self.render_copy_form(cx).into_any_element(),
            Page::Hash => self.render_hash_form(cx).into_any_element(),
            Page::Search => self.render_search_form(cx).into_any_element(),
            Page::Du => self.render_du_form(cx).into_any_element(),
            Page::Archive => self.render_archive_form(cx).into_any_element(),
            Page::Dedup => self.render_dedup_form(cx).into_any_element(),
            Page::Rename => self.render_rename_form(cx).into_any_element(),
            Page::Watch => self.render_watch_form(cx).into_any_element(),
            Page::Sysinfo => self.render_sysinfo_form(cx).into_any_element(),
            Page::Env => self.render_env_form(cx).into_any_element(),
            Page::Eol => self.render_eol_form(cx).into_any_element(),
            Page::Loc => self.render_loc_form(cx).into_any_element(),
            Page::Split => self.render_split_form(cx).into_any_element(),
            Page::Ps => self.render_ps_form(cx).into_any_element(),
            Page::Clean => self.render_clean_form(cx).into_any_element(),
            Page::Clip => self.render_clip_form(cx).into_any_element(),
            Page::Secrets => self.render_secrets_form(cx),
            Page::Tail => self.render_tail_form(cx),
            Page::Json => self.render_json_form(cx).into_any_element(),
            Page::Encode => self.render_encode_form(cx).into_any_element(),
            Page::Jwt => self.render_jwt_form(cx).into_any_element(),
            Page::JwtSign => self.render_jwt_sign_form(cx).into_any_element(),
            Page::Gen => self.render_gen_form(cx).into_any_element(),
            Page::Time => self.render_time_form(cx).into_any_element(),
            Page::Regex => self.render_regex_form(cx).into_any_element(),
            Page::Diff => self.render_diff_form(cx).into_any_element(),
            Page::Convert => self.render_convert_form(cx).into_any_element(),
            Page::Cron => self.render_cron_form(cx).into_any_element(),
            Page::Format => self.render_format_form(cx).into_any_element(),
            Page::Qr => self.render_qr_form(cx).into_any_element(),
            Page::Mock => self.render_mock_form(cx).into_any_element(),
            Page::Jq => self.render_jq_form(cx).into_any_element(),
            Page::Sql => self.render_sql_form(cx).into_any_element(),
            Page::Curl => self.render_curl_form(cx).into_any_element(),
            Page::Escape => self.render_escape_form(cx).into_any_element(),
            Page::Text => self.render_text_form(cx).into_any_element(),
            Page::Md => self.render_md_form(cx).into_any_element(),
            Page::Chmod => self.render_chmod_form(cx).into_any_element(),
            Page::Semver => self.render_semver_form(cx).into_any_element(),
            Page::Hexdump => self.render_hexdump_form(cx).into_any_element(),
            Page::Url => self.render_url_form(cx).into_any_element(),
            Page::Cert => self.render_cert_form(cx).into_any_element(),
            Page::Unit => self.render_unit_form(cx).into_any_element(),
            Page::Gitignore => self.render_gitignore_form(cx).into_any_element(),
            Page::VectorChat => self.render_vector_chat_page(cx),
            Page::VectorIngest => self.render_vector_ingest_page(cx),
            Page::VectorManage => self.render_vector_manage_page(cx),
            Page::Plugins => self.render_plugins_form(cx),
        };

        let palette_overlay = if self.palette_open {
            Some(self.render_command_palette(viewport_h, cx))
        } else {
            None
        };

        let header = self.render_header(page, is_fav, sidebar_collapsed, is_split, is_compact, cx);

        let main_pane = if is_split {
            let form_initial_w = (content_w * 0.45).clamp(360., 760.);
            let output_initial_w = (content_w - form_initial_w).max(360.);
            let form_panel = resizable_panel()
                .size(px(form_initial_w))
                .size_range(px(340.)..px(960.))
                .child(
                    div()
                        .size_full()
                        .min_w_0()
                        .overflow_y_scrollbar()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_4()
                                .w_full()
                                .p(pad)
                                .child(form_content),
                        ),
                );
            let output_panel = resizable_panel()
                .size(px(output_initial_w))
                .size_range(px(360.)..px(2400.))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .size_full()
                        .min_w_0()
                        .min_h_0()
                        .p(pad)
                        .child(self.render_output_panel(true, is_compact, viewport_h, cx)),
                );

            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .h_full()
                .min_h_0()
                .overflow_hidden()
                .child(
                    div()
                        .flex_none()
                        .px(pad)
                        .pt(px(20.))
                        .pb(px(16.))
                        .child(header),
                )
                .child(Separator::horizontal())
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .child(
                            h_resizable("main-split")
                                .child(form_panel)
                                .child(output_panel),
                        ),
                )
                .into_any_element()
        } else {
            let output_section = self.render_output_panel(false, is_compact, viewport_h, cx);
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .overflow_y_scrollbar()
                .child(
                    div()
                        .w_full()
                        .flex()
                        .justify_center()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_5()
                                .p(pad)
                                .w_full()
                                .when(content_w >= SPLIT_BREAKPOINT_PX, |el| {
                                    el.max_w(px(1160.))
                                })
                                .child(header)
                                .child(Separator::horizontal())
                                .child(form_content)
                                .child(Separator::horizontal())
                                .child(output_section),
                        ),
                )
                .into_any_element()
        };

        div()
            .relative()
            .flex()
            .size_full()
            .bg(bg)
            .text_color(fg)
            .on_action(cx.listener(|this, _: &OpenPalette, window, cx| {
                this.palette_open = !this.palette_open;
                if this.palette_open {
                    this.palette_query.update(cx, |s, cx| {
                        s.set_value("", window, cx);
                    });
                }
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &ClosePalette, _, cx| {
                if this.palette_open {
                    this.palette_open = false;
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &ClearOutput, window, cx| {
                this.clear_output(window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleHistory, _, cx| {
                this.show_history = !this.show_history;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &CopyOutput, _, cx| {
                this.copy_output(cx);
            }))
            .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                this.handle_external_drop(paths.paths(), window, cx);
            }))
            .child(self.render_sidebar(sidebar_collapsed, cx))
            .child(main_pane)
            .children(palette_overlay)
    }
}

fn main() {
    gpui_kit::application()
        .with_assets(AppAssets)
        .run(|cx| {
            gpui_kit::init(cx);
            theme::install_vscode_dark_theme(cx);
            cx.bind_keys([
                KeyBinding::new("ctrl-k", OpenPalette, None),
                KeyBinding::new("escape", ClosePalette, None),
                KeyBinding::new("ctrl-l", ClearOutput, None),
                KeyBinding::new("ctrl-h", ToggleHistory, None),
                KeyBinding::new("ctrl-shift-c", CopyOutput, None),
            ]);

            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(1240.), px(860.)),
                    cx,
                ))),
                window_min_size: Some(size(px(480.), px(520.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("med-cli-rs — 65 Araçlı Masaüstü Kutusu".into()),
                    ..Default::default()
                }),
                ..Default::default()
            };

            gpui_kit::open_window(options, cx, |window, cx| {
                cx.new(|cx| MedCliApp::new(window, cx))
            })
            .detach_and_log_err(cx);
        });
}
