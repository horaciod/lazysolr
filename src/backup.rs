use crate::cli::{BackupFormat, Cli};
use crate::config::AppConfig;
use crate::solr::{QueryParams, SolrClient};
use anyhow::{anyhow, Context, Result};
use std::io::Write;
use std::path::Path;
use std::time::Instant;
use tokio_util::sync::CancellationToken;

/// Resolves whether the backup output should be CSV based on `--format` or the file extension.
pub fn resolve_as_csv(format: Option<BackupFormat>, path: &Path) -> bool {
    match format {
        Some(BackupFormat::Csv) => true,
        Some(BackupFormat::Json) => false,
        None => path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("csv"))
            .unwrap_or(false),
    }
}

/// Runs a headless paginated backup from CLI arguments and returns the number of exported docs.
pub async fn run_cli_backup(cli: &Cli) -> Result<usize> {
    let output_path = cli
        .backup
        .as_ref()
        .context("Missing --backup destination path")?;

    let config_path = cli.config.clone().unwrap_or_else(AppConfig::default_path);
    let mut config = AppConfig::load_or_create(&config_path)?;
    let idx = config.resolve_profile(cli, true)?;
    let profile = config
        .profiles
        .into_iter()
        .nth(idx)
        .context("No Solr profile available")?;

    let client = SolrClient::new(profile.clone())?;
    let core = resolve_target_core(&client, cli.core.as_deref(), profile.default_core.as_deref()).await?;

    if let Some(parent) = output_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).with_context(|| {
                format!("Failed to create output directory '{}'", parent.display())
            })?;
        }
    }

    let as_csv = resolve_as_csv(cli.format, output_path);
    let batch_size = cli.batch_size.clamp(1, 5000);
    let params = QueryParams {
        q: cli.query.clone(),
        fq: cli.fq.clone(),
        fl: cli.fl.clone(),
        sort: cli.sort.clone(),
        rows: batch_size,
        ..QueryParams::default()
    };

    let path_str = output_path.to_string_lossy().into_owned();
    let format_label = if as_csv { "CSV" } else { "JSON" };
    eprintln!(
        "Starting {} backup of '{}' from {} (batch_size={}, delay_ms={}) -> {}",
        format_label,
        core,
        client.base_url(),
        batch_size,
        cli.delay_ms,
        path_str
    );

    let cancel = CancellationToken::new();
    let cancel_sig = cancel.clone();
    let sig_handle = tokio::spawn(async move {
        if tokio::signal::ctrl_c().await.is_ok() {
            cancel_sig.cancel();
        }
    });

    let started = Instant::now();
    let res = client
        .export_paginated(
            &core,
            &params,
            &path_str,
            as_csv,
            batch_size,
            cli.delay_ms,
            cancel,
            |exported, total| {
                eprint!("\rExported {}/{} docs...", exported, total);
                let _ = std::io::stderr().flush();
            },
        )
        .await;

    sig_handle.abort();

    let exported = res?;
    let elapsed = started.elapsed();
    eprintln!(
        "\nBackup complete: {} docs written to {} in {:.2}s",
        exported,
        path_str,
        elapsed.as_secs_f64()
    );

    Ok(exported)
}

async fn resolve_target_core(
    client: &SolrClient,
    cli_core: Option<&str>,
    profile_core: Option<&str>,
) -> Result<String> {
    if let Some(c) = cli_core.map(str::trim).filter(|s| !s.is_empty()) {
        return Ok(c.to_string());
    }
    if let Some(c) = profile_core.map(str::trim).filter(|s| !s.is_empty()) {
        return Ok(c.to_string());
    }

    let (sys, _) = client.system_info().await?;
    let cores = client.list_cores_or_collections(sys.mode).await?;
    match cores.len() {
        0 => Err(anyhow!(
            "No cores or collections found on {}; specify one with --core <NAME>",
            client.base_url()
        )),
        1 => Ok(cores[0].name.clone()),
        _ => {
            let names: Vec<&str> = cores.iter().map(|c| c.name.as_str()).collect();
            Err(anyhow!(
                "Multiple cores/collections available ({}); specify one with --core <NAME>",
                names.join(", ")
            ))
        }
    }
}
