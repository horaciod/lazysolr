use lazysolr::config::{AuthType, SolrProfile};
use lazysolr::solr::{AdminAction, QueryParams, SolrClient, SolrMode};
use serde_json::json;
use wiremock::matchers::{header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn profile_for_server(server: &MockServer) -> SolrProfile {
    SolrProfile {
        name: "test-solr".to_string(),
        url: Some(format!("{}/solr", server.uri())),
        timeout_ms: 5000,
        ..Default::default()
    }
}

#[tokio::test]
async fn test_system_info_and_list_cores() {
    let server = MockServer::start().await;

    Mock::given(method("GET"))
        .and(path("/solr/admin/info/system"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "mode": "std",
            "lucene": {
                "solr-spec-version": "9.6.1",
                "lucene-spec-version": "9.10.0"
            },
            "jvm": {
                "name": "OpenJDK 21",
                "processors": 8,
                "memory": {
                    "raw": {
                        "used": 536870912u64,
                        "total": 1073741824u64,
                        "max": 2147483648u64,
                        "used%": 25.0
                    }
                }
            },
            "system": {
                "name": "Linux",
                "systemLoadAverage": 0.42
            }
        })))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/solr/admin/cores"))
        .and(query_param("action", "STATUS"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "status": {
                "products": {
                    "index": {
                        "numDocs": 12500,
                        "maxDoc": 13000,
                        "deletedDocs": 500,
                        "sizeInBytes": 4194304,
                        "size": "4 MB"
                    },
                    "uptime": 99999
                }
            }
        })))
        .mount(&server)
        .await;

    let client = SolrClient::new(profile_for_server(&server)).unwrap();
    let (sys, _ms) = client.system_info().await.unwrap();
    assert_eq!(sys.solr_version, "9.6.1");
    assert_eq!(sys.mode, SolrMode::Standalone);
    assert_eq!(sys.processors, 8);

    let cores = client.list_cores_or_collections(sys.mode).await.unwrap();
    assert_eq!(cores.len(), 1);
    assert_eq!(cores[0].name, "products");
    assert_eq!(cores[0].num_docs, 12500);
    assert_eq!(cores[0].deleted_docs, 500);
}

#[tokio::test]
async fn test_query_select_with_facets_and_basic_auth() {
    let server = MockServer::start().await;

    Mock::given(method("GET"))
        .and(path("/solr/products/select"))
        .and(query_param("q", "name:laptop"))
        .and(query_param("facet", "true"))
        .and(header("authorization", "Basic YWRtaW46c2VjcmV0"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "responseHeader": { "QTime": 7 },
            "response": {
                "numFound": 2,
                "start": 0,
                "maxScore": 4.2,
                "docs": [
                    { "id": "1", "name": "ThinkPad X1", "price": 999.0 },
                    { "id": "2", "name": "Framework 13", "price": 899.0 }
                ]
            },
            "facet_counts": {
                "facet_fields": {
                    "cat": ["electronics", 2, "computers", 2]
                }
            }
        })))
        .mount(&server)
        .await;

    let mut profile = profile_for_server(&server);
    profile.auth_type = AuthType::Basic;
    profile.username = Some("admin".to_string());
    profile.password = Some("secret".to_string());

    let client = SolrClient::new(profile).unwrap();
    let mut params = QueryParams::default();
    params.q = "name:laptop".to_string();
    params.facet = true;
    params.facet_fields = "cat".to_string();

    let res = client.query_select("products", &params).await.unwrap();
    assert_eq!(res.qtime_ms, 7);
    assert_eq!(res.num_found, 2);
    assert_eq!(res.docs.len(), 2);
    assert_eq!(res.facets.len(), 1);
    assert_eq!(res.facets[0].0, "cat");
    assert_eq!(res.facets[0].1[0], ("electronics".to_string(), 2));

    let curl = client.build_curl_command("products", &params);
    assert!(curl.contains("-u 'admin:****'"));
    assert!(curl.contains("/products/select"));
}

#[tokio::test]
async fn test_schema_and_luke_top_terms() {
    let server = MockServer::start().await;

    Mock::given(method("GET"))
        .and(path("/solr/products/schema"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "schema": {
                "name": "products-schema",
                "uniqueKey": "id",
                "fields": [
                    { "name": "id", "type": "string", "indexed": true, "stored": true, "required": true },
                    { "name": "title", "type": "text_general", "indexed": true, "stored": true }
                ],
                "dynamicFields": [
                    { "name": "*_s", "type": "string", "indexed": true, "stored": true }
                ],
                "fieldTypes": [
                    {
                        "name": "text_general",
                        "class": "solr.TextField",
                        "analyzer": {
                            "tokenizer": { "class": "solr.StandardTokenizerFactory" },
                            "filters": [
                                { "class": "solr.LowerCaseFilterFactory" }
                            ]
                        }
                    }
                ],
                "copyFields": [
                    { "source": "title", "dest": "_text_" }
                ]
            }
        })))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/solr/products/admin/luke"))
        .and(query_param("fl", "title"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "fields": {
                "title": {
                    "topTerms": ["solr", 42, "rust", 19]
                }
            }
        })))
        .mount(&server)
        .await;

    let client = SolrClient::new(profile_for_server(&server)).unwrap();
    let schema = client.get_schema("products").await.unwrap();
    assert_eq!(schema.unique_key.as_deref(), Some("id"));
    assert_eq!(schema.fields.len(), 2);
    assert_eq!(schema.field_types[0].index_analyzer.as_ref().unwrap().filters, vec!["LowerCaseFilterFactory"]);

    let terms = client.get_luke_top_terms("products", "title", 10).await.unwrap();
    assert_eq!(terms.len(), 2);
    assert_eq!(terms[0].term, "solr");
    assert_eq!(terms[0].count, 42);
}

