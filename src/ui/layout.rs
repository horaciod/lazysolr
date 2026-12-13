use crate::app::App;
use crate::state::{ActiveTab, FocusPane, QueryFocus};
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, Paragraph};
use ratatui::Frame;

pub fn render_header(frame: &mut Frame, area: Rect, app: &App) {
    let theme = &app.theme;
    let t = app.t();
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Length(1)])
        .split(area);

    let profile = app.active_profile();
    let badge_style = theme.env_badge_style(profile.env);

    let status_span = if app.connecting {
        Span::styled(
            format!(" {} {} ", app.spinner_char(), t.connecting),
            Style::default().fg(theme.warning),
        )
    } else if app.connected {
        let ms = app.latency_ms.map(|m| format!("{}ms", m)).unwrap_or_default();
        Span::styled(
            format!(" ● {} ", ms),
            Style::default()
                .fg(theme.success)
                .add_modifier(Modifier::BOLD),
        )
    } else {
        Span::styled(
            format!(" ○ {} ", t.disconnected),
            Style::default()
                .fg(theme.error)
                .add_modifier(Modifier::BOLD),
        )
    };

    let version_info = app
        .system_info
        .as_ref()
        .map(|s| format!("Solr {} ({})", s.solr_version, s.mode.label()))
        .unwrap_or_else(|| profile.display_endpoint());

    let core_info = match app.active_core_summary() {
        Some(c) if c.num_docs > 0 => format!("Core: {} ({} docs)", c.name, format_count(c.num_docs)),
        Some(c) => format!("Core: {}", c.name),
        None => app
            .active_core
            .as_deref()
            .map(|c| format!("Core: {}", c))
            .unwrap_or_else(|| t.no_core.to_string()),
    };

    let mut top_spans = vec![
        Span::styled(
            " lazysolr ",
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(format!(" {} ", profile.env.label()), badge_style),
        Span::raw(" "),
        Span::styled(
            profile.name.clone(),
            Style::default().fg(theme.fg).add_modifier(Modifier::BOLD),
        ),
        status_span,
        Span::styled("│ ", Style::default().fg(theme.muted)),
        Span::styled(version_info, Style::default().fg(theme.muted)),
        Span::styled(" │ ", Style::default().fg(theme.muted)),
        Span::styled(core_info, Style::default().fg(theme.accent_secondary)),
    ];

    if profile.read_only {
        top_spans.push(Span::styled(
            " [RO]",
            Style::default()
                .fg(theme.warning)
                .add_modifier(Modifier::BOLD),
        ));
    }

    let top_bar = Paragraph::new(Line::from(top_spans))
        .style(Style::default().bg(theme.header_bg));
    frame.render_widget(top_bar, chunks[0]);

    // Tabs row
    let mut tab_spans = Vec::new();
    for tab in ActiveTab::ALL {
        let active = *tab == app.active_tab;
        let style = if active {
            Style::default()
                .fg(theme.highlight_fg)
                .bg(theme.highlight_bg)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme.muted)
        };
        tab_spans.push(Span::styled(format!(" {} ", tab.label()), style));
        tab_spans.push(Span::raw(" "));
    }
    tab_spans.push(Span::styled(
        format!("{} [{}]", t.header_help_conn, app.lang.code()),
        Style::default().fg(theme.muted),
    ));

    let tabs_bar = Paragraph::new(Line::from(tab_spans))
        .style(Style::default().bg(theme.header_bg));
    frame.render_widget(tabs_bar, chunks[1]);
}

