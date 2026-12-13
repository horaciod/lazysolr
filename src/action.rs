use crate::solr::{
    AnalysisResult, CacheMetric, ClusterStatus, ConfigFileEntry, CoreSummary, LogEntry,
    QueryResult, SchemaInfo, SystemInfo, TopTerm, ZkNodeInfo,
};
use serde_json::Value;

#[derive(Debug)]
pub enum Action {
    // Connection & System
    Connected {
        profile_name: String,
        system_info: SystemInfo,
        latency_ms: u64,
    },
    ConnectionError {
        profile_name: String,
        error: String,
    },
    TestConnectionResult {
        ok: bool,
        message: String,
    },
    CoresLoaded {
        cores: Vec<CoreSummary>,
    },
    CoresError(String),

    // Query View
    QueryLoaded(QueryResult),
    QueryError(String),

    // Schema View
    SchemaLoaded(SchemaInfo),
    SchemaError(String),
    TopTermsLoaded {
        field: String,
        terms: Vec<TopTerm>,
    },
    TopTermsError(String),

    // Files & Config View
    FilesListed {
        dir: String,
        entries: Vec<ConfigFileEntry>,
    },
    FileContentLoaded {
        path: String,
        content: String,
    },
    ConfigLoaded(Value),
    FilesError(String),

    // Overview / Admin / Logs
    CacheMetricsLoaded(Vec<CacheMetric>),
    LogsLoaded(Vec<LogEntry>),
    AdminActionSuccess(String),
    AdminActionError(String),

    // SolrCloud
    ClusterStatusLoaded(ClusterStatus),
    ZkNodeLoaded(ZkNodeInfo),
    CloudError(String),

    // Analysis
    AnalysisLoaded(AnalysisResult),
    AnalysisError(String),

    // Paginated Export
    ExportProgress {
        exported: usize,
        total: u64,
    },
    ExportFinished {
        path: String,
        exported: usize,
    },
    ExportError(String),
}
