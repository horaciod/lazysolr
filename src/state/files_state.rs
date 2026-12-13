use crate::solr::ConfigFileEntry;
use crate::ui::components::TextInput;
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilesMode {
    Files,
    ConfigApi,
}

#[derive(Debug, Clone)]
pub struct FilesState {
    pub mode: FilesMode,
    pub current_dir: String,
    pub entries: Vec<ConfigFileEntry>,
    pub selected_idx: usize,
    pub opened_file: Option<String>,
    pub file_content: String,
    pub content_scroll: u16,
    pub config_json: Option<Value>,
    pub config_scroll: u16,
    pub search: TextInput,
    pub searching: bool,
    pub loading: bool,
    pub error: Option<String>,
}

impl Default for FilesState {
    fn default() -> Self {
        Self {
            mode: FilesMode::Files,
            current_dir: String::new(),
            entries: Vec::new(),
            selected_idx: 0,
            opened_file: None,
            file_content: String::new(),
            content_scroll: 0,
            config_json: None,
            config_scroll: 0,
            search: TextInput::new(""),
            searching: false,
            loading: false,
            error: None,
        }
    }
}
