use std::cmp::Ordering;
use std::sync::Arc;

use gpui_kit::{
    component::{scroll::ScrollableElement as _, ActiveTheme as _},
    prelude::FluentBuilder as _,
    *,
};

/// Yapısal CLI veya Markdown çıktısından çıkarılan basit tablo verisi.
#[derive(Clone, Debug)]
pub(crate) struct ParsedTable {
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

/// Filtrelenmiş ve sıralanmış satır indekslerini revizyon + filtre + sıralama anahtarıyla önbellekler.
#[derive(Default)]
pub(crate) struct TableViewCache {
    pub(crate) revision: u64,
    pub(crate) initialized: bool,
    pub(crate) filter: String,
    pub(crate) sort: Option<(usize, bool)>,
    pub(crate) indices: Arc<Vec<usize>>,
}

/// Çıktı metnini tablo olarak ayrıştırmayı dener:
/// 1. Markdown `| a | b |` tabloları
/// 2. Sekme (`\t`) ile ayrılmış satırlar
/// 3. En az 2 boşlukla hizalanmış kolonlu CLI çıktıları (`ps`, `du`, `loc`, `sources` vb.)
pub(crate) fn parse_output_table(text: &str) -> Option<ParsedTable> {
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim_end)
        .filter(|l| !l.trim().is_empty())
        .collect();
    if lines.len() < 2 {
        return None;
    }

    if let Some(tbl) = try_parse_pipe_table(&lines) {
        return Some(tbl);
    }
    if let Some(tbl) = try_parse_tsv_table(&lines) {
        return Some(tbl);
    }
    try_parse_whitespace_table(&lines)
}

fn try_parse_pipe_table(lines: &[&str]) -> Option<ParsedTable> {
    let pipe_lines: Vec<&str> = lines.iter().copied().filter(|l| l.contains('|')).collect();
    if pipe_lines.len() < 2 {
        return None;
    }

    let split_row = |line: &str| -> Vec<String> {
        line.trim()
            .trim_matches('|')
            .split('|')
            .map(|c| c.trim().to_string())
            .collect()
    };

    let is_sep = |line: &str| -> bool {
        let cells = split_row(line);
        !cells.is_empty()
            && cells
                .iter()
                .all(|c| !c.is_empty() && c.chars().all(|ch| ch == '-' || ch == ':' || ch == ' '))
    };

    let headers = split_row(pipe_lines[0]);
    if headers.len() < 2 {
        return None;
    }
    let col_count = headers.len();

    let mut rows = Vec::new();
    for line in &pipe_lines[1..] {
        if is_sep(line) {
            continue;
        }
        let mut cells = split_row(line);
        if cells.len() == col_count {
            rows.push(cells);
        } else if cells.len() > 1 {
            cells.resize(col_count, String::new());
            rows.push(cells);
        }
    }
    if rows.is_empty() {
        return None;
    }
    Some(ParsedTable { headers, rows })
}

fn try_parse_tsv_table(lines: &[&str]) -> Option<ParsedTable> {
    let tsv_lines: Vec<&str> = lines.iter().copied().filter(|l| l.contains('\t')).collect();
    if tsv_lines.len() < 2 {
        return None;
    }
    let headers: Vec<String> = tsv_lines[0]
        .split('\t')
        .map(|c| c.trim().to_string())
        .collect();
    if headers.len() < 2 {
        return None;
    }
    let col_count = headers.len();
    let mut rows = Vec::new();
    for line in &tsv_lines[1..] {
        let mut cells: Vec<String> = line.split('\t').map(|c| c.trim().to_string()).collect();
        if cells.len() >= 2 {
            cells.resize(col_count, String::new());
            rows.push(cells);
        }
    }
    if rows.is_empty() {
        return None;
    }
    Some(ParsedTable { headers, rows })
}

