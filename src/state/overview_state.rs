use crate::solr::{CacheMetric, LogEntry};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverviewSubTab {
    Metrics,
    Logs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevelFilter {
    All,
    Warn,
    Error,
}

impl LogLevelFilter {
    pub fn next(self) -> Self {
        match self {
            LogLevelFilter::All => LogLevelFilter::Warn,
            LogLevelFilter::Warn => LogLevelFilter::Error,
            LogLevelFilter::Error => LogLevelFilter::All,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            LogLevelFilter::All => "ALL",
            LogLevelFilter::Warn => "WARN+",
            LogLevelFilter::Error => "ERROR",
        }
    }

    pub fn matches(self, level: &str) -> bool {
        let up = level.to_uppercase();
        match self {
            LogLevelFilter::All => true,
            LogLevelFilter::Warn => up.contains("WARN") || up.contains("ERROR") || up.contains("FATAL"),
            LogLevelFilter::Error => up.contains("ERROR") || up.contains("FATAL"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct OverviewState {
    pub sub_tab: OverviewSubTab,
    pub caches: Vec<CacheMetric>,
    pub logs: Vec<LogEntry>,
    pub log_filter: LogLevelFilter,
    pub log_selected: usize,
    pub loading: bool,
}

impl Default for OverviewState {
    fn default() -> Self {
        Self {
            sub_tab: OverviewSubTab::Metrics,
            caches: Vec::new(),
            logs: Vec::new(),
            log_filter: LogLevelFilter::All,
            log_selected: 0,
            loading: false,
        }
    }
}

impl OverviewState {
    pub fn filtered_logs(&self) -> Vec<&LogEntry> {
        self.logs
            .iter()
            .filter(|l| self.log_filter.matches(&l.level))
            .collect()
    }
}
