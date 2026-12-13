use crate::app::App;
use crate::state::{ModalState, ProfileFormState};
use crate::ui::components::highlight_json_lines;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, List, ListItem, Paragraph, Wrap};
use ratatui::Frame;

pub fn centered_rect(percent_x: u16, percent_y: u16, area: Rect) -> Rect {
    let v = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(area);
    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(v[1])[1]
}

pub fn render_modal(frame: &mut Frame, area: Rect, app: &App) {
    match &app.modal {
        ModalState::None => {}
        ModalState::Help => render_help_modal(frame, area, app),
        ModalState::ProfileEditor(form) => render_profile_modal(frame, area, app, form),
        ModalState::History {
            selected,
            favorites_only,
        } => render_history_modal(frame, area, app, *selected, *favorites_only),
        ModalState::ConfirmAdmin { action, core } => {
            render_confirm_modal(frame, area, app, action.label(), core)
        }
        ModalState::DocViewer { title, doc, scroll } => {
            render_doc_modal(frame, area, app, title, doc, *scroll)
        }
        ModalState::ExportResults {
            path,
            as_csv,
            full_dataset,
            batch_size,
            delay_ms,
            focused_field,
        } => render_export_modal(
            frame,
            area,
            app,
            path,
            *as_csv,
            *full_dataset,
            batch_size,
            delay_ms,
            *focused_field,
        ),
    }
}

fn render_help_modal(frame: &mut Frame, area: Rect, app: &App) {
    let popup = centered_rect(74, 80, area);
    frame.render_widget(Clear, popup);
    let theme = &app.theme;
    let t = app.t();

    let mut lines = vec![Line::from(Span::styled(
        t.help_global,
        Style::default()
            .fg(theme.accent)
            .add_modifier(Modifier::BOLD),
    ))];
    for l in t.help_lines_global {
        lines.push(Line::from(*l));
    }
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        t.help_query,
        Style::default()
            .fg(theme.accent)
            .add_modifier(Modifier::BOLD),
    )));
    for l in t.help_lines_query {
        lines.push(Line::from(*l));
    }
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        t.help_other,
        Style::default()
            .fg(theme.accent)
            .add_modifier(Modifier::BOLD),
    )));
    for l in t.help_lines_other {
        lines.push(Line::from(*l));
    }

    let block = Block::default()
        .title(t.help_title)
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme.accent));
    let p = Paragraph::new(lines).block(block).wrap(Wrap { trim: false });
    frame.render_widget(p, popup);
}

