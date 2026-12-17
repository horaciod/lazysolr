use anyhow::Result;
use clap::Parser;
use crossterm::event::{DisableMouseCapture, EnableMouseCapture, KeyEventKind};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use lazysolr::action::Action;
use lazysolr::app::App;
use lazysolr::cli::Cli;
use lazysolr::event::{AppEvent, EventHandler};
use lazysolr::ui;
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;
use std::io;
use tokio::sync::mpsc;

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    if cli.backup.is_some() {
        if let Err(err) = lazysolr::backup::run_cli_backup(&cli).await {
            eprintln!("lazysolr backup error: {:#}", err);
            std::process::exit(1);
        }
        return Ok(());
    }

    // Restore terminal on panic so we never leave the shell in raw mode
    let original_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic_info| {
        let _ = restore_terminal();
        original_hook(panic_info);
    }));

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;
    terminal.clear()?;

    let res = run_app(&mut terminal, &cli).await;

    restore_terminal()?;
    if let Err(err) = res {
        eprintln!("lazysolr error: {:#}", err);
        std::process::exit(1);
    }
    Ok(())
}

fn restore_terminal() -> Result<()> {
    disable_raw_mode()?;
    execute!(io::stdout(), LeaveAlternateScreen, DisableMouseCapture)?;
    Ok(())
}

async fn run_app(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    cli: &Cli,
) -> Result<()> {
    let (action_tx, mut action_rx) = mpsc::unbounded_channel::<Action>();
    let mut app = App::new(cli, action_tx)?;
    app.connect_active_profile();

    let mut events = EventHandler::new(100);
    let mut needs_redraw = true;

    loop {
        if needs_redraw {
            terminal.draw(|frame| ui::render(frame, &app))?;
            needs_redraw = false;
        }

        if app.should_quit {
            break;
        }

        tokio::select! {
            Some(action) = action_rx.recv() => {
                app.handle_action(action);
                // Drain any queued actions before redrawing
                while let Ok(more) = action_rx.try_recv() {
                    app.handle_action(more);
                }
                needs_redraw = true;
            }
            Some(evt) = events.next() => {
                match evt {
                    AppEvent::Key(key) => {
                        if key.kind == KeyEventKind::Press {
                            app.handle_key(key);
                            needs_redraw = true;
                        }
                    }
                    AppEvent::Mouse(_) => {
                        // Mouse scroll/click support can be extended here
                    }
                    AppEvent::Resize(_, _) => {
                        needs_redraw = true;
                    }
                    AppEvent::Tick => {
                        let was_busy = app.is_busy();
                        let had_toast = app.toast.is_some();
                        app.on_tick();
                        if was_busy || (had_toast && app.toast.is_none()) {
                            needs_redraw = true;
                        }
                    }
                }
            }
        }
    }

    Ok(())
}
