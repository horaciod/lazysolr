# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.2.0] - 2026-12-17

### Added
- Headless CLI backup mode via `--backup <PATH>` to export Solr documents without launching the TUI.
- Pagination and rate-limiting parameters for CLI backups: `--batch-size <N>` (default `500`, `1..=5000`) and `--delay-ms <MS>` (default `50`).
- Query and output options for CLI backups: `--format <json|csv>` (inferred from `.csv` extension when omitted), `--query <Q>`, `--fq <FQ>`, `--fl <FL>`, and `--sort <SORT>`.
- Shared profile resolution (`AppConfig::resolve_profile`) with strict `--profile` validation in CLI backup mode and automatic single-core detection when `--core` is omitted.
- Unit and `wiremock` integration tests for CLI backup parsing and paginated JSON/CSV exports (`tests/cli_backup_tests.rs`).
- CLI backup documentation in `README.md`, `README.es.md`, and `README.pt.md`.

## [0.1.0]

### Added
- Initial TUI for Apache Solr (Standalone & SolrCloud) built with `ratatui` and `tokio`.
- Multi-profile configuration (`config.toml`) with Basic Auth, Bearer Token, custom CA certs, and ad-hoc `--url` support.
- Interactive Query Builder, Schema & Luke inspector, Config/Files viewer, Overview, Analysis, and SolrCloud cluster views.
- Paginated full-dataset export (`JSON` and `CSV`) from the TUI.
- Multi-language UI (`eng`, `spa`, `por`) and themes (`dark`, `catppuccin`, `light`).
- Docker support (`Dockerfile` and `docker-compose.yml`).