fn render_profile_modal(frame: &mut Frame, area: Rect, app: &App, form: &ProfileFormState) {
    let popup = centered_rect(68, 82, area);
    frame.render_widget(Clear, popup);
    let theme = &app.theme;
    let t = app.t();

    let rows: Vec<(&str, Line<'static>)> = vec![
        (
            t.profile_name,
            form.name.render_line(form.editing && form.focused_field == 0, "local", theme.fg, theme.muted),
        ),
        (
            t.profile_env,
            Line::from(Span::styled(
                format!(" {} ", form.env.label()),
                theme.env_badge_style(form.env),
            )),
        ),
        (
            t.profile_scheme,
            form.scheme.render_line(form.editing && form.focused_field == 2, "http / https", theme.fg, theme.muted),
        ),
        (
            t.profile_host,
            form.host.render_line(form.editing && form.focused_field == 3, "localhost", theme.fg, theme.muted),
        ),
        (
            t.profile_port,
            form.port.render_line(form.editing && form.focused_field == 4, "8983", theme.fg, theme.muted),
        ),
        (
            t.profile_base_path,
            form.base_path.render_line(form.editing && form.focused_field == 5, "/solr", theme.fg, theme.muted),
        ),
        (
            t.profile_auth,
            Line::from(Span::styled(
                format!("< {} >", form.auth_type.label()),
                Style::default().fg(theme.accent_secondary),
            )),
        ),
        (
            t.profile_user,
            form.username.render_line(form.editing && form.focused_field == 7, t.profile_optional, theme.fg, theme.muted),
        ),
        (
            t.profile_pass,
            form.password.render_line(form.editing && form.focused_field == 8, t.profile_optional, theme.fg, theme.muted),
        ),
        (
            t.profile_pass_env,
            form.password_env.render_line(form.editing && form.focused_field == 9, "SOLR_PASS", theme.fg, theme.muted),
        ),
        (
            t.profile_token,
            form.token.render_line(form.editing && form.focused_field == 10, t.profile_optional, theme.fg, theme.muted),
        ),
        (
            t.profile_timeout,
            form.timeout_ms.render_line(form.editing && form.focused_field == 11, "10000", theme.fg, theme.muted),
        ),
        (
            t.profile_default_core,
            form.default_core.render_line(form.editing && form.focused_field == 12, t.profile_optional, theme.fg, theme.muted),
        ),
        (
            t.profile_readonly,
            Line::from(Span::styled(
                if form.read_only { t.profile_ro_yes } else { t.profile_ro_no },
                Style::default().fg(if form.read_only { theme.warning } else { theme.fg }),
            )),
        ),
        (
            t.profile_insecure,
            Line::from(Span::styled(
                if form.insecure_tls { t.profile_tls_yes } else { t.profile_tls_no },
                Style::default().fg(theme.fg),
            )),
        ),
    ];

    let mut lines: Vec<Line<'static>> = rows
        .into_iter()
        .enumerate()
        .map(|(idx, (label, val_line))| {
            let focused = idx == form.focused_field;
            let prefix = if focused { "▸ " } else { "  " };
            let label_style = if focused {
                Style::default()
                    .fg(theme.accent)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme.muted)
            };
            let mut spans = vec![
                Span::styled(format!("{}{:<13}: ", prefix, label), label_style),
            ];
            spans.extend(val_line.spans);
            Line::from(spans)
        })
        .collect();

    lines.push(Line::from(""));
    if let Some((ok, msg)) = &form.test_status {
        lines.push(Line::from(Span::styled(
            format!(" Test: {}", msg),
            Style::default()
                .fg(if *ok { theme.success } else { theme.error })
                .add_modifier(Modifier::BOLD),
        )));
    }
    lines.push(Line::from(Span::styled(
        t.profile_footer,
        Style::default().fg(theme.muted),
    )));

    let title = if form.original_name.is_some() {
        t.profile_edit_title
    } else {
        t.profile_new_title
    };
    let block = Block::default()
        .title(title)
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme.accent));
    frame.render_widget(Paragraph::new(lines).block(block), popup);
}

fn render_history_modal(
    frame: &mut Frame,
    area: Rect,
    app: &App,
    selected: usize,
    favorites_only: bool,
) {
    let popup = centered_rect(76, 70, area);
    frame.render_widget(Clear, popup);
    let theme = &app.theme;
    let t = app.t();

    let items: Vec<ListItem> = app
        .history
        .entries
        .iter()
        .filter(|e| !favorites_only || e.favorite)
        .enumerate()
        .map(|(idx, e)| {
            let star = if e.favorite { "★ " } else { "  " };
            let text = format!(
                "{}[{}/{}] q={} {}",
                star,
                e.profile,
                e.core,
                e.q,
                if e.fq.is_empty() {
                    String::new()
                } else {
                    format!("fq={}", e.fq.join(" & "))
                }
            );
            let style = if idx == selected {
                theme.selected_style()
            } else {
                Style::default().fg(theme.fg)
            };
            ListItem::new(Line::from(Span::styled(text, style)))
        })
        .collect();

    let title = if favorites_only {
        t.history_title_fav
    } else {
        t.history_title_all
    };
    let block = Block::default()
        .title(title)
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme.accent));

    if items.is_empty() {
        frame.render_widget(
            Paragraph::new(t.history_empty).block(block),
            popup,
        );
    } else {
        frame.render_widget(List::new(items).block(block), popup);
    }
}

