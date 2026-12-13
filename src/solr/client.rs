use crate::config::{AuthType, SolrProfile};
use crate::solr::models::*;
use anyhow::{anyhow, Context, Result};
use reqwest::{Client, RequestBuilder};
use serde_json::Value;
use std::collections::HashSet;
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct SolrClient {
    http: Client,
    profile: SolrProfile,
    base_url: String,
}

impl SolrClient {
    pub fn new(profile: SolrProfile) -> Result<Self> {
        let base_url = profile.base_url()?;
        let mut builder = Client::builder()
            .timeout(Duration::from_millis(profile.timeout_ms.max(500)))
            .pool_idle_timeout(Duration::from_secs(60))
            .user_agent(format!("lazysolr/{}", env!("CARGO_PKG_VERSION")));

        if profile.insecure_tls {
            builder = builder.danger_accept_invalid_certs(true);
        }

        if let Some(ca_path) = &profile.ca_cert_path {
            if !ca_path.trim().is_empty() {
                let pem = std::fs::read(ca_path)
                    .with_context(|| format!("Failed to read CA cert at {}", ca_path))?;
                let cert = reqwest::Certificate::from_pem(&pem)
                    .with_context(|| format!("Invalid PEM CA cert at {}", ca_path))?;
                builder = builder.add_root_certificate(cert);
            }
        }

        let http = builder.build().context("Failed to build HTTP client")?;
        Ok(Self {
            http,
            profile,
            base_url,
        })
    }

