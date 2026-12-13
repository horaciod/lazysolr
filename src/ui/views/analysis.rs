use crate::app::App;
use crate::solr::AnalysisStage;
use crate::state::FocusPane;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph, Wrap};
use ratatui::Frame;

pub fn render(frame: &mut Frame, area: Rect, app: &App) {
    let theme = &app.theme;
    let t = app.t();
    let st = &app.analysis;
    let focused = app.focus == FocusPane::Main;

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(7), Constraint::Min(8)])
        .split(area);

    let mode_label = if st.by_field_type {
        t.analysis_by_type
    } else {
        t.analysis_by_name
    };

    let row_line = |idx: usize, label: &str, content: Line<'static>| {
        let is_sel = focused && st.focused == idx;
        let prefix = if is_sel { "▸ " } else { "  " };
        let style = if is_sel {
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme.muted)
        };
        let mut spans = vec![Span::styled(format!("{}{:<12}: ", prefix, label), style)];
        spans.extend(content.spans);
        Line::from(spans)
    };

    let form_lines = vec![
        row_line(
            0,
            t.analysis_analyze_by,
            Line::from(Span::styled(mode_label, Style::default().fg(theme.accent_secondary))),
        ),
        row_line(
            1,
            if st.by_field_type { "FieldType" } else { "FieldName" },
            st.target
                .render_line(st.editing && st.focused == 1, "text_general", theme.fg, theme.muted),
        ),
        row_line(
            2,
            "Index Value",
            st.index_value
                .render_line(st.editing && st.focused == 2, t.analysis_ph_index, theme.fg, theme.muted),
        ),
        row_line(
            3,
            "Query Value",
            st.query_value
                .render_line(st.editing && st.focused == 3, t.analysis_ph_query, theme.fg, theme.muted),
        ),
    ];

    let form_block = Block::default()
        .title(t.analysis_title)
        .borders(Borders::ALL)
        .border_style(theme.border_style(focused && st.focused < 4));
    frame.render_widget(Paragraph::new(form_lines).block(form_block), chunks[0]);

    let res_block = Block::default()
        .title(t.analysis_tokens_title)
        .borders(Borders::ALL)
        .border_style(theme.border_style(focused && st.focused == 4));

    if st.loading {
        frame.render_widget(
            Paragraph::new(format!(" {} {}", app.spinner_char(), t.analysis_loading)).block(res_block),
            chunks[1],
        );
        return;
    }
    if let Some(err) = &st.error {
        frame.render_widget(
            Paragraph::new(Span::styled(err.clone(), Style::default().fg(theme.error)))
                .block(res_block)
                .wrap(Wrap { trim: false }),
            chunks[1],
        );
        return;
    }

    let Some(res) = &st.result else {
        frame.render_widget(
            Paragraph::new(Span::styled(
                t.analysis_hint,
                Style::default().fg(theme.muted),
            ))
            .block(res_block),
            chunks[1],
        );
        return;
    };

    let mut lines: Vec<Line<'static>> = Vec::new();
    append_stages(&mut lines, "INDEX PIPELINE", &res.index_stages, theme, t.analysis_no_stages);
    lines.push(Line::from(""));
    append_stages(&mut lines, "QUERY PIPELINE", &res.query_stages, theme, t.analysis_no_stages);

    frame.render_widget(
        Paragraph::new(lines)
            .block(res_block)
            .scroll((st.scroll, 0))
            .wrap(Wrap { trim: false }),
        chunks[1],
    );
}

fn append_stages(
    lines: &mut Vec<Line<'static>>,
    title: &str,
    stages: &[AnalysisStage],
    theme: &crate::ui::theme::Theme,
    no_stages_msg: &'static str,
) {
    lines.push(Line::from(Span::styled(
        format!("══ {} ══", title),
        Style::default()
            .fg(theme.accent)
            .add_modifier(Modifier::BOLD),
    )));
    if stages.is_empty() {
        lines.push(Line::from(Span::styled(
            no_stages_msg,
            Style::default().fg(theme.muted),
        )));
        return;
    }
    for stage in stages {
        let mut spans = vec![Span::styled(
            format!("  {:<28} │ ", stage.name),
            Style::default().fg(theme.accent_secondary),
        )];
        for (i, tok) in stage.tokens.iter().enumerate() {
            if i > 0 {
                spans.push(Span::styled("  ", Style::default()));
            }
            let style = if tok.matched {
                Style::default()
                    .fg(ratatui::style::Color::Black)
                    .bg(theme.success)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default()
                    .fg(theme.fg)
                    .bg(theme.highlight_bg)
            };
            spans.push(Span::styled(format!(" {} ", tok.text), style));
        }
        lines.push(Line::from(spans));
    }
}
