use crate::app::App;
use crate::solr::AnalyzerInfo;
use crate::state::{FocusPane, SchemaCategory, SchemaListItem};
use crate::ui::components::highlight_json_lines;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, Paragraph, Wrap};
use ratatui::Frame;

pub fn render(frame: &mut Frame, area: Rect, app: &App) {
    let theme = &app.theme;
    let t = app.t();
    let st = &app.schema;
    let focused = app.focus == FocusPane::Main;

    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(36), Constraint::Percentage(64)])
        .split(area);

    // Left panel: category header + filtered list
    let filter_tag = if st.filtering || !st.filter.value.is_empty() {
        format!(" [/{}]", st.filter.value)
    } else {
        String::new()
    };
    let cat_label = match st.category {
        SchemaCategory::Fields => t.cat_fields,
        SchemaCategory::DynamicFields => t.cat_dynamic_fields,
        SchemaCategory::FieldTypes => t.cat_field_types,
        SchemaCategory::CopyFields => t.cat_copy_fields,
    };
    let cat_title = format!(" {} (c: /){filter_tag} ", cat_label);
    let left_block = Block::default()
        .title(cat_title)
        .borders(Borders::ALL)
        .border_style(theme.border_style(focused));

    if st.loading {
        frame.render_widget(
            Paragraph::new(format!(" {} {}", app.spinner_char(), t.schema_loading)).block(left_block),
            chunks[0],
        );
        return;
    }
    if let Some(err) = &st.error {
        frame.render_widget(
            Paragraph::new(Span::styled(err.clone(), Style::default().fg(theme.error)))
                .block(left_block)
                .wrap(Wrap { trim: false }),
            chunks[0],
        );
        return;
    }

    let items = st.filtered_items();
    let list_items: Vec<ListItem> = if items.is_empty() {
        vec![ListItem::new(Span::styled(
            t.schema_no_items,
            Style::default().fg(theme.muted),
        ))]
    } else {
        items
            .iter()
            .enumerate()
            .map(|(i, (_, name, meta))| {
                let style = if i == st.selected_idx {
                    theme.selected_style()
                } else {
                    Style::default().fg(theme.fg)
                };
                let mut spans = vec![Span::styled(name.clone(), style)];
                if !meta.is_empty() {
                    spans.push(Span::styled(
                        format!("  ({})", meta),
                        Style::default().fg(theme.muted),
                    ));
                }
                ListItem::new(Line::from(spans))
            })
            .collect()
    };
    frame.render_widget(List::new(list_items).block(left_block), chunks[0]);

    // Right panel: detail + analyzer + Luke Top Terms
    let right_block = Block::default()
        .title(t.schema_detail_title)
        .borders(Borders::ALL)
        .border_style(theme.border_style(false));

    let Some(schema) = &st.schema else {
        frame.render_widget(
            Paragraph::new(t.schema_select_core).block(right_block),
            chunks[1],
        );
        return;
    };

    let mut lines: Vec<Line<'static>> = vec![Line::from(vec![
        Span::styled("Schema: ", Style::default().fg(theme.muted)),
        Span::styled(
            schema.name.clone(),
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("  │  uniqueKey: ", Style::default().fg(theme.muted)),
        Span::styled(
            schema
                .unique_key
                .clone()
                .unwrap_or_else(|| t.schema_none.to_string()),
            Style::default().fg(theme.accent_secondary),
        ),
        Span::styled(
            format!(
                "  │  F:{} DF:{} FT:{} CF:{}",
                schema.fields.len(),
                schema.dynamic_fields.len(),
                schema.field_types.len(),
                schema.copy_fields.len()
            ),
            Style::default().fg(theme.muted),
        ),
    ])];
    lines.push(Line::from(""));

    if let Some((selected_item, _, _)) = items.get(st.selected_idx) {
        match selected_item {
            SchemaListItem::Field(i) | SchemaListItem::DynamicField(i) => {
                let field = match selected_item {
                    SchemaListItem::Field(_) => &schema.fields[*i],
                    _ => &schema.dynamic_fields[*i],
                };
                lines.push(Line::from(vec![
                    Span::styled(format!("{}: ", t.schema_field), Style::default().fg(theme.muted)),
                    Span::styled(
                        field.name.clone(),
                        Style::default()
                            .fg(theme.accent)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(format!("   {}: ", t.schema_type), Style::default().fg(theme.muted)),
                    Span::styled(
                        field.field_type.clone(),
                        Style::default().fg(theme.json_string),
                    ),
                ]));
                lines.push(Line::from(vec![
                    Span::styled(format!("{}: ", t.schema_flags), Style::default().fg(theme.muted)),
                    flag_span("indexed", field.indexed, theme),
                    flag_span("stored", field.stored, theme),
                    flag_span("docValues", field.doc_values, theme),
                    flag_span("multiValued", field.multi_valued, theme),
                    flag_span("required", field.required, theme),
                ]));

                // Copy fields involving this field
                let copy_dests: Vec<String> = schema
                    .copy_fields
                    .iter()
                    .filter(|c| c.source == field.name)
                    .map(|c| c.dest.clone())
                    .collect();
                if !copy_dests.is_empty() {
                    lines.push(Line::from(vec![
                        Span::styled("Copy -> ", Style::default().fg(theme.muted)),
                        Span::styled(copy_dests.join(", "), Style::default().fg(theme.accent_secondary)),
                    ]));
                }

                // FieldType analyzer summary
                if let Some(ft) = schema
                    .field_types
                    .iter()
                    .find(|t| t.name == field.field_type)
                {
                    lines.push(Line::from(""));
                    lines.push(Line::from(Span::styled(
                        format!("FieldType '{}' ({})", ft.name, ft.class_name),
                        Style::default()
                            .fg(theme.accent)
                            .add_modifier(Modifier::BOLD),
                    )));
                    append_analyzer_lines(&mut lines, "Index Analyzer", ft.index_analyzer.as_ref(), theme);
                    append_analyzer_lines(&mut lines, "Query Analyzer", ft.query_analyzer.as_ref(), theme);
                }

                // Top Terms from Luke
                lines.push(Line::from(""));
                if st.loading_terms && st.top_terms_field.as_deref() == Some(field.name.as_str()) {
                    lines.push(Line::from(Span::styled(
                        format!(" {} {}", app.spinner_char(), t.schema_loading_terms),
                        Style::default().fg(theme.warning),
                    )));
                } else if st.top_terms_field.as_deref() == Some(field.name.as_str()) {
                    lines.push(Line::from(Span::styled(
                        format!("Top Terms (Luke) — {}:", field.name),
                        Style::default()
                            .fg(theme.accent)
                            .add_modifier(Modifier::BOLD),
                    )));
                    if st.top_terms.is_empty() {
                        lines.push(Line::from(Span::styled(
                            t.schema_no_terms,
                            Style::default().fg(theme.muted),
                        )));
                    } else {
                        for t in &st.top_terms {
                            lines.push(Line::from(vec![
                                Span::styled(format!("  {:<32}", t.term), Style::default().fg(theme.fg)),
                                Span::styled(format!(" {}", t.count), Style::default().fg(theme.json_number)),
                            ]));
                        }
                    }
                } else if st.category == SchemaCategory::Fields {
                    lines.push(Line::from(Span::styled(
                        t.schema_luke_hint,
                        Style::default().fg(theme.muted),
                    )));
                }
            }
            SchemaListItem::FieldType(i) => {
                let ft = &schema.field_types[*i];
                lines.push(Line::from(vec![
                    Span::styled("FieldType: ", Style::default().fg(theme.muted)),
                    Span::styled(
                        ft.name.clone(),
                        Style::default()
                            .fg(theme.accent)
                            .add_modifier(Modifier::BOLD),
                    ),
                ]));
                lines.push(Line::from(vec![
                    Span::styled("Class    : ", Style::default().fg(theme.muted)),
                    Span::styled(ft.class_name.clone(), Style::default().fg(theme.json_string)),
                ]));
                lines.push(Line::from(""));
                append_analyzer_lines(&mut lines, "Index Analyzer", ft.index_analyzer.as_ref(), theme);
                append_analyzer_lines(&mut lines, "Query Analyzer", ft.query_analyzer.as_ref(), theme);
                lines.push(Line::from(""));
                lines.push(Line::from(Span::styled(
                    t.schema_json_def,
                    Style::default().fg(theme.muted),
                )));
                lines.extend(highlight_json_lines(&ft.raw, theme, ""));
            }
            SchemaListItem::CopyField(i) => {
                let cf = &schema.copy_fields[*i];
                lines.push(Line::from(vec![
                    Span::styled("Source   : ", Style::default().fg(theme.muted)),
                    Span::styled(cf.source.clone(), Style::default().fg(theme.accent)),
                ]));
                lines.push(Line::from(vec![
                    Span::styled("Dest     : ", Style::default().fg(theme.muted)),
                    Span::styled(cf.dest.clone(), Style::default().fg(theme.json_string)),
                ]));
                if let Some(mc) = cf.max_chars {
                    lines.push(Line::from(vec![
                        Span::styled("maxChars : ", Style::default().fg(theme.muted)),
                        Span::styled(mc.to_string(), Style::default().fg(theme.json_number)),
                    ]));
                }
            }
        }
    }

    frame.render_widget(
        Paragraph::new(lines)
            .block(right_block)
            .scroll((st.detail_scroll, 0))
            .wrap(Wrap { trim: false }),
        chunks[1],
    );
}

fn flag_span(name: &str, val: Option<bool>, theme: &crate::ui::theme::Theme) -> Span<'static> {
    match val {
        Some(true) => Span::styled(format!("[✓ {}] ", name), Style::default().fg(theme.success)),
        Some(false) => Span::styled(format!("[✗ {}] ", name), Style::default().fg(theme.muted)),
        None => Span::styled(format!("[· {}] ", name), Style::default().fg(theme.muted)),
    }
}

fn append_analyzer_lines(
    lines: &mut Vec<Line<'static>>,
    label: &str,
    analyzer: Option<&AnalyzerInfo>,
    theme: &crate::ui::theme::Theme,
) {
    let Some(an) = analyzer else {
        return;
    };
    lines.push(Line::from(Span::styled(
        format!("  {}:", label),
        Style::default().fg(theme.accent_secondary),
    )));
    if !an.char_filters.is_empty() {
        lines.push(Line::from(format!("    CharFilters : {}", an.char_filters.join(" → "))));
    }
    if let Some(tok) = &an.tokenizer {
        lines.push(Line::from(format!("    Tokenizer   : {}", tok)));
    }
    if !an.filters.is_empty() {
        lines.push(Line::from(format!("    Filters     : {}", an.filters.join(" → "))));
    }
}
