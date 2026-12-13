use crate::app::App;
use crate::solr::format_bytes;
use crate::state::{FilesMode, FocusPane};
use crate::ui::components::{highlight_json_lines, highlight_xml_lines};
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, Paragraph, Wrap};
use ratatui::Frame;

pub fn render(frame: &mut Frame, area: Rect, app: &App) {
    let theme = &app.theme;
    let t = app.t();
    let st = &app.files;
    let focused = app.focus == FocusPane::Main;

    let search_tag = if st.searching || !st.search.value.is_empty() {
        format!(" [/{}]", st.search.value)
    } else {
        String::new()
    };

    if st.mode == FilesMode::ConfigApi {
        let block = Block::default()
            .title(format!(" {}{search_tag} ", t.config_api_title))
            .borders(Borders::ALL)
            .border_style(theme.border_style(focused));

        if let Some(err) = &st.error {
            frame.render_widget(
                Paragraph::new(Span::styled(err.clone(), Style::default().fg(theme.error)))
                    .block(block)
                    .wrap(Wrap { trim: false }),
                area,
            );
            return;
        }
        if let Some(cfg) = &st.config_json {
            let lines = highlight_json_lines(cfg, theme, &st.search.value);
            frame.render_widget(
                Paragraph::new(lines)
                    .block(block)
                    .scroll((st.config_scroll, 0)),
                area,
            );
        } else {
            frame.render_widget(
                Paragraph::new(format!(" {} {}", app.spinner_char(), t.loading_config_api)).block(block),
                area,
            );
        }
        return;
    }

    // Files mode: split left (file tree) + right (file content)
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(32), Constraint::Percentage(68)])
        .split(area);

    let dir_label = if st.current_dir.is_empty() {
        "/".to_string()
    } else {
        format!("/{}", st.current_dir)
    };
    let left_block = Block::default()
        .title(format!(" {}: {} (m: Config API) ", t.files_title, dir_label))
        .borders(Borders::ALL)
        .border_style(theme.border_style(focused));

    let items: Vec<ListItem> = if st.entries.is_empty() {
        vec![ListItem::new(Span::styled(
            if st.loading {
                t.loading
            } else {
                t.empty_dir
            },
            Style::default().fg(theme.muted),
        ))]
    } else {
        st.entries
            .iter()
            .enumerate()
            .map(|(i, e)| {
                let icon = if e.is_dir { "📁 " } else { "📄 " };
                let size = if e.is_dir {
                    String::new()
                } else {
                    format!(" ({})", format_bytes(e.size))
                };
                let style = if i == st.selected_idx {
                    theme.selected_style()
                } else if e.is_dir {
                    Style::default().fg(theme.accent)
                } else {
                    Style::default().fg(theme.fg)
                };
                ListItem::new(Line::from(vec![
                    Span::styled(format!("{}{}", icon, e.name), style),
                    Span::styled(size, Style::default().fg(theme.muted)),
                ]))
            })
            .collect()
    };
    frame.render_widget(List::new(items).block(left_block), chunks[0]);

    let file_title = st
        .opened_file
        .as_deref()
        .map(|f| format!(" {} ({}){} ", f, t.file_viewer_keys, search_tag))
        .unwrap_or_else(|| t.file_viewer_default.to_string());
    let right_block = Block::default()
        .title(file_title)
        .borders(Borders::ALL)
        .border_style(theme.border_style(false));

    if let Some(err) = &st.error {
        frame.render_widget(
            Paragraph::new(Span::styled(err.clone(), Style::default().fg(theme.error)))
                .block(right_block)
                .wrap(Wrap { trim: false }),
            chunks[1],
        );
    } else if st.opened_file.is_some() {
        let lines = highlight_xml_lines(&st.file_content, theme, &st.search.value);
        frame.render_widget(
            Paragraph::new(lines)
                .block(right_block)
                .scroll((st.content_scroll, 0)),
            chunks[1],
        );
    } else {
        frame.render_widget(
            Paragraph::new(Span::styled(
                t.file_viewer_hint,
                Style::default().fg(theme.muted),
            ))
            .block(right_block),
            chunks[1],
        );
    }
}
