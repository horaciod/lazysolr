use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};

/// Lightweight, UTF-8 safe single-line text input widget with cursor navigation.
#[derive(Debug, Clone, Default)]
pub struct TextInput {
    pub value: String,
    /// Cursor position in character indices (not bytes).
    pub cursor: usize,
    pub masked: bool,
}

impl TextInput {
    pub fn new(initial: impl Into<String>) -> Self {
        let value = initial.into();
        let cursor = value.chars().count();
        Self {
            value,
            cursor,
            masked: false,
        }
    }

    pub fn masked(initial: impl Into<String>) -> Self {
        let mut s = Self::new(initial);
        s.masked = true;
        s
    }

    pub fn set(&mut self, val: impl Into<String>) {
        self.value = val.into();
        self.cursor = self.value.chars().count();
    }

    pub fn clear(&mut self) {
        self.value.clear();
        self.cursor = 0;
    }

    fn byte_index(&self, char_idx: usize) -> usize {
        self.value
            .char_indices()
            .nth(char_idx)
            .map(|(i, _)| i)
            .unwrap_or_else(|| self.value.len())
    }

    /// Handles a key event. Returns `true` if the value changed.
    pub fn handle_key(&mut self, key: KeyEvent) -> bool {
        let len = self.value.chars().count();
        match (key.code, key.modifiers) {
            (KeyCode::Char('a'), KeyModifiers::CONTROL) | (KeyCode::Home, _) => {
                self.cursor = 0;
                false
            }
            (KeyCode::Char('e'), KeyModifiers::CONTROL) | (KeyCode::End, _) => {
                self.cursor = len;
                false
            }
            (KeyCode::Char('u'), KeyModifiers::CONTROL) => {
                let idx = self.byte_index(self.cursor);
                self.value.drain(..idx);
                self.cursor = 0;
                true
            }
            (KeyCode::Char('w'), KeyModifiers::CONTROL) => {
                if self.cursor == 0 {
                    return false;
                }
                let mut new_cur = self.cursor;
                let chars: Vec<char> = self.value.chars().collect();
                while new_cur > 0 && chars[new_cur - 1].is_whitespace() {
                    new_cur -= 1;
                }
                while new_cur > 0 && !chars[new_cur - 1].is_whitespace() {
                    new_cur -= 1;
                }
                let start = self.byte_index(new_cur);
                let end = self.byte_index(self.cursor);
                self.value.drain(start..end);
                self.cursor = new_cur;
                true
            }
            (KeyCode::Left, _) => {
                if self.cursor > 0 {
                    self.cursor -= 1;
                }
                false
            }
            (KeyCode::Right, _) => {
                if self.cursor < len {
                    self.cursor += 1;
                }
                false
            }
            (KeyCode::Backspace, _) => {
                if self.cursor > 0 {
                    let start = self.byte_index(self.cursor - 1);
                    let end = self.byte_index(self.cursor);
                    self.value.drain(start..end);
                    self.cursor -= 1;
                    return true;
                }
                false
            }
            (KeyCode::Delete, _) => {
                if self.cursor < len {
                    let start = self.byte_index(self.cursor);
                    let end = self.byte_index(self.cursor + 1);
                    self.value.drain(start..end);
                    return true;
                }
                false
            }
            (KeyCode::Char(c), KeyModifiers::NONE | KeyModifiers::SHIFT) => {
                let idx = self.byte_index(self.cursor);
                self.value.insert(idx, c);
                self.cursor += 1;
                true
            }
            _ => false,
        }
    }

    pub fn display_text(&self) -> String {
        if self.masked {
            "•".repeat(self.value.chars().count())
        } else {
            self.value.clone()
        }
    }

    /// Renders the input as a single styled `Line` with a visible block cursor when `focused` is true.
    pub fn render_line(&self, focused: bool, placeholder: &str, text_color: Color, muted: Color) -> Line<'static> {
        let display = self.display_text();
        if display.is_empty() && !focused {
            return Line::from(Span::styled(
                placeholder.to_string(),
                Style::default().fg(muted),
            ));
        }

        if !focused {
            return Line::from(Span::styled(display, Style::default().fg(text_color)));
        }

        let chars: Vec<char> = display.chars().collect();
        let cur = self.cursor.min(chars.len());
        let before: String = chars[..cur].iter().collect();
        let cursor_char: String = if cur < chars.len() {
            chars[cur].to_string()
        } else {
            " ".to_string()
        };
        let after: String = if cur < chars.len() {
            chars[cur + 1..].iter().collect()
        } else {
            String::new()
        };

        Line::from(vec![
            Span::styled(before, Style::default().fg(text_color)),
            Span::styled(
                cursor_char,
                Style::default()
                    .bg(Color::Rgb(56, 189, 248))
                    .fg(Color::Black)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(after, Style::default().fg(text_color)),
        ])
    }
}
