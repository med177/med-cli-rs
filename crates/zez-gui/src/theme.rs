use gpui_kit::{
    component::{ActiveTheme as _, Theme, ThemeRegistry},
    App, Window,
};

const VSCODE_DARK_THEME_NAME: &str = "VS Code Dark+";

/// VS Code Dark Modern / Dark+ paletine dayalı özel koyu tema tanımı.
/// Varsayılan `neutral-950` (#0a0a0a) yerine `#1f1f1f` / `#252526` tonlarını kullanır.
const VSCODE_DARK_THEME_JSON: &str = r##"{
  "name": "med-cli-rs VS Code Dark+",
  "themes": [
    {
      "is_default": false,
      "name": "VS Code Dark+",
      "mode": "dark",
      "colors": {
        "accent.background": "#2a2d2e",
        "accent.foreground": "#d4d4d4",
        "accordion.background": "#1f1f1f",
        "background": "#1f1f1f",
        "border": "#3c3c3c",
        "group_box.background": "#252526",
        "group_box.foreground": "#cccccc",
        "caret": "#aeafad",
        "chart.1": "#75beff",
        "chart.2": "#3794ff",
        "chart.3": "#0e639c",
        "chart.4": "#1177bb",
        "chart.5": "#094771",
        "chart.bullish": "#4ec9b0",
        "chart.bearish": "#f14c4c",
        "chart.grid": "#3c3c3c99",
        "danger.background": "#f14c4c",
        "danger.foreground": "#ffffff",
        "description_list.label.background": "#252526",
        "description_list.label.foreground": "#cccccc",
        "drag.border": "#0078d4",
        "drop_target.background": "#0078d426",
        "foreground": "#cccccc",
        "info.background": "#3794ff",
        "info.foreground": "#1f1f1f",
        "input.border": "#3c3c3c",
        "link": "#3794ff",
        "link.active": "#2b88d8",
        "link.hover": "#4daafc",
        "list.background": "#1f1f1f",
        "list.active.background": "#04395e",
        "list.active.border": "#0078d4",
        "list.even.background": "#25252666",
        "list.head.background": "#252526",
        "list.hover.background": "#2a2d2e",
        "list.highlight.foreground": "#18a3ff",
        "muted.background": "#2d2d30",
        "muted.foreground": "#9d9d9d",
        "popover.background": "#252526",
        "popover.foreground": "#cccccc",
        "primary.background": "#0e639c",
        "primary.active.background": "#094771",
        "primary.foreground": "#e8e8e8",
        "primary.hover.background": "#1177bb",
        "progress.bar.background": "#0078d4",
        "ring": "#0078d4",
        "scrollbar.background": "#1f1f1f00",
        "scrollbar.thumb.background": "#79797966",
        "scrollbar.thumb.hover.background": "#646464b3",
        "secondary.background": "#313131",
        "secondary.active.background": "#2a2d2e",
        "secondary.foreground": "#cccccc",
        "secondary.hover.background": "#3c3c3c",
        "selection.background": "#264f78",
        "sidebar.background": "#252526",
        "sidebar.accent.background": "#37373d",
        "sidebar.accent.foreground": "#e0e0e0",
        "sidebar.border": "#2b2b2b",
        "sidebar.foreground": "#cccccc",
        "sidebar.primary.background": "#0e639c",
        "sidebar.primary.foreground": "#e8e8e8",
        "skeleton.background": "#2d2d30",
        "slider.background": "#0078d4",
        "slider.thumb.background": "#cccccc",
        "success.background": "#89d185",
        "success.foreground": "#1f1f1f",
        "switch.background": "#3c3c3c",
        "switch.thumb.background": "#d4d4d4",
        "tab.background": "#00000000",
        "tab.active.background": "#1f1f1f",
        "tab.active.foreground": "#e0e0e0",
        "tab_bar.background": "#252526",
        "tab_bar.segmented.background": "#252526",
        "tab.foreground": "#969696",
        "table.background": "#1f1f1f",
        "table.active.background": "#04395e",
        "table.active.border": "#0078d4",
        "table.even.background": "#25252666",
        "table.head.background": "#252526",
        "table.head.foreground": "#9d9d9d",
        "table.hover.background": "#2a2d2e",
        "table.row.border": "#333333b3",
        "title_bar.background": "#252526",
        "title_bar.border": "#2b2b2b",
        "status_bar.background": "#252526",
        "status_bar.border": "#2b2b2b",
        "warning.background": "#cca700",
        "warning.foreground": "#1f1f1f",
        "overlay": "#0000004d",
        "window.border": "#2b2b2b",
        "base.red": "#f14c4c",
        "base.red.light": "#f48771",
        "base.green": "#4ec9b0",
        "base.green.light": "#89d185",
        "base.blue": "#3794ff",
        "base.blue.light": "#75beff",
        "base.yellow": "#cca700",
        "base.yellow.light": "#dcdcaa",
        "base.magenta": "#c586c0",
        "base.magenta.light": "#d6a6d2",
        "base.cyan": "#4ec9b0",
        "base.cyan.light": "#9cdcfe"
      },
      "highlight": {
        "editor.foreground": "#cccccc",
        "editor.background": "#252526",
        "editor.active_line.background": "#2a2d2e",
        "editor.line_number": "#858585",
        "editor.active_line_number": "#c6c6c6",
        "editor.invisible": "#404040",
        "conflict": "#f14c4c",
        "created": "#89d185",
        "created.background": "#1d3b27",
        "deleted": "#f48771",
        "deleted.background": "#4a1e1e",
        "error.background": "#4a1e1e",
        "error.border": "#f14c4c",
        "hidden": "#858585",
        "hint": "#c586c0",
        "hint.background": "#36253b",
        "hint.border": "#c586c0",
        "info.background": "#063b66",
        "info.border": "#3794ff",
        "modified": "#cca700",
        "modified.background": "#3d351a",
        "predictive": "#6a6a6a",
        "success.background": "#1d3b27",
        "warning.background": "#3d351a",
        "warning.border": "#cca700",
        "syntax": {
          "attribute": {
            "color": "#9cdcfe"
          },
          "boolean": {
            "color": "#569cd6"
          },
          "comment": {
            "color": "#6a9955"
          },
          "comment.doc": {
            "color": "#6a9955"
          },
          "constant": {
            "color": "#4fc1ff"
          },
          "constructor": {
            "color": "#4ec9b0"
          },
          "embedded": {
            "color": "#d4d4d4"
          },
          "emphasis": {
            "font_style": "italic"
          },
          "emphasis.strong": {
            "font_weight": 700
          },
          "function": {
            "color": "#dcdcaa"
          },
          "keyword": {
            "color": "#569cd6"
          },
          "link_text": {
            "color": "#3794ff",
            "font_style": "normal"
          },
          "link_uri": {
            "color": "#9cdcfe",
            "font_style": "italic"
          },
          "number": {
            "color": "#b5cea8"
          },
          "string": {
            "color": "#ce9178"
          },
          "string.escape": {
            "color": "#d7ba7d"
          },
          "string.regex": {
            "color": "#d16969"
          },
          "string.special": {
            "color": "#ce9178"
          },
          "string.special.symbol": {
            "color": "#ce9178"
          },
          "tag": {
            "color": "#569cd6"
          },
          "text.literal": {
            "color": "#ce9178"
          },
          "text.code.span": {
            "color": "#ce9178"
          },
          "title": {
            "color": "#569cd6",
            "font_weight": 600
          },
          "type": {
            "color": "#4ec9b0"
          },
          "property": {
            "color": "#9cdcfe"
          },
          "variable": {
            "color": "#9cdcfe"
          },
          "variable.special": {
            "color": "#4fc1ff"
          }
        }
      }
    }
  ]
}"##;

/// Özel VS Code koyu temasını kaydedip varsayılan koyu tema olarak atar.
pub(crate) fn install_vscode_dark_theme(cx: &mut App) {
    if let Err(err) = ThemeRegistry::global_mut(cx).load_themes_from_str(VSCODE_DARK_THEME_JSON) {
        eprintln!("VS Code koyu teması yüklenemedi: {err}");
        return;
    }

    let dark_theme = ThemeRegistry::global(cx)
        .themes()
        .get(VSCODE_DARK_THEME_NAME)
        .cloned();

    if let Some(dark_theme) = dark_theme {
        Theme::update(cx, |theme| {
            theme.dark_theme = dark_theme;
        });
    }
}

/// Uygulama açılışında işletim sisteminin açık/koyu tema modunu uygular
/// ve aktif modun koyu olup olmadığını döndürür.
pub(crate) fn sync_initial_theme(window: &mut Window, cx: &mut App) -> bool {
    Theme::sync_system_appearance(Some(window), cx);
    cx.theme().is_dark()
}