    pub fn profile(&self) -> &SolrProfile {
        &self.profile
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    fn apply_auth(&self, req: RequestBuilder) -> RequestBuilder {
        match self.profile.auth_type {
            AuthType::None => req,
            AuthType::Basic => {
                let user = self.profile.username.clone().unwrap_or_default();
                let pass = self.profile.resolve_password();
                req.basic_auth(user, pass)
            }
            AuthType::Bearer => {
                if let Some(token) = self.profile.resolve_token() {
                    req.bearer_auth(token)
                } else {
                    req
                }
            }
        }
    }

    async fn get_json<K: AsRef<str>>(&self, path: &str, params: &[(K, String)]) -> Result<Value> {
        let url = format!("{}{}", self.base_url, path);
        let pairs: Vec<(&str, &str)> = params
            .iter()
            .map(|(k, v)| (k.as_ref(), v.as_str()))
            .collect();
        let req = self.apply_auth(self.http.get(&url).query(&pairs));
        let resp = req
            .send()
            .await
            .with_context(|| format!("Network error requesting {}", url))?;

        let status = resp.status();
        let text = resp
            .text()
            .await
            .context("Failed to read response body from Solr")?;

        if !status.is_success() {
            // Try to extract Solr error.msg
            if let Ok(v) = serde_json::from_str::<Value>(&text) {
                if let Some(msg) = v.pointer("/error/msg").and_then(|m| m.as_str()) {
                    return Err(anyhow!("Solr HTTP {}: {}", status.as_u16(), msg));
                }
            }
            let snippet: String = text.chars().take(240).collect();
            return Err(anyhow!("Solr HTTP {}: {}", status.as_u16(), snippet));
        }

        serde_json::from_str::<Value>(&text)
            .with_context(|| format!("Invalid JSON from {}", url))
    }

    async fn get_text(&self, path: &str, params: &[(&str, String)]) -> Result<String> {
        let url = format!("{}{}", self.base_url, path);
        let req = self.apply_auth(self.http.get(&url).query(params));
        let resp = req
            .send()
            .await
            .with_context(|| format!("Network error requesting {}", url))?;

        let status = resp.status();
        let text = resp
            .text()
            .await
            .context("Failed to read text body from Solr")?;

        if !status.is_success() {
            let snippet: String = text.chars().take(240).collect();
            return Err(anyhow!("Solr HTTP {}: {}", status.as_u16(), snippet));
        }
        Ok(text)
    }

    /// Tests connectivity and returns `(SystemInfo, latency_ms)`.
    pub async fn system_info(&self) -> Result<(SystemInfo, u64)> {
        let start = Instant::now();
        let json = self
            .get_json("/admin/info/system", &[("wt", "json".into())])
            .await?;
        let latency = start.elapsed().as_millis() as u64;

        let mode_str = json
            .get("mode")
            .and_then(|v| v.as_str())
            .unwrap_or("std")
            .to_lowercase();
        let mode = if mode_str.contains("cloud") {
            SolrMode::Cloud
        } else {
            SolrMode::Standalone
        };

        let solr_version = json
            .pointer("/lucene/solr-spec-version")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown")
            .to_string();
        let lucene_version = json
            .pointer("/lucene/lucene-spec-version")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown")
            .to_string();

        let jvm_name = json
            .pointer("/jvm/name")
            .and_then(|v| v.as_str())
            .unwrap_or("JVM")
            .to_string();
        let jvm_used_bytes = json
            .pointer("/jvm/memory/raw/used")
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        let jvm_total_bytes = json
            .pointer("/jvm/memory/raw/total")
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        let jvm_max_bytes = json
            .pointer("/jvm/memory/raw/max")
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        let jvm_used_pct = json
            .pointer("/jvm/memory/raw/used%")
            .and_then(|v| v.as_f64())
            .unwrap_or_else(|| {
                if jvm_max_bytes > 0 {
                    (jvm_used_bytes as f64 / jvm_max_bytes as f64) * 100.0
                } else {
                    0.0
                }
            });

        let os_name = json
            .pointer("/system/name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let processors = json
            .pointer("/jvm/processors")
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        let system_load = json
            .pointer("/system/systemLoadAverage")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0);
        let host = json
            .get("core_root")
            .or_else(|| json.get("node"))
            .and_then(|v| v.as_str())
            .unwrap_or(&self.profile.host)
            .to_string();

        Ok((
            SystemInfo {
                solr_version,
                lucene_version,
                mode,
                jvm_name,
                jvm_used_bytes,
                jvm_total_bytes,
                jvm_max_bytes,
                jvm_used_pct,
                os_name,
                processors,
                system_load,
                host,
            },
            latency,
        ))
    }

    /// Lists cores (Standalone) or collections (SolrCloud, with fallback to cores).
    pub async fn list_cores_or_collections(&self, mode: SolrMode) -> Result<Vec<CoreSummary>> {
        if mode == SolrMode::Cloud {
            if let Ok(cols) = self.list_collections().await {
                if !cols.is_empty() {
                    return Ok(cols);
                }
            }
        }
        self.list_cores().await
    }

    pub async fn list_cores(&self) -> Result<Vec<CoreSummary>> {
        let json = self
            .get_json(
                "/admin/cores",
                &[("action", "STATUS".into()), ("wt", "json".into())],
            )
            .await?;

        let mut list = Vec::new();
        if let Some(status_obj) = json.get("status").and_then(|v| v.as_object()) {
            for (name, val) in status_obj {
                let index = val.get("index");
                let num_docs = index
                    .and_then(|i| i.get("numDocs"))
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0);
                let max_doc = index
                    .and_then(|i| i.get("maxDoc"))
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0);
                let deleted_docs = index
                    .and_then(|i| i.get("deletedDocs"))
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0);
                let size_bytes = index
                    .and_then(|i| i.get("sizeInBytes"))
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0);
                let size_human = index
                    .and_then(|i| i.get("size"))
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| format_bytes(size_bytes));
                let uptime_ms = val.get("uptime").and_then(|v| v.as_u64()).unwrap_or(0);
                let instance_dir = val
                    .get("instanceDir")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let data_dir = val
                    .get("dataDir")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();

                list.push(CoreSummary {
                    name: name.clone(),
                    num_docs,
                    max_doc,
                    deleted_docs,
                    size_bytes,
                    size_human,
                    uptime_ms,
                    instance_dir,
                    data_dir,
                    is_collection: false,
                });
            }
        }
        list.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(list)
    }

    pub async fn list_collections(&self) -> Result<Vec<CoreSummary>> {
        let json = self
            .get_json(
                "/admin/collections",
                &[("action", "LIST".into()), ("wt", "json".into())],
            )
            .await?;

        let mut list = Vec::new();
        if let Some(arr) = json.get("collections").and_then(|v| v.as_array()) {
            for item in arr {
                if let Some(name) = item.as_str() {
                    list.push(CoreSummary {
                        name: name.to_string(),
                        is_collection: true,
                        ..Default::default()
                    });
                }
            }
        }
        list.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(list)
    }

    pub async fn query_select(&self, core: &str, params: &QueryParams) -> Result<QueryResult> {
        let qp = build_select_params(params);
        let path = format!("/{}/select", core);
        let start = Instant::now();
        let json = self.get_json(&path, &qp).await?;
        let network_ms = start.elapsed().as_millis() as u64;

        let qtime_ms = json
            .pointer("/responseHeader/QTime")
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        let num_found = json
            .pointer("/response/numFound")
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        let start_offset = json
            .pointer("/response/start")
            .and_then(|v| v.as_u64())
            .unwrap_or(0) as u32;
        let max_score = json.pointer("/response/maxScore").and_then(|v| v.as_f64());

        let docs = json
            .pointer("/response/docs")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();

        // Parse facet_fields
        let mut facets = Vec::new();
        if let Some(ff) = json
            .pointer("/facet_counts/facet_fields")
            .and_then(|v| v.as_object())
        {
            for (field, val) in ff {
                let mut pairs = Vec::new();
                if let Some(arr) = val.as_array() {
                    let mut iter = arr.iter();
                    while let (Some(k), Some(c)) = (iter.next(), iter.next()) {
                        let term = k.as_str().unwrap_or("").to_string();
                        let count = c.as_u64().unwrap_or(0);
                        pairs.push((term, count));
                    }
                } else if let Some(obj) = val.as_object() {
                    for (term, c) in obj {
                        pairs.push((term.clone(), c.as_u64().unwrap_or(0)));
                    }
                }
                facets.push((field.clone(), pairs));
            }
        }

        let highlighting = json.get("highlighting").cloned();
        let debug = json.get("debug").cloned();

        Ok(QueryResult {
            qtime_ms,
            network_ms,
            num_found,
            start: start_offset,
            max_score,
            docs,
            facets,
            highlighting,
            debug,
            raw_json: json,
        })
    }

    pub fn build_curl_command(&self, core: &str, params: &QueryParams) -> String {
        let qp = build_select_params(params);
        let mut url = format!("{}/{}/select", self.base_url, core);
        if let Ok(mut parsed) = url::Url::parse(&url) {
            {
                let mut pairs = parsed.query_pairs_mut();
                for (k, v) in &qp {
                    pairs.append_pair(k, v);
                }
            }
            url = parsed.to_string();
        }
        let mut parts = vec!["curl".to_string(), "-sS".to_string()];
        if self.profile.insecure_tls {
            parts.push("-k".to_string());
        }
        match self.profile.auth_type {
            AuthType::None => {}
            AuthType::Basic => {
                let user = self.profile.username.as_deref().unwrap_or("user");
                parts.push(format!("-u '{}:****'", user));
            }
            AuthType::Bearer => {
                parts.push("-H 'Authorization: Bearer ****'".to_string());
            }
        }
        parts.push(format!("'{}'", url));
        parts.join(" ")
    }

    pub async fn get_schema(&self, core: &str) -> Result<SchemaInfo> {
        let path = format!("/{}/schema", core);
        let json = self.get_json(&path, &[("wt", "json".into())]).await?;
        let schema = json.get("schema").unwrap_or(&json);

        let name = schema
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("default")
            .to_string();
        let unique_key = schema
            .get("uniqueKey")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());

        let fields = parse_schema_fields(schema.get("fields"));
        let dynamic_fields = parse_schema_fields(schema.get("dynamicFields"));

        let mut field_types = Vec::new();
        if let Some(arr) = schema.get("fieldTypes").and_then(|v| v.as_array()) {
            for ft in arr {
                let ft_name = ft
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let class_name = ft
                    .get("class")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();

                let default_analyzer = ft.get("analyzer").map(parse_analyzer);
                let index_analyzer = ft
                    .get("indexAnalyzer")
                    .map(parse_analyzer)
                    .or_else(|| default_analyzer.clone());
                let query_analyzer = ft
                    .get("queryAnalyzer")
                    .map(parse_analyzer)
                    .or(default_analyzer);

                field_types.push(SchemaFieldType {
                    name: ft_name,
                    class_name,
                    index_analyzer,
                    query_analyzer,
                    raw: ft.clone(),
                });
            }
        }
        field_types.sort_by(|a, b| a.name.cmp(&b.name));

        let mut copy_fields = Vec::new();
        if let Some(arr) = schema.get("copyFields").and_then(|v| v.as_array()) {
            for cf in arr {
                copy_fields.push(CopyField {
                    source: cf
                        .get("source")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                    dest: cf
                        .get("dest")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                    max_chars: cf.get("maxChars").and_then(|v| v.as_u64()),
                });
            }
        }

        Ok(SchemaInfo {
            name,
            unique_key,
            fields,
            dynamic_fields,
            field_types,
            copy_fields,
        })
    }

    pub async fn get_luke_top_terms(
        &self,
        core: &str,
        field: &str,
        num_terms: u32,
    ) -> Result<Vec<TopTerm>> {
        let path = format!("/{}/admin/luke", core);
        let json = self
            .get_json(
                &path,
                &[
                    ("fl", field.to_string()),
                    ("numTerms", num_terms.to_string()),
                    ("wt", "json".into()),
                ],
            )
            .await?;

        let mut terms = Vec::new();
        if let Some(top) = json
            .pointer(&format!("/fields/{}/topTerms", field))
            .or_else(|| json.get("fields").and_then(|f| f.get(field)).and_then(|f| f.get("topTerms")))
        {
            if let Some(arr) = top.as_array() {
                let mut iter = arr.iter();
                while let (Some(t), Some(c)) = (iter.next(), iter.next()) {
                    terms.push(TopTerm {
                        term: t.as_str().unwrap_or("").to_string(),
                        count: c.as_u64().unwrap_or(0),
                    });
                }
            } else if let Some(obj) = top.as_object() {
                for (t, c) in obj {
                    terms.push(TopTerm {
                        term: t.clone(),
                        count: c.as_u64().unwrap_or(0),
                    });
                }
                terms.sort_by(|a, b| b.count.cmp(&a.count));
            }
        }
        Ok(terms)
    }

    pub async fn list_files(&self, core: &str, dir_path: &str) -> Result<Vec<ConfigFileEntry>> {
        let path = format!("/{}/admin/file", core);
        let mut params = vec![("wt", "json".to_string())];
        if !dir_path.is_empty() {
            params.push(("file", dir_path.to_string()));
        }
        let json = self.get_json(&path, &params).await?;

        let mut entries = Vec::new();
        if let Some(files) = json.get("files").and_then(|v| v.as_object()) {
            for (name, meta) in files {
                let is_dir = meta
                    .get("directory")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let size = meta.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
                let modified = meta
                    .get("modified")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let full_path = if dir_path.is_empty() {
                    name.clone()
                } else {
                    format!("{}/{}", dir_path.trim_end_matches('/'), name)
                };
                entries.push(ConfigFileEntry {
                    name: name.clone(),
                    path: full_path,
                    is_dir,
                    size,
                    modified,
                });
            }
        }
        entries.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| a.name.cmp(&b.name)));
        Ok(entries)
    }

    pub async fn get_file_content(&self, core: &str, file_path: &str) -> Result<String> {
        let path = format!("/{}/admin/file", core);
        self.get_text(
            &path,
            &[
                ("file", file_path.to_string()),
                ("contentType", "text/plain;charset=utf-8".into()),
            ],
        )
        .await
    }

    pub async fn get_config(&self, core: &str) -> Result<Value> {
        let path = format!("/{}/config", core);
        self.get_json(&path, &[("wt", "json".into())]).await
    }

    pub async fn get_cache_metrics(&self, core: &str) -> Result<Vec<CacheMetric>> {
        let path = format!("/{}/admin/mbeans", core);
        let json = self
            .get_json(
                &path,
                &[
                    ("stats", "true".into()),
                    ("cat", "CACHE".into()),
                    ("wt", "json".into()),
                ],
            )
            .await?;

        let mut metrics = Vec::new();
        if let Some(mbeans) = json.get("solr-mbeans").and_then(|v| v.as_array()) {
            let mut iter = mbeans.iter();
            while let (Some(cat), Some(data)) = (iter.next(), iter.next()) {
                if cat.as_str() == Some("CACHE") {
                    if let Some(obj) = data.as_object() {
                        for (cache_name, entry) in obj {
                            if let Some(stats) = entry.get("stats").and_then(|s| s.as_object()) {
                                let lookups = find_stat_u64(stats, &["lookups", "CACHE.searcher.filterCache.lookups"]);
                                let hits = find_stat_u64(stats, &["hits"]);
                                let hit_ratio = find_stat_f64(stats, &["hitratio"]);
                                let size = find_stat_u64(stats, &["size"]);
                                let evictions = find_stat_u64(stats, &["evictions"]);
                                metrics.push(CacheMetric {
                                    name: cache_name.clone(),
                                    lookups,
                                    hits,
                                    hit_ratio,
                                    size,
                                    evictions,
                                });
                            }
                        }
                    }
                }
            }
        }
        metrics.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(metrics)
    }

    pub async fn get_logs(&self, since: u64) -> Result<Vec<LogEntry>> {
        let json = self
            .get_json(
                "/admin/info/logging",
                &[("since", since.to_string()), ("wt", "json".into())],
            )
            .await?;

        let mut logs = Vec::new();
        if let Some(docs) = json.pointer("/history/docs").and_then(|v| v.as_array()) {
            for doc in docs {
                logs.push(LogEntry {
                    time: doc
                        .get("time")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                    level: doc
                        .get("level")
                        .and_then(|v| v.as_str())
                        .unwrap_or("INFO")
                        .to_string(),
                    logger: doc
                        .get("logger")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                    core: doc
                        .get("core")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                    message: doc
                        .get("message")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                });
            }
        }
        logs.reverse();
        Ok(logs)
    }

    pub async fn run_admin_action(
        &self,
        core: &str,
        mode: SolrMode,
        action: AdminAction,
    ) -> Result<String> {
        if self.profile.read_only && action.is_mutating() {
            return Err(anyhow!(
                "Profile '{}' is read-only. Action '{}' is blocked.",
                self.profile.name,
                action.label()
            ));
        }

        match action {
            AdminAction::Ping => {
                let start = Instant::now();
                let json = self
                    .get_json(&format!("/{}/admin/ping", core), &[("wt", "json".into())])
                    .await?;
                let status = json
                    .get("status")
                    .and_then(|v| v.as_str())
                    .unwrap_or("OK");
                Ok(format!(
                    "Ping {} -> {} ({}ms)",
                    core,
                    status,
                    start.elapsed().as_millis()
                ))
            }
            AdminAction::Reload => {
                if mode == SolrMode::Cloud {
                    self.get_json(
                        "/admin/collections",
                        &[
                            ("action", "RELOAD".into()),
                            ("name", core.to_string()),
                            ("wt", "json".into()),
                        ],
                    )
                    .await?;
                } else {
                    self.get_json(
                        "/admin/cores",
                        &[
                            ("action", "RELOAD".into()),
                            ("core", core.to_string()),
                            ("wt", "json".into()),
                        ],
                    )
                    .await?;
                }
                Ok(format!("Reloaded '{}' successfully", core))
            }
            AdminAction::Commit => {
                self.get_json(
                    &format!("/{}/update", core),
                    &[("commit", "true".into()), ("wt", "json".into())],
                )
                .await?;
                Ok(format!("Committed '{}' successfully", core))
            }
            AdminAction::Optimize => {
                self.get_json(
                    &format!("/{}/update", core),
                    &[("optimize", "true".into()), ("wt", "json".into())],
                )
                .await?;
                Ok(format!("Optimized '{}' successfully", core))
            }
        }
    }

    pub async fn get_cluster_status(&self) -> Result<ClusterStatus> {
        let json = self
            .get_json(
                "/admin/collections",
                &[("action", "CLUSTERSTATUS".into()), ("wt", "json".into())],
            )
            .await?;

        let cluster = json.get("cluster").unwrap_or(&json);
        let live_nodes = cluster
            .get("live_nodes")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default();

        let mut collections = Vec::new();
        if let Some(cols) = cluster.get("collections").and_then(|v| v.as_object()) {
            for (col_name, col_val) in cols {
                let config_name = col_val
                    .get("configName")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let replication_factor = col_val
                    .get("replicationFactor")
                    .map(|v| v.to_string().trim_matches('"').to_string())
                    .unwrap_or_default();

                let mut shards = Vec::new();
                if let Some(sh_obj) = col_val.get("shards").and_then(|v| v.as_object()) {
                    for (sh_name, sh_val) in sh_obj {
                        let state = sh_val
                            .get("state")
                            .and_then(|v| v.as_str())
                            .unwrap_or("unknown")
                            .to_string();
                        let range = sh_val
                            .get("range")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();

                        let mut replicas = Vec::new();
                        if let Some(rep_obj) = sh_val.get("replicas").and_then(|v| v.as_object()) {
                            for (rep_name, rep_val) in rep_obj {
                                let is_leader = rep_val
                                    .get("leader")
                                    .and_then(|v| {
                                        v.as_bool().or_else(|| v.as_str().map(|s| s == "true"))
                                    })
                                    .unwrap_or(false);
                                replicas.push(CloudReplica {
                                    name: rep_name.clone(),
                                    core: rep_val
                                        .get("core")
                                        .and_then(|v| v.as_str())
                                        .unwrap_or("")
                                        .to_string(),
                                    node_name: rep_val
                                        .get("node_name")
                                        .and_then(|v| v.as_str())
                                        .unwrap_or("")
                                        .to_string(),
                                    state: rep_val
                                        .get("state")
                                        .and_then(|v| v.as_str())
                                        .unwrap_or("unknown")
                                        .to_string(),
                                    is_leader,
                                    replica_type: rep_val
                                        .get("type")
                                        .and_then(|v| v.as_str())
                                        .unwrap_or("NRT")
                                        .to_string(),
                                });
                            }
                        }
                        replicas.sort_by(|a, b| a.name.cmp(&b.name));
                        shards.push(CloudShard {
                            name: sh_name.clone(),
                            state,
                            range,
                            replicas,
                        });
                    }
                }
                shards.sort_by(|a, b| a.name.cmp(&b.name));
                collections.push(CloudCollection {
                    name: col_name.clone(),
                    config_name,
                    replication_factor,
                    shards,
                });
            }
        }
        collections.sort_by(|a, b| a.name.cmp(&b.name));

        Ok(ClusterStatus {
            live_nodes,
            collections,
        })
    }

    pub async fn get_zookeeper_node(&self, zk_path: &str) -> Result<ZkNodeInfo> {
        let norm = if zk_path.is_empty() { "/" } else { zk_path };
        let json = self
            .get_json(
                "/admin/zookeeper",
                &[
                    ("detail", "true".into()),
                    ("path", norm.to_string()),
                    ("wt", "json".into()),
                ],
            )
            .await?;

        let data = json
            .pointer("/znode/data")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();

        let mut children = Vec::new();
        if let Some(tree) = json.get("tree").and_then(|v| v.as_array()) {
            for node in tree {
                if let Some(kids) = node.get("children").and_then(|v| v.as_array()) {
                    for kid in kids {
                        if let Some(title) = kid
                            .pointer("/data/title")
                            .or_else(|| kid.get("text"))
                            .and_then(|v| v.as_str())
                        {
                            children.push(title.to_string());
                        }
                    }
                }
            }
        }
        children.sort();
        Ok(ZkNodeInfo {
            path: norm.to_string(),
            data,
            children,
        })
    }

    pub async fn analyze_field(
        &self,
        core: &str,
        by_field_type: bool,
        target: &str,
        index_value: &str,
        query_value: &str,
    ) -> Result<AnalysisResult> {
        let path = format!("/{}/analysis/field", core);
        let mut params = vec![("wt", "json".to_string()), ("analysis.showmatch", "true".into())];
        if by_field_type {
            params.push(("analysis.fieldtype", target.to_string()));
        } else {
            params.push(("analysis.fieldname", target.to_string()));
        }
        if !index_value.is_empty() {
            params.push(("analysis.fieldvalue", index_value.to_string()));
        }
        if !query_value.is_empty() {
            params.push(("analysis.query", query_value.to_string()));
        }

        let json = self.get_json(&path, &params).await?;
        let bucket_key = if by_field_type {
            "field_types"
        } else {
            "field_names"
        };
        let node = json
            .pointer(&format!("/analysis/{}/{}", bucket_key, target))
            .unwrap_or(&Value::Null);

        let mut index_stages = parse_analysis_stages(node.get("index"));
        let query_stages = parse_analysis_stages(node.get("query"));

        // Mark matched tokens if final query tokens match final index tokens
        if let Some(last_q) = query_stages.last() {
            let q_texts: HashSet<&str> = last_q.tokens.iter().map(|t| t.text.as_str()).collect();
            for stage in &mut index_stages {
                for tok in &mut stage.tokens {
                    if q_texts.contains(tok.text.as_str()) {
                        tok.matched = true;
                    }
                }
            }
        }

        Ok(AnalysisResult {
            target: target.to_string(),
            index_stages,
            query_stages,
        })
    }

    /// Streams all matching documents for `base_params` to `path` (JSON array or CSV)
    /// using sequential pagination (`start` + `rows`) and an optional polite delay between pages.
    #[allow(clippy::too_many_arguments)]
    pub async fn export_paginated<F>(
        &self,
        core: &str,
        base_params: &QueryParams,
        path: &str,
        as_csv: bool,
        batch_size: u32,
        delay_ms: u64,
        cancel: tokio_util::sync::CancellationToken,
        mut on_progress: F,
    ) -> Result<usize>
    where
        F: FnMut(usize, u64),
    {
        use std::io::{BufWriter, Write};

        let file = std::fs::File::create(path)
            .with_context(|| format!("Failed to create export file '{}'", path))?;
        let mut writer = BufWriter::new(file);

        let batch = batch_size.clamp(1, 5000);
        let mut params = base_params.clone();
        params.rows = batch;
        params.start = 0;
        // Disable expensive extras not needed for bulk export
        params.facet = false;
        params.highlight = false;
        params.debug = false;

        let mut total_exported = 0usize;
        let mut csv_headers: Option<Vec<String>> = None;

        if !as_csv {
            writer.write_all(b"[\n")?;
        }

        loop {
            if cancel.is_cancelled() {
                return Err(anyhow!("Export cancelled"));
            }

            let page = tokio::select! {
                _ = cancel.cancelled() => return Err(anyhow!("Export cancelled")),
                res = self.query_select(core, &params) => res?,
            };

            let fetched = page.docs.len();
            if fetched == 0 {
                break;
            }

            if as_csv {
                let headers = csv_headers.get_or_insert_with(|| {
                    let mut cols: Vec<String> = Vec::new();
                    if !params.fl.trim().is_empty() {
                        for f in params.fl.split(',') {
                            let t = f.trim();
                            if !t.is_empty() && t != "*" && !cols.contains(&t.to_string()) {
                                cols.push(t.to_string());
                            }
                        }
                    }
                    if cols.is_empty() {
                        for doc in &page.docs {
                            if let Some(obj) = doc.as_object() {
                                for k in obj.keys() {
                                    if !cols.contains(k) {
                                        cols.push(k.clone());
                                    }
                                }
                            }
                        }
                    }
                    let _ = writeln!(writer, "{}", cols.join(","));
                    cols
                });

                for doc in &page.docs {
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
                    writeln!(writer, "{}", row.join(","))?;
                }
            } else {
                for doc in &page.docs {
                    if total_exported > 0 {
                        writer.write_all(b",\n")?;
                    }
                    let serialized = serde_json::to_string_pretty(doc)?;
                    writer.write_all(serialized.as_bytes())?;
                    total_exported += 1;
                }
            }

            if as_csv {
                total_exported += fetched;
            }

            on_progress(total_exported, page.num_found);

            params.start = params.start.saturating_add(fetched as u32);
            if (params.start as u64) >= page.num_found || (fetched as u32) < batch {
                break;
            }

            if delay_ms > 0 {
                tokio::select! {
                    _ = cancel.cancelled() => return Err(anyhow!("Export cancelled")),
                    _ = tokio::time::sleep(Duration::from_millis(delay_ms)) => {}
                }
            }
        }

        if !as_csv {
            writer.write_all(b"\n]\n")?;
        }
        writer.flush()?;
        Ok(total_exported)
    }
}

