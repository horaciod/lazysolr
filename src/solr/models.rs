use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SolrMode {
    #[default]
    Unknown,
    Standalone,
    Cloud,
}

impl SolrMode {
    pub fn label(&self) -> &'static str {
        match self {
            SolrMode::Unknown => "Unknown",
            SolrMode::Standalone => "Standalone",
            SolrMode::Cloud => "SolrCloud",
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct SystemInfo {
    pub solr_version: String,
    pub lucene_version: String,
    pub mode: SolrMode,
    pub jvm_name: String,
    pub jvm_used_bytes: u64,
    pub jvm_total_bytes: u64,
    pub jvm_max_bytes: u64,
    pub jvm_used_pct: f64,
    pub os_name: String,
    pub processors: u64,
    pub system_load: f64,
    pub host: String,
}

#[derive(Debug, Clone, Default)]
pub struct CoreSummary {
    pub name: String,
    pub num_docs: u64,
    pub max_doc: u64,
    pub deleted_docs: u64,
    pub size_bytes: u64,
    pub size_human: String,
    pub uptime_ms: u64,
    pub instance_dir: String,
    pub data_dir: String,
    pub is_collection: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueryParams {
    pub q: String,
    pub fq: Vec<String>,
    pub fl: String,
    pub sort: String,
    pub rows: u32,
    pub start: u32,
    pub def_type: String,
    pub facet: bool,
    pub facet_fields: String,
    pub highlight: bool,
    pub highlight_fl: String,
    pub debug: bool,
    pub extra_params: String,
}

impl Default for QueryParams {
    fn default() -> Self {
        Self {
            q: "*:*".to_string(),
            fq: Vec::new(),
            fl: String::new(),
            sort: String::new(),
            rows: 20,
            start: 0,
            def_type: String::new(),
            facet: false,
            facet_fields: String::new(),
            highlight: false,
            highlight_fl: String::new(),
            debug: false,
            extra_params: String::new(),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct QueryResult {
    pub qtime_ms: u64,
    pub network_ms: u64,
    pub num_found: u64,
    pub start: u32,
    pub max_score: Option<f64>,
    pub docs: Vec<Value>,
    pub facets: Vec<(String, Vec<(String, u64)>)>,
    pub highlighting: Option<Value>,
    pub debug: Option<Value>,
    pub raw_json: Value,
}

#[derive(Debug, Clone, Default)]
pub struct SchemaInfo {
    pub name: String,
    pub unique_key: Option<String>,
    pub fields: Vec<SchemaField>,
    pub dynamic_fields: Vec<SchemaField>,
    pub field_types: Vec<SchemaFieldType>,
    pub copy_fields: Vec<CopyField>,
}

#[derive(Debug, Clone, Default)]
pub struct SchemaField {
    pub name: String,
    pub field_type: String,
    pub indexed: Option<bool>,
    pub stored: Option<bool>,
    pub doc_values: Option<bool>,
    pub multi_valued: Option<bool>,
    pub required: Option<bool>,
    pub omit_norms: Option<bool>,
    pub raw: Value,
}

#[derive(Debug, Clone, Default)]
pub struct SchemaFieldType {
    pub name: String,
    pub class_name: String,
    pub index_analyzer: Option<AnalyzerInfo>,
    pub query_analyzer: Option<AnalyzerInfo>,
    pub raw: Value,
}

#[derive(Debug, Clone, Default)]
pub struct AnalyzerInfo {
    pub char_filters: Vec<String>,
    pub tokenizer: Option<String>,
    pub filters: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct CopyField {
    pub source: String,
    pub dest: String,
    pub max_chars: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct TopTerm {
    pub term: String,
    pub count: u64,
}

#[derive(Debug, Clone)]
pub struct ConfigFileEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size: u64,
    pub modified: String,
}

#[derive(Debug, Clone, Default)]
pub struct CacheMetric {
    pub name: String,
    pub lookups: u64,
    pub hits: u64,
    pub hit_ratio: f64,
    pub size: u64,
    pub evictions: u64,
}

#[derive(Debug, Clone, Default)]
pub struct LogEntry {
    pub time: String,
    pub level: String,
    pub logger: String,
    pub core: String,
    pub message: String,
}

#[derive(Debug, Clone, Default)]
pub struct ClusterStatus {
    pub live_nodes: Vec<String>,
    pub collections: Vec<CloudCollection>,
}

#[derive(Debug, Clone, Default)]
pub struct CloudCollection {
    pub name: String,
    pub config_name: String,
    pub replication_factor: String,
    pub shards: Vec<CloudShard>,
}

#[derive(Debug, Clone, Default)]
pub struct CloudShard {
    pub name: String,
    pub state: String,
    pub range: String,
    pub replicas: Vec<CloudReplica>,
}

#[derive(Debug, Clone, Default)]
pub struct CloudReplica {
    pub name: String,
    pub core: String,
    pub node_name: String,
    pub state: String,
    pub is_leader: bool,
    pub replica_type: String,
}

#[derive(Debug, Clone, Default)]
pub struct ZkNodeInfo {
    pub path: String,
    pub data: String,
    pub children: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct AnalysisResult {
    pub target: String,
    pub index_stages: Vec<AnalysisStage>,
    pub query_stages: Vec<AnalysisStage>,
}

#[derive(Debug, Clone, Default)]
pub struct AnalysisStage {
    pub name: String,
    pub tokens: Vec<AnalysisToken>,
}

#[derive(Debug, Clone, Default)]
pub struct AnalysisToken {
    pub text: String,
    pub raw_bytes: String,
    pub position: u64,
    pub start: u64,
    pub end: u64,
    pub token_type: String,
    pub matched: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdminAction {
    Ping,
    Reload,
    Commit,
    Optimize,
}

impl AdminAction {
    pub fn label(&self) -> &'static str {
        match self {
            AdminAction::Ping => "Ping",
            AdminAction::Reload => "Reload Core/Collection",
            AdminAction::Commit => "Commit",
            AdminAction::Optimize => "Optimize",
        }
    }

    pub fn is_mutating(&self) -> bool {
        !matches!(self, AdminAction::Ping)
    }
}
