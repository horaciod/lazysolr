pub mod analysis_state;
pub mod cloud_state;
pub mod files_state;
pub mod overview_state;
pub mod query_state;
pub mod schema_state;

use crate::config::{AuthType, EnvKind, SolrProfile};
use crate::solr::AdminAction;
use crate::ui::components::TextInput;
use serde_json::Value;
use std::time::Instant;

pub use analysis_state::AnalysisState;
pub use cloud_state::{CloudState, CloudSubTab};
pub use files_state::{FilesMode, FilesState};
pub use overview_state::{LogLevelFilter, OverviewState, OverviewSubTab};
pub use query_state::{ParamField, QueryFocus, QueryState, ResultViewMode};
pub use schema_state::{SchemaCategory, SchemaListItem, SchemaState};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveTab {
    Query,
    Schema,
    Files,
    Overview,
    Cloud,
    Analysis,
}

impl ActiveTab {
    pub const ALL: &'static [ActiveTab] = &[
        ActiveTab::Query,
        ActiveTab::Schema,
        ActiveTab::Files,
        ActiveTab::Overview,
        ActiveTab::Cloud,
        ActiveTab::Analysis,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ActiveTab::Query => "[1] Query",
            ActiveTab::Schema => "[2] Schema",
            ActiveTab::Files => "[3] Config/Files",
            ActiveTab::Overview => "[4] Overview",
            ActiveTab::Cloud => "[5] Cloud",
            ActiveTab::Analysis => "[6] Analysis",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusPane {
    SidebarProfiles,
    SidebarCores,
    Main,
}

#[derive(Debug, Clone)]
pub struct Toast {
    pub message: String,
    pub is_error: bool,
    pub expires_at: Instant,
}

#[derive(Debug, Clone)]
pub struct ProfileFormState {
    pub original_name: Option<String>,
    pub name: TextInput,
    pub env: EnvKind,
    pub scheme: TextInput,
    pub host: TextInput,
    pub port: TextInput,
    pub base_path: TextInput,
    pub auth_type: AuthType,
    pub username: TextInput,
    pub password: TextInput,
    pub password_env: TextInput,
    pub token: TextInput,
    pub timeout_ms: TextInput,
    pub default_core: TextInput,
    pub read_only: bool,
    pub insecure_tls: bool,
    pub focused_field: usize,
    pub editing: bool,
    pub test_status: Option<(bool, String)>,
}

impl ProfileFormState {
    pub const FIELD_COUNT: usize = 15;

    pub fn from_profile(p: &SolrProfile, is_edit: bool) -> Self {
        Self {
            original_name: if is_edit { Some(p.name.clone()) } else { None },
            name: TextInput::new(&p.name),
            env: p.env,
            scheme: TextInput::new(&p.scheme),
            host: TextInput::new(&p.host),
            port: TextInput::new(p.port.to_string()),
            base_path: TextInput::new(&p.base_path),
            auth_type: p.auth_type,
            username: TextInput::new(p.username.clone().unwrap_or_default()),
            password: TextInput::masked(p.password.clone().unwrap_or_default()),
            password_env: TextInput::new(p.password_env.clone().unwrap_or_default()),
            token: TextInput::masked(p.token.clone().unwrap_or_default()),
            timeout_ms: TextInput::new(p.timeout_ms.to_string()),
            default_core: TextInput::new(p.default_core.clone().unwrap_or_default()),
            read_only: p.read_only,
            insecure_tls: p.insecure_tls,
            focused_field: 0,
            editing: false,
            test_status: None,
        }
    }

    pub fn new_blank() -> Self {
        let mut p = SolrProfile::default();
        p.name = "new-solr".to_string();
        Self::from_profile(&p, false)
    }

    pub fn to_profile(&self) -> SolrProfile {
        let non_empty = |s: &str| {
            let t = s.trim();
            if t.is_empty() {
                None
            } else {
                Some(t.to_string())
            }
        };
        SolrProfile {
            name: if self.name.value.trim().is_empty() {
                "unnamed".to_string()
            } else {
                self.name.value.trim().to_string()
            },
            env: self.env,
            url: None,
            scheme: if self.scheme.value.trim().is_empty() {
                "http".to_string()
            } else {
                self.scheme.value.trim().to_string()
            },
            host: if self.host.value.trim().is_empty() {
                "localhost".to_string()
            } else {
                self.host.value.trim().to_string()
            },
            port: self.port.value.trim().parse().unwrap_or(8983),
            base_path: if self.base_path.value.trim().is_empty() {
                "/solr".to_string()
            } else {
                self.base_path.value.trim().to_string()
            },
            auth_type: self.auth_type,
            username: non_empty(&self.username.value),
            password: non_empty(&self.password.value),
            password_env: non_empty(&self.password_env.value),
            password_cmd: None,
            token: non_empty(&self.token.value),
            token_env: None,
            timeout_ms: self.timeout_ms.value.trim().parse().unwrap_or(10_000),
            insecure_tls: self.insecure_tls,
            ca_cert_path: None,
            default_core: non_empty(&self.default_core.value),
            read_only: self.read_only,
        }
    }

    pub fn active_input_mut(&mut self) -> Option<&mut TextInput> {
        match self.focused_field {
            0 => Some(&mut self.name),
            2 => Some(&mut self.scheme),
            3 => Some(&mut self.host),
            4 => Some(&mut self.port),
            5 => Some(&mut self.base_path),
            7 => Some(&mut self.username),
            8 => Some(&mut self.password),
            9 => Some(&mut self.password_env),
            10 => Some(&mut self.token),
            11 => Some(&mut self.timeout_ms),
            12 => Some(&mut self.default_core),
            _ => None,
        }
    }

    pub fn toggle_or_cycle_focused(&mut self) -> bool {
        match self.focused_field {
            1 => {
                self.env = self.env.next();
                true
            }
            6 => {
                self.auth_type = self.auth_type.next();
                true
            }
            13 => {
                self.read_only = !self.read_only;
                true
            }
            14 => {
                self.insecure_tls = !self.insecure_tls;
                true
            }
            _ => false,
        }
    }
}

#[derive(Debug, Clone)]
pub enum ModalState {
    None,
    Help,
    ProfileEditor(ProfileFormState),
    History {
        selected: usize,
        favorites_only: bool,
    },
    ConfirmAdmin {
        action: AdminAction,
        core: String,
    },
    DocViewer {
        title: String,
        doc: Value,
        scroll: u16,
    },
    ExportResults {
        path: TextInput,
        as_csv: bool,
        full_dataset: bool,
        batch_size: TextInput,
        delay_ms: TextInput,
        focused_field: usize,
    },
}