fn split_multi_space(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut spaces = 0usize;
    for ch in line.trim().chars() {
        if ch == ' ' {
            spaces += 1;
        } else {
            if spaces >= 2 && !cur.is_empty() {
                out.push(cur.trim().to_string());
                cur.clear();
            } else if spaces > 0 && !cur.is_empty() {
                cur.push(' ');
            }
            spaces = 0;
            cur.push(ch);
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().to_string());
    }
    out
}

fn try_parse_whitespace_table(lines: &[&str]) -> Option<ParsedTable> {
    // İlk birkaç satırda en az 2 sütunlu başlık ara
    let (header_idx, headers) = lines.iter().enumerate().take(4).find_map(|(idx, l)| {
        let cols = split_multi_space(l);
        if cols.len() >= 2 && cols.len() <= 12 {
            Some((idx, cols))
        } else {
            None
        }
    })?;

    let col_count = headers.len();
    let mut rows = Vec::new();
    for line in &lines[header_idx + 1..] {
        let trimmed = line.trim();
        if trimmed.chars().all(|c| c == '-' || c == '=' || c == ' ') {
            continue;
        }
        let mut cells = split_multi_space(trimmed);
        if cells.len() == col_count {
            rows.push(cells);
        } else if cells.len() >= 2 && cells.len() < col_count {
            cells.resize(col_count, String::new());
            rows.push(cells);
        }
    }
    if rows.is_empty() {
        return None;
    }
    Some(ParsedTable { headers, rows })
}

enum SortKey {
    Num(f64),
    Text(String),
}

fn build_sort_key(s: &str) -> SortKey {
    let trimmed = s.trim();
    if let Ok(n) = trimmed.parse::<f64>() {
        return SortKey::Num(n);
    }
    if trimmed.contains(',') {
        if let Ok(n) = trimmed.replace(',', "").parse::<f64>() {
            return SortKey::Num(n);
        }
    }
    SortKey::Text(trimmed.to_lowercase())
}

fn compare_sort_key(a: &SortKey, b: &SortKey) -> Ordering {
    match (a, b) {
        (SortKey::Num(x), SortKey::Num(y)) => x.partial_cmp(y).unwrap_or(Ordering::Equal),
        (SortKey::Num(_), SortKey::Text(_)) => Ordering::Less,
        (SortKey::Text(_), SortKey::Num(_)) => Ordering::Greater,
        (SortKey::Text(x), SortKey::Text(y)) => x.cmp(y),
    }
}

fn contains_ci_ascii_fast(hay: &str, needle_lower: &str) -> bool {
    if hay.is_ascii() && needle_lower.is_ascii() {
        let h = hay.as_bytes();
        let n = needle_lower.as_bytes();
        if n.len() > h.len() {
            return false;
        }
        return h
            .windows(n.len())
            .any(|w| w.iter().zip(n).all(|(a, b)| a.to_ascii_lowercase() == *b));
    }
    hay.to_lowercase().contains(needle_lower)
}

/// Filtrelenmiş ve sıralanmış satır indekslerini tek geçişli anahtar ön-hesaplamasıyla üretir.
pub(crate) fn compute_table_indices(
    table: &ParsedTable,
    filter: &str,
    sort: Option<(usize, bool)>,
) -> Vec<usize> {
    let q = filter.trim().to_lowercase();
    let mut indices: Vec<usize> = table
        .rows
        .iter()
        .enumerate()
        .filter_map(|(idx, row)| {
            if q.is_empty() || row.iter().any(|c| contains_ci_ascii_fast(c, &q)) {
                Some(idx)
            } else {
                None
            }
        })
        .collect();

    if let Some((col, asc)) = sort {
        let mut keyed: Vec<(usize, SortKey)> = indices
            .into_iter()
            .map(|idx| {
                let v = table.rows[idx].get(col).map(String::as_str).unwrap_or("");
                (idx, build_sort_key(v))
            })
            .collect();
        keyed.sort_by(|(_, ka), (_, kb)| {
            let ord = compare_sort_key(ka, kb);
            if asc {
                ord
            } else {
                ord.reverse()
            }
        });
        indices = keyed.into_iter().map(|(idx, _)| idx).collect();
    }
    indices
}

