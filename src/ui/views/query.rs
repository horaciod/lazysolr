use crate::app::App;
use crate::state::{FocusPane, ParamField, QueryFocus, ResultViewMode};
use crate::ui::components::highlight_json_lines;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Cell, Paragraph, Row, Table, Wrap};
use ratatui::Frame;
use serde_json::Value;

pub fn render(frame: &mut Frame, area: Rect, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(11), Constraint::Min(8)])
        .split(area);

    render_params_panel(frame, chunks[0], app);
    render_results_panel(frame, chunks[1], app);
}

fn render_params_panel(frame: &mut Frame, area: Rect, app: &App) {
    let theme = &app.theme;
    let t = app.t();
    let q = &app.query;
    let focused = app.focus == FocusPane::Main && q.focus == QueryFocus::Params;

    let field_line = |pf: ParamField, label: &str, inp: &crate::ui::components::TextInput, placeholder: &str| {
        let is_sel = focused && q.active_field == pf;
        let is_edit = is_sel && q.editing;
        let prefix = if is_sel { "▸ " } else { "  " };
        let lstyle = if is_sel {
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme.muted)
        };
        let mut spans = vec![Span::styled(format!("{}{:<9}: ", prefix, label), lstyle)];
        spans.extend(inp.render_line(is_edit, placeholder, theme.fg, theme.muted).spans);
        Line::from(spans)
    };

    let toggle_span = |pf: ParamField, label: &str, val: bool| {
        let is_sel = focused && q.active_field == pf;
        let check = if val { "[x]" } else { "[ ]" };
        let style = if is_sel {
            theme.selected_style()
        } else if val {
            Style::default().fg(theme.success)
        } else {
            Style::default().fg(theme.muted)
        };
        Span::styled(format!(" {} {} ", check, label), style)
    };

    let lines = vec![
        field_line(ParamField::Q, "q", &q.q, "*:*"),
        field_line(ParamField::Fq, "fq", &q.fq, "status:active ;; price:[10 TO 500]"),
        field_line(ParamField::Fl, "fl", &q.fl, t.ph_fl),
        field_line(ParamField::Sort, "sort", &q.sort, "score desc, id asc"),
        field_line(ParamField::Rows, "rows", &q.rows, "20"),
        field_line(ParamField::DefType, "defType", &q.def_type, "edismax / lucene"),
        Line::from(vec![
            Span::styled("  Flags    : ", Style::default().fg(theme.muted)),
            toggle_span(ParamField::Facet, "facet", q.facet),
            Span::raw(" "),
            toggle_span(ParamField::Highlight, "hl", q.highlight),
            Span::raw(" "),
            toggle_span(ParamField::Debug, "debugQuery", q.debug),
        ]),
        field_line(ParamField::FacetFields, "facet.fl", &q.facet_fields, t.ph_facet_fl),
        field_line(ParamField::ExtraParams, "extra", &q.extra_params, "qf=name^2&mm=2"),
    ];

    let title = if q.editing {
        t.params_title_editing
    } else {
        t.params_title_idle
    };

    let block = Block::default()
        .title(title)
        .borders(Borders::ALL)
        .border_style(theme.border_style(focused));
    frame.render_widget(Paragraph::new(lines).block(block), area);
}