fn build_select_params(params: &QueryParams) -> Vec<(String, String)> {
    let mut qp: Vec<(String, String)> = vec![
        ("wt".to_string(), "json".to_string()),
        (
            "q".to_string(),
            if params.q.trim().is_empty() {
                "*:*".to_string()
            } else {
                params.q.clone()
            },
        ),
        ("rows".to_string(), params.rows.to_string()),
        ("start".to_string(), params.start.to_string()),
    ];

    for fq in &params.fq {
        let trimmed = fq.trim();
        if !trimmed.is_empty() {
            qp.push(("fq".to_string(), trimmed.to_string()));
        }
    }
    if !params.fl.trim().is_empty() {
        qp.push(("fl".to_string(), params.fl.trim().to_string()));
    }
    if !params.sort.trim().is_empty() {
        qp.push(("sort".to_string(), params.sort.trim().to_string()));
    }
    if !params.def_type.trim().is_empty() {
        qp.push(("defType".to_string(), params.def_type.trim().to_string()));
    }
    if params.facet {
        qp.push(("facet".to_string(), "true".to_string()));
        for ff in params.facet_fields.split(',') {
            let t = ff.trim();
            if !t.is_empty() {
                qp.push(("facet.field".to_string(), t.to_string()));
            }
        }
    }
    if params.highlight {
        qp.push(("hl".to_string(), "true".to_string()));
        if !params.highlight_fl.trim().is_empty() {
            qp.push(("hl.fl".to_string(), params.highlight_fl.trim().to_string()));
        }
    }
    if params.debug {
        qp.push(("debugQuery".to_string(), "true".to_string()));
    }
    if !params.extra_params.trim().is_empty() {
        for pair in params.extra_params.split('&') {
            let pair = pair.trim();
            if let Some((k, v)) = pair.split_once('=') {
                let k = k.trim();
                if !k.is_empty() {
                    qp.push((k.to_string(), v.trim().to_string()));
                }
            }
        }
    }
    qp
}

