use crate::solr::AnalysisResult;
use crate::ui::components::TextInput;

#[derive(Debug, Clone)]
pub struct AnalysisState {
    pub by_field_type: bool,
    pub target: TextInput,
    pub index_value: TextInput,
    pub query_value: TextInput,
    /// 0 = mode toggle, 1 = target, 2 = index_value, 3 = query_value, 4 = results
    pub focused: usize,
    pub editing: bool,
    pub result: Option<AnalysisResult>,
    pub scroll: u16,
    pub loading: bool,
    pub error: Option<String>,
}

impl Default for AnalysisState {
    fn default() -> Self {
        Self {
            by_field_type: false,
            target: TextInput::new("text_general"),
            index_value: TextInput::new("Apache Solr is blazingly fast!"),
            query_value: TextInput::new("fast solr"),
            focused: 1,
            editing: false,
            result: None,
            scroll: 0,
            loading: false,
            error: None,
        }
    }
}

impl AnalysisState {
    pub fn active_input_mut(&mut self) -> Option<&mut TextInput> {
        match self.focused {
            1 => Some(&mut self.target),
            2 => Some(&mut self.index_value),
            3 => Some(&mut self.query_value),
            _ => None,
        }
    }
}
