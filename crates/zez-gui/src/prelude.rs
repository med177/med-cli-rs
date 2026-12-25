//! Arayüz modüllerinin ortak içe aktarımları.
#![allow(unused_imports)]

pub(crate) use std::borrow::Cow;
pub(crate) use std::collections::{HashMap, HashSet};
pub(crate) use std::fs;
pub(crate) use std::path::PathBuf;
pub(crate) use std::sync::Arc;

pub(crate) use crate::i18n::Lang;
pub(crate) use crate::page::Page;
pub(crate) use crate::table_view::{parse_output_table, render_parsed_table};
pub(crate) use gpui_kit::{
    assets::IconName,
    component::{
        button::{Button, ButtonVariants as _},
        input::{Editor, EditorState, Input, InputEvent, InputState, Textarea, TextareaState},
        label::Label,
        resizable::{h_resizable, resizable_panel, v_resizable, ResizableState},
        scroll::ScrollableElement as _,
        separator::Separator,
        sidebar::{
            Sidebar, SidebarCollapsible, SidebarFooter, SidebarHeader, SidebarItem, SidebarMenu,
            SidebarMenuItem, SidebarToggleButton,
        },
        switch::Switch,
        text::TextView,
        ActiveTheme as _, Collapsible as _, Disableable as _, Icon, Placement, Sizable as _, Theme,
        ThemeMode,
    },
    prelude::FluentBuilder as _,
    *,
};
pub(crate) use tokio::sync::watch;
pub(crate) use zez::{
    format_vector_pretty, load_gui_config, normalize_markdown_display, resolve_absolute_path,
    run_time_now, save_gui_config, ArchiveAction, DataFormat, DnsRecordType, EncodeKind,
    EscapeKind, GuiConfig, HashAlgorithm, HttpMethod, MockKind, QrPreview, RagSourceHit,
    SavedEditorWorkspace, SavedHistoryEntry, SavedVectorSettings, SavedWindowBounds, SourceSummary,
    VectorDistance, DEFAULT_CHAT_MODEL, DEFAULT_CHAT_URL, DEFAULT_EMBEDDING_MODEL,
    DEFAULT_EMBEDDING_URL, DEFAULT_INGEST_EXTENSIONS, DEFAULT_QDRANT_URL,
};

pub(crate) use crate::app::{HistoryEntry, MedCliApp, PageOutput, RagChatTurn};
pub(crate) use crate::theme;
pub(crate) use crate::ui_sidebar::IconSidebarGroup;
pub(crate) use crate::{
    app_icon, BuildLaunchConfig, ClearOutput, CloseEditorTab, ClosePalette, CopyOutput,
    FormatEditorFile, GlobalSearchEditor, GoToEditorLine, GotoDefinition, NextEditorTab,
    OpenPalette, OutputViewMode, PrevEditorTab, QuickOpenEditor, RunLaunchConfig,
    SaveAllEditorFiles, SaveEditorFile, ShowGitDiff, ToggleEditorTerminal, ToggleHistory,
    ToolB64Decode, ToolB64Encode, ToolJsonPretty, ToolJwtDecode, ToolSha256, ZoomInEditor,
    ZoomOutEditor, ZoomResetEditor, COMPACT_BREAKPOINT_PX, SIDEBAR_AUTO_COLLAPSE_PX,
    SIDEBAR_WIDTH_PX, SPLIT_BREAKPOINT_PX, WIDE_PADDING_BREAKPOINT_PX,
};
