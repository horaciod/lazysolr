use crate::action::Action;
use crate::cli::Cli;
use crate::config::{AppConfig, QueryHistory, QueryHistoryEntry, SolrProfile};
use crate::i18n::{Lang, Strings};
use crate::solr::{AdminAction, CoreSummary, SolrClient, SolrMode, SystemInfo};
use crate::state::*;
use crate::ui::components::TextInput;
use crate::ui::theme::Theme;
use anyhow::Result;
use chrono::Utc;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use serde_json::Value;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

const SPINNER_FRAMES: &[&str] = &["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

pub struct App {
    pub config: AppConfig,
    pub config_path: PathBuf,
    pub history: QueryHistory,
    pub history_path: PathBuf,
    pub theme: Theme,
    pub lang: Lang,

    pub active_profile_idx: usize,
    pub client: Option<SolrClient>,
    pub connected: bool,
    pub connecting: bool,
    pub latency_ms: Option<u64>,
    pub connection_error: Option<String>,
    pub system_info: Option<SystemInfo>,

    pub cores: Vec<CoreSummary>,
    pub core_filter: TextInput,
    pub filtering_cores: bool,
    pub selected_core_idx: usize,
    pub active_core: Option<String>,

    pub sidebar_visible: bool,
    pub focus: FocusPane,
    pub active_tab: ActiveTab,
    pub modal: ModalState,

    pub query: QueryState,
    pub schema: SchemaState,
    pub files: FilesState,
    pub overview: OverviewState,
    pub cloud: CloudState,
    pub analysis: AnalysisState,

    pub toast: Option<Toast>,
    pub exporting: Option<(usize, u64)>,
    pub tick_count: usize,
    pub should_quit: bool,

    pub action_tx: mpsc::UnboundedSender<Action>,
    query_cancel: Option<CancellationToken>,
    core_cancel: Option<CancellationToken>,
    export_cancel: Option<CancellationToken>,
}

impl App {
    pub fn new(cli: &Cli, action_tx: mpsc::UnboundedSender<Action>) -> Result<Self> {
        let config_path = cli
            .config
            .clone()
            .unwrap_or_else(AppConfig::default_path);
        let mut config = AppConfig::load_or_create(&config_path)?;

        let history_path = QueryHistory::default_path();
        let history = QueryHistory::load(&history_path);

        let theme_name = cli
            .theme
            .as_deref()
            .unwrap_or(&config.theme);
        let theme = Theme::by_name(theme_name);

        let lang_code = cli
            .lang
            .as_deref()
            .unwrap_or(&config.lang);
        let lang = Lang::from_code(lang_code);

        let mut active_profile_idx = 0;

        if let Some(url) = &cli.url {
            let adhoc = SolrProfile::from_adhoc_url(
                url,
                cli.core.clone(),
                cli.read_only,
                cli.insecure,
            )?;
            config.profiles.insert(0, adhoc);
            active_profile_idx = 0;
        } else if let Some(p_name) = &cli.profile {
            if let Some(idx) = config.find_profile_index(p_name) {
                active_profile_idx = idx;
            }
        } else if let Some(def) = &config.default_profile {
            if let Some(idx) = config.find_profile_index(def) {
                active_profile_idx = idx;
            }
        }

        if cli.read_only {
            if let Some(p) = config.profiles.get_mut(active_profile_idx) {
                p.read_only = true;
            }
        }
        if let Some(core_override) = &cli.core {
            if let Some(p) = config.profiles.get_mut(active_profile_idx) {
                p.default_core = Some(core_override.clone());
            }
        }

        Ok(Self {
            config,
            config_path,
            history,
            history_path,
            theme,
            lang,
            active_profile_idx,
            client: None,
            connected: false,
            connecting: false,
            latency_ms: None,
            connection_error: None,
            system_info: None,
            cores: Vec::new(),
            core_filter: TextInput::new(""),
            filtering_cores: false,
            selected_core_idx: 0,
            active_core: None,
            sidebar_visible: true,
            focus: FocusPane::Main,
            active_tab: ActiveTab::Query,
            modal: ModalState::None,
            query: QueryState::default(),
            schema: SchemaState::default(),
            files: FilesState::default(),
            overview: OverviewState::default(),
            cloud: CloudState::default(),
            analysis: AnalysisState::default(),
            toast: None,
            exporting: None,
            tick_count: 0,
            should_quit: false,
            action_tx,
            query_cancel: None,
            core_cancel: None,
            export_cancel: None,
        })
    }

    pub fn t(&self) -> &'static Strings {
        self.lang.strings()
    }

    pub fn active_profile(&self) -> &SolrProfile {
        &self.config.profiles[self.active_profile_idx.min(self.config.profiles.len().saturating_sub(1))]
    }

    pub fn active_mode(&self) -> SolrMode {
        self.system_info
            .as_ref()
            .map(|s| s.mode)
            .unwrap_or(SolrMode::Unknown)
    }

    pub fn is_busy(&self) -> bool {
        self.connecting
            || self.query.loading
            || self.schema.loading
            || self.schema.loading_terms
            || self.files.loading
            || self.overview.loading
            || self.cloud.loading
            || self.analysis.loading
            || self.exporting.is_some()
    }

    pub fn spinner_char(&self) -> &'static str {
        SPINNER_FRAMES[self.tick_count % SPINNER_FRAMES.len()]
    }

    pub fn set_toast(&mut self, msg: impl Into<String>, is_error: bool) {
        self.toast = Some(Toast {
            message: msg.into(),
            is_error,
            expires_at: Instant::now() + Duration::from_secs(4),
        });
    }

    pub fn on_tick(&mut self) {
        if self.is_busy() {
            self.tick_count = self.tick_count.wrapping_add(1);
        }
        if let Some(t) = &self.toast {
            if Instant::now() >= t.expires_at {
                self.toast = None;
            }
        }
    }

    pub fn filtered_cores(&self) -> Vec<(usize, &CoreSummary)> {
        let q = self.core_filter.value.trim().to_lowercase();
        self.cores
            .iter()
            .enumerate()
            .filter(|(_, c)| q.is_empty() || c.name.to_lowercase().contains(&q))
            .collect()
    }

    pub fn active_core_summary(&self) -> Option<&CoreSummary> {
        let name = self.active_core.as_deref()?;
        self.cores.iter().find(|c| c.name == name)
    }

    pub fn connect_active_profile(&mut self) {
        if let Some(tok) = self.core_cancel.take() {
            tok.cancel();
        }
        if let Some(tok) = self.query_cancel.take() {
            tok.cancel();
        }

        let profile = self.active_profile().clone();
        let profile_name = profile.name.clone();
        self.connected = false;
        self.connecting = true;
        self.latency_ms = None;
        self.connection_error = None;
        self.system_info = None;
        self.cores.clear();
        self.active_core = None;
        self.reset_core_views();

        match SolrClient::new(profile) {
            Ok(client) => {
                self.client = Some(client.clone());
                let tx = self.action_tx.clone();
                tokio::spawn(async move {
                    match client.system_info().await {
                        Ok((info, latency_ms)) => {
                            let mode = info.mode;
                            let _ = tx.send(Action::Connected {
                                profile_name,
                                system_info: info,
                                latency_ms,
                            });
                            match client.list_cores_or_collections(mode).await {
                                Ok(cores) => {
                                    let _ = tx.send(Action::CoresLoaded { cores });
                                }
                                Err(e) => {
                                    let _ = tx.send(Action::CoresError(e.to_string()));
                                }
                            }
                        }
                        Err(e) => {
                            let _ = tx.send(Action::ConnectionError {
                                profile_name,
                                error: e.to_string(),
                            });
                        }
                    }
                });
            }
            Err(e) => {
                self.connecting = false;
                self.connection_error = Some(e.to_string());
                self.set_toast(format!("Error de configuración: {}", e), true);
            }
        }
    }

    fn reset_core_views(&mut self) {
        self.query.result = None;
        self.query.error = None;
        self.query.start = 0;
        self.query.selected_doc = 0;
        self.schema = SchemaState::default();
        self.files = FilesState::default();
        self.overview = OverviewState::default();
        self.cloud = CloudState::default();
        self.analysis.result = None;
        self.analysis.error = None;
    }

    pub fn select_core(&mut self, name: String) {
        if self.active_core.as_deref() == Some(name.as_str()) {
            return;
        }
        if let Some(tok) = self.core_cancel.take() {
            tok.cancel();
        }
        self.active_core = Some(name);
        self.reset_core_views();
        self.load_active_tab_data();
    }

    pub fn switch_tab(&mut self, tab: ActiveTab) {
        self.active_tab = tab;
        self.focus = FocusPane::Main;
        self.load_active_tab_data();
    }

    pub fn load_active_tab_data(&mut self) {
        match self.active_tab {
            ActiveTab::Query => {
                if self.query.result.is_none() && !self.query.loading {
                    self.run_query(false);
                }
            }
            ActiveTab::Schema => {
                if self.schema.schema.is_none() && !self.schema.loading {
                    self.fetch_schema();
                }
            }
            ActiveTab::Files => {
                if self.files.entries.is_empty() && !self.files.loading {
                    self.fetch_files(String::new());
                }
                if self.files.mode == FilesMode::ConfigApi && self.files.config_json.is_none() {
                    self.fetch_config_api();
                }
            }
            ActiveTab::Overview => {
                self.fetch_overview();
            }
            ActiveTab::Cloud => {
                if self.cloud.cluster.is_none() && !self.cloud.loading {
                    self.fetch_cloud_status();
                }
            }
            ActiveTab::Analysis => {}
        }
    }

    pub fn run_query(&mut self, record_history: bool) {
        let (Some(client), Some(core)) = (self.client.clone(), self.active_core.clone()) else {
            return;
        };
        if let Some(tok) = self.query_cancel.take() {
            tok.cancel();
        }
        let token = CancellationToken::new();
        self.query_cancel = Some(token.clone());

        let params = self.query.to_params();
        if record_history {
            self.history.record(QueryHistoryEntry {
                timestamp: Utc::now(),
                profile: self.active_profile().name.clone(),
                core: core.clone(),
                q: params.q.clone(),
                fq: params.fq.clone(),
                fl: params.fl.clone(),
                sort: params.sort.clone(),
                rows: params.rows,
                def_type: params.def_type.clone(),
                favorite: false,
                label: None,
            });
            let _ = self.history.save(&self.history_path);
        }

        self.query.loading = true;
        self.query.error = None;
        let tx = self.action_tx.clone();
        tokio::spawn(async move {
            tokio::select! {
                _ = token.cancelled() => {}
                res = client.query_select(&core, &params) => {
                    match res {
                        Ok(r) => { let _ = tx.send(Action::QueryLoaded(r)); }
                        Err(e) => { let _ = tx.send(Action::QueryError(e.to_string())); }
                    }
                }
            }
        });
    }

    pub fn fetch_schema(&mut self) {
        let (Some(client), Some(core)) = (self.client.clone(), self.active_core.clone()) else {
            return;
        };
        self.schema.loading = true;
        self.schema.error = None;
        let tx = self.action_tx.clone();
        tokio::spawn(async move {
            match client.get_schema(&core).await {
                Ok(s) => { let _ = tx.send(Action::SchemaLoaded(s)); }
                Err(e) => { let _ = tx.send(Action::SchemaError(e.to_string())); }
            }
        });
    }

    pub fn fetch_top_terms(&mut self, field: String) {
        let (Some(client), Some(core)) = (self.client.clone(), self.active_core.clone()) else {
            return;
        };
        self.schema.loading_terms = true;
        self.schema.top_terms_field = Some(field.clone());
        let tx = self.action_tx.clone();
        tokio::spawn(async move {
            match client.get_luke_top_terms(&core, &field, 25).await {
                Ok(terms) => { let _ = tx.send(Action::TopTermsLoaded { field, terms }); }
                Err(e) => { let _ = tx.send(Action::TopTermsError(e.to_string())); }
            }
        });
    }

    pub fn fetch_files(&mut self, dir: String) {
        let (Some(client), Some(core)) = (self.client.clone(), self.active_core.clone()) else {
            return;
        };
        self.files.loading = true;
        self.files.error = None;
        let tx = self.action_tx.clone();
        tokio::spawn(async move {
            match client.list_files(&core, &dir).await {
                Ok(entries) => { let _ = tx.send(Action::FilesListed { dir, entries }); }
                Err(e) => { let _ = tx.send(Action::FilesError(e.to_string())); }
            }
        });
    }

    pub fn fetch_file_content(&mut self, file_path: String) {
        let (Some(client), Some(core)) = (self.client.clone(), self.active_core.clone()) else {
            return;
        };
        self.files.loading = true;
        self.files.error = None;
        let tx = self.action_tx.clone();
        tokio::spawn(async move {
            match client.get_file_content(&core, &file_path).await {
                Ok(content) => {
                    let _ = tx.send(Action::FileContentLoaded {
                        path: file_path,
                        content,
                    });
                }
                Err(e) => { let _ = tx.send(Action::FilesError(e.to_string())); }
            }
        });
    }

    pub fn fetch_config_api(&mut self) {
        let (Some(client), Some(core)) = (self.client.clone(), self.active_core.clone()) else {
            return;
        };
        self.files.loading = true;
        self.files.error = None;
        let tx = self.action_tx.clone();
        tokio::spawn(async move {
            match client.get_config(&core).await {
                Ok(val) => { let _ = tx.send(Action::ConfigLoaded(val)); }
                Err(e) => { let _ = tx.send(Action::FilesError(e.to_string())); }
            }
        });
    }

    pub fn fetch_overview(&mut self) {
        let Some(client) = self.client.clone() else {
            return;
        };
        let core = self.active_core.clone();
        self.overview.loading = true;
        let tx = self.action_tx.clone();
        tokio::spawn(async move {
            if let Some(c) = core {
                if let Ok(caches) = client.get_cache_metrics(&c).await {
                    let _ = tx.send(Action::CacheMetricsLoaded(caches));
                }
            }
            if let Ok(logs) = client.get_logs(0).await {
                let _ = tx.send(Action::LogsLoaded(logs));
            }
        });
    }

    pub fn fetch_cloud_status(&mut self) {
        let Some(client) = self.client.clone() else {
            return;
        };
        self.cloud.loading = true;
        self.cloud.error = None;
        let tx = self.action_tx.clone();
        tokio::spawn(async move {
            match client.get_cluster_status().await {
                Ok(st) => { let _ = tx.send(Action::ClusterStatusLoaded(st)); }
                Err(e) => { let _ = tx.send(Action::CloudError(e.to_string())); }
            }
        });
    }

    pub fn fetch_zk_node(&mut self, path: String) {
        let Some(client) = self.client.clone() else {
            return;
        };
        self.cloud.loading = true;
        self.cloud.error = None;
        let tx = self.action_tx.clone();
        tokio::spawn(async move {
            match client.get_zookeeper_node(&path).await {
                Ok(node) => { let _ = tx.send(Action::ZkNodeLoaded(node)); }
                Err(e) => { let _ = tx.send(Action::CloudError(e.to_string())); }
            }
        });
    }

    pub fn run_analysis(&mut self) {
        let (Some(client), Some(core)) = (self.client.clone(), self.active_core.clone()) else {
            return;
        };
        let target = self.analysis.target.value.trim().to_string();
        if target.is_empty() {
            self.set_toast("Indicá un campo o fieldType para analizar", true);
            return;
        }
        let by_type = self.analysis.by_field_type;
        let idx_val = self.analysis.index_value.value.clone();
        let qry_val = self.analysis.query_value.value.clone();
        self.analysis.loading = true;
        self.analysis.error = None;
        let tx = self.action_tx.clone();
        tokio::spawn(async move {
            match client
                .analyze_field(&core, by_type, &target, &idx_val, &qry_val)
                .await
            {
                Ok(res) => { let _ = tx.send(Action::AnalysisLoaded(res)); }
                Err(e) => { let _ = tx.send(Action::AnalysisError(e.to_string())); }
            }
        });
    }

    pub fn trigger_admin_action(&mut self, action: AdminAction) {
        let Some(core) = self.active_core.clone() else {
            self.set_toast(self.t().msg_select_core_first, true);
            return;
        };
        if self.active_profile().read_only && action.is_mutating() {
            self.set_toast(
                format!("{} ({}: {})", self.t().msg_ro_blocked, self.active_profile().name, action.label()),
                true,
            );
            return;
        }
        if action.is_mutating() {
            self.modal = ModalState::ConfirmAdmin { action, core };
        } else {
            self.execute_admin_action(action, core);
        }
    }

    pub fn execute_admin_action(&mut self, action: AdminAction, core: String) {
        let Some(client) = self.client.clone() else {
            return;
        };
        let mode = self.active_mode();
        let tx = self.action_tx.clone();
        tokio::spawn(async move {
            match client.run_admin_action(&core, mode, action).await {
                Ok(msg) => { let _ = tx.send(Action::AdminActionSuccess(msg)); }
                Err(e) => { let _ = tx.send(Action::AdminActionError(e.to_string())); }
            }
        });
    }

    pub fn handle_action(&mut self, action: Action) {
        match action {
            Action::Connected {
                profile_name,
                system_info,
                latency_ms,
            } => {
                if self.active_profile().name == profile_name {
                    self.connecting = false;
                    self.connected = true;
                    self.latency_ms = Some(latency_ms);
                    self.system_info = Some(system_info);
                    self.connection_error = None;
                    self.set_toast(
                        format!("{} '{}' ({}ms)", self.t().msg_connected, profile_name, latency_ms),
                        false,
                    );
                }
            }
            Action::ConnectionError {
                profile_name,
                error,
            } => {
                if self.active_profile().name == profile_name {
                    self.connecting = false;
                    self.connected = false;
                    self.connection_error = Some(error.clone());
                    self.set_toast(format!("{} '{}': {}", self.t().msg_conn_err, profile_name, error), true);
                }
            }
            Action::TestConnectionResult { ok, message } => {
                if let ModalState::ProfileEditor(form) = &mut self.modal {
                    form.test_status = Some((ok, message));
                }
            }
            Action::CoresLoaded { cores } => {
                let default_core = self.active_profile().default_core.clone();
                self.cores = cores;
                if let Some(def) = default_core {
                    if let Some(pos) = self.cores.iter().position(|c| c.name == def) {
                        self.selected_core_idx = pos;
                        self.select_core(def);
                        return;
                    }
                }
                if let Some(first) = self.cores.first().map(|c| c.name.clone()) {
                    self.selected_core_idx = 0;
                    self.select_core(first);
                }
            }
            Action::CoresError(err) => {
                self.set_toast(format!("Error listando cores: {}", err), true);
            }
            Action::QueryLoaded(res) => {
                self.query.loading = false;
                self.query.error = None;
                self.query.selected_doc = 0;
                self.query.json_scroll = 0;
                self.query.result = Some(res);
            }
            Action::QueryError(err) => {
                self.query.loading = false;
                self.query.error = Some(err.clone());
                self.set_toast(format!("Query error: {}", err), true);
            }
            Action::SchemaLoaded(schema) => {
                self.schema.loading = false;
                self.schema.error = None;
                self.schema.selected_idx = 0;
                self.schema.schema = Some(schema);
            }
            Action::SchemaError(err) => {
                self.schema.loading = false;
                self.schema.error = Some(err);
            }
            Action::TopTermsLoaded { field, terms } => {
                self.schema.loading_terms = false;
                self.schema.top_terms_field = Some(field);
                self.schema.top_terms = terms;
            }
            Action::TopTermsError(err) => {
                self.schema.loading_terms = false;
                self.set_toast(format!("Luke error: {}", err), true);
            }
            Action::FilesListed { dir, entries } => {
                self.files.loading = false;
                self.files.current_dir = dir;
                self.files.entries = entries;
                self.files.selected_idx = 0;
            }
            Action::FileContentLoaded { path, content } => {
                self.files.loading = false;
                self.files.opened_file = Some(path);
                self.files.file_content = content;
                self.files.content_scroll = 0;
            }
            Action::ConfigLoaded(val) => {
                self.files.loading = false;
                self.files.config_json = Some(val);
                self.files.config_scroll = 0;
            }
            Action::FilesError(err) => {
                self.files.loading = false;
                self.files.error = Some(err);
            }
            Action::CacheMetricsLoaded(caches) => {
                self.overview.loading = false;
                self.overview.caches = caches;
            }
            Action::LogsLoaded(logs) => {
                self.overview.loading = false;
                self.overview.logs = logs;
            }
            Action::AdminActionSuccess(msg) => {
                self.set_toast(msg, false);
                self.fetch_overview();
            }
            Action::AdminActionError(err) => {
                self.set_toast(err, true);
            }
            Action::ClusterStatusLoaded(st) => {
                self.cloud.loading = false;
                self.cloud.error = None;
                self.cloud.cluster = Some(st);
            }
            Action::ZkNodeLoaded(node) => {
                self.cloud.loading = false;
                self.cloud.error = None;
                self.cloud.zk_selected_child = 0;
                self.cloud.zk_data_scroll = 0;
                self.cloud.zk_node = Some(node);
            }
            Action::CloudError(err) => {
                self.cloud.loading = false;
                self.cloud.error = Some(err);
            }
            Action::AnalysisLoaded(res) => {
                self.analysis.loading = false;
                self.analysis.error = None;
                self.analysis.scroll = 0;
                self.analysis.result = Some(res);
            }
            Action::AnalysisError(err) => {
                self.analysis.loading = false;
                self.analysis.error = Some(err);
            }
            Action::ExportProgress { exported, total } => {
                self.exporting = Some((exported, total));
            }
            Action::ExportFinished { path, exported } => {
                self.exporting = None;
                self.export_cancel = None;
                self.set_toast(format!("{} {} ({} docs)", self.t().msg_exported, path, exported), false);
            }
            Action::ExportError(err) => {
                self.exporting = None;
                self.export_cancel = None;
                self.set_toast(format!("{}: {}", self.t().msg_write_err, err), true);
            }
        }
    }

    pub fn is_text_editing(&self) -> bool {
        if !matches!(self.modal, ModalState::None) {
            return true;
        }
        if self.filtering_cores {
            return true;
        }
        match self.active_tab {
            ActiveTab::Query => self.query.editing || self.query.searching_results,
            ActiveTab::Schema => self.schema.filtering,
            ActiveTab::Files => self.files.searching,
            ActiveTab::Analysis => self.analysis.editing,
            _ => false,
        }
    }

    pub fn handle_key(&mut self, key: KeyEvent) {
        // Always allow Ctrl+C to quit
        if key.modifiers == KeyModifiers::CONTROL && key.code == KeyCode::Char('c') {
            self.should_quit = true;
            return;
        }

        // Modal takes full priority
        if !matches!(self.modal, ModalState::None) {
            self.handle_modal_key(key);
            return;
        }

        // Global shortcuts when not editing text
        if !self.is_text_editing() {
            match (key.code, key.modifiers) {
                (KeyCode::Char('q'), KeyModifiers::NONE) => {
                    self.should_quit = true;
                    return;
                }
                (KeyCode::Char('?'), _) => {
                    self.modal = ModalState::Help;
                    return;
                }
                (KeyCode::Char('b'), KeyModifiers::CONTROL) => {
                    self.sidebar_visible = !self.sidebar_visible;
                    if !self.sidebar_visible {
                        self.focus = FocusPane::Main;
                    }
                    return;
                }
                (KeyCode::Char('p'), KeyModifiers::CONTROL) => {
                    let form = ProfileFormState::from_profile(self.active_profile(), true);
                    self.modal = ModalState::ProfileEditor(form);
                    return;
                }
                (KeyCode::Char('r'), KeyModifiers::CONTROL) => {
                    self.modal = ModalState::History {
                        selected: 0,
                        favorites_only: false,
                    };
                    return;
                }
                (KeyCode::Char('t'), KeyModifiers::CONTROL) => {
                    let next = Theme::next_theme_name(self.theme.name);
                    self.theme = Theme::by_name(next);
                    self.config.theme = next.to_string();
                    let _ = self.config.save(&self.config_path);
                    self.set_toast(format!("{} '{}'", self.t().msg_theme_changed, next), false);
                    return;
                }
                (KeyCode::Char('l'), KeyModifiers::CONTROL) => {
                    let next = self.lang.next();
                    self.lang = next;
                    self.config.lang = next.code().to_string();
                    let _ = self.config.save(&self.config_path);
                    self.set_toast(
                        format!("{} {}", self.t().msg_lang_changed, next.display_name()),
                        false,
                    );
                    return;
                }
                (KeyCode::Char('1'), KeyModifiers::NONE) => {
                    self.switch_tab(ActiveTab::Query);
                    return;
                }
                (KeyCode::Char('2'), KeyModifiers::NONE) => {
                    self.switch_tab(ActiveTab::Schema);
                    return;
                }
                (KeyCode::Char('3'), KeyModifiers::NONE) => {
                    self.switch_tab(ActiveTab::Files);
                    return;
                }
                (KeyCode::Char('4'), KeyModifiers::NONE) => {
                    self.switch_tab(ActiveTab::Overview);
                    return;
                }
                (KeyCode::Char('5'), KeyModifiers::NONE) => {
                    self.switch_tab(ActiveTab::Cloud);
                    return;
                }
                (KeyCode::Char('6'), KeyModifiers::NONE) => {
                    self.switch_tab(ActiveTab::Analysis);
                    return;
                }
                (KeyCode::Tab, KeyModifiers::NONE) => {
                    self.cycle_focus(false);
                    return;
                }
                (KeyCode::BackTab, _) => {
                    self.cycle_focus(true);
                    return;
                }
                _ => {}
            }
        }

        match self.focus {
            FocusPane::SidebarProfiles => self.handle_sidebar_profiles_key(key),
            FocusPane::SidebarCores => self.handle_sidebar_cores_key(key),
            FocusPane::Main => match self.active_tab {
                ActiveTab::Query => self.handle_query_key(key),
                ActiveTab::Schema => self.handle_schema_key(key),
                ActiveTab::Files => self.handle_files_key(key),
                ActiveTab::Overview => self.handle_overview_key(key),
                ActiveTab::Cloud => self.handle_cloud_key(key),
                ActiveTab::Analysis => self.handle_analysis_key(key),
            },
        }
    }

    fn cycle_focus(&mut self, reverse: bool) {
        if !self.sidebar_visible {
            self.focus = FocusPane::Main;
            return;
        }
        self.focus = match (self.focus, reverse) {
            (FocusPane::SidebarProfiles, false) => FocusPane::SidebarCores,
            (FocusPane::SidebarCores, false) => FocusPane::Main,
            (FocusPane::Main, false) => FocusPane::SidebarProfiles,
            (FocusPane::SidebarProfiles, true) => FocusPane::Main,
            (FocusPane::SidebarCores, true) => FocusPane::SidebarProfiles,
            (FocusPane::Main, true) => FocusPane::SidebarCores,
        };
    }

    fn handle_sidebar_profiles_key(&mut self, key: KeyEvent) {
        let count = self.config.profiles.len();
        match key.code {
            KeyCode::Down | KeyCode::Char('j') if count > 0 => {
                self.active_profile_idx = (self.active_profile_idx + 1) % count;
            }
            KeyCode::Up | KeyCode::Char('k') if count > 0 => {
                self.active_profile_idx = (self.active_profile_idx + count - 1) % count;
            }
            KeyCode::Enter => {
                self.connect_active_profile();
            }
            KeyCode::Char('a') | KeyCode::Char('n') => {
                self.modal = ModalState::ProfileEditor(ProfileFormState::new_blank());
            }
            KeyCode::Char('e') => {
                let form = ProfileFormState::from_profile(self.active_profile(), true);
                self.modal = ModalState::ProfileEditor(form);
            }
            KeyCode::Char('d') if count > 1 => {
                let name = self.active_profile().name.clone();
                self.config.delete_profile(&name);
                self.active_profile_idx = self
                    .active_profile_idx
                    .min(self.config.profiles.len().saturating_sub(1));
                let _ = self.config.save(&self.config_path);
                self.set_toast(format!("Perfil '{}' eliminado", name), false);
            }
            _ => {}
        }
    }

    fn handle_sidebar_cores_key(&mut self, key: KeyEvent) {
        if self.filtering_cores {
            match key.code {
                KeyCode::Esc | KeyCode::Enter => {
                    self.filtering_cores = false;
                }
                _ => {
                    self.core_filter.handle_key(key);
                    self.selected_core_idx = 0;
                }
            }
            return;
        }

        let filtered = self.filtered_cores();
        let len = filtered.len();
        match key.code {
            KeyCode::Char('/') => {
                self.filtering_cores = true;
            }
            KeyCode::Down | KeyCode::Char('j') if len > 0 => {
                self.selected_core_idx = (self.selected_core_idx + 1) % len;
            }
            KeyCode::Up | KeyCode::Char('k') if len > 0 => {
                self.selected_core_idx = (self.selected_core_idx + len - 1) % len;
            }
            KeyCode::Enter if len > 0 => {
                if let Some((_, core)) = filtered.get(self.selected_core_idx) {
                    let name = core.name.clone();
                    self.select_core(name);
                    self.focus = FocusPane::Main;
                }
            }
            KeyCode::Char('r') => {
                self.connect_active_profile();
            }
            _ => {}
        }
    }

    fn handle_query_key(&mut self, key: KeyEvent) {
        if self.query.editing {
            match key.code {
                KeyCode::Esc => {
                    self.query.editing = false;
                }
                KeyCode::Enter => {
                    self.query.editing = false;
                    self.query.start = 0;
                    self.run_query(true);
                }
                KeyCode::Tab => {
                    self.query.active_field = self.query.active_field.next();
                    if self.query.active_field.is_toggle() {
                        self.query.editing = false;
                    }
                }
                _ => {
                    if let Some(inp) = self.query.active_input_mut() {
                        inp.handle_key(key);
                    }
                }
            }
            return;
        }

        if self.query.searching_results {
            match key.code {
                KeyCode::Esc | KeyCode::Enter => {
                    self.query.searching_results = false;
                }
                _ => {
                    self.query.result_search.handle_key(key);
                }
            }
            return;
        }

        match self.query.focus {
            QueryFocus::Params => match key.code {
                KeyCode::Down | KeyCode::Char('j') => {
                    self.query.active_field = self.query.active_field.next();
                }
                KeyCode::Up | KeyCode::Char('k') => {
                    self.query.active_field = self.query.active_field.prev();
                }
                KeyCode::Char('i') => {
                    if self.query.active_field.is_toggle() {
                        self.query.toggle_active_bool();
                    } else {
                        self.query.editing = true;
                    }
                }
                KeyCode::Char(' ') if self.query.active_field.is_toggle() => {
                    self.query.toggle_active_bool();
                }
                KeyCode::Enter => {
                    if self.query.active_field.is_toggle() {
                        self.query.toggle_active_bool();
                    } else {
                        self.query.editing = true;
                    }
                }
                KeyCode::Char('x') | KeyCode::F(5) => {
                    self.query.start = 0;
                    self.run_query(true);
                }
                KeyCode::Char('r') => {
                    self.query.focus = QueryFocus::Results;
                }
                KeyCode::Char('v') => {
                    self.query.view_mode = self.query.view_mode.next();
                }
                KeyCode::Char('c') => {
                    self.copy_curl_to_clipboard();
                }
                KeyCode::Char('e') => {
                    self.open_export_modal();
                }
                _ => {}
            },
            QueryFocus::Results => match key.code {
                KeyCode::Esc | KeyCode::Char('p') if key.code == KeyCode::Esc => {
                    self.query.focus = QueryFocus::Params;
                }
                KeyCode::Char('i') => {
                    self.query.focus = QueryFocus::Params;
                    self.query.active_field = ParamField::Q;
                    self.query.editing = true;
                }
                KeyCode::Char('v') => {
                    self.query.view_mode = self.query.view_mode.next();
                }
                KeyCode::Char('/') => {
                    self.query.searching_results = true;
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    if self.query.view_mode == ResultViewMode::Table {
                        if let Some(res) = &self.query.result {
                            if !res.docs.is_empty() {
                                self.query.selected_doc =
                                    (self.query.selected_doc + 1).min(res.docs.len() - 1);
                            }
                        }
                    } else {
                        self.query.json_scroll = self.query.json_scroll.saturating_add(1);
                    }
                }
                KeyCode::Up | KeyCode::Char('k') => {
                    if self.query.view_mode == ResultViewMode::Table {
                        self.query.selected_doc = self.query.selected_doc.saturating_sub(1);
                    } else {
                        self.query.json_scroll = self.query.json_scroll.saturating_sub(1);
                    }
                }
                KeyCode::PageDown => {
                    self.query.json_scroll = self.query.json_scroll.saturating_add(15);
                }
                KeyCode::PageUp => {
                    self.query.json_scroll = self.query.json_scroll.saturating_sub(15);
                }
                KeyCode::Right | KeyCode::Char('l') => {
                    self.query.col_offset = self.query.col_offset.saturating_add(1);
                }
                KeyCode::Left | KeyCode::Char('h') => {
                    self.query.col_offset = self.query.col_offset.saturating_sub(1);
                }
                KeyCode::Char('n') => {
                    if self.query.next_page() {
                        self.run_query(false);
                    }
                }
                KeyCode::Char('p') => {
                    if self.query.prev_page() {
                        self.run_query(false);
                    }
                }
                KeyCode::Enter => {
                    if let Some(res) = &self.query.result {
                        if let Some(doc) = res.docs.get(self.query.selected_doc) {
                            self.modal = ModalState::DocViewer {
                                title: format!("Documento #{}", res.start as usize + self.query.selected_doc + 1),
                                doc: doc.clone(),
                                scroll: 0,
                            };
                        }
                    }
                }
                KeyCode::Char('y') => {
                    self.copy_selected_doc_to_clipboard();
                }
                KeyCode::Char('c') => {
                    self.copy_curl_to_clipboard();
                }
                KeyCode::Char('e') => {
                    self.open_export_modal();
                }
                KeyCode::Char('x') | KeyCode::F(5) => {
                    self.run_query(false);
                }
                _ => {}
            },
        }
    }

    fn handle_schema_key(&mut self, key: KeyEvent) {
        if self.schema.filtering {
            match key.code {
                KeyCode::Esc | KeyCode::Enter => {
                    self.schema.filtering = false;
                }
                _ => {
                    self.schema.filter.handle_key(key);
                    self.schema.selected_idx = 0;
                }
            }
            return;
        }

        let len = self.schema.filtered_items().len();
        match key.code {
            KeyCode::Char('/') => {
                self.schema.filtering = true;
            }
            KeyCode::Char('c') | KeyCode::Right | KeyCode::Char('l') => {
                self.schema.category = self.schema.category.next();
                self.schema.selected_idx = 0;
                self.schema.detail_scroll = 0;
            }
            KeyCode::Down | KeyCode::Char('j') if len > 0 => {
                self.schema.selected_idx = (self.schema.selected_idx + 1) % len;
                self.schema.detail_scroll = 0;
            }
            KeyCode::Up | KeyCode::Char('k') if len > 0 => {
                self.schema.selected_idx = (self.schema.selected_idx + len - 1) % len;
                self.schema.detail_scroll = 0;
            }
            KeyCode::PageDown => {
                self.schema.detail_scroll = self.schema.detail_scroll.saturating_add(5);
            }
            KeyCode::PageUp => {
                self.schema.detail_scroll = self.schema.detail_scroll.saturating_sub(5);
            }
            KeyCode::Char('t') => {
                if let Some(field) = self.schema.selected_field_name() {
                    self.fetch_top_terms(field);
                } else {
                    self.set_toast("Seleccioná un campo (Fields) para cargar Top Terms", true);
                }
            }
            KeyCode::Char('s') => {
                if let Some(field) = self.schema.selected_field_name() {
                    self.query.q.set(format!("{}:*", field));
                    self.query.start = 0;
                    self.active_tab = ActiveTab::Query;
                    self.run_query(true);
                }
            }
            KeyCode::Char('r') => {
                self.fetch_schema();
            }
            _ => {}
        }
    }

    fn handle_files_key(&mut self, key: KeyEvent) {
        if self.files.searching {
            match key.code {
                KeyCode::Esc | KeyCode::Enter => {
                    self.files.searching = false;
                }
                _ => {
                    self.files.search.handle_key(key);
                }
            }
            return;
        }

        match key.code {
            KeyCode::Char('m') => {
                self.files.mode = match self.files.mode {
                    FilesMode::Files => {
                        if self.files.config_json.is_none() {
                            self.fetch_config_api();
                        }
                        FilesMode::ConfigApi
                    }
                    FilesMode::ConfigApi => FilesMode::Files,
                };
            }
            KeyCode::Char('/') => {
                self.files.searching = true;
            }
            KeyCode::Down | KeyCode::Char('j') => {
                if self.files.mode == FilesMode::Files && !self.files.entries.is_empty() {
                    self.files.selected_idx =
                        (self.files.selected_idx + 1) % self.files.entries.len();
                } else {
                    self.files.config_scroll = self.files.config_scroll.saturating_add(2);
                }
            }
            KeyCode::Up | KeyCode::Char('k') => {
                if self.files.mode == FilesMode::Files && !self.files.entries.is_empty() {
                    let len = self.files.entries.len();
                    self.files.selected_idx = (self.files.selected_idx + len - 1) % len;
                } else {
                    self.files.config_scroll = self.files.config_scroll.saturating_sub(2);
                }
            }
            KeyCode::PageDown | KeyCode::Char('J') => {
                if self.files.mode == FilesMode::Files {
                    self.files.content_scroll = self.files.content_scroll.saturating_add(12);
                } else {
                    self.files.config_scroll = self.files.config_scroll.saturating_add(12);
                }
            }
            KeyCode::PageUp | KeyCode::Char('K') => {
                if self.files.mode == FilesMode::Files {
                    self.files.content_scroll = self.files.content_scroll.saturating_sub(12);
                } else {
                    self.files.config_scroll = self.files.config_scroll.saturating_sub(12);
                }
            }
            KeyCode::Enter if self.files.mode == FilesMode::Files => {
                if let Some(entry) = self.files.entries.get(self.files.selected_idx).cloned() {
                    if entry.is_dir {
                        self.fetch_files(entry.path);
                    } else {
                        self.fetch_file_content(entry.path);
                    }
                }
            }
            KeyCode::Backspace if self.files.mode == FilesMode::Files => {
                if !self.files.current_dir.is_empty() {
                    let parent = self
                        .files
                        .current_dir
                        .rsplit_once('/')
                        .map(|(p, _)| p.to_string())
                        .unwrap_or_default();
                    self.fetch_files(parent);
                }
            }
            KeyCode::Char('r') => {
                if self.files.mode == FilesMode::Files {
                    let dir = self.files.current_dir.clone();
                    self.fetch_files(dir);
                } else {
                    self.fetch_config_api();
                }
            }
            _ => {}
        }
    }

    fn handle_overview_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char('m') => {
                self.overview.sub_tab = match self.overview.sub_tab {
                    OverviewSubTab::Metrics => OverviewSubTab::Logs,
                    OverviewSubTab::Logs => OverviewSubTab::Metrics,
                };
            }
            KeyCode::Char('f') if self.overview.sub_tab == OverviewSubTab::Logs => {
                self.overview.log_filter = self.overview.log_filter.next();
                self.overview.log_selected = 0;
            }
            KeyCode::Down | KeyCode::Char('j') if self.overview.sub_tab == OverviewSubTab::Logs => {
                let len = self.overview.filtered_logs().len();
                if len > 0 {
                    self.overview.log_selected = (self.overview.log_selected + 1).min(len - 1);
                }
            }
            KeyCode::Up | KeyCode::Char('k') if self.overview.sub_tab == OverviewSubTab::Logs => {
                self.overview.log_selected = self.overview.log_selected.saturating_sub(1);
            }
            KeyCode::Char('P') => self.trigger_admin_action(AdminAction::Ping),
            KeyCode::Char('R') => self.trigger_admin_action(AdminAction::Reload),
            KeyCode::Char('C') => self.trigger_admin_action(AdminAction::Commit),
            KeyCode::Char('O') => self.trigger_admin_action(AdminAction::Optimize),
            KeyCode::Char('r') => self.fetch_overview(),
            _ => {}
        }
    }

    fn handle_cloud_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char('m') => {
                self.cloud.sub_tab = match self.cloud.sub_tab {
                    CloudSubTab::Topology => {
                        if self.cloud.zk_node.is_none() {
                            self.fetch_zk_node("/".to_string());
                        }
                        CloudSubTab::ZooKeeper
                    }
                    CloudSubTab::ZooKeeper => CloudSubTab::Topology,
                };
            }
            KeyCode::Down | KeyCode::Char('j') => {
                if self.cloud.sub_tab == CloudSubTab::Topology {
                    self.cloud.scroll = self.cloud.scroll.saturating_add(1);
                } else if let Some(node) = &self.cloud.zk_node {
                    if !node.children.is_empty() {
                        self.cloud.zk_selected_child =
                            (self.cloud.zk_selected_child + 1) % node.children.len();
                    }
                }
            }
            KeyCode::Up | KeyCode::Char('k') => {
                if self.cloud.sub_tab == CloudSubTab::Topology {
                    self.cloud.scroll = self.cloud.scroll.saturating_sub(1);
                } else if let Some(node) = &self.cloud.zk_node {
                    if !node.children.is_empty() {
                        let len = node.children.len();
                        self.cloud.zk_selected_child = (self.cloud.zk_selected_child + len - 1) % len;
                    }
                }
            }
            KeyCode::Enter if self.cloud.sub_tab == CloudSubTab::ZooKeeper => {
                if let Some(node) = &self.cloud.zk_node {
                    if let Some(child) = node.children.get(self.cloud.zk_selected_child) {
                        let next_path = if node.path == "/" {
                            format!("/{}", child)
                        } else {
                            format!("{}/{}", node.path.trim_end_matches('/'), child)
                        };
                        self.fetch_zk_node(next_path);
                    }
                }
            }
            KeyCode::Backspace if self.cloud.sub_tab == CloudSubTab::ZooKeeper => {
                if let Some(node) = &self.cloud.zk_node {
                    if node.path != "/" {
                        let parent = node
                            .path
                            .rsplit_once('/')
                            .map(|(p, _)| if p.is_empty() { "/".to_string() } else { p.to_string() })
                            .unwrap_or_else(|| "/".to_string());
                        self.fetch_zk_node(parent);
                    }
                }
            }
            KeyCode::PageDown => {
                self.cloud.zk_data_scroll = self.cloud.zk_data_scroll.saturating_add(10);
            }
            KeyCode::PageUp => {
                self.cloud.zk_data_scroll = self.cloud.zk_data_scroll.saturating_sub(10);
            }
            KeyCode::Char('r') => {
                if self.cloud.sub_tab == CloudSubTab::Topology {
                    self.fetch_cloud_status();
                } else {
                    let path = self
                        .cloud
                        .zk_node
                        .as_ref()
                        .map(|n| n.path.clone())
                        .unwrap_or_else(|| "/".to_string());
                    self.fetch_zk_node(path);
                }
            }
            _ => {}
        }
    }

    fn handle_analysis_key(&mut self, key: KeyEvent) {
        if self.analysis.editing {
            match key.code {
                KeyCode::Esc => {
                    self.analysis.editing = false;
                }
                KeyCode::Enter => {
                    self.analysis.editing = false;
                    self.run_analysis();
                }
                _ => {
                    if let Some(inp) = self.analysis.active_input_mut() {
                        inp.handle_key(key);
                    }
                }
            }
            return;
        }

        match key.code {
            KeyCode::Down | KeyCode::Char('j') => {
                if self.analysis.focused == 4 {
                    self.analysis.scroll = self.analysis.scroll.saturating_add(1);
                } else {
                    self.analysis.focused = (self.analysis.focused + 1) % 5;
                }
            }
            KeyCode::Up | KeyCode::Char('k') => {
                if self.analysis.focused == 4 && self.analysis.scroll > 0 {
                    self.analysis.scroll = self.analysis.scroll.saturating_sub(1);
                } else {
                    self.analysis.focused = (self.analysis.focused + 4) % 5;
                }
            }
            KeyCode::Char('i') | KeyCode::Enter => {
                if self.analysis.focused == 0 {
                    self.analysis.by_field_type = !self.analysis.by_field_type;
                } else if self.analysis.focused < 4 {
                    self.analysis.editing = true;
                } else {
                    self.run_analysis();
                }
            }
            KeyCode::Char(' ') if self.analysis.focused == 0 => {
                self.analysis.by_field_type = !self.analysis.by_field_type;
            }
            KeyCode::Char('x') | KeyCode::F(5) => {
                self.run_analysis();
            }
            _ => {}
        }
    }

    fn handle_modal_key(&mut self, key: KeyEvent) {
        let modal = std::mem::replace(&mut self.modal, ModalState::None);
        match modal {
            ModalState::Help => match key.code {
                KeyCode::Esc | KeyCode::Char('?') | KeyCode::Char('q') | KeyCode::Enter => {}
                _ => {
                    self.modal = ModalState::Help;
                }
            },
            ModalState::ConfirmAdmin { action, core } => match key.code {
                KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => {
                    self.execute_admin_action(action, core);
                }
                KeyCode::Esc | KeyCode::Char('n') | KeyCode::Char('N') => {}
                _ => {
                    self.modal = ModalState::ConfirmAdmin { action, core };
                }
            },
            ModalState::DocViewer {
                title,
                doc,
                mut scroll,
            } => match key.code {
                KeyCode::Esc | KeyCode::Char('q') => {}
                KeyCode::Down | KeyCode::Char('j') => {
                    scroll = scroll.saturating_add(1);
                    self.modal = ModalState::DocViewer { title, doc, scroll };
                }
                KeyCode::Up | KeyCode::Char('k') => {
                    scroll = scroll.saturating_sub(1);
                    self.modal = ModalState::DocViewer { title, doc, scroll };
                }
                KeyCode::PageDown => {
                    scroll = scroll.saturating_add(15);
                    self.modal = ModalState::DocViewer { title, doc, scroll };
                }
                KeyCode::PageUp => {
                    scroll = scroll.saturating_sub(15);
                    self.modal = ModalState::DocViewer { title, doc, scroll };
                }
                KeyCode::Char('y') => {
                    if let Ok(pretty) = serde_json::to_string_pretty(&doc) {
                        self.copy_to_clipboard(&pretty, "Documento JSON copiado");
                    }
                    self.modal = ModalState::DocViewer { title, doc, scroll };
                }
                _ => {
                    self.modal = ModalState::DocViewer { title, doc, scroll };
                }
            },
            ModalState::History {
                mut selected,
                mut favorites_only,
            } => {
                let indices: Vec<usize> = self
                    .history
                    .entries
                    .iter()
                    .enumerate()
                    .filter(|(_, e)| !favorites_only || e.favorite)
                    .map(|(i, _)| i)
                    .collect();

                match key.code {
                    KeyCode::Esc | KeyCode::Char('q') => {}
                    KeyCode::Down | KeyCode::Char('j') if !indices.is_empty() => {
                        selected = (selected + 1) % indices.len();
                        self.modal = ModalState::History {
                            selected,
                            favorites_only,
                        };
                    }
                    KeyCode::Up | KeyCode::Char('k') if !indices.is_empty() => {
                        selected = (selected + indices.len() - 1) % indices.len();
                        self.modal = ModalState::History {
                            selected,
                            favorites_only,
                        };
                    }
                    KeyCode::Char('f') => {
                        favorites_only = !favorites_only;
                        selected = 0;
                        self.modal = ModalState::History {
                            selected,
                            favorites_only,
                        };
                    }
                    KeyCode::Char('s') if !indices.is_empty() => {
                        if let Some(&real_idx) = indices.get(selected) {
                            self.history.toggle_favorite(real_idx);
                            let _ = self.history.save(&self.history_path);
                        }
                        self.modal = ModalState::History {
                            selected,
                            favorites_only,
                        };
                    }
                    KeyCode::Enter if !indices.is_empty() => {
                        if let Some(&real_idx) = indices.get(selected) {
                            if let Some(entry) = self.history.entries.get(real_idx).cloned() {
                                self.query.q.set(entry.q);
                                self.query.fq.set(entry.fq.join(" ;; "));
                                self.query.fl.set(entry.fl);
                                self.query.sort.set(entry.sort);
                                self.query.rows.set(entry.rows.to_string());
                                self.query.def_type.set(entry.def_type);
                                self.query.start = 0;
                                self.active_tab = ActiveTab::Query;
                                self.run_query(false);
                            }
                        }
                    }
                    _ => {
                        self.modal = ModalState::History {
                            selected,
                            favorites_only,
                        };
                    }
                }
            }
            ModalState::ExportResults {
                mut path,
                mut as_csv,
                mut full_dataset,
                mut batch_size,
                mut delay_ms,
                mut focused_field,
            } => match key.code {
                KeyCode::Esc => {}
                KeyCode::Tab => {
                    as_csv = !as_csv;
                    let current = path.value.clone();
                    if as_csv && current.ends_with(".json") {
                        path.set(current.replace(".json", ".csv"));
                    } else if !as_csv && current.ends_with(".csv") {
                        path.set(current.replace(".csv", ".json"));
                    }
                    self.modal = ModalState::ExportResults {
                        path,
                        as_csv,
                        full_dataset,
                        batch_size,
                        delay_ms,
                        focused_field,
                    };
                }
                KeyCode::Char(' ') if focused_field != 0 => {
                    full_dataset = !full_dataset;
                    self.modal = ModalState::ExportResults {
                        path,
                        as_csv,
                        full_dataset,
                        batch_size,
                        delay_ms,
                        focused_field,
                    };
                }
                KeyCode::Down => {
                    let max_fields = if full_dataset { 3 } else { 1 };
                    focused_field = (focused_field + 1) % max_fields;
                    self.modal = ModalState::ExportResults {
                        path,
                        as_csv,
                        full_dataset,
                        batch_size,
                        delay_ms,
                        focused_field,
                    };
                }
                KeyCode::Up => {
                    let max_fields = if full_dataset { 3 } else { 1 };
                    focused_field = (focused_field + max_fields - 1) % max_fields;
                    self.modal = ModalState::ExportResults {
                        path,
                        as_csv,
                        full_dataset,
                        batch_size,
                        delay_ms,
                        focused_field,
                    };
                }
                KeyCode::Enter => {
                    if full_dataset {
                        let batch = batch_size.value.trim().parse::<u32>().unwrap_or(500).clamp(1, 5000);
                        let delay = delay_ms.value.trim().parse::<u64>().unwrap_or(50);
                        self.start_full_export(path.value, as_csv, batch, delay);
                    } else {
                        self.export_current_results(&path.value, as_csv);
                    }
                }
                _ => {
                    // Toggle full_dataset with Ctrl+Space or when on path? No, let's also allow Ctrl+A or BackTab?
                    // Wait: Space is valid in filenames? Rarely, but let's allow `F2` or `Space` when not on path,
                    // OR `Ctrl+D` anywhere in export modal to toggle full_dataset!
                    if key.modifiers == KeyModifiers::CONTROL && key.code == KeyCode::Char('d') {
                        full_dataset = !full_dataset;
                        if !full_dataset {
                            focused_field = 0;
                        }
                    } else {
                        match focused_field {
                            0 => {
                                if key.code == KeyCode::Char(' ') && key.modifiers == KeyModifiers::NONE {
                                    full_dataset = !full_dataset;
                                } else {
                                    path.handle_key(key);
                                }
                            }
                            1 => {
                                batch_size.handle_key(key);
                            }
                            2 => {
                                delay_ms.handle_key(key);
                            }
                            _ => {}
                        }
                    }
                    self.modal = ModalState::ExportResults {
                        path,
                        as_csv,
                        full_dataset,
                        batch_size,
                        delay_ms,
                        focused_field,
                    };
                }
            },
            ModalState::ProfileEditor(mut form) => {
                if form.editing {
                    match key.code {
                        KeyCode::Esc | KeyCode::Enter => {
                            form.editing = false;
                        }
                        KeyCode::Tab => {
                            form.focused_field = (form.focused_field + 1) % ProfileFormState::FIELD_COUNT;
                            if form.active_input_mut().is_none() {
                                form.editing = false;
                            }
                        }
                        _ => {
                            if let Some(inp) = form.active_input_mut() {
                                inp.handle_key(key);
                            }
                        }
                    }
                    self.modal = ModalState::ProfileEditor(form);
                    return;
                }

                match key.code {
                    KeyCode::Esc => {}
                    KeyCode::Down | KeyCode::Char('j') | KeyCode::Tab => {
                        form.focused_field = (form.focused_field + 1) % ProfileFormState::FIELD_COUNT;
                        self.modal = ModalState::ProfileEditor(form);
                    }
                    KeyCode::Up | KeyCode::Char('k') | KeyCode::BackTab => {
                        form.focused_field = (form.focused_field + ProfileFormState::FIELD_COUNT - 1)
                            % ProfileFormState::FIELD_COUNT;
                        self.modal = ModalState::ProfileEditor(form);
                    }
                    KeyCode::Char('i') | KeyCode::Enter => {
                        if !form.toggle_or_cycle_focused() {
                            form.editing = true;
                        }
                        self.modal = ModalState::ProfileEditor(form);
                    }
                    KeyCode::Char(' ') => {
                        form.toggle_or_cycle_focused();
                        self.modal = ModalState::ProfileEditor(form);
                    }
                    KeyCode::Char('t') | KeyCode::Char('T') => {
                        let candidate = form.to_profile();
                        form.test_status = Some((true, "Probando conexión...".to_string()));
                        let tx = self.action_tx.clone();
                        tokio::spawn(async move {
                            match SolrClient::new(candidate) {
                                Ok(c) => match c.system_info().await {
                                    Ok((info, ms)) => {
                                        let _ = tx.send(Action::TestConnectionResult {
                                            ok: true,
                                            message: format!(
                                                "OK ({}ms) - Solr {} ({})",
                                                ms,
                                                info.solr_version,
                                                info.mode.label()
                                            ),
                                        });
                                    }
                                    Err(e) => {
                                        let _ = tx.send(Action::TestConnectionResult {
                                            ok: false,
                                            message: format!("Error: {}", e),
                                        });
                                    }
                                },
                                Err(e) => {
                                    let _ = tx.send(Action::TestConnectionResult {
                                        ok: false,
                                        message: format!("Config inválida: {}", e),
                                    });
                                }
                            }
                        });
                        self.modal = ModalState::ProfileEditor(form);
                    }
                    KeyCode::Char('s') | KeyCode::Char('S') => {
                        let saved = form.to_profile();
                        let saved_name = saved.name.clone();
                        self.config
                            .upsert_profile(saved, form.original_name.as_deref());
                        if let Some(idx) = self.config.find_profile_index(&saved_name) {
                            self.active_profile_idx = idx;
                        }
                        if let Err(e) = self.config.save(&self.config_path) {
                            self.set_toast(format!("{}: {}", self.t().msg_cfg_err, e), true);
                        } else {
                            self.set_toast(format!("{}: '{}'", self.t().msg_profile_saved, saved_name), false);
                        }
                        self.connect_active_profile();
                    }
                    KeyCode::Char('n') | KeyCode::Char('N') => {
                        self.modal = ModalState::ProfileEditor(ProfileFormState::new_blank());
                    }
                    _ => {
                        self.modal = ModalState::ProfileEditor(form);
                    }
                }
            }
            ModalState::None => {}
        }
    }

    fn copy_to_clipboard(&mut self, text: &str, ok_msg: &str) {
        match arboard::Clipboard::new().and_then(|mut cb| cb.set_text(text.to_string())) {
            Ok(()) => self.set_toast(ok_msg, false),
            Err(e) => self.set_toast(format!("{}: {}", self.t().msg_clip_err, e), true),
        }
    }

    fn copy_curl_to_clipboard(&mut self) {
        if let (Some(client), Some(core)) = (&self.client, &self.active_core) {
            let cmd = client.build_curl_command(core, &self.query.to_params());
            let msg = self.t().msg_curl_copied;
            self.copy_to_clipboard(&cmd, msg);
        }
    }

    fn copy_selected_doc_to_clipboard(&mut self) {
        if let Some(res) = &self.query.result {
            if let Some(doc) = res.docs.get(self.query.selected_doc) {
                if let Ok(pretty) = serde_json::to_string_pretty(doc) {
                    let msg = self.t().msg_doc_copied;
                    self.copy_to_clipboard(&pretty, msg);
                }
            }
        }
    }

    fn open_export_modal(&mut self) {
        let core = self.active_core.as_deref().unwrap_or("solr");
        self.modal = ModalState::ExportResults {
            path: TextInput::new(format!("{}_results.json", core)),
            as_csv: false,
            full_dataset: false,
            batch_size: TextInput::new("500"),
            delay_ms: TextInput::new("50"),
            focused_field: 0,
        };
    }

    fn start_full_export(&mut self, path: String, as_csv: bool, batch_size: u32, delay_ms: u64) {
        let (Some(client), Some(core)) = (self.client.clone(), self.active_core.clone()) else {
            self.set_toast(self.t().msg_no_export_data, true);
            return;
        };
        if let Some(tok) = self.export_cancel.take() {
            tok.cancel();
        }
        let cancel = CancellationToken::new();
        self.export_cancel = Some(cancel.clone());

        let total_hint = self
            .query
            .result
            .as_ref()
            .map(|r| r.num_found)
            .unwrap_or(0);
        self.exporting = Some((0, total_hint));

        let params = self.query.to_params();
        let tx = self.action_tx.clone();
        let path_clone = path.clone();
        tokio::spawn(async move {
            let res = client
                .export_paginated(
                    &core,
                    &params,
                    &path_clone,
                    as_csv,
                    batch_size,
                    delay_ms,
                    cancel,
                    |exported, total| {
                        let _ = tx.send(Action::ExportProgress { exported, total });
                    },
                )
                .await;

            match res {
                Ok(exported) => {
                    let _ = tx.send(Action::ExportFinished {
                        path: path_clone,
                        exported,
                    });
                }
                Err(e) => {
                    let _ = tx.send(Action::ExportError(e.to_string()));
                }
            }
        });
    }

    fn export_current_results(&mut self, path: &str, as_csv: bool) {
        let Some(res) = &self.query.result else {
            self.set_toast(self.t().msg_no_export_data, true);
            return;
        };
        let write_res = if as_csv {
            let csv = docs_to_csv(&res.docs);
            std::fs::write(path, csv)
        } else {
            match serde_json::to_string_pretty(&res.docs) {
                Ok(json) => std::fs::write(path, json),
                Err(e) => {
                    self.set_toast(format!("{}: {}", self.t().msg_write_err, e), true);
                    return;
                }
            }
        };
        match write_res {
            Ok(()) => self.set_toast(format!("{} {}", self.t().msg_exported, path), false),
            Err(e) => self.set_toast(format!("{} {}: {}", self.t().msg_write_err, path, e), true),
        }
    }
}

pub fn docs_to_csv(docs: &[Value]) -> String {
    if docs.is_empty() {
        return String::new();
    }
    let mut headers: Vec<String> = Vec::new();
    for doc in docs {
        if let Some(obj) = doc.as_object() {
            for k in obj.keys() {
                if !headers.contains(k) {
                    headers.push(k.clone());
                }
            }
        }
    }
    let mut out = String::new();
    out.push_str(&headers.join(","));
    out.push('\n');
    for doc in docs {
        let row: Vec<String> = headers
            .iter()
            .map(|h| {
                let raw = match doc.get(h) {
                    None | Some(Value::Null) => String::new(),
                    Some(Value::String(s)) => s.clone(),
                    Some(other) => other.to_string(),
                };
                if raw.contains(',') || raw.contains('"') || raw.contains('\n') {
                    format!("\"{}\"", raw.replace('"', "\"\""))
                } else {
                    raw
                }
            })
            .collect();
        out.push_str(&row.join(","));
        out.push('\n');
    }
    out
}
