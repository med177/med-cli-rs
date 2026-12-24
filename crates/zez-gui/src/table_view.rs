use std::cmp::Ordering;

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
    let pipe_lines: Vec<&str> = lines
        .iter()
        .copied()
        .filter(|l| l.contains('|'))
        .collect();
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
    let headers: Vec<String> = tsv_lines[0].split('\t').map(|c| c.trim().to_string()).collect();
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
    let (header_idx, headers) = lines
        .iter()
        .enumerate()
        .take(4)
        .find_map(|(idx, l)| {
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

fn compare_cell(a: &str, b: &str) -> Ordering {
    let na = a.replace(',', "").trim().parse::<f64>().ok();
    let nb = b.replace(',', "").trim().parse::<f64>().ok();
    match (na, nb) {
        (Some(x), Some(y)) => x.partial_cmp(&y).unwrap_or(Ordering::Equal),
        _ => a.to_lowercase().cmp(&b.to_lowercase()),
    }
}

/// Sıralanabilir ve filtrelenebilir basit tablo bileşenini çizer.
pub(crate) fn render_parsed_table(
    table: &ParsedTable,
    filter: &str,
    sort: Option<(usize, bool)>,
    on_sort: impl Fn(usize, &mut Window, &mut App) + Clone + 'static,
    empty_label: &'static str,
    rows_suffix: &'static str,
    cx: &App,
) -> AnyElement {
    let q = filter.trim().to_lowercase();
    let mut filtered: Vec<&Vec<String>> = table
        .rows
        .iter()
        .filter(|row| {
            if q.is_empty() {
                true
            } else {
                row.iter().any(|c| c.to_lowercase().contains(&q))
            }
        })
        .collect();

    if let Some((col, asc)) = sort {
        filtered.sort_by(|ra, rb| {
            let va = ra.get(col).map(String::as_str).unwrap_or("");
            let vb = rb.get(col).map(String::as_str).unwrap_or("");
            let ord = compare_cell(va, vb);
            if asc { ord } else { ord.reverse() }
        });
    }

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

    let body = if filtered.is_empty() {
        div()
            .p_3()
            .text_xs()
            .text_color(muted)
            .child(empty_label)
            .into_any_element()
    } else {
        div()
            .flex()
            .flex_col()
            .w_full()
            .children(filtered.iter().enumerate().map(|(r_idx, row)| {
                div()
                    .flex()
                    .w_full()
                    .border_b_1()
                    .border_color(border.opacity(0.6))
                    .when(r_idx % 2 == 1, |el| el.bg(stripe_bg))
                    .children(row.iter().map(|cell| {
                        div()
                            .flex_1()
                            .min_w(px(80.))
                            .px_2()
                            .py_1()
                            .text_xs()
                            .text_color(fg)
                            .truncate()
                            .child(cell.clone())
                    }))
            }))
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
        .child(div().flex_1().overflow_y_scrollbar().child(body))
        .child(
            div()
                .px_2()
                .py_1()
                .border_t_1()
                .border_color(border)
                .text_xs()
                .text_color(muted)
                .child(format!("{} {}", filtered.len(), rows_suffix)),
        )
        .into_any_element()
}