/// Önbellekli indeks ve `uniform_list` sanallaştırmasıyla sıralanabilir/filtrelenebilir tablo çizer.
pub(crate) fn render_parsed_table(
    table: Arc<ParsedTable>,
    indices: Arc<Vec<usize>>,
    sort: Option<(usize, bool)>,
    scroll_handle: &UniformListScrollHandle,
    on_sort: impl Fn(usize, &mut Window, &mut App) + Clone + 'static,
    empty_label: &'static str,
    rows_suffix: &'static str,
    cx: &App,
) -> AnyElement {
    let row_count = indices.len();
    let border = cx.theme().border;
    let header_bg = cx.theme().muted.opacity(0.6);
    let stripe_bg = cx.theme().muted.opacity(0.22);
    let fg = cx.theme().foreground;
    let muted = cx.theme().muted_foreground;

    let header_row = div()
        .flex()
        .w_full()
        .bg(header_bg)
        .border_b_1()
        .border_color(border)
        .children(table.headers.iter().enumerate().map(|(col_idx, name)| {
            let arrow = match sort {
                Some((sc, true)) if sc == col_idx => " ▲",
                Some((sc, false)) if sc == col_idx => " ▼",
                _ => "",
            };
            let on_sort = on_sort.clone();
            div()
                .id(SharedString::from(format!("tbl-hdr-{}", col_idx)))
                .flex_1()
                .min_w(px(80.))
                .px_2()
                .py_1p5()
                .cursor_pointer()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(fg)
                .truncate()
                .hover(|s| s.opacity(0.85))
                .on_click(move |_, window, cx| on_sort(col_idx, window, cx))
                .child(format!("{}{}", name, arrow))
        }));

    let body = if row_count == 0 {
        div()
            .p_3()
            .text_xs()
            .text_color(muted)
            .child(empty_label)
            .into_any_element()
    } else {
        let tbl = Arc::clone(&table);
        let idxs = Arc::clone(&indices);
        let handle = scroll_handle.clone();
        let list = uniform_list(
            "output-table-uniform-list",
            row_count,
            move |range, _, _| {
                let mut items = Vec::with_capacity(range.len());
                for r_idx in range {
                    let Some(&row_i) = idxs.get(r_idx) else {
                        continue;
                    };
                    let Some(row) = tbl.rows.get(row_i) else {
                        continue;
                    };
                    items.push(
                        div()
                            .flex()
                            .items_center()
                            .w_full()
                            .h(px(28.))
                            .border_b_1()
                            .border_color(border.opacity(0.6))
                            .when(r_idx % 2 == 1, |el| el.bg(stripe_bg))
                            .children(row.iter().map(|cell| {
                                div()
                                    .flex_1()
                                    .min_w(px(80.))
                                    .px_2()
                                    .text_xs()
                                    .text_color(fg)
                                    .truncate()
                                    .child(cell.clone())
                            })),
                    );
                }
                items
            },
        )
        .size_full()
        .track_scroll(&handle);

        div()
            .relative()
            .size_full()
            .min_h_0()
            .child(list)
            .vertical_scrollbar(&handle)
            .into_any_element()
    };

    div()
        .flex()
        .flex_col()
        .w_full()
        .h_full()
        .overflow_hidden()
        .rounded_md()
        .border_1()
        .border_color(border)
        .child(header_row)
        .child(div().flex_1().min_h_0().child(body))
        .child(
            div()
                .px_2()
                .py_1()
                .border_t_1()
                .border_color(border)
                .text_xs()
                .text_color(muted)
                .child(format!("{} {}", row_count, rows_suffix)),
        )
        .into_any_element()
}
