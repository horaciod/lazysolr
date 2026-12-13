use crate::app::App;
use crate::solr::format_bytes;
use crate::state::{FocusPane, OverviewSubTab};
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Cell, Gauge, List, ListItem, Paragraph, Row, Table};
use ratatui::Frame;

pub fn render(frame: &mut Frame, area: Rect, app: &App) {
    let theme = &app.theme;
    let t = app.t();
    let st = &app.overview;
    let focused = app.focus == FocusPane::Main;

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(8)])
        .split(area);

    // Admin actions bar
    let ro = app.active_profile().read_only;
    let action_style = if ro {
        Style::default().fg(theme.muted)
    } else {
        Style::default()
            .fg(theme.warning)
            .add_modifier(Modifier::BOLD)
    };
    let bar_line = Line::from(vec![
        Span::styled(
            format!(
                " {}: [{}] (m)  │  {}: ",
                t.overview_view_lbl,
                match st.sub_tab {
                    OverviewSubTab::Metrics => t.overview_metrics,
                    OverviewSubTab::Logs => t.overview_logs,
                },
                t.overview_actions_lbl
            ),
            Style::default().fg(theme.accent),
        ),
        Span::styled("[P] Ping  ", Style::default().fg(theme.success)),
        Span::styled("[R] Reload  ", action_style),
        Span::styled("[C] Commit  ", action_style),
        Span::styled("[O] Optimize", action_style),
        if ro {
            Span::styled(t.overview_ro_active, Style::default().fg(theme.error))
        } else {
            Span::raw("")
        },
    ]);
    let bar_block = Block::default()
        .title(t.overview_title)
        .borders(Borders::ALL)
        .border_style(theme.border_style(focused));
    frame.render_widget(Paragraph::new(bar_line).block(bar_block), chunks[0]);

    match st.sub_tab {
        OverviewSubTab::Metrics => render_metrics(frame, chunks[1], app),
        OverviewSubTab::Logs => render_logs(frame, chunks[1], app),
    }
}

