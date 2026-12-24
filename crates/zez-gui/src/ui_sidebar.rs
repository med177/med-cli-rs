//! Kenar çubuğu (sidebar) bileşenleri.

use crate::prelude::*;

pub(crate) type GroupToggleFn = std::rc::Rc<dyn Fn(&'static str, &mut Window, &mut App) + 'static>;

#[derive(Clone)]
pub(crate) struct IconSidebarGroup {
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
    pub(crate) fn new(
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

impl MedCliApp {
    pub(crate) fn sidebar_item(&self, page: Page, cx: &mut Context<Self>) -> SidebarMenuItem {
        SidebarMenuItem::new(page.sidebar_label_for(self.lang))
            .cursor_pointer()
            .active(self.active_page == page)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.switch_page(page, window, cx);
            }))
    }

    pub(crate) fn render_sidebar(
        &self,
        collapsed: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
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
                                                        .child("zez"),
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
        let mut add_group = |sidebar: Sidebar<IconSidebarGroup>,
                             key: &'static str,
                             icon: IconName,
                             label: &'static str,
                             pages: Vec<Page>,
                             cx: &mut Context<Self>|
         -> Sidebar<IconSidebarGroup> {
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
        let filtered_plugins: Vec<(usize, &zez::LoadedPlugin)> = self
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
                    SidebarMenuItem::new(
                        self.t("+ Eklenti Ekle & Yönet", "+ Add & Manage Plugins"),
                    )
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
                            .child(div().text_sm().text_color(cx.theme().foreground).child(
                                if dark_mode {
                                    self.t("Koyu Tema", "Dark Theme")
                                } else {
                                    self.t("Açık Tema", "Light Theme")
                                },
                            ))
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
}