fn render_results_panel(frame: &mut Frame, area: Rect, app: &App) {
    let theme = &app.theme;
    let t = app.t();
    let q = &app.query;
    let focused = app.focus == FocusPane::Main && q.focus == QueryFocus::Results;

    let view_label = match q.view_mode {
        ResultViewMode::Table => t.view_table,
        ResultViewMode::Json => t.view_json,
        ResultViewMode::Facets => t.view_facets,
        ResultViewMode::Debug => t.view_debug,
    };

    let status_title = if q.loading {
        format!(" {} {} {} ", t.lbl_results, app.spinner_char(), t.results_loading)
    } else if let Some(res) = &q.result {
        let rows_per_page = q.rows_per_page().max(1);
        let page = (res.start / rows_per_page) + 1;
        let total_pages = ((res.num_found as f64) / (rows_per_page as f64)).ceil().max(1.0) as u64;
        let search_badge = if q.searching_results || !q.result_search.value.is_empty() {
            format!(" │ /{}", q.result_search.value)
        } else {
            String::new()
        };
        format!(
            " {}: {} docs │ QTime: {}ms ({}: {}ms) │ {} {}/{} │ {}: [{}] (v){} ",
            t.lbl_results,
            res.num_found,
            res.qtime_ms,
            t.lbl_net,
            res.network_ms,
            t.lbl_page,
            page,
            total_pages,
            t.lbl_view,
            view_label,
            search_badge
        )
    } else {
        format!(" {} │ {}: [{}] (v) ", t.lbl_results, t.lbl_view, view_label)
    };

    let block = Block::default()
        .title(status_title)
        .borders(Borders::ALL)
        .border_style(theme.border_style(focused));

    if let Some(err) = &q.error {
        let p = Paragraph::new(Span::styled(
            format!("Error: {}", err),
            Style::default().fg(theme.error),
        ))
        .block(block)
        .wrap(Wrap { trim: false });
        frame.render_widget(p, area);
        return;
    }

    let Some(res) = &q.result else {
        let msg = if app.active_core.is_none() {
            t.results_no_core_hint
        } else {
            t.results_empty_hint
        };
        let p = Paragraph::new(Span::styled(msg, Style::default().fg(theme.muted))).block(block);
        frame.render_widget(p, area);
        return;
    };

    let inner = block.inner(area);
    frame.render_widget(block, area);

    match q.view_mode {
        ResultViewMode::Table => render_table_mode(frame, inner, app, res),
        ResultViewMode::Json => {
            let lines = highlight_json_lines(&res.raw_json, theme, &q.result_search.value);
            let p = Paragraph::new(lines).scroll((q.json_scroll, 0));
            frame.render_widget(p, inner);
        }
        ResultViewMode::Facets => render_facets_mode(frame, inner, app, res),
        ResultViewMode::Debug => render_debug_mode(frame, inner, app, res),
    }
}

fn render_table_mode(frame: &mut Frame, area: Rect, app: &App, res: &crate::solr::QueryResult) {
    let theme = &app.theme;
    let q = &app.query;

    if res.docs.is_empty() {
        frame.render_widget(
            Paragraph::new(Span::styled(
                app.t().results_zero_docs,
                Style::default().fg(theme.muted),
            )),
            area,
        );
        return;
    }

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(5), Constraint::Length(5)])
        .split(area);

    // Determine visible columns
    let mut cols: Vec<String> = Vec::new();
    for doc in res.docs.iter().take(15) {
        if let Some(obj) = doc.as_object() {
            for k in obj.keys() {
                if !cols.contains(k) {
                    cols.push(k.clone());
                }
            }
        }
    }
    // Put `id` first if present
    if let Some(pos) = cols.iter().position(|c| c == "id") {
        let id_col = cols.remove(pos);
        cols.insert(0, id_col);
    }

    let max_cols = 6usize;
    let offset = q.col_offset.min(cols.len().saturating_sub(1));
    let visible_cols: Vec<&String> = cols.iter().skip(offset).take(max_cols).collect();

    let mut header_cells = vec![Cell::from("#").style(
        Style::default()
            .fg(theme.accent)
            .add_modifier(Modifier::BOLD),
    )];
    for c in &visible_cols {
        header_cells.push(Cell::from(c.as_str()).style(
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        ));
    }
    let header = Row::new(header_cells).height(1);

    let search_lower = q.result_search.value.to_lowercase();
    let rows: Vec<Row> = res
        .docs
        .iter()
        .enumerate()
        .map(|(i, doc)| {
            let mut cells = vec![Cell::from(format!("{}", res.start as usize + i + 1))];
            for col in &visible_cols {
                let text = format_cell_value(doc.get(col.as_str()));
                cells.push(Cell::from(text));
            }
            let style = if i == q.selected_doc {
                theme.selected_style()
            } else if !search_lower.is_empty()
                && doc.to_string().to_lowercase().contains(&search_lower)
            {
                Style::default().fg(theme.warning)
            } else {
                Style::default().fg(theme.fg)
            };
            Row::new(cells).style(style)
        })
        .collect();

    let mut widths = vec![Constraint::Length(5)];
    let col_pct = if visible_cols.is_empty() {
        95
    } else {
        (95 / visible_cols.len() as u16).max(12)
    };
    for _ in &visible_cols {
        widths.push(Constraint::Percentage(col_pct));
    }

    let table = Table::new(rows, widths).header(header).column_spacing(1);
    frame.render_widget(table, chunks[0]);

    // Bottom quick preview of selected doc
    let preview_block = Block::default()
        .title(app.t().preview_title)
        .borders(Borders::TOP)
        .border_style(Style::default().fg(theme.border));
    if let Some(doc) = res.docs.get(q.selected_doc) {
        let compact = serde_json::to_string(doc).unwrap_or_default();
        let p = Paragraph::new(compact)
            .style(Style::default().fg(theme.json_string))
            .block(preview_block)
            .wrap(Wrap { trim: true });
        frame.render_widget(p, chunks[1]);
    }
}