#[tokio::test]
async fn test_analysis_and_cluster_status_and_readonly_guard() {
    let server = MockServer::start().await;

    Mock::given(method("GET"))
        .and(path("/solr/products/analysis/field"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "analysis": {
                "field_names": {
                    "title": {
                        "index": [
                            "org.apache.lucene.analysis.standard.StandardTokenizer",
                            [{ "text": "Apache", "position": 1 }, { "text": "Solr", "position": 2 }],
                            "org.apache.lucene.analysis.core.LowerCaseFilter",
                            [{ "text": "apache", "position": 1 }, { "text": "solr", "position": 2 }]
                        ],
                        "query": [
                            "org.apache.lucene.analysis.standard.StandardTokenizer",
                            [{ "text": "solr", "position": 1 }]
                        ]
                    }
                }
            }
        })))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/solr/admin/collections"))
        .and(query_param("action", "CLUSTERSTATUS"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "cluster": {
                "live_nodes": ["solr1:8983_solr", "solr2:8983_solr"],
                "collections": {
                    "products": {
                        "configName": "products_cfg",
                        "replicationFactor": "2",
                        "shards": {
                            "shard1": {
                                "state": "active",
                                "range": "80000000-7fffffff",
                                "replicas": {
                                    "core_node1": {
                                        "core": "products_shard1_replica_n1",
                                        "node_name": "solr1:8983_solr",
                                        "state": "active",
                                        "leader": "true",
                                        "type": "NRT"
                                    }
                                }
                            }
                        }
                    }
                }
            }
        })))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/solr/products/admin/ping"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "status": "OK" })))
        .mount(&server)
        .await;

    let mut profile = profile_for_server(&server);
    profile.read_only = true;
    let client = SolrClient::new(profile).unwrap();

    let analysis = client
        .analyze_field("products", false, "title", "Apache Solr", "solr")
        .await
        .unwrap();
    assert_eq!(analysis.index_stages.len(), 2);
    assert!(analysis.index_stages[1].tokens[1].matched);

    let cluster = client.get_cluster_status().await.unwrap();
    assert_eq!(cluster.live_nodes.len(), 2);
    assert!(cluster.collections[0].shards[0].replicas[0].is_leader);

    // Read-only allows Ping but blocks Reload/Commit/Optimize
    let ping_msg = client
        .run_admin_action("products", SolrMode::Cloud, AdminAction::Ping)
        .await
        .unwrap();
    assert!(ping_msg.contains("OK"));

    let reload_err = client
        .run_admin_action("products", SolrMode::Cloud, AdminAction::Reload)
        .await
        .unwrap_err();
    assert!(reload_err.to_string().contains("read-only"));
}

#[tokio::test]
async fn test_paginated_full_dataset_export_json_and_csv() {
    let server = MockServer::start().await;

    Mock::given(method("GET"))
        .and(path("/solr/products/select"))
        .and(query_param("start", "0"))
        .and(query_param("rows", "2"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "responseHeader": { "QTime": 2 },
            "response": {
                "numFound": 3,
                "start": 0,
                "docs": [
                    { "id": "1", "name": "Item 1" },
                    { "id": "2", "name": "Item 2" }
                ]
            }
        })))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/solr/products/select"))
        .and(query_param("start", "2"))
        .and(query_param("rows", "2"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "responseHeader": { "QTime": 2 },
            "response": {
                "numFound": 3,
                "start": 2,
                "docs": [
                    { "id": "3", "name": "Item 3" }
                ]
            }
        })))
        .mount(&server)
        .await;

    let client = SolrClient::new(profile_for_server(&server)).unwrap();
    let params = QueryParams::default();
    let cancel = tokio_util::sync::CancellationToken::new();

    let json_path = std::env::temp_dir().join("lazysolr_paginated_test.json");
    let mut progress_calls = Vec::new();
    let count = client
        .export_paginated(
            "products",
            &params,
            json_path.to_str().unwrap(),
            false,
            2,
            0,
            cancel.clone(),
            |exp, tot| progress_calls.push((exp, tot)),
        )
        .await
        .unwrap();

    assert_eq!(count, 3);
    assert_eq!(progress_calls, vec![(2, 3), (3, 3)]);
    let raw_json = std::fs::read_to_string(&json_path).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&raw_json).unwrap();
    assert_eq!(parsed.as_array().unwrap().len(), 3);
    let _ = std::fs::remove_file(&json_path);

    let csv_path = std::env::temp_dir().join("lazysolr_paginated_test.csv");
    let csv_count = client
        .export_paginated(
            "products",
            &params,
            csv_path.to_str().unwrap(),
            true,
            2,
            0,
            cancel,
            |_, _| {},
        )
        .await
        .unwrap();
    assert_eq!(csv_count, 3);
    let raw_csv = std::fs::read_to_string(&csv_path).unwrap();
    assert_eq!(raw_csv.lines().count(), 4); // header + 3 rows
    let _ = std::fs::remove_file(&csv_path);
}