pub fn render_sidebar(frame: &mut Frame, area: Rect, app: &App) {
    let theme = &app.theme;
    let t = app.t();
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(38), Constraint::Percentage(62)])
        .split(area);

    // Profiles list
    let profiles_focused = app.focus == FocusPane::SidebarProfiles;
    let profile_items: Vec<ListItem> = app
        .config
        .profiles
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let is_active = i == app.active_profile_idx;
            let dot = if is_active && app.connected {
                Span::styled("● ", Style::default().fg(theme.success))
            } else if is_active {
                Span::styled("◐ ", Style::default().fg(theme.warning))
            } else {
                Span::styled("○ ", Style::default().fg(theme.muted))
            };
            let badge = Span::styled(
                format!("[{}]", p.env.label()),
                Style::default().fg(match p.env {
                    crate::config::EnvKind::Prod => theme.error,
                    crate::config::EnvKind::Staging => theme.warning,
                    crate::config::EnvKind::Dev => theme.success,
                }),
            );
            let name_style = if is_active {
                theme.selected_style()
            } else {
                Style::default().fg(theme.fg)
            };
            ListItem::new(Line::from(vec![
                dot,
                Span::styled(p.name.clone(), name_style),
                Span::raw(" "),
                badge,
            ]))
        })
        .collect();

    let profiles_block = Block::default()
        .title(t.engines_title)
        .borders(Borders::ALL)
        .border_style(theme.border_style(profiles_focused));
    frame.render_widget(List::new(profile_items).block(profiles_block), chunks[0]);

    // Cores / Collections list
    let cores_focused = app.focus == FocusPane::SidebarCores;
    let cores_title = if app.filtering_cores || !app.core_filter.value.is_empty() {
        format!(" {} [/{}] ", t.cores_title, app.core_filter.value)
    } else {
        format!(" {} ({}) [/] ", t.cores_title, app.cores.len())
    };

    let filtered = app.filtered_cores();
    let core_items: Vec<ListItem> = if filtered.is_empty() {
        vec![ListItem::new(Span::styled(
            if app.connecting {
                t.loading
            } else {
                t.no_cores
            },
            Style::default().fg(theme.muted),
        ))]
    } else {
        filtered
            .iter()
            .enumerate()
            .map(|(idx, (_, core))| {
                let is_active = app.active_core.as_deref() == Some(core.name.as_str());
                let is_sel = cores_focused && idx == app.selected_core_idx;
                let prefix = if is_active { "▸ " } else { "  " };
                let docs = if core.num_docs > 0 {
                    format!(" ({})", format_count(core.num_docs))
                } else {
                    String::new()
                };
                let style = if is_sel {
                    theme.selected_style()
                } else if is_active {
                    Style::default()
                        .fg(theme.accent)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(theme.fg)
                };
                ListItem::new(Line::from(vec![
                    Span::styled(format!("{}{}", prefix, core.name), style),
                    Span::styled(docs, Style::default().fg(theme.muted)),
                ]))
            })
            .collect()
    };

    let cores_block = Block::default()
        .title(cores_title)
        .borders(Borders::ALL)
        .border_style(theme.border_style(cores_focused));
    frame.render_widget(List::new(core_items).block(cores_block), chunks[1]);
}

pub fn render_footer(frame: &mut Frame, area: Rect, app: &App) {
    let theme = &app.theme;
    let text = if let Some(toast) = &app.toast {
        let style = if toast.is_error {
            Style::default()
                .fg(theme.error)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default()
                .fg(theme.success)
                .add_modifier(Modifier::BOLD)
        };
        Line::from(Span::styled(format!(" {} ", toast.message), style))
    } else {
        let busy = if let Some((exported, total)) = app.exporting {
            format!(" {} Export: {}/{} │ ", app.spinner_char(), exported, total)
        } else if app.is_busy() {
            format!(" {} {} │ ", app.spinner_char(), app.t().loading_footer)
        } else {
            " ".to_string()
        };
        let hints = contextual_hints(app);
        Line::from(vec![
            Span::styled(busy, Style::default().fg(theme.warning)),
            Span::styled(hints, Style::default().fg(theme.muted)),
        ])
    };

    let bar = Paragraph::new(text).style(Style::default().bg(theme.status_bg));
    frame.render_widget(bar, area);
}

fn contextual_hints(app: &App) -> &'static str {
    let t = app.t();
    if app.is_text_editing() {
        return t.hint_editing;
    }
    match app.focus {
        FocusPane::SidebarProfiles => t.hint_sidebar_profiles,
        FocusPane::SidebarCores => t.hint_sidebar_cores,
        FocusPane::Main => match app.active_tab {
            ActiveTab::Query => match app.query.focus {
                QueryFocus::Params => t.hint_query_params,
                QueryFocus::Results => t.hint_query_results,
            },
            ActiveTab::Schema => t.hint_schema,
            ActiveTab::Files => t.hint_files,
            ActiveTab::Overview => t.hint_overview,
            ActiveTab::Cloud => t.hint_cloud,
            ActiveTab::Analysis => t.hint_analysis,
        },
    }
}

pub fn format_count(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.2}M", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.1}K", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}
