use lazysolr::action::Action;
use lazysolr::app::{docs_to_csv, App};
use lazysolr::cli::Cli;
use lazysolr::config::SolrProfile;
use lazysolr::i18n::Lang;
use lazysolr::state::{ActiveTab, ModalState, ProfileFormState};
use lazysolr::ui;
use ratatui::backend::TestBackend;
use ratatui::Terminal;
use serde_json::json;
use tokio::sync::mpsc;

fn make_test_app() -> App {
    let (tx, _rx) = mpsc::unbounded_channel::<Action>();
    let cli = Cli {
        profile: None,
        url: Some("http://localhost:8983/solr".to_string()),
        core: Some("products".to_string()),
        config: Some(std::env::temp_dir().join("lazysolr_test_nonexistent.toml")),
        read_only: false,
        insecure: false,
        theme: Some("dark".to_string()),
        lang: Some("spa".to_string()),
    };
    App::new(&cli, tx).unwrap()
}

#[test]
fn test_render_all_tabs_and_modals_no_panic() {
    let mut app = make_test_app();
    let backend = TestBackend::new(120, 36);
    let mut terminal = Terminal::new(backend).unwrap();

    for lang in [Lang::Spa, Lang::Eng, Lang::Por] {
        app.lang = lang;
        for tab in ActiveTab::ALL {
            app.active_tab = *tab;
            terminal.draw(|f| ui::render(f, &app)).unwrap();
        }
    }

    // Help modal
    app.modal = ModalState::Help;
    terminal.draw(|f| ui::render(f, &app)).unwrap();

    // Profile editor modal
    app.modal = ModalState::ProfileEditor(ProfileFormState::new_blank());
    terminal.draw(|f| ui::render(f, &app)).unwrap();

    // Small terminal size (80x24)
    let small = TestBackend::new(80, 24);
    let mut small_term = Terminal::new(small).unwrap();
    app.modal = ModalState::None;
    app.active_tab = ActiveTab::Query;
    small_term.draw(|f| ui::render(f, &app)).unwrap();
}

#[test]
fn test_adhoc_url_parsing_and_csv_export() {
    let p = SolrProfile::from_adhoc_url(
        "https://admin:pass123@solr.example.com:8984/solr",
        Some("catalog".to_string()),
        true,
        false,
    )
    .unwrap();
    assert_eq!(p.scheme, "https");
    assert_eq!(p.host, "solr.example.com");
    assert_eq!(p.port, 8984);
    assert_eq!(p.username.as_deref(), Some("admin"));
    assert_eq!(p.password.as_deref(), Some("pass123"));
    assert_eq!(p.base_url().unwrap(), "https://solr.example.com:8984/solr");

    let docs = vec![
        json!({"id": "1", "name": "Laptop, Pro", "price": 999}),
        json!({"id": "2", "name": "Mouse", "price": 29}),
    ];
    let csv = docs_to_csv(&docs);
    assert!(csv.contains("\"Laptop, Pro\""));
    assert!(csv.lines().count() == 3);
}
