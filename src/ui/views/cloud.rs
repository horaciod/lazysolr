use crate::app::App;
use crate::state::{CloudSubTab, FocusPane};
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, Paragraph, Wrap};
use ratatui::Frame;

pub fn render(frame: &mut Frame, area: Rect, app: &App) {
    let theme = &app.theme;
    let t = app.t();
    let st = &app.cloud;
    let focused = app.focus == FocusPane::Main;

    if st.sub_tab == CloudSubTab::ZooKeeper {
        render_zookeeper(frame, area, app, focused);
        return;
    }

    let block = Block::default()
        .title(t.cloud_title)
        .borders(Borders::ALL)
        .border_style(theme.border_style(focused));

    if st.loading {
        frame.render_widget(
            Paragraph::new(format!(" {} {}", app.spinner_char(), t.cloud_loading)).block(block),
            area,
        );
        return;
    }
    if let Some(err) = &st.error {
        frame.render_widget(
            Paragraph::new(vec![
                Line::from(Span::styled(
                    format!("{}: {}", t.cloud_err_prefix, err),
                    Style::default().fg(theme.warning),
                )),
                Line::from(Span::styled(
                    t.cloud_standalone_note,
                    Style::default().fg(theme.muted),
                )),
            ])
            .block(block)
            .wrap(Wrap { trim: false }),
            area,
        );
        return;
    }

    let Some(cluster) = &st.cluster else {
        frame.render_widget(
            Paragraph::new(t.cloud_refresh_hint).block(block),
            area,
        );
        return;
    };

    let mut lines: Vec<Line<'static>> = vec![Line::from(vec![
        Span::styled(
            format!("Live Nodes ({}): ", cluster.live_nodes.len()),
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(cluster.live_nodes.join(", "), Style::default().fg(theme.success)),
    ])];
    lines.push(Line::from(""));

    for col in &cluster.collections {
        lines.push(Line::from(vec![
            Span::styled(
                format!("▾ Collection: {} ", col.name),
                Style::default()
                    .fg(theme.accent)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!(
                    "(config: {}, rf: {})",
                    col.config_name, col.replication_factor
                ),
                Style::default().fg(theme.muted),
            ),
        ]));
        for shard in &col.shards {
            let sh_color = if shard.state == "active" {
                theme.success
            } else {
                theme.warning
            };
            lines.push(Line::from(vec![
                Span::raw("   ├─ "),
                Span::styled(shard.name.clone(), Style::default().fg(theme.fg).add_modifier(Modifier::BOLD)),
                Span::styled(format!(" [{}]", shard.state), Style::default().fg(sh_color)),
                Span::styled(format!(" range: {}", shard.range), Style::default().fg(theme.muted)),
            ]));
            for rep in &shard.replicas {
                let (dot, color) = match rep.state.as_str() {
                    "active" => ("●", theme.success),
                    "recovering" => ("◐", theme.warning),
                    _ => ("○", theme.error),
                };
                let leader_tag = if rep.is_leader { " ★ LEADER" } else { "" };
                lines.push(Line::from(vec![
                    Span::raw("   │    "),
                    Span::styled(format!("{} ", dot), Style::default().fg(color)),
                    Span::styled(rep.name.clone(), Style::default().fg(theme.fg)),
                    Span::styled(
                        format!(" ({}) @ {}", rep.replica_type, rep.node_name),
                        Style::default().fg(theme.muted),
                    ),
                    Span::styled(
                        leader_tag.to_string(),
                        Style::default()
                            .fg(theme.warning)
                            .add_modifier(Modifier::BOLD),
                    ),
                ]));
            }
        }
        lines.push(Line::from(""));
    }

    frame.render_widget(
        Paragraph::new(lines)
            .block(block)
            .scroll((st.scroll, 0)),
        area,
    );
}

fn render_zookeeper(frame: &mut Frame, area: Rect, app: &App, focused: bool) {
    let theme = &app.theme;
    let t = app.t();
    let st = &app.cloud;

    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(36), Constraint::Percentage(64)])
        .split(area);

    let path = st
        .zk_node
        .as_ref()
        .map(|n| n.path.as_str())
        .unwrap_or("/");
    let left_block = Block::default()
        .title(format!(" ZooKeeper: {} ({}) ", path, t.zk_title_suffix))
        .borders(Borders::ALL)
        .border_style(theme.border_style(focused));

    let items: Vec<ListItem> = match &st.zk_node {
        Some(node) if !node.children.is_empty() => node
            .children
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let style = if i == st.zk_selected_child {
                    theme.selected_style()
                } else {
                    Style::default().fg(theme.fg)
                };
                ListItem::new(Line::from(Span::styled(format!("▸ {}", c), style)))
            })
            .collect(),
        _ => vec![ListItem::new(Span::styled(
            t.zk_no_children,
            Style::default().fg(theme.muted),
        ))],
    };
    frame.render_widget(List::new(items).block(left_block), chunks[0]);

    let right_block = Block::default()
        .title(t.zk_data_title)
        .borders(Borders::ALL)
        .border_style(theme.border_style(false));
    let data = st
        .zk_node
        .as_ref()
        .map(|n| n.data.as_str())
        .unwrap_or("");
    frame.render_widget(
        Paragraph::new(if data.is_empty() { t.zk_empty } else { data })
            .block(right_block)
            .scroll((st.zk_data_scroll, 0))
            .wrap(Wrap { trim: false }),
        chunks[1],
    );
}
