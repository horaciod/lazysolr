pub mod components;
pub mod layout;
pub mod modals;
pub mod theme;
pub mod views;

use crate::app::App;
use crate::state::ActiveTab;
use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::Frame;

pub fn render(frame: &mut Frame, app: &App) {
    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(2),
            Constraint::Min(10),
            Constraint::Length(1),
        ])
        .split(frame.area());

    layout::render_header(frame, root[0], app);

    let main_area = if app.sidebar_visible && root[1].width >= 70 {
        let body = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Length(26), Constraint::Min(40)])
            .split(root[1]);
        layout::render_sidebar(frame, body[0], app);
        body[1]
    } else {
        root[1]
    };

    match app.active_tab {
        ActiveTab::Query => views::query::render(frame, main_area, app),
        ActiveTab::Schema => views::schema::render(frame, main_area, app),
        ActiveTab::Files => views::files::render(frame, main_area, app),
        ActiveTab::Overview => views::overview::render(frame, main_area, app),
        ActiveTab::Cloud => views::cloud::render(frame, main_area, app),
        ActiveTab::Analysis => views::analysis::render(frame, main_area, app),
    }

    layout::render_footer(frame, root[2], app);
    modals::render_modal(frame, frame.area(), app);
}