fn render_metrics(frame: &mut Frame, area: Rect, app: &App) {
    let theme = &app.theme;
    let t = app.t();
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Length(8),
            Constraint::Min(6),
        ])
        .split(area);

    // JVM Heap Gauge
    let (pct, label) = if let Some(sys) = &app.system_info {
        let p = sys.jvm_used_pct.clamp(0.0, 100.0) as u16;
        let lbl = format!(
            "JVM Heap: {} / {} ({:.1}%) — {}",
            format_bytes(sys.jvm_used_bytes),
            format_bytes(sys.jvm_max_bytes),
            sys.jvm_used_pct,
            sys.jvm_name
        );
        (p, lbl)
    } else {
        (0, t.jvm_no_data.to_string())
    };

    let gauge_color = if pct > 85 {
        theme.error
    } else if pct > 65 {
        theme.warning
    } else {
        theme.success
    };
    let gauge = Gauge::default()
        .block(
            Block::default()
                .title(t.jvm_memory_title)
                .borders(Borders::ALL)
                .border_style(theme.border_style(false)),
        )
        .gauge_style(Style::default().fg(gauge_color))
        .percent(pct)
        .label(label);
    frame.render_widget(gauge, rows[0]);

    // System & Core info split
    let info_cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(rows[1]);

    let sys_lines = if let Some(sys) = &app.system_info {
        vec![
            Line::from(format!(" Solr Version  : {}", sys.solr_version)),
            Line::from(format!(" Lucene Version: {}", sys.lucene_version)),
            Line::from(format!(" Modo          : {}", sys.mode.label())),
            Line::from(format!(" SO / CPUs     : {} ({} cores)", sys.os_name, sys.processors)),
            Line::from(format!(" System Load   : {:.2}", sys.system_load)),
        ]
    } else {
        vec![Line::from(t.no_node_info)]
    };
    frame.render_widget(
        Paragraph::new(sys_lines).block(
            Block::default()
                .title(t.solr_node_title)
                .borders(Borders::ALL)
                .border_style(theme.border_style(false)),
        ),
        info_cols[0],
    );

    let core_lines = if let Some(c) = app.active_core_summary() {
        let del_pct = if c.max_doc > 0 {
            (c.deleted_docs as f64 / c.max_doc as f64) * 100.0
        } else {
            0.0
        };
        vec![
            Line::from(format!(" Core/Col    : {}", c.name)),
            Line::from(format!(" numDocs     : {}", c.num_docs)),
            Line::from(format!(" maxDoc      : {}", c.max_doc)),
            Line::from(format!(" deletedDocs : {} ({:.1}%)", c.deleted_docs, del_pct)),
            Line::from(format!(" {:<12}: {}", t.size_lbl, c.size_human)),
        ]
    } else {
        vec![Line::from(t.select_core_stats)]
    };
    frame.render_widget(
        Paragraph::new(core_lines).block(
            Block::default()
                .title(t.core_stats_title)
                .borders(Borders::ALL)
                .border_style(theme.border_style(false)),
        ),
        info_cols[1],
    );

    // Cache metrics table
    let cache_block = Block::default()
        .title(t.caches_title)
        .borders(Borders::ALL)
        .border_style(theme.border_style(false));

    if app.overview.caches.is_empty() {
        frame.render_widget(
            Paragraph::new(Span::styled(
                t.no_caches,
                Style::default().fg(theme.muted),
            ))
            .block(cache_block),
            rows[2],
        );
    } else {
        let header = Row::new(vec!["Cache", "Lookups", "Hits", "Hit Ratio", "Size", "Evictions"])
            .style(
                Style::default()
                    .fg(theme.accent)
                    .add_modifier(Modifier::BOLD),
            );
        let table_rows: Vec<Row> = app
            .overview
            .caches
            .iter()
            .map(|c| {
                Row::new(vec![
                    Cell::from(c.name.clone()),
                    Cell::from(c.lookups.to_string()),
                    Cell::from(c.hits.to_string()),
                    Cell::from(format!("{:.1}%", c.hit_ratio * 100.0)),
                    Cell::from(c.size.to_string()),
                    Cell::from(c.evictions.to_string()),
                ])
            })
            .collect();
        let widths = [
            Constraint::Percentage(32),
            Constraint::Percentage(14),
            Constraint::Percentage(14),
            Constraint::Percentage(14),
            Constraint::Percentage(13),
            Constraint::Percentage(13),
        ];
        frame.render_widget(
            Table::new(table_rows, widths)
                .header(header)
                .block(cache_block),
            rows[2],
        );
    }
}

fn render_logs(frame: &mut Frame, area: Rect, app: &App) {
    let theme = &app.theme;
    let t = app.t();
    let logs = app.overview.filtered_logs();
    let block = Block::default()
        .title(format!(
            " {} ({}) [{} (f)] ",
            t.logs_title,
            logs.len(),
            app.overview.log_filter.label()
        ))
        .borders(Borders::ALL)
        .border_style(theme.border_style(false));

    if logs.is_empty() {
        frame.render_widget(
            Paragraph::new(Span::styled(
                t.logs_empty,
                Style::default().fg(theme.muted),
            ))
            .block(block),
            area,
        );
        return;
    }

    let items: Vec<ListItem> = logs
        .iter()
        .enumerate()
        .skip(app.overview.log_selected.saturating_sub(3))
        .take(area.height as usize)
        .map(|(idx, l)| {
            let lvl_color = if l.level.contains("ERROR") || l.level.contains("FATAL") {
                theme.error
            } else if l.level.contains("WARN") {
                theme.warning
            } else {
                theme.success
            };
            let is_sel = idx == app.overview.log_selected;
            let msg_style = if is_sel {
                theme.selected_style()
            } else {
                Style::default().fg(theme.fg)
            };
            ListItem::new(Line::from(vec![
                Span::styled(format!("{} ", l.time), Style::default().fg(theme.muted)),
                Span::styled(
                    format!("{:<5} ", l.level),
                    Style::default().fg(lvl_color).add_modifier(Modifier::BOLD),
                ),
                Span::styled(l.message.replace('\n', " "), msg_style),
            ]))
        })
        .collect();

    frame.render_widget(List::new(items).block(block), area);
}
