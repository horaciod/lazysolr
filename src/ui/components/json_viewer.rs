use crate::ui::theme::Theme;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use serde_json::Value;

/// Formats a `serde_json::Value` into syntax-highlighted `Line`s for fast rendering.
pub fn highlight_json_lines(value: &Value, theme: &Theme, search: &str) -> Vec<Line<'static>> {
    let pretty = serde_json::to_string_pretty(value).unwrap_or_else(|_| value.to_string());
    let search_lower = search.to_lowercase();
    let has_search = !search_lower.is_empty();

    pretty
        .lines()
        .map(|raw_line| {
            let line_spans = tokenize_json_line(raw_line, theme);
            if has_search && raw_line.to_lowercase().contains(&search_lower) {
                Line::from(vec![
                    Span::styled(
                        "▸ ",
                        Style::default()
                            .fg(theme.warning)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(
                        raw_line.to_string(),
                        Style::default()
                            .bg(Color::Rgb(113, 63, 18))
                            .fg(Color::White),
                    ),
                ])
            } else {
                Line::from(line_spans)
            }
        })
        .collect()
}

fn tokenize_json_line(line: &str, theme: &Theme) -> Vec<Span<'static>> {
    let trimmed = line.trim_start();
    let indent_len = line.len() - trimmed.len();
    let indent = &line[..indent_len];

    let mut spans = Vec::new();
    if !indent.is_empty() {
        spans.push(Span::raw(indent.to_string()));
    }

    // Check if `"key": value`
    if trimmed.starts_with('"') {
        if let Some(colon_pos) = find_key_colon(trimmed) {
            let key_part = &trimmed[..colon_pos];
            let rest = &trimmed[colon_pos + 1..];
            spans.push(Span::styled(
                key_part.to_string(),
                Style::default().fg(theme.json_key),
            ));
            spans.push(Span::styled(":", Style::default().fg(theme.muted)));
            spans.extend(style_json_value(rest, theme));
            return spans;
        }
    }

    spans.extend(style_json_value(trimmed, theme));
    spans
}

fn find_key_colon(s: &str) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut escaped = false;
    for (i, &b) in bytes.iter().enumerate().skip(1) {
        if escaped {
            escaped = false;
            continue;
        }
        if b == b'\\' {
            escaped = true;
            continue;
        }
        if b == b'"' {
            let after = &s[i + 1..];
            if after.starts_with(':') {
                return Some(i + 1);
            }
            return None;
        }
    }
    None
}

fn style_json_value(val: &str, theme: &Theme) -> Vec<Span<'static>> {
    let trimmed = val.trim_start();
    let leading_ws = &val[..val.len() - trimmed.len()];
    let mut spans = Vec::new();
    if !leading_ws.is_empty() {
        spans.push(Span::raw(leading_ws.to_string()));
    }

    let (core, trailing_comma) = if let Some(stripped) = trimmed.strip_suffix(',') {
        (stripped, true)
    } else {
        (trimmed, false)
    };

    let style = if core.starts_with('"') {
        Style::default().fg(theme.json_string)
    } else if core == "true" || core == "false" {
        Style::default().fg(theme.json_bool)
    } else if core == "null" {
        Style::default().fg(theme.json_null)
    } else if core.starts_with('{')
        || core.starts_with('}')
        || core.starts_with('[')
        || core.starts_with(']')
    {
        Style::default().fg(theme.muted)
    } else if core
        .chars()
        .next()
        .map(|c| c.is_ascii_digit() || c == '-')
        .unwrap_or(false)
    {
        Style::default().fg(theme.json_number)
    } else {
        Style::default().fg(theme.fg)
    };

    spans.push(Span::styled(core.to_string(), style));
    if trailing_comma {
        spans.push(Span::styled(",", Style::default().fg(theme.muted)));
    }
    spans
}

/// Highlights XML / config text lines for the Files view.
pub fn highlight_xml_lines(content: &str, theme: &Theme, search: &str) -> Vec<Line<'static>> {
    let search_lower = search.to_lowercase();
    let has_search = !search_lower.is_empty();

    content
        .lines()
        .enumerate()
        .map(|(idx, raw)| {
            let line_no = Span::styled(
                format!("{:>4} │ ", idx + 1),
                Style::default().fg(theme.muted),
            );
            let trimmed = raw.trim_start();
            let style = if has_search && raw.to_lowercase().contains(&search_lower) {
                Style::default()
                    .bg(Color::Rgb(113, 63, 18))
                    .fg(Color::White)
            } else if trimmed.starts_with("<!--") || trimmed.starts_with('#') {
                Style::default().fg(theme.muted)
            } else if trimmed.starts_with('<') {
                Style::default().fg(theme.json_key)
            } else {
                Style::default().fg(theme.fg)
            };
            Line::from(vec![line_no, Span::styled(raw.to_string(), style)])
        })
        .collect()
}