fn parse_schema_fields(val: Option<&Value>) -> Vec<SchemaField> {
    let mut fields = Vec::new();
    if let Some(arr) = val.and_then(|v| v.as_array()) {
        for f in arr {
            fields.push(SchemaField {
                name: f
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                field_type: f
                    .get("type")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                indexed: f.get("indexed").and_then(|v| v.as_bool()),
                stored: f.get("stored").and_then(|v| v.as_bool()),
                doc_values: f.get("docValues").and_then(|v| v.as_bool()),
                multi_valued: f.get("multiValued").and_then(|v| v.as_bool()),
                required: f.get("required").and_then(|v| v.as_bool()),
                omit_norms: f.get("omitNorms").and_then(|v| v.as_bool()),
                raw: f.clone(),
            });
        }
    }
    fields.sort_by(|a, b| a.name.cmp(&b.name));
    fields
}

fn parse_analyzer(val: &Value) -> AnalyzerInfo {
    let char_filters = val
        .get("charFilters")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|c| {
                    c.get("class")
                        .or_else(|| c.get("name"))
                        .and_then(|v| v.as_str())
                        .map(short_class_name)
                })
                .collect()
        })
        .unwrap_or_default();

    let tokenizer = val
        .get("tokenizer")
        .and_then(|t| t.get("class").or_else(|| t.get("name")))
        .and_then(|v| v.as_str())
        .map(short_class_name);

    let filters = val
        .get("filters")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|f| {
                    f.get("class")
                        .or_else(|| f.get("name"))
                        .and_then(|v| v.as_str())
                        .map(short_class_name)
                })
                .collect()
        })
        .unwrap_or_default();

    AnalyzerInfo {
        char_filters,
        tokenizer,
        filters,
    }
}

