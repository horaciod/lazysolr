use crate::solr::{QueryParams, QueryResult};
use crate::ui::components::TextInput;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueryFocus {
    Params,
    Results,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamField {
    Q,
    Fq,
    Fl,
    Sort,
    Rows,
    DefType,
    Facet,
    FacetFields,
    Highlight,
    Debug,
    ExtraParams,
}

impl ParamField {
    pub const ALL: &'static [ParamField] = &[
        ParamField::Q,
        ParamField::Fq,
        ParamField::Fl,
        ParamField::Sort,
        ParamField::Rows,
        ParamField::DefType,
        ParamField::Facet,
        ParamField::FacetFields,
        ParamField::Highlight,
        ParamField::Debug,
        ParamField::ExtraParams,
    ];

    pub fn next(self) -> Self {
        let idx = Self::ALL.iter().position(|&f| f == self).unwrap_or(0);
        Self::ALL[(idx + 1) % Self::ALL.len()]
    }

    pub fn prev(self) -> Self {
        let idx = Self::ALL.iter().position(|&f| f == self).unwrap_or(0);
        Self::ALL[(idx + Self::ALL.len() - 1) % Self::ALL.len()]
    }

    pub fn is_toggle(self) -> bool {
        matches!(self, ParamField::Facet | ParamField::Highlight | ParamField::Debug)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResultViewMode {
    Table,
    Json,
    Facets,
    Debug,
}

impl ResultViewMode {
    pub fn next(self) -> Self {
        match self {
            ResultViewMode::Table => ResultViewMode::Json,
            ResultViewMode::Json => ResultViewMode::Facets,
            ResultViewMode::Facets => ResultViewMode::Debug,
            ResultViewMode::Debug => ResultViewMode::Table,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ResultViewMode::Table => "Tabla",
            ResultViewMode::Json => "JSON",
            ResultViewMode::Facets => "Facets",
            ResultViewMode::Debug => "Debug/HL",
        }
    }
}

#[derive(Debug, Clone)]
pub struct QueryState {
    pub focus: QueryFocus,
    pub active_field: ParamField,
    pub editing: bool,

    pub q: TextInput,
    /// Multiple fq values separated by `;;` in the single-line editor for speed.
    pub fq: TextInput,
    pub fl: TextInput,
    pub sort: TextInput,
    pub rows: TextInput,
    pub def_type: TextInput,
    pub facet: bool,
    pub facet_fields: TextInput,
    pub highlight: bool,
    pub debug: bool,
    pub extra_params: TextInput,
    pub start: u32,

    pub view_mode: ResultViewMode,
    pub selected_doc: usize,
    pub col_offset: usize,
    pub json_scroll: u16,
    pub result_search: TextInput,
    pub searching_results: bool,

    pub result: Option<QueryResult>,
    pub loading: bool,
    pub error: Option<String>,
}

impl Default for QueryState {
    fn default() -> Self {
        Self {
            focus: QueryFocus::Params,
            active_field: ParamField::Q,
            editing: false,
            q: TextInput::new("*:*"),
            fq: TextInput::new(""),
            fl: TextInput::new(""),
            sort: TextInput::new(""),
            rows: TextInput::new("20"),
            def_type: TextInput::new(""),
            facet: false,
            facet_fields: TextInput::new(""),
            highlight: false,
            debug: false,
            extra_params: TextInput::new(""),
            start: 0,
            view_mode: ResultViewMode::Table,
            selected_doc: 0,
            col_offset: 0,
            json_scroll: 0,
            result_search: TextInput::new(""),
            searching_results: false,
            result: None,
            loading: false,
            error: None,
        }
    }
}

impl QueryState {
    pub fn to_params(&self) -> QueryParams {
        let rows = self.rows.value.trim().parse::<u32>().unwrap_or(20).clamp(1, 1000);
        let fq: Vec<String> = self
            .fq
            .value
            .split(";;")
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        QueryParams {
            q: self.q.value.clone(),
            fq,
            fl: self.fl.value.clone(),
            sort: self.sort.value.clone(),
            rows,
            start: self.start,
            def_type: self.def_type.value.clone(),
            facet: self.facet,
            facet_fields: self.facet_fields.value.clone(),
            highlight: self.highlight,
            highlight_fl: self.fl.value.clone(),
            debug: self.debug,
            extra_params: self.extra_params.value.clone(),
        }
    }

    pub fn active_input_mut(&mut self) -> Option<&mut TextInput> {
        match self.active_field {
            ParamField::Q => Some(&mut self.q),
            ParamField::Fq => Some(&mut self.fq),
            ParamField::Fl => Some(&mut self.fl),
            ParamField::Sort => Some(&mut self.sort),
            ParamField::Rows => Some(&mut self.rows),
            ParamField::DefType => Some(&mut self.def_type),
            ParamField::FacetFields => Some(&mut self.facet_fields),
            ParamField::ExtraParams => Some(&mut self.extra_params),
            ParamField::Facet | ParamField::Highlight | ParamField::Debug => None,
        }
    }

    pub fn toggle_active_bool(&mut self) {
        match self.active_field {
            ParamField::Facet => self.facet = !self.facet,
            ParamField::Highlight => self.highlight = !self.highlight,
            ParamField::Debug => self.debug = !self.debug,
            _ => {}
        }
    }

    pub fn rows_per_page(&self) -> u32 {
        self.rows.value.trim().parse::<u32>().unwrap_or(20).clamp(1, 1000)
    }

    pub fn next_page(&mut self) -> bool {
        if let Some(res) = &self.result {
            let next_start = self.start.saturating_add(self.rows_per_page());
            if (next_start as u64) < res.num_found {
                self.start = next_start;
                self.selected_doc = 0;
                self.json_scroll = 0;
                return true;
            }
        }
        false
    }

    pub fn prev_page(&mut self) -> bool {
        if self.start > 0 {
            self.start = self.start.saturating_sub(self.rows_per_page());
            self.selected_doc = 0;
            self.json_scroll = 0;
            return true;
        }
        false
    }
}