fn render_facets_mode(frame: &mut Frame, area: Rect, app: &App, res: &crate::solr::QueryResult) {
    let theme = &app.theme;
    if res.facets.is_empty() {
        frame.render_widget(
            Paragraph::new(Span::styled(
                app.t().facets_empty,
                Style::default().fg(theme.muted),
            )),
            area,
        );
        return;
    }

    let mut lines: Vec<Line<'static>> = Vec::new();
    for (field, pairs) in &res.facets {
        lines.push(Line::from(Span::styled(
            format!("▸ {} ({} {})", field, pairs.len(), app.t().lbl_values),
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        )));
        for (term, count) in pairs.iter().take(50) {
            lines.push(Line::from(vec![
                Span::styled(format!("    {:<34}", term), Style::default().fg(theme.fg)),
                Span::styled(format!(" {}", count), Style::default().fg(theme.json_number)),
            ]));
        }
        lines.push(Line::from(""));
    }

    frame.render_widget(Paragraph::new(lines).scroll((app.query.json_scroll, 0)), area);
}

fn render_debug_mode(frame: &mut Frame, area: Rect, app: &App, res: &crate::solr::QueryResult) {
    let theme = &app.theme;
    let combined = serde_json::json!({
        "highlighting": res.highlighting,
        "debug": res.debug,
    });
    if res.highlighting.is_none() && res.debug.is_none() {
        frame.render_widget(
            Paragraph::new(Span::styled(
                app.t().debug_empty,
                Style::default().fg(theme.muted),
            )),
            area,
        );
        return;
    }
    let lines = highlight_json_lines(&combined, theme, &app.query.result_search.value);
    frame.render_widget(Paragraph::new(lines).scroll((app.query.json_scroll, 0)), area);
}

fn format_cell_value(val: Option<&Value>) -> String {
    let raw = match val {
        None | Some(Value::Null) => return "-".to_string(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(arr)) => {
            let parts: Vec<String> = arr
                .iter()
                .take(3)
                .map(|v| match v {
                    Value::String(s) => s.clone(),
                    other => other.to_string(),
                })
                .collect();
            if arr.len() > 3 {
                format!("[{}, …+{}]", parts.join(", "), arr.len() - 3)
            } else {
                format!("[{}]", parts.join(", "))
            }
        }
        Some(other) => other.to_string(),
    };
    let clean = raw.replace('\n', " ");
    if clean.chars().count() > 42 {
        let truncated: String = clean.chars().take(41).collect();
        format!("{}…", truncated)
    } else {
        clean
    }
}