fn render_confirm_modal(
    frame: &mut Frame,
    area: Rect,
    app: &App,
    action_label: &str,
    core: &str,
) {
    let popup = centered_rect(50, 26, area);
    frame.render_widget(Clear, popup);
    let theme = &app.theme;
    let t = app.t();

    let lines = vec![
        Line::from(""),
        Line::from(Span::styled(
            format!(" {} '{}' -> '{}'?", t.confirm_question, action_label, core),
            Style::default()
                .fg(theme.warning)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(Span::styled(
            t.confirm_keys,
            Style::default().fg(theme.fg),
        )),
    ];
    let block = Block::default()
        .title(t.confirm_title)
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme.warning));
    frame.render_widget(Paragraph::new(lines).block(block), popup);
}

fn render_doc_modal(
    frame: &mut Frame,
    area: Rect,
    app: &App,
    title: &str,
    doc: &serde_json::Value,
    scroll: u16,
) {
    let popup = centered_rect(82, 82, area);
    frame.render_widget(Clear, popup);
    let theme = &app.theme;
    let t = app.t();

    let lines = highlight_json_lines(doc, theme, "");
    let block = Block::default()
        .title(format!(" {} ({}) ", title, t.doc_viewer_keys))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme.accent));
    let p = Paragraph::new(lines).block(block).scroll((scroll, 0));
    frame.render_widget(p, popup);
}

#[allow(clippy::too_many_arguments)]
fn render_export_modal(
    frame: &mut Frame,
    area: Rect,
    app: &App,
    path: &crate::ui::components::TextInput,
    as_csv: bool,
    full_dataset: bool,
    batch_size: &crate::ui::components::TextInput,
    delay_ms: &crate::ui::components::TextInput,
    focused_field: usize,
) {
    let popup = centered_rect(66, 38, area);
    frame.render_widget(Clear, popup);
    let theme = &app.theme;
    let t = app.t();

    let format_str = if as_csv { "CSV" } else { "JSON" };
    let total_docs = app
        .query
        .result
        .as_ref()
        .map(|r| r.num_found)
        .unwrap_or(0);
    let scope_str = if full_dataset {
        format!("{} ({} docs)", t.export_scope_full, total_docs)
    } else {
        t.export_scope_page.to_string()
    };

    let mut lines = vec![
        Line::from(vec![
            Span::styled(t.export_format, Style::default().fg(theme.muted)),
            Span::styled(
                format_str,
                Style::default()
                    .fg(theme.accent)
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(vec![
            Span::styled(t.export_scope, Style::default().fg(theme.muted)),
            Span::styled(
                scope_str,
                Style::default()
                    .fg(if full_dataset {
                        theme.warning
                    } else {
                        theme.success
                    })
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(""),
        Line::from({
            let prefix = if focused_field == 0 { "▸" } else { " " };
            let mut s = vec![Span::styled(
                format!("{}{}", prefix, t.export_file.trim_start()),
                Style::default().fg(if focused_field == 0 {
                    theme.accent
                } else {
                    theme.muted
                }),
            )];
            s.extend(
                path.render_line(focused_field == 0, "output.json", theme.fg, theme.muted)
                    .spans,
            );
            s
        }),
    ];

    if full_dataset {
        lines.push(Line::from({
            let prefix = if focused_field == 1 { "▸" } else { " " };
            let mut s = vec![Span::styled(
                format!("{}{}", prefix, t.export_batch.trim_start()),
                Style::default().fg(if focused_field == 1 {
                    theme.accent
                } else {
                    theme.muted
                }),
            )];
            s.extend(
                batch_size
                    .render_line(focused_field == 1, "500", theme.fg, theme.muted)
                    .spans,
            );
            s
        }));
        lines.push(Line::from({
            let prefix = if focused_field == 2 { "▸" } else { " " };
            let mut s = vec![Span::styled(
                format!("{}{}", prefix, t.export_delay.trim_start()),
                Style::default().fg(if focused_field == 2 {
                    theme.accent
                } else {
                    theme.muted
                }),
            )];
            s.extend(
                delay_ms
                    .render_line(focused_field == 2, "50", theme.fg, theme.muted)
                    .spans,
            );
            s
        }));
    }

    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        t.export_keys,
        Style::default().fg(theme.muted),
    )));

    let block = Block::default()
        .title(t.export_title)
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme.accent));
    frame.render_widget(Paragraph::new(lines).block(block), popup);
}
