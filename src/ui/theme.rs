use crate::config::EnvKind;
use ratatui::style::{Color, Modifier, Style};

#[derive(Debug, Clone)]
pub struct Theme {
    pub name: &'static str,
    pub bg: Color,
    pub fg: Color,
    pub muted: Color,
    pub border: Color,
    pub border_focused: Color,
    pub accent: Color,
    pub accent_secondary: Color,
    pub highlight_bg: Color,
    pub highlight_fg: Color,
    pub success: Color,
    pub warning: Color,
    pub error: Color,
    pub json_key: Color,
    pub json_string: Color,
    pub json_number: Color,
    pub json_bool: Color,
    pub json_null: Color,
    pub header_bg: Color,
    pub status_bg: Color,
}

impl Theme {
    pub fn by_name(name: &str) -> Self {
        match name.to_lowercase().as_str() {
            "light" => Self::light(),
            "catppuccin" => Self::catppuccin(),
            _ => Self::dark(),
        }
    }

    pub fn dark() -> Self {
        Self {
            name: "dark",
            bg: Color::Reset,
            fg: Color::Rgb(226, 232, 240),
            muted: Color::Rgb(148, 163, 184),
            border: Color::Rgb(71, 85, 105),
            border_focused: Color::Rgb(56, 189, 248),
            accent: Color::Rgb(56, 189, 248),
            accent_secondary: Color::Rgb(192, 132, 252),
            highlight_bg: Color::Rgb(30, 58, 95),
            highlight_fg: Color::Rgb(248, 250, 252),
            success: Color::Rgb(74, 222, 128),
            warning: Color::Rgb(250, 204, 21),
            error: Color::Rgb(248, 113, 113),
            json_key: Color::Rgb(125, 211, 252),
            json_string: Color::Rgb(134, 239, 172),
            json_number: Color::Rgb(253, 186, 116),
            json_bool: Color::Rgb(216, 180, 254),
            json_null: Color::Rgb(148, 163, 184),
            header_bg: Color::Rgb(15, 23, 42),
            status_bg: Color::Rgb(15, 23, 42),
        }
    }

    pub fn light() -> Self {
        Self {
            name: "light",
            bg: Color::Reset,
            fg: Color::Rgb(15, 23, 42),
            muted: Color::Rgb(100, 116, 139),
            border: Color::Rgb(148, 163, 184),
            border_focused: Color::Rgb(2, 132, 199),
            accent: Color::Rgb(2, 132, 199),
            accent_secondary: Color::Rgb(126, 34, 206),
            highlight_bg: Color::Rgb(224, 242, 254),
            highlight_fg: Color::Rgb(15, 23, 42),
            success: Color::Rgb(21, 128, 61),
            warning: Color::Rgb(180, 83, 9),
            error: Color::Rgb(185, 28, 28),
            json_key: Color::Rgb(3, 105, 161),
            json_string: Color::Rgb(21, 128, 61),
            json_number: Color::Rgb(194, 65, 12),
            json_bool: Color::Rgb(126, 34, 206),
            json_null: Color::Rgb(100, 116, 139),
            header_bg: Color::Rgb(241, 245, 249),
            status_bg: Color::Rgb(241, 245, 249),
        }
    }

    pub fn catppuccin() -> Self {
        Self {
            name: "catppuccin",
            bg: Color::Reset,
            fg: Color::Rgb(205, 214, 244),
            muted: Color::Rgb(147, 153, 178),
            border: Color::Rgb(88, 91, 112),
            border_focused: Color::Rgb(137, 180, 250),
            accent: Color::Rgb(137, 180, 250),
            accent_secondary: Color::Rgb(203, 166, 247),
            highlight_bg: Color::Rgb(49, 50, 68),
            highlight_fg: Color::Rgb(205, 214, 244),
            success: Color::Rgb(166, 227, 161),
            warning: Color::Rgb(249, 226, 175),
            error: Color::Rgb(243, 139, 168),
            json_key: Color::Rgb(137, 220, 235),
            json_string: Color::Rgb(166, 227, 161),
            json_number: Color::Rgb(250, 179, 135),
            json_bool: Color::Rgb(203, 166, 247),
            json_null: Color::Rgb(127, 132, 156),
            header_bg: Color::Rgb(24, 24, 37),
            status_bg: Color::Rgb(24, 24, 37),
        }
    }

    pub fn next_theme_name(current: &str) -> &'static str {
        match current {
            "dark" => "catppuccin",
            "catppuccin" => "light",
            _ => "dark",
        }
    }

    pub fn env_badge_style(&self, env: EnvKind) -> Style {
        match env {
            EnvKind::Prod => Style::default()
                .fg(Color::White)
                .bg(Color::Rgb(220, 38, 38))
                .add_modifier(Modifier::BOLD),
            EnvKind::Staging => Style::default()
                .fg(Color::Black)
                .bg(Color::Rgb(234, 179, 8))
                .add_modifier(Modifier::BOLD),
            EnvKind::Dev => Style::default()
                .fg(Color::Black)
                .bg(Color::Rgb(34, 197, 94))
                .add_modifier(Modifier::BOLD),
        }
    }

    pub fn border_style(&self, focused: bool) -> Style {
        if focused {
            Style::default().fg(self.border_focused)
        } else {
            Style::default().fg(self.border)
        }
    }

    pub fn selected_style(&self) -> Style {
        Style::default()
            .bg(self.highlight_bg)
            .fg(self.highlight_fg)
            .add_modifier(Modifier::BOLD)
    }
}
