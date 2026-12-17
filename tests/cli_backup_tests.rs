use clap::Parser;
use lazysolr::backup::{resolve_as_csv, run_cli_backup};
use lazysolr::cli::{BackupFormat, Cli};
use serde_json::json;
use std::path::Path;
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[test]
fn test_cli_backup_flags_parsing() {
    let cli = Cli::try_parse_from([
        "lazysolr",
        "--url",
        "http://localhost:8983/solr",
        "--core",
        "products",
        "--backup",
        "/tmp/out.json",
        "--batch-size",
        "250",
        "--delay-ms",
        "10",
        "--format",
        "csv",
        "--query",
        "inStock:true",
        "--fq",
        "cat:electronics",
        "--fq",
        "price:[10 TO *]",
        "--fl",
        "id,name",
        "--sort",
        "id asc",
    ])
    .expect("CLI should parse valid backup flags");

    assert_eq!(cli.backup.as_deref(), Some(Path::new("/tmp/out.json")));
    assert_eq!(cli.batch_size, 250);
    assert_eq!(cli.delay_ms, 10);
    assert_eq!(cli.format, Some(BackupFormat::Csv));
    assert_eq!(cli.query, "inStock:true");
    assert_eq!(cli.fq, vec!["cat:electronics", "price:[10 TO *]"]);
    assert_eq!(cli.fl, "id,name");
    assert_eq!(cli.sort, "id asc");
}

#[test]
fn test_cli_backup_rejects_zero_batch_size() {
    let res = Cli::try_parse_from(["lazysolr", "--backup", "out.json", "--batch-size", "0"]);
    assert!(res.is_err());
}

#[test]
fn test_resolve_as_csv_inference() {
    assert!(resolve_as_csv(None, Path::new("dump.csv")));
    assert!(resolve_as_csv(None, Path::new("dump.CSV")));
    assert!(!resolve_as_csv(None, Path::new("dump.json")));
    assert!(!resolve_as_csv(Some(BackupFormat::Json), Path::new("dump.csv")));
    assert!(resolve_as_csv(Some(BackupFormat::Csv), Path::new("dump.json")));
}

#[tokio::test]
async fn test_run_cli_backup_paginated_json_and_csv() {
    let server = MockServer::start().await;

    // Page 1: start=0, rows=2 -> 2 docs out of 3
    Mock::given(method("GET"))
        .and(path("/solr/products/select"))
        .and(query_param("q", "*:*"))
        .and(query_param("rows", "2"))
        .and(query_param("start", "0"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "responseHeader": { "QTime": 2 },
            "response": {
                "numFound": 3,
                "start": 0,
                "docs": [
                    { "id": "1", "name": "Alpha" },
                    { "id": "2", "name": "Beta" }
                ]
            }
        })))
        .mount(&server)
        .await;

    // Page 2: start=2, rows=2 -> 1 doc out of 3
    Mock::given(method("GET"))
        .and(path("/solr/products/select"))
        .and(query_param("q", "*:*"))
        .and(query_param("rows", "2"))
        .and(query_param("start", "2"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "responseHeader": { "QTime": 1 },
            "response": {
                "numFound": 3,
                "start": 2,
                "docs": [
                    { "id": "3", "name": "Gamma" }
                ]
            }
        })))
        .mount(&server)
        .await;

    let unique = format!(
        "lazysolr_test_backup_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let tmp_dir = std::env::temp_dir().join(unique);
    std::fs::create_dir_all(&tmp_dir).unwrap();
    let cfg_path = tmp_dir.join("config.toml");
    let json_out = tmp_dir.join("nested/backup.json");
    let csv_out = tmp_dir.join("backup.csv");
    let solr_url = format!("{}/solr", server.uri());

    // JSON backup
    let cli_json = Cli::try_parse_from([
        "lazysolr",
        "--config",
        cfg_path.to_str().unwrap(),
        "--url",
        &solr_url,
        "--core",
        "products",
        "--backup",
        json_out.to_str().unwrap(),
        "--batch-size",
        "2",
        "--delay-ms",
        "0",
    ])
    .unwrap();

    let exported = run_cli_backup(&cli_json).await.unwrap();
    assert_eq!(exported, 3);

    let raw_json = std::fs::read_to_string(&json_out).unwrap();
    let parsed: Vec<serde_json::Value> = serde_json::from_str(&raw_json).unwrap();
    assert_eq!(parsed.len(), 3);
    assert_eq!(parsed[0]["id"], "1");
    assert_eq!(parsed[2]["name"], "Gamma");

    // CSV backup (inferred from .csv extension)
    let cli_csv = Cli::try_parse_from([
        "lazysolr",
        "--config",
        cfg_path.to_str().unwrap(),
        "--url",
        &solr_url,
        "--core",
        "products",
        "--backup",
        csv_out.to_str().unwrap(),
        "--batch-size",
        "2",
        "--delay-ms",
        "0",
        "--fl",
        "id,name",
    ])
    .unwrap();

    let exported_csv = run_cli_backup(&cli_csv).await.unwrap();
    assert_eq!(exported_csv, 3);

    let raw_csv = std::fs::read_to_string(&csv_out).unwrap();
    let lines: Vec<&str> = raw_csv.lines().collect();
    assert_eq!(lines, vec!["id,name", "1,Alpha", "2,Beta", "3,Gamma"]);

    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[tokio::test]
async fn test_run_cli_backup_unknown_profile_errors() {
    let unique = format!(
        "lazysolr_test_unknown_prof_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let tmp_dir = std::env::temp_dir().join(unique);
    std::fs::create_dir_all(&tmp_dir).unwrap();
    let cfg_path = tmp_dir.join("config.toml");
    let out_path = tmp_dir.join("out.json");

    let cli = Cli::try_parse_from([
        "lazysolr",
        "--config",
        cfg_path.to_str().unwrap(),
        "--profile",
        "does-not-exist",
        "--backup",
        out_path.to_str().unwrap(),
    ])
    .unwrap();

    let err = run_cli_backup(&cli).await.unwrap_err();
    assert!(err.to_string().contains("does-not-exist"));
    let _ = std::fs::remove_dir_all(&tmp_dir);
}