fn parse_analysis_stages(val: Option<&Value>) -> Vec<AnalysisStage> {
    let mut stages = Vec::new();
    if let Some(arr) = val.and_then(|v| v.as_array()) {
        let mut iter = arr.iter();
        while let (Some(name_v), Some(tokens_v)) = (iter.next(), iter.next()) {
            let name = name_v
                .as_str()
                .map(short_class_name)
                .unwrap_or_else(|| "Stage".to_string());
            let mut tokens = Vec::new();
            if let Some(t_arr) = tokens_v.as_array() {
                for t in t_arr {
                    tokens.push(AnalysisToken {
                        text: t
                            .get("text")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string(),
                        raw_bytes: t
                            .get("raw_bytes")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string(),
                        position: t.get("position").and_then(|v| v.as_u64()).unwrap_or(0),
                        start: t.get("start").and_then(|v| v.as_u64()).unwrap_or(0),
                        end: t.get("end").and_then(|v| v.as_u64()).unwrap_or(0),
                        token_type: t
                            .get("type")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string(),
                        matched: t.get("match").and_then(|v| v.as_bool()).unwrap_or(false),
                    });
                }
            }
            stages.push(AnalysisStage { name, tokens });
        }
    }
    stages
}

fn short_class_name(s: &str) -> String {
    s.rsplit('.').next().unwrap_or(s).to_string()
}

fn find_stat_u64(map: &serde_json::Map<String, Value>, suffixes: &[&str]) -> u64 {
    for (k, v) in map {
        for s in suffixes {
            if k == *s || k.ends_with(&format!(".{}", s)) {
                if let Some(n) = v.as_u64() {
                    return n;
                }
            }
        }
    }
    0
}

fn find_stat_f64(map: &serde_json::Map<String, Value>, suffixes: &[&str]) -> f64 {
    for (k, v) in map {
        for s in suffixes {
            if k == *s || k.ends_with(&format!(".{}", s)) {
                if let Some(n) = v.as_f64() {
                    return n;
                }
            }
        }
    }
    0.0
}

pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.2} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{} B", bytes)
    }
}
